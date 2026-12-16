use std::path::{Component, Path, Prefix};
use std::process::Command;

fn explorer_command(path: &Path) -> Result<Command, String> {
    if !path.is_absolute()
        || !matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(_)))
    {
        return Err("请使用带盘符的本地绝对路径".into());
    }
    let metadata = path.metadata().map_err(|e| format!("无法访问路径：{e}"))?;
    let mut command = Command::new("explorer.exe");
    // 只在资源管理器中选中文件，不执行文件或脚本。
    if metadata.is_file() {
        command.arg("/select,");
    } else if !metadata.is_dir() {
        return Err("请选择文件或文件夹".into());
    }
    command.arg(path);
    Ok(command)
}

#[tauri::command]
pub async fn reveal_path(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        explorer_command(Path::new(&path))?
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn reveal_only_local_files_and_directories() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("项目 资料,说明.md");
        std::fs::write(&file, "").unwrap();
        let folder = explorer_command(dir.path()).unwrap();
        assert_eq!(
            folder.get_args().collect::<Vec<_>>(),
            [dir.path().as_os_str()]
        );
        let select = explorer_command(&file).unwrap();
        assert_eq!(
            select.get_args().collect::<Vec<_>>(),
            [std::ffi::OsStr::new("/select,"), file.as_os_str()]
        );
        assert!(explorer_command(&dir.path().join("missing")).is_err());
        for invalid in [
            "relative",
            "https://example.org",
            r"\\host\share",
            r"\\.\C:\",
        ] {
            assert!(explorer_command(Path::new(invalid)).is_err());
        }
    }
}
