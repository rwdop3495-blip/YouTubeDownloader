YOUTUBE DOWNLOADER
========================================================================
Windows 10 and 11  |  64-bit

Save YouTube videos and Shorts as MP4 video or MP3 audio. You can also
queue a playlist, save subtitles, or join clips from the same video.

Only download content you own or have permission to save. Follow
YouTube's terms and applicable copyright laws.


=== GET STARTED ========================================================

Installer
  Run YouTube-Downloader-Setup-Windows-x64.exe and follow the prompts.
  Setup downloads the media tools and installs WebView2 if needed.
  Open YouTube Downloader from the Start menu.

Portable ZIP
  Extract the entire ZIP to a folder you can write to. Keep the tools
  folder and portable.flag beside YouTubeDownloader.exe. Run the EXE.
  The portable version requires Microsoft Edge WebView2 on your PC.

Both versions need an internet connection. Older releases may have
different features or use a different download folder.


=== SAVE YOUR FIRST VIDEO ==============================================

Hover over an icon to see its name. The four tabs from left to right
are Download, Queue, Files, and Log.

1. Copy a YouTube link and open the Download tab.
2. Click Paste, then Check video.
3. Choose MP4 for video or MP3 for audio.
4. Pick a quality and click the download arrow beside MP4 or MP3.
5. Follow progress in Queue. When finished, click the folder icon.

Already watching the video? Click Fetch from YouTube instead of
pasting a link. The app can detect the active video in supported
browsers while the Download tab is visible.


=== CHOOSE WHAT TO SAVE ================================================

MP4 video
  Choose the best available quality or pick a resolution and frame
  rate offered by the video.

MP3 audio
  Choose 128, 192, 256, or 320 kbps. Lower bitrates save space.
  Sound quality also depends on the original recording.

Subtitles
  When captions are available, click CC, choose a language,
  and select Save VTT. Captions are saved as a separate file.

Playlists
  Paste a playlist link and click Check video. Loaded videos start
  selected. Uncheck any you want to skip. For longer playlists, use
  Load more to see additional videos. Choose MP4 or MP3 and add the
  selection to the queue.


=== TRIM & JOIN  (BETA) ================================================

Save up to 12 sections of one video as a single MP4. The app requests
the selected sections and joins them in the order shown.

1. Check the video, choose MP4, and click the scissors for Trim & join.
2. Enter the start and end times for the first clip.
3. Click + Add clip for each additional section.
4. Click Apply clips, then Download MP4.

Example for a 50-second highlight video

  Clip 1     0:10 to 0:30     20 seconds
  Clip 2     2:00 to 2:30     30 seconds

Enter times in seconds, m:ss, or h:mm:ss. Use the up arrow to move
a clip earlier in the list or the X to remove it. Use full video
clears all cuts. Click the question mark for help.


=== MANAGE DOWNLOADS ===================================================

Queue
  Check speed, progress, and estimated time remaining. Pause, resume,
  or cancel downloads. Clear finished removes completed entries from
  the queue and leaves the files on disk.

  The app checks for duplicates and retries some failures automatically.
  When you reopen the app, unfinished jobs are retried. An interrupted
  download may start again from the beginning.

Files
  See files in the current download folder, check sizes and dates,
  show a file in Explorer, or move it to the Recycle Bin.

Log
  Review recent activity and errors. The log clears when the app exits.


=== FOLDERS AND SETTINGS ===============================================

New installations use the YouTube Downloader folder inside your
Windows Videos folder by default. If the app can't write there, it uses
the YouTube Downloader folder in Downloads. If a folder you chose is
unavailable, choose a different one in Settings.

  Find your files     Settings > Open folder
  Change the folder   Settings > Browse > choose a folder > Save

Changing the folder leaves earlier downloads where they are. You can
also set the app to ask where to save each download.

Use the theme button to switch between light and dark modes. The pin
button keeps the app above other windows.

In Settings, choose what happens at Windows sign-in. You can open the
app, run it in the system tray, or leave it off. Enable Close to system
tray to keep downloads running when you close the window.


=== BROWSER EXTENSIONS  (OPTIONAL) =====================================

Extensions add MP4, MP3, and Queue controls to YouTube. Keep the desktop
app running and refresh open YouTube pages after installing an extension.

Chrome and Edge
  1. Open chrome://extensions or edge://extensions in your browser.
  2. Enable Developer mode and select Load unpacked.
  3. Choose the project's extension folder containing manifest.json.
     Keep that folder on your PC.

Firefox 140 or later
  1. Open about:debugging#/runtime/this-firefox in Firefox.
  2. Click Load Temporary Add-on.
  3. Select extension-firefox\manifest.json from the project.

  Firefox removes temporary add-ons when it restarts. For permanent
  installation, use a Mozilla-signed XPI. Open Add-ons and themes,
  click the gear icon, and choose Install Add-on From File.


=== TROUBLESHOOTING ====================================================

Can't find the app?
  Check the hidden icons near the Windows clock.

The window is blank?
  Install or repair Microsoft Edge WebView2, then reopen the app.
  https://developer.microsoft.com/microsoft-edge/webview2/

The wrong video appears?
  Paste the exact video link and click Check video.

Browser buttons are missing?
  Check that the desktop app is running and the extension is enabled.
  Refresh the YouTube page.

A download failed?
  Check the Log tab before quitting. Make sure the video is accessible,
  the folder is writable, and the drive has enough free space. If using
  the portable version, check that you extracted the entire ZIP.


=== PRIVACY AND LOCAL STORAGE ==========================================

The app uses Windows accessibility features to detect YouTube links
in supported browsers. Extensions send detected YouTube URLs and
download requests to the desktop app at http://127.0.0.1:3210 on
your PC. The app contacts YouTube for video details and media.

WebView2 stores the desktop queue and theme locally. Each extension
keeps its own queue in the browser.

  Installed settings   %USERPROFILE%\.youtube-downloader\config.json
  Portable settings    data\config.json in the portable app folder


=== BUILD FROM SOURCE ==================================================

1. Install Rust with the Windows MSVC toolchain, Visual Studio Build
   Tools with Desktop development with C++, a Windows SDK, and WebView2.
2. Open PowerShell in the project folder and run

   cargo build --release --locked

3. Create target\release\tools and put yt-dlp.exe, deno.exe, ffmpeg.exe,
   and ffprobe.exe inside it.
4. Quit any running copy and launch target\release\YouTubeDownloader.exe.

The Rust app embeds the interface from the public folder. Rebuild after
editing the interface. The installer script is scripts\YouTubeDownloader.iss.
