fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=build.rs");
    // embed icon resource and full version info on Windows
    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("app.ico")
            .set("FileDescription", "YouTube video and audio downloader")
            .set("ProductName", "YouTube Downloader")
            .set("ProductVersion", "1.0.1")
            .set("OriginalFilename", "YouTubeDownloader.exe")
            .set("CompanyName", "rwdop3495-blip")
            .set("LegalCopyright", "Copyright (c) 2026 rwdop3495-blip")
            .set("InternalName", "YouTubeDownloader")
            .set("Comments", "Open source desktop YouTube downloader with browser extensions.");
        res.compile().unwrap();
    }
}
