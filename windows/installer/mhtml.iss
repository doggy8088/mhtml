; Installer of the Windows reader, for the current user and without administrator
; rights. Build it with windows/build.ps1, which passes Version and, when the
; Arm build exists, Arm64.

#ifndef Version
  #error Build this with windows/build.ps1
#endif

#define Reader "{app}\mhtml-reader.exe"
#define ProgId "mhtml.Markdown"

[Setup]
AppId={{88E374BD-2D46-4289-9B24-99DAEBC02EE7}
AppName=mhtml
AppVersion={#Version}
AppVerName=mhtml {#Version}
AppPublisher=Will 保哥
AppPublisherURL=https://github.com/doggy8088/mhtml
AppSupportURL=https://github.com/doggy8088/mhtml/issues
VersionInfoVersion={#Version}
OutputBaseFilename=mhtml-windows-setup
SetupIconFile=..\mhtml.ico
UninstallDisplayIcon={#Reader}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\mhtml
MinVersion=10.0.17763
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern dynamic
WizardSmallImageFile=corner.png
WizardSmallImageFileDynamicDark=corner.png
WizardImageFile=side.png
WizardImageFileDynamicDark=side.png
ShowLanguageDialog=no
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
CloseApplications=no
ChangesAssociations=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "ChineseTraditional.isl"

[Messages]
en.WizardSelectTasks=Install mhtml
zh.WizardSelectTasks=安裝 mhtml
en.SelectTasksDesc=A reader for Markdown documents (.md)
zh.SelectTasksDesc=Markdown 文件（.md）閱讀器
en.SelectTasksLabel2=Choose how you want to use it. You can run this setup again to change it.
zh.SelectTasksLabel2=選擇想要的用法。之後再執行一次這個安裝程式，就可以更改。
en.FinishedLabel=mhtml is installed. You can read Markdown documents (.md) now.
zh.FinishedLabel=mhtml 已經安裝好了，現在就能閱讀 Markdown 文件（.md）。

[CustomMessages]
en.Features=Markdown files:
zh.Features=Markdown 檔案：
en.OpenTask=Open them with a double-click
zh.OpenTask=雙擊檔案就開啟
en.SpaceTask=Preview the selected file in File Explorer with the space bar
zh.SpaceTask=在檔案總管選取檔案，按空白鍵預覽
en.GuideName=Getting started with mhtml
zh.GuideName=開始使用 mhtml
en.ShowGuide=Open a short guide in mhtml
zh.ShowGuide=用 mhtml 開啟使用說明
en.ChooseAndShowGuide=Open a short guide. When Windows asks, pick mhtml and “Always”
zh.ChooseAndShowGuide=開啟使用說明。Windows 詢問時，請選 mhtml 和「一律」
en.ReaderName=mhtml Markdown Reader
zh.ReaderName=mhtml Markdown 閱讀器
en.TypeName=Markdown document
zh.TypeName=Markdown 文件

[Tasks]
Name: "open"; Description: "{cm:OpenTask}"; GroupDescription: "{cm:Features}"
Name: "space"; Description: "{cm:SpaceTask}"; GroupDescription: "{cm:Features}"

[Files]
#ifdef Arm64
Source: "..\target\aarch64-pc-windows-msvc\release\mhtml-reader.exe"; DestDir: "{app}"; Check: IsArm64; Flags: ignoreversion solidbreak
#endif
Source: "..\target\x86_64-pc-windows-msvc\release\mhtml-reader.exe"; DestDir: "{app}"; Flags: ignoreversion solidbreak{#ifdef Arm64}; Check: not IsArm64{#endif}
Source: "guide.en.md"; DestDir: "{app}"; DestName: "{cm:GuideName}.md"; Languages: en; Flags: ignoreversion
Source: "guide.zh-TW.md"; DestDir: "{app}"; DestName: "{cm:GuideName}.md"; Languages: zh; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\mhtml"; Filename: "{#Reader}"; Comment: "{cm:ReaderName}"

[Registry]
; The file type, offered by "Open with" whether or not it is the default.
Root: HKCU; Subkey: "Software\Classes\{#ProgId}"; ValueType: string; ValueData: "{cm:TypeName}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\{#ProgId}\DefaultIcon"; ValueType: string; ValueData: "{#Reader},0"
Root: HKCU; Subkey: "Software\Classes\{#ProgId}\shell\open"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{cm:ReaderName}"
Root: HKCU; Subkey: "Software\Classes\{#ProgId}\shell\open\command"; ValueType: string; ValueData: """{#Reader}"" ""%1"""
; An entry in Settings > Apps > Default apps.
Root: HKCU; Subkey: "Software\mhtml"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\mhtml\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{cm:ReaderName}"
Root: HKCU; Subkey: "Software\mhtml\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:ReaderName}"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "mhtml"; ValueData: "Software\mhtml\Capabilities"; Flags: uninsdeletevalue
#dim Extensions[5] {"md", "markdown", "mdown", "mkd", "mkdn"}
#define I
#sub Extension
Root: HKCU; Subkey: "Software\Classes\.{#Extensions[I]}\OpenWithProgids"; ValueType: string; ValueName: "{#ProgId}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\mhtml\Capabilities\FileAssociations"; ValueType: string; ValueName: ".{#Extensions[I]}"; ValueData: "{#ProgId}"
#endsub
#for {I = 0; I < DimOf(Extensions); I++} Extension

[Run]
Filename: "{#Reader}"; Parameters: "--background"; Tasks: space; Flags: nowait
Filename: "{#Reader}"; Parameters: """{app}\{cm:GuideName}.md"""; Description: "{cm:ShowGuide}"; Flags: postinstall nowait skipifsilent; Check: not WindowsAsks
; Opened like any other file, so that Windows asks now and not at the first document.
Filename: "{app}\{cm:GuideName}.md"; Description: "{cm:ChooseAndShowGuide}"; Flags: postinstall nowait skipifsilent shellexec; Check: WindowsAsks

[UninstallDelete]
; The browser's own working files. The theme setting stays: the mhtml command
; uses the same file.
Type: filesandordirs; Name: "{localappdata}\mhtml\WebView2"
Type: dirifempty; Name: "{localappdata}\mhtml"

[Code]
const
  Types = 'Software\Classes\';
  Previous = 'Software\mhtml\Previous';
  AtSignIn = 'Software\Microsoft\Windows\CurrentVersion\Run';
  Choices = 'Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.md\UserChoice';

function AssocQueryString(Flags, What: Cardinal; Name: String; Verb: Cardinal; Value: String; var Size: Cardinal): Cardinal;
  external 'AssocQueryStringW@shlwapi.dll stdcall';

{ Another program knows Markdown files too. Windows then lets the user choose, the
  next time such a file is opened, unless they made a choice before. }
function WindowsAsks: Boolean;
var
  Opens, Choice: String;
  Size: Cardinal;
begin
  Size := 1000;
  Opens := StringOfChar(#0, Size);
  Result := WizardIsTaskSelected('open')
    and not RegQueryStringValue(HKCU, Choices, 'ProgId', Choice)
    and (AssocQueryString(0, 2 { ASSOCSTR_EXECUTABLE }, '.md', 0, Opens, Size) = 0)
    and (CompareText(Copy(Opens, 1, Size - 1), ExpandConstant('{#Reader}')) <> 0);
end;

procedure StopReader;
var
  Code: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/f /im mhtml-reader.exe', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

{ Makes mhtml the default for one extension and remembers what was there. A
  choice made in Windows settings still wins over this default. }
procedure Take(Extension: String);
var
  Current: String;
begin
  if not RegQueryStringValue(HKCU, Types + Extension, '', Current) then
    Current := '';
  if Current = '' then
    RegDeleteValue(HKCU, Previous, Extension)
  else if Current <> '{#ProgId}' then
    RegWriteStringValue(HKCU, Previous, Extension, Current);
  RegWriteStringValue(HKCU, Types + Extension, '', '{#ProgId}');
end;

{ Gives the extension back, unless another program took it meanwhile. }
procedure Release(Extension: String);
var
  Current: String;
begin
  if RegQueryStringValue(HKCU, Types + Extension, '', Current) and (Current = '{#ProgId}') then
    if RegQueryStringValue(HKCU, Previous, Extension, Current) then
      RegWriteStringValue(HKCU, Types + Extension, '', Current)
    else
      RegDeleteValue(HKCU, Types + Extension, '');
end;

procedure SetDefault(Wanted: Boolean);
var
  Extensions: TArrayOfString;
  I: Integer;
begin
  Extensions := ['.md', '.markdown', '.mdown', '.mkd', '.mkdn'];
  for I := 0 to GetArrayLength(Extensions) - 1 do
    if Wanted then
      Take(Extensions[I])
    else
      Release(Extensions[I]);
end;

procedure CurPageChanged(Page: Integer);
begin
  { The only page before the installation starts. }
  if Page = wpSelectTasks then
    WizardForm.NextButton.Caption := SetupMessage(msgButtonInstall);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopReader;
  Result := '';
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then
  begin
    SetDefault(WizardIsTaskSelected('open'));
    if WizardIsTaskSelected('space') then
      RegWriteStringValue(HKCU, AtSignIn, 'mhtml', ExpandConstant('"{#Reader}" --background'))
    else
      RegDeleteValue(HKCU, AtSignIn, 'mhtml');
  end;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then
  begin
    StopReader;
    SetDefault(False);
    RegDeleteValue(HKCU, AtSignIn, 'mhtml');
  end;
end;
