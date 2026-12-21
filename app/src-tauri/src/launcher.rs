use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

use crate::{db, metadata};

const START_TIMEOUT: Duration = Duration::from_secs(90);
const POLL_INTERVAL: Duration = Duration::from_millis(500);
const PROBE_TIMEOUT: Duration = Duration::from_millis(300);

#[derive(Deserialize)]
struct Project {
    id: String,
    name: String,
    directory: String,
    command: String,
    ports: Vec<u16>,
    icon: Option<String>,
}

impl Project {
    fn check(&self) -> Result<(), String> {
        if self.id.trim().is_empty() || self.name.trim().is_empty() {
            return Err("启动项目缺少标识或名称".into());
        }
        let path = self.directory.as_bytes();
        if path.len() < 3
            || !path[0].is_ascii_alphabetic()
            || path[1] != b':'
            || !matches!(path[2], b'/' | b'\\')
            || self.directory.chars().any(char::is_control)
        {
            return Err("请输入带盘符的本地项目目录".into());
        }
        // 只允许单条命令。目录通过 current_dir 传递，不拼入 cmd 参数。
        if self.command.trim().is_empty()
            || self
                .command
                .chars()
                .any(|c| c.is_control() || r#""&|<>^%!"#.contains(c))
        {
            return Err("请输入单条启动命令，不支持引号、重定向或命令连接符".into());
        }
        if self.ports.is_empty() || self.ports.contains(&0) {
            return Err("请输入 1 到 65535 之间的端口".into());
        }
        if self
            .icon
            .as_ref()
            .is_some_and(|s| !s.starts_with("data:image/"))
        {
            return Err("启动图标须为内嵌图片".into());
        }
        Ok(())
    }
}

pub fn validate(value: &serde_json::Value) -> Result<(), String> {
    let project: Project =
        serde_json::from_value(value.clone()).map_err(|e| format!("启动项目格式错误：{e}"))?;
    project.check()
}

fn load_project(db: &db::Db, uid: &str, id: &str, revision: i64) -> db::Result<Project> {
    if db.uid != uid {
        return Err("数据目录已变化，请重新加载".into());
    }
    let body: String = db
        .sql
        .query_row(
            "SELECT body FROM records WHERE kind='launchProjects' AND id=? AND revision=?",
            rusqlite::params![id, revision],
            |row| row.get(0),
        )
        .optional()?
        .ok_or("项目已更改或删除，请刷新后重试")?;
    let project: Project = serde_json::from_str(&body)?;
    if project.id != id {
        return Err("启动项目标识不匹配".into());
    }
    project.check()?;
    Ok(project)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutcome {
    url: String,
    /// 本次是否真的启动了服务；端口原本就通时为 false。
    started: bool,
}

#[tauri::command]
pub async fn launch_project(
    app: AppHandle,
    uid: String,
    id: String,
    revision: i64,
) -> Result<LaunchOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // 只从当前库读取点击时的版本，等待端口时不持有数据库锁。
        let project = db::run(&app, |db| load_project(db, &uid, &id, revision))?;
        launch(&app, &project)
    })
    .await
    .map_err(|error| format!("启动任务异常结束：{error}"))?
}

fn launch(app: &AppHandle, project: &Project) -> Result<LaunchOutcome, String> {
    // 端口已经通：服务在运行，只打开网页，不再起第二个进程。
    if let Some(port) = listening(&project.ports) {
        return open_page(app, port, false);
    }
    if !Path::new(&project.directory).is_dir() {
        return Err(format!("项目目录不存在：{}", project.directory));
    }
    spawn_console(project)?;

    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        sleep(POLL_INTERVAL);
        if let Some(port) = listening(&project.ports) {
            return open_page(app, port, true);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "{} 在 {} 秒内未就绪，请查看已打开的命令行窗口。",
                project.name,
                START_TIMEOUT.as_secs()
            ));
        }
    }
}

fn page_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

fn listening(ports: &[u16]) -> Option<u16> {
    ports.iter().copied().find(|&port| {
        TcpStream::connect_timeout(
            &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            PROBE_TIMEOUT,
        )
        .is_ok()
    })
}

#[allow(deprecated)]
fn open_page(app: &AppHandle, port: u16, started: bool) -> Result<LaunchOutcome, String> {
    let url = metadata::web_url(&page_url(port))?;
    app.shell()
        .open(url.as_str(), None)
        .map_err(|error| format!("无法打开浏览器：{error}"))?;
    Ok(LaunchOutcome {
        url: url.to_string(),
        started,
    })
}

#[cfg(windows)]
fn spawn_console(project: &Project) -> Result<(), String> {
    use std::{os::windows::process::CommandExt, process::Command};
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

    // 独立控制台窗口：能看到服务日志，也能用 Ctrl+C 停止服务。
    Command::new("cmd")
        .current_dir(&project.directory)
        .args(["/D", "/K"])
        .args(project.command.split_whitespace())
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("无法打开命令行窗口：{error}"))
}

#[cfg(not(windows))]
fn spawn_console(_project: &Project) -> Result<(), String> {
    Err("一键启动仅支持 Windows。".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> serde_json::Value {
        json!({"id":"local","name":"测试项目","directory":"D:/项目 目录","command":"npm run dev","ports":[4123,4124]})
    }

    #[test]
    fn launch_uses_only_current_store_and_revision() -> db::Result<()> {
        let root = tempfile::tempdir()?;
        let data = json!({"version":1,"settings":{},"prompts":[],"todos":[],"bookmarks":[],"launchProjects":[sample()]});
        std::fs::write(root.path().join("sticky-tips.json"), data.to_string())?;
        let db = db::Db::open(root.path())?;
        assert_eq!(load_project(&db, &db.uid, "local", 1)?.ports, [4123, 4124]);
        assert!(load_project(&db, "other", "local", 1).is_err());
        assert!(load_project(&db, &db.uid, "local", 2).is_err());
        db.sql
            .execute("DELETE FROM records WHERE kind='launchProjects'", [])?;
        drop(db);
        let db = db::Db::open(root.path())?;
        assert!(load_project(&db, &db.uid, "local", 1).is_err());
        assert_eq!(db.snapshot()?["data"]["launchProjects"], json!([]));
        Ok(())
    }

    #[test]
    fn reject_invalid_project_settings() {
        for (key, value) in [
            ("name", json!(" ")),
            ("directory", json!("../demo")),
            ("ports", json!([])),
            ("ports", json!([0])),
            ("ports", json!([65536])),
            ("command", json!(" ")),
            ("command", json!("dev && other")),
            ("icon", json!("https://example.com/logo.svg")),
        ] {
            let mut item = sample();
            item[key] = value;
            assert!(validate(&item).is_err());
        }
    }
}
