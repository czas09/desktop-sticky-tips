use serde_json::{json, Value};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
};

fn git(path: &str, args: &[&str]) -> Result<String, String> {
    if !Path::new(path).is_absolute() || !Path::new(path).is_dir() {
        return Err("仓库目录不存在，请检查仓库设置".into());
    }
    let mut cmd = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .args([
            "--no-pager",
            "--literal-pathspecs",
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "color.ui=false",
            "-c",
            "core.quotePath=false",
            "-c",
            "log.showSignature=false",
            "-C",
            path,
        ])
        // Also block transports on older Git versions without --no-lazy-fetch.
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动 Git，请检查 Git 安装和 PATH")?;
    let mut bytes = Vec::new();
    let limit = if args[0] == "diff" || args[0] == "show" {
        512 * 1024
    } else {
        16 * 1024 * 1024
    };
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(limit + 1)
        .read_to_end(&mut bytes);
    let overflow = bytes.len() > limit as usize;
    if overflow || read.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    read.map_err(|e| e.to_string())?;
    let mut out = String::from_utf8_lossy(&bytes).into_owned();
    if overflow && limit == 512 * 1024 {
        out.push_str("\n… 内容过长，仅显示前 512 KiB")
    } else if overflow {
        return Err("仓库数据过大，请减少加载的历史记录".into());
    } else if !status.success() {
        return Err(format!(
            "Git {} 读取失败，请检查仓库、访问权限和 Git 版本",
            args[0]
        ));
    }
    Ok(out)
}

fn main_status(root: &str, head: &str) -> Result<Value, String> {
    let refs = git(
        root,
        &[
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads/main",
            "refs/remotes/origin/main",
        ],
    )?;
    for (reference, label) in [
        ("refs/heads/main", "main"),
        ("refs/remotes/origin/main", "origin/main"),
    ] {
        let Some(id) = refs
            .lines()
            .filter_map(|line| line.split_once(' '))
            .find_map(|(name, id)| (name == reference).then_some(id))
        else {
            continue;
        };
        let mut info = json!({"id":id,"label":label});
        if head != "(initial)" {
            let range = format!("{head}...{id}");
            if let Ok(counts) = git(root, &["rev-list", "--left-right", "--count", &range, "--"]) {
                if let Some((ahead, behind)) = counts.trim().split_once('\t') {
                    info["ahead"] = json!(ahead);
                    info["behind"] = json!(behind);
                }
            }
        }
        return Ok(info);
    }
    Ok(Value::Null)
}

fn snapshot(path: &str, count: usize, worktree: bool) -> Result<Value, String> {
    let root = git(path, &["rev-parse", "--show-toplevel"])?;
    let root = root.trim_end();
    let status = git(
        root,
        &[
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-renames",
            "--ignore-submodules=dirty",
        ],
    )?;
    let mut head = "";
    let mut branch = "";
    let mut tracking = "";
    let mut changes = vec![];
    for line in status.lines() {
        if let Some(v) = line.strip_prefix("# branch.oid ") {
            head = v
        } else if let Some(v) = line.strip_prefix("# branch.head ") {
            branch = v
        } else if let Some(v) = line.strip_prefix("# branch.ab ") {
            tracking = v
        } else if let Some(v) = line.strip_prefix("1 ") {
            changes.push(format!("{}  {}", &v[..2], v.splitn(8, ' ').last().unwrap()))
        } else if let Some(v) = line.strip_prefix("u ") {
            changes.push(format!("冲突  {}", v.splitn(10, ' ').last().unwrap()))
        } else if !line.starts_with('#') {
            changes.push(line.to_owned())
        }
    }
    let trees = git(root, &["worktree", "list", "--porcelain", "-z"])?;
    let mut args = vec![
        "log",
        "--topo-order",
        "--decorate=full",
        "--format=%H%x00%P%x00%an%x00%as%x00%s%x00%D%x00",
    ];
    let main = if worktree {
        main_status(root, head)?
    } else {
        Value::Null
    };
    if !worktree {
        args.extend(["--branches", "--remotes", "--tags"]);
    } else if let Some(id) = main["id"].as_str() {
        args.push(id);
    }
    let max = format!("-{}", count + 1);
    args.push(&max);
    if head != "(initial)" {
        args.push("HEAD")
    }
    args.push("--");
    let log = if worktree && main.is_null() && head == "(initial)" {
        String::new()
    } else {
        git(root, &args)?
    };
    let mut commits = vec![];
    for row in log.split('\0').collect::<Vec<_>>().chunks_exact(6) {
        commits.push(json!({"id":row[0].trim(),"parents":row[1].split_whitespace().collect::<Vec<_>>(),"author":row[2],"date":row[3],"title":row[4],"refs":row[5]}))
    }
    let more = commits.len() > count;
    commits.truncate(count);
    Ok(
        json!({"main":main,"root":root,"head":head,"branch":branch,"tracking":tracking,"changes":changes,"trees":trees,"commits":commits,"more":more}),
    )
}

fn read(
    path: String,
    count: usize,
    revision: Option<String>,
    file: Option<String>,
    staged: bool,
    worktree: bool,
) -> Result<Value, String> {
    let Some(id) = revision else {
        return snapshot(&path, count.clamp(1, 5000), worktree);
    };
    if id != "working"
        && (!matches!(id.len(), 40 | 64) || !id.bytes().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("提交编号无效".into());
    }
    let query = |cached: bool| {
        let mut args = if id == "working" {
            if cached {
                vec!["diff", "--cached"]
            } else {
                vec!["diff"]
            }
        } else {
            vec![
                "show",
                "--first-parent",
                if file.is_some() {
                    "--format="
                } else {
                    "--format=%B"
                },
                &id,
            ]
        };
        args.extend([
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--no-renames",
            "--ignore-submodules=dirty",
        ]);
        if let Some(name) = file.as_deref() {
            args.extend(["-p", "--", name]);
        } else {
            args.extend(["--raw", "--numstat", "-z", "--"]);
        }
        git(&path, &args)
    };
    if file.is_some() {
        return query(staged).map(Value::String);
    }
    if id == "working" {
        return Ok(json!({"staged":query(true)?,"unstaged":query(false)?}));
    }
    Ok(json!({"commit":query(false)?}))
}

#[tauri::command]
pub async fn git_read(
    path: String,
    count: usize,
    revision: Option<String>,
    file: Option<String>,
    staged: Option<bool>,
    worktree: Option<bool>,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        read(
            path,
            count,
            revision,
            file,
            staged.unwrap_or(false),
            worktree.unwrap_or(false),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_history_and_changes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().to_str().unwrap();
        let run = |args: &[&str]| {
            let result = Command::new("git")
                .current_dir(path)
                .args([
                    "-c",
                    "user.name=Test",
                    "-c",
                    "user.email=test@example.org",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .output()
                .unwrap();
            assert!(result.status.success(), "{:?}", result);
        };
        run(&["init", "-b", "main"]);
        assert_eq!(snapshot(path, 200, false).unwrap()["commits"], json!([]));
        assert_eq!(snapshot(path, 200, true).unwrap()["main"], Value::Null);
        run(&["commit", "--allow-empty", "-m", "initial"]);
        run(&["worktree", "add", "-b", "feature", "feature-tree"]);
        let tree = temp.path().join("feature-tree");
        let tree = tree.to_str().unwrap();
        run(&["-C", tree, "commit", "--allow-empty", "-m", "feature"]);
        run(&["switch", "-c", "unrelated"]);
        run(&["commit", "--allow-empty", "-m", "unrelated"]);
        run(&["switch", "main"]);
        run(&["commit", "--allow-empty", "-m", "main update"]);
        let focused = snapshot(tree, 200, true).unwrap();
        assert_eq!(focused["branch"], "feature");
        assert_eq!(focused["main"]["ahead"], "1");
        assert_eq!(focused["main"]["behind"], "1");
        assert_eq!(focused["commits"].as_array().unwrap().len(), 3);
        run(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
        run(&["branch", "-m", "trunk"]);
        assert_eq!(
            snapshot(tree, 200, true).unwrap()["main"]["label"],
            "origin/main"
        );
        run(&["branch", "-m", "main"]);
        run(&["switch", "-c", "topic"]);
        let file = temp.path().join("中文.txt");
        std::fs::write(&file, "first\n").unwrap();
        run(&["add", "中文.txt"]);
        run(&["commit", "-m", "新增"]);
        run(&["switch", "main"]);
        run(&["merge", "--no-ff", "topic", "-m", "merged"]);
        run(&["tag", "v1"]);
        run(&["worktree", "add", "--detach", "other", "HEAD"]);
        std::fs::write(&file, "second\n").unwrap();
        let data = snapshot(path, 2, false).unwrap();
        assert_eq!(data["more"], true);
        assert_eq!(data["commits"][0]["parents"].as_array().unwrap().len(), 2);
        assert!(data["commits"][0]["refs"]
            .as_str()
            .unwrap()
            .contains("refs/tags/v1"));
        assert_eq!(data["commits"][1]["title"], "新增");
        assert!(data["trees"].as_str().unwrap().contains("detached"));
        assert_eq!(data["changes"][0], ".M  中文.txt");
        for (revision, expected) in [
            (data["head"].as_str().unwrap(), "+first"),
            ("working", "+second"),
        ] {
            assert!(
                read(path.into(), 1, Some(revision.into()), None, false, false)
                    .unwrap()
                    .to_string()
                    .contains("中文.txt")
            );
            assert!(read(
                path.into(),
                1,
                Some(revision.into()),
                Some("中文.txt".into()),
                false,
                false
            )
            .unwrap()
            .as_str()
            .unwrap()
            .contains(expected));
        }
    }
}
