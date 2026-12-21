use std::{error::Error, sync::Mutex};

use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, PhysicalPosition, Theme, WebviewWindow, WindowEvent,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

const WINDOW_LABEL: &str = "main";
const DEFAULT_SHORTCUTS: [&str; 4] = [
    "Alt+Space",
    "Alt+Shift+Space",
    "Ctrl+Alt+Space",
    "Ctrl+Shift+Space",
];

struct RegisteredShortcut {
    shortcut: Shortcut,
    name: String,
}

#[derive(Default)]
struct DesktopShortcut(Mutex<Option<RegisteredShortcut>>);

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn Error>> {
    let window = main_window(app)?;
    window.set_skip_taskbar(true)?;
    window.set_always_on_top(true)?;
    place_at_right(&window)?;

    #[cfg(windows)]
    native::install(&window)?;
    apply_material(&window, window.theme().unwrap_or(Theme::Light));
    apply_corner_rounding(&window);

    let window_for_events = window.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = hide(&window_for_events);
        }
        WindowEvent::ThemeChanged(theme) => apply_material(&window_for_events, *theme),
        _ => {}
    });

    install_tray(app)?;
    let shortcut = DEFAULT_SHORTCUTS.iter().find_map(|&name| {
        let shortcut = name.parse::<Shortcut>().ok()?;
        register_shortcut(app, shortcut).ok()?;
        Some(RegisteredShortcut {
            shortcut,
            name: name.to_owned(),
        })
    });
    if shortcut.is_none() {
        eprintln!("全局快捷键均已被占用，请从系统托盘打开窗口并修改快捷键。");
    }
    app.manage(DesktopShortcut(Mutex::new(shortcut)));
    restore(app)?;
    Ok(())
}

pub fn restore(app: &AppHandle) -> Result<(), String> {
    show(&main_window(app)?)
}

#[tauri::command]
pub fn current_hotkey(app: AppHandle) -> Option<String> {
    let state = app.try_state::<DesktopShortcut>()?;
    let current = state.0.lock().ok()?;
    current.as_ref().map(|entry| entry.name.clone())
}

#[tauri::command]
pub fn configure_window(
    app: AppHandle,
    always_on_top: bool,
    dock_edge_hide: bool,
    global_hotkey: String,
    theme: String,
) -> Result<String, String> {
    let window = main_window(&app)?;
    let theme = match theme.as_str() {
        "system" => None,
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => return Err("主题设置无效。".into()),
    };
    let name = global_hotkey.trim();
    let shortcut = name
        .parse::<Shortcut>()
        .map_err(|_| "快捷键格式无效，请输入类似 Alt+Space 或 Ctrl+Shift+K 的组合。")?;
    let state = app.state::<DesktopShortcut>();
    let mut current = state.0.lock().map_err(|_| "无法读取当前快捷键。")?;
    let changed = current.as_ref().is_none_or(|old| old.shortcut != shortcut);
    if changed {
        register_shortcut(&app, shortcut).map_err(|_| match current.as_ref() {
            Some(old) => format!("快捷键 {name} 不可用，当前仍使用 {}。", old.name),
            None => format!("快捷键 {name} 不可用，请换一个组合。"),
        })?;
    }

    let apply = || -> Result<(), String> {
        window
            .set_always_on_top(always_on_top)
            .map_err(|_| "无法更新窗口置顶状态。")?;
        window.set_theme(theme).map_err(|_| "无法更新窗口主题。")?;
        apply_material(
            &window,
            theme.unwrap_or_else(|| window.theme().unwrap_or(Theme::Light)),
        );
        #[cfg(windows)]
        native::set_enabled(&window, dock_edge_hide)?;
        #[cfg(not(windows))]
        let _ = dock_edge_hide;
        Ok(())
    };
    if let Err(error) = apply() {
        if changed {
            let _ = app.global_shortcut().unregister(shortcut);
        }
        return Err(error);
    }

    if changed {
        if let Some(old) = current.as_ref() {
            if app.global_shortcut().unregister(old.shortcut).is_err() {
                let _ = app.global_shortcut().unregister(shortcut);
                return Err(format!("无法替换原快捷键 {}。", old.name));
            }
        }
        *current = Some(RegisteredShortcut {
            shortcut,
            name: name.to_owned(),
        });
    }
    Ok(current
        .as_ref()
        .map_or(name, |entry| &entry.name)
        .to_owned())
}

#[tauri::command]
pub fn hide_window(app: AppHandle) -> Result<(), String> {
    hide(&main_window(&app)?)
}

#[tauri::command]
pub fn set_compact_window(app: AppHandle, compact: bool) -> Result<(), String> {
    #[cfg(windows)]
    return native::set_compact(&main_window(&app)?, compact);
    #[cfg(not(windows))]
    {
        let _ = (app, compact);
        Err("桌面小窗需要 Windows。".into())
    }
}

fn main_window(app: &AppHandle) -> Result<WebviewWindow, String> {
    app.get_webview_window(WINDOW_LABEL)
        .ok_or_else(|| "找不到小贴士主窗口。".into())
}

fn place_at_right(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window.primary_monitor()? else {
        return Ok(());
    };
    let work = monitor.work_area();
    let size = window.outer_size()?;
    let gap = (16.0 * monitor.scale_factor()).round() as i32;
    let x = work.position.x + (work.size.width as i32 - size.width as i32 - gap).max(0);
    window.set_size(tauri::PhysicalSize::new(size.width, work.size.height))?;
    window.set_position(PhysicalPosition::new(x, work.position.y))
}

fn register_shortcut(
    app: &AppHandle,
    shortcut: Shortcut,
) -> Result<(), tauri_plugin_global_shortcut::Error> {
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                window_action(app, toggle_shortcut);
            }
        })
}

pub fn request_quit(app: &AppHandle, updating: bool) {
    if let Ok(window) = main_window(app) {
        let _ = window.emit_to("main", "save-before-quit", updating);
    }
}

fn install_tray(app: &AppHandle) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show_tips", "显示小贴士", true, None::<&str>)?;
    let hide_item = MenuItem::with_id(app, "hide_tips", "隐藏小贴士", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit_tips", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &hide_item, &quit_item])?;
    let mut tray = TrayIconBuilder::with_id("sticky_tips")
        .menu(&menu)
        .tooltip("桌面小贴士")
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show_tips" => window_action(app, show),
            "hide_tips" => window_action(app, hide),
            "quit_tips" => request_quit(app, false),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window_action(tray.app_handle(), toggle);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

fn window_action(app: &AppHandle, action: fn(&WebviewWindow) -> Result<(), String>) {
    if let Ok(window) = main_window(app) {
        let target = window.clone();
        let _ = window.run_on_main_thread(move || {
            if let Err(error) = action(&target) {
                eprintln!("{error}");
            }
        });
    }
}

fn toggle_shortcut(window: &WebviewWindow) -> Result<(), String> {
    // WebView2 子窗口可能持有键盘焦点，使用顶层前台窗口判断，不影响托盘的显示/隐藏语义。
    #[cfg(windows)]
    let focused = {
        let hwnd = window.hwnd().map_err(|e| e.to_string())?;
        // SAFETY: GetForegroundWindow 无参数，返回的句柄仅用于比较。
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() == hwnd.0 }
    };
    #[cfg(not(windows))]
    let focused = window.is_focused().map_err(|_| "无法读取窗口焦点。")?;
    if focused {
        toggle(window)
    } else {
        show(window)
    }
}

fn toggle(window: &WebviewWindow) -> Result<(), String> {
    let visible = window.is_visible().map_err(|_| "无法读取窗口状态。")?;
    let minimized = window.is_minimized().map_err(|_| "无法读取窗口状态。")?;
    #[cfg(windows)]
    let collapsed = native::is_collapsed() || native::is_compact();
    #[cfg(not(windows))]
    let collapsed = false;
    if visible && !minimized && !collapsed {
        hide(window)
    } else {
        show(window)
    }
}

fn show(window: &WebviewWindow) -> Result<(), String> {
    #[cfg(windows)]
    {
        native::set_compact(window, false)?;
        native::hold_open(window)?;
        // 改尺寸后确认圆角属性仍在（DWM 属性跟随窗口，但紧凑/展开会重建可视区域）。
        apply_corner_rounding(window);
    }
    window.show().map_err(|_| "无法显示小贴士窗口。")?;
    if window.is_minimized().map_err(|_| "无法读取窗口状态。")? {
        window.unminimize().map_err(|_| "无法还原小贴士窗口。")?;
    }
    window
        .set_focus()
        .map_err(|_| "无法聚焦小贴士窗口。".into())
}

fn hide(window: &WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|_| "无法隐藏小贴士窗口。")?;
    #[cfg(windows)]
    native::hold_open(window)?;
    Ok(())
}

/// 让 DWM 负责窗口轮廓的圆角。
///
/// WebView2 在 Windows 上是分层子窗口（`Intermediate D3D Window`），
/// 由合成器直接绘制到屏幕上：父窗口的 `SetWindowRgn` 裁不到它，
/// 网页层圆角之外的那一圈就会露出 Mica 材质层的冷白底色（F3F3F3），
/// 表现为四个角上的白月牙（深色主题是 202020，与面板接近所以看不出来）。
/// DWM 的窗口圆角是在合成层做的，能同时裁掉材质层与网页层，弧角因此是真正透明的。
fn apply_corner_rounding(window: &WebviewWindow) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Dwm::{
            DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        };
        let Ok(hwnd) = window.hwnd() else {
            return;
        };
        // Win11 的圆角半径是 8 DIP，网页层按这个半径铺满，弧内侧再补一道细描边。
        let preference = DWMWCP_ROUND;
        // SAFETY: 属性值在调用期间有效，DWM 只读取该缓冲区。
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd.0,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &preference as *const _ as *const core::ffi::c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }
    }
    #[cfg(not(windows))]
    let _ = window;
}

fn apply_material(window: &WebviewWindow, theme: Theme) {
    #[cfg(windows)]
    {
        let dark = theme == Theme::Dark;
        let (r, g, b) = if dark { (24, 24, 27) } else { (251, 234, 177) };
        let acrylic = if dark { (r, g, b, 120) } else { (r, g, b, 96) };
        // 材质层只是窗口底色：窗口轮廓的圆角由 region 与 DWM 共同裁出，
        // 两者半径一致，弧内侧不会露出底色，因此这里保留 Mica 的毛玻璃观感即可。
        // 三种材质都不可用时（例如系统版本过低），退回到纯色底。
        let material = window_vibrancy::apply_mica(window, Some(dark))
            .or_else(|_| window_vibrancy::apply_acrylic(window, Some(acrylic)))
            .or_else(|_| window_vibrancy::apply_blur(window, Some(acrylic)));
        if material.is_err() {
            let _ = window.set_background_color(Some(tauri::webview::Color(r, g, b, 255)));
        }
    }
    #[cfg(not(windows))]
    let _ = (window, theme);
}

#[cfg(windows)]
mod native {
    use std::{
        cell::{Cell, RefCell},
        io,
        mem::size_of,
        ptr::null_mut,
        time::{Duration, Instant},
    };
    use tauri::{Emitter, LogicalSize, WebviewWindow};
    use windows_sys::Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW,
            MonitorFromWindow, RedrawWindow, SetWindowRgn, MONITORINFO, MONITOR_DEFAULTTONEAREST,
            RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RGN_AND, RGN_ERROR,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GetCursorPos, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, KillTimer,
                SetTimer, SetWindowLongW, SetWindowPos, GWL_STYLE, HWND_TOP, MINMAXINFO,
                STYLESTRUCT, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
                SWP_NOZORDER, WM_ACTIVATE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENTERSIZEMOVE,
                WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_MOVING, WM_NCDESTROY, WM_SETTINGCHANGE,
                WM_SHOWWINDOW, WM_SIZE, WM_STYLECHANGING, WM_TIMER, WS_CAPTION,
            },
        },
    };
    use windows_version::OsVersion;

    const TIMER_ID: usize = 0x5449_5053;
    const TIMER_MS: u32 = 60;
    const HIDE_DELAY: Duration = Duration::from_millis(450);
    const SNAP_DIP: i32 = 24;
    const STRIP_DIP: i32 = 7;
    // 窗口 region 的圆角必须和 DWM 的窗口圆角完全一致，否则两条弧之间那圈
    // 没有任何像素绘制，会露出 Mica 材质层的冷白底色（四角发白）。
    // DWM 的 DWMWCP_ROUND 圆角半径是 8 DIP，所以这里取 16 DIP 作为直径。
    const CORNER_DIAMETER_DIP: i32 = 16;
    const COMPACT_WIDTH_DIP: i32 = 272;
    const COMPACT_HEIGHT_DIP: i32 = 50;
    const EDGE_ORDER: [Edge; 4] = [Edge::Right, Edge::Left, Edge::Top, Edge::Bottom];

    #[derive(Clone, Copy)]
    enum Edge {
        Right,
        Left,
        Top,
        Bottom,
    }

    #[derive(Clone, Copy)]
    struct Dock {
        enabled: bool,
        shown: bool,
        edge: Option<Edge>,
        collapsed: bool,
        in_move_size: bool,
        moved: bool,
        wait_for_entry: bool,
        wait_for_strip_exit: bool,
        away_since: Option<Instant>,
    }

    impl Dock {
        const fn new() -> Self {
            Self {
                enabled: true,
                shown: false,
                edge: None,
                collapsed: false,
                in_move_size: false,
                moved: false,
                wait_for_entry: true,
                wait_for_strip_exit: false,
                away_since: None,
            }
        }
    }

    // The subclass and synchronous Tauri commands run on the main window's UI thread.
    // Copy the state before window APIs that can dispatch messages synchronously.
    thread_local! {
        static DOCK: Cell<Dock> = const { Cell::new(Dock::new()) };
        static FULL_SIZE: Cell<Option<LogicalSize<f64>>> = const { Cell::new(None) };
        static HOST: RefCell<Option<WebviewWindow>> = const { RefCell::new(None) };
    }

    // 贴边仅裁剪窗口区域，不一定引起 WebView 的 visibilitychange。
    // 在已有的窗口消息中判断变化，鼠标移过窄条展开时也不依赖焦点事件。
    fn save_dock(dock: Dock) {
        let previous = DOCK.replace(dock);
        let visible = dock.shown && !dock.collapsed;
        if visible != (previous.shown && !previous.collapsed) {
            if let Some(window) = HOST.with(|host| host.borrow().clone()) {
                let _ = window.emit("workspace-visible", visible);
            }
        }
    }

    fn needs_caption_fix(os: OsVersion, server: bool) -> bool {
        // Windows 11 仍报告 10.0，从构建号 22000 起保留 Tao 原有窗口样式。
        !server && os.major == 10 && os.minor == 0 && (10240..22000).contains(&os.build)
    }

    #[test]
    fn caption_fix_only_on_windows_10() {
        let client = |build| needs_caption_fix(OsVersion::new(10, 0, 0, build), false);
        assert!(client(10240));
        assert!(client(19045));
        assert!(!client(22000));
        assert!(!client(22631));
        assert!(!client(26100));
        assert!(!needs_caption_fix(OsVersion::new(10, 0, 0, 20348), true));
        assert!(!needs_caption_fix(OsVersion::new(0, 0, 0, 0), false));
    }

    pub(super) fn install(window: &WebviewWindow) -> Result<(), Box<dyn std::error::Error>> {
        let hwnd = window.hwnd()?.0;
        let fix_caption = needs_caption_fix(OsVersion::current(), windows_version::is_server());
        // SAFETY: The owning thread passes a boolean by value for subsequent style changes.
        if unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), TIMER_ID, fix_caption as usize) }
            == 0
        {
            return Err(io::Error::other("无法初始化小贴士贴边控制。").into());
        }
        if fix_caption {
            remove_caption(hwnd)?;
        }
        refresh_region(hwnd, false, None);
        HOST.with(|host| host.replace(Some(window.clone())));
        Ok(())
    }

    fn remove_caption(hwnd: HWND) -> io::Result<()> {
        // Tao 的无装饰顶层窗口仍带 WS_CAPTION，透明背景会透出系统标题栏。
        // 仅去掉标题栏，保留 WS_THICKFRAME 供边缘缩放。
        // SAFETY: This is the live main window on its owning thread.
        unsafe {
            let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            if style & WS_CAPTION != 0 {
                SetWindowLongW(hwnd, GWL_STYLE, (style & !WS_CAPTION) as i32);
                if SetWindowPos(
                    hwnd,
                    null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                ) == 0
                {
                    return Err(io::Error::last_os_error().into());
                }
            }
        }
        Ok(())
    }

    pub(super) fn is_compact() -> bool {
        FULL_SIZE.get().is_some()
    }

    pub(super) fn set_compact(window: &WebviewWindow, compact: bool) -> Result<(), String> {
        let previous = FULL_SIZE.get();
        if previous.is_some() == compact {
            return Ok(());
        }
        let hwnd = native_handle(window)?;
        let (bounds, work) = window_and_work_rects(hwnd).ok_or("无法读取窗口和屏幕尺寸。")?;
        let scale = window.scale_factor().map_err(|e| e.to_string())?;
        let old_width = bounds.right - bounds.left;
        let old_height = bounds.bottom - bounds.top;
        let (width, height, saved) = if let Some(full) = previous {
            let size = full.to_physical::<i32>(scale);
            (size.width, size.height, None)
        } else {
            let full =
                LogicalSize::new(f64::from(old_width) / scale, f64::from(old_height) / scale);
            (
                pixels(hwnd, COMPACT_WIDTH_DIP),
                pixels(hwnd, COMPACT_HEIGHT_DIP),
                Some(full),
            )
        };
        let left = if bounds.left + bounds.right >= work.left + work.right {
            bounds.right - width
        } else {
            bounds.left
        };
        let top = if bounds.top + bounds.bottom >= work.top + work.bottom {
            bounds.bottom - height
        } else {
            bounds.top
        };
        let left = left.clamp(work.left, (work.right - width).max(work.left));
        let top = top.clamp(work.top, (work.bottom - height).max(work.top));
        hold_open(window)?;
        let dock = DOCK.get();
        FULL_SIZE.set(saved);
        // SAFETY: Resize the live frameless HWND on its UI thread. WM_SIZE updates its mask.
        if unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                left,
                top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            )
        } == 0
        {
            FULL_SIZE.set(previous);
            return Err("无法更改小贴士窗口尺寸。".into());
        }
        if compact {
            stop_timer(hwnd);
        } else if dock.edge.is_some() {
            start_timer(hwnd);
        }
        Ok(())
    }

    pub(super) fn is_collapsed() -> bool {
        DOCK.get().collapsed
    }

    pub(super) fn hold_open(window: &WebviewWindow) -> Result<(), String> {
        let hwnd = native_handle(window)?;
        let mut dock = DOCK.get();
        if !expand(hwnd, &mut dock) {
            return Err("无法展开小贴士窗口。".into());
        }
        save_dock(dock);
        Ok(())
    }

    pub(super) fn set_enabled(window: &WebviewWindow, enabled: bool) -> Result<(), String> {
        let hwnd = native_handle(window)?;
        let mut dock = DOCK.get();
        if enabled == dock.enabled {
            return Ok(());
        }
        dock.enabled = enabled;
        if enabled {
            snap(hwnd, &mut dock, false);
        } else {
            if !expand(hwnd, &mut dock) {
                return Err("无法关闭贴边自动隐藏。".into());
            }
            dock.edge = None;
            stop_timer(hwnd);
        }
        save_dock(dock);
        Ok(())
    }

    fn native_handle(window: &WebviewWindow) -> Result<HWND, String> {
        window
            .hwnd()
            .map(|handle| handle.0)
            .map_err(|_| "无法读取小贴士窗口句柄。".into())
    }

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _subclass_id: usize,
        fix_caption: usize,
    ) -> LRESULT {
        if msg == WM_NCDESTROY {
            stop_timer(hwnd);
            HOST.with(|host| host.take());
            DOCK.set(Dock::new());
            FULL_SIZE.set(None);
            // SAFETY: Remove the callback from its live owner before completing destruction.
            unsafe { RemoveWindowSubclass(hwnd, Some(subclass_proc), TIMER_ID) };
        }
        // Tao 在显隐、切换置顶等操作时可能重新写入完整窗口样式。
        if fix_caption != 0 && msg == WM_STYLECHANGING && wparam as i32 == GWL_STYLE && lparam != 0
        {
            // SAFETY: WM_STYLECHANGING supplies a writable STYLESTRUCT for this call.
            unsafe { (*(lparam as *mut STYLESTRUCT)).styleNew &= !WS_CAPTION };
        }
        // SAFETY: Forward messages to the original chain.
        let result = unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) };
        // Windows 10 可能在唤回透明窗口时复用移除标题栏前的画面。
        if fix_caption != 0
            && ((msg == WM_SHOWWINDOW && wparam != 0)
                || (msg == WM_ACTIVATE && wparam & 0xffff != 0))
        {
            // SAFETY: Queue a repaint of the live window and its children, without reentering paint.
            unsafe {
                RedrawWindow(
                    hwnd,
                    null_mut(),
                    null_mut(),
                    RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN,
                );
            }
        }
        let mut dock = DOCK.get();
        match msg {
            WM_ENTERSIZEMOVE => {
                dock.in_move_size = true;
                dock.moved = false;
                dock.away_since = None;
            }
            WM_MOVING => dock.moved = true,
            WM_EXITSIZEMOVE => {
                dock.in_move_size = false;
                if is_compact() {
                    if dock.moved {
                        dock.edge = None;
                    }
                } else if dock.enabled && (dock.moved || dock.edge.is_some()) {
                    let dragged = dock.moved;
                    snap(hwnd, &mut dock, dragged);
                }
                dock.moved = false;
            }
            WM_GETMINMAXINFO if is_compact() && lparam != 0 => {
                // SAFETY: Windows supplies a writable MINMAXINFO for this synchronous message.
                let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
                let size = POINT {
                    x: pixels(hwnd, COMPACT_WIDTH_DIP),
                    y: pixels(hwnd, COMPACT_HEIGHT_DIP),
                };
                info.ptMinTrackSize = size;
                info.ptMaxTrackSize = size;
            }
            WM_SIZE if unsafe { IsIconic(hwnd) } == 0 => {
                refresh_region(hwnd, dock.collapsed, dock.edge)
            }
            WM_TIMER if wparam == TIMER_ID && !is_compact() => tick(hwnd, &mut dock),
            WM_SHOWWINDOW => {
                dock.shown = wparam != 0;
                if !dock.shown {
                    stop_timer(hwnd);
                } else if dock.edge.is_some() && !is_compact() {
                    start_timer(hwnd);
                }
            }
            // External focus (including a second launch) expands the clipped window as well.
            WM_ACTIVATE if (wparam & 0xffff) != 0 && dock.collapsed => {
                expand(hwnd, &mut dock);
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE if !dock.in_move_size => {
                if let Some(edge) = dock.edge {
                    if let Some((bounds, work)) = window_and_work_rects(hwnd) {
                        let aligned = aligned_rect(bounds, work, edge);
                        move_to(hwnd, bounds, aligned);
                    }
                }
                refresh_region(hwnd, dock.collapsed, dock.edge);
            }
            _ => return result,
        }
        save_dock(dock);
        result
    }

    fn snap(hwnd: HWND, dock: &mut Dock, collapse_now: bool) {
        let Some((bounds, work)) = window_and_work_rects(hwnd) else {
            return;
        };
        let threshold = pixels(hwnd, SNAP_DIP);
        let cursor = cursor_pos().filter(|&point| contains(work, point));
        let fills_height = bounds.bottom - bounds.top >= work.bottom - work.top;
        let edge = EDGE_ORDER
            .into_iter()
            .filter(|edge| !fills_height || matches!(edge, Edge::Left | Edge::Right))
            .map(|edge| (edge, edge_distance(bounds, work, cursor, edge)))
            .filter(|&(_, distance)| distance <= threshold)
            .min_by_key(|&(_, distance)| distance)
            .map(|(edge, _)| edge);

        dock.edge = edge;
        if let Some(edge) = edge {
            let aligned = aligned_rect(bounds, work, edge);
            move_to(hwnd, bounds, aligned);
            if collapse_now {
                collapse(hwnd, dock, aligned, edge);
            }
            // SAFETY: During subclass processing the HWND is owned by this thread.
            if unsafe { IsWindowVisible(hwnd) } != 0 {
                start_timer(hwnd);
            }
        } else {
            expand(hwnd, dock);
            stop_timer(hwnd);
        }
    }

    fn tick(hwnd: HWND, dock: &mut Dock) {
        let Some(edge) = dock.edge else { return };
        // SAFETY: This timer belongs to the subclassed window on the same thread.
        if dock.in_move_size || unsafe { IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 } {
            return;
        }
        let (Some(bounds), Some(point)) = (window_rect(hwnd), cursor_pos()) else {
            return;
        };
        if dock.collapsed {
            let strip = strip_rect(bounds, edge, pixels(hwnd, STRIP_DIP));
            if !contains(strip, point) {
                dock.wait_for_strip_exit = false;
            } else if !dock.wait_for_strip_exit && expand(hwnd, dock) {
                dock.wait_for_entry = false;
                // SAFETY: Reveal above ordinary windows without stealing keyboard focus.
                unsafe {
                    SetWindowPos(
                        hwnd,
                        HWND_TOP,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    )
                };
            }
            return;
        }

        // SAFETY: Query the current system button states to avoid collapsing during selection.
        let button_down = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON]
            .into_iter()
            .any(|button| unsafe { GetAsyncKeyState(i32::from(button)) < 0 });
        if contains(bounds, point) {
            dock.wait_for_entry = false;
            dock.away_since = None;
        } else if button_down || dock.wait_for_entry {
            dock.away_since = None;
        } else if dock.away_since.get_or_insert_with(Instant::now).elapsed() >= HIDE_DELAY {
            collapse(hwnd, dock, bounds, edge);
        }
    }

    fn collapse(hwnd: HWND, dock: &mut Dock, bounds: RECT, edge: Edge) {
        if window_region(hwnd, bounds, Some(edge)) {
            dock.collapsed = true;
            dock.wait_for_strip_exit = true;
            dock.away_since = None;
        }
    }

    fn expand(hwnd: HWND, dock: &mut Dock) -> bool {
        if dock.collapsed
            && !window_rect(hwnd).is_some_and(|bounds| window_region(hwnd, bounds, None))
        {
            return false;
        }
        dock.collapsed = false;
        dock.wait_for_entry = true;
        dock.wait_for_strip_exit = false;
        dock.away_since = None;
        true
    }

    fn refresh_region(hwnd: HWND, collapsed: bool, edge: Option<Edge>) {
        if let Some(bounds) = window_rect(hwnd) {
            window_region(hwnd, bounds, edge.filter(|_| collapsed));
        }
    }

    fn window_region(hwnd: HWND, bounds: RECT, edge: Option<Edge>) -> bool {
        let diameter = pixels(hwnd, CORNER_DIAMETER_DIP);
        // SAFETY: The region uses window-local coordinates. Windows takes ownership only if set succeeds.
        unsafe {
            let region = CreateRoundRectRgn(
                0,
                0,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                diameter,
                diameter,
            );
            if region.is_null() {
                return false;
            }
            if let Some(edge) = edge {
                let strip = strip_rect(bounds, edge, pixels(hwnd, STRIP_DIP));
                let clip = CreateRectRgn(
                    strip.left - bounds.left,
                    strip.top - bounds.top,
                    strip.right - bounds.left,
                    strip.bottom - bounds.top,
                );
                if clip.is_null() {
                    DeleteObject(region);
                    return false;
                }
                let combined = CombineRgn(region, region, clip, RGN_AND);
                DeleteObject(clip);
                if combined == RGN_ERROR {
                    DeleteObject(region);
                    return false;
                }
            }
            if SetWindowRgn(hwnd, region, 1) == 0 {
                DeleteObject(region);
                return false;
            }
        }
        true
    }

    fn start_timer(hwnd: HWND) {
        // SAFETY: The HWND is live and belongs to the current UI thread.
        unsafe { SetTimer(hwnd, TIMER_ID, TIMER_MS, None) };
    }

    fn stop_timer(hwnd: HWND) {
        // SAFETY: This ID is scoped to the subclassed HWND.
        unsafe { KillTimer(hwnd, TIMER_ID) };
    }

    fn pixels(hwnd: HWND, dip: i32) -> i32 {
        // SAFETY: Read the DPI of the live Tauri window.
        let dpi = unsafe { GetDpiForWindow(hwnd) };
        let dpi = if dpi == 0 { 96 } else { dpi as i32 };
        (dip * dpi + 48) / 96
    }

    fn window_rect(hwnd: HWND) -> Option<RECT> {
        let mut bounds = RECT::default();
        // SAFETY: Supply a writable RECT to the owning thread's live window.
        (unsafe { GetWindowRect(hwnd, &mut bounds) } != 0).then_some(bounds)
    }

    fn window_and_work_rects(hwnd: HWND) -> Option<(RECT, RECT)> {
        let bounds = window_rect(hwnd)?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        // SAFETY: GetMonitorInfoW receives a MONITORINFO with its size initialized.
        unsafe {
            let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if monitor.is_null() || GetMonitorInfoW(monitor, &mut info) == 0 {
                return None;
            }
        }
        Some((bounds, info.rcWork))
    }

    fn cursor_pos() -> Option<POINT> {
        let mut point = POINT::default();
        // SAFETY: GetCursorPos writes into a local POINT.
        (unsafe { GetCursorPos(&mut point) } != 0).then_some(point)
    }

    fn move_to(hwnd: HWND, bounds: RECT, aligned: RECT) {
        if bounds.left != aligned.left || bounds.top != aligned.top {
            // SAFETY: The position is in desktop coordinates, with size/focus/z-order preserved.
            unsafe {
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    aligned.left,
                    aligned.top,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                )
            };
        }
    }

    fn contains(bounds: RECT, point: POINT) -> bool {
        point.x >= bounds.left
            && point.x < bounds.right
            && point.y >= bounds.top
            && point.y < bounds.bottom
    }

    fn edge_distance(bounds: RECT, work: RECT, cursor: Option<POINT>, edge: Edge) -> i32 {
        let (offset, cursor_distance) = match edge {
            Edge::Right => (work.right - bounds.right, cursor.map(|p| work.right - p.x)),
            Edge::Left => (bounds.left - work.left, cursor.map(|p| p.x - work.left)),
            Edge::Top => (bounds.top - work.top, cursor.map(|p| p.y - work.top)),
            Edge::Bottom => (
                work.bottom - bounds.bottom,
                cursor.map(|p| work.bottom - p.y),
            ),
        };
        // A pointer at the edge also counts when the window already overhangs it.
        if offset < 0 {
            offset.abs().min(cursor_distance.unwrap_or(i32::MAX))
        } else {
            offset
        }
    }

    fn aligned_rect(bounds: RECT, work: RECT, edge: Edge) -> RECT {
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let rightmost = (work.right - width).max(work.left);
        let bottommost = (work.bottom - height).max(work.top);
        let (left, top) = match edge {
            Edge::Right => (work.right - width, bounds.top.clamp(work.top, bottommost)),
            Edge::Left => (work.left, bounds.top.clamp(work.top, bottommost)),
            Edge::Top => (bounds.left.clamp(work.left, rightmost), work.top),
            Edge::Bottom => (
                bounds.left.clamp(work.left, rightmost),
                work.bottom - height,
            ),
        };
        RECT {
            left,
            top,
            right: left + width,
            bottom: top + height,
        }
    }

    fn strip_rect(mut bounds: RECT, edge: Edge, thickness: i32) -> RECT {
        match edge {
            Edge::Right => bounds.left = (bounds.right - thickness).max(bounds.left),
            Edge::Left => bounds.right = (bounds.left + thickness).min(bounds.right),
            Edge::Top => bounds.bottom = (bounds.top + thickness).min(bounds.bottom),
            Edge::Bottom => bounds.top = (bounds.bottom - thickness).max(bounds.top),
        }
        bounds
    }
}
