//! 先从完整快照找可处理的具体目录，再按大小和增长筛选。
//! 模型只能看到固定模板；本机路径只用于报告展示，绝不拼进命令。
use super::scan::Scan;
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::HashMap, path::Path};

#[derive(Serialize, Deserialize, Debug)]
pub struct Action {
    pub path: String,
    pub size: u64,
    pub before: Option<u64>,
    pub title: String,
    pub note: String,
    pub command: Option<String>,
    pub protected: bool,
    // 只允许内置的路径模板进入提示词，不接受数据库或扫描路径作为模板。
    #[serde(skip)]
    pub template: Option<String>,
}

struct Advice {
    title: &'static str,
    note: &'static str,
    template: Option<String>,
    command: Option<String>,
    protected: bool,
}
fn review(title: &'static str, note: &'static str) -> Advice {
    Advice {
        title,
        note,
        template: None,
        command: None,
        protected: false,
    }
}
impl Advice {
    fn at(mut self, template: &str) -> Self {
        self.template = Some(template.into());
        self
    }
    fn with(mut self, command: String) -> Self {
        self.command = Some(command);
        self
    }
}

struct Locations {
    local: String,
    roaming: String,
    home: String,
    python: Option<String>,
    uv: bool,
    npm: bool,
}
fn installed(name: &str) -> bool {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .any(|dir| dir.is_absolute() && !dir.starts_with(r"\\") && dir.join(name).is_file())
}
impl Locations {
    fn current() -> Self {
        let root = |name| std::env::var(name).unwrap_or_default().to_ascii_lowercase();
        let home = root("USERPROFILE");
        // uv 在用户目录安装的版本可能比 PATH 上的旧 Anaconda 更新。
        // 仅探测已知文件名，读取报告时不运行第三方程序。
        let python = (9..=16)
            .rev()
            .find_map(|v| {
                let name = format!(r".local\bin\python3.{v}.exe");
                (!home.is_empty() && Path::new(&home).join(&name).is_file())
                    .then(|| format!(r#"& "$env:USERPROFILE\{name}""#))
            })
            .or_else(|| installed("py.exe").then(|| "py.exe -3".into()))
            .or_else(|| installed("python.exe").then(|| "python.exe".into()));
        Self {
            home,
            local: root("LOCALAPPDATA"),
            roaming: root("APPDATA"),
            python,
            uv: installed("uv.exe"),
            npm: installed("npm.cmd"),
        }
    }
    fn advice(&self, path: &str, file: bool) -> Option<Advice> {
        let lower = path.to_ascii_lowercase();
        let p = Path::new(&lower);
        let name = p.file_name()?.to_str()?;
        let under = |base: &str| lower.strip_prefix(base).and_then(|v| v.strip_prefix('\\'));
        let local = under(&self.local);
        // 下载包只传递所在的标准下载目录，不暴露文件名或项目名。
        let download_template = if under(&self.home)
            .is_some_and(|path| path == "downloads" || path.starts_with(r"downloads\"))
        {
            Some(r"%USERPROFILE%\Downloads".to_string())
        } else if lower.starts_with(|c: char| c.is_ascii_lowercase()) {
            let drive = lower[..1].to_ascii_uppercase();
            [r":\下载", r":\downloads"]
                .into_iter()
                .find(|folder| {
                    lower[1..] == **folder
                        || lower[1..]
                            .strip_prefix(*folder)
                            .is_some_and(|tail| tail.starts_with('\\'))
                })
                .map(|folder| format!("{drive}{folder}"))
        } else {
            None
        };
        if file {
            if name.ends_with(".vhdx") || name.ends_with(".vhd") {
                let wsl = local.is_some_and(|v| v.starts_with("wsl\\") && name == "ext4.vhdx");
                let mut advice = if wsl {
                    review(
                        "WSL 虚拟磁盘",
                        "在 Linux 发行版内检查占用。直接删除虚拟磁盘会丢失整个文件系统。",
                    )
                    .at(r"%LOCALAPPDATA%\wsl\*\ext4.vhdx")
                } else {
                    review(
                        "虚拟磁盘",
                        "先在所属虚拟机或备份工具中检查。不要直接删除磁盘镜像。",
                    )
                };
                advice.protected = true;
                return Some(advice);
            }
            if p.iter().any(|v| v == "downloads" || v == "下载")
                && matches!(
                    p.extension()?.to_str()?,
                    "zip" | "7z" | "rar" | "msi" | "exe" | "iso" | "tar" | "gz"
                )
            {
                let mut item = review(
                    "下载的安装包或归档",
                    "确认安装或解压已完成，文件可重新获取且不是唯一备份后，再删除此文件。",
                );
                item.template = download_template;
                return Some(item);
            }
            return None;
        }
        if let Some(relative) = local {
            let known = match relative {
                r"pip\cache" => {
                    let advice=review("pip 下载缓存","结束安装任务后清空 HTTP 和 wheel 缓存。下次安装可能需要重新下载。")
                        .at(r"%LOCALAPPDATA%\pip\cache");
                    Some(if let Some(python)=&self.python {
                        advice.with(format!(r#"{python} -I -m pip --cache-dir "$env:LOCALAPPDATA\pip\cache" cache purge"#))
                    } else {
                        review("pip 下载缓存","关闭安装任务后，检查 http、http-v2 和 wheels 中可重新下载的缓存。").at(r"%LOCALAPPDATA%\pip\cache")
                    })
                }
                r"uv\cache" if self.uv => Some(review("uv 缓存","停止 uv 任务后再运行。清理未使用缓存，集中存放的项目环境可能需要重建。")
                    .at(r"%LOCALAPPDATA%\uv\cache").with(r#"uv.exe cache prune --cache-dir "$env:LOCALAPPDATA\uv\cache""#.into())),
                r"npm-cache" if self.npm => Some(review("npm 缓存","校验缓存并回收未引用的数据，保留有效包。")
                    .at(r"%LOCALAPPDATA%\npm-cache").with(r#"npm.cmd cache verify --cache "$env:LOCALAPPDATA\npm-cache""#.into())),
                r"adobe\cameraraw\cache2" | r"adobe\cameraraw\cache" => Some(review("Adobe Camera Raw 缓存","在 Camera Raw 首选项中清空缓存。下次打开照片需要重新生成预览，保留原片和预设。")
                    .at(if name=="cache2"{r"%LOCALAPPDATA%\Adobe\CameraRaw\Cache2"}else{r"%LOCALAPPDATA%\Adobe\CameraRaw\Cache"})),
                "桌面小贴士" => Some(review("桌面小贴士安装目录","核对 desktop-sticky-tips.exe.*.bak 和配套的 .bak.mcp，保留最近可用的回滚备份。只删除确认过时的旧备份，保留当前程序。").at(r"%LOCALAPPDATA%\桌面小贴士")),
                r"crashdumps" => Some(review("崩溃转储","只删除已结束排障、无需提交给开发者的旧 .dmp 文件。").at(r"%LOCALAPPDATA%\CrashDumps")),
                r"temp" => Some(review("用户临时文件","关闭应用和安装程序后，挑选过期临时文件。跳过占用中的文件，保留目录。").at(r"%LOCALAPPDATA%\Temp")),
                r"todesk\logs" => Some(review("ToDesk 日志","退出 ToDesk，保留近期或仍需审计的记录，仅删除过期日志和轮转压缩包。").at(r"%LOCALAPPDATA%\ToDesk\Logs")),
                r"d3dscache" => Some(review("DirectX 着色器缓存","在 Windows 设置的「存储 → 临时文件」中仅勾选 DirectX 着色器缓存。").at(r"%LOCALAPPDATA%\D3DSCache")),
                _ if relative.starts_with(r"mozilla\firefox\profiles\") && name=="cache2" => Some(review("Firefox 网页缓存","在 Firefox 清除浏览数据时只选临时缓存文件，保留 Cookie、登录信息和配置。").at(r"%LOCALAPPDATA%\Mozilla\Firefox\Profiles\*\cache2")),
                _ if relative.starts_with(r"google\chrome\user data\") && matches!(name,"cache"|"code cache"|"gpucache") => Some(review("Chrome 网页缓存","在 Chrome 清除浏览数据时仅选「缓存的图片和文件」，保留 Cookie 和密码。")
                    .at(match name {
                        "cache"=>r"%LOCALAPPDATA%\Google\Chrome\User Data\*\Cache",
                        "code cache"=>r"%LOCALAPPDATA%\Google\Chrome\User Data\*\Code Cache",
                        _=>r"%LOCALAPPDATA%\Google\Chrome\User Data\*\GPUCache",
                    })),
                _=>None,
            };
            if known.is_some() {
                return known;
            }
        }
        if under(&self.roaming) == Some(r"code\cacheddata") {
            return Some(
                review(
                    "VS Code 代码缓存",
                    "关闭 VS Code 后核对版本，只清理旧版本生成的缓存，保留 User 目录。",
                )
                .at(r"%APPDATA%\Code\CachedData"),
            );
        }
        if let Some(template) = download_template.filter(|_| matches!(name, "downloads" | "下载"))
        {
            return Some(
                review(
                    "下载目录",
                    "逐个核对已安装的软件包和已解压的归档。保留原始资料及唯一副本。",
                )
                .at(&template),
            );
        }
        if local.is_some() || under(&self.roaming).is_some() {
            match name {
                "logs"|"log" => return Some(review("应用日志","退出所属应用，确认无需排障或审计后，只删除旧的 .log 文件和轮转日志。")),
                "gpucache"|"code cache" => return Some(review("应用渲染缓存","确认属于浏览器或桌面应用，退出后优先使用应用自带的缓存清理功能。保留用户配置。")),
                _=>{}
            }
        }
        if lower.ends_with(r"\target\debug\incremental")
            || lower.ends_with(r"\target\release\incremental")
        {
            return Some(
                review(
                    "Rust 增量编译缓存",
                    "结束编译，确认是可重建的 Cargo 增量缓存后再清理。下次构建会变慢。",
                )
                .at(if lower.ends_with(r"\debug\incremental") {
                    r"…\target\debug\incremental"
                } else {
                    r"…\target\release\incremental"
                }),
            );
        }
        if matches!(name, "downloads" | "下载") {
            return Some(review(
                "下载目录",
                "逐个核对已安装的软件包和已解压的归档。保留原始资料及唯一副本。",
            ));
        }
        None
    }
}

pub fn actions(scan: &Scan, old: Option<&Scan>, scope: &str) -> Vec<Action> {
    collect(scan, old, scope, &Locations::current())
}

fn collect(scan: &Scan, old: Option<&Scan>, scope: &str, locations: &Locations) -> Vec<Action> {
    let previous: HashMap<_, _> = old
        .into_iter()
        .flat_map(|v| v.dirs.iter().chain(&v.files))
        .map(|(n, p)| (p.as_str(), *n))
        .collect();
    let mut found = Vec::new();
    let mut add = |path: &str, size: u64, file: bool, before: Option<u64>| {
        if size == 0 {
            return;
        }
        let Some(a) = locations.advice(path, file) else {
            return;
        };
        found.push(Action {
            path: path.into(),
            size,
            before,
            title: a.title.into(),
            note: a.note.into(),
            template: a.template,
            command: a.command,
            protected: a.protected,
        });
    };
    add(scope, scan.size, false, old.map(|s| s.size));
    for (n, path) in &scan.dirs {
        add(path, *n, false, previous.get(path.as_str()).copied());
    }
    for (n, path) in &scan.files {
        add(path, *n, true, previous.get(path.as_str()).copied());
    }
    // 大目录不能挤掉较小但可直接处理的缓存。下载文件优先于整个下载目录。
    found.sort_by_key(|a| {
        Reverse((
            a.protected,
            a.command.is_some(),
            a.template.is_some(),
            a.title == "下载的安装包或归档",
            a.before.map_or(0, |n| a.size.saturating_sub(n)),
            a.size,
        ))
    });
    let mut result: Vec<Action> = vec![];
    for item in found {
        if result.iter().any(|a| {
            Path::new(&item.path).starts_with(&a.path) || Path::new(&a.path).starts_with(&item.path)
        }) {
            continue;
        }
        if result
            .iter()
            .filter(|a| a.protected == item.protected)
            .count()
            >= if item.protected { 2 } else { 12 }
        {
            continue;
        }
        result.push(item);
    }
    result.sort_by_key(|a| (a.protected, a.command.is_none()));
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prioritize_commands_without_confusing_similar_names_or_system_files() {
        let mut loc = Locations {
            local: r"c:\demo\appdata\local".into(),
            home: r"c:\demo".into(),
            roaming: r"c:\demo\appdata\roaming".into(),
            python: Some("py.exe -3".into()),
            uv: true,
            npm: true,
        };
        let mut scan = Scan {
            dirs: vec![
                (20, r"C:\Demo\AppData\Local\pip\Cache".into()),
                (14, r"C:\Demo\AppData\Local\uv\cache".into()),
                (13, r"C:\Demo\AppData\Local\npm-cache".into()),
                (11, r"C:\Demo\AppData\Local\Temp".into()),
                (999, r"C:\Demo\AppData\Local\ThirdParty\pip\cache".into()),
                (888, r"C:\Windows\Installer".into()),
                (777, r"C:\Demo\AppData\Local\Programs\Ollama".into()),
                (666, r"C:\Demo\AppData\Local\Adobe\CameraRaw\Cache2".into()),
            ],
            files: vec![(555, r"C:\Demo\AppData\Local\wsl\{guid}\ext4.vhdx".into())],
            ..Default::default()
        };
        for i in 0..25 {
            scan.dirs
                .push((1000 + i, format!(r"C:\Demo\AppData\Local\{i}\Logs")));
        }
        let items = collect(&scan, None, "C:\\", &loc);
        assert_eq!(items.len(), 13);
        assert!(items[0].command.as_ref().unwrap().ends_with("cache purge"));
        assert!(items[1]
            .command
            .as_ref()
            .unwrap()
            .contains("uv.exe cache prune"));
        assert!(items[2]
            .command
            .as_ref()
            .unwrap()
            .contains("npm.cmd cache verify"));
        assert!(items[3..].iter().all(|a| a.command.is_none()));
        assert!(items.iter().any(|a| a.title.contains("Camera Raw")));
        assert!(items.last().unwrap().protected);
        assert!(!items.iter().any(|a| a.path.contains("ThirdParty")
            || a.path.contains("Installer")
            || a.path.contains("Ollama")));
        loc.python = None;
        loc.uv = false;
        loc.npm = false;
        assert!(collect(&scan, None, "C:\\", &loc)
            .iter()
            .all(|a| a.command.is_none()));
    }
}
