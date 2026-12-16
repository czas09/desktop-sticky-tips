#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod desktop;
mod git;
mod launcher;
mod metadata;
mod paths;
mod reminder;
mod storage;

use tauri::AppHandle;
use tauri_plugin_shell::ShellExt;

#[tauri::command]
#[allow(deprecated)]
fn open_bookmark(app: AppHandle, url: String) -> Result<(), String> {
    let url = metadata::web_url(&url)?;
    app.shell()
        .open(url.as_str(), None)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn exit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
fn show_window(app: AppHandle) -> Result<(), String> {
    desktop::restore(&app)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            let _ = desktop::restore(app);
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .manage(storage::Store::default())
        .manage(reminder::Reminders::default())
        .setup(|app| {
            desktop::setup(app.handle())?;
            reminder::setup(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            storage::load_data,
            storage::save_data,
            storage::change_data_directory,
            metadata::page_metadata,
            exit_app,
            show_window,
            open_bookmark,
            paths::reveal_path,
            launcher::list_projects,
            launcher::launch_project,
            desktop::configure_window,
            desktop::current_hotkey,
            desktop::hide_window,
            desktop::set_compact_window,
            git::git_read,
            git::git_sync_main,
            reminder::sync_reminders,
            reminder::next_reminder,
            reminder::test_reminder,
        ])
        .run(tauri::generate_context!())
        .expect("桌面小贴士启动失败");
}
