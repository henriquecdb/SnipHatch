[Setup]
AppId={{BA6F9F87-2E59-40A1-A13C-BD57F738664C}
AppName=SnipHatch
AppVersion={#AppVersion}
AppPublisher=SnipHatch contributors
AppPublisherURL=https://github.com/henriquecdb/SnipHatch
DefaultDirName={localappdata}\Programs\SnipHatch
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.22000
OutputDir=..\target\installer
OutputBaseFilename=SnipHatch-Setup-x64
SetupIconFile=..\assets\sniphatch.ico
UninstallDisplayIcon={app}\sniphatch.exe
CloseApplications=yes
RestartApplications=no
WizardStyle=modern

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\sniphatch.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\SnipHatch"; Filename: "{app}\sniphatch.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\sniphatch.exe"; Description: "{cm:LaunchProgram,SnipHatch}"; Flags: nowait postinstall skipifsilent
