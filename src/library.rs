use super::*;
use serde_json::{json, Value};

pub fn handle(mut req: tiny_http::Request, route: &str) {
    let header = |key: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(key))
            .map(|h| h.value.as_str())
            .unwrap_or("")
    };
    if header("Origin") != "http://127.0.0.1:3210"
        || header("Host") != "127.0.0.1:3210"
        || !header("Content-Type").starts_with("application/json")
    {
        let _ = req.respond(json_resp(&json!({"error":"Use the desktop app."}), 403));
        return;
    }
    let data: Value = serde_json::from_str(&read_body(&mut req)).unwrap_or_default();
    let result = match route {
        "/api/playlist" => playlist(&data),
        "/api/subtitles" => subtitles(&data),
        _ => recycle(&data),
    };
    let response = match result {
        Ok(data) => json_resp(&data, 200),
        Err(error) => json_resp(&json!({"error":error}), 400),
    };
    let _ = req.respond(response);
}

fn safe_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn playlist(data: &Value) -> Result<Value, String> {
    let id = data["list"]
        .as_str()
        .filter(|s| safe_id(s))
        .ok_or("Invalid playlist link.")?;
    let start = data["start"].as_u64().unwrap_or(1).clamp(1, 100000);
    let args = vec![
        "--ignore-config".into(),
        "--flat-playlist".into(),
        "--dump-single-json".into(),
        "--playlist-items".into(),
        format!("{start}:{}", start + 100),
        "--ignore-errors".into(),
        "--no-warnings".into(),
        format!("https://www.youtube.com/playlist?list={id}"),
    ];
    let (stdout, stderr, code, timeout) = run_ytdlp_full(&args, 90000);
    if timeout {
        return Err("Playlist request timed out. Try again.".into());
    }
    let info: Value = serde_json::from_str(&stdout).map_err(|_| friendly_error(&stderr))?;
    let entries = info["entries"]
        .as_array()
        .ok_or("This playlist is unavailable.")?;
    let videos: Vec<_> = entries
        .iter()
        .take(100)
        .filter_map(|v| {
            let id = v["id"].as_str().filter(|s| safe_id(s) && s.len() == 11)?;
            if matches!(
                v["availability"].as_str(),
                Some("private" | "premium_only" | "subscriber_only")
            ) {
                return None;
            }
            Some(
                json!({"url":format!("https://www.youtube.com/watch?v={id}"),
            "title":v["title"].as_str().unwrap_or("Untitled video"),
            "thumbnail":format!("https://i.ytimg.com/vi/{id}/mqdefault.jpg")}),
            )
        })
        .collect();
    if videos.is_empty() && code != 0 {
        return Err(friendly_error(&stderr));
    }
    Ok(json!({"title":info["title"],"videos":videos,"more":entries.len()>100}))
}

pub fn captions(info: &Value) -> Vec<String> {
    let mut result = Vec::new();
    for key in ["subtitles", "automatic_captions"] {
        if let Some(tracks) = info[key].as_object() {
            for (code, formats) in tracks {
                if code != "live_chat"
                    && safe_id(code)
                    && !result.contains(code)
                    && formats.as_array().is_some_and(|a| {
                        a.iter().any(|v| v["ext"] == "vtt" && v["url"].is_string())
                    })
                {
                    result.push(code.clone());
                }
            }
        }
    }
    result
}

fn subtitles(data: &Value) -> Result<Value, String> {
    let id = data["jobId"].as_str().unwrap_or_default();
    let lang = data["lang"].as_str().unwrap_or_default();
    let job = jobs_map()
        .lock()
        .unwrap()
        .get(id)
        .cloned()
        .ok_or("Download no longer available.")?;
    let (url, base) = {
        let j = job.lock().unwrap();
        if !j.captions.iter().any(|s| s == lang) {
            return Err("No subtitles in this language.".into());
        }
        (j.video_url.clone(), PathBuf::from(&j.folder).join(&j.base))
    };
    let path = PathBuf::from(format!("{}.{lang}.vtt", base.display()));
    let mut args = info_args(&url);
    args.retain(|s| s != "--dump-single-json");
    args.splice(
        0..0,
        [
            "--ignore-config".into(),
            "--write-subs".into(),
            "--write-auto-subs".into(),
            "--sub-langs".into(),
            format!("^{lang}$"),
            "--sub-format".into(),
            "vtt".into(),
            "--no-overwrites".into(),
            "-o".into(),
            format!("{}.%(ext)s", base.to_string_lossy().replace('%', "%%")),
        ],
    );
    let (_, err, _, _) = run_ytdlp_full(&args, 90000);
    if !path.metadata().is_ok_and(|m| m.len() > 0) {
        return Err(if err.is_empty() {
            "Could not save these subtitles.".into()
        } else {
            friendly_error(&err)
        });
    }
    Ok(json!({"name":path.file_name().unwrap().to_string_lossy()}))
}

pub fn media_file(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    matches!(
        ext.as_str(),
        "mp4" | "mp3" | "mkv" | "webm" | "mov" | "m4a" | "vtt" | "srt"
    ) && path
        .symlink_metadata()
        .is_ok_and(|m| m.file_type().is_file())
}

pub fn existing(dir: &Path, id: &str, tag: &str, mp3: bool) -> Option<String> {
    let suffix = format!("[{id}] ({tag})");
    let ext = if mp3 { "mp3" } else { "mp4" };
    fs::read_dir(dir).ok()?.flatten().find_map(|entry| {
        let path = entry.path();
        let stem = path.file_stem()?.to_str()?;
        let tail = stem.split_once(&suffix)?.1;
        if !tail.is_empty()
            && !tail
                .strip_prefix(" (")
                .and_then(|s| s.strip_suffix(')'))
                .is_some_and(|s| s.parse::<u32>().is_ok())
        {
            return None;
        }
        (path.extension()?.to_str()? == ext && media_file(&path) && path.metadata().ok()?.len() > 0)
            .then(|| entry.file_name().to_string_lossy().into_owned())
    })
}

fn recycle(data: &Value) -> Result<Value, String> {
    let dir = get_download_dir();
    let name = data["name"].as_str().ok_or("Select a file.")?;
    if data["folder"] != dir.to_string_lossy().as_ref()
        || name.contains(['/', '\\', ':', '\0'])
        || name.trim() != name
        || name.ends_with('.')
        || Path::new(name).file_name() != Some(name.as_ref())
    {
        return Err("The folder changed. Refresh Files.".into());
    }
    let path = dir.join(name);
    if !media_file(&path) {
        return Err("Select a downloaded media file.".into());
    }
    let md = path.metadata().map_err(|_| "File unavailable.")?;
    let modified = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|t| t.as_millis() as u64);
    if Some(md.len()) != data["sizeBytes"].as_u64() || modified != data["modifiedMs"].as_u64() {
        return Err("The file changed. Refresh Files.".into());
    }
    for job in jobs_map().lock().unwrap().values() {
        let j = job.lock().unwrap();
        if !matches!(j.status.as_str(), "done" | "failed" | "cancelled")
            && name.starts_with(&j.base)
        {
            return Err("Wait for this download to finish.".into());
        }
    }
    use windows::Win32::{System::Com::*, UI::Shell::*};
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "Windows cannot open the Recycle Bin.")?;
        let result = (|| -> windows::core::Result<bool> {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER)?;
            op.SetOperationFlags(
                FOFX_RECYCLEONDELETE
                    | FOF_ALLOWUNDO
                    | FOF_SILENT
                    | FOF_NOERRORUI
                    | FOF_NOCONFIRMATION,
            )?;
            let item: IShellItem =
                SHCreateItemFromParsingName(&windows::core::HSTRING::from(path.as_os_str()), None)?;
            op.DeleteItem(&item, None)?;
            op.PerformOperations()?;
            Ok(!op.GetAnyOperationsAborted()?.as_bool())
        })();
        CoUninitialize();
        if result != Ok(true) || path.exists() {
            return Err("Windows could not move the file to the Recycle Bin.".into());
        }
    }
    Ok(json!({"ok":true}))
}

pub fn valid_clips(clips: &[[f64; 2]], duration: f64) -> bool {
    clips.len() <= 12
        && clips
            .iter()
            .all(|[a, b]| *a >= 0. && *b - *a >= 0.1 && *b <= duration)
}

pub fn clip_tag(tag: String, clips: &[[f64; 2]]) -> String {
    if clips.is_empty() {
        return tag;
    }
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    for t in clips.iter().flatten() {
        t.to_bits().hash(&mut hash);
    }
    format!("{tag}-cut-{:08x}", hash.finish() as u32)
}

fn concat_command(ffmpeg: &Path, inputs: &[PathBuf], output: &Path) -> Command {
    let mut cmd = Command::new(ffmpeg);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .args(["-nostdin", "-v", "error", "-n"]);
    let mut streams = String::new();
    for (i, input) in inputs.iter().enumerate() {
        cmd.arg("-i").arg(input);
        streams.push_str(&format!("[{i}:v:0][{i}:a:0]"));
    }
    cmd.args([
        "-filter_complex",
        &format!("{streams}concat=n={}:v=1:a=1[v][a]", inputs.len()),
        "-map",
        "[v]",
        "-map",
        "[a]",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "18",
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-movflags",
        "+faststart",
    ])
    .arg(output);
    cmd
}

// Join already-downloaded clip files, in order, into one new MP4 in the
// download folder. `output_name` is the file name inside that folder.
pub fn join_clip_files(
    job: &Arc<Mutex<Job>>,
    inputs: &[PathBuf],
    output_name: &str,
) -> Result<PathBuf, String> {
    let ffmpeg = FFMPEG_PATH
        .lock()
        .unwrap()
        .clone()
        .ok_or("FFmpeg is required to export clips.")?;
    let first = inputs.first().ok_or("No clips were downloaded.")?;
    let tmp = first.with_file_name("export.mp4");
    let mut j = job.lock().unwrap();
    let output = PathBuf::from(&j.folder).join(output_name);
    let mut child = concat_command(&ffmpeg, inputs, &tmp)
        .spawn()
        .map_err(|_| "Could not launch FFmpeg.")?;
    j.process = download_process::DownloadProcess::attach(&child)
        .ok()
        .or_else(|| download_process::DownloadProcess::root_only(&child).ok());
    j.status = "running".into();
    j.phase = "Joining clips".into();
    j.speed_bps = 0.;
    j.percent = 99.99;
    drop(j);
    let ok = child.wait().is_ok_and(|s| s.success());
    let mut j = job.lock().unwrap();
    j.process = None;
    if !ok || j.status == "cancelling" || output.exists() || fs::rename(&tmp, &output).is_err() {
        let _ = fs::remove_file(tmp);
        return Err(
            "Could not export the selected clips. Check the time ranges and free space.".into(),
        );
    }
    j.status = "finishing".into();
    Ok(output)
}
