use serde_json::Value;
fn valid_symbol_groups(value: &Value) -> bool {
    value.as_array().is_some_and(|groups| {
        groups.iter().all(|group| {
            group["id"].is_string()
                && group["title"].is_string()
                && group["entries"].as_array().is_some_and(|entries| {
                    entries.iter().all(|entry| {
                        entry["value"].is_string()
                            && entry["label"].is_string()
                            && entry.get("starColor").is_none_or(Value::is_string)
                    })
                })
        })
    })
}

pub fn validate(data: &Value) -> Result<(), String> {
    if let Some(projects) = data.get("launchProjects") {
        for project in projects.as_array().ok_or("启动项目列表无效")? {
            super::launcher::validate(project)?;
        }
    }
    if data.get("version").and_then(Value::as_u64) == Some(1)
        && ["todos", "prompts", "bookmarks"]
            .iter()
            .all(|name| data.get(name).is_some_and(Value::is_array))
        && data.get("paths").is_none_or(|paths| {
            paths.as_array().is_some_and(|items| {
                items.iter().all(|item| {
                    ["id", "title", "content", "category"]
                        .iter()
                        .all(|key| item[*key].is_string())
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

#[cfg(test)]
mod legacy {
    use super::*;
    use serde::Serialize;
    use std::{
        fs, io,
        io::Write,
        path::{Path, PathBuf},
    };
    const DATA_FILE: &str = "sticky-tips.json";
    struct Snapshot {
        data: Option<Value>,
        data_dir: PathBuf,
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
            assert_eq!(
                snapshot(dir.path().into()).unwrap().data,
                Some(data.clone())
            );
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
            upgraded["commands"] =
                json!([{"id": "command-1", "content": "git status\n  git log -1"}]);
            write_json(&path, &upgraded).unwrap();
            assert_eq!(
                snapshot(directory.path().into()).unwrap().data,
                Some(upgraded.clone())
            );
            upgraded["commands"] = json!("invalid");
            assert!(validate(&upgraded).is_err());
        }

        #[test]
        fn reminder_lists_round_trip_and_legacy_files_stay_readable() {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join(DATA_FILE);
            // 旧结构文件没有 reminders 键，仍然可用
            let legacy =
                json!({"version": 1, "todos": [], "prompts": [], "bookmarks": [], "settings": {}});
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
            assert_eq!(
                snapshot(directory.path().into()).unwrap().data,
                Some(data.clone())
            );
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
}
