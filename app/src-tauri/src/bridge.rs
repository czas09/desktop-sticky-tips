use crate::{
    db::{self, Db, Result},
    tools, wire,
};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value as V};
use std::{
    fs::File,
    io::{BufReader, Write},
    os::windows::io::FromRawHandle,
    ptr,
};
use tauri::AppHandle;
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::*, SECURITY_ATTRIBUTES},
    Storage::FileSystem::PIPE_ACCESS_DUPLEX,
    System::Pipes::*,
};

fn enabled(db: &Db) -> Result<bool> {
    Ok(db
        .profile
        .query_row("SELECT enabled FROM service WHERE uid=?", [&db.uid], |r| {
            r.get(0)
        })
        .optional()?
        .unwrap_or(true))
}
fn cleanup(db: &Db) -> Result<()> {
    db.sql.execute(
        "DELETE FROM trash WHERE removed<?",
        [db::now() - 30 * 86400000i64],
    )?;
    Ok(())
}
fn admin(app: &AppHandle, db: &Db, action: &str, a: V) -> Result<V> {
    let p = &db.profile;
    let name = a["profile"].as_str().unwrap_or("");
    if matches!(action, "pair" | "remove") && !wire::valid(name) {
        return Err("客户端名称限 1–48 位英文字母、数字、下划线和连字符".into());
    }
    cleanup(db)?;
    match action {
        "enable" => {
            p.execute(
                "INSERT OR REPLACE INTO service VALUES(?,?)",
                params![db.uid, a["enabled"] == true],
            )?;
        }
        "pair" => {
            let mut policy = json!({});
            for (m, _) in tools::KINDS {
                policy[m] = json!(a["policy"][m].as_u64().unwrap_or(0).min(3))
            }
            wire::credential(name, "pair")?;
            p.execute(
                "INSERT OR REPLACE INTO clients VALUES(?,?,?)",
                params![db.uid, name, policy.to_string()],
            )?;
        }
        "remove" => {
            p.execute(
                "DELETE FROM clients WHERE uid=? AND name=?",
                params![db.uid, name],
            )?;
            wire::credential(name, "remove")?;
        }
        "restore" => {
            let t = db.sql.unchecked_transaction()?;
            let k = a["kind"].as_str().ok_or("类型无效")?;
            let id = a["id"].as_str().ok_or("ID 无效")?;
            if t.execute("INSERT OR IGNORE INTO records SELECT kind,id,pos,revision+2,body FROM trash WHERE kind=? AND id=?",params![k,id])?!=1{return Err("记录已过期或 ID 冲突".into())}
            t.execute("DELETE FROM trash WHERE kind=? AND id=?", params![k, id])?;
            t.execute("UPDATE store_meta SET seq=seq+1", [])?;
            t.commit()?;
            db::changed(app, db);
        }
        "info" => {}
        _ => return Err("未知操作".into()),
    }
    let mut clients = json!({});
    let mut q = p.prepare("SELECT name,policy FROM clients WHERE uid=?")?;
    let mut rows = q.query([&db.uid])?;
    while let Some(r) = rows.next()? {
        clients[r.get::<_, String>(0)?] = serde_json::from_str(&r.get::<_, String>(1)?)?
    }
    let mut history = vec![];
    let mut q = db
        .sql
        .prepare("SELECT client,kind,id,action,at FROM change_log ORDER BY rowid DESC LIMIT 30")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        history.push(json!({"client":r.get::<_,String>(0)?,"kind":r.get::<_,String>(1)?,"id":r.get::<_,String>(2)?,"action":r.get::<_,String>(3)?,"at":r.get::<_,i64>(4)?}))
    }
    let mut trash = vec![];
    let mut q = db
        .sql
        .prepare("SELECT kind,id,body FROM trash ORDER BY removed DESC")?;
    let mut rows = q.query([])?;
    while let Some(r) = rows.next()? {
        let v: V = serde_json::from_str(&r.get::<_, String>(2)?)?;
        trash.push(json!({"kind":r.get::<_,String>(0)?,"id":r.get::<_,String>(1)?,"title":v.get("title").unwrap_or(&v["label"])}))
    }
    Ok(
        json!({"enabled":enabled(db)?,"clients":clients,"history":history,"trash":trash,"exe":std::env::current_exe()?.with_file_name("sticky-tips-mcp.exe")}),
    )
}
#[tauri::command]
pub fn mcp_admin(app: AppHandle, action: String, args: V) -> std::result::Result<V, String> {
    db::run(&app, |db| admin(&app, db, &action, args))
}
fn handle(
    mut f: File,
    dispatch: impl FnOnce(&str, &V, &str, &str, &str) -> std::result::Result<V, String>,
) -> Result<()> {
    let nonce = db::id();
    writeln!(f, "{nonce}")?;
    let mut reader = BufReader::new(&f);
    let msg = wire::line(&mut reader)?;
    let proof = wire::line(&mut reader)?;
    let req: V = serde_json::from_str(&msg)?;
    let client = req["profile"].as_str().ok_or("DENIED")?;
    let result = dispatch(client, &req, &nonce, &msg, &proof);
    let response = match result {
        Ok(value) => json!({"value":value}),
        Err(e) => json!({"error":if e.contains(['\\','/']){"DATABASE_ERROR"}else{&e}}),
    };
    writeln!(f, "{response}")?;
    Ok(())
}
fn process(
    app: Option<&AppHandle>,
    db: &Db,
    client: &str,
    req: &V,
    nonce: &str,
    msg: &str,
    proof: &str,
) -> Result<V> {
    if !enabled(db)? || req["version"] != 1 || !req["args"].is_object() {
        return Err("DENIED".into());
    }
    let policy: String = db
        .profile
        .query_row(
            "SELECT policy FROM clients WHERE uid=? AND name=?",
            params![db.uid, client],
            |r| r.get(0),
        )
        .map_err(|_| "DENIED")?;
    let key = wire::credential(client, "read")?;
    if proof != wire::proof(&key, &nonce, &msg) {
        return Err("DENIED".into());
    }
    let before = db::seq(&db.sql)?;
    let value = tools::call(
        db,
        client,
        &serde_json::from_str(&policy)?,
        req["name"].as_str().ok_or("UNKNOWN_TOOL")?,
        req["args"].clone(),
    )?;
    if db::seq(&db.sql)? != before {
        if let Some(app) = app {
            db::changed(app, db)
        }
    }
    Ok(value)
}
fn accept(pipe: &str) -> std::io::Result<File> {
    // Owner-only ACL, no remote clients. File takes ownership of the connected handle.
    unsafe {
        let mut descriptor = ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(
            wire::wide("D:P(A;;GA;;;OW)").as_ptr(),
            1,
            &mut descriptor,
            ptr::null_mut(),
        ) == 0
        {
            return Err(std::io::Error::last_os_error());
        }
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: descriptor,
            bInheritHandle: 0,
        };
        let h = CreateNamedPipeW(
            wire::wide(pipe).as_ptr(),
            PIPE_ACCESS_DUPLEX,
            PIPE_REJECT_REMOTE_CLIENTS,
            16,
            65536,
            65536,
            1000,
            &sa,
        );
        let error = std::io::Error::last_os_error();
        LocalFree(descriptor);
        if h == INVALID_HANDLE_VALUE {
            return Err(error);
        }
        let file = File::from_raw_handle(h);
        if ConnectNamedPipe(h, ptr::null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED {
            return Err(std::io::Error::last_os_error());
        }
        Ok(file)
    }
}
pub fn start(app: AppHandle) {
    std::thread::spawn(move || loop {
        match accept(&wire::pipe()) {
            Ok(f) => {
                let app = app.clone();
                std::thread::spawn(move || {
                    let _ = handle(f, |client, q, n, m, p| {
                        db::run(&app, |db| process(Some(&app), db, client, q, n, m, p))
                    });
                });
            }
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(250)),
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn service_enabled_by_default_and_permissions_persist() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let db = Db::open(tmp.path())?;
        // 启动后 MCP 服务默认开启
        assert!(enabled(&db)?);
        // 显式关闭后保持关闭
        db.profile
            .execute("INSERT OR REPLACE INTO service VALUES(?,?)", params![db.uid, false])?;
        assert!(!enabled(&db)?);
        // 权限默认关闭（未授权客户端无记录）
        let count: i64 = db
            .profile
            .query_row("SELECT count(*) FROM clients WHERE uid=?", [&db.uid], |r| {
                r.get(0)
            })?;
        assert_eq!(count, 0);
        // 写入客户端权限后，重新打开数据库仍保持用户设置
        let policy = json!({"todo": 2, "prompt": 1, "command": 0, "bookmark": 0, "reminder": 0});
        db.profile.execute(
            "INSERT OR REPLACE INTO clients VALUES(?,?,?)",
            params![db.uid, "codex", policy.to_string()],
        )?;
        drop(db);

        let reopened = Db::open(tmp.path())?;
        assert!(!enabled(&reopened)?);
        let saved: String = reopened.profile.query_row(
            "SELECT policy FROM clients WHERE uid=? AND name=?",
            params![reopened.uid, "codex"],
            |r| r.get(0),
        )?;
        assert_eq!(serde_json::from_str::<V>(&saved)?, policy);
        Ok(())
    }
    struct Pair(String);
    impl Drop for Pair {
        fn drop(&mut self) {
            let _ = wire::credential(&self.0, "remove");
        }
    }
    #[test]
    #[ignore = "先编译 sticky-tips-mcp，使用临时凭据和隔离命名管道"]
    fn two_clients() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let db = Db::open(tmp.path())?;
        let salt = db::id();
        let pipe = wire::pipe_for(&salt);
        let exe = std::env::current_exe()?
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("sticky-tips-mcp.exe");
        db.profile
            .execute("INSERT INTO service VALUES(?,1)", [&db.uid])?;
        let mut clients = vec![];
        for _ in 0..2 {
            let pair = Pair(db::id());
            wire::credential(&pair.0, "pair")?;
            db.profile.execute(
                "INSERT INTO clients VALUES(?,?,?)",
                params![db.uid, pair.0, json!({"todo":2}).to_string()],
            )?;
            let child = Command::new(&exe)
                .env("LOCALAPPDATA", &salt)
                .args(["--profile", &pair.0])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?;
            clients.push((pair, child))
        }
        for (n, (i, name, args)) in [
            (
                0,
                "tips_create",
                json!({"requestId":"a","module":"todo","data":{"title":"bridge-test"}}),
            ),
            (1, "tips_list", json!({"module":"todo"})),
            (1, "tips_status", json!({})),
        ]
        .into_iter()
        .enumerate()
        {
            if n == 2 {
                db.profile.execute("UPDATE service SET enabled=0", [])?;
            }
            let child = &mut clients[i].1;
            let path = pipe.clone();
            let worker = std::thread::spawn(move || accept(&path));
            std::thread::sleep(std::time::Duration::from_millis(150));
            writeln!(
                child.stdin.as_mut().unwrap(),
                "{}",
                json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})
            )?;
            for _ in 0..50 {
                if worker.is_finished() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100))
            }
            assert!(worker.is_finished(), "桥接未连接");
            handle(worker.join().unwrap()?, |client, q, n, m, p| {
                process(None, &db, client, q, n, m, p).map_err(|e| e.to_string())
            })?;
            let response: V = serde_json::from_str(&wire::line(&mut BufReader::new(
                child.stdout.as_mut().unwrap(),
            ))?)?;
            match n {
                0 => assert_eq!(response["result"]["structuredContent"]["revision"], 1),
                1 => assert_eq!(
                    response["result"]["structuredContent"]["items"][0]["title"],
                    "bridge-test"
                ),
                _ => assert_eq!(response["result"]["isError"], true),
            }
        }
        for (_, mut c) in clients {
            drop(c.stdin.take());
            c.wait()?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[test]
#[ignore = "设置 STICKY_CODEX_CLI 指向 Codex CLI，先编译桥接程序"]
fn codex_client() -> Result<()> {
    let cli = std::env::var("STICKY_CODEX_CLI")?;
    let tmp = tempfile::tempdir()?;
    let db = Db::open(tmp.path())?;
    let profile = db::id();
    let salt = db::id();
    let exe = std::env::current_exe()?
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("sticky-tips-mcp.exe");
    db.profile
        .execute("INSERT INTO service VALUES(?,1)", [&db.uid])?;
    db.profile.execute(
        "INSERT INTO clients VALUES(?,?,?)",
        params![db.uid, profile, json!({"todo":2}).to_string()],
    )?;
    wire::credential(&profile, "pair")?;
    let pipe = wire::pipe_for(&salt);
    let server = std::thread::spawn(move || -> Result<()> {
        for _ in 0..2 {
            let f = accept(&pipe)?;
            handle(f, |client, q, n, m, p| {
                process(None, &db, client, q, n, m, p).map_err(|e| e.to_string())
            })?
        }
        Ok(())
    });
    let status = std::process::Command::new("python")
        .arg("../tests/codex_mcp.py")
        .arg(cli)
        .arg(exe)
        .arg(&profile)
        .arg(salt)
        .status();
    wire::credential(&profile, "remove")?;
    assert!(status?.success());
    server.join().unwrap()
}
