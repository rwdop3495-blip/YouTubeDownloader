# Privacy

YouTube Downloader runs on Windows. The desktop interface and browser extensions
communicate over HTTP on the same computer at 127.0.0.1, port 3210. The app does
not require a project account or include a developer analytics service.

## Browser and network activity

- When the Download tab is visible, the desktop app periodically uses Windows UI
  Automation to read address fields in supported browsers and look for YouTube
  links. It can read an address before determining whether it is a YouTube link.
  You can also paste a link or request detection manually.
- Optional extensions report YouTube video URLs to the local app and send the
  format you choose. See the [Firefox notes](docs/firefox/PRIVACY.md).
- Previewing a detected video can fetch a thumbnail before you click Download.
  Video details, subtitles, playlists and media come from YouTube and its content
  servers. These requests expose your IP address and the requested content to
  the service. See [Google's privacy policy](https://policies.google.com/privacy).
- Setup contacts GitHub for media tools and Microsoft if WebView2 is missing.
  On startup, missing yt-dlp or Deno executables can trigger downloads from
  GitHub. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)
  and [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement).

## Stored information and controls

Settings include your chosen folder and startup preferences. They live in
%USERPROFILE%\.youtube-downloader\config.json or data\config.json in portable mode.
WebView2 stores interface preferences and unfinished queue information locally.
Extensions use browser storage for queue records, which may include URLs,
titles, progress and filenames. The activity log is held in memory until exit.

Clear finished entries in Queue and remove pending items you no longer want.
Uninstalling an extension clears its local extension data. Saved files remain
on disk until you remove them. Files moved to the Recycle Bin can remain
recoverable until emptied. Quit from the system tray to stop background work.
