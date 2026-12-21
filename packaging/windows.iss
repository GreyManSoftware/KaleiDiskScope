[Setup]
AppId=com.greymansoftware.kaleidiskscope
AppName=KaleiDiskScope
AppVersion={#Version}
DefaultDirName={localappdata}\Programs\KaleiDiskScope
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=KaleiDiskScope-windows-x86_64
UninstallDisplayIcon={app}\KaleiDiskScope.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "..\dist\KaleiDiskScope.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\KaleiDiskScope"; Filename: "{app}\KaleiDiskScope.exe"
