use serde::Serialize;
use windows::Win32::{
    Foundation::HWND,
    System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_MULTITHREADED,
    },
    UI::Accessibility::*,
};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
    System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
    },
    UI::WindowsAndMessaging::*,
};

#[derive(Serialize)]
pub struct BrowserPage {
    url: String,
    title: String,
}

fn browser_window(hwnd: HWND) -> bool {
    // SAFETY: use only local buffers and close our process handle after querying its executable.
    unsafe {
        let mut class = [0; 64];
        let n = GetClassNameW(hwnd.0, class.as_mut_ptr(), class.len() as i32);
        if !matches!(
            String::from_utf16_lossy(&class[..n as usize]).as_str(),
            "Chrome_WidgetWin_1" | "MozillaWindowClass"
        ) {
            return false;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd.0,
            DWMWA_CLOAKED as u32,
            (&mut cloaked as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        ) == 0
            && cloaked != 0
        {
            return false;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd.0, &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return false;
        }
        let mut path = [0; 1024];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        ok != 0
            && matches!(
                String::from_utf16_lossy(&path[..len as usize])
                    .rsplit('\\')
                    .next()
                    .unwrap_or_default()
                    .to_ascii_lowercase()
                    .as_str(),
                "chrome.exe"
                    | "msedge.exe"
                    | "firefox.exe"
                    | "brave.exe"
                    | "vivaldi.exe"
                    | "opera.exe"
            )
    }
}

fn read_page(hwnd: HWND) -> Option<BrowserPage> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    // SAFETY: initialize COM on the worker and drop all interfaces before leaving the apartment.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let _apartment = Apartment;
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let window = automation.ElementFromHandle(hwnd).ok()?;
        // Read the document itself, never an editable field or a nested frame.
        let condition = automation
            .CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &UIA_DocumentControlTypeId.0.into(),
            )
            .ok()?;
        // On first access the browser may expose the document, URL and title in stages.
        let snapshot = || {
            let document = window.FindFirst(TreeScope_Descendants, &condition).ok()?;
            if document.CurrentIsOffscreen().ok()?.as_bool() {
                return None;
            }
            let value: IUIAutomationValuePattern =
                document.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
            let url = value.CurrentValue().ok()?.to_string();
            crate::metadata::web_url(&url).ok()?;
            let title = document.CurrentName().ok()?.to_string();
            if value.CurrentValue().ok()?.to_string() != url {
                return None;
            }
            Some(BrowserPage { url, title })
        };
        for delay in [0, 100, 200, 350, 500] {
            std::thread::sleep(std::time::Duration::from_millis(delay));
            if let Some(page) = snapshot().filter(|page| !page.title.trim().is_empty()) {
                return Some(page);
            }
        }
        snapshot()
    }
}

fn current_page() -> Option<BrowserPage> {
    // The tips window already has focus. Walk Z order, stopping at the first visible browser.
    unsafe {
        let mut hwnd = GetTopWindow(std::ptr::null_mut());
        for _ in 0..1024 {
            if hwnd.is_null() {
                break;
            }
            if IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 && browser_window(HWND(hwnd)) {
                return read_page(HWND(hwnd));
            }
            hwnd = GetWindow(hwnd, GW_HWNDNEXT);
        }
    }
    None
}

#[tauri::command]
pub async fn browser_page() -> Option<BrowserPage> {
    tauri::async_runtime::spawn_blocking(current_page)
        .await
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "需要前台浏览器显示普通 HTTP(S) 网页"]
    fn visible_browser_page() {
        let page = super::current_page().expect("未识别到网页");
        assert!(!page.title.trim().is_empty());
        if let Ok(expected) = std::env::var("STICKY_TEST_PAGE_URL") {
            assert!(page.url == expected);
            assert!(page.title == "Sticky browser test");
        }
    }
}
