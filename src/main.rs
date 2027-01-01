#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use image::ImageReader;
use rfd::FileDialog;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::os::windows::process::CommandExt;
use std::sync::{mpsc, Arc, Condvar, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::{Icon, WindowBuilder};
#[cfg(windows)]
use tao::platform::windows::WindowBuilderExtWindows;
use tiny_http::{Header, Method, Response, Server, StatusCode};
use url::Url;
use uuid::Uuid;
use wry::WebViewBuilder;
#[cfg(windows)]
use wry::{WebViewBuilderExtWindows, WebViewExtWindows};

mod browser_address;
mod library;

#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod download_process;

const HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 3210;
const INFO_TTL_MS: u64 = 60 * 60 * 1000;
const JOB_TTL_MS: u64 = 6 * 60 * 60 * 1000;
const CREATE_NO_WINDOW: u32 = 0x08000000;
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "YouTubeDownloader";
const MAX_LOG_ENTRIES: usize = 400;

static DOWNLOAD_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static MINIMIZE_ON_STARTUP: Mutex<bool> = Mutex::new(false);
static CLOSE_TO_TRAY: Mutex<bool> = Mutex::new(false);
static ASK_WHERE_TO_SAVE: Mutex<bool> = Mutex::new(false);
static WATCHING: Mutex<Option<(String, u64)>> = Mutex::new(None);
static BROWSER_FETCH: Mutex<Option<BrowserFetch>> = Mutex::new(None);

#[cfg(windows)]
thread_local! {
    static WEBVIEW_MEMORY: RefCell<
        Option<webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_19>,
    > = const { RefCell::new(None) };
}

// Ask WebView2 to free memory while the window is hidden in the tray or minimized.
#[cfg(windows)]
pub(crate) fn sync_webview_memory(hwnd: windows::Win32::Foundation::HWND) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible};
    let low = unsafe { !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() };
    WEBVIEW_MEMORY.with(|cell| {
        if let Some(memory) = cell.borrow().as_ref() {
            unsafe {
                let _ = memory.SetMemoryUsageTargetLevel(if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                });
            }
        }
    });
}

#[derive(Clone, Serialize)]
struct BrowserFetch {
    id: String,
    pending: bool,
    url: String,
    error: String,
    #[serde(skip)]
    created_at: u64,
}

#[derive(Deserialize)]
struct BrowserFetchResult {
    id: String,
    url: Option<String>,
    error: Option<String>,
}
const WATCH_TTL_MS: u64 = 25_000;
static LOGS: OnceLock<Mutex<VecDeque<LogEntry>>> = OnceLock::new();
static ENGINE_READY: Mutex<bool> = Mutex::new(false);
static DENO_READY: Mutex<bool> = Mutex::new(false);
static FFMPEG_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);
static INFO_CACHE: OnceLock<Mutex<HashMap<String, InfoEntry>>> = OnceLock::new();
static INFO_CHANGED: Condvar = Condvar::new();
const SOURCE_TTL_MS: u64 = 10 * 60 * 1000;
const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;
const MAX_SOURCES: usize = 8;
static JOBS: OnceLock<Mutex<HashMap<String, Arc<Mutex<Job>>>>> = OnceLock::new();

fn info_cache() -> &'static Mutex<HashMap<String, InfoEntry>> {
    INFO_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}
fn jobs_map() -> &'static Mutex<HashMap<String, Arc<Mutex<Job>>>> {
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}
fn logs_store() -> &'static Mutex<VecDeque<LogEntry>> {
    LOGS.get_or_init(|| Mutex::new(VecDeque::new()))
}

#[derive(Clone, Serialize)]
struct LogEntry {
    ts: u64,
    level: String,
    message: String,
}

fn log_event(level: &str, message: impl AsRef<str>) {
    let entry = LogEntry {
        ts: now_ms(),
        level: level.to_string(),
        message: message.as_ref().to_string(),
    };
    if let Ok(mut logs) = logs_store().lock() {
        logs.push_back(entry);
        while logs.len() > MAX_LOG_ENTRIES {
            logs.pop_front();
        }
    }
}

fn app_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn tools_dir() -> PathBuf {
    app_dir().join("tools")
}
fn ytdlp_path() -> PathBuf {
    tools_dir().join("yt-dlp.exe")
}
fn deno_path() -> PathBuf {
    tools_dir().join("deno.exe")
}

fn is_portable() -> bool {
    app_dir().join("portable.flag").is_file()
}

fn config_dir() -> PathBuf {
    if is_portable() {
        app_dir().join("data")
    } else {
        dirs_home().join(".youtube-downloader")
    }
}

fn media_folder(id: &windows::core::GUID, fallback: &str) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};

    let folder = unsafe {
        SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).map(|path| {
            let folder = std::ffi::OsString::from_wide(path.as_wide());
            CoTaskMemFree(Some(path.0.cast()));
            PathBuf::from(folder)
        })
    };
    folder.unwrap_or_else(|_| dirs_home().join(fallback)).join("YouTube Downloader")
}

fn default_download_dir() -> PathBuf {
    media_folder(&windows::Win32::UI::Shell::FOLDERID_Videos, "Videos")
}

fn check_save_folder(dir: &Path) -> Result<(), String> {
    let probe = dir.join(format!(".write-test-{}", Uuid::new_v4()));
    let result = fs::create_dir_all(dir).and_then(|_| {
        let mut file = fs::File::create_new(&probe)?;
        let written = file.write_all(b"1");
        drop(file);
        let removed = fs::remove_file(&probe);
        written.and(removed)
    });
    result.map_err(|err| {
        log_event("error", format!("Cannot write to {}: {err}", dir.display()));
        "Can't write to this download folder. Choose another folder in Settings and try again.".into()
    })
}

fn prepare_download_dir() -> Result<PathBuf, String> {
    let dir = get_download_dir();
    match check_save_folder(&dir) {
        Ok(()) => Ok(dir),
        Err(_) if dir == default_download_dir() => {
            let fallback = media_folder(&windows::Win32::UI::Shell::FOLDERID_Downloads, "Downloads");
            check_save_folder(&fallback)?;
            // Keep the fallback for this session without overwriting a concurrent settings change.
            let mut current = DOWNLOAD_DIR.lock().unwrap();
            if current.as_ref() == Some(&dir) {
                *current = Some(fallback.clone());
            }
            log_event("info", format!("Videos unavailable. Saving to {}", fallback.display()));
            Ok(fallback)
        }
        Err(error) => Err(error),
    }
}

fn engine_start_error(dir: &Path, err: &std::io::Error) -> String {
    log_event("error", format!("Cannot start {} in {}: {err}", ytdlp_path().display(), dir.display()));
    if matches!(err.raw_os_error(), Some(3 | 267)) || !dir.is_dir() {
        "Download folder unavailable. Choose another folder in Settings and try again.".into()
    } else {
        format!("Could not start the downloader engine. {err} Check the Log tab for details.")
    }
}
fn config_path() -> PathBuf {
    config_dir().join("config.json")
}
fn dirs_home() -> PathBuf {
    std::env::var("USERPROFILE")
        .map(PathBuf::from)
        .or_else(|_| std::env::var("HOME").map(PathBuf::from))
        .unwrap_or_else(|_| PathBuf::from("."))
}

// Read plain text from the Windows clipboard (for the Paste button).
#[cfg(windows)]
fn read_clipboard_text() -> Option<String> {
    use windows::Win32::Foundation::{HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let result = (|| {
            let h: HANDLE = GetClipboardData(CF_UNICODETEXT).ok()?;
            let mem = HGLOBAL(h.0 as *mut core::ffi::c_void);
            let ptr = GlobalLock(mem) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 {
                len += 1;
                if len > 1_000_000 {
                    break;
                }
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(mem);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}
#[cfg(not(windows))]
fn read_clipboard_text() -> Option<String> {
    None
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn load_config() {
    let mut dir: Option<PathBuf> = None;
    let mut minimize = false;
    let mut close_to_tray = false;
    let mut ask_where = false;
    if let Some(raw) = fs::read_to_string(config_path()).ok() {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) {
            if let Some(s) = v.get("downloadDir").and_then(|x| x.as_str()) {
                let s = s.trim();
                if !s.is_empty() {
                    let path = PathBuf::from(s);
                    dir = Some(if is_portable() && path.is_relative() {
                        app_dir().join(path)
                    } else {
                        path
                    });
                }
            }
            minimize = v
                .get("minimizeOnStartup")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            close_to_tray = v["closeToTray"].as_bool().unwrap_or(false);
            ask_where = v
                .get("askWhereToSave")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
        }
    }
    *MINIMIZE_ON_STARTUP.lock().unwrap() = minimize;
    *CLOSE_TO_TRAY.lock().unwrap() = close_to_tray;
    *ASK_WHERE_TO_SAVE.lock().unwrap() = ask_where;
    let dir = dir.unwrap_or_else(default_download_dir);
    *DOWNLOAD_DIR.lock().unwrap() = Some(dir);
}

fn save_config() {
    let dir = config_dir();
    let _ = fs::create_dir_all(&dir);
    let current = DOWNLOAD_DIR.lock().unwrap().clone().unwrap_or_default();
    let portable_root = app_dir();
    // Resolve the Windows Videos folder again on launch if the default is in use.
    let stored_folder = if current == default_download_dir() {
        std::path::Path::new("")
    } else if is_portable() {
        current.strip_prefix(&portable_root).unwrap_or(&current)
    } else {
        &current
    };
    let minimize = *MINIMIZE_ON_STARTUP.lock().unwrap();
    let close_to_tray = *CLOSE_TO_TRAY.lock().unwrap();
    let ask_where = *ASK_WHERE_TO_SAVE.lock().unwrap();
    let obj = serde_json::json!({
        "downloadDir": stored_folder.to_string_lossy(),
        "minimizeOnStartup": minimize,
        "closeToTray": close_to_tray,
        "startOnStartup": autostart_enabled(),
        "askWhereToSave": ask_where,
    });
    let _ = fs::write(config_path(), serde_json::to_string_pretty(&obj).unwrap_or_default());
}

// ---------- start with Windows (per-user Run key) ----------

#[cfg(windows)]
fn autostart_enabled() -> bool {
    match Command::new("reg.exe")
        .args(["query", RUN_KEY, "/v", RUN_NAME])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
    {
        Ok(s) => s.success(),
        Err(_) => false,
    }
}
#[cfg(not(windows))]
fn autostart_enabled() -> bool {
    false
}

#[cfg(windows)]
fn set_autostart(enabled: bool) -> Result<(), String> {
    if enabled {
        let exe = std::env::current_exe()
            .map_err(|_| "Could not find the app file path.".to_string())?;
        let value = format!("\"{}\"", exe.to_string_lossy());
        let out = Command::new("reg.exe")
            .args(["add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &value, "/f"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|_| "Could not change the start-up setting.".to_string())?;
        if !out.status.success() || !autostart_enabled() {
            return Err("Could not change the start-up setting.".to_string());
        }
        Ok(())
    } else {
        let _ = Command::new("reg.exe")
            .args(["delete", RUN_KEY, "/v", RUN_NAME, "/f"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if autostart_enabled() {
            return Err("Could not change the start-up setting.".to_string());
        }
        Ok(())
    }
}
#[cfg(not(windows))]
fn set_autostart(_enabled: bool) -> Result<(), String> {
    Ok(())
}

fn get_download_dir() -> PathBuf {
    DOWNLOAD_DIR
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(default_download_dir)
}

fn set_download_dir(folder: PathBuf) {
    *DOWNLOAD_DIR.lock().unwrap() = Some(folder);
    save_config();
}

#[derive(Clone, Default)]
struct InfoEntry {
    captions: Vec<String>,
    token: String,
    url: String,
    video_id: String,
    title: String,
    uploader: String,
    thumbnail: String,
    duration: f64,
    options: Vec<QualityOption>,
    audio: Option<QualityOption>,
    created_at: u64,
    full_ready: bool,
    check_error: Option<(u16, String)>,
    // Only passed to yt-dlp over stdin. Never include this in an API response.
    source: Option<Arc<String>>,
}

#[derive(Clone, Serialize, Deserialize)]
struct QualityOption {
    id: String,
    label: String,
    height: u32,
    width: u32,
    fps: u32,
    bitrate_kbps: u32,
    size_bytes: u64,
    #[serde(skip)]
    exact_size: bool,
    file_tag: String,
    selector: String,
    needs_merge: bool,
    #[serde(skip)]
    _format_id: String,
}

struct Job {
    extension_id: Option<String>,
    title: String,
    format: &'static str,
    video_url: String,
    captions: Vec<String>,
    base: String,
    id: String,
    status: String,
    percent: f64,
    speed_bps: f64,
    downloaded_bytes: u64,
    total_bytes: u64,
    estimated: bool,
    phase: String,
    filename: String,
    error: String,
    size_bytes: u64,
    created_at: u64,
    folder: String,
    process: Option<download_process::DownloadProcess>,
}

#[derive(Serialize)]
struct JobView {
    id: String,
    status: String,
    paused: bool,
    #[serde(rename = "canPause")]
    can_pause: bool,
    percent: f64,
    #[serde(rename = "speedBps")]
    speed_bps: f64,
    #[serde(rename = "downloadedBytes")]
    downloaded_bytes: u64,
    #[serde(rename = "totalBytes")]
    total_bytes: u64,
    estimated: bool,
    phase: String,
    filename: String,
    error: String,
    folder: String,
    #[serde(rename = "sizeBytes")]
    size_bytes: u64,
}

fn job_view(job: &Job) -> JobView {
    let paused = job.process.as_ref().is_some_and(|process| process.paused);
    let cancelling = job.status == "cancelling";
    JobView {
        id: job.id.clone(),
        status: job.status.clone(),
        paused,
        can_pause: job.status == "running" && job.process.as_ref().is_some_and(|p| p.can_pause()),
        percent: job.percent,
        speed_bps: if paused || cancelling { 0.0 } else { job.speed_bps },
        downloaded_bytes: job.downloaded_bytes,
        total_bytes: job.total_bytes,
        estimated: job.estimated,
        phase: if cancelling { "Canceling download".into() } else if paused { "Paused".into() } else { job.phase.clone() },
        filename: job.filename.clone(),
        error: job.error.clone(),
        folder: job.folder.clone(),
        size_bytes: job.size_bytes,
    }
}

fn mark_download_cancelled(job: &mut Job) {
    job.status = "cancelled".into();
    job.phase = "Download canceled".into();
    job.speed_bps = 0.0;
    log_event("info", format!("Download canceled: {}", job.id));
}

fn set_download_paused(job: &mut Job, paused: bool) -> Result<(), &'static str> {
    if job.status != "running" {
        return Ok(());
    }
    let process = job.process.as_mut().filter(|p| p.can_pause())
        .ok_or("Pause is unavailable for this download.")?;
    if process.paused != paused {
        process.set_paused(paused).map_err(|error| {
            log_event("error", format!("Could not change download pause state: {error}"));
            "Could not change the download pause state. Try again."
        })?;
        job.speed_bps = 0.0;
    }
    Ok(())
}

fn cancel_download(job: &mut Job) -> Result<(), &'static str> {
    match job.status.as_str() {
        "queued" => mark_download_cancelled(job),
        "running" => {
            let process = job.process.as_ref().ok_or("Cancellation is unavailable for this download.")?;
            process.cancel().map_err(|error| {
                log_event("error", format!("Could not cancel download: {error}"));
                "Could not cancel the download. Try again."
            })?;
            job.status = "cancelling".into();
            job.speed_bps = 0.0;
        }
        _ => {} // Repeated or late requests return the current job state.
    }
    Ok(())
}

fn open_download_folder() -> std::io::Result<PathBuf> {
    let folder = get_download_dir();
    fs::create_dir_all(&folder)?;
    let opener = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    Command::new(opener)
        .arg(&folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(folder)
}

// ---------- helpers ----------

fn strip_ansi(text: &str) -> String {
    // simple removal of ANSI escape sequences
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{001b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&n) = chars.peek() {
                    if n.is_ascii_alphabetic() {
                        chars.next();
                        break;
                    }
                    chars.next();
                }
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn to_pos_opt(v: Option<&serde_json::Value>) -> f64 {
    v.and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0)
}

fn quality_name(height: u32) -> String {
    if height >= 4320 {
        format!("{}p 8K", height)
    } else if height >= 2160 {
        format!("{}p 4K", height)
    } else if height >= 1440 {
        format!("{}p 2K", height)
    } else {
        format!("{}p", height)
    }
}

fn format_bitrate_kbps(f: &serde_json::Value, duration: f64) -> f64 {
    let direct = to_pos_opt(f.get("tbr"))
        .max(to_pos_opt(f.get("bitrate")));
    if direct > 0.0 {
        return direct;
    }
    if duration <= 0.0 {
        return 0.0;
    }
    let size = to_pos_opt(f.get("filesize")).max(to_pos_opt(f.get("filesize_approx")));
    if size > 0.0 {
        return (size * 8.0) / duration / 1000.0;
    }
    0.0
}
fn format_size_bytes(f: &serde_json::Value, duration: f64, bitrate_kbps: f64) -> f64 {
    let exact = to_pos_opt(f.get("filesize"));
    if exact > 0.0 {
        return exact;
    }
    let direct = to_pos_opt(f.get("filesize_approx"));
    if direct > 0.0 {
        return direct;
    }
    if duration > 0.0 && bitrate_kbps > 0.0 {
        return (bitrate_kbps * 1000.0 * duration) / 8.0;
    }
    0.0
}

fn choose_formats(info: &serde_json::Value) -> (Vec<QualityOption>, Option<QualityOption>) {
    let duration = to_pos_opt(info.get("duration"));
    let formats: Vec<_> = info.get("formats").and_then(|x| x.as_array())
        .into_iter().flatten()
        .filter(|f| {
            let fid = f.get("format_id").and_then(|x| x.as_str()).unwrap_or("");
            !fid.is_empty()
                && fid.chars().all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
                && !fid.to_lowercase().ends_with("-drc")
        })
        .collect();

    // audio only
    let audio_only: Vec<&serde_json::Value> = formats
        .iter().copied()
        .filter(|f| {
            let v = f.get("vcodec").and_then(|x| x.as_str()).unwrap_or("none");
            let a = f.get("acodec").and_then(|x| x.as_str()).unwrap_or("");
            (v.is_empty() || v == "none") && !a.is_empty() && a != "none"
        })
        .collect();
    let m4a_audio: Vec<&serde_json::Value> = audio_only
        .iter()
        .copied()
        .filter(|f| {
            let ext = f
                .get("ext")
                .or_else(|| f.get("audio_ext"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_lowercase();
            let codec = f
                .get("acodec")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_lowercase();
            ext == "m4a" || codec.starts_with("mp4a")
        })
        .collect();
    let audio_pool = if !m4a_audio.is_empty() {
        m4a_audio
    } else {
        audio_only
    };
    let best_audio = audio_pool.into_iter().max_by(|a, b| {
        let ba = format_bitrate_kbps(a, duration);
        let bb = format_bitrate_kbps(b, duration);
        if ba != bb {
            return ba.partial_cmp(&bb).unwrap_or(std::cmp::Ordering::Equal);
        }
        let sa = format_size_bytes(a, duration, 0.0);
        let sb = format_size_bytes(b, duration, 0.0);
        sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal)
    });

    // videos
    // Keep just the winning format per resolution and frame rate. Formats can
    // contain large fragment lists, so compare borrowed values without cloning.
    let mut groups = HashMap::new();
    for f in formats {
        let vcodec = f.get("vcodec").and_then(|v| v.as_str()).unwrap_or("");
        let height = to_pos_opt(f.get("height")) as u32;
        let width = to_pos_opt(f.get("width")) as u32;
        if vcodec.is_empty() || vcodec == "none" || height == 0 || width == 0 {
            continue;
        }
        let has_audio = f.get("acodec").and_then(|v| v.as_str())
            .is_some_and(|a| !a.is_empty() && a != "none");
        if !has_audio && best_audio.is_none() {
            continue;
        }
        let fps = (to_pos_opt(f.get("fps")) as u32).max(1);
        let bitrate = format_bitrate_kbps(f, duration);
        let size = format_size_bytes(f, duration, bitrate);
        let mp4 = f.get("ext").and_then(|v| v.as_str()).is_some_and(|v| v.eq_ignore_ascii_case("mp4"));
        let rank = (bitrate, mp4, size);
        let group = groups.entry((height, fps)).or_insert((rank, f, width, has_audio));
        if rank > group.0 {
            *group = (rank, f, width, has_audio);
        }
    }

    let mut sorted: Vec<_> = groups.into_iter().collect();
    sorted.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let mut out = Vec::with_capacity(sorted.len());
    for ((height, fps), ((bitrate, _, size), f, width, has_audio)) in sorted {
        let fid = f["format_id"].as_str().unwrap_or_default();
        let (selector, audio_size) = match best_audio.filter(|_| !has_audio) {
            Some(audio) => {
                let aid = audio["format_id"].as_str().unwrap_or_default();
                let ab = format_bitrate_kbps(audio, duration);
                (format!("{}+{}", fid, aid), format_size_bytes(audio, duration, ab))
            }
            None => (fid.to_string(), 0.0),
        };
        out.push(QualityOption {
            id: format!("q{}", out.len() + 1),
            label: format!("{} \u{00b7} {} fps", quality_name(height), fps),
            height,
            width,
            fps,
            bitrate_kbps: bitrate.round() as u32,
            size_bytes: (size + audio_size).round() as u64,
            exact_size: to_pos_opt(f.get("filesize")) > 0.0,
            file_tag: format!("{}p{}", height, fps),
            selector,
            needs_merge: !has_audio,
            _format_id: fid.to_string(),
        });
    }

    let audio_option = best_audio.map(|ba| {
        let ab = format_bitrate_kbps(ba, duration);
        let asz = format_size_bytes(ba, duration, ab);
        let fid = ba
            .get("format_id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        QualityOption {
            id: "audio".into(),
            label: format!("MP3 \u{00b7} best audio ({} kbps source)", (ab.round() as u32).max(1)),
            height: 0,
            width: 0,
            fps: 0,
            bitrate_kbps: ab.round() as u32,
            size_bytes: asz.round() as u64,
            exact_size: to_pos_opt(ba.get("filesize")) > 0.0,
            file_tag: "mp3".into(),
            selector: fid.clone(),
            needs_merge: false,
            _format_id: fid,
        }
    });
    (out, audio_option)
}

fn normalize_youtube_url(input: &str) -> Option<String> {
    let raw = input.trim();
    if raw.is_empty() {
        return None;
    }
    let mut raw = raw.to_string();
    if !raw.to_lowercase().starts_with("http://") && !raw.to_lowercase().starts_with("https://") {
        raw = format!("https://{}", raw);
    }
    let url = Url::parse(&raw).ok()?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return None;
    }
    let host = url.host_str()?.to_lowercase();
    let host = host
        .trim_start_matches("www.")
        .trim_start_matches("m.")
        .trim_start_matches("music.")
        .to_string();
    if !["youtube.com", "youtu.be", "youtube-nocookie.com"].contains(&host.as_str()) {
        return None;
    }
    let mut video_id = String::new();
    if host == "youtu.be" {
        video_id = url.path().trim_start_matches('/').split('/').next().unwrap_or("").to_string();
    } else if url.path() == "/watch" {
        video_id = url.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string()).unwrap_or_default();
    } else {
        let parts: Vec<&str> = url.path().split('/').filter(|s| !s.is_empty()).collect();
        if !parts.is_empty() && ["shorts", "live", "embed", "v"].contains(&parts[0]) {
            video_id = parts.get(1).copied().unwrap_or("").to_string();
        }
    }
    let re_ok = video_id.len() >= 6
        && video_id.len() <= 64
        && video_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    if !re_ok {
        return None;
    }
    Some(format!("https://www.youtube.com/watch?v={}", video_id))
}

fn friendly_error(raw: &str) -> String {
    let text = strip_ansi(raw);
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let error_line = lines
        .iter()
        .rev()
        .find(|l| l.to_uppercase().starts_with("ERROR:"))
        .copied()
        .or_else(|| lines.last().copied())
        .unwrap_or("");
    let detail = error_line.replace("ERROR:", "").trim().to_string();
    // case-insensitive contains
    let lower = detail.to_lowercase();
    let check = |needle: &str| lower.contains(needle);
    if check("not a bot") || check("sign in to confirm you") {
        return "YouTube blocked the request. Wait a few minutes and try again.".into();
    }
    if check("age") && (check("confirm") || check("restricted")) {
        return "YouTube needs an age check for this video. It cannot be downloaded here.".into();
    }
    if check("private video") || check("is private") {
        return "This video is private.".into();
    }
    if check("members-only") || check("members only") || check("join this channel") {
        return "This video is for channel members only.".into();
    }
    if check("live event") || check("is live") || check("premieres in") || check("will begin") {
        return "This is a live stream or a premiere. Try again after it ends.".into();
    }
    if check("video unavailable") || check("has been removed") || check("no longer available") {
        return "This video is not available. Check the link.".into();
    }
    if check("requested format is not available") || check("requested merging of formats") {
        return "That quality is not available now. Check the video again.".into();
    }
    if check("drm") {
        return "This video is protected and cannot be downloaded.".into();
    }
    if check("ffmpeg") || check("ffprobe") {
        return "The video could not be finished because FFmpeg is missing.".into();
    }
    if check("unsupported url") || check("not a valid url") {
        return "This link is not a YouTube video link.".into();
    }
    if !detail.is_empty() {
        if detail.len() > 280 {
            return format!("{}...", detail.chars().take(277).collect::<String>());
        }
        return detail;
    }
    "Could not get this video. Check the link and try again.".into()
}

fn sanitize_filename_part(value: &str, max_len: usize) -> String {
    // remove control and invalid chars
    let mut s = String::new();
    for c in value.chars() {
        if c < ' ' || c == '\u{007f}' || "<>:\"/\\|?*".contains(c) {
            s.push(' ');
        } else {
            s.push(c);
        }
    }
    // collapse whitespace
    let mut out = String::new();
    let mut prev_space = false;
    for c in s.chars() {
        if c.is_whitespace() {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(c);
            prev_space = false;
        }
    }
    let out = out.trim().to_string();
    let mut out = out.trim_end_matches(|c: char| c == '.' || c == ' ').to_string();
    if out.len() > max_len {
        out = out.chars().take(max_len).collect::<String>().trim_end_matches(|c: char| c == '.' || c == ' ').trim().to_string();
    }
    if out.is_empty() {
        "video".into()
    } else {
        out
    }
}

fn unique_output_base(dir: &Path, title: &str, video_id: &str, tag: &str) -> String {
    let safe_title = sanitize_filename_part(title, 90);
    let safe_id = if video_id.is_empty() {
        "video".to_string()
    } else {
        video_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-').collect()
    };
    let safe_id = if safe_id.is_empty() { "video".to_string() } else { safe_id };
    let base = format!("{} [{}] ({})", safe_title, safe_id, tag);
    let mut candidate = base.clone();
    let mut n = 2;
    let exts = [".mp4", ".mp3", ".webm", ".mkv", ".mov", ".part", ".ytdl"];
    while exts.iter().any(|ext| dir.join(format!("{}{}", candidate, ext)).exists()) {
        candidate = format!("{} ({})", base, n);
        n += 1;
    }
    candidate
}

// ---------- engine ensure ----------

fn ensure_engine() -> bool {
    let ytdlp = ytdlp_path();
    if let Ok(md) = fs::metadata(&ytdlp) {
        if md.is_file() && md.len() > 1_000_000 {
            return true;
        }
    }
    let _ = fs::create_dir_all(tools_dir());
    let tmp = ytdlp.with_extension("exe.download");
    println!("Downloader engine not found. Downloading it now...");
    let url = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
    match ureq::get(url).call() {
        Ok(resp) => {
            let mut reader = resp.into_reader();
            let mut buf = Vec::new();
            if reader.read_to_end(&mut buf).is_ok() && buf.len() > 1_000_000 {
                let _ = fs::write(&tmp, &buf);
                let _ = fs::remove_file(&ytdlp);
                if fs::rename(&tmp, &ytdlp).is_ok() {
                    println!("Downloader engine is ready.");
                    return true;
                }
            }
        }
        Err(e) => {
            eprintln!("Could not download the downloader engine: {}", e);
        }
    }
    let _ = fs::remove_file(&tmp);
    false
}

fn ensure_deno() -> bool {
    let deno = deno_path();
    if let Ok(md) = fs::metadata(&deno) {
        if md.is_file() && md.len() > 10_000_000 {
            return true;
        }
    }
    let _ = fs::create_dir_all(tools_dir());
    let zip = tools_dir().join("deno.download.zip");
    println!("YouTube helper not found. Downloading it now...");
    let url = "https://github.com/denoland/deno/releases/latest/download/deno-x86_64-pc-windows-msvc.zip";
    match ureq::get(url).call() {
        Ok(resp) => {
            let mut reader = resp.into_reader();
            let mut buf = Vec::new();
            if reader.read_to_end(&mut buf).is_ok() {
                if fs::write(&zip, &buf).is_ok() {
                    let quote = |v: &str| format!("'{}'", v.replace('\'', "''"));
                    let cmd = format!(
                        "Expand-Archive -LiteralPath {} -DestinationPath {} -Force",
                        quote(&zip.to_string_lossy()),
                        quote(&tools_dir().to_string_lossy())
                    );
                    let out = Command::new("powershell.exe")
                        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &cmd])
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::piped())
                        .creation_flags(CREATE_NO_WINDOW)
                        .output();
                    let _ = fs::remove_file(&zip);
                    match out {
                        Ok(o) if o.status.success() => {
                            if let Ok(md) = fs::metadata(&deno) {
                                if md.is_file() && md.len() > 10_000_000 {
                                    println!("YouTube helper is ready.");
                                    return true;
                                }
                            }
                        }
                        Ok(o) => {
                            eprintln!("Could not unpack the helper: {}", String::from_utf8_lossy(&o.stderr));
                        }
                        Err(e) => eprintln!("Could not unpack the helper: {}", e),
                    }
                }
            }
        }
        Err(e) => eprintln!("Could not download the YouTube helper: {}", e),
    }
    let _ = fs::remove_file(&zip);
    false
}

fn find_ffmpeg() -> Option<PathBuf> {
    let bundled = tools_dir().join("ffmpeg.exe");
    if is_portable() && bundled.is_file() {
        return Some(bundled);
    }
    let mut candidates: Vec<Option<PathBuf>> = Vec::new();
    if let Ok(v) = std::env::var("FFMPEG_PATH") {
        candidates.push(Some(PathBuf::from(v)));
    }
    // Bun.which not available; check PATH
    if let Ok(path_var) = std::env::var("PATH") {
        for dir in path_var.split(';') {
            let p = PathBuf::from(dir).join("ffmpeg.exe");
            candidates.push(Some(p));
            let p = PathBuf::from(dir).join("ffmpeg");
            candidates.push(Some(p));
        }
    }
    candidates.push(Some(app_dir().join("tools").join("ffmpeg.exe")));
    candidates.push(Some(app_dir().join("ffmpeg.exe")));
    candidates.push(Some(PathBuf::from("C:\\ffmpeg\\bin\\ffmpeg.exe")));
    candidates.push(Some(PathBuf::from("C:\\msys64\\ucrt64\\bin\\ffmpeg.exe")));
    for c in candidates {
        if let Some(p) = c {
            if p.is_file() {
                return Some(p);
            }
        }
    }
    // runtime root
    let runtime_root = dirs_home().join(".config").join("freebuff-desktop").join("runtimes").join("ffmpeg");
    if let Ok(entries) = fs::read_dir(&runtime_root) {
        for ver in entries.flatten() {
            if !ver.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            for platform in ["win32-x64", "win32-arm64", "win32-ia32"] {
                let cand = ver.path().join(platform).join("ffmpeg.exe");
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
}

// ---------- inspect ----------

fn run_ytdlp_full(args: &[String], timeout_ms: u64) -> (String, String, i32, bool) {
    let ytdlp = ytdlp_path();
    let mut cmd = Command::new(&ytdlp);
    // Windows startup can leave the app in System32. yt-dlp writes scratch files in its working directory.
    cmd.current_dir(std::env::temp_dir())
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => return (String::new(), String::new(), -1, false),
    };
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let h1 = thread::spawn(move || {
        let mut r = stdout;
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).to_string()
    });
    let h2 = thread::spawn(move || {
        let mut r = stderr;
        let mut buf = Vec::new();
        let _ = r.read_to_end(&mut buf);
        String::from_utf8_lossy(&buf).to_string()
    });
    let start = Instant::now();
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if start.elapsed() > Duration::from_millis(timeout_ms) {
                    timed_out = true;
                    let _ = child.kill();
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(_) => break,
        }
    }
    let status = child.wait().ok();
    let code = status.and_then(|s| s.code()).unwrap_or(-1);
    let so = h1.join().unwrap_or_default();
    let se = h2.join().unwrap_or_default();
    (so, se, code, timed_out)
}

fn info_args(video_url: &str) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--dump-single-json".into(),
        "--skip-download".into(),
        "--no-playlist".into(),
        "--no-warnings".into(),
        "--no-colors".into(),
    ];
    {
        let deno_ready = *DENO_READY.lock().unwrap();
        if deno_ready {
            args.push("--js-runtimes".into());
            args.push(format!("deno:{}", deno_path().display()));
        }
    }
    args.push(video_url.to_string());
    args
}

fn quick_info(video_url: &str) -> Option<serde_json::Value> {
    static HTTP: OnceLock<ureq::Agent> = OnceLock::new();
    let text = HTTP.get_or_init(ureq::Agent::new).get("https://www.youtube.com/oembed")
        .query("url", video_url).query("format", "json")
        .timeout(Duration::from_secs(2)).call().ok()?.into_string().ok()?;
    let data: serde_json::Value = serde_json::from_str(&text).ok()?;
    Some(serde_json::json!({
        "id": video_url.split_once("?v=")?.1,
        "title": data["title"].as_str()?, "uploader": data["author_name"],
        "thumbnail": data["thumbnail_url"]
    }))
}

fn fetch_video_info(video_url: &str) -> Result<(serde_json::Value, String), (u16, String)> {
    let args = info_args(video_url);
    let (stdout, stderr, code, timed_out) = run_ytdlp_full(&args, 90000);
    if timed_out {
        log_event("error", format!("Check failed: YouTube took too long for {}", video_url));
        return Err((504, "YouTube took too long to answer. Try again.".into()));
    }
    if code != 0 {
        eprintln!("yt-dlp info error: {}", strip_ansi(&stderr).chars().take(1500).collect::<String>());
        let msg = friendly_error(&stderr);
        log_event("error", format!("Check failed: {}", msg));
        return Err((422, msg));
    }
    let info: serde_json::Value = serde_json::from_str(&stdout)
        .map_err(|_| (502u16, "YouTube sent an unexpected answer. Try again.".to_string()))?;
    if info.get("_type").and_then(|x| x.as_str()) == Some("playlist") {
        return Err((400, "Paste a link to one video, not a playlist.".into()));
    }
    Ok((info, stdout))
}

fn info_response(entry: &InfoEntry) -> serde_json::Value {
    if !entry.full_ready {
        return serde_json::json!({
            "url": entry.url, "token": entry.token, "title": entry.title, "thumbnail": entry.thumbnail,
            "uploader": entry.uploader, "duration": 0, "pending": true, "ready": false,
            "options": [{"id":"best", "label":"Best available"}], "audio": {}
        });
    }
    let opts_json: Vec<serde_json::Value> = entry
        .options
        .iter()
        .map(|o| {
            serde_json::json!({
                "id": o.id,
                "label": o.label,
                "height": o.height,
                "fps": o.fps,
                "bitrateKbps": o.bitrate_kbps,
                "sizeBytes": o.size_bytes,
            })
        })
        .collect();
    let audio_json = entry
        .audio
        .as_ref()
        .map(|a| serde_json::json!({"bitrateKbps": a.bitrate_kbps, "sizeBytes": a.size_bytes}))
        .unwrap_or(serde_json::Value::Null);
    serde_json::json!({
        "token": entry.token,
        "url": entry.url,
        "captions": entry.captions,
        "title": entry.title,
        "uploader": entry.uploader,
        "duration": entry.duration,
        "thumbnail": entry.thumbnail,
        "options": opts_json,
        "audio": audio_json,
        "pending": !entry.full_ready,
        "ready": entry.full_ready,
    })
}

fn respond_info(req: tiny_http::Request, entry: &InfoEntry) {
    let response = match &entry.check_error {
        Some((status, msg)) => json_resp(&serde_json::json!({"error": msg}), *status),
        None => json_resp(&info_response(entry), 200),
    };
    let _ = req.respond(response);
}

// A desktop preview, a repeat check and an extension download can all
// share one extraction. Only the check workers and download threads wait.
fn wait_for_info(token: &str, allow_preview: bool) -> Option<InfoEntry> {
    let cache = info_cache().lock().unwrap();
    let cache = INFO_CHANGED.wait_while(cache, |entries| {
        entries.get(token).is_some_and(|e| {
            !e.full_ready && !(allow_preview && !e.title.is_empty())
        })
    }).unwrap();
    cache.get(token).cloned()
}

fn update_metadata(entry: &mut InfoEntry, info: &serde_json::Value) {
    entry.captions = library::captions(info);
    entry.title = info["title"].as_str().unwrap_or("Untitled video").to_string();
    entry.uploader = info["uploader"].as_str().or_else(|| info["channel"].as_str())
        .unwrap_or_default().to_string();
    entry.thumbnail = info["thumbnail"].as_str().filter(|s| s.starts_with("https://"))
        .unwrap_or_default().to_string();
    entry.duration = to_pos_opt(info.get("duration"));
}

fn check_video(req: tiny_http::Request, video_url: String, preview: bool) {
    cleanup_caches();
    let mut cache = info_cache().lock().unwrap();
    if let Some(existing) = cache.values().find(|e| e.url == video_url && e.check_error.is_none()) {
        let token = existing.token.clone();
        drop(cache);
        if let Some(entry) = wait_for_info(&token, preview) {
            respond_info(req, &entry);
        } else {
            let _ = req.respond(json_resp(&serde_json::json!({"error": "Check the video again."}), 404));
        }
        return;
    }

    let token = Uuid::new_v4().to_string();
    let mut entry = InfoEntry {
        token: token.clone(),
        video_id: video_url.split_once("?v=").map(|(_, id)| id).unwrap_or("video").to_owned(),
        url: video_url.clone(),
        created_at: now_ms(),
        ..InfoEntry::default()
    };
    cache.insert(token.clone(), entry.clone());
    drop(cache);

    let mut reply = Some(req);
    let result = if preview {
        let url = video_url.clone();
        let worker = thread::spawn(move || fetch_video_info(&url));
        if let Some(quick) = quick_info(&video_url).filter(|_| !worker.is_finished()) {
            update_metadata(&mut entry, &quick);
            info_cache().lock().unwrap().insert(token.clone(), entry.clone());
            INFO_CHANGED.notify_all();
            respond_info(reply.take().unwrap(), &entry);
        }
        worker.join().unwrap()
    } else {
        fetch_video_info(&video_url)
    };

    match result {
        Ok((info, source)) => {
            update_metadata(&mut entry, &info);
            (entry.options, entry.audio) = choose_formats(&info);
            if entry.options.is_empty() && entry.audio.is_none() {
                entry.check_error = Some((422, "This video has no downloadable formats.".into()));
            } else {
                if source.len() <= MAX_SOURCE_BYTES && info["is_live"] != true {
                    entry.source = Some(Arc::new(source));
                }
                log_event("info", format!("Checked video: {}", entry.title));
            }
        }
        Err(error) => entry.check_error = Some(error),
    }
    entry.created_at = now_ms();
    entry.full_ready = true;
    let mut cache = info_cache().lock().unwrap();
    cache.insert(token, entry.clone());
    if cache.values().filter(|e| e.source.is_some()).count() > MAX_SOURCES {
        if let Some(oldest) = cache.values_mut().filter(|e| e.source.is_some()).min_by_key(|e| e.created_at) {
            oldest.source = None;
        }
    }
    drop(cache);
    INFO_CHANGED.notify_all();
    if let Some(req) = reply {
        respond_info(req, &entry);
    }
}

// ---------- HTTP handling ----------

#[derive(Deserialize)]
struct InfoReq {
    preview: Option<bool>,
    url: Option<String>,
}
#[derive(Deserialize)]
struct DownloadReq {
    desktop: Option<bool>,
    #[serde(rename = "extensionId")]
    extension_id: Option<String>,
    clips: Option<Vec<[f64; 2]>>,
    #[serde(rename = "skipExisting")]
    skip_existing: Option<bool>,
    token: Option<String>,
    #[serde(rename = "optionId")]
    option_id: Option<String>,
    format: Option<String>,
    bitrate: Option<u32>,
}
#[derive(Deserialize)]
struct SettingsReq {
    folder: Option<String>,
    #[serde(rename = "startOnStartup")]
    start_on_startup: Option<bool>,
    #[serde(rename = "minimizeOnStartup")]
    minimize_on_startup: Option<bool>,
    #[serde(rename = "closeToTray")]
    close_to_tray: Option<bool>,
    #[serde(rename = "askWhereToSave")]
    ask_where_to_save: Option<bool>,
}
#[derive(Deserialize)]
struct OpenFileReq {
    name: Option<String>,
    folder: Option<String>,
}
#[derive(Deserialize)]
struct WatchReq {
    url: Option<String>,
}

thread_local! {
    static CORS_ORIGIN: RefCell<Option<String>> = const { RefCell::new(None) };
}

// Only browser extensions may call the API from another origin.
fn extension_origin(req: &tiny_http::Request) -> Option<String> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv("Origin"))
        .map(|h| h.value.as_str().to_string())
        .filter(|o| o.starts_with("chrome-extension://") || o.starts_with("moz-extension://"))
}

fn add_cors_headers<R: Read>(r: &mut Response<R>) {
    CORS_ORIGIN.with(|c| {
        let borrowed = c.borrow();
        let Some(o) = borrowed.as_ref() else { return; };
        if let Ok(h) = Header::from_bytes("Access-Control-Allow-Origin", o.as_str()) {
            r.add_header(h);
        }
        if let Ok(h) = Header::from_bytes("Vary", "Origin") {
            r.add_header(h);
        }
        if let Ok(h) = Header::from_bytes("Access-Control-Allow-Methods", "GET, POST, OPTIONS") {
            r.add_header(h);
        }
        if let Ok(h) = Header::from_bytes("Access-Control-Allow-Headers", "content-type") {
            r.add_header(h);
        }
    });
}

fn json_resp(value: &serde_json::Value, status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(value).unwrap_or_default();
    let mut r = Response::from_data(body).with_status_code(StatusCode(status));
    let h1 = Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap();
    let h2 = Header::from_bytes("Cache-Control", "no-store").unwrap();
    r.add_header(h1);
    r.add_header(h2);
    add_cors_headers(&mut r);
    r
}
fn text_resp(body: &str, ctype: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let mut r = Response::from_data(body.as_bytes().to_vec()).with_status_code(StatusCode(200));
    let h1 = Header::from_bytes("Content-Type", ctype).unwrap();
    let h2 = Header::from_bytes("Cache-Control", "no-store").unwrap();
    r.add_header(h1);
    r.add_header(h2);
    add_cors_headers(&mut r);
    r
}

fn read_body(req: &mut tiny_http::Request) -> String {
    let mut buf = String::new();
    let _ = req.as_reader().read_to_string(&mut buf);
    buf
}

fn handle_request(mut req: tiny_http::Request) {
    let method = req.method().clone();
    let url_str = req.url().to_string();
    let parsed = Url::parse(&format!("http://x{}", url_str)).ok();
    let pathname = parsed.map(|u| u.path().to_string()).unwrap_or_else(|| url_str.clone());

    let origin = extension_origin(&req);
    CORS_ORIGIN.with(|c| *c.borrow_mut() = origin);

    // Cross-origin check from a browser extension
    if method == Method::Options {
        let mut r = Response::from_data(Vec::new()).with_status_code(StatusCode(204));
        add_cors_headers(&mut r);
        let _ = req.respond(r);
        return;
    }

    // GET /
    if method == Method::Get && pathname == "/" {
        let _ = req.respond(text_resp(include_str!("../public/index.html"), "text/html; charset=utf-8"));
        return;
    }
    if method == Method::Get && pathname == "/styles.css" {
        let _ = req.respond(text_resp(include_str!("../public/styles.css"), "text/css; charset=utf-8"));
        return;
    }
    if method == Method::Get && pathname == "/app.js" {
        let _ = req.respond(text_resp(include_str!("../public/app.js"), "text/javascript; charset=utf-8"));
        return;
    }
    if pathname == "/favicon.ico" {
        let r = Response::from_data(Vec::new()).with_status_code(StatusCode(204));
        let _ = req.respond(r);
        return;
    }
    if method == Method::Get && pathname == "/api/health" {
        let er = *ENGINE_READY.lock().unwrap();
        let dr = *DENO_READY.lock().unwrap();
        let fp = FFMPEG_PATH.lock().unwrap().is_some();
        let v = serde_json::json!({"ok": true, "engineReady": er, "denoReady": dr, "ffmpegReady": fp});
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    if method == Method::Post && matches!(pathname.as_str(), "/api/playlist" | "/api/subtitles" | "/api/recycle") {
        library::handle(req, &pathname);
        return;
    }

    // POST /api/info
    if method == Method::Post && pathname == "/api/info" {
        let body = read_body(&mut req);
        let parsed_body: Result<InfoReq, _> = serde_json::from_str(&body);
        let preview = matches!(&parsed_body, Ok(b) if b.preview == Some(true));
        let url_input = parsed_body.ok().and_then(|b| b.url).unwrap_or_default();
        let video_url = match normalize_youtube_url(&url_input) {
            Some(u) => u,
            None => {
                let v = serde_json::json!({"error": "Paste a valid YouTube video link."});
                let _ = req.respond(json_resp(&v, 400));
                return;
            }
        };

        // ensure engine
        {
            let er = ENGINE_READY.lock().unwrap();
            if !*er {
                drop(er);
                let ok = ensure_engine();
                *ENGINE_READY.lock().unwrap() = ok;
                if !ok {
                    let v = serde_json::json!({"error": "The downloader engine is missing. Connect to the internet and restart the app."});
                    let _ = req.respond(json_resp(&v, 503));
                    return;
                }
            }
        }
        check_video(req, video_url, preview);
        return;
    }

    // POST /api/info-update - the full quality list finished loading
    if method == Method::Post && pathname == "/api/info-update" {
        let body = read_body(&mut req);
        #[derive(Deserialize)]
        struct TokenReq {
            token: Option<String>,
        }
        let parsed: Result<TokenReq, _> = serde_json::from_str(&body);
        let token = parsed.ok().and_then(|b| b.token).unwrap_or_default();
        let entry = info_cache().lock().unwrap().get(&token).cloned();
        match entry {
            Some(e) => respond_info(req, &e),
            None => {
                let v = serde_json::json!({"error": "The video details expired. Check the video again."});
                let _ = req.respond(json_resp(&v, 404));
            }
        }
        return;
    }

    // POST /api/download
    if method == Method::Post && pathname == "/api/download" {
        let body = read_body(&mut req);
        let parsed: Result<DownloadReq, _> = serde_json::from_str(&body);
        let req_data = parsed.ok();
        let token = req_data.as_ref().and_then(|b| b.token.clone()).unwrap_or_default();
        let option_id = req_data.as_ref().and_then(|b| b.option_id.clone()).unwrap_or_default();
        let want_mp3 = req_data
            .as_ref()
            .and_then(|b| b.format.clone())
            .map(|f| f.eq_ignore_ascii_case("mp3"))
            .unwrap_or(false);
        let mp3_kbps = req_data
            .as_ref()
            .and_then(|b| b.bitrate)
            .filter(|k| [128u32, 192, 256, 320].contains(k))
            .unwrap_or(320);

        let entry = info_cache().lock().unwrap().get(&token).cloned();
        let Some(entry) = entry.filter(|e| now_ms().saturating_sub(e.created_at) <= INFO_TTL_MS) else {
            let v = serde_json::json!({"error": "The video details expired. Check the video again."});
            let _ = req.respond(json_resp(&v, 404));
            return;
        };
        if entry.check_error.is_some() {
            respond_info(req, &entry);
            return;
        }

        let (selector, needs_merge, tag, mp3_kbps) = if want_mp3 {
            if entry.full_ready && entry.audio.is_none() {
                let v = serde_json::json!({"error": "This video has no audio that can be saved as MP3."});
                let _ = req.respond(json_resp(&v, 400));
                return;
            }
            (
                "bestaudio/best".to_string(),
                false,
                format!("mp3-{}kbps", mp3_kbps),
                mp3_kbps,
            )
        } else if option_id == "best" {
            ("bestvideo+bestaudio/best".into(), true, "best".into(), 0u32)
        } else {
            let option = match entry.options.iter().find(|o| o.id == option_id) {
                Some(o) => o,
                None => {
                    let v = serde_json::json!({"error": "Choose a quality from the list."});
                    let _ = req.respond(json_resp(&v, 400));
                    return;
                }
            };
            (
                option.selector.clone(),
                option.needs_merge,
                format!("{}p{}", option.height, option.fps),
                0u32,
            )
        };

        let clips = req_data.as_ref().and_then(|r| r.clips.clone()).unwrap_or_default();
        if !clips.is_empty() && (want_mp3 || !library::valid_clips(&clips, entry.duration)) {
            let _ = req.respond(json_resp(&serde_json::json!({"error":"Choose valid MP4 clip times within the video."}),400));
            return;
        }
        let tag = library::clip_tag(tag, &clips);
        let dd = if *ASK_WHERE_TO_SAVE.lock().unwrap() {
            let start = get_download_dir();
            match FileDialog::new()
                .set_title("Choose where to save this download")
                .set_directory(&start)
                .pick_folder()
            {
                Some(p) => check_save_folder(&p).map(|_| p),
                None => {
                    log_event("info", format!("Download cancelled (no folder picked): {}", entry.title));
                    let v = serde_json::json!({"error": "No save folder was chosen. The download was cancelled."});
                    let _ = req.respond(json_resp(&v, 400));
                    return;
                }
            }
        } else {
            prepare_download_dir()
        };
        let dd = match dd {
            Ok(dir) => dir,
            Err(error) => {
                let _ = req.respond(json_resp(&serde_json::json!({"error": error}), 400));
                return;
            }
        };
        if req_data.as_ref().is_some_and(|r| r.skip_existing == Some(true)) {
            if let Some(name) = library::existing(&dd, &entry.video_id, &tag, want_mp3) {
                let _ = req.respond(json_resp(&serde_json::json!({"duplicate": name, "folder": dd}),200));
                return;
            }
        }
        let base = unique_output_base(&dd, &entry.title, &entry.video_id, &tag);

        let job_id = Uuid::new_v4().to_string();
        let job = Job {
            extension_id: req_data.as_ref().filter(|r| r.desktop != Some(true))
                .map(|r| r.extension_id.clone().unwrap_or_else(|| job_id.clone())),
            title: entry.title.clone(),
            format: if want_mp3 { "mp3" } else { "mp4" },
            video_url: entry.url.clone(),
            captions: entry.captions.clone(),
            base: base.clone(),
            id: job_id.clone(),
            status: "queued".into(),
            percent: 0.0,
            speed_bps: 0.0,
            downloaded_bytes: 0,
            total_bytes: 0,
            estimated: false,
            phase: "Starting".into(),
            filename: String::new(),
            error: String::new(),
            size_bytes: 0,
            created_at: now_ms(),
            folder: dd.to_string_lossy().to_string(),
            process: None,
        };
        let job_arc = Arc::new(Mutex::new(job));
        jobs_map().lock().unwrap().insert(job_id.clone(), job_arc.clone());
        cleanup_caches();
        let kind = if want_mp3 {
            format!("MP3 ({} kbps)", mp3_kbps)
        } else {
            format!("MP4 ({})", tag)
        };
        log_event("info", format!("Queued {}: {}", kind, entry.title));

        thread::spawn(move || {
            let entry = if entry.full_ready {
                entry
            } else {
                {
                    let mut job = job_arc.lock().unwrap();
                    if job.status == "cancelled" {
                        return;
                    }
                    job.phase = "Checking formats".into();
                }
                wait_for_info(&token, false).unwrap_or(entry)
            };
            if let Some((_, msg)) = entry.check_error {
                let mut job = job_arc.lock().unwrap();
                if job.status == "cancelled" {
                    return;
                }
                job.status = "failed".into();
                job.phase = "Failed".into();
                job.error = msg;
                return;
            }
            if clips.is_empty() {
                start_download(job_arc, entry, selector, needs_merge, mp3_kbps, base, dd);
                return;
            }
            // Only clean up files made inside this job's own new scratch directory.
            let work = dd.join(format!(".clips-{}", job_arc.lock().unwrap().id));
            if fs::create_dir(&work).is_err() {
                let mut j = job_arc.lock().unwrap();
                j.status = "failed".into();
                j.error = "Cannot create a working folder for this edit.".into();
                return;
            }
            start_clipped_download(job_arc, entry, selector, base.clone(), work.clone(), clips);
            if let Ok(files) = fs::read_dir(&work) {
                for file in files.flatten() {
                    if file.file_type().is_ok_and(|kind| kind.is_file()) {
                        let _ = fs::remove_file(file.path());
                    } else if file.file_type().is_ok_and(|kind| kind.is_dir()) {
                        let _ = fs::remove_dir_all(file.path());
                    }
                }
            }
            let _ = fs::remove_dir(work);
        });

        let v = serde_json::json!({"jobId": job_id});
        let _ = req.respond(json_resp(&v, 202));
        return;
    }

    if pathname == "/api/extension-queue" {
        #[derive(Deserialize, Serialize)]
        struct Pending {
            id: String,
            title: String,
            format: String,
            status: String,
        }
        static PENDING: OnceLock<Mutex<HashMap<String, (u64, Vec<Pending>)>>> = OnceLock::new();
        let pending = PENDING.get_or_init(Default::default);
        if method == Method::Post {
            #[derive(Deserialize)]
            struct Snapshot { client: String, items: Vec<Pending> }
            if let Ok(snapshot) = serde_json::from_str::<Snapshot>(&read_body(&mut req)) {
                let mut clients = pending.lock().unwrap();
                clients.retain(|_, (time, _)| now_ms().saturating_sub(*time) < 60000);
                if snapshot.items.is_empty() {
                    clients.remove(&snapshot.client);
                } else if clients.len() < 64 || clients.contains_key(&snapshot.client) {
                    clients.insert(snapshot.client, (now_ms(), snapshot.items));
                }
                drop(clients);
                let _ = req.respond(json_resp(&serde_json::json!({}), 200));
            } else {
                let _ = req.respond(json_resp(&serde_json::json!({"error":"Invalid queue"}), 400));
            }
            return;
        }
        if method == Method::Get {
            let jobs: Vec<_> = jobs_map().lock().unwrap().values().cloned().collect();
            let mut rows = Vec::new();
            for job in jobs {
                let job = job.lock().unwrap();
                if let Some(id) = &job.extension_id {
                    rows.push(serde_json::json!({"id":id,"title":job.title,"format":job.format,
                        "created":job.created_at,"job":job_view(&job)}));
                }
            }
            rows.sort_by_key(|row| row["created"].as_u64());
            for (time, items) in pending.lock().unwrap().values() {
                if now_ms().saturating_sub(*time) < 60000 {
                    rows.extend(items.iter().map(|item| serde_json::json!(item)));
                }
            }
            let _ = req.respond(json_resp(&serde_json::Value::Array(rows), 200));
            return;
        }
    }

    if let Some(resource) = pathname.strip_prefix("/api/jobs/") {
        let route = match method {
            Method::Get => Some((resource, "status")),
            Method::Post => resource.rsplit_once('/')
                .filter(|(_, action)| matches!(*action, "cancel" | "pause" | "resume")),
            _ => None,
        };
        if let Some((id, action)) = route {
            let job_id = urlencoding_decode(id);
            let job = jobs_map().lock().unwrap().get(&job_id).cloned();
            let (body, status) = if let Some(job) = job {
                let mut job = job.lock().unwrap();
                let result = match action {
                    "cancel" => cancel_download(&mut job),
                    "pause" | "resume" => set_download_paused(&mut job, action == "pause"),
                    _ => Ok(()),
                };
                match result {
                    Ok(()) => (serde_json::to_value(job_view(&job)).unwrap(), 200),
                    Err(error) => (serde_json::json!({"error": error}), 500),
                }
            } else {
                (serde_json::json!({"error": "Download not found. Check the downloads folder."}), 404)
            };
            let _ = req.respond(json_resp(&body, status));
            return;
        }
    }

    // POST /api/open-folder
    if method == Method::Post && pathname == "/api/open-folder" {
        let (v, status) = match open_download_folder() {
            Ok(path) => (serde_json::json!({"ok": true, "folder": path.to_string_lossy()}), 200),
            Err(_) => (serde_json::json!({"error": "Could not open the downloads folder."}), 500),
        };
        let _ = req.respond(json_resp(&v, status));
        return;
    }

    // GET /api/files
    if method == Method::Get && pathname == "/api/files" {
        let dir = get_download_dir();
        let mut files: Vec<serde_json::Value> = Vec::new();
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_lowercase();
                if !library::media_file(&path) {
                    continue;
                }
                let md = match entry.metadata() {
                    Ok(m) => m,
                    Err(_) => continue,
                };
                if !md.is_file() || md.len() == 0 {
                    continue;
                }
                let modified = md
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                    .map(|d| d.as_millis() as u64)
                    .unwrap_or(0);
                files.push(serde_json::json!({
                    "name": entry.file_name().to_string_lossy(),
                    "sizeBytes": md.len(),
                    "modifiedMs": modified,
                    "ext": ext,
                }));
            }
        }
        files.sort_by(|a, b| {
            let ma = a.get("modifiedMs").and_then(|v| v.as_u64()).unwrap_or(0);
            let mb = b.get("modifiedMs").and_then(|v| v.as_u64()).unwrap_or(0);
            mb.cmp(&ma)
        });
        let v = serde_json::json!({"folder": dir.to_string_lossy(), "files": files});
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // POST /api/open-file
    if method == Method::Post && pathname == "/api/open-file" {
        let body = read_body(&mut req);
        let parsed: Result<OpenFileReq, _> = serde_json::from_str(&body);
        let parsed = parsed.ok();
        let name = parsed.as_ref().and_then(|b| b.name.clone()).unwrap_or_default();
        let name = name.trim().to_string();
        if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
            let v = serde_json::json!({"error": "Choose a file from the list."});
            let _ = req.respond(json_resp(&v, 400));
            return;
        }
        // Queue items can be saved in a folder picked with "Ask where to save".
        let folder = parsed.as_ref().and_then(|b| b.folder.clone()).unwrap_or_default();
        let folder = folder.trim();
        let base = if folder.is_empty() { get_download_dir() } else { PathBuf::from(folder) };
        let path = base.join(&name);
        if !path.is_file() {
            let v = serde_json::json!({"error": "That file is no longer in the download folder."});
            let _ = req.respond(json_resp(&v, 404));
            return;
        }
        #[cfg(windows)]
        {
            let mut cmd = Command::new("explorer.exe");
            cmd.raw_arg(format!("/select,\"{}\"", path.to_string_lossy()))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let _ = cmd.spawn();
        }
        let v = serde_json::json!({"ok": true});
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // GET /api/settings
    if method == Method::Get && pathname == "/api/settings" {
        let v = serde_json::json!({
            "folder": get_download_dir().to_string_lossy(),
            "startOnStartup": autostart_enabled(),
            "minimizeOnStartup": *MINIMIZE_ON_STARTUP.lock().unwrap(),
            "closeToTray": *CLOSE_TO_TRAY.lock().unwrap(),
            "askWhereToSave": *ASK_WHERE_TO_SAVE.lock().unwrap(),
        });
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // POST /api/clipboard - read text from the Windows clipboard
    if method == Method::Post && pathname == "/api/clipboard" {
        match read_clipboard_text() {
            Some(text) => {
                let v = serde_json::json!({"text": text});
                let _ = req.respond(json_resp(&v, 200));
            }
            None => {
                let v = serde_json::json!({"error": "Could not read the clipboard. Try again."});
                let _ = req.respond(json_resp(&v, 500));
            }
        }
        return;
    }

    // A manual fetch is answered directly by the extension's background script.
    // It reads open tabs even if the YouTube content script stopped reporting.
    if method == Method::Post && pathname == "/api/browser-fetch" {
        let request = BrowserFetch {
            id: Uuid::new_v4().to_string(),
            pending: true,
            url: String::new(),
            error: String::new(),
            created_at: now_ms(),
        };
        *BROWSER_FETCH.lock().unwrap() = Some(request.clone());
        let _ = req.respond(json_resp(&serde_json::to_value(request).unwrap(), 202));
        return;
    }
    if method == Method::Get && pathname == "/api/browser-fetch" {
        let mut request = BROWSER_FETCH.lock().unwrap();
        if let Some(current) = request.as_mut() {
            if current.pending && now_ms().saturating_sub(current.created_at) >= 12000 {
                current.pending = false;
                current.error = "The browser extension did not respond. Reload the YouTube Downloader extension, then try again.".into();
            }
        }
        let _ = req.respond(json_resp(&serde_json::to_value(&*request).unwrap(), 200));
        return;
    }
    if method == Method::Post && pathname == "/api/browser-fetch-result" {
        let parsed = serde_json::from_str::<BrowserFetchResult>(&read_body(&mut req));
        let Ok(result) = parsed else {
            let _ = req.respond(json_resp(&serde_json::json!({"error": "Invalid browser response."}), 400));
            return;
        };
        let mut request = BROWSER_FETCH.lock().unwrap();
        let Some(current) = request.as_mut().filter(|r| r.id == result.id && r.pending
            && now_ms().saturating_sub(r.created_at) < 12000) else {
            let _ = req.respond(json_resp(&serde_json::json!({"ok": false}), 409));
            return;
        };
        current.pending = false;
        match result.url.as_deref().and_then(normalize_youtube_url) {
            Some(url) => {
                current.url = url.clone();
                *WATCHING.lock().unwrap() = Some((url, now_ms()));
            }
            None => {
                current.error = if result.error.is_some() {
                    "Could not read your YouTube tabs. Reload the browser extension and try again."
                } else {
                    "Open a YouTube video or Short in your browser, then try again."
                }.into();
            }
        }
        let _ = req.respond(json_resp(&serde_json::json!({"ok": true}), 200));
        return;
    }

    // POST /api/watch - the browser extension reports the open YouTube video
    if method == Method::Post && pathname == "/api/watch" {
        let body = read_body(&mut req);
        let parsed: Result<WatchReq, _> = serde_json::from_str(&body);
        let raw = parsed.ok().and_then(|b| b.url).unwrap_or_default();
        let normalized = normalize_youtube_url(&raw);
        let mut w = WATCHING.lock().unwrap();
        match normalized {
            Some(u) => {
                let changed = w.as_ref().map(|(prev, _)| prev != &u).unwrap_or(true);
                *w = Some((u.clone(), now_ms()));
                if changed {
                    log_event("info", format!("Watching on YouTube: {}", u));
                }
            }
            None => {
                if w.is_some() {
                    *w = None;
                    log_event("info", "No YouTube video open in the browser.");
                }
            }
        }
        drop(w);
        let v = serde_json::json!({"ok": true});
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // GET /api/watch
    if method == Method::Get && pathname == "/api/watch" {
        let current = WATCHING.lock().unwrap().clone();
        let v = match current {
            Some((url, ts)) if now_ms().saturating_sub(ts) <= WATCH_TTL_MS => {
                serde_json::json!({"active": true, "url": url})
            }
            _ => serde_json::json!({"active": false, "url": null}),
        };
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // GET /api/logs
    if method == Method::Get && pathname == "/api/logs" {
        let entries: Vec<LogEntry> = logs_store()
            .lock()
            .map(|l| l.iter().rev().cloned().collect())
            .unwrap_or_default();
        let v = serde_json::json!({"entries": entries});
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // POST /api/pick-folder
    if method == Method::Post && pathname == "/api/pick-folder" {
        let current = get_download_dir();
        let folder = FileDialog::new()
            .set_title("Choose the folder for downloaded videos")
            .set_directory(&current)
            .pick_folder();
        let v = match folder {
            Some(p) => serde_json::json!({"folder": p.to_string_lossy()}),
            None => serde_json::json!({"folder": null}),
        };
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    // POST /api/settings
    if method == Method::Post && pathname == "/api/settings" {
        let body = read_body(&mut req);
        let parsed: Result<SettingsReq, _> = serde_json::from_str(&body);
        let Ok(settings) = parsed else {
            let v = serde_json::json!({"error": "Send a setting to save."});
            let _ = req.respond(json_resp(&v, 400));
            return;
        };
        if let Some(folder) = settings.folder {
            let resolved = PathBuf::from(folder.trim());
            if resolved.as_os_str().is_empty() {
                let v = serde_json::json!({"error": "Choose a valid folder."});
                let _ = req.respond(json_resp(&v, 400));
                return;
            }
            if let Err(error) = check_save_folder(&resolved) {
                let _ = req.respond(json_resp(&serde_json::json!({"error": error}), 400));
                return;
            }
            set_download_dir(resolved.clone());
            log_event("info", format!("Download folder changed to: {}", resolved.display()));
        }
        if let Some(on) = settings.start_on_startup {
            if let Err(msg) = set_autostart(on) {
                log_event("error", format!("Start with Windows failed: {}", msg));
                let v = serde_json::json!({"error": msg});
                let _ = req.respond(json_resp(&v, 500));
                return;
            }
            log_event("info", format!("Start with Windows: {}", if on { "on" } else { "off" }));
            save_config();
        }
        if let Some(on) = settings.minimize_on_startup {
            *MINIMIZE_ON_STARTUP.lock().unwrap() = on;
            save_config();
            log_event("info", format!("Start minimized: {}", if on { "on" } else { "off" }));
        }
        if let Some(on) = settings.close_to_tray {
            *CLOSE_TO_TRAY.lock().unwrap() = on;
            save_config();
            log_event("info", format!("Close to system tray: {}", if on { "on" } else { "off" }));
        }
        if let Some(on) = settings.ask_where_to_save {
            *ASK_WHERE_TO_SAVE.lock().unwrap() = on;
            save_config();
            log_event("info", format!("Ask where to save: {}", if on { "on" } else { "off" }));
        }
        let v = serde_json::json!({
            "ok": true,
            "folder": get_download_dir().to_string_lossy(),
            "startOnStartup": autostart_enabled(),
            "minimizeOnStartup": *MINIMIZE_ON_STARTUP.lock().unwrap(),
            "closeToTray": *CLOSE_TO_TRAY.lock().unwrap(),
            "askWhereToSave": *ASK_WHERE_TO_SAVE.lock().unwrap(),
        });
        let _ = req.respond(json_resp(&v, 200));
        return;
    }

    let v = serde_json::json!({"error": "Not found."});
    let _ = req.respond(json_resp(&v, 404));
}

fn urlencoding_decode(s: &str) -> String {
    // simple percent decode
    let mut out = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &s[i + 1..i + 3];
            if let Ok(val) = u8::from_str_radix(hex, 16) {
                out.push(val as char);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(' ');
        } else {
            out.push(bytes[i] as char);
        }
        i += 1;
    }
    out
}

fn cleanup_caches() {
    let now = now_ms();
    info_cache().lock().unwrap().retain(|_, e| {
        let age = now.saturating_sub(e.created_at);
        if age > SOURCE_TTL_MS {
            e.source = None;
        }
        !e.full_ready || age <= INFO_TTL_MS
    });
    jobs_map().lock().unwrap().retain(|_, job| {
        let job = job.lock().unwrap();
        !matches!(job.status.as_str(), "done" | "failed" | "cancelled") || now.saturating_sub(job.created_at) <= JOB_TTL_MS
    });
}

// ---------- download ----------

mod progress;

fn fail_job(job_arc: &Arc<Mutex<Job>>, msg: String) {
    let mut j = job_arc.lock().unwrap();
    if matches!(j.status.as_str(), "cancelling" | "cancelled") {
        mark_download_cancelled(&mut j);
    } else {
        j.status = "failed".into();
        j.phase = "Failed".into();
        j.error = msg;
    }
}

fn clip_download_args(
    entry: &InfoEntry,
    selector: &str,
    source_path: Option<&Path>,
    output_template: &str,
    start: f64,
    end: f64,
) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "--retries".into(), "4".into(),
        "--fragment-retries".into(), "4".into(),
        "--retry-sleep".into(), "http:exp=1:8".into(),
        "--retry-sleep".into(), "fragment:exp=1:8".into(),
        "--abort-on-unavailable-fragments".into(),
        "--no-playlist".into(),
        "--newline".into(),
        "--progress-delta".into(), "0.1".into(),
        "--no-warnings".into(),
        "--no-colors".into(),
        "--progress-template".into(),
        "download:YTDL_PROGRESS %(progress.status)s %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(progress.fragment_index)s %(progress.fragment_count)s %(progress.speed)s".into(),
        "--merge-output-format".into(), "mp4".into(),
        "--remux-video".into(), "mp4".into(),
        "-f".into(), selector.to_string(),
        "--download-sections".into(), format!("*{start}-{end}"),
        "--force-keyframes-at-cuts".into(),
        "-o".into(), output_template.to_string(),
    ];
    if let Some(p) = FFMPEG_PATH.lock().unwrap().clone() {
        args.push("--ffmpeg-location".into());
        args.push(p.parent().unwrap().to_string_lossy().to_string());
    }
    if *DENO_READY.lock().unwrap() {
        args.push("--js-runtimes".into());
        args.push(format!("deno:{}", deno_path().display()));
    }
    if let Some(path) = source_path {
        args.extend([
            "--load-info-json".into(),
            path.to_string_lossy().to_string(),
        ]);
    } else {
        args.push(entry.url.clone());
    }
    args
}

// Trim & join: download only the chosen time ranges, then join them into one MP4.
fn start_clipped_download(
    job_arc: Arc<Mutex<Job>>,
    mut entry: InfoEntry,
    selector: String,
    base: String,
    work: PathBuf,
    clips: Vec<[f64; 2]>,
) {
    let ytdlp = ytdlp_path();
    let source = entry.source.take()
        .filter(|_| now_ms().saturating_sub(entry.created_at) <= SOURCE_TTL_MS);
    let source_file = work.join(format!("{}.source.json", base));
    let mut use_source = source.is_some_and(|data| fs::write(&source_file, data.as_bytes()).is_ok());
    let duration = entry.duration.max(0.1);
    let clip_seconds: f64 = clips.iter().map(|[a, b]| b - a).sum();
    let full_bytes = entry
        .options
        .iter()
        .find(|o| o.selector == selector)
        .map_or(0, |o| o.size_bytes);
    let est_total = if full_bytes > 0 {
        ((full_bytes as f64) * (clip_seconds / duration).min(1.0)).round() as u64
    } else {
        0
    };
    let count = clips.len();
    let mut clip_files: Vec<PathBuf> = Vec::new();
    let mut finished_bytes: u64 = 0;

    for (index, [start, end]) in clips.iter().enumerate() {
        if job_arc.lock().unwrap().status == "cancelled" {
            return;
        }
        let part = index + 1;
        let mut attempts = 0;
        let clip_file = loop {
            attempts += 1;
            let template = format!("{}.clip{}.%(ext)s", base.replace('%', "%%"), part);
            let args = clip_download_args(
                &entry,
                &selector,
                use_source.then_some(source_file.as_path()),
                &template,
                *start,
                *end,
            );
            {
                let mut j = job_arc.lock().unwrap();
                if j.status == "cancelled" {
                    return;
                }
                j.status = "running".into();
                j.phase = format!("Downloading part {part} of {count}");
                j.speed_bps = 0.0;
                j.estimated = true;
                j.total_bytes = est_total;
                j.downloaded_bytes = finished_bytes;
                j.percent = if est_total > 0 {
                    (100.0 * finished_bytes as f64 / est_total as f64).min(99.99)
                } else {
                    0.0
                };
            }
            let mut cmd = Command::new(&ytdlp);
            cmd.args(&args)
                .current_dir(&work)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .creation_flags(CREATE_NO_WINDOW);
            let mut child = match cmd.spawn() {
                Ok(child) => child,
                Err(error) => {
                    fail_job(&job_arc, engine_start_error(&work, &error));
                    return;
                }
            };
            {
                let mut j = job_arc.lock().unwrap();
                if j.status == "cancelled" {
                    let _ = child.kill();
                    return;
                }
                j.process = download_process::DownloadProcess::attach(&child)
                    .ok()
                    .or_else(|| download_process::DownloadProcess::root_only(&child).ok());
            }

            let stdout = child.stdout.take().unwrap();
            let stderr = child.stderr.take().unwrap();
            let job_for_stdout = job_arc.clone();
            let h_stdout = thread::spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut buf: Vec<u8> = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    let raw = String::from_utf8_lossy(&buf).to_string();
                    let line = strip_ansi(&raw).trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    if let Some(p) = progress::parse(&line) {
                        let mut j = job_for_stdout.lock().unwrap();
                        if matches!(j.status.as_str(), "cancelling" | "cancelled") {
                            continue;
                        }
                        let downloaded = finished_bytes.saturating_add(p.bytes);
                        j.downloaded_bytes = downloaded;
                        j.speed_bps = p.speed;
                        j.phase = format!("Downloading part {part} of {count}");
                        j.percent = if est_total > 0 {
                            (100.0 * downloaded as f64 / est_total as f64).min(99.99)
                        } else {
                            0.0
                        };
                        continue;
                    }
                    if line.starts_with("[Merger]")
                        || line.starts_with("[VideoRemuxer]")
                        || line.starts_with("[VideoConvertor]")
                        || line.starts_with("[FixupM3u8]")
                    {
                        let mut j = job_for_stdout.lock().unwrap();
                        j.phase = format!("Finishing part {part} of {count}");
                        j.speed_bps = 0.0;
                        j.percent = if est_total > 0 {
                            (100.0 * finished_bytes as f64 / est_total as f64).min(99.99)
                        } else {
                            0.0
                        };
                    }
                }
            });
            let h_stderr = thread::spawn(move || {
                let mut lines = VecDeque::with_capacity(40);
                let mut reader = BufReader::new(stderr);
                let mut buf: Vec<u8> = Vec::new();
                loop {
                    buf.clear();
                    match reader.read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                    let raw = String::from_utf8_lossy(&buf).to_string();
                    let line = strip_ansi(&raw).trim().to_string();
                    if line.is_empty() {
                        continue;
                    }
                    if lines.len() == 40 {
                        lines.pop_front();
                    }
                    lines.push_back(line);
                }
                lines.into_iter().collect::<Vec<_>>().join("\n")
            });
            let exit_code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
            let cancelling = {
                let mut j = job_arc.lock().unwrap();
                j.process = None;
                matches!(j.status.as_str(), "cancelling" | "cancelled")
            };
            let _ = h_stdout.join();
            let detail = h_stderr.join().unwrap_or_default();
            if cancelling {
                mark_download_cancelled(&mut job_arc.lock().unwrap());
                return;
            }
            if exit_code == 0 {
                let mut found = None;
                for ext in ["mp4", "mkv", "webm", "mov"] {
                    let cand = work.join(format!("{}.clip{}.{}", base, part, ext));
                    if cand.metadata().is_ok_and(|m| m.len() > 0) {
                        found = Some(cand);
                        break;
                    }
                }
                match found {
                    Some(path) => {
                        finished_bytes = finished_bytes.saturating_add(
                            fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
                        );
                        break path;
                    }
                    None if attempts < 2 => continue,
                    None => {
                        fail_job(
                            &job_arc,
                            "The download finished, but the saved file was not found.".into(),
                        );
                        return;
                    }
                }
            }
            if use_source && attempts == 1 {
                // The cached video details may be stale. Retry with the direct link.
                use_source = false;
                continue;
            }
            eprintln!(
                "[clip {part}/{count}] Failed (exit {}): {}",
                exit_code,
                detail.chars().take(1500).collect::<String>()
            );
            let msg = friendly_error(&detail);
            fail_job(&job_arc, msg.clone());
            log_event("error", format!("Download failed: {}", msg));
            return;
        };
        clip_files.push(clip_file);
    }

    let output_name = format!("{}.mp4", base);
    match library::join_clip_files(&job_arc, &clip_files, &output_name) {
        Ok(path) => {
            let mut j = job_arc.lock().unwrap();
            j.status = "done".into();
            j.phase = "Done".into();
            j.percent = 100.0;
            j.speed_bps = 0.0;
            j.filename = path.file_name().unwrap().to_string_lossy().to_string();
            if let Ok(md) = fs::metadata(&path) {
                j.size_bytes = md.len();
            }
            let name = j.filename.clone();
            drop(j);
            log_event("success", format!("Downloaded: {}", name));
        }
        Err(error) => {
            let mut j = job_arc.lock().unwrap();
            if j.status == "cancelling" {
                mark_download_cancelled(&mut j);
            } else {
                j.status = "failed".into();
                j.phase = "Failed".into();
                j.error = error;
            }
        }
    }
}

fn start_download(
    job_arc: Arc<Mutex<Job>>,
    mut entry: InfoEntry,
    selector: String,
    needs_merge: bool,
    mp3_kbps: u32,
    base: String,
    dd: PathBuf,
) {
    let source = entry.source.take()
        .filter(|_| now_ms().saturating_sub(entry.created_at) <= SOURCE_TTL_MS);
    let output_template = format!("{}.%(ext)s", base.replace('%', "%%"));
    let is_mp3 = mp3_kbps > 0;
    let mut args: Vec<String> = vec![
        "--retries".into(), "4".into(), "--fragment-retries".into(), "4".into(),
        "--retry-sleep".into(), "http:exp=1:8".into(),
        "--retry-sleep".into(), "fragment:exp=1:8".into(),
        "--abort-on-unavailable-fragments".into(),
        "--no-playlist".into(),
        "--newline".into(),
        "--progress-delta".into(),
        "0.1".into(),
        "--no-warnings".into(),
        "--no-colors".into(),
        "--progress-template".into(),
        "download:YTDL_PROGRESS %(progress.status)s %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s %(progress.fragment_index)s %(progress.fragment_count)s %(progress.speed)s".into(),
    ];
    if is_mp3 {
        args.push("-f".into());
        args.push("bestaudio/best".into());
        args.push("-x".into());
        args.push("--audio-format".into());
        args.push("mp3".into());
        args.push("--audio-quality".into());
        args.push(format!("{}K", mp3_kbps));
    } else {
        args.push("--merge-output-format".into());
        args.push("mp4".into());
        args.push("--remux-video".into());
        args.push("mp4".into());
        args.push("-f".into());
        args.push(selector.clone());
    }
    args.push("-o".into());
    args.push(output_template.clone());
    let fp = FFMPEG_PATH.lock().unwrap().clone();
    if let Some(p) = fp {
        args.push("--ffmpeg-location".into());
        args.push(p.parent().unwrap().to_string_lossy().to_string());
    }
    let dr = *DENO_READY.lock().unwrap();
    if dr {
        args.push("--js-runtimes".into());
        args.push(format!("deno:{}", deno_path().display()));
    }
    if source.is_some() {
        args.extend(["--load-info-json".into(), "-".into()]);
    } else {
        args.push(entry.url.clone());
    }

    // spawn
    let ytdlp = ytdlp_path();
    let mut cmd = Command::new(&ytdlp);
    cmd.args(&args)
        .current_dir(&dd)
        .stdin(if source.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW);
    // Serialize starting the child with cancellation of a queued job.
    let mut j = job_arc.lock().unwrap();
    if j.status == "cancelled" {
        return;
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            j.status = "failed".into();
            j.phase = "Failed".into();
            j.error = engine_start_error(&dd, &e);
            return;
        }
    };

    j.process = match download_process::DownloadProcess::attach(&child) {
        Ok(process) => Some(process),
        Err(error) => {
            log_event("error", format!("Download pause unavailable: {error}"));
            download_process::DownloadProcess::root_only(&child).ok()
        }
    };
    j.status = "running".into();
    j.phase = "Starting".into();
    drop(j);

    let audio = entry.audio.as_ref().map_or(0, |a| a.size_bytes);
    let audio_exact = entry.audio.as_ref().is_some_and(|a| a.exact_size);
    let selected = entry.options.iter().find(|o| o.selector == selector);
    let video_exact = selected.is_some_and(|o| o.exact_size);
    let expected = if is_mp3 { audio } else { selected.map_or(0, |o| o.size_bytes) };
    let short_id = job_arc.lock().unwrap().id.chars().take(8).collect::<String>();
    let short_id_for_thread = short_id.clone();

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let job_for_stdout = job_arc.clone();
    let h_stdout = thread::spawn(move || {
        let mut completed = 0u64;
        let mut video_done = false;
        // yt-dlp prints in the Windows system text encoding, so read raw bytes
        // and decode them lossily. A strict UTF-8 read would stop early and
        // close the pipe, which makes yt-dlp fail with "[Errno 22] Invalid argument".
        let mut reader = BufReader::new(stdout);
        let mut buf: Vec<u8> = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let raw = String::from_utf8_lossy(&buf).to_string();
            let line = strip_ansi(&raw).trim().to_string();
            if line.is_empty() {
                continue;
            }
            if line.starts_with("[download] Destination:") {
                let mut j = job_for_stdout.lock().unwrap();
                j.phase = if is_mp3 || video_done {
                    "Downloading audio".into()
                } else {
                    "Downloading video".into()
                };
                // log basename
                if let Some(idx) = line.find(':') {
                    let name = line[idx + 1..].trim();
                    println!("[job {}] {}", short_id_for_thread, std::path::Path::new(name).file_name().unwrap_or_default().to_string_lossy());
                }
                continue;
            }
            if let Some(p) = progress::parse(&line) {
                let pending_audio = needs_merge && !video_done;
                let remaining = if pending_audio { audio } else { 0 };
                let hint = if video_done { audio } else { expected.saturating_sub(remaining) };
                let total = p.total(hint);
                let hint_exact = if is_mp3 || video_done { audio_exact } else { video_exact };
                let mut j = job_for_stdout.lock().unwrap();
                j.estimated = (pending_audio && !audio_exact)
                    || (!p.finished && p.exact == 0 && (!hint_exact || total != hint));
                j.downloaded_bytes = completed.saturating_add(p.bytes);
                j.total_bytes = if total == 0 { 0 } else {
                    completed.saturating_add(total).saturating_add(remaining)
                };
                j.percent = if j.total_bytes > 0 {
                    (100.0 * j.downloaded_bytes as f64 / j.total_bytes as f64).min(99.99)
                } else { 0.0 };
                j.speed_bps = p.speed;
                j.phase = if is_mp3 || video_done { "Downloading audio" } else { "Downloading video" }.into();
                if p.finished && pending_audio {
                    completed = p.bytes;
                    video_done = true;
                }
                continue;
            }
            if line.starts_with("[ExtractAudio]") {
                let mut j = job_for_stdout.lock().unwrap();
                j.phase = "Converting to MP3".into();
                j.percent = 99.99;
                j.speed_bps = 0.0;
                continue;
            }
            if line.starts_with("[Merger]") {
                let mut j = job_for_stdout.lock().unwrap();
                j.phase = "Merging video and audio".into();
                j.percent = 99.99;
                j.speed_bps = 0.0;
                continue;
            }
            if line.starts_with("[VideoRemuxer]")
                || line.starts_with("[VideoConvertor]")
                || line.starts_with("[FixupM3u8]")
            {
                let mut j = job_for_stdout.lock().unwrap();
                j.phase = "Finishing MP4 file".into();
                j.percent = 99.99;
                j.speed_bps = 0.0;
            }
        }
    });

    let h_stderr = thread::spawn(move || {
        let mut lines = VecDeque::with_capacity(40);
        let mut reader = BufReader::new(stderr);
        let mut buf: Vec<u8> = Vec::new();
        loop {
            buf.clear();
            match reader.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {}
            }
            let raw = String::from_utf8_lossy(&buf).to_string();
            let line = strip_ansi(&raw).trim().to_string();
            if line.is_empty() {
                continue;
            }
            if lines.len() == 40 {
                lines.pop_front();
            }
            lines.push_back(line);
        }
        lines.into_iter().collect::<Vec<_>>().join("\n")
    });

    // Drain both output pipes before writing a potentially large JSON document.
    if let (Some(data), Some(mut stdin)) = (&source, child.stdin.take()) {
        let _ = stdin.write_all(data.as_bytes());
    }
    let exit_code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
    let cancelled = {
        let mut job = job_arc.lock().unwrap();
        job.process = None;
        let cancelled = job.status == "cancelling" && exit_code != 0;
        if !cancelled {
            job.status = "finishing".into();
        }
        cancelled
    };
    let _ = h_stdout.join();
    let detail = h_stderr.join().unwrap_or_default();
    if cancelled {
        mark_download_cancelled(&mut job_arc.lock().unwrap());
        return;
    }

    if exit_code == 0 {
        let expected = dd.join(format!("{}.{}", base, if is_mp3 { "mp3" } else { "mp4" }));
        // find finished file
        let mut finished: Option<PathBuf> = None;
        if expected.exists() {
            if let Ok(md) = fs::metadata(&expected) {
                if md.len() > 0 {
                    finished = Some(expected);
                }
            }
        }
        if finished.is_none() {
            for ext in [".mp4", ".mp3", ".mkv", ".webm", ".mov"] {
                let cand = dd.join(format!("{}{}", base, ext));
                if cand.exists() {
                    if let Ok(md) = fs::metadata(&cand) {
                        if md.len() > 0 {
                            finished = Some(cand);
                            break;
                        }
                    }
                }
            }
        }
        match finished {
            Some(p) => {
                let p = p;
                let mut j = job_arc.lock().unwrap();
                j.status = "done".into();
                j.phase = "Done".into();
                j.percent = 100.0;
                j.speed_bps = 0.0;
                j.filename = p.file_name().unwrap().to_string_lossy().to_string();
                if let Ok(md) = fs::metadata(&p) {
                    j.size_bytes = md.len();
                }
                let name = j.filename.clone();
                drop(j);
                println!("[job {}] Done: {}", short_id, name);
                log_event("success", format!("Downloaded: {}", name));
            }
            None => {
                let mut j = job_arc.lock().unwrap();
                j.status = "failed".into();
                j.phase = "Failed".into();
                j.error = "The download finished, but the saved file was not found.".into();
                drop(j);
                log_event("error", "Download failed: the saved file was not found.");
            }
        }
        return;
    }

    // Retry a rejected stream once with fresh metadata. Do not repeat a
    // completed transfer if conversion failed or the disk is full.
    if source.is_some() && job_arc.lock().unwrap().percent < 90.0
        && !["No space left", "Permission denied", "Access is denied", "disk full"]
            .iter().any(|reason| detail.contains(reason))
    {
        if let Some(cached) = info_cache().lock().unwrap().get_mut(&entry.token) {
            cached.source = None;
        }
        log_event("info", "Refreshing video information and retrying the download.");
        return start_download(job_arc, entry, selector, needs_merge, mp3_kbps, base, dd);
    }
    eprintln!("[job {}] Failed (exit {}): {}", short_id, exit_code, detail.chars().take(1500).collect::<String>());
    let msg = friendly_error(&detail);
    let mut j = job_arc.lock().unwrap();
    j.status = "failed".into();
    j.phase = "Failed".into();
    j.speed_bps = 0.0;
    j.error = msg.clone();
    drop(j);
    log_event("error", format!("Download failed: {}", msg));
}

// ---------- desktop ----------

enum DesktopEvent {
    BrowserAddress {
        request_id: u32,
        result: Result<String, &'static str>,
    },
    TogglePin,
}

fn toggle_window_pin(window: &tao::window::Window) -> bool {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowPos, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, WS_EX_TOPMOST,
    };

    let hwnd = HWND(window.hwnd() as *mut _);
    unsafe {
        let is_pinned = || GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as isize != 0;
        let position = if is_pinned() { HWND_NOTOPMOST } else { HWND_TOPMOST };
        // The tray manages visibility directly. Change only the window's Z order
        // so pinning cannot reapply the window builder's hidden startup state.
        if let Err(error) = SetWindowPos(
            hwnd, position, 0, 0, 0, 0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        ) {
            log_event("error", format!("Could not change Always on top: {error}"));
        }
        is_pinned()
    }
}

#[cfg(windows)]
fn show_minimized_on_startup(window: &tao::window::Window) {
    use tao::platform::windows::WindowExtWindows;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, IsIconic, IsWindowVisible, SetWindowPlacement, ShowWindow,
        SW_SHOWMINNOACTIVE, WINDOWPLACEMENT,
    };

    let hwnd = HWND(window.hwnd() as *mut _);
    unsafe {
        if tray::hide_in_tray(hwnd) {
            sync_webview_memory(hwnd);
            log_event("info", "App started in the system tray");
            return;
        }
        log_event("error", "System tray unavailable at startup. Trying the taskbar.");

        // A launcher can override the first ShowWindow command via STARTUPINFO.
        // Set the placement directly, preserving the centered restore bounds.
        let mut placement = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut placement).is_ok() {
            placement.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
            let _ = SetWindowPlacement(hwnd, &placement);
        }
        let minimized = || IsWindowVisible(hwnd).as_bool() && IsIconic(hwnd).as_bool();
        if !minimized() {
            let _ = ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
        }
        if minimized() {
            log_event("info", "Window started minimized on the taskbar");
        } else {
            log_event("error", "Windows did not minimize the app at startup");
        }
        sync_webview_memory(hwnd);
    }
}

fn main() {
    let server = match Server::http((HOST, DEFAULT_PORT)) {
        Ok(server) => server,
        Err(error) => {
            if error.downcast_ref::<std::io::Error>()
                .is_some_and(|error| error.kind() == std::io::ErrorKind::AddrInUse)
            {
                // The first launch may still be building its window.
                for _ in 0..30 {
                    if tray::activate_existing_instance() {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            }
            use windows::core::w;
            use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
            unsafe {
                let _ = MessageBoxW(None,
                    w!("YouTube Downloader could not open its local port (3210). If the app is already starting, wait a moment and try again."),
                    w!("YouTube Downloader"), MB_OK | MB_ICONERROR);
            }
            return;
        }
    };

    // load config
    load_config();

    // ensure tools in background? Do synchronously before server? JS does in main async. We'll set flags.
    *ENGINE_READY.lock().unwrap() = ensure_engine();
    *DENO_READY.lock().unwrap() = ensure_deno();
    *FFMPEG_PATH.lock().unwrap() = find_ffmpeg();

    let dd = prepare_download_dir().unwrap_or_else(|_| get_download_dir());

    let start_minimized = *MINIMIZE_ON_STARTUP.lock().unwrap();
    log_event("info", "App started");
    log_event("info", format!("Download folder: {}", dd.display()));
    if *ENGINE_READY.lock().unwrap() {
        log_event("info", "Downloader engine: ready");
    } else {
        log_event("error", "Downloader engine: missing");
    }
    if *DENO_READY.lock().unwrap() {
        log_event("info", "YouTube helper: ready");
    } else {
        log_event("error", "YouTube helper: missing");
    }
    log_event(
        "info",
        match FFMPEG_PATH.lock().unwrap().as_ref() {
            Some(p) => format!("FFmpeg: {}", p.display()),
            None => "FFmpeg: not found".to_string(),
        },
    );
    log_event(
        "info",
        format!("Start with Windows: {}", if autostart_enabled() { "on" } else { "off" }),
    );
    log_event(
        "info",
        format!("Start minimized: {}", if start_minimized { "on" } else { "off" }),
    );
    println!("YouTube Downloader");
    println!("App address: http://{}:{}", HOST, DEFAULT_PORT);
    println!("Save folder: {}", dd.display());
    println!("Downloader engine: {}", if *ENGINE_READY.lock().unwrap() { "ready" } else { "missing" });
    println!("YouTube helper: {}", if *DENO_READY.lock().unwrap() { "ready" } else { "missing" });
    println!("FFmpeg: {}", FFMPEG_PATH.lock().unwrap().as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "not found".into()));

    // start HTTP server thread
    // Keep network-bound checks off the request loop so the UI, watch
    // heartbeats and progress reports stay responsive during extraction.
    let (checks, rx) = mpsc::sync_channel::<tiny_http::Request>(8);
    let rx = Arc::new(Mutex::new(rx));
    for _ in 0..2 {
        let rx = Arc::clone(&rx);
        thread::spawn(move || loop {
            let request = rx.lock().unwrap().recv();
            match request {
                Ok(req) => handle_request(req),
                Err(_) => break,
            }
        });
    }
    thread::spawn(move || {
        for req in server.incoming_requests() {
            if req.method() == &Method::Post && matches!(req.url().split('?').next(),
                Some("/api/info" | "/api/playlist" | "/api/subtitles" | "/api/recycle")) {
                if let Err(mpsc::TrySendError::Full(req)) = checks.try_send(req) {
                    CORS_ORIGIN.with(|c| *c.borrow_mut() = extension_origin(&req));
                    let msg = serde_json::json!({"error": "Too many video checks. Try again shortly."});
                    let _ = req.respond(json_resp(&msg, 503));
                }
            } else {
                handle_request(req);
            }
        }
    });

    // icon
    let icon_bytes = include_bytes!("../app.ico");
    let icon = load_icon(icon_bytes);

    // event loop + window
    let event_loop = EventLoopBuilder::<DesktopEvent>::with_user_event().build();
    let desktop_events = event_loop.create_proxy();
    let lookup_running = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let window = WindowBuilder::new()
        .with_title("YouTube Downloader")
        .with_inner_size(tao::dpi::LogicalSize::new(920.0, 560.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(640.0, 420.0))
        .with_taskbar_icon(icon.clone())
        .with_window_icon(icon)
        .with_visible(!start_minimized)
        .with_focused(!start_minimized)
        .build(&event_loop)
        .expect("window");

    // webview
    let webview = WebViewBuilder::new()
        .with_focused(!start_minimized)
        .with_additional_browser_args(
            "--autoplay-policy=no-user-gesture-required \
             --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,msEdgeAutofill,msEdgeSidebar,msEdgeExtensions,msEdgeCollections,msEdgeShopping,msEdgeSync,msEdgeTranslate,msEdgeReadAloud,msEdgeWebCapture,msEdgeFavoritesBar,msEdgeFeedback,msEdgeTabPreloading,msEdgeVerticalTabs,msEdgeWorkspaces,msEdgeDiscover,msEdgeCopilot \
             --disable-background-networking --disable-component-update --disable-default-apps --disable-sync --disable-breakpad --no-first-run \
             --disable-gpu \
             --renderer-process-limit=1 --disk-cache-size=10485760 --media-cache-size=10485760 \
             --js-flags=--max-old-space-size=64",
        )
        .with_url("http://127.0.0.1:3210/")
        .with_ipc_handler(move |request| {
            use std::sync::atomic::Ordering;

            if request.uri().scheme_str() != Some("http")
                || request.uri().authority().map(|authority| authority.as_str()) != Some("127.0.0.1:3210")
                || request.uri().path() != "/"
            {
                return;
            }
            if request.body() == "toggle-pin" {
                let _ = desktop_events.send_event(DesktopEvent::TogglePin);
                return;
            }
            let Some(request_id) = request.body().strip_prefix("browser-address:")
                .and_then(|id| id.parse::<u32>().ok()) else {
                return;
            };
            if lookup_running.swap(true, Ordering::AcqRel) {
                let _ = desktop_events.send_event(DesktopEvent::BrowserAddress {
                    request_id,
                    result: Err("Windows is still reading the browser address bar. Try again shortly."),
                });
                return;
            }
            let running = Arc::clone(&lookup_running);
            let events = desktop_events.clone();
            thread::spawn(move || {
                let result = browser_address::youtube_url();
                running.store(false, Ordering::Release);
                let _ = events.send_event(DesktopEvent::BrowserAddress { request_id, result });
            });
        })
        .build(&window)
        .expect("webview");

    #[cfg(windows)]
    {
        use windows::core::Interface;
        if let Ok(core) = unsafe { webview.controller().CoreWebView2() } {
            if let Ok(memory) = core.cast::<
                webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_19,
            >() {
                WEBVIEW_MEMORY.with(|cell| *cell.borrow_mut() = Some(memory));
            }
        }
    }

    // center window
    if let Some(monitor) = window.current_monitor() {
        let size = window.outer_size();
        let ms = monitor.size();
        let pos = tao::dpi::PhysicalPosition::new(
            (ms.width as i32 - size.width as i32) / 2,
            (ms.height as i32 - size.height as i32) / 2,
        );
        window.set_outer_position(pos);
    }

    // Handle tray messages and lock the window aspect ratio on WM_SIZING.
    #[cfg(windows)]
    {
        use tao::platform::windows::WindowExtWindows;
        use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            CallWindowProcW, SetWindowLongPtrW, GWLP_WNDPROC, WNDPROC,
        };
        let hwnd = window.hwnd();
        static mut OLD_PROC: Option<WNDPROC> = None;
        unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
            if tray::handle_message(hwnd, msg, wparam, lparam) {
                sync_webview_memory(hwnd);
                return LRESULT(0);
            }
            const WM_SIZING: u32 = 0x0214;
            const WM_SIZE: u32 = 0x0005;
            const WM_SHOWWINDOW: u32 = 0x0018;
            if msg == WM_SIZE || msg == WM_SHOWWINDOW {
                sync_webview_memory(hwnd);
            }
            const RATIO: f64 = 920.0 / 560.0;
            if msg == WM_SIZING {
                let rc = lparam.0 as *mut windows::Win32::Foundation::RECT;
                if !rc.is_null() {
                    let r = &mut *rc;
                    let width = (r.right - r.left) as f64;
                    let height = (width / RATIO).round() as i32;
                    r.bottom = r.top + height;
                    return LRESULT(1);
                }
            }
            if let Some(old) = OLD_PROC {
                return CallWindowProcW(old, hwnd, msg, wparam, lparam);
            }
            LRESULT(0)
        }
        unsafe {
            let old = SetWindowLongPtrW(HWND(hwnd as *mut _), GWLP_WNDPROC, wnd_proc as *const () as usize as isize);
            if old != 0 {
                OLD_PROC = Some(std::mem::transmute(old));
                if let Err(error) = tray::mark_instance(HWND(hwnd as *mut _)) {
                    log_event("error", format!("Could not register the app window for reopening: {error}"));
                }
            }
        }
    }

    // Run once after the initial window and WebView events have drained.
    let mut minimize_pending = start_minimized;
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(DesktopEvent::BrowserAddress { request_id, result }) => {
                let detail = match result {
                    Ok(url) => serde_json::json!({"id": request_id, "url": url}),
                    Err(error) => serde_json::json!({"id": request_id, "error": error}),
                };
                let _ = webview.evaluate_script(&format!(
                    "window.dispatchEvent(new CustomEvent('browser-address-result', {{detail: {detail}}}));"
                ));
            }
            Event::UserEvent(DesktopEvent::TogglePin) => {
                let pinned = toggle_window_pin(&window);
                let _ = webview.evaluate_script(&format!(
                    "window.dispatchEvent(new CustomEvent('window-pin-changed', {{detail: {pinned}}}));"
                ));
            }
            #[cfg(windows)]
            Event::MainEventsCleared if minimize_pending => {
                minimize_pending = false;
                show_minimized_on_startup(&window);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn load_icon(bytes: &[u8]) -> Option<Icon> {
    let reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let img = reader.decode().ok()?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Icon::from_rgba(rgba.into_raw(), w, h).ok()
}
