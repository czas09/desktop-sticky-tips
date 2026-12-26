mod agy;
mod antigravity;
mod codex;
mod index;
mod price;
mod record;
mod report;

use record::*;
use report::{Query, Report, Status};
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, Mutex},
};
use tauri::{ipc::Channel as ProgressChannel, AppHandle, Manager, State};

#[derive(Default)]
struct Published {
    report: Arc<Report>,
    revision: u64,
    loaded: bool,
}
#[derive(Default)]
pub struct Usage {
    published: Mutex<Published>,
    // 只在用户发起刷新或清除时持有，查看已发布的报表无需等待扫描。
    writer: Mutex<()>,
}
fn load_cached_report(db_path: &std::path::Path) -> Result<Option<Report>> {
    if !db_path.is_file() {
        return Ok(None);
    }
    let index = index::Index::open(db_path)?;
    if !index.has_data() {
        return Ok(None);
    }
    Ok(Some(index.report()))
}
impl Usage {
    fn ensure_cached(&self, db_path: &std::path::Path) {
        if self.published.lock().unwrap().loaded {
            return;
        }
        // 避免与刷新或清除并发访问索引；若写入正忙，直接跳过缓存加载。
        let Ok(_writer) = self.writer.try_lock() else {
            return;
        };
        if self.published.lock().unwrap().loaded {
            return;
        }
        let cached = load_cached_report(db_path);
        let mut p = self.published.lock().unwrap();
        if p.loaded {
            return;
        }
        p.loaded = true;
        if let Ok(Some(report)) = cached {
            p.report = Arc::new(report);
            p.revision += 1;
        }
    }
    fn current(&self, q: &Query) -> std::result::Result<(Arc<Report>, u64), String> {
        let p = self.published.lock().unwrap();
        if q.revision.is_some_and(|v| v != p.revision) {
            return Err("stale".into());
        }
        Ok((p.report.clone(), p.revision))
    }
}
#[tauri::command]
pub async fn usage_snapshot(
    app: AppHandle,
    query: Query,
) -> std::result::Result<report::Snapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Usage>();
        if query.revision.is_none() {
            if let Ok(db_path) = path(&app) {
                state.ensure_cached(&db_path);
            }
        }
        let (report, revision) = state.current(&query)?;
        Ok(report.snapshot(query, revision))
    })
    .await
    .map_err(|_| "无法汇总用量".to_owned())?
}
#[tauri::command]
pub async fn usage_session(
    state: State<'_, Usage>,
    session_key: String,
    query: Query,
) -> std::result::Result<Option<report::Detail>, String> {
    let (report, _) = state.current(&query)?;
    tauri::async_runtime::spawn_blocking(move || report.detail(query, &session_key))
        .await
        .map_err(|_| "无法读取明细".into())
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Changed,
    Rebuild,
}
fn path(app: &AppHandle) -> Result<std::path::PathBuf> {
    Ok(app.path().app_local_data_dir()?.join("usage/index.sqlite3"))
}
#[derive(Clone, Serialize)]
pub struct Progress {
    done: usize,
    total: usize,
}

fn scan(app: &AppHandle, mode: Mode, progress: ProgressChannel<Progress>) -> Result<Report> {
    let mut index = index::Index::open(&path(app)?)?;
    index.scan(
        &index::Roots::local()?,
        mode == Mode::Rebuild,
        || true,
        |idx, _| {
            let _ = progress.send(Progress {
                done: idx.status.done,
                total: idx.status.total,
            });
        },
    )?;
    // 一次点击只发布一版报表。关闭索引后，筛选和明细仅查询内存。
    Ok(index.report())
}

#[tauri::command]
pub async fn usage_refresh(
    app: AppHandle,
    mode: Mode,
    progress: ProgressChannel<Progress>,
) -> std::result::Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Usage>();
        let _writer = state.writer.try_lock().map_err(|_| "用量操作进行中")?;
        let report = scan(&app, mode, progress).map_err(|_| "读取用量失败")?;
        let mut p = state.published.lock().unwrap();
        p.report = Arc::new(report);
        p.revision += 1;
        p.loaded = true;
        Ok(())
    })
    .await
    .map_err(|_| "刷新未完成".to_owned())?
}

#[tauri::command]
pub async fn usage_clear_cache(app: AppHandle) -> std::result::Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Usage>();
        let _writer = state.writer.try_lock().map_err(|_| "用量操作进行中")?;
        let db = path(&app).map_err(|_| "无法定位用量索引")?;
        for suffix in ["-wal", "-shm", ""] {
            let mut file = db.as_os_str().to_owned();
            file.push(suffix);
            match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err("无法清除本机用量索引".to_owned())
                }
                _ => (),
            }
        }
        let mut p = state.published.lock().unwrap();
        p.report = Arc::default();
        p.revision += 1;
        p.loaded = true;
        Ok(())
    })
    .await
    .map_err(|_| "清除未完成".to_owned())?
}

#[cfg(test)]
mod tests;
