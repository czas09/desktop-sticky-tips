#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bridge;
mod browser;
mod db;
mod desktop;
mod disk;
mod git;
mod launcher;
mod metadata;
mod paths;
mod reading;
mod reminder;
mod schedule;
mod storage;
mod tools;
mod wire;
mod usage;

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
async fn exit_app(app: AppHandle, state: tauri::State<'_, disk::Disk>) -> Result<(), String> {
    disk::shutdown(state);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn show_window(app: AppHandle) -> Result<(), String> {
    desktop::restore(&app)
}

const UPDATE_EXIT: &str = "--quit-for-update";

fn update_target(args: &[String]) -> Option<u32> {
    match args {
        [_, flag, pid] if flag == UPDATE_EXIT => pid.parse().ok(),
        _ => None,
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(pid) = update_target(&args) {
                if pid == std::process::id() {
                    desktop::request_quit(app, true);
                }
            } else {
                let _ = desktop::restore(app);
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_notification::init())
        .manage(db::Store::default())
        .manage(usage::Usage::default())
        .manage(disk::Disk::default())
        .manage(reminder::Reminders::default())
        .setup(|app| {
            // 若请求到达前原实例已经退出，辅助进程不能变成新的桌面实例。
            if std::env::args().nth(1).as_deref() == Some(UPDATE_EXIT) {
                app.handle().exit(0);
                return Ok(());
            }
            desktop::setup(app.handle())?;
            bridge::start(app.handle().clone());
            reminder::setup(app.handle());
            disk::setup(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            disk::disk_volumes,
            disk::disk_detail,
            disk::disk_start,
            disk::disk_stop,
            disk::disk_settings,
            disk::disk_thread,
            usage::usage_snapshot,
            usage::usage_session,
            usage::usage_refresh,
            usage::usage_clear_cache,
            bridge::mcp_admin,
            db::export_backup,
            db::recover_data,
            db::directory_summary,
            db::data_sequence,
            db::load_data,
            reading::load_reading,
            reading::save_reading,
            db::apply_changes,
            db::change_data_directory,
            metadata::page_metadata,
            browser::browser_page,
            exit_app,
            show_window,
            open_bookmark,
            paths::reveal_path,
            launcher::launch_project,
            desktop::configure_window,
            desktop::current_hotkey,
            desktop::hide_window,
            desktop::set_compact_window,
            git::git_read,
            git::git_sync_main,
            reminder::next_reminder,
            reminder::test_reminder,
        ])
        .run(tauri::generate_context!())
        .expect("桌面小贴士启动失败");
}

#[test]
fn update_request_requires_an_explicit_target() {
    let parse =
        |args: &[&str]| update_target(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert_eq!(parse(&["tips", UPDATE_EXIT, "42"]), Some(42));
    assert_eq!(parse(&["tips"]), None);
    assert_eq!(parse(&["tips", UPDATE_EXIT]), None);
    assert_eq!(parse(&["tips", UPDATE_EXIT, "invalid"]), None);
    assert_eq!(parse(&["tips", "--open", "42"]), None);
}
