; The Windows installer, built with Inno Setup by .github/workflows/desktop-installer.yml:
;   ISCC.exe /DVersion=0.1.0 desktop\installer\some.iss
; It needs a release build and libmpv in target\release (scripts\get-libmpv.ps1).

#ifndef Version
  #error Pass the version with /DVersion=
#endif

[Setup]
; Windows knows the installed app by this. It must never change.
AppId={{8E0B6B52-6C0F-4C3B-9E0D-5B1E6C7A2F94}
AppName=Some
AppVersion={#Version}
AppVerName=Some {#Version}
AppPublisher=opensome
AppPublisherURL=https://github.com/opensome/some
AppSupportURL=https://github.com/opensome/some/issues
AppUpdatesURL=https://github.com/opensome/some/releases
VersionInfoVersion={#Version}
; For the current user only, so it asks for no administrator
PrivilegesRequired=lowest
DefaultDirName={autopf}\Some
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SourceDir=..
OutputDir=target\installer
OutputBaseFilename=Some-v{#Version}-x64-setup
SetupIconFile=assets\icon.ico
UninstallDisplayIcon={app}\some.exe
UninstallDisplayName=Some
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "turkish"; MessagesFile: "compiler:Languages\Turkish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "target\release\some.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "target\release\libmpv-2.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "target\release\vulkan-1.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "installer\libmpv.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Some"; Filename: "{app}\some.exe"
Name: "{autodesktop}\Some"; Filename: "{app}\some.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\some.exe"; Description: "{cm:LaunchProgram,Some}"; Flags: nowait postinstall skipifsilent
