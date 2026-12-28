# Third-party software

The source tree includes no bundled media executables. A license for the
project's original code does not replace the licenses of its dependencies.

- [yt-dlp](https://github.com/yt-dlp/yt-dlp#license) uses the Unlicense for its
  original source. Its Windows executable incorporates separately licensed
  software. Check the license information for the exact executable.
- [Deno](https://github.com/denoland/deno) uses the MIT license for its original
  code. Retain the applicable notices for the runtime and its dependencies.
- [FFmpeg and FFprobe](https://ffmpeg.org/legal.html) licensing depends on build
  options. The Windows [Gyan builds](https://www.gyan.dev/ffmpeg/builds/) used
  by this project include GPL components. When redistributing, provide the
  applicable licenses and access to complete corresponding source for the
  exact build, including required build scripts and dependency sources.
- [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) is a
  Microsoft runtime installed separately under Microsoft's terms.
- Cargo.lock records Rust dependency versions. Review the license files of
  dependencies linked into each distributed executable and ship required notices.
