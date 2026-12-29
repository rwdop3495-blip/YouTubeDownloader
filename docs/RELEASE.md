# Windows release checklist

The manual **Verify Windows release** workflow checks an unsigned x64 app on
the main branch. It does not publish binaries or request signatures. Record the
commit and workflow run URL. A local build is not evidence of a hosted build.

Before applying, gather a public Windows release URL and verifiable evidence of
adoption. Link the **Code signing policy** and privacy policy in release notes.
Do not claim SignPath sponsorship before approval. If approved, use the
attribution in the [Foundation terms](https://signpath.org/terms) on both the
homepage and release page. Configure the approved build integration to enforce
the product name, version, origin and manual approval on each signing request.

1. Confirm rights to the code, icon and artwork. Confirm the project license
   and review [third-party notices](../THIRD-PARTY.md). Keep private keys and
   signing credentials outside the checkout.
2. Review changes from a clean checkout. Enable MFA for maintainers and signing
   approvers. Match the release version in Cargo.toml and the Inno Setup script.
3. On Windows x64 run `cargo build --release --locked` and
   `bun tests/extension-regressions.test.js`. Check app metadata, startup,
   privacy disclosures, output folders and uninstall behavior on a clean PC.
4. Review all external download URLs, versions and hashes. The installer pins
   tool downloads, while the desktop fallback for missing yt-dlp or Deno uses
   latest releases with size checks. Verify upstream integrity before shipping.
5. Compile scripts/YouTubeDownloader.iss using Inno Setup 7. Test setup with
   and without WebView2. Keep the README checkbox optional.
6. Publish only reviewed files from the release commit. Do not reuse an older
   portable ZIP without matching the tools, notices and corresponding sources
   to its actual contents. Provide SHA-256 checksums alongside downloadable files.
7. For signing eligibility, review [SignPath Foundation terms](https://signpath.org/terms).
   A public release and approval are required. Once approved, document actual
   signing roles and attribution, build from reviewed source in the approved
   workflow, sign the app before packaging, then sign the installer. Verify both
   signatures before release. Never sign third-party executables as your own.
