mod analysis;
mod cleanup;
mod scan;

use analysis::Report;
use chrono::{Local, Timelike};
use rusqlite::{params, Connection, OptionalExtension};
use scan::{Scan, Volume};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

type Result<T> = std::result::Result<T, String>;
const DAY: i64 = 86_400_000;
fn db_err(e: impl std::fmt::Display) -> String {
    format!("磁盘监控记录读写失败：{e}")
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Rule {
    enabled: bool,
    morning: String,
    afternoon: String,
    threshold: u8,
    auto: bool,
}
impl Default for Rule {
    fn default() -> Self {
        Self {
            enabled: false,
            morning: "10:00".into(),
            afternoon: "14:00".into(),
            threshold: 90,
            auto: false,
        }
    }
}
fn minute(text: &str) -> Option<u32> {
    let t = chrono::NaiveTime::parse_from_str(text, "%H:%M").ok()?;
    (t.format("%H:%M").to_string() == text).then_some(t.hour() * 60 + t.minute())
}
impl Rule {
    fn valid(&self) -> bool {
        minute(&self.morning).is_some_and(|m| m < 720)
            && minute(&self.afternoon).is_some_and(|m| m >= 720)
            && (1..=100).contains(&self.threshold)
    }
}
#[derive(Serialize, Deserialize, Default, Clone)]
struct Config {
    rule: Rule,
    slot: String,
    checked: i64,
    alert: bool,
    last_auto: i64,
}
impl Config {
    fn due(&self, now: chrono::DateTime<Local>) -> Option<(String, bool)> {
        if !self.rule.enabled {
            return None;
        }
        let minutes = now.hour() * 60 + now.minute();
        for (time, morning) in [(&self.rule.morning, true), (&self.rule.afternoon, false)] {
            let t = minute(time)?;
            let slot = format!("{} {}", now.date_naive(), time);
            // 最多补查半小时，重启和唤醒不重复执行同一时段。
            if (t..t + 30).contains(&minutes) && slot > self.slot {
                return Some((slot, morning));
            }
        }
        None
    }
    fn check(&mut self, drive: &Volume, now: i64) -> bool {
        self.checked = now;
        self.alert = drive.used as u128 * 100 >= drive.total as u128 * self.rule.threshold as u128;
        if !self.alert {
            self.last_auto = 0
        }
        self.alert && self.rule.auto && now - self.last_auto >= DAY
    }
}

#[derive(Serialize, Clone, Default)]
pub struct Activity {
    path: String,
    phase: String,
    count: u64,
    scheduled: bool,
}
#[derive(Default)]
pub struct Disk {
    active: Mutex<Option<Activity>>,
    cancel: AtomicBool,
    waiting: AtomicBool,
    closing: AtomicBool,
    // 配置写入与定时检查串行，快照用独立 SQLite 事务发布。
    config: Mutex<()>,
}
fn connect(app: &AppHandle) -> Result<Connection> {
    let dir = app.path().app_local_data_dir().map_err(db_err)?;
    std::fs::create_dir_all(&dir).map_err(db_err)?;
    open_db(&dir.join("disk-monitor.sqlite3"))
}
fn open_db(path: &Path) -> Result<Connection> {
    let db = Connection::open(path).map_err(db_err)?;
    db.busy_timeout(Duration::from_secs(3)).map_err(db_err)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS rules(id TEXT PRIMARY KEY,body TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS scans(id TEXT,at INTEGER,body BLOB NOT NULL,PRIMARY KEY(id,at));
        CREATE TABLE IF NOT EXISTS reports(id TEXT PRIMARY KEY,body TEXT NOT NULL);",
    )
    .map_err(db_err)?;
    Ok(db)
}
fn key(volume: &Volume, path: &str) -> String {
    format!("{}:{path}", volume.serial)
}
fn config(db: &Connection, v: &Volume) -> Result<Config> {
    let raw: Option<String> = db
        .query_row(
            "SELECT body FROM rules WHERE id=?",
            [key(v, &v.root)],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_err)?;
    raw.map(|s| serde_json::from_str(&s).map_err(db_err))
        .transpose()
        .map(|v| v.unwrap_or_default())
}
fn save_config(db: &Connection, v: &Volume, c: &Config) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO rules VALUES(?,?)",
        params![key(v, &v.root), serde_json::to_string(c).map_err(db_err)?],
    )
    .map_err(db_err)?;
    Ok(())
}
fn read_scan(db: &Connection, id: &str, oldest: i64, first: bool) -> Result<Option<Scan>> {
    let sql = if first {
        "SELECT body FROM scans WHERE id=? AND at>=? ORDER BY at LIMIT 1"
    } else {
        "SELECT body FROM scans WHERE id=? AND at>=? ORDER BY at DESC LIMIT 1"
    };
    let raw: Option<Vec<u8>> = db
        .query_row(sql, params![id, oldest], |r| r.get(0))
        .optional()
        .map_err(db_err)?;
    raw.map(|blob| {
        serde_json::from_slice(&zstd::bulk::decompress(&blob, 24 * 1024 * 1024).map_err(db_err)?)
            .map_err(db_err)
    })
    .transpose()
}
fn save_scan(db: &mut Connection, id: &str, scan: &Scan) -> Result<()> {
    let blob =
        zstd::bulk::compress(&serde_json::to_vec(scan).map_err(db_err)?, 1).map_err(db_err)?;
    let tx = db.transaction().map_err(db_err)?;
    tx.execute(
        "INSERT OR REPLACE INTO scans VALUES(?,?,?)",
        params![id, scan.at, blob],
    )
    .map_err(db_err)?;
    tx.execute("DELETE FROM scans WHERE id=?1 AND at NOT IN (SELECT at FROM scans WHERE id=?1 ORDER BY at DESC LIMIT 16)",[id]).map_err(db_err)?;
    tx.execute(
        "DELETE FROM scans WHERE at<?1 AND at<(SELECT MAX(s.at) FROM scans s WHERE s.id=scans.id)",
        [scan.at - 8 * DAY],
    )
    .map_err(db_err)?;
    tx.execute("DELETE FROM scans WHERE id IN (SELECT id FROM scans GROUP BY id ORDER BY MAX(at) DESC LIMIT -1 OFFSET 32)",[]).map_err(db_err)?;
    tx.execute(
        "DELETE FROM reports WHERE id NOT IN (SELECT id FROM scans)",
        [],
    )
    .map_err(db_err)?;
    tx.commit().map_err(db_err)
}

#[tauri::command]
pub async fn disk_volumes() -> Vec<Volume> {
    scan::volumes()
}

#[derive(Serialize)]
pub struct Detail {
    drive: Volume,
    path: String,
    rule: Rule,
    checked: i64,
    alert: bool,
    scan: Option<Scan>,
    report: Option<Report>,
    report_path: Option<String>,
    activity: Option<Activity>,
}
fn report_for(
    db: &Connection,
    drive: &Volume,
    path: &str,
    scan: Option<&Scan>,
) -> Result<(Option<Report>, Option<String>)> {
    let id = key(drive, path);
    // 整盘尚无分析时也能直接找到最近一次子目录报告，返回时保留当前扫描范围。
    let saved: Option<(String, String)> = db
        .query_row(
            "SELECT id,body FROM reports WHERE id=?1 OR (?2 AND instr(id,?1)=1)
         ORDER BY (id=?1) DESC,rowid DESC LIMIT 1",
            params![id, path == drive.root],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_err)?;
    let Some((report_id, body)) = saved else {
        return Ok((None, None));
    };
    let (_, scope) = report_id.split_once(':').ok_or("报告范围无效")?;
    let mut r: Report = serde_json::from_str(&body).map_err(db_err)?;
    if r.actions.is_none() {
        // 旧版报告仅保留排名，须匹配当时的完整快照，不能误用后来一次普通扫描。
        let historical;
        let source = if report_id == id && scan.is_some_and(|s| s.at == r.at) {
            scan
        } else {
            historical = read_scan(db, &report_id, r.at, true)?;
            historical.as_ref().filter(|s| s.at == r.at)
        };
        if let Some(source) = source {
            let base = match r.base {
                Some(at) => read_scan(db, &report_id, at, true)?.filter(|s| s.at == at),
                None => None,
            };
            r.actions = Some(cleanup::actions(source, base.as_ref(), scope));
        }
        r.legacy = true;
    }
    Ok((Some(r), Some(scope.into())))
}

#[tauri::command]
pub async fn disk_detail(app: AppHandle, path: String) -> Result<Detail> {
    let (drive, path) = scan::scope(&path)?;
    let db = connect(&app)?;
    let c = config(&db, &drive)?;
    let id = key(&drive, &path);
    let scan = read_scan(&db, &id, 0, false)?;
    let (report, report_path) = report_for(&db, &drive, &path, scan.as_ref())?;
    let activity = app.state::<Disk>().active.lock().unwrap().clone();
    Ok(Detail {
        drive,
        path,
        rule: c.rule,
        checked: c.checked,
        alert: c.alert,
        scan,
        report,
        report_path,
        activity,
    })
}

#[tauri::command]
pub async fn disk_settings(app: AppHandle, path: String, rule: Rule) -> Result<()> {
    if !rule.valid() {
        return Err("请检查两个时间和 1 到 100 的报警阈值。".into());
    }
    let drive = scan::volume(Path::new(&path))?;
    let disk = app.state::<Disk>();
    let _guard = disk.config.lock().unwrap();
    let db = connect(&app)?;
    let mut c = config(&db, &drive)?;
    if !rule.enabled || c.rule.threshold != rule.threshold {
        c.alert = false;
        c.last_auto = 0
    }
    c.rule = rule;
    save_config(&db, &drive, &c)?;
    disk.waiting.store(true, Ordering::Relaxed);
    if !c.rule.enabled || !c.rule.auto {
        if disk
            .active
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|a| a.scheduled && a.path == drive.root)
        {
            disk.cancel.store(true, Ordering::Relaxed);
        }
    }
    Ok(())
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

fn progress(app: &AppHandle, phase: &str, count: u64) {
    let disk = app.state::<Disk>();
    if let Some(task) = disk.active.lock().unwrap().as_mut() {
        task.phase = phase.into();
        task.count = count;
        let _ = app.emit("disk-progress", &*task);
    };
}

fn execute(app: &AppHandle, v: &Volume, path: &str, analyze: bool, scheduled: bool) -> Result<()> {
    let state = app.state::<Disk>();
    let scan = scan::scan(Path::new(path), &state.cancel, |n| progress(app, "scan", n))?;
    if state.cancel.load(Ordering::Relaxed) {
        return Err("扫描已停止".into());
    }
    if scan::volume(Path::new(path))?.serial != v.serial {
        return Err("磁盘已更换，请重新扫描。".into());
    }
    let mut db = connect(app)?;
    let id = key(v, path);
    let base = if analyze {
        read_scan(&db, &id, scan.at - 7 * DAY, true)?
    } else {
        None
    };
    save_scan(&mut db, &id, &scan)?;
    if !analyze {
        return Ok(());
    }
    progress(app, "codex", scan.count);
    let mut report = Report::new(&scan, base.as_ref(), v, path, !scheduled);
    if state.cancel.load(Ordering::Relaxed) {
        return Err("分析已停止".into());
    }
    let workspace = app
        .path()
        .app_local_data_dir()
        .map_err(db_err)?
        .join("disk-review");
    if let Err(message) = analysis::ANALYZE(&mut report, &state.cancel, &workspace) {
        if state.cancel.load(Ordering::Relaxed) {
            return Err("分析已停止".into());
        }
        report.error = Some(message);
    }
    let err = report.error.clone();
    db.execute(
        "INSERT OR REPLACE INTO reports VALUES(?,?)",
        params![id, serde_json::to_string(&report).map_err(db_err)?],
    )
    .map_err(db_err)?;
    err.map_or(Ok(()), Err)
}

fn start(app: &AppHandle, v: Volume, path: String, analyze: bool, scheduled: bool) -> Result<()> {
    let disk = app.state::<Disk>();
    let mut active = disk.active.lock().unwrap();
    if disk.closing.load(Ordering::Relaxed) || active.is_some() {
        return Err("已有磁盘任务正在运行。".into());
    }
    disk.cancel.store(false, Ordering::Relaxed);
    let task = Activity {
        path: path.clone(),
        phase: "scan".into(),
        count: 0,
        scheduled,
    };
    *active = Some(task.clone());
    let _ = app.emit("disk-progress", task);
    let app = app.clone();
    std::thread::spawn(move || {
        let result = execute(&app, &v, &path, analyze, scheduled);
        let state = app.state::<Disk>();
        let cancelled = state.cancel.load(Ordering::Relaxed);
        *state.active.lock().unwrap() = None;
        let message = match &result {
            Ok(()) if analyze => "Codex 分析完成，请在磁盘占用页查看报告。",
            Ok(()) => "扫描完成",
            Err(e) => e.as_str(),
        };
        if !cancelled && (analyze || scheduled && result.is_err()) {
            notify(&app, &format!("{} 盘空间检查", &v.root[..1]), message);
        }
        let _ = app.emit(
            "disk-done",
            serde_json::json!({"path":path,"message":message,"ok":result.is_ok()}),
        );
    });
    Ok(())
}
#[tauri::command]
pub async fn disk_start(app: AppHandle, path: String, analyze: bool) -> Result<()> {
    let (v, path) = scan::scope(&path)?;
    let state = app.state::<Disk>();
    let _guard = state.config.lock().unwrap();
    start(&app, v, path, analyze, false)
}

#[tauri::command]
pub fn disk_stop(state: State<'_, Disk>) {
    state.cancel.store(true, Ordering::Relaxed);
}

pub fn shutdown(state: State<'_, Disk>) {
    state.closing.store(true, Ordering::Relaxed);
    for _ in 0..40 {
        if state.active.lock().unwrap().is_none() {
            break;
        }
        state.cancel.store(true, Ordering::Relaxed);
        std::thread::sleep(Duration::from_millis(25));
    }
}
#[tauri::command]
pub fn disk_thread(thread: String) -> Result<()> {
    let id = uuid::Uuid::parse_str(&thread).map_err(|_| "会话编号无效。")?;
    let url: Vec<_> = format!("codex://threads/{id}")
        .encode_utf16()
        .chain([0])
        .collect();
    let handle = unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            std::ptr::null_mut(),
            std::ptr::null(),
            url.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            1,
        )
    };
    if handle as isize <= 32 {
        return Err("无法打开会话，请检查 Codex 桌面版。".into());
    }
    Ok(())
}

fn tick(app: &AppHandle) -> Result<()> {
    let state = app.state::<Disk>();
    let _guard = state.config.lock().unwrap();
    let db = connect(app)?;
    let now = Local::now();
    let mut st = db.prepare("SELECT id,body FROM rules").map_err(db_err)?;
    let rules = st
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(db_err)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(db_err)?;
    let mut monitoring = false;
    for (id, body) in rules {
        let mut c: Config = serde_json::from_str(&body).map_err(db_err)?;
        monitoring |= c.rule.enabled;
        let Some((slot, morning)) = c.due(now) else {
            continue;
        };
        let Some((_, root)) = id.split_once(':') else {
            continue;
        };
        if c.rule.auto && state.active.lock().unwrap().is_some() {
            continue;
        }
        let Ok(drive) = scan::volume(Path::new(root)) else {
            continue;
        };
        if key(&drive, &drive.root) != id {
            continue;
        }
        let analyze = c.check(&drive, now.timestamp_millis());
        // 上午保留日快照。单扫描器忙时，补查窗口内继续等待。
        if analyze {
            c.last_auto = c.checked
        }
        c.slot = slot;
        save_config(&db, &drive, &c)?;
        if c.alert {
            let msg = format!(
                "已用 {:.1}%，达到 {}% 报警阈值。{}",
                drive.used as f64 * 100.0 / drive.total as f64,
                c.rule.threshold,
                if analyze {
                    "正在扫描并请求 Codex 分析。"
                } else {
                    "请打开磁盘占用页查看。"
                }
            );
            notify(app, &format!("{} 盘空间报警", &root[..1]), &msg);
        }
        let _ = app.emit("disk-checked", root);
        if c.rule.auto && (analyze || morning) {
            start(app, drive, root.into(), analyze, true)?;
        }
    }
    state.waiting.store(monitoring, Ordering::Relaxed);
    Ok(())
}
pub fn setup(app: &AppHandle) {
    app.state::<Disk>().waiting.store(true, Ordering::Relaxed);
    let app = app.clone();
    std::thread::spawn(move || loop {
        if app.state::<Disk>().waiting.load(Ordering::Relaxed) && tick(&app).is_err() {
            let _ = app.emit("disk-error", "无法执行磁盘定时检查，请检查本地存储。");
        }
        std::thread::sleep(Duration::from_secs(30));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    fn volume() -> Volume {
        Volume {
            root: "C:\\".into(),
            serial: 999,
            total: 1000,
            used: 900,
        }
    }

    #[test]
    fn two_daily_slots_and_cooldown() {
        let mut c = Config::default();
        let at = |h, m| Local.with_ymd_and_hms(2026, 10, 15, h, m, 0).unwrap();
        assert!(c.rule.valid() && c.due(at(10, 0)).is_none());
        c.rule.enabled = true;
        assert!(c.due(at(9, 59)).is_none());
        let (slot, morning) = c.due(at(10, 0)).unwrap();
        assert!(morning);
        c.slot = slot;
        assert!(c.due(at(10, 1)).is_none());
        assert!(!c.due(at(14, 0)).unwrap().1);
        assert!(c.due(at(14, 30)).is_none());
        let mut v = volume();
        assert!(!c.check(&v, 10 * DAY) && c.alert);
        c.rule.auto = true;
        assert!(c.check(&v, 10 * DAY));
        c.last_auto = c.checked;
        assert!(!c.check(&v, 10 * DAY + 60_000));
        assert!(c.check(&v, 11 * DAY));
        v.used = 899;
        assert!(!c.check(&v, 11 * DAY) && !c.alert);
        c.rule.morning = "13:00".into();
        assert!(!c.rule.valid());
    }
    #[test]
    fn recover_legacy_checklist_from_exact_scope_and_timestamp() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = open_db(&tmp.path().join("legacy.sqlite3")).unwrap();
        let v = volume();
        let scope = r"C:\workspace";
        let id = key(&v, scope);
        let body = serde_json::json!({"at":2,"base":1,"manual":true,"percent":82.1,"rows":[],
            "text":"旧版回复","error":null,"thread":null})
        .to_string();
        db.execute("INSERT INTO reports VALUES(?,?)", params![id, body])
            .unwrap();
        for at in 1..=3 {
            let scan = Scan {
                at,
                dirs: vec![(
                    100 * at as u64,
                    r"C:\workspace\target\debug\incremental".into(),
                )],
                ..Default::default()
            };
            save_scan(&mut db, &id, &scan).unwrap();
        }
        let (report, path) = report_for(&db, &v, &v.root, None).unwrap();
        assert_eq!(path.as_deref(), Some(scope));
        let report = report.unwrap();
        assert!(report.legacy);
        let actions = report.actions.unwrap();
        assert_eq!((actions[0].size, actions[0].before), (200, Some(100)));
        assert!(report_for(&db, &v, r"C:\other", None).unwrap().0.is_none());
        let other = Volume {
            serial: 99,
            ..v.clone()
        };
        assert!(report_for(&db, &other, &v.root, None).unwrap().0.is_none());
        db.execute("DELETE FROM scans WHERE at=2", []).unwrap();
        assert!(report_for(&db, &v, &v.root, None)
            .unwrap()
            .0
            .unwrap()
            .actions
            .is_none());
        assert_eq!(
            db.query_row("SELECT body FROM reports", [], |r| r.get::<_, String>(0))
                .unwrap(),
            body
        );
    }

    #[test]
    fn persistent_history_is_bounded_and_volume_specific() {
        let tmp = tempfile::tempdir().unwrap();
        let dbpath = tmp.path().join("test.sqlite3");
        let mut db = open_db(&dbpath).unwrap();
        let v = volume();
        let c = Config {
            slot: "2026-10-15 14:00".into(),
            ..Default::default()
        };
        save_config(&db, &v, &c).unwrap();
        let id = key(&v, &v.root);
        for n in 1..=21 {
            save_scan(
                &mut db,
                &id,
                &Scan {
                    at: n,
                    size: n as u64,
                    ..Default::default()
                },
            )
            .unwrap();
        }
        drop(db);
        let db = open_db(&dbpath).unwrap();
        assert_eq!(config(&db, &v).unwrap().slot, c.slot);
        assert_eq!(read_scan(&db, &id, 0, true).unwrap().unwrap().size, 6);
        assert_eq!(read_scan(&db, &id, 0, false).unwrap().unwrap().size, 21);
        assert!(read_scan(&db, &id, 22, true).unwrap().is_none());
        assert!(read_scan(&db, "another", 0, false).unwrap().is_none());
    }
}
