use std::cell::Cell;
use std::sync::OnceLock;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{BOOL, HANDLE, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;

const TRAY_MESSAGE: u32 = WM_APP + 101;
const RESTORE_MESSAGE: u32 = WM_APP + 102;
const INSTANCE_MARKER: PCWSTR =
    w!("YouTubeDownloader.Instance.20D07CBA-B022-4E44-8705-42DCF22243D9");
const ICON_ID: u32 = 1;
const OPEN: usize = 1;
const EXIT: usize = 2;
const OPEN_FOLDER: usize = 3;
const PAUSE: usize = 4;
const RESUME: usize = 5;

// Only the main window's thread owns the notification icon.
thread_local! {
    static TRAY_ICON_REGISTERED: Cell<bool> = const { Cell::new(false) };
    static EXIT_REQUESTED: Cell<bool> = const { Cell::new(false) };
}
static TASKBAR_CREATED: OnceLock<u32> = OnceLock::new();

fn icon_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: ICON_ID,
        ..Default::default()
    }
}

unsafe fn add_icon(hwnd: HWND) -> bool {
    let mut data = icon_data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = TRAY_MESSAGE;
    // Borrow the V icon owned by the window.
    for kind in [ICON_SMALL, ICON_BIG] {
        let icon = SendMessageW(hwnd, WM_GETICON, WPARAM(kind as usize), LPARAM(0));
        if icon.0 != 0 {
            data.hIcon = HICON(icon.0 as *mut _);
            break;
        }
    }
    if data.hIcon.is_invalid() {
        return false;
    }
    let mut tip = [0u16; 128];
    for (out, ch) in tip.iter_mut().zip("YouTube Downloader".encode_utf16()) {
        *out = ch;
    }
    data.szTip = tip;
    Shell_NotifyIconW(NIM_ADD, &data).as_bool()
}

unsafe fn remove_icon(hwnd: HWND) {
    if TRAY_ICON_REGISTERED.replace(false) {
        let _ = Shell_NotifyIconW(NIM_DELETE, &icon_data(hwnd));
    }
}

pub unsafe fn hide_in_tray(hwnd: HWND) -> bool {
    TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(w!("TaskbarCreated")));
    if !TRAY_ICON_REGISTERED.get() {
        if !add_icon(hwnd) {
            return false;
        }
        TRAY_ICON_REGISTERED.set(true);
    }
    if IsWindowVisible(hwnd).as_bool() {
        let _ = SetWindowPos(
            hwnd,
            None,
            0,
            0,
            0,
            0,
            SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
        if IsWindowVisible(hwnd).as_bool() {
            return false;
        }
    }
    true
}

unsafe fn restore(hwnd: HWND) {
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut placement).is_ok() {
            // Use the previous windowed bounds even if it was hidden maximized.
            placement.flags.0 &= !WPF_RESTORETOMAXIMIZED.0;
            placement.showCmd = SW_SHOWNORMAL.0 as u32;
            let _ = SetWindowPlacement(hwnd, &placement);
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        }
    }
    // Unlike the first ShowWindow call, this ignores a launcher's hidden
    // startup show state.
    let _ = SetWindowPos(
        hwnd,
        None,
        0,
        0,
        0,
        0,
        SWP_SHOWWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
    );
    if !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
        return;
    }
    let _ = SetForegroundWindow(hwnd);
}

pub unsafe fn mark_instance(hwnd: HWND) -> windows::core::Result<()> {
    SetPropW(hwnd, INSTANCE_MARKER, HANDLE(1 as *mut _))
}

pub fn activate_existing_instance() -> bool {
    unsafe extern "system" fn visit(hwnd: HWND, state: LPARAM) -> BOOL {
        if GetPropW(hwnd, INSTANCE_MARKER).0.is_null() {
            return BOOL(1);
        }
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let _ = AllowSetForegroundWindow(pid);
        if PostMessageW(hwnd, RESTORE_MESSAGE, WPARAM(0), LPARAM(0)).is_ok() {
            *(state.0 as *mut bool) = true;
            return BOOL(0);
        }
        BOOL(1)
    }
    let mut activated = false;
    let _ = unsafe { EnumWindows(Some(visit), LPARAM(&mut activated as *mut bool as isize)) };
    activated
}

fn download_menu_state() -> (String, bool, bool) {
    let mut active = 0;
    let mut paused = 0;
    let mut can_pause = false;
    let mut status = String::from("No active downloads");
    for job in super::jobs_map().lock().unwrap().values() {
        let job = job.lock().unwrap();
        if !matches!(
            job.status.as_str(),
            "running" | "queued" | "cancelling" | "finishing"
        ) {
            continue;
        }
        active += 1;
        if let Some(process) = job
            .process
            .as_ref()
            .filter(|process| job.status == "running" && process.can_pause())
        {
            if process.paused {
                paused += 1;
            } else {
                can_pause = true;
            }
        }
        let view = super::job_view(&job);
        status = format!("{} ({:.0}%)", view.phase, view.percent);
    }
    if active > 1 {
        status = format!("{active} downloads in progress");
        if paused > 0 {
            status.push_str(&format!(" ({paused} paused)"));
        }
    }
    (status, can_pause, paused > 0)
}

fn set_downloads_paused(paused: bool) -> bool {
    let mut success = true;
    for job in super::jobs_map().lock().unwrap().values() {
        let mut job = job.lock().unwrap();
        if job.status != "running" {
            continue;
        }
        if job.process.as_ref().is_some_and(|p| p.can_pause())
            && super::set_download_paused(&mut job, paused).is_err()
        {
            success = false;
        }
    }
    success
}

unsafe fn fill_menu(menu: HMENU) -> windows::core::Result<()> {
    let (status, can_pause, can_resume) = download_menu_state();
    let status: Vec<u16> = status.encode_utf16().chain([0]).collect();
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, PCWSTR(status.as_ptr()))?;
    AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
    AppendMenuW(menu, MF_STRING, OPEN, w!("Open"))?;
    AppendMenuW(menu, MF_STRING, OPEN_FOLDER, w!("Open downloads folder"))?;
    if can_pause || !can_resume {
        let flags = if can_pause {
            MF_STRING
        } else {
            MF_STRING | MF_GRAYED
        };
        AppendMenuW(menu, flags, PAUSE, w!("Pause active downloads"))?;
    }
    if can_resume {
        AppendMenuW(menu, MF_STRING, RESUME, w!("Resume paused downloads"))?;
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null())?;
    AppendMenuW(menu, MF_STRING, EXIT, w!("Exit"))
}

unsafe fn context_menu(hwnd: HWND) -> usize {
    let mut point = POINT::default();
    if GetCursorPos(&mut point).is_err() {
        return 0;
    }
    let Ok(menu) = CreatePopupMenu() else {
        return 0;
    };
    let mut command = 0;
    if fill_menu(menu).is_ok() {
        let _ = SetForegroundWindow(hwnd);
        command = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
            point.x,
            point.y,
            0,
            hwnd,
            None,
        )
        .0 as usize;
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
    }
    let _ = DestroyMenu(menu);
    command
}

/// Return true only for messages consumed by the tray, passing normal closes to Tao.
pub unsafe fn handle_message(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> bool {
    match msg {
        RESTORE_MESSAGE => {
            restore(hwnd);
            return true;
        }
        WM_CLOSE
            if !EXIT_REQUESTED.get()
                && IsWindowVisible(hwnd).as_bool()
                && *super::CLOSE_TO_TRAY.lock().unwrap() =>
        {
            if hide_in_tray(hwnd) {
                super::log_event("info", "Running in the system tray");
            } else {
                // Never leave the user with a hidden app they cannot reach.
                let _ = ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
                super::log_event(
                    "error",
                    "System tray unavailable. Minimized to the taskbar.",
                );
            }
            return true;
        }
        TRAY_MESSAGE if wp.0 == ICON_ID as usize && TRAY_ICON_REGISTERED.get() => {
            let command = match lp.0 as u32 {
                WM_LBUTTONUP => OPEN,
                WM_RBUTTONUP => context_menu(hwnd),
                _ => 0,
            };
            match command {
                OPEN => restore(hwnd),
                OPEN_FOLDER => {
                    if let Err(error) = super::open_download_folder() {
                        super::log_event(
                            "error",
                            format!("Could not open the downloads folder: {error}"),
                        );
                        let _ = MessageBoxW(
                            hwnd,
                            w!("Could not open the downloads folder."),
                            w!("YouTube Downloader"),
                            MB_OK | MB_ICONERROR,
                        );
                    }
                }
                PAUSE | RESUME => {
                    if !set_downloads_paused(command == PAUSE) {
                        let _ = MessageBoxW(hwnd, w!("Windows could not pause or resume one or more downloads. Check the download status and try again."), w!("YouTube Downloader"), MB_OK | MB_ICONERROR);
                    }
                }
                EXIT => {
                    EXIT_REQUESTED.set(true);
                    if PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)).is_err() {
                        EXIT_REQUESTED.set(false);
                    }
                }
                _ => {}
            }
            return true;
        }
        WM_CLOSE => remove_icon(hwnd),
        WM_DESTROY => {
            remove_icon(hwnd);
            let _ = RemovePropW(hwnd, INSTANCE_MARKER);
        }
        _ if msg != 0 && TASKBAR_CREATED.get() == Some(&msg) && TRAY_ICON_REGISTERED.get() => {
            // Explorer drops all tray icons when it restarts.
            if !add_icon(hwnd) {
                TRAY_ICON_REGISTERED.set(false);
                restore(hwnd);
            }
        }
        _ => {}
    }
    false
}
