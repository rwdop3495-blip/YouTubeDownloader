<p align="center">
  <img src="logo/V-teal.png" width="84" alt="">
</p>

# YouTube Downloader

Save YouTube videos and Shorts as **MP4 video** or **MP3 audio** on Windows. You can queue a playlist, save subtitles, or combine your favorite moments from one video into a single MP4.

## Download directly from YouTube in Firefox

[![Add to Firefox](https://img.shields.io/badge/Add_to_Firefox-512BD4?style=for-the-badge&logo=firefoxbrowser&logoColor=white)](https://addons.mozilla.org/en-US/firefox/addon/mighty-yt-downloader/) [![Download for Windows](https://img.shields.io/badge/Download_for_Windows-224141?style=for-the-badge)](https://github.com/rwdop3495-blip/YouTubeDownloader/releases/latest)

**[mighty YT Downloader](https://addons.mozilla.org/en-US/firefox/addon/mighty-yt-downloader/)** adds three controls to YouTube. Choose **MP4** to save the video, **MP3** to save just the audio, or **Queue** to track progress without leaving the page.

> [!TIP]
> Open **YouTube Downloader** on the same Windows PC, add the extension to Firefox, then refresh YouTube. The app can stay in the system tray.

The desktop app also works on its own. [See Chrome and Edge setup](#browser-extensions).

[Get started](#get-started) · [Features](#features) · [Trim and join](#trim-and-join) · [Browser extensions](#browser-extensions) · [Troubleshooting](#troubleshooting) · [Build from source](#build-from-source)

> Download only content you own or have permission to save. Follow YouTube’s terms and applicable copyright laws.

[Privacy](PRIVACY.md) · [Third-party software](THIRD-PARTY.md) · [Code signing policy](#code-signing-policy)

## Get started

You’ll need **Windows 10 or 11 (64-bit)**, an internet connection, and enough free space for your downloads.

| Choose a version | How to run it |
| --- | --- |
| Windows installer | Run setup and follow the prompts. Setup downloads the media tools and installs Microsoft Edge WebView2 if needed. Open **YouTube Downloader** from the Start menu. |
| Portable ZIP | Extract `YouTubeDownloader.exe` to a writable folder. The ZIP contains only the app. Use the installer for automatic media tool setup. [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) must be installed on the PC. |

This repository contains source code. For a local build, follow [Build from source](#build-from-source). Check **Settings → Open folder** to see where your copy saves files.

### Save your first video

1. Copy a YouTube link and open the **Download** tab.
2. Click **Paste**, then **Check video**. If the video is already open in your browser, try **Fetch from YouTube** instead.
3. Choose **MP4** and a video quality, or **MP3** and an audio bitrate.
4. Click the download arrow beside **MP4** or **MP3**. Follow progress in **Queue**.
5. When the download finishes, click **Open folder** to find the file.

New configurations default to **Videos → YouTube Downloader** in your Windows account. If that folder is unavailable, the app tries **Downloads → YouTube Downloader**. To change it, open **Settings → Browse**, choose a folder, and click **Save**. You can also have the app ask where to save each time. Changing folders leaves existing files in place.

## Features

| Tab | What you can do |
| --- | --- |
| **Download** | Paste a link, fetch a video from your browser, select a format, trim clips, or save subtitles. |
| **Queue** | Track progress, speed, and estimated time remaining. Pause, resume, or cancel downloads. Clear finished entries without deleting the files. |
| **Files** | Browse saved files in the current download folder, check sizes and dates, reveal a file in Explorer, or move it to the Recycle Bin after confirmation. |
| **Log** | Review recent activity and errors. The log clears when the app exits. |

### Video, audio, and subtitles

- **MP4** lets you choose from the resolutions and frame rates available for the video, or use the best available option.
- **MP3** offers 128, 192, 256, and 320 kbps. Higher bitrates produce larger files. The original audio limits the quality you can get.
- The **CC** button appears when captions are available. Choose a language and click **Save VTT** to save a separate subtitle file.

### Playlists and the queue

Paste a playlist link and click **Check video**. The loaded videos start selected. Uncheck any you want to skip, or use **Select all** to change the whole selection. For long playlists, click **Load more** before you finish choosing. Pick MP4 or MP3 and add the selection to the queue.

The app checks for duplicates and can show **Already saved** when it finds a matching file. It retries some failed requests automatically. Unfinished queue entries are saved locally and retried when you reopen the app. An interrupted download may restart from the beginning.

## Trim and join

**Beta · MP4 only** — Choose up to 12 time ranges from one video. The app requests those sections and joins them in the order shown.

For example, to save a 20-second introduction followed by a 30-second demonstration, check the video, select **MP4**, and click the scissors for **Trim & join**.

| Clip | Start | End | Length |
| --- | --- | --- | --- |
| Introduction | `0:10` | `0:30` | 20 seconds |
| Demonstration | `2:00` | `2:30` | 30 seconds |

Edit the first row, then click **+ Add clip** for the second. Choose **Apply clips → Download MP4** to save both sections as one roughly 50-second file.

You can enter seconds, `m:ss`, or `h:mm:ss`. Use **↑** to move a clip up, **×** to remove it, or **Use full video** to clear all cuts. Click **?** for help inside the editor.

## Browser extensions

The desktop app can detect the active YouTube video in supported browsers without an extension. Keep the **Download** tab visible for automatic checks, or click **Fetch from YouTube**. You can always paste the link manually.

Install an extension if you want **MP4**, **MP3**, and **Queue** controls on YouTube itself. Keep the desktop app running, either on screen or in the system tray. Refresh any open YouTube pages after installation.

### Chrome and Edge

1. Open `chrome://extensions` in Chrome or `edge://extensions` in Edge.
2. Enable **Developer mode** and click **Load unpacked**.
3. Select the [extension folder](extension/) containing `manifest.json`. Keep that folder on your PC.

### Firefox 140 or later

1. [Download the Windows installer](https://github.com/rwdop3495-blip/YouTubeDownloader/releases/latest) and run **YouTube-Downloader-Setup-Windows-x64.exe**.
2. Open **YouTube Downloader** on the same PC. You can leave it running in the system tray.
3. Open [mighty YT Downloader on Mozilla Add-ons](https://addons.mozilla.org/en-US/firefox/addon/mighty-yt-downloader/), click **Add to Firefox**, and confirm the permissions.
4. Refresh any open YouTube tabs. Use **MP4**, **MP3**, or **Queue** on the video page.

Firefox normally updates the add-on automatically. The Windows app handles downloads and must be running.

See the [Firefox guide](docs/firefox/INSTALL.md) for development and packaging instructions.

## Settings and background downloads

- Switch between light and dark themes, or use the pin button to keep the window on top.
- Under **At Windows sign-in**, choose **Don’t start**, **Open app**, or **Run in tray**.
- Enable **Close to system tray** to keep downloads running when you close the window. To reopen it, look for the app icon near the Windows clock, including under the hidden icons arrow.

## Privacy and local storage

Browser detection uses Windows accessibility features to look for YouTube links in supported browser windows. The extensions send detected YouTube URLs and download requests to the desktop app on the same PC at `http://127.0.0.1:3210`. The app contacts YouTube for video information and media.

The desktop queue and theme are stored locally in WebView2. Each extension keeps its own queue in browser storage. The desktop Queue shows active extension downloads. Compatible extensions also share waiting items with the app on the same PC. See the [Firefox privacy notes](docs/firefox/PRIVACY.md) for details.

| Configuration | Settings file |
| --- | --- |
| Installed app | `%USERPROFILE%\.youtube-downloader\config.json` |
| Portable app | `data\config.json` beside the executable |

## Troubleshooting

| Problem | What to try |
| --- | --- |
| The app seems to be missing after launch | Check the system tray near the clock. **Run in tray** starts the app in the background. |
| The window is blank or won’t open | Install or repair the [Microsoft Edge WebView2 Evergreen Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), then reopen the app. |
| The wrong video appears | Select the video in your browser and click **Fetch from YouTube**, or paste its exact link. |
| Extension buttons are missing or disconnected | Confirm the desktop app is running, check that the extension is enabled, and refresh the YouTube page. |
| A download or conversion fails | Read **Log** before quitting. Check that the video is accessible, the folder is writable, and the drive has space. For portable copies, verify that you extracted the entire ZIP. |
| A file is missing from **Files** | Check **Settings → Open folder**. If you changed folders, look in the previous location too. For deleted files, check the Windows Recycle Bin. |

## Build from source

The Windows desktop app uses Rust, Tao, and Wry with Microsoft Edge WebView2. The HTML, CSS, and JavaScript in [public](public/) are embedded at compile time. Rebuild after editing the interface.

1. Install [Rust](https://rustup.rs/) with the Windows MSVC toolchain, Visual Studio Build Tools with **Desktop development with C++** and a Windows SDK, and WebView2.
2. From the project root in PowerShell, build the release executable.

   ```powershell
   cargo build --release --locked
   ```

3. Create `target\release\tools\` and place the Windows executables for [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases), [Deno](https://github.com/denoland/deno/releases), and [FFmpeg](https://ffmpeg.org/download.html) there. The expected filenames are `yt-dlp.exe`, `deno.exe`, `ffmpeg.exe`, and `ffprobe.exe`.
4. Quit any running copy of the app, then run `.\target\release\YouTubeDownloader.exe`.

The [desktop source](src/) handles downloads and Windows integration. The [Inno Setup script](scripts/YouTubeDownloader.iss) builds the installer. The browser extensions live in [extension](extension/) and [extension-firefox](extension-firefox/).

## License

The original project code is available under the [MIT License](LICENSE).
[Third-party tools and dependencies](THIRD-PARTY.md) retain their own licenses.

## Code signing policy

The Windows builds are currently unsigned. No signing service has approved this project.
The repository owner [@rwdop3495-blip](https://github.com/rwdop3495-blip)
maintains the code, reviews contributions and approves releases. Signing requires
manual approval for each release. Only the project's own application and installer
are candidates for signing. Third-party tools retain their own publisher identities.

See the [privacy policy](PRIVACY.md), [Windows build workflow](.github/workflows/windows.yml)
and [release checklist](docs/RELEASE.md).

## Contributing

Open an issue describing the Windows version, app version, and steps to reproduce.
Remove video URLs, usernames and personal folder paths from screenshots and logs.
Keep pull requests focused. For extension changes, run
`bun tests/extension-regressions.test.js` from the repository root.
