use serde::Serialize;
use serde_json::Value;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, State};

const DATA_FILE: &str = "sticky-tips.json";
const LOCATION_FILE: &str = "data-location.json";

#[derive(Default)]
pub struct Store(Mutex<()>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    data_dir: PathBuf,
    data: Option<Value>,
}

fn app_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_local_data_dir().map_err(|e| e.to_string())
}

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let default = app_dir(app)?;
    match fs::read(default.join(LOCATION_FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("数据目录设置损坏：{e}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(default),
        Err(e) => Err(format!("读取数据目录设置失败：{e}")),
    }
}

fn valid_symbol_groups(value: &Value) -> bool {
    value.as_array().is_some_and(|groups| groups.iter().all(|group| {
        group["id"].is_string() && group["title"].is_string()
            && group["entries"].as_array().is_some_and(|entries| entries.iter().all(|entry| {
                entry["value"].is_string() && entry["label"].is_string()
                    && entry.get("starColor").is_none_or(Value::is_string)
            }))
    }))
}

fn validate(data: &Value) -> Result<(), String> {
    if data.get("version").and_then(Value::as_u64) == Some(1)
        && ["todos", "prompts", "bookmarks"]
            .iter()
            .all(|name| data.get(name).is_some_and(Value::is_array))
        && data.get("paths").is_none_or(|paths| {
            paths.as_array().is_some_and(|items| {
                items.iter().all(|item| {
                    ["id", "title", "content", "category"].iter().all(|key| item[*key].is_string())
                })
            })
        })
        && data.get("commands").is_none_or(Value::is_array)
        && data.get("reminders").is_none_or(Value::is_array)
        && data.get("symbolGroups").is_none_or(valid_symbol_groups)
        && data.get("settings").is_some_and(Value::is_object)
    {
        Ok(())
    } else {
        Err("无法识别数据文件的结构或版本".into())
    }
}

fn snapshot(directory: PathBuf) -> Result<Snapshot, String> {
    let file = directory.join(DATA_FILE);
    let data = match fs::read(&file) {
        Ok(bytes) => {
            let value = serde_json::from_slice(&bytes)
                .map_err(|e| format!("{} 无法读取：{e}", file.display()))?;
            validate(&value)?;
            Some(value)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("{} 无法读取：{e}", file.display())),
    };
    Ok(Snapshot {
        data,
        data_dir: directory,
    })
}

fn write_json(path: &Path, data: &impl Serialize) -> Result<(), String> {
    let write = || -> Result<(), Box<dyn std::error::Error>> {
        let directory = path.parent().ok_or("缺少父目录")?;
        fs::create_dir_all(directory)?;
        let mut temp = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer_pretty(&mut temp, data)?;
        temp.write_all(b"\n")?;
        temp.as_file().sync_all()?;
        temp.persist(path)?;
        Ok(())
    };
    write().map_err(|e| format!("写入 {} 失败：{e}", path.display()))
}

fn load_active_snapshot(directory: PathBuf, default: &Path) -> Result<Snapshot, String> {
    let result = snapshot(directory)?;
    if result.data.is_none() && result.data_dir != default {
        return Err(format!(
            "自定义目录中的数据文件暂不可用：{}。请确认目录已挂载或同步完成后重试。",
            result.data_dir.join(DATA_FILE).display()
        ));
    }
    Ok(result)
}

#[tauri::command]
pub fn load_data(app: AppHandle, store: State<Store>) -> Result<Snapshot, String> {
    let _guard = store.0.lock().map_err(|e| e.to_string())?;
    load_active_snapshot(data_dir(&app)?, &app_dir(&app)?)
}

#[tauri::command]
pub fn save_data(app: AppHandle, store: State<Store>, data: Value) -> Result<(), String> {
    let _guard = store.0.lock().map_err(|e| e.to_string())?;
    validate(&data)?;
    let directory = data_dir(&app)?;
    let file = directory.join(DATA_FILE);
    if directory != app_dir(&app)? && !file.is_file() {
        return Err("自定义目录中的数据文件暂不可用，请确认目录已挂载或同步完成后重试".into());
    }
    write_json(&file, &data)
}

#[tauri::command]
pub fn change_data_directory(
    app: AppHandle,
    store: State<Store>,
    directory: PathBuf,
    data: Value,
) -> Result<Snapshot, String> {
    let _guard = store.0.lock().map_err(|e| e.to_string())?;
    if !directory.is_absolute() || !directory.is_dir() {
        return Err("请选择可访问的本地文件夹".into());
    }
    let mut target = snapshot(directory)?;
    if target.data.is_none() {
        validate(&data)?;
        write_json(&target.data_dir.join(DATA_FILE), &data)?;
        target.data = Some(data);
    }
    write_json(&app_dir(&app)?.join(LOCATION_FILE), &target.data_dir)?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn missing_custom_data_is_not_treated_as_first_run() {
        let default = tempfile::tempdir().unwrap();
        let custom = default.path().join("delayed-sync");
        assert!(load_active_snapshot(custom.clone(), default.path()).is_err());
        assert!(!custom.exists());
        fs::create_dir(&custom).unwrap();
        assert!(load_active_snapshot(custom.clone(), default.path()).is_err());
        let data = json!({"version": 1, "todos": [{"id": "existing"}], "prompts": [], "bookmarks": [], "settings": {}});
        write_json(&custom.join(DATA_FILE), &data).unwrap();
        assert_eq!(
            load_active_snapshot(custom, default.path()).unwrap().data,
            Some(data)
        );
        assert!(load_active_snapshot(default.path().into(), default.path())
            .unwrap()
            .data
            .is_none());
    }

    #[test]
    fn paths_and_tab_order_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let mut data = json!({
            "version": 1, "todos": [], "prompts": [], "bookmarks": [],
            "settings": {"tabs": [{"id": "path", "visible": true}, {"id": "todo", "visible": false}]},
            "paths": [{"id": "1", "title": "项目", "content": "D:\\项目", "category": ""}]
        });
        write_json(&dir.path().join(DATA_FILE), &data).unwrap();
        assert_eq!(snapshot(dir.path().into()).unwrap().data, Some(data.clone()));
        data["paths"] = json!([{"content": false}]);
        assert!(validate(&data).is_err());
    }

    #[test]
    fn command_lists_round_trip_and_legacy_files_stay_readable() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(DATA_FILE);
        let legacy = json!({"version": 1, "todos": [{"id": "todo-1"}], "prompts": [{"id": "prompt-1"}], "bookmarks": [], "settings": {"theme": "dark"}});
        write_json(&path, &legacy).unwrap();
        let mut upgraded = snapshot(directory.path().into()).unwrap().data.unwrap();
        assert_eq!(upgraded, legacy);
        upgraded["commands"] = json!([{"id": "command-1", "content": "git status\n  git log -1"}]);
        write_json(&path, &upgraded).unwrap();
        assert_eq!(snapshot(directory.path().into()).unwrap().data, Some(upgraded.clone()));
        upgraded["commands"] = json!("invalid");
        assert!(validate(&upgraded).is_err());
    }

    #[test]
    fn reminder_lists_round_trip_and_legacy_files_stay_readable() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(DATA_FILE);
        // 旧结构文件没有 reminders 键，仍然可用
        let legacy = json!({"version": 1, "todos": [], "prompts": [], "bookmarks": [], "settings": {}});
        write_json(&path, &legacy).unwrap();
        assert!(snapshot(directory.path().into()).unwrap().data.is_some());

        let mut upgraded = snapshot(directory.path().into()).unwrap().data.unwrap();
        upgraded["reminders"] = json!([{
            "id": "r-1",
            "label": "晨间拉伸",
            "time": "07:30",
            "days": [1, 2, 3, 4, 5],
            "repeat": "daily",
            "date": "",
            "enabled": true,
            "lastFiredAt": 0,
            "order": 0,
            "updatedAt": 1
        }]);
        write_json(&path, &upgraded).unwrap();
        assert_eq!(
            snapshot(directory.path().into()).unwrap().data,
            Some(upgraded.clone())
        );

        // 月度提醒的字段可往返，且旧数据不带新字段时仍可用
        upgraded["reminders"] = json!([{
            "id": "r-2",
            "label": "月度结算",
            "time": "09:30",
            "days": [],
            "monthDays": [1, 15],
            "monthEnd": true,
            "repeat": "monthly",
            "date": "",
            "enabled": true,
            "lastFiredAt": 0,
            "order": 1,
            "updatedAt": 1
        }]);
        write_json(&path, &upgraded).unwrap();
        assert_eq!(
            snapshot(directory.path().into()).unwrap().data,
            Some(upgraded.clone())
        );

        // 旧提醒不带 monthDays / monthEnd 仍能正常读取
        upgraded["reminders"] = json!([{
            "id": "r-3",
            "label": "晨间拉伸",
            "time": "07:30",
            "days": [1, 2],
            "repeat": "daily",
            "date": "",
            "enabled": true,
            "lastFiredAt": 0,
            "order": 0,
            "updatedAt": 1
        }]);
        write_json(&path, &upgraded).unwrap();
        assert!(snapshot(directory.path().into()).unwrap().data.is_some());

        // reminders 必须是数组
        upgraded["reminders"] = json!("invalid");
        assert!(validate(&upgraded).is_err());
    }

    #[test]
    fn symbol_groups_round_trip_and_reject_damaged_entries() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(DATA_FILE);
        let mut data = json!({"version":1,"todos":[],"prompts":[],"bookmarks":[],"settings":{},
            "symbolGroups":[{"id":"my-stars","title":"收藏","entries":[{"value":"🔴★","label":"红星","starColor":"#d63c3c"}]}]});
        write_json(&path, &data).unwrap();
        assert_eq!(snapshot(directory.path().into()).unwrap().data, Some(data.clone()));
        data["symbolGroups"][0]["entries"] = json!("invalid");
        assert!(validate(&data).is_err());
        data["symbolGroups"] = json!([]);
        assert!(validate(&data).is_ok());
    }

    #[test]
    fn snapshots_survive_replacement_and_reject_corrupt_data() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(DATA_FILE);
        assert!(snapshot(directory.path().into()).unwrap().data.is_none());
        let old =
            json!({"version": 1, "todos": [], "prompts": [], "bookmarks": [], "settings": {}});
        write_json(&path, &old).unwrap();
        let next = json!({"version": 1, "todos": [], "prompts": [], "bookmarks": [], "settings": {"theme": "dark"}});
        write_json(&path, &next).unwrap();
        assert_eq!(snapshot(directory.path().into()).unwrap().data, Some(next));
        fs::write(&path, b"broken").unwrap();
        assert!(snapshot(directory.path().into()).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"broken");
    }
}
