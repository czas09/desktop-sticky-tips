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
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
struct Published {
    report: Arc<Report>,
    revision: u64,
    job: u64,
    running: bool,
    clearing: bool,
}
#[derive(Default)]
pub struct Usage {
    active: AtomicBool,
    hidden: AtomicBool,
    published: Mutex<Published>,
    worker: Mutex<Option<index::Index>>,
}
impl Usage {
    fn visible(&self) -> bool {
        self.active.load(Ordering::SeqCst) && !self.hidden.load(Ordering::SeqCst)
    }
    fn current(&self, q: &Query) -> std::result::Result<(Arc<Report>, u64), String> {
        let p = self.published.lock().unwrap();
        if q.revision.is_some_and(|v| v != p.revision) {
            return Err("stale".into());
        }
        Ok((p.report.clone(), p.revision))
    }
}
pub fn visibility(app: &AppHandle, visible: bool) {
    let state = app.state::<Usage>();
    let was_visible = !state.hidden.swap(!visible, Ordering::SeqCst);
    if visible != was_visible {
        let _ = app.emit_to("main", "usage-visibility", visible);
    }
}
#[tauri::command]
pub fn usage_active(state: State<Usage>, active: bool) -> bool {
    state.active.store(active, Ordering::SeqCst);
    state.visible()
}
#[tauri::command]
pub async fn usage_snapshot(
    state: State<'_, Usage>,
    query: Query,
) -> std::result::Result<report::Snapshot, String> {
    let (report, revision) = state.current(&query)?;
    tauri::async_runtime::spawn_blocking(move || report.snapshot(query, revision))
        .await
        .map_err(|_| "无法汇总用量".into())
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
struct Progress {
    revision: u64,
    running: bool,
    done: usize,
    total: usize,
    error: bool,
}

fn run(app: &AppHandle, state: &Usage, index: &mut Option<index::Index>, mode: Mode) -> Result<()> {
    let publish = |idx: &index::Index, changed: bool| {
        let new = changed.then(|| Arc::new(idx.report()));
        let mut p = state.published.lock().unwrap();
        if p.clearing {
            return;
        }
        if let Some(new) = new {
            p.report = new;
            p.revision += 1
        }
        let _ = app.emit_to(
            "main",
            "usage-updated",
            Progress {
                revision: p.revision,
                running: true,
                done: idx.status.done,
                total: idx.status.total,
                error: false,
            },
        );
    };
    if index.is_none() {
        let idx = index::Index::open(&path(app)?)?;
        publish(&idx, true);
        *index = Some(idx)
    }
    index.as_mut().unwrap().scan(
        &index::Roots::local()?,
        mode == Mode::Rebuild,
        || state.visible(),
        publish,
    )
}
#[tauri::command]
pub fn usage_refresh(
    app: AppHandle,
    state: State<Usage>,
    mode: Mode,
) -> std::result::Result<u64, String> {
    let mut p = state.published.lock().unwrap();
    if p.clearing || !state.visible() {
        return Err("用量页已暂停".into());
    }
    if p.running {
        return Ok(p.job);
    }
    p.running = true;
    p.job += 1;
    let job = p.job;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Usage>();
        let mut worker = state.worker.lock().unwrap();
        if state.published.lock().unwrap().job != job {
            return;
        }
        let error = run(&app, &state, &mut worker, mode).is_err();
        let mut p = state.published.lock().unwrap();
        p.running = false;
        let _ = app.emit_to(
            "main",
            "usage-updated",
            Progress {
                revision: p.revision,
                running: false,
                done: 0,
                total: 0,
                error,
            },
        );
    });
    Ok(job)
}
#[tauri::command]
pub async fn usage_clear_cache(app: AppHandle) -> std::result::Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Usage>();
        {
            let mut p = state.published.lock().unwrap();
            p.clearing = true;
            p.job += 1;
            state.active.store(false, Ordering::SeqCst);
        }
        let mut worker = state.worker.lock().unwrap();
        *worker = None;
        let result = (|| -> Result<()> {
            let db = path(&app)?;
            for suffix in ["-wal", "-shm", ""] {
                let mut file = db.as_os_str().to_owned();
                file.push(suffix);
                match std::fs::remove_file(file) {
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                    _ => (),
                }
            }
            Ok(())
        })();
        let mut p = state.published.lock().unwrap();
        p.report = Arc::default();
        p.revision += 1;
        p.running = false;
        p.clearing = false;
        result.map_err(|_| "无法清除本机用量索引".to_owned())
    })
    .await
    .map_err(|_| "清除未完成".to_owned())?
}

#[cfg(test)]
mod tests;
