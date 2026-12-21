; Per-user installer: it never asks for administrator rights.
; Build: ISCC /DAppVersion=1.2.3 /DBinDir=path\to\release delux.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\release"
#endif

[Setup]
; Fixed forever: it is how Windows recognizes an upgrade of the same program.
AppId={{0B4BED0F-A515-488B-B32E-88B81850C5C8}
AppName=Delux M900 Pro
AppVersion={#AppVersion}
AppPublisher=Felipe Carvalho
DefaultDirName={autopf}\Delux M900 Pro
DefaultGroupName=Delux M900 Pro
PrivilegesRequired=lowest
OutputDir=..\..\dist
OutputBaseFilename=delux-driver-{#AppVersion}-windows-x86_64-setup
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\delux-gui.exe
LicenseFile=..\..\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#BinDir}\delux-gui.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\delux.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Delux M900 Pro"; Filename: "{app}\delux-gui.exe"
Name: "{group}\Uninstall Delux M900 Pro"; Filename: "{uninstallexe}"
Name: "{autodesktop}\Delux M900 Pro"; Filename: "{app}\delux-gui.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\delux-gui.exe"; Description: "Start Delux M900 Pro"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; The app registers itself to start with Windows (autostart.rs, value "DeluxGui").
; Without this the entry would point at a deleted program.
Filename: "{sys}\reg.exe"; Parameters: "delete HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v DeluxGui /f"; Flags: runhidden; RunOnceId: "RemoveAutostart"
