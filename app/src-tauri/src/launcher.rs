use std::{
    net::{Ipv4Addr, SocketAddr, TcpStream},
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

use crate::metadata;

const START_TIMEOUT: Duration = Duration::from_secs(90);
const POLL_INTERVAL: Duration = Duration::from_millis(500);
const PROBE_TIMEOUT: Duration = Duration::from_millis(300);

/// 本机开发项目清单。新增项目只需在这里追加一项，前端会自动多出一个按钮。
struct Project {
    id: &'static str,
    name: &'static str,
    directory: &'static str,
    /// 在 `directory` 下执行的命令，参数逐个传递，避免引号转义问题。
    command: &'static [&'static str],
    /// 项目图标，位于前端 `public/` 目录下的相对路径。
    icon: &'static str,
    /// 项目就绪后监听的本地端口，按顺序探测。
    ports: &'static [u16],
}

const PROJECTS: &[Project] = &[
    Project {
        id: "navi",
        name: "Navi",
        directory: r"D:\czas09\playground\navi",
        command: &[r".venv\Scripts\python.exe", "dev.py"],
        icon: "launch/navi.svg",
        ports: &[10373],
    },
    Project {
        id: "gridflow",
        name: "GridFlow",
        directory: r"D:\czas09\playground\gridflow",
        command: &["pnpm", "dev"],
        icon: "launch/gridflow.svg",
        ports: &[10371, 10372],
    },
];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectInfo {
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    directory: &'static str,
    command: String,
    url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutcome {
    url: String,
    /// 本次是否真的启动了服务；端口原本就通时为 false。
    started: bool,
}

#[tauri::command]
pub fn list_projects() -> Vec<ProjectInfo> {
    PROJECTS
        .iter()
        .map(|project| ProjectInfo {
            id: project.id,
            name: project.name,
            icon: project.icon,
            directory: project.directory,
            command: project.command.join(" "),
            url: page_url(project.ports[0]),
        })
        .collect()
}

#[tauri::command]
pub async fn launch_project(app: AppHandle, id: String) -> Result<LaunchOutcome, String> {
    tauri::async_runtime::spawn_blocking(move || launch(&app, &id))
        .await
        .map_err(|error| format!("启动任务异常结束：{error}"))?
}

fn launch(app: &AppHandle, id: &str) -> Result<LaunchOutcome, String> {
    let project = PROJECTS
        .iter()
        .find(|project| project.id == id)
        .ok_or_else(|| format!("未找到项目 {id}。"))?;

    // 端口已经通：服务在运行，只打开网页，不再起第二个进程。
    if let Some(port) = listening(project.ports) {
        return open_page(app, port, false);
    }
    if !Path::new(project.directory).is_dir() {
        return Err(format!("项目目录不存在：{}", project.directory));
    }
    spawn_console(project)?;

    let deadline = Instant::now() + START_TIMEOUT;
    loop {
        sleep(POLL_INTERVAL);
        if let Some(port) = listening(project.ports) {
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
        .arg("/K")
        .arg("cd")
        .arg("/d")
        .arg(project.directory)
        .arg("&&")
        .args(project.command)
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("无法打开命令行窗口：{error}"))
}

#[cfg(not(windows))]
fn spawn_console(_project: &Project) -> Result<(), String> {
    Err("一键启动仅支持 Windows。".into())
}
