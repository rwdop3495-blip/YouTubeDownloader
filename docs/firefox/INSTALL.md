# Firefox on Windows

## Install the add-on

1. [Download the Windows installer](https://github.com/rwdop3495-blip/YouTubeDownloader/releases/latest) and run **YouTube-Downloader-Setup-Windows-x64.exe**.
2. Open **YouTube Downloader** on the same PC. You can leave it running in the system tray.
3. Open [mighty YT Downloader on Mozilla Add-ons](https://addons.mozilla.org/en-US/firefox/addon/mighty-yt-downloader/), click **Add to Firefox**, and confirm the permissions.
4. Refresh any open YouTube tabs. Use **MP4**, **MP3**, or **Queue** on the video page.

Firefox normally updates the add-on automatically. The Windows app handles downloads and must be running.

If you previously loaded a temporary copy, let its downloads finish and remove it from `about:debugging` before installing the listed version. This avoids duplicate buttons.

The add-on sends YouTube links to the desktop app on the same PC at `http://127.0.0.1:3210`. See the [privacy notes](PRIVACY.md).

## Test a development copy

In Firefox 140 or later, open `about:debugging#/runtime/this-firefox`, choose **Load Temporary Add-on**, and select [manifest.json](../../extension-firefox/manifest.json). Firefox removes the temporary copy when it restarts.

## Publish an update

1. Increase the version in the manifest. Keep the existing add-on ID `{d6bfa599-34db-42f5-96e2-2c63d29fd6df}`.
2. Run `bun run scripts/package-firefox.mjs` from the project root to validate the extension and build a submission ZIP in `dist/firefox/`.
3. Upload the ZIP as a new version of [mighty YT Downloader in the Developer Hub](https://addons.mozilla.org/en-US/developers/addon/mighty-yt-downloader/versions). Keep the distribution listed. The script's `--sign` option is for unlisted builds only.
4. Include release notes and explain how reviewers can install and run the companion app. The ZIP includes the JavaScript, CSS, and icons directly.

Mozilla's validator may warn about data consent on Firefox for Android 140 and 141. This extension requires the Windows desktop app on the same device.
