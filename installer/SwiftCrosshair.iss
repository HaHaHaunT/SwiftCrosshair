#ifndef AppVersion
  #error AppVersion must be supplied by scripts/package.ps1
#endif
#ifndef SourceDir
  #error SourceDir must be supplied by scripts/package.ps1
#endif
#ifndef OutputDir
  #error OutputDir must be supplied by scripts/package.ps1
#endif

[Setup]
AppId={{A97249F0-CE70-4C6B-8B1A-5A6D8C9C95A2}
AppName=SwiftCrosshair
AppVersion={#AppVersion}
AppVerName=SwiftCrosshair {#AppVersion}
AppPublisher=HaunT
AppPublisherURL=https://github.com/HaHaHaunT/SwiftCrosshair
AppSupportURL=https://github.com/HaHaHaunT/SwiftCrosshair/issues
AppUpdatesURL=https://github.com/HaHaHaunT/SwiftCrosshair/releases/latest
DefaultDirName={localappdata}\Programs\SwiftCrosshair
DefaultGroupName=SwiftCrosshair
DisableProgramGroupPage=yes
DisableDirPage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#OutputDir}
OutputBaseFilename=SwiftCrosshair-Setup
SetupIconFile=..\assets\app.ico
UninstallDisplayIcon={app}\SwiftCrosshair.exe
LicenseFile=..\LICENSE
WizardStyle=modern dynamic hidebevels
WizardBackColor=#FFF7F3
WizardBackColorDynamicDark=#141C28
WizardSmallImageFile=brand-small.bmp
WizardImageFile=brand-panel.bmp
WizardImageStretch=yes
Compression=lzma2
SolidCompression=yes
AppMutex=Local\SwiftCrosshair-0.1
CloseApplications=no
RestartApplications=no
SetupLogging=yes
VersionInfoVersion={#AppVersion}
VersionInfoProductName=SwiftCrosshair
VersionInfoCompany=HaunT

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\SwiftCrosshair.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\THIRD_PARTY_LICENSES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\SwiftCrosshair"; Filename: "{app}\SwiftCrosshair.exe"; WorkingDir: "{app}"
Name: "{autodesktop}\SwiftCrosshair"; Filename: "{app}\SwiftCrosshair.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\SwiftCrosshair.exe"; Description: "{cm:LaunchProgram,SwiftCrosshair}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var Value: String;
begin
  if CurUninstallStep = usUninstall then
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'SwiftCrosshair', Value) then
      if CompareText(Value, '"' + ExpandConstant('{app}\SwiftCrosshair.exe') + '"') = 0 then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'SwiftCrosshair');
  { User configuration is deliberately retained. No AppData/data directory deletion. }
end;
