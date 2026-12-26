use super::{
    scan::{Scan, Volume},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    io::{BufRead, BufReader, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Debug)]
pub struct Row {
    path: String,
    size: u64,
    before: Option<u64>,
    kind: String,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Report {
    pub at: i64,
    base: Option<i64>,
    pub manual: bool,
    percent: f64,
    rows: Vec<Row>,
    pub text: String,
    pub thread: Option<String>,
    pub error: Option<String>,
}

// 只发送固定类别，不把本地路径、用户名或文件名作为指令的一部分。
fn category(path: &str) -> String {
    for part in Path::new(path).iter().rev() {
        let name = part.to_string_lossy().to_ascii_lowercase();
        let kind = match name.as_str() {
            "target" | "build" | "dist" | "build-target" | ".gradle" | "obj" => "构建产物",
            "node_modules" | ".cargo" | ".npm" | ".pnpm-store" => "开发依赖",
            "cache" | "caches" | "temp" | "tmp" | ".cache" | "gpucache" | "code cache" => {
                "缓存或临时目录"
            }
            "downloads" | "下载" => "下载目录",
            "log" | "logs" => "日志目录",
            "backup" | "backups" | "备份" => "备份",
            "videos" | "pictures" | "视频" | "图片" => "媒体资料",
            "windows"
            | "program files"
            | "program files (x86)"
            | "programdata"
            | "system volume information" => "系统或安装目录",
            "appdata" | "localappdata" => "应用数据",
            ".git" => "版本库",
            "$recycle.bin" => "回收站",
            _ => continue,
        };
        return kind.into();
    }
    "其他目录".into()
}
impl Report {
    pub fn new(scan: &Scan, old: Option<&Scan>, drive: &Volume, scope: &str, manual: bool) -> Self {
        let previous: HashMap<_, _> = old
            .into_iter()
            .flat_map(|v| &v.dirs)
            .map(|(n, p)| (p, *n))
            .collect();
        let mut candidates: Vec<_> = scan
            .dirs
            .iter()
            .map(|(n, p)| {
                let before = previous.get(p).copied();
                let delta = before.map_or(0, |v| n.saturating_sub(v));
                (delta, *n, p, before)
            })
            .collect();
        // 同一增长若大部分来自下级，优先指向更具体的目录；父子不重复计数。
        candidates.sort_unstable_by_key(|(delta, size, _, _)| std::cmp::Reverse((*delta, *size)));
        let mut rows: Vec<Row> = vec![];
        for &(delta, size, path, before) in &candidates {
            let path_ref = Path::new(path);
            if rows
                .iter()
                .any(|r| path_ref.starts_with(&r.path) || Path::new(&r.path).starts_with(path_ref))
            {
                continue;
            }
            let score = if delta > 0 { delta } else { size };
            if candidates.iter().any(|(d, n, p, _)| {
                *p != path
                    && Path::new(p).starts_with(path_ref)
                    && (if delta > 0 { *d } else { *n }) >= score.saturating_sub(score / 4)
            }) {
                continue;
            }
            rows.push(Row {
                path: path.clone(),
                size,
                before,
                kind: category(path),
            });
            if rows.len() == 12 {
                break;
            }
        }
        if rows.is_empty() {
            rows.push(Row {
                path: scope.into(),
                size: scan.size,
                before: old.map(|s| s.size),
                kind: category(scope),
            });
        }
        Self {
            at: scan.at,
            base: old.map(|v| v.at),
            manual,
            percent: (drive.used as f64 * 1000.0 / drive.total as f64).round() / 10.0,
            rows,
            text: String::new(),
            thread: None,
            error: None,
        }
    }
    fn prompt(&self) -> String {
        let data:Vec<_>=self.rows.iter().enumerate().map(|(i,r)|serde_json::json!({
            "编号":i+1,"可能类别":r.kind,"当前MiB":r.size/1048576,"此前MiB":r.before.map(|v|v/1048576)
        })).collect();
        let period = match self.base {
            None => "首次扫描，仅有当前大小".into(),
            Some(t) => format!("两次快照相隔约 {} 分钟", (self.at - t) / 60000),
        };
        format!("磁盘空间排查。占用率 {}%。{}。仅根据以下匿名统计用简体中文给出简短建议，使用 [编号] 对应目录，说明增长、可优先排查的项目、清理前提和风险，最多 450 字。不调用工具，不访问文件，不执行清理。类别仅供参考，此前为空时不得推断增长，目录逻辑大小不等于可回收空间。数据为 {}",
          self.percent,period,serde_json::Value::Array(data))
    }
}

fn codex_path() -> Result<PathBuf> {
    // 登录启动时 PATH 可能不含桌面版内置的 CLI。
    let powershell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("未找到 Windows 目录")?)
        .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    if let Ok(out)=Command::new(powershell).creation_flags(0x08000000)
        .args(["-NoProfile","-NonInteractive","-Command","[Console]::OutputEncoding=[Text.Encoding]::UTF8; (Get-AppxPackage -Name OpenAI.Codex | Select-Object -First 1).InstallLocation"])
        .output(){
        let location=String::from_utf8_lossy(&out.stdout);
        let p=Path::new(location.trim().trim_start_matches('\u{feff}')).join(r"app\resources\codex.exe");
        if p.is_absolute() && p.is_file(){return Ok(p)}
    }
    for dir in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|p| p.is_absolute())
    {
        for name in ["codex.exe", "codex-x86_64-pc-windows-msvc.exe"] {
            let path = dir.join(name);
            if path.is_file() {
                return Ok(path);
            }
        }
    }
    Err("未找到 Codex，请安装桌面版或将 codex.exe 加入 PATH。".into())
}

// 调度和本地排名与分析器隔离。后续接入 Antigravity 时沿用此接口。
pub type Analyzer = fn(&mut Report, &AtomicBool, &Path) -> Result<()>;
pub const ANALYZE: Analyzer = codex;
fn codex(report: &mut Report, cancel: &AtomicBool, workspace: &Path) -> Result<()> {
    let exe = codex_path()?;
    // 为桌面端继续会话保留稳定的空工作目录，不在被扫描的项目下执行。
    fs::create_dir_all(workspace).map_err(|_| "无法创建分析工作目录。")?;
    let mut command = Command::new(exe);
    command.arg("-C").arg(workspace);
    run(command, report, cancel)
}

fn run(mut cmd: Command, report: &mut Report, cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        return Err("分析已停止".into());
    }
    let tmp = tempfile::tempdir().map_err(|_| "无法创建临时目录")?;
    let answer = tmp.path().join("result.txt");
    let events = tmp.path().join("events.jsonl");
    let output = fs::File::create(&events).map_err(|_| "无法接收分析事件")?;
    let mut child = cmd
        .creation_flags(0x08000000)
        .current_dir(tmp.path())
        .args([
            "exec",
            "--json",
            "--skip-git-repo-check",
            "--ignore-user-config",
            "--sandbox",
            "read-only",
            "--web-search",
            "disabled",
            "--disable",
            "shell_tool",
            "--disable",
            "hooks",
            "--no-read-memories",
            "--no-subagents",
            "-o",
        ])
        .arg(&answer)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(output)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Codex，请检查安装。")?;
    let input = child
        .stdin
        .take()
        .unwrap()
        .write_all(report.prompt().as_bytes());
    let start = Instant::now();
    let success = loop {
        if input.is_err()
            || start.elapsed() > Duration::from_secs(240)
            || cancel.load(Ordering::Relaxed)
        {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if cancel.load(Ordering::Relaxed) {
                "分析已停止"
            } else {
                "Codex 通信失败或超时，请稍后重试。"
            }
            .into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("无法读取 Codex 状态。".into());
            }
        }
    };
    if let Ok(events) = fs::File::open(events) {
        for line in BufReader::new(events)
            .lines()
            .take(50)
            .map_while(|v| v.ok())
        {
            let Ok(event) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if let Some(id) = event["thread_id"]
                .as_str()
                .and_then(|s| uuid::Uuid::parse_str(s).ok())
            {
                report.thread = Some(id.to_string());
                break;
            }
        }
    }
    if !success {
        return Err(
            "Codex 分析失败，请检查 CLI 登录、版本、网络和可用额度。目录统计已保留。".into(),
        );
    }
    let text = fs::read_to_string(answer).map_err(|_| "未收到 Codex 报告。")?;
    if text.trim().is_empty() {
        return Err("Codex 返回空报告。".into());
    }
    report.text = text.trim().chars().take(12000).collect();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example() -> Report {
        let v = Volume {
            root: "C:\\".into(),
            serial: 7,
            total: 1000,
            used: 910,
        };
        let scan = |n, at| Scan {
            at,
            dirs: vec![
                (n + 5, "C:\\Private".into()),
                (n, "C:\\Private\\target".into()),
                (9, "C:\\SECRET".into()),
            ],
            ..Default::default()
        };
        let mut old = scan(40, 1);
        old.dirs.pop();
        let new = scan(100, 60_001);
        let first = Report::new(&new, None, &v, &v.root, true);
        assert!(first.rows.iter().all(|r| r.before.is_none()));
        Report::new(&new, Some(&old), &v, &v.root, false)
    }
    #[test]
    fn rank_non_overlapping_directories_and_anonymize() {
        let report = example();
        assert_eq!(report.rows.len(), 2);
        assert_eq!(report.rows[0].before, Some(40));
        assert_eq!(report.rows[1].before, None);
        let prompt = report.prompt();
        assert!(prompt.contains("构建产物"));
        for excluded in ["SECRET", "Private", "C:\\", "target"] {
            assert!(!prompt.contains(excluded))
        }
    }
    #[test]
    #[ignore = "使用本机 Codex CLI 和回环模拟服务，不调用外部模型"]
    fn codex_local() {
        let port = std::env::var("STICKY_DISK_TEST_PORT")
            .unwrap()
            .parse::<u16>()
            .unwrap();
        let home = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let mut cmd = Command::new(codex_path().unwrap());
        cmd.env("CODEX_HOME", home.path())
            .env_remove("OPENAI_API_KEY")
            .env_remove("CODEX_API_KEY")
            .arg("-C")
            .arg(work.path())
            .args([
                "-c",
                "model_provider=\"mock\"",
                "-c",
                "model=\"gpt-5.4\"",
                "-c",
                "model_providers.mock.name=\"Test\"",
                "-c",
                "model_providers.mock.wire_api=\"responses\"",
                "-c",
                &format!("model_providers.mock.base_url=\"http://127.0.0.1:{port}/v1\""),
            ]);
        let mut r = example();
        run(cmd, &mut r, &AtomicBool::new(false)).unwrap();
        assert!(r.thread.is_some());
        assert!(r.text.contains("mock disk report"));
    }
}
