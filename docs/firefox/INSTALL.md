Run the build command below to create a submission ZIP in dist/firefox/.
The ZIP is a submission package. Permanent installation needs the signed XPI
that Mozilla returns.

1. Sign in to the Mozilla Add-ons Developer Hub at https://addons.mozilla.org/developers/.
2. Submit a new add-on and choose “On your own” for distribution. This keeps it unlisted.
3. Upload the generated ZIP from dist/firefox/.
4. The extension uses ordinary JavaScript, CSS and PNG icons. It has no build or
   minification step. Its source is included in the ZIP.
5. Explain that the extension needs the companion YouTube Downloader desktop app
   on the same computer at http://127.0.0.1:3210. The privacy explanation is in
   PRIVACY.md in this folder.
6. Download the signed XPI after Mozilla completes validation or review.
7. Let any queued downloads finish. Remove the old temporary development copy
   in about:debugging if it is still loaded, to avoid duplicate buttons.
8. In Firefox, open about:addons, open the gear menu, choose “Install Add-on From
   File”, and select the signed XPI. Accept the permissions and refresh YouTube.

The signed extension stays installed after Firefox restarts. Keep the desktop
app open for downloads. Firefox treats this package as a separate add-on from
the original temporary copy, so the old queue does not transfer. Keep the new
ID {d6bfa599-34db-42f5-96e2-2c63d29fd6df} for all future updates.

This release supports Firefox for desktop 140 or later. It declares YouTube
video URLs sent to the companion app using Firefox's built-in data consent.
It sends no analytics. No automatic update server is configured. Later versions
must be signed again and installed from their signed XPI.

Mozilla's validator also checks Android and reports a warning about data consent
in Android versions 140 and 141. This package is for Firefox on the Windows PC
running the companion desktop app. Android is outside this package's intended use.

To rebuild the package, run this command in the project folder.

```powershell
bun run scripts/package-firefox.mjs
```

For automated unlisted signing, create a private .env file outside the project
containing WEB_EXT_API_KEY and WEB_EXT_API_SECRET from
https://addons.mozilla.org/developers/addon/api/key/.
Do not paste those credentials into chat or put them in the extension folder.
Then run the following command with that file's actual path.

```powershell
bun run scripts/package-firefox.mjs --sign --credentials-file "C:\path\to\mozilla-signing.env"
```

Signing uploads the extension source to Mozilla and requires agreement to
Mozilla's add-on submission terms. The script uses the unlisted distribution
channel. It does not publish a public store listing.

Mozilla's signing requirements are documented at
https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/.
