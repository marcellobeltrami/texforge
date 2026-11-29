; Inno Setup Script for TexForge (optional alternative to the built-in Windows installer)
[Setup]
AppName=TexForge
AppVersion=0.1.0
AppPublisher=TexForge
DefaultDirName={autopf}\TexForge
DefaultGroupName=TexForge
UninstallDisplayIcon={app}\icon.ico
SetupIconFile=..\assets\icon.ico
OutputDir=..\dist
OutputBaseFilename=TexForge-InnoSetup-0.1.0-win64
Compression=lzma2
SolidCompression=yes
PrivilegesRequired=lowest

[Files]
Source: "..\target\release\texforge.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\icon.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\TexForge"; Filename: "{app}\texforge.exe"; IconFilename: "{app}\icon.ico"
Name: "{autodesktop}\TexForge"; Filename: "{app}\texforge.exe"; IconFilename: "{app}\icon.ico"

[Run]
Filename: "{app}\texforge.exe"; Description: "Launch TexForge"; Flags: nowait postinstall skipifsilent
