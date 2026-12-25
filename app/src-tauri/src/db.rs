use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use serde_json::{json, Value as V};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Emitter, Manager};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const FILE: &str = "sticky-tips.sqlite3";
const OLD: &str = "sticky-tips.json";
const LISTS: [&str; 8] = [
    "todos",
    "bookmarks",
    "commands",
    "paths",
    "prompts",
    "reminders",
    "symbolGroups",
    "launchProjects",
];
pub fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
pub fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
#[derive(Default)]
pub struct Store(pub Mutex<()>);
pub struct Db {
    pub sql: Connection,
    pub profile: Connection,
    pub uid: String,
    pub dir: PathBuf,
}
fn check(c: &Connection) -> Result<()> {
    c.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL; PRAGMA trusted_schema=OFF;")?;
    if c.query_row("PRAGMA user_version", [], |r| r.get::<_, i32>(0))? != 1 {
        return Err("数据库版本不兼容".into());
    }
    Ok(())
}
fn verify(c: &Connection) -> Result<()> {
    if c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))? != "ok"
        || c.prepare("PRAGMA foreign_key_check")?.exists([])?
    {
        return Err("数据库完整性检查失败".into());
    }
    Ok(())
}
fn profile(root: &Path) -> Result<Connection> {
    fs::create_dir_all(root)?;
    let path = root.join("profile.sqlite3");
    let new = !path.try_exists()?;
    if new && root.join("binding.sqlite3").try_exists()? {
        let saved = Connection::open_with_flags(
            root.join("binding.sqlite3"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        verify(&saved)?;
        saved.backup("main", &path, None)?;
    }
    let c = Connection::open(path)?;
    if new && !root.join("binding.sqlite3").try_exists()? {
        c.execute_batch("BEGIN; CREATE TABLE active(singleton INTEGER PRIMARY KEY CHECK(singleton=1),dir TEXT,uid TEXT);
 CREATE TABLE clients(uid TEXT,name TEXT,policy TEXT,PRIMARY KEY(uid,name));
 CREATE TABLE service(uid TEXT PRIMARY KEY,enabled INTEGER); PRAGMA user_version=1;COMMIT;")?;
    }
    check(&c)?;
    Ok(c)
}
fn bind(p: &Connection, root: &Path, dir: &Path, uid: &str) -> Result<()> {
    // Both files are in the same local directory and use rollback journals.
    // Commit the recovery pointer and the active binding together.
    let recovery = root.join("binding.sqlite3");
    p.execute(
        "ATTACH DATABASE ? AS recovery",
        [recovery.to_str().ok_or("目录编码错误")?],
    )?;
    let t = p.unchecked_transaction()?;
    t.execute(
        "INSERT OR REPLACE INTO active VALUES(1,?,?)",
        params![dir.to_str().ok_or("目录编码错误")?, uid],
    )?;
    t.execute_batch("CREATE TABLE IF NOT EXISTS recovery.active(singleton INTEGER PRIMARY KEY CHECK(singleton=1),dir TEXT,uid TEXT);
    CREATE TABLE IF NOT EXISTS recovery.clients(uid TEXT,name TEXT,policy TEXT,PRIMARY KEY(uid,name));
    CREATE TABLE IF NOT EXISTS recovery.service(uid TEXT PRIMARY KEY,enabled INTEGER);
    DELETE FROM recovery.active; INSERT INTO recovery.active SELECT * FROM main.active;
    DELETE FROM recovery.clients; DELETE FROM recovery.service; PRAGMA recovery.user_version=1;")?;
    t.execute("UPDATE service SET enabled=0", [])?;
    t.execute("DELETE FROM clients", [])?;
    t.commit()?;
    Ok(())
}
fn schema(c: &Connection, uid: &str, source: &str) -> Result<()> {
    c.execute_batch("PRAGMA user_version=1;
 CREATE TABLE store_meta(uid TEXT PRIMARY KEY,seq INTEGER NOT NULL);
 CREATE TABLE migration_log(source TEXT, migrated INTEGER, missing_symbols INTEGER DEFAULT 0);
 CREATE TABLE records(kind TEXT,id TEXT,pos INTEGER,revision INTEGER,body TEXT NOT NULL CHECK(json_valid(body)),PRIMARY KEY(kind,id));
 CREATE INDEX listing ON records(kind,pos);
 CREATE INDEX categories ON records(kind,json_extract(body,'$.category'));
 CREATE INDEX ordering ON records(kind,json_extract(body,'$.completed'),json_extract(body,'$.pinned'),json_extract(body,'$.order'));
 CREATE TABLE change_log(seq INTEGER,client TEXT,kind TEXT,id TEXT,action TEXT,at INTEGER,revision INTEGER);
 CREATE TABLE request_results(client TEXT,key TEXT,digest TEXT,result TEXT,PRIMARY KEY(client,key));
 CREATE TABLE trash(kind TEXT,id TEXT,pos INTEGER,revision INTEGER,body TEXT,removed INTEGER,PRIMARY KEY(kind,id));")?;
    c.execute("INSERT INTO store_meta VALUES(?,0)", [uid])?;
    c.execute(
        "INSERT INTO migration_log(source,migrated) VALUES(?,?)",
        params![source, now()],
    )?;
    Ok(())
}
pub fn seq(c: &Connection) -> Result<i64> {
    Ok(c.query_row("SELECT seq FROM store_meta", [], |r| r.get(0))?)
}
pub fn read(c: &Connection) -> Result<V> {
    read_records(c, None)
}
fn read_records(c: &Connection, mut versions: Option<&mut V>) -> Result<V> {
    let mut data = json!({"version":1});
    for key in LISTS {
        data[key] = json!([])
    }
    let mut q = c.prepare("SELECT kind,body,id,revision FROM records ORDER BY kind,pos,rowid")?;
    let mut rows = q.query([])?;
    while let Some(row) = rows.next()? {
        let k = row.get_ref(0)?.as_str()?;
        let item = serde_json::from_str::<V>(row.get_ref(1)?.as_str()?)?;
        if let Some(map) = versions.as_deref_mut() {
            map[k][row.get_ref(2)?.as_str()?] = json!(row.get::<_, i64>(3)?);
        }
        if LISTS.contains(&k) {
            data[k].as_array_mut().unwrap().push(item)
        } else {
            data[k] = item
        }
    }
    if data["settings"].is_null() {
        if c.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0))? != 0 {
            return Err("设置缺失，拒绝覆盖".into());
        }
        return Ok(V::Null);
    }
    Ok(data)
}
fn import(c: &Connection, mut data: V) -> Result<()> {
    super::storage::validate(&data)?;
    if data.get("symbolGroups").is_none() {
        c.execute("UPDATE migration_log SET missing_symbols=1", [])?;
    }
    for (key, value) in data.as_object_mut().ok_or("数据结构无效")? {
        if key == "version" {
            continue;
        }
        if key == "settings" || key == "git" {
            if !value.is_object() {
                return Err(format!("字段 {key} 不是对象").into());
            }
            c.execute(
                "INSERT INTO records VALUES(?,'',0,1,?)",
                params![key, value.to_string()],
            )?;
        } else if LISTS.contains(&key.as_str()) {
            for (i, row) in value.as_array().ok_or("记录列表无效")?.iter().enumerate() {
                let ident = row["id"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("{key}[{i}].id 无效"))?;
                if super::tools::KINDS.iter().any(|(_, kind)| key == kind) {
                    super::tools::validate(key, row).map_err(|e| format!("{key}[{i}] {e}"))?
                }
                c.execute(
                    "INSERT INTO records VALUES(?,?,?,1,?)",
                    params![key, ident, i, row.to_string()],
                )
                .map_err(|_| format!("{key}[{i}] 导入失败，请检查重复 ID"))?;
            }
        } else {
            return Err(format!("未知数据字段 {key}").into());
        }
    }
    for k in LISTS {
        if data.get(k).is_none() {
            data[k] = json!([])
        }
    }
    if read(c)? != data {
        return Err("迁移回读不一致".into());
    }
    Ok(())
}
fn build(dir: &Path, copy: Option<&Connection>) -> Result<()> {
    let legacy = dir.join(OLD);
    let bytes = if legacy.try_exists()? {
        Some(fs::read(&legacy)?)
    } else {
        None
    };
    let source = bytes.as_deref().map(hash).unwrap_or_default();
    let tmp = tempfile::Builder::new()
        .prefix("sticky-import-")
        .tempfile_in(dir)?
        .into_temp_path();
    let uid = id();
    if let Some(raw) = bytes {
        let backup = dir.join(format!("sticky-tips.{source}.bak"));
        if !backup.try_exists()? {
            let mut f = tempfile::NamedTempFile::new_in(dir)?;
            std::io::Write::write_all(&mut f, &raw)?;
            f.as_file().sync_all()?;
            f.persist_noclobber(&backup)?;
            let mut perm = fs::metadata(&backup)?.permissions();
            perm.set_readonly(true);
            fs::set_permissions(&backup, perm)?;
        }
        if hash(&fs::read(backup)?) != source {
            return Err("旧数据备份校验失败".into());
        }
        let mut c = Connection::open(&tmp)?;
        let t = c.transaction()?;
        schema(&t, &uid, &source)?;
        import(&t, serde_json::from_slice(&raw)?)?;
        t.commit()?;
    } else if let Some(c) = copy {
        c.backup("main", &tmp, None)?;
        let db = Connection::open(&tmp)?;
        db.execute("UPDATE store_meta SET uid=?", [uid])?;
        db.execute_batch("DELETE FROM request_results;")?;
        if read(c)? != read(&db)? {
            return Err("复制校验失败".into());
        }
    } else {
        schema(&Connection::open(&tmp)?, &uid, "")?
    }
    verify(&Connection::open(&tmp)?)?;
    if !source.is_empty() && hash(&fs::read(legacy)?) != source {
        return Err("旧文件已更新，请重试".into());
    }
    tmp.persist_noclobber(dir.join(FILE))?;
    Ok(())
}
impl Db {
    pub fn open(root: &Path) -> Result<Self> {
        Self::connect(root, None)
    }

    // 指定目标时只打开候选库，切换和备份恢复统一由 activate 完成绑定。
    fn connect(root: &Path, target: Option<&Path>) -> Result<Self> {
        let p = profile(root)?;
        let active: Option<(String, String)> = p
            .query_row("SELECT dir,uid FROM active", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        let dir = if let Some(target) = target {
            target.to_path_buf()
        } else if let Some((ref dir, _)) = active {
            PathBuf::from(dir)
        } else {
            let location = root.join("data-location.json");
            if location.try_exists()? {
                serde_json::from_slice(&fs::read(location)?)?
            } else {
                root.to_owned()
            }
        };
        if !dir.is_absolute() || !dir.is_dir() {
            return Err("数据目录不可用，请重新挂载后重试".into());
        }
        let path = dir.join(FILE);
        let expected = active.as_ref().filter(|_| target.is_none());
        if !path.try_exists()? {
            if expected.is_some()
                || target.is_none() && dir != root && !dir.join(OLD).try_exists()?
            {
                return Err("活动数据库缺失，禁止自动重建，请恢复备份".into());
            }
            let old = if target.is_some() {
                Some(Self::open(root)?)
            } else {
                None
            };
            build(&dir, old.as_ref().map(|db| &db.sql))?;
        }
        let sql = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        check(&sql)?;
        let uid: String = sql.query_row("SELECT uid FROM store_meta", [], |r| r.get(0))?;
        let db = Self {
            sql,
            profile: p,
            uid,
            dir,
        };
        if let Some((_, expected)) = expected {
            if expected != &db.uid {
                return Err("数据库标识不匹配".into());
            }
        } else if target.is_none() {
            db.preflight()?;
            bind(&db.profile, root, &db.dir, &db.uid)?;
        }
        Ok(db)
    }

    fn preflight(&self) -> Result<V> {
        verify(&self.sql)?;
        // integrity_check 不校验应用所需的表、列和初始记录。
        for query in [
            "SELECT seq,client,kind,id,action,at,revision FROM change_log",
            "SELECT client,key,digest,result FROM request_results",
            "SELECT kind,id,pos,revision,body,removed FROM trash",
        ] {
            self.sql.prepare(query)?;
        }
        let snapshot = self.snapshot()?;
        let data = &snapshot["data"];
        if !data.is_null() {
            super::storage::validate(data)?;
            for (_, kind) in super::tools::KINDS {
                for row in data[kind].as_array().ok_or("记录列表无效")? {
                    super::tools::validate(kind, row)?;
                }
            }
        }
        Ok(snapshot)
    }

    #[cfg(test)]
    pub(crate) fn activate_for_test(root: &Path, directory: &Path) -> Result<Self> {
        Self::activate(root, directory)?;
        Self::open(root)
    }

    fn activate(root: &Path, directory: &Path) -> Result<(V, Vec<crate::reminder::Reminder>)> {
        let db = Self::connect(root, Some(directory))?;
        let snapshot = db.preflight()?;
        if snapshot["data"].is_null() {
            return Err("目标库未初始化，已保留原库".into());
        }
        let reminders = serde_json::from_value(snapshot["data"]["reminders"].clone())?;
        // 最后一个可能失败的步骤。活动目录、恢复指针和授权在同一事务内更新。
        bind(&db.profile, root, &db.dir, &db.uid)?;
        Ok((snapshot, reminders))
    }

    pub fn snapshot(&self) -> Result<V> {
        let mut versions = json!({});
        let mut data = read_records(&self.sql, Some(&mut versions))?;
        let missing_symbols: bool =
            self.sql
                .query_row("SELECT missing_symbols FROM migration_log", [], |r| {
                    r.get(0)
                })?;
        if !data.is_null() {
            if missing_symbols {
                data.as_object_mut().unwrap().remove("symbolGroups");
            }
            let settings = data["settings"].as_object_mut().ok_or("窗口设置无效")?;
            for (key, default) in [
                ("theme", json!("dark")),
                ("globalHotkey", json!("Alt+Space")),
                ("alwaysOnTop", json!(true)),
                ("dockEdgeHide", json!(true)),
                ("autoHideAfterCopy", json!(false)),
                ("opacity", json!(1)),
            ] {
                let value = settings.entry(key).or_insert_with(|| default.clone());
                if std::mem::discriminant(value) != std::mem::discriminant(&default) {
                    return Err(format!("窗口设置 {key} 类型无效").into());
                }
            }
            if !matches!(
                settings["theme"].as_str(),
                Some("dark" | "light" | "system")
            ) {
                return Err("窗口主题无效".into());
            }
        }
        let mut snapshot = json!({"resumeReading":crate::reading::should_resume(&self.sql)?,
            "dataDir":self.dir,"uid":self.uid,"seq":seq(&self.sql)?});
        snapshot["data"] = data;
        snapshot["versions"] = versions;
        Ok(snapshot)
    }
}
pub fn run<T>(app: &AppHandle, f: impl FnOnce(&Db) -> Result<T>) -> std::result::Result<T, String> {
    let store = app.state::<Store>();
    let _guard = store.0.lock().map_err(|_| "数据库锁异常")?;
    let root = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    Db::open(&root)
        .and_then(|db| f(&db))
        .map_err(|e| e.to_string())
}
fn todo_to_reminder(v: &V) -> Option<crate::reminder::Reminder> {
    let alarm = v.get("alarm")?;
    if !alarm["enabled"].as_bool().unwrap_or(false) {
        return None;
    }
    if v["completed"].as_bool().unwrap_or(false) {
        return None;
    }
    let time = alarm["time"].as_str()?.trim().to_owned();
    if time.is_empty() {
        return None;
    }
    let id = v["id"].as_str()?.to_owned();
    let label = v["title"].as_str().unwrap_or_default().to_owned();
    let todo_rule: Option<crate::schedule::TodoRepeatRule> = v
        .get("repeat")
        .and_then(|r| serde_json::from_value(r.clone()).ok());
    let repeat_kind = match todo_rule.as_ref().map(|r| r.freq.as_str()) {
        Some("none") | None => "once".to_owned(),
        Some("monthly") => "monthly".to_owned(),
        Some(_) => "daily".to_owned(),
    };
    let date = v["onceDate"].as_str().unwrap_or_default().to_owned();
    Some(crate::reminder::Reminder {
        id,
        label,
        time,
        days: Vec::new(),
        month_days: Vec::new(),
        month_end: false,
        repeat: repeat_kind,
        date,
        enabled: true,
        last_fired_at: v["lastFiredAt"].as_i64().unwrap_or(0),
        updated_at: v["updatedAt"].as_i64().unwrap_or(0),
        todo_rule,
        is_todo: true,
    })
}
fn read_reminders(sql: &Connection) -> Result<Vec<crate::reminder::Reminder>> {
    let mut query =
        sql.prepare("SELECT body FROM records WHERE kind='reminders' ORDER BY pos,rowid")?;
    let mut rows = query.query([])?;
    let mut items = Vec::new();
    while let Some(row) = rows.next()? {
        items.push(serde_json::from_str(row.get_ref(0)?.as_str()?)?);
    }
    let mut todo_query =
        sql.prepare("SELECT body FROM records WHERE kind='todos' ORDER BY pos,rowid")?;
    let mut todo_rows = todo_query.query([])?;
    while let Some(row) = todo_rows.next()? {
        if let Ok(v) = serde_json::from_str::<V>(row.get_ref(0)?.as_str()?) {
            if let Some(rem) = todo_to_reminder(&v) {
                items.push(rem);
            }
        }
    }
    Ok(items)
}
fn refresh(app: &AppHandle, db: &Db) -> Result<()> {
    crate::reminder::sync_reminders(app.state(), read_reminders(&db.sql)?)?;
    Ok(())
}
pub fn changed(app: &AppHandle, db: &Db) {
    if refresh(app, db).is_err() {
        let _ = app.emit("schedule-error", ());
    }
    let _ = app.emit(
        "data-changed",
        json!({"uid":db.uid,"seq":seq(&db.sql).ok()}),
    );
}
#[tauri::command]
pub fn load_data(app: AppHandle) -> std::result::Result<V, String> {
    run(&app, |db| {
        let snapshot = db.snapshot()?;
        if !snapshot["data"].is_null() {
            let mut items: Vec<crate::reminder::Reminder> =
                serde::Deserialize::deserialize(&snapshot["data"]["reminders"])?;
            if let Some(todos) = snapshot["data"]["todos"].as_array() {
                for todo in todos {
                    if let Some(rem) = todo_to_reminder(todo) {
                        items.push(rem);
                    }
                }
            }
            crate::reminder::sync_reminders(app.state(), items)?;
        }
        Ok(snapshot)
    })
}
fn activate_directory(app: &AppHandle, root: &Path, directory: &Path) -> Result<V> {
    let (snapshot, items) = Db::activate(root, directory)?;
    app.state::<crate::reminder::Reminders>().reset(items);
    Ok(snapshot)
}
#[tauri::command]
pub fn change_data_directory(
    app: AppHandle,
    directory: PathBuf,
    uid: String,
) -> std::result::Result<V, String> {
    run(&app, |db| {
        if uid != db.uid {
            return Err("目录已变化".into());
        }
        activate_directory(&app, &app.path().app_local_data_dir()?, &directory)
    })
}
#[tauri::command]
pub fn apply_changes(
    app: AppHandle,
    uid: String,
    changes: Vec<V>,
) -> std::result::Result<V, String> {
    run(&app, |db| {
        if db.uid != uid {
            return Err("目录已变化".into());
        }
        let t = db.sql.unchecked_transaction()?;
        let mut reminders_changed = false;
        for change in changes {
            let kind = change["kind"].as_str().ok_or("类型错误")?;
            reminders_changed |= kind == "reminders" || kind == "todos";
            let key = change["key"].as_str().ok_or("键错误")?;
            let v = &change["value"];
            if !LISTS.contains(&kind) && kind != "settings" && kind != "git" {
                return Err("类型错误".into());
            }
            if kind == "symbolGroups" {
                t.execute("UPDATE migration_log SET missing_symbols=0", [])?;
            }
            let rev = change["revision"].as_i64().unwrap_or(0);
            let n = if v.is_null() {
                t.execute(
                    "DELETE FROM records WHERE kind=? AND id=? AND revision=?",
                    params![kind, key, rev],
                )?
            } else {
                if !v.is_object() || LISTS.contains(&kind) && v["id"] != key {
                    return Err("无效记录".into());
                }
                if kind == "launchProjects" {
                    super::launcher::validate(v)?;
                } else if kind == "reminders" {
                    super::tools::validate(kind, v)?
                }
                let pos = change["pos"].as_i64().unwrap_or(0);
                if rev == 0 {
                    t.execute(
                        "INSERT OR IGNORE INTO records VALUES(?,?,?,1,?)",
                        params![kind, key, pos, v.to_string()],
                    )?
                } else {
                    t.execute("UPDATE records SET body=?,pos=?,revision=revision+1 WHERE kind=? AND id=? AND revision=?",params![v.to_string(),pos,kind,key,rev])?
                }
            };
            if n != 1 {
                return Err("CONFLICT：记录已被其他客户端修改，草稿已保留".into());
            }
        }
        t.execute("UPDATE store_meta SET seq=seq+1", [])?;
        let n = seq(&t)?;
        // 只在提醒变更时读取新计划，事务成功后再更新调度器。
        let reminders = reminders_changed.then(|| read_reminders(&t)).transpose()?;
        t.commit()?;
        if let Some(items) = reminders {
            crate::reminder::sync_reminders(app.state(), items)?;
        }
        Ok(json!(n))
    })
}

fn persist_firing(db: &Db, item: &crate::reminder::Reminder, fired_at: i64) -> Result<()> {
    let t = db.sql.unchecked_transaction()?;
    if item.is_todo {
        let body: String = t.query_row(
            "SELECT body FROM records WHERE kind='todos' AND id=?",
            [&item.id],
            |row| row.get(0),
        )?;
        let value: V = serde_json::from_str(&body)?;
        if todo_to_reminder(&value).as_ref() != Some(item) {
            return Err("待办提醒已变化".into());
        }
        t.execute(
            "UPDATE records SET body=json_set(body,'$.lastFiredAt',?),revision=revision+1
             WHERE kind='todos' AND id=?",
            params![fired_at, item.id],
        )?;
    } else {
        // 轮询与写入之间可能发生改期、停用或其他更新。核对完整计划和上次触发时间。
        let body: String = t.query_row(
            "SELECT body FROM records WHERE kind='reminders' AND id=?",
            [&item.id],
            |row| row.get(0),
        )?;
        if serde_json::from_str::<crate::reminder::Reminder>(&body)? != *item {
            return Err("提醒已变化".into());
        }
        t.execute(
            "UPDATE records SET body=json_set(body,'$.lastFiredAt',?),revision=revision+1
             WHERE kind='reminders' AND id=?",
            params![fired_at, item.id],
        )?;
    }
    t.execute("UPDATE store_meta SET seq=seq+1", [])?;
    t.commit()?;
    Ok(())
}

pub fn record_firing(
    app: &AppHandle,
    item: &crate::reminder::Reminder,
    fired_at: i64,
) -> std::result::Result<(), String> {
    run(app, |db| {
        persist_firing(db, item, fired_at)?;
        changed(app, db);
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::call;
    fn legacy() -> V {
        json!({"version":1,"todos":[],"bookmarks":[],"prompts":[],"settings":{"tabs":[{"id":"path","visible":true},{"id":"todo","visible":false}]},"paths":[{"id":"p","title":"项目","content":"D:\\中文 路径","category":"仅本机","useCount":2,"pinned":true,"updatedAt":1,"order":0}]})
    }
    #[test]
    fn migration_and_recovery() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let data = legacy();
        fs::write(root.join(OLD), data.to_string())?;
        build(root, None)?; // 模拟改名成功但尚未绑定
        let db = Db::open(root)?;
        let after = read(&db.sql)?;
        for k in ["settings", "paths"] {
            assert_eq!(after[k], data[k])
        }
        assert_eq!(fs::read_to_string(root.join(OLD))?, data.to_string());
        let dest = tempfile::tempdir()?;
        let (snapshot, _) = Db::activate(root, dest.path())?;
        assert_ne!(db.uid, snapshot["uid"]);
        assert_eq!(snapshot["data"]["settings"]["globalHotkey"], "Alt+Space");
        assert_eq!(read(&Db::open(root)?.sql)?, after);
        drop(db);
        fs::rename(root.join("profile.sqlite3"), root.join("profile.old"))?;
        assert_eq!(Db::open(root)?.dir, dest.path());
        fs::rename(dest.path().join(FILE), dest.path().join("offline"))?;
        assert!(Db::open(root).is_err());
        assert!(!dest.path().join(FILE).exists());
        Ok(())
    }
    #[test]
    fn failed_switch_preserves_active_db_recovery_and_grants() -> Result<()> {
        let original = tempfile::tempdir()?;
        let root = original.path();
        fs::write(root.join(OLD), legacy().to_string())?;
        let db = Db::open(root)?;
        db.profile
            .execute("INSERT INTO service VALUES(?,1)", [&db.uid])?;
        db.profile
            .execute("INSERT INTO clients VALUES(?,'agent','{}')", [&db.uid])?;
        for damage in [
            "DROP TABLE migration_log",
            "DELETE FROM migration_log",
            "DROP TABLE trash",
            "UPDATE records SET body='{}' WHERE kind='paths'",
            r#"UPDATE records SET body='{"theme":false}' WHERE kind='settings'"#,
        ] {
            let dest = backup(&db, root)?;
            Connection::open(dest.join(FILE))?.execute_batch(damage)?;
            assert!(Db::activate(root, &dest).is_err(), "{damage}");
            let reopened = Db::open(root)?;
            assert_eq!(reopened.uid, db.uid);
            assert_eq!(reopened.dir, root);
            assert_eq!(reopened.snapshot()?, db.snapshot()?);
            let recovery = Connection::open(root.join("binding.sqlite3"))?;
            assert_eq!(
                recovery.query_row("SELECT uid FROM active", [], |r| r.get::<_, String>(0))?,
                db.uid
            );
            assert_eq!(
                reopened.profile.query_row(
                    "SELECT enabled FROM service JOIN clients USING(uid)",
                    [],
                    |r| r.get::<_, i64>(0)
                )?,
                1
            );
        }
        call(
            &db,
            "agent",
            &json!({"todo":2}),
            "tips_create",
            json!({"module":"todo","requestId":"after","data":{"title":"still writable"}}),
        )?;
        let dest = tempfile::tempdir()?;
        // 让绑定事务的最后一步失败，之前写入的目录和授权状态也必须一起回滚。
        db.profile.execute_batch(
            "CREATE TRIGGER fail_reset BEFORE DELETE ON clients
            BEGIN SELECT RAISE(ABORT,'reset failed'); END;",
        )?;
        assert!(Db::activate(root, dest.path()).is_err());
        assert_eq!(Db::open(root)?.uid, db.uid);
        assert_eq!(
            db.profile.query_row(
                "SELECT enabled FROM service JOIN clients USING(uid)",
                [],
                |r| r.get::<_, i64>(0)
            )?,
            1
        );
        let recovery = Connection::open(root.join("binding.sqlite3"))?;
        assert_eq!(
            recovery.query_row("SELECT uid FROM active", [], |r| r.get::<_, String>(0))?,
            db.uid
        );
        db.profile.execute_batch("DROP TRIGGER fail_reset")?;
        let (snapshot, _) = Db::activate(root, dest.path())?;
        assert_eq!(snapshot["data"]["todos"][0]["title"], "still writable");
        assert_eq!(Db::open(root)?.dir, dest.path());
        assert_eq!(
            db.profile
                .query_row("SELECT enabled FROM service", [], |r| r.get::<_, i64>(0))?,
            0
        );
        assert_eq!(
            db.profile
                .query_row("SELECT count(*) FROM clients", [], |r| r.get::<_, i64>(0))?,
            0
        );
        Ok(())
    }

    #[test]
    fn bad_import_never_replaces_data() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut data = legacy();
        data["todos"] = json!([{"id":"x"},{"id":"x"}]);
        fs::write(root.join(OLD), data.to_string())?;
        assert!(Db::open(root).is_err());
        assert!(!root.join(FILE).exists());
        assert_eq!(fs::read_to_string(root.join(OLD))?, data.to_string());
        Ok(())
    }
    #[test]
    fn revisions_retries_permissions_and_rollback() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        fs::write(root.join(OLD), legacy().to_string())?;
        let db = Db::open(root)?;
        let p = json!({"todo":3,"path":3});
        let exec = |name, a| call(&db, "a", &p, name, a);
        let create = json!({"module":"todo","requestId":"x","data":{"title":"task"}});
        let row = exec("tips_create", create.clone())?;
        assert_eq!(row, exec("tips_create", create)?);
        assert_eq!(exec("tips_search", json!({}))?["total"], 1);
        assert!(exec("tips_list", json!({"module":"path"})).is_err());
        let patch = json!({"requestId":"p","id":row["id"],"expectedRevision":1,"module":"todo","patch":{"title":"new"}});
        assert!(call(&db, "b", &json!({"todo":1}), "tips_update", patch.clone()).is_err());
        exec("tips_update", patch.clone())?;
        assert!(call(&db, "b", &p, "tips_update", patch).is_err());
        assert!(exec("tips_batch",json!({"requestId":"bad","operations":[{"action":"create","module":"todo","data":{"title":"rollback"}},{"action":"create","module":"command","data":{}}]})).is_err());
        assert_eq!(exec("tips_list", json!({"module":"todo"}))?["total"], 1);
        exec(
            "tips_delete",
            json!({"requestId":"del","module":"todo","expectedRevision":2,"id":row["id"]}),
        )?;
        assert_eq!(exec("tips_search", json!({}))?["total"], 0);
        Ok(())
    }
    #[test]
    fn failed_firing_can_retry_but_stale_candidates_cannot_overwrite() -> Result<()> {
        let root = tempfile::tempdir()?;
        fs::write(root.path().join(OLD), legacy().to_string())?;
        let db = Db::open(root.path())?;
        call(
            &db,
            "agent",
            &json!({"reminder":2}),
            "tips_create",
            json!({"module":"reminder","requestId":"one","data":{"label":"test","time":"07:30"}}),
        )?;
        let item: crate::reminder::Reminder =
            serde_json::from_value(read(&db.sql)?["reminders"][0].clone())?;
        assert_eq!(read_reminders(&db.sql)?, vec![item.clone()]);
        let initial = seq(&db.sql)?;
        db.sql.execute_batch(
            "CREATE TRIGGER fail_write BEFORE UPDATE ON store_meta
            BEGIN SELECT RAISE(ABORT,'write failed'); END;",
        )?;
        assert!(persist_firing(&db, &item, 100).is_err());
        assert_eq!(read(&db.sql)?["reminders"][0]["lastFiredAt"], 0);
        assert_eq!(seq(&db.sql)?, initial);
        db.sql.execute_batch("DROP TRIGGER fail_write")?;
        persist_firing(&db, &item, 101)?;
        assert_eq!(read_reminders(&db.sql)?[0].last_fired_at, 101);
        assert!(persist_firing(&db, &item, 102).is_err());
        let current = serde_json::from_value(read(&db.sql)?["reminders"][0].clone())?;
        db.sql.execute(
            "UPDATE records SET body=json_set(body,'$.days',json('[1]')) WHERE kind='reminders'",
            [],
        )?;
        assert!(persist_firing(&db, &current, 103).is_err());
        assert_eq!(read(&db.sql)?["reminders"][0]["lastFiredAt"], 101);
        assert_eq!(seq(&db.sql)?, initial + 1);
        Ok(())
    }

    #[test]
    fn module_validation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let db = Db::open(dir.path())?;
        for (m, data) in [
            ("prompt", json!({"title":"模板","content":"测试"})),
            (
                "bookmark",
                json!({"title":"test","url":"https://example.org"}),
            ),
            ("command", json!({"title":"命令","content":"echo test"})),
            (
                "reminder",
                json!({"label":"月底","repeat":"monthly","monthEnd":true,"time":"12:00"}),
            ),
        ] {
            let p = json!({(m):2});
            let result = call(
                &db,
                "agent",
                &p,
                "tips_create",
                json!({"requestId":m,"module":m,"data":data}),
            )?;
            let v = call(&db, "agent", &p, "tips_get", result)?;
            assert_eq!(v["revision"], 1);
        }
        assert!(call(
            &db,
            "agent",
            &json!({"reminder":2}),
            "tips_create",
            json!({"requestId":"bad","module":"reminder","data":{"time":"25:70","label":"bad"}})
        )
        .is_err());
        Ok(())
    }
}

pub(crate) fn backup(db: &Db, parent: &Path) -> Result<PathBuf> {
    let dir = parent.join(format!("StickyTips-{}-{}", now(), &id()[..8]));
    fs::create_dir(&dir)?;
    let dest = dir.join(FILE);
    db.sql.backup("main", &dest, None)?;
    let copy = Connection::open(&dest)?;
    verify(&copy)?;
    let mut data = read(&copy)?;
    if data != read(&db.sql)? {
        return Err("备份回读不一致".into());
    }
    super::storage::validate(&data)?;
    data["settings"]["dataDir"] = json!(dir);
    let bytes = serde_json::to_vec_pretty(&data)?;
    let path = dir.join(OLD);
    fs::write(&path, bytes)?;
    let json: V = serde_json::from_slice(&fs::read(path)?)?;
    if json != data {
        return Err("兼容导出校验失败".into());
    }
    super::storage::validate(&json)?;
    Ok(dir)
}
#[tauri::command]
pub fn export_backup(app: AppHandle, parent: PathBuf) -> std::result::Result<PathBuf, String> {
    run(&app, |db| backup(db, &parent))
}
#[tauri::command]
pub fn recover_data(app: AppHandle, directory: PathBuf) -> std::result::Result<(), String> {
    let store = app.state::<Store>();
    let _guard = store.0.lock().map_err(|_| "数据库锁异常")?;
    let root = app.path().app_local_data_dir().map_err(|e| e.to_string())?;
    if !directory.join(FILE).is_file() {
        return Err("请选择包含 sticky-tips.sqlite3 的备份目录".into());
    }
    activate_directory(&app, &root, &directory)
        .map(|_| ())
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub fn directory_summary(
    app: AppHandle,
    directory: PathBuf,
) -> std::result::Result<String, String> {
    run(&app, |_| {
        let file = directory.join(FILE);
        let old = directory.join(OLD);
        if file.try_exists()? {
            let c = Connection::open_with_flags(file, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            let count: i64 = c.query_row("SELECT count(*) FROM records", [], |r| r.get(0))?;
            let count = count + crate::reading::count(&c)?;
            Ok(format!(
                "目标库已有 {count} 条记录（含设置），将加载目标库。"
            ))
        } else if old.try_exists()? {
            let data: V = serde_json::from_slice(&fs::read(old)?)?;
            super::storage::validate(&data)?;
            let count: usize = LISTS
                .iter()
                .filter_map(|k| data[k].as_array().map(Vec::len))
                .sum();
            Ok(format!("目标已有旧版数据 {count} 条，将迁移并加载。"))
        } else {
            Ok("空目录将复制当前库。".into())
        }
    })
}
#[cfg(test)]
#[test]
fn export_preserves_latest() -> Result<()> {
    let root = tempfile::tempdir()?;
    fs::write(
        root.path().join(OLD),
        json!({"version":1,"todos":[],"bookmarks":[],"prompts":[],"settings":{},
            "launchProjects":[
                {"id":"a","name":"服务甲","directory":"D:/demo","command":"npm run dev","ports":[3000]},
                {"id":"b","name":"服务乙","directory":"D:/demo2","command":"npm start","ports":[3100,3101]}
            ]}).to_string(),
    )?;
    let db = Db::open(root.path())?;
    super::tools::call(
        &db,
        "test",
        &json!({"todo":2}),
        "tips_create",
        json!({"requestId":"test","module":"todo","data":{"title":"latest"}}),
    )?;
    let dest = backup(&db, root.path())?;
    let data: V = serde_json::from_slice(&fs::read(dest.join(OLD))?)?;
    assert_eq!(data["todos"][0]["title"], "latest");
    assert_eq!(data["launchProjects"][0]["name"], "服务甲");
    assert_eq!(data["launchProjects"][1]["ports"], json!([3100, 3101]));
    Db::activate(root.path(), &dest)?;
    assert_eq!(read(&db.sql)?, read(&Db::open(root.path())?.sql)?);
    Ok(())
}

#[cfg(test)]
#[test]
fn migration_preflight() -> Result<()> {
    let Ok(path) = std::env::var("STICKY_PREFLIGHT_SOURCE") else {
        return Ok(());
    };
    let db = Connection::open_in_memory()?;
    schema(&db, "dry-run", "")?;
    import(&db, serde_json::from_slice(&fs::read(path)?)?)?;
    verify(&db)
}
#[tauri::command]
pub fn data_sequence(app: AppHandle) -> std::result::Result<i64, String> {
    run(&app, |db| seq(&db.sql))
}

#[cfg(test)]
#[test]
fn full_disk_rolls_back() -> Result<()> {
    let root = tempfile::tempdir()?;
    let db = Db::open(root.path())?;
    db.sql.execute_batch("PRAGMA max_page_count=1;")?;
    let result = super::tools::call(
        &db,
        "test",
        &json!({"prompt":2}),
        "tips_create",
        json!({"requestId":"full","module":"prompt","data":{"title":"test","content":"a".repeat(120000)}}),
    );
    assert!(result.unwrap_err().to_string().contains("full"));
    assert_eq!(seq(&db.sql)?, 0);
    assert_eq!(
        db.sql
            .query_row("SELECT count(*) FROM records", [], |r| r.get::<_, usize>(0))?,
        0
    );
    Ok(())
}
