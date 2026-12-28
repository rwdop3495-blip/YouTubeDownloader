use std::collections::VecDeque;
use std::path::Path;
use std::thread;
use std::time::Duration;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, BOOL, HWND, LPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, IUIAutomation2, IUIAutomationElement, IUIAutomationLegacyIAccessiblePattern,
    IUIAutomationValuePattern, UIA_ComboBoxControlTypeId, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_LegacyIAccessiblePatternId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsIconic, IsWindowVisible,
};

const CHROMIUM_BROWSERS: &[&str] = &[
    "chrome.exe",
    "msedge.exe",
    "msedgebeta.exe",
    "msedgedev.exe",
    "brave.exe",
    "opera.exe",
    "vivaldi.exe",
    "chromium.exe",
    "arc.exe",
    "thorium.exe",
    "yandex.exe",
    "slimjet.exe",
    "avastbrowser.exe",
];

const GECKO_BROWSERS: &[&str] = &[
    "firefox.exe",
    "firefoxdeveloperedition.exe",
    "waterfox.exe",
    "librewolf.exe",
    "floorp.exe",
    "zen.exe",
    "mercury.exe",
    "palemoon.exe",
    "icecat.exe",
    "iceweasel.exe",
    "basilisk.exe",
];

pub fn youtube_url() -> Result<String, &'static str> {
    let window = top_browser_window()
        .ok_or("Open a YouTube video or Short in your browser and try again.")?;
    // Run on a dedicated worker thread. UI Automation can call into other apps.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(|_| "Could not initialize Windows browser detection.")?;
        let mut address = None;
        // Chromium browsers can need a moment before they answer to UI Automation.
        for attempt in 0..3 {
            address = read_address(window);
            if address.as_deref().is_some_and(looks_like_youtube) {
                break;
            }
            if attempt < 2 {
                thread::sleep(Duration::from_millis(120));
            }
        }
        CoUninitialize();
        let address = address.ok_or(
            "Could not read the browser address bar. Show the browser toolbar and try again.",
        )?;
        super::normalize_youtube_url(&address)
            .ok_or("Select a YouTube video or Short in your browser, then try again.")
    }
}

fn looks_like_youtube(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    value.contains("youtube.com") || value.contains("youtu.be")
}

fn top_browser_window() -> Option<HWND> {
    unsafe extern "system" fn visit(window: HWND, result: LPARAM) -> BOOL {
        if IsWindowVisible(window).as_bool()
            && !IsIconic(window).as_bool()
            && is_supported_browser(window)
        {
            *(result.0 as *mut Option<HWND>) = Some(window);
            return BOOL(0);
        }
        BOOL(1)
    }

    let mut result = None;
    // EnumWindows visits top-level windows in Z order, including the browser
    // behind the downloader after the user clicks its button.
    let _ = unsafe {
        EnumWindows(
            Some(visit),
            LPARAM((&mut result as *mut Option<HWND>) as isize),
        )
    };
    result
}

unsafe fn is_supported_browser(window: HWND) -> bool {
    let mut class = [0u16; 64];
    let length = GetClassNameW(window, &mut class).max(0) as usize;
    let class = String::from_utf16_lossy(&class[..length]);
    if !matches!(class.as_str(), "MozillaWindowClass" | "Chrome_WidgetWin_1") {
        return false;
    }
    let mut pid = 0;
    GetWindowThreadProcessId(window, Some(&mut pid));
    let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
        return false;
    };
    let mut path = [0u16; 1024];
    let mut length = path.len() as u32;
    let read = QueryFullProcessImageNameW(
        process,
        PROCESS_NAME_WIN32,
        PWSTR(path.as_mut_ptr()),
        &mut length,
    );
    let _ = CloseHandle(process);
    if read.is_err() {
        return false;
    }
    let path = String::from_utf16_lossy(&path[..length as usize]);
    let executable = Path::new(&path)
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_ascii_lowercase);
    let Some(executable) = executable else {
        return false;
    };
    match class.as_str() {
        "MozillaWindowClass" => GECKO_BROWSERS.contains(&executable.as_str()),
        "Chrome_WidgetWin_1" => CHROMIUM_BROWSERS.contains(&executable.as_str()),
        _ => false,
    }
}

unsafe fn read_address(window: HWND) -> Option<String> {
    let automation: IUIAutomation2 =
        CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
    let _ = automation.SetConnectionTimeout(1200);
    let _ = automation.SetTransactionTimeout(1200);
    let root = automation.ElementFromHandle(window).ok()?;
    let walker = automation.ControlViewWalker().ok()?;
    let mut pending = VecDeque::from([root]);
    let mut fallback = None;
    // Do not search inside the webpage, including its forms and embedded frames.
    for _ in 0..768 {
        let element = match pending.pop_front() {
            Some(element) => element,
            None => break,
        };
        let Ok(kind) = element.CurrentControlType() else {
            continue;
        };
        if kind == UIA_DocumentControlTypeId {
            continue;
        }
        if kind == UIA_EditControlTypeId || kind == UIA_ComboBoxControlTypeId {
            if let Some(value) = address_value(&element) {
                let value = value.trim().to_string();
                if !value.is_empty() {
                    if is_address_bar(&element) {
                        if looks_like_youtube(&value) {
                            return Some(value);
                        }
                        if fallback.is_none() {
                            fallback = Some(value);
                        }
                    } else if looks_like_youtube(&value) {
                        // Some browsers use an unusual name or ID for the address bar.
                        return Some(value);
                    }
                }
            }
        }
        let mut child = walker.GetFirstChildElement(&element);
        while let Ok(element) = child {
            if pending.len() >= 768 {
                break;
            }
            child = walker.GetNextSiblingElement(&element);
            pending.push_back(element);
        }
    }
    fallback
}

unsafe fn address_value(element: &IUIAutomationElement) -> Option<String> {
    let value = element
        .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
        .and_then(|pattern| pattern.CurrentValue())
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            element
                .GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                    UIA_LegacyIAccessiblePatternId,
                )
                .and_then(|pattern| pattern.CurrentValue())
                .ok()
        })?;
    Some(value.to_string())
}

unsafe fn is_address_bar(element: &IUIAutomationElement) -> bool {
    let id = element
        .CurrentAutomationId()
        .unwrap_or_default()
        .to_string()
        .to_ascii_lowercase();
    let compact: String = id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if matches!(
        compact.as_str(),
        "urlbarinput" | "addresseditbox" | "omnibox" | "addressandsearchbar" | "addressbar"
    ) {
        return true;
    }
    let name = element
        .CurrentName()
        .unwrap_or_default()
        .to_string()
        .to_ascii_lowercase();
    matches!(
        name.as_str(),
        "address and search bar"
            | "search or enter address"
            | "search or enter web address"
            | "address bar"
            | "search or type url"
            | "search or type web address"
            | "search or type a url"
            | "search google or type a url"
            | "enter search or web address"
            | "type here to search"
    ) || (name.starts_with("search with ") && name.ends_with(" or enter address"))
}
