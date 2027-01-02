#define AppName "YouTube Downloader"
#define AppVersion "1.0.1"
#define AppExe "YouTubeDownloader.exe"

[Setup]
AppId={{20D07CBA-B022-4E44-8705-42DCF22243D9}
AppName={#AppName}
AppVersion={#AppVersion}
VersionInfoCompany=rwdop3495-blip
VersionInfoDescription=YouTube video and audio downloader
VersionInfoOriginalFileName=YouTubeDownloader.exe
VersionInfoCopyright=Copyright (c) 2026 rwdop3495-blip
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
VersionInfoProductTextVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
VersionInfoTextVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\{#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=YouTube-Downloader-Setup-Windows-x64
SetupIconFile=..\app.ico
UninstallDisplayIcon={app}\{#AppExe}
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
ArchiveExtraction=full
CloseApplicationsFilter={#AppExe}

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\target\release\{#AppExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\docs\windows-guide.txt"; DestDir: "{app}"; DestName: "README.txt"; Flags: ignoreversion
Source: "{tmp}\yt-dlp.exe"; DestDir: "{app}\tools"; Flags: external ignoreversion
Source: "{tmp}\deno\deno.exe"; DestDir: "{app}\tools"; Flags: external ignoreversion
Source: "{tmp}\ffmpeg\ffmpeg-9.1-essentials_build\bin\ffmpeg.exe"; DestDir: "{app}\tools"; Flags: external ignoreversion
Source: "{tmp}\ffmpeg\ffmpeg-9.1-essentials_build\bin\ffprobe.exe"; DestDir: "{app}\tools"; Flags: external ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExe}"; Description: "Open YouTube Downloader"; Flags: nowait postinstall skipifsilent
Filename: "{app}\README.txt"; Description: "Open the user guide (README.txt)"; Flags: shellexec postinstall unchecked skipifsilent nowait

[Code]
const
  GitHub = 'https://github.com/';
  WebView2Key = 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValue = 'YouTubeDownloader';

var
  DownloadPage: TDownloadWizardPage;
  ToolsReady: Boolean;

procedure InitializeWizard;
begin
  DownloadPage := CreateDownloadPage('Downloading tools',
    'Setup fetches yt-dlp, Deno and FFmpeg from their upstream releases.', nil);
end;

function HasWebView2: Boolean;
var
  Version: String;
begin
  Result :=
    (RegQueryStringValue(HKLM32, WebView2Key, 'pv', Version) and
     (Version <> '') and (Version <> '0.0.0.0')) or
    (RegQueryStringValue(HKCU, WebView2Key, 'pv', Version) and
     (Version <> '') and (Version <> '0.0.0.0'));
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  InstallWebView2: Boolean;
  ResultCode: Integer;
begin
  Result := '';
  if ToolsReady then
    Exit;
  DownloadPage.Clear;
  DownloadPage.Add(GitHub + 'yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe',
    'yt-dlp.exe', '4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6');
  DownloadPage.Add(GitHub + 'denoland/deno/releases/download/v2.9.10/deno-x86_64-pc-windows-msvc.zip',
    'deno.zip', 'a450f28de01bcad49005eb4a1963883e871c19a0a1f642292882e5d079f3482d');
  DownloadPage.Add(GitHub + 'GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.7z',
    'ffmpeg.7z', '835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c');
  InstallWebView2 := not HasWebView2;
  if InstallWebView2 then
    DownloadPage.Add('https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/63f5c9e2-3ccf-47c3-88cc-36a62477a1c5/MicrosoftEdgeWebview2Setup.exe',
      'MicrosoftEdgeWebview2Setup.exe', '63e5bf691a7ef836950a28ab98dca63a0572bdadabe15a69588e61cf7f1812a1');
  DownloadPage.Show;
  try
    try
      DownloadPage.Download;
      DownloadPage.SetText('Preparing the download tools', 'Extracting Deno and FFmpeg...');
      ExtractArchive(ExpandConstant('{tmp}\deno.zip'), ExpandConstant('{tmp}\deno'), '', True, nil);
      ExtractArchive(ExpandConstant('{tmp}\ffmpeg.7z'), ExpandConstant('{tmp}\ffmpeg'), '', True, nil);
      if not FileExists(ExpandConstant('{tmp}\deno\deno.exe')) or
         not FileExists(ExpandConstant('{tmp}\ffmpeg\ffmpeg-9.1-essentials_build\bin\ffmpeg.exe')) or
         not FileExists(ExpandConstant('{tmp}\ffmpeg\ffmpeg-9.1-essentials_build\bin\ffprobe.exe')) then
        RaiseException('The tool archives did not contain the expected files.');
      if InstallWebView2 then begin
        DownloadPage.SetText('Installing Microsoft Edge WebView2', 'This runtime displays the app window.');
        if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'),
          '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, ResultCode) or
          not HasWebView2 then
          RaiseException('Microsoft Edge WebView2 setup did not finish. Install the Evergreen Runtime from Microsoft and retry.');
      end;
      ToolsReady := True;
    except
      if DownloadPage.AbortedByUser then
        Result := 'The tool download was canceled.'
      else
        Result := 'Could not prepare the download tools. ' + GetExceptionMessage;
    end;
  finally
    DownloadPage.Hide;
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  CurrentCommand: String;
begin
  if (CurUninstallStep = usUninstall) and
     RegQueryStringValue(HKCU, RunKey, RunValue, CurrentCommand) and
     (CompareText(CurrentCommand, '"' + ExpandConstant('{app}\{#AppExe}') + '"') = 0) then
    RegDeleteValue(HKCU, RunKey, RunValue);
end;
