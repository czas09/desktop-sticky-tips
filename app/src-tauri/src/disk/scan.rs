use super::Result;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::BinaryHeap,
    fs,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf, Prefix},
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use windows_sys::Win32::Storage::FileSystem::*;

#[derive(Clone, Serialize, Debug)]
pub struct Volume {
    pub root: String,
    pub serial: u32,
    pub total: u64,
    pub used: u64,
}

pub fn volume(path: &Path) -> Result<Volume> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err("请选择本地磁盘。".into());
    };
    let Prefix::Disk(letter) = prefix.kind() else {
        return Err("不支持网络或设备路径。".into());
    };
    if parts.next() != Some(Component::RootDir) || !letter.is_ascii_alphabetic() {
        return Err("请使用带盘符的绝对路径。".into());
    }
    let root = format!("{}:\\", letter.to_ascii_uppercase() as char);
    let wide: Vec<_> = root.encode_utf16().chain([0]).collect();
    let (mut available, mut total, mut serial) = (0, 0, 0);
    unsafe {
        // DRIVE_FIXED。容量及可用空间采用同一用户配额口径。
        if GetDriveTypeW(wide.as_ptr()) != 3
            || GetVolumeInformationW(
                wide.as_ptr(),
                null_mut(),
                0,
                &mut serial,
                null_mut(),
                null_mut(),
                null_mut(),
                0,
            ) == 0
            || GetDiskFreeSpaceExW(wide.as_ptr(), &mut available, &mut total, null_mut()) == 0
            || total == 0
        {
            return Err("仅支持可访问的本地固定磁盘。".into());
        }
    }
    Ok(Volume {
        root,
        serial,
        total,
        used: total.saturating_sub(available),
    })
}

pub fn volumes() -> Vec<Volume> {
    let mask = unsafe { GetLogicalDrives() };
    (0..26)
        .filter(|i| mask & (1 << i) != 0)
        .filter_map(|i| volume(Path::new(&format!("{}:\\", (b'A' + i) as char))).ok())
        .collect()
}

fn excluded(meta: &fs::Metadata) -> bool {
    meta.file_attributes()
        & (FILE_ATTRIBUTE_REPARSE_POINT
            | FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

// 每一级都检查，不能通过联接把本地扫描引到其他卷或网络路径。
pub fn scope(path: &str) -> Result<(Volume, String)> {
    let p = Path::new(path);
    let drive = volume(p)?;
    let mut current = PathBuf::from(&drive.root);
    for part in p.components().skip(2) {
        let Component::Normal(name) = part else {
            return Err("目录路径无效。".into());
        };
        current.push(name);
        let m = fs::symlink_metadata(&current).map_err(|_| "目录不存在或无权访问。")?;
        if excluded(&m) || !m.is_dir() {
            return Err("请避开目录联接、占位文件和符号链接。".into());
        }
    }
    Ok((drive, current.to_string_lossy().into_owned()))
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct Scan {
    pub at: i64,
    pub size: u64,
    pub count: u64,
    pub skipped: u64,
    pub dirs: Vec<(u64, String)>,
    pub files: Vec<(u64, String)>,
}

type Top = BinaryHeap<Reverse<(u64, String)>>;
fn retain(heap: &mut Top, max: usize, size: u64, path: &Path) {
    let Some(path) = path.to_str().filter(|s| s.len() <= 1024 && size > 0) else {
        return;
    };
    if heap.len() == max {
        let Reverse((minimum, _)) = heap.peek().unwrap();
        if size <= *minimum {
            return;
        }
        heap.pop();
    }
    heap.push(Reverse((size, path.to_owned())))
}

pub fn scan(root: &Path, cancel: &AtomicBool, mut progress: impl FnMut(u64)) -> Result<Scan> {
    // 深度优先，只保留当前父链的枚举句柄；不跟随重解析点，不打开文件。
    let open = fs::read_dir(root).map_err(|_| "无法读取此目录。")?;
    let mut stack = vec![(root.to_owned(), open, 0u64)];
    let mut last = Instant::now();
    let (mut dirs, mut files) = (Top::new(), Top::new());
    let mut result = Scan::default();
    while let Some((_, entries, total)) = stack.last_mut() {
        if cancel.load(Ordering::Relaxed) {
            return Err("扫描已停止".into());
        }
        if last.elapsed().as_millis() >= 400 {
            progress(result.count);
            last = Instant::now()
        }
        let Some(entry) = entries.next() else {
            let (path, _, size) = stack.pop().unwrap();
            if let Some(parent) = stack.last_mut() {
                parent.2 = parent.2.saturating_add(size);
                retain(&mut dirs, 4096, size, &path);
            } else {
                result.size = size
            }
            continue;
        };
        let Ok(entry) = entry else {
            result.skipped += 1;
            continue;
        };
        let Ok(meta) = entry.metadata() else {
            result.skipped += 1;
            continue;
        };
        if excluded(&meta) {
            result.skipped += 1;
            continue;
        }
        if meta.is_dir() {
            let path = entry.path();
            if stack.len() < 256 {
                if let Ok(dir) = fs::read_dir(&path) {
                    stack.push((path, dir, 0));
                    continue;
                }
            }
            result.skipped += 1;
        } else if meta.is_file() {
            *total = total.saturating_add(meta.len());
            result.count += 1;
            if meta.len() >= 1_000_000_000 {
                retain(&mut files, 100, meta.len(), &entry.path())
            }
        }
    }
    result.at = chrono::Local::now().timestamp_millis();
    result.dirs = dirs.into_sorted_vec().into_iter().map(|v| v.0).collect();
    result.files = files.into_sorted_vec().into_iter().map(|v| v.0).collect();
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_and_cancel() {
        let tmp = tempfile::tempdir().unwrap();
        let child = tmp.path().join("测试");
        fs::create_dir(&child).unwrap();
        fs::write(child.join("one"), [7; 23]).unwrap();
        fs::write(tmp.path().join("two"), [1; 2]).unwrap();
        let v = scan(tmp.path(), &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!((v.size, v.count, v.dirs[0].0), (25, 2, 23));
        assert!(scan(tmp.path(), &AtomicBool::new(true), |_| {}).is_err());
        assert!(scope(r"\\server\share").is_err());
        assert!(scope(r"D:\..\x").is_err());
        assert!(scope(tmp.path().to_str().unwrap()).is_ok());
        assert!(!volumes().is_empty());
    }
}
