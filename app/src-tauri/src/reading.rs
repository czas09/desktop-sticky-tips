//! 阅读草稿仅由桌面窗口编辑。独立于常规记录快照，避免提醒刷新和
//! MCP 变更补查反复加载长文。空键保存编辑位置，其余行每张卡片一条。
use crate::db::{self, Db, Result};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use tauri::AppHandle;

fn exists(sql: &Connection) -> Result<bool> {
    Ok(sql
        .prepare("SELECT 1 FROM sqlite_master WHERE type='table' AND name='reading_drafts'")?
        .exists([])?)
}

pub fn count(sql: &Connection) -> Result<i64> {
    if !exists(sql)? {
        return Ok(0);
    }
    Ok(sql.query_row(
        "SELECT count(*) FROM reading_drafts WHERE id<>''",
        [],
        |row| row.get(0),
    )?)
}

pub fn should_resume(sql: &Connection) -> Result<bool> {
    if !exists(sql)? {
        return Ok(false);
    }
    Ok(sql
        .query_row(
            "SELECT json_extract(body,'$.resume') IS 1 FROM reading_drafts WHERE id=''",
            [],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or(false))
}

fn read(db: &Db, uid: &str) -> Result<Value> {
    if uid != db.uid {
        return Err("阅读草稿的数据目录已变化".into());
    }
    let mut drafts = Vec::new();
    let mut view = Value::Null;
    if exists(&db.sql)? {
        let mut q = db
            .sql
            .prepare("SELECT id,body FROM reading_drafts ORDER BY rowid")?;
        let mut rows = q.query([])?;
        while let Some(row) = rows.next()? {
            let key: String = row.get(0)?;
            let value: Value = serde_json::from_str(row.get_ref(1)?.as_str()?)?;
            if key.is_empty() {
                view = value;
            } else {
                validate(&key, &value)?;
                drafts.push(value);
            }
        }
    }
    let mut notebook = json!({});
    notebook["drafts"] = Value::Array(drafts);
    notebook["view"] = view;
    Ok(notebook)
}

#[derive(Deserialize)]
pub struct Change {
    key: String,
    draft: Option<Value>,
}

fn validate(key: &str, draft: &Value) -> Result<()> {
    if draft["key"] != key
        || !draft["updated"].is_u64()
        || ["title", "group", "tags"]
            .iter()
            .any(|k| !draft[*k].is_string())
    {
        return Err("阅读草稿格式无效".into());
    }
    // 旧卡片只有会话正文。新卡片可以只写笔记，稍后再关联会话。
    if draft.get("text").is_some_and(|text| !text.is_string()) {
        return Err("笔记正文格式无效".into());
    }
    let sessions = draft["sessions"].as_array().ok_or("草稿会话列表无效")?;
    let mut seen = std::collections::HashSet::new();
    for s in sessions {
        let agent = s["agent"].as_str().ok_or("缺少会话来源")?;
        let id = s["id"].as_str().ok_or("缺少会话 ID")?.trim();
        if !matches!(agent, "Codex" | "Antigravity")
            || id.is_empty()
            || !s["text"].is_string()
            || !seen.insert((agent, id))
        {
            return Err("草稿会话无效或重复".into());
        }
    }
    Ok(())
}

fn write(db: &Db, uid: &str, changes: Vec<Change>, view: Value) -> Result<()> {
    if uid != db.uid {
        return Err("阅读草稿的数据目录已变化".into());
    }
    let editing = view["editing"].as_str().ok_or("阅读位置无效")?;
    let tx = db.sql.unchecked_transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS reading_drafts (
        id TEXT PRIMARY KEY NOT NULL, body TEXT NOT NULL CHECK(json_valid(body)))",
    )?;
    let upsert = "INSERT INTO reading_drafts(id,body) VALUES(?,?)
                  ON CONFLICT(id) DO UPDATE SET body=excluded.body";
    for Change { key, draft } in changes {
        if key.is_empty() {
            return Err("草稿标识不能为空".into());
        }
        if let Some(draft) = draft {
            validate(&key, &draft)?;
            tx.execute(upsert, params![key, draft.to_string()])?;
        } else {
            tx.execute("DELETE FROM reading_drafts WHERE id=?", [key])?;
        }
    }
    if !editing.is_empty()
        && !tx
            .prepare("SELECT 1 FROM reading_drafts WHERE id=?")?
            .exists([editing])?
    {
        return Err("未找到正在编辑的草稿".into());
    }
    tx.execute(upsert, params!["", view.to_string()])?;
    tx.commit()?;
    Ok(())
}

#[tauri::command]
pub async fn load_reading(app: AppHandle, uid: String) -> std::result::Result<Value, String> {
    db::run(&app, |db| read(db, &uid))
}

#[tauri::command]
pub async fn save_reading(
    app: AppHandle,
    uid: String,
    changes: Vec<Change>,
    view: Value,
) -> std::result::Result<(), String> {
    db::run(&app, |db| write(db, &uid, changes, view))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_note_survives_link_and_unlink() -> Result<()> {
        let root = tempfile::tempdir()?;
        let db = Db::open(root.path())?;
        let mut draft = json!({"key":"note","title":"","group":"随记","tags":"","updated":1,
            "text":"先写的笔记","sessions":[]});
        let save = |draft: &Value| {
            write(
                &db,
                &db.uid,
                vec![Change {
                    key: "note".into(),
                    draft: Some(draft.clone()),
                }],
                json!({"editing":"note", "expanded":"note", "resume":true}),
            )
        };
        save(&draft)?;
        assert_eq!(read(&db, &db.uid)?["drafts"][0], draft);
        draft["sessions"] = json!([{"agent":"Codex","id":"sample","text":"单独的会话正文"}]);
        save(&draft)?;
        assert_eq!(read(&db, &db.uid)?["drafts"][0], draft);
        draft["sessions"] = json!([]);
        save(&draft)?;
        let reopened = Db::open(root.path())?;
        assert_eq!(read(&reopened, &db.uid)?["drafts"][0], draft);
        draft["text"] = json!(false);
        assert!(save(&draft).is_err());
        Ok(())
    }

    #[test]
    fn long_drafts_and_view_survive_reopen_and_copy() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = root.path();
        std::fs::write(
            dir.join("sticky-tips.json"),
            json!({"version":1,"settings":{},"todos":[],"prompts":[],"bookmarks":[]}).to_string(),
        )?;
        let db = Db::open(dir)?;
        assert!(!should_resume(&db.sql)?);
        assert_eq!(read(&db, &db.uid)?["drafts"], json!([]));
        let draft = json!({"key":"test","title":"","group":"笔记","tags":"测试","updated":1,
            "sessions":[{"agent":"Codex","id":"1","text":"日志\n".repeat(50000)},
                       {"agent":"Antigravity","id":"1","text":"  保留缩进"}]});
        let view = json!({"editing":"test","expanded":1,"resume":true,"offset":100});
        let change = || Change {
            key: "test".into(),
            draft: Some(draft.clone()),
        };
        write(&db, &db.uid, vec![change()], view.clone())?;
        let db = Db::open(dir)?;
        assert!(should_resume(&db.sql)?);
        assert_eq!(db::seq(&db.sql)?, 0);
        assert_eq!(read(&db, &db.uid)?["drafts"][0], draft);
        assert_eq!(count(&db.sql)?, 1);
        let backup = db::backup(&db, dir)?;
        let restored = Db::activate_for_test(dir, &backup)?;
        assert_eq!(read(&restored, &restored.uid)?, read(&db, &db.uid)?);
        let dest = tempfile::tempdir()?;
        let copy = Db::activate_for_test(dir, dest.path())?;
        assert!(write(&copy, &db.uid, vec![change()], view.clone()).is_err());
        assert_eq!(read(&copy, &copy.uid)?, read(&db, &db.uid)?);
        let delete = || Change {
            key: "test".into(),
            draft: None,
        };
        let mut invalid = draft.clone();
        invalid["sessions"][1]["agent"] = json!("Codex");
        assert!(write(
            &copy,
            &copy.uid,
            vec![
                delete(),
                Change {
                    key: "test".into(),
                    draft: Some(invalid)
                }
            ],
            view.clone()
        )
        .is_err());
        assert_eq!(read(&copy, &copy.uid)?["drafts"][0], draft);
        write(
            &copy,
            &copy.uid,
            vec![],
            json!({"editing":"test","resume":false}),
        )?;
        assert!(!should_resume(&copy.sql)?);
        assert_eq!(read(&copy, &copy.uid)?["drafts"][0], draft);
        write(
            &copy,
            &copy.uid,
            vec![delete()],
            json!({"editing":"","resume":false}),
        )?;
        assert_eq!(read(&copy, &copy.uid)?["drafts"], json!([]));
        assert_eq!(read(&db, &db.uid)?["view"], view);
        Ok(())
    }
}
