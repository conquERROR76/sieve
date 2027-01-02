#ifndef MyAppVersion
  #define MyAppVersion "v1.2.1"
#endif
#ifndef BuildNumber
  #error Supply /DBuildNumber from BUILD_NUMBER
#endif
#define MyAppName "Sieve"
#define MyAppPublisher "Sieve Open Source Project"

#define ServiceExe "sieve-service.exe"
#define UiExe "sieve-ui.exe"

[Setup]
AppId={{8E9F4A17-5C31-4E5E-A2B3-9D1C7F440021}
AppName={#MyAppName}
AppVersion=1.2.1.{#BuildNumber}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=SieveSetup-{#MyAppVersion}
SetupIconFile=..\assets\sieve.ico
UninstallDisplayIcon={app}\{#UiExe}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
PrivilegesRequired=admin
CloseApplications=yes
RestartApplications=no
VersionInfoVersion=1.2.1.{#BuildNumber}
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription=Sieve Kurulum Sihirbazı — Gürültüyü süz, İnterneti özgürleştir.
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion=1.2.1.0

[Languages]
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Dirs]
Name: "{commonappdata}\Sieve"; Permissions: admins-full system-full

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "autostart"; Description: "Windows açılışında görev çubuğunda sessiz başlat (önerilen)"; GroupDescription: "Başlangıç"

[Files]
Source: "..\dist\v1\{#ServiceExe}"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "..\dist\v1\{#UiExe}"; DestDir: "{app}"; Flags: ignoreversion restartreplace
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\NASIL-CALISIR.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#UiExe}"; Parameters: "--dashboard"
Name: "{autoprograms}\{#MyAppName} - Acil DNS Sıfırla"; Filename: "{app}\{#UiExe}"; Parameters: "--elevate-restore-dns"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#UiExe}"; Parameters: "--dashboard"; Tasks: desktopicon

[Registry]
Root: HKLM; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "SieveTray"; ValueData: """{app}\{#UiExe}"" --tray"; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#ServiceExe}"; Parameters: "--install-service"; StatusMsg: "Sieve arka plan servisi kuruluyor..."; Flags: runhidden waituntilterminated
Filename: "{app}\{#UiExe}"; Parameters: "--tray"; Flags: nowait runasoriginaluser skipifsilent
Filename: "{app}\{#UiExe}"; Parameters: "--dashboard"; Description: "Sieve'i şimdi aç"; Flags: nowait postinstall runasoriginaluser skipifsilent

[UninstallRun]
Filename: "{app}\{#UiExe}"; Parameters: "--quit-all"; Flags: runhidden waituntilterminated; RunOnceId: "QuitSieveAll"
Filename: "{app}\{#ServiceExe}"; Parameters: "--uninstall-service"; Flags: runhidden waituntilterminated; RunOnceId: "UninstallSieveService"

[UninstallDelete]
Type: filesandordirs; Name: "{localappdata}\Sieve\WebView2"
Type: filesandordirs; Name: "{localappdata}\Sieve\Updates"

[Code]
function HasWebView2Runtime(): Boolean;
var
  Ver: String;
begin
  Result := False;
  if RegQueryStringValue(HKLM64, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Ver) and (Ver <> '') and (Ver <> '0.0.0.0') then
    Result := True
  else if RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Ver) and (Ver <> '') and (Ver <> '0.0.0.0') then
    Result := True
  else if RegQueryStringValue(HKCU64, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Ver) and (Ver <> '') and (Ver <> '0.0.0.0') then
    Result := True
  else if RegQueryStringValue(HKCU32, 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}', 'pv', Ver) and (Ver <> '') and (Ver <> '0.0.0.0') then
    Result := True;
end;

function InitializeSetup(): Boolean;
var
  ErrorCode: Integer;
begin
  Result := True;
  if not HasWebView2Runtime() then
  begin
    if SuppressibleMsgBox(
      'Microsoft Edge WebView2 Runtime bu bilgisayarda bulunamadı.' + #13#10 +
      'Sieve kontrol panelini açmak için WebView2 Runtime gereklidir (Windows 11''de genellikle hazır gelir).' + #13#10#13#10 +
      'Resmi Microsoft Evergreen kurulum dosyasını şimdi indirmek ister misiniz? (Hayır derseniz kurulum devam eder.)',
      mbConfirmation, MB_YESNO, IDNO) = IDYES then
    begin
      ShellExec('open', 'https://go.microsoft.com/fwlink/p/?LinkId=2124703', '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode);
    end;
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Result := '';
  // Cleanly close dashboard/tray and stop existing service BEFORE Inno locks/replaces files (do NOT delete service during upgrade!)
  if FileExists(ExpandConstant('{app}\{#UiExe}')) then
  begin
    Exec(ExpandConstant('{app}\{#UiExe}'), '--quit-all', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
  if FileExists(ExpandConstant('{app}\{#ServiceExe}')) then
  begin
    Exec(ExpandConstant('{app}\{#ServiceExe}'), '--stop-service', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  end;
end;
