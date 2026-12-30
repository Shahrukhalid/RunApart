; Installs for the current user only. No administrator rights, services or file associations.
[Setup]
AppId={{6E1B3B1E-6B0A-4B4E-9E57-2C7E5B0D9A41}
AppName=RunApart
AppVersion={#AppVersion}
AppPublisher=Nexonic Technologies
VersionInfoVersion={#AppVersion}
VersionInfoProductName=RunApart
VersionInfoProductVersion={#AppVersion}
AppPublisherURL=https://github.com/nexonic-technologies/RunApart
DefaultDirName={localappdata}\Programs\RunApart
DefaultGroupName=RunApart
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.19045
OutputDir=..\..\dist
OutputBaseFilename=RunApart-{#AppVersion}-windows-x64-setup
SetupIconFile=RunApart.ico
UninstallDisplayIcon={app}\RunApart.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\..\dist\windows\RunApart\*"; DestDir: "{app}"; Flags: ignoreversion

; Left over from versions before 0.3.
[InstallDelete]
Type: files; Name: "{app}\runapart-cli.exe"

[Icons]
Name: "{group}\RunApart"; Filename: "{app}\RunApart.exe"
Name: "{autodesktop}\RunApart"; Filename: "{app}\RunApart.exe"; Tasks: desktopicon

[Tasks]
Name: desktopicon; Description: "Create a desktop shortcut"; Flags: unchecked

[Run]
Filename: "{app}\RunApart.exe"; Description: "Open RunApart"; Flags: nowait postinstall skipifsilent

; Accounts in %LOCALAPPDATA%\RunApart hold logins and are kept on purpose when uninstalling.
