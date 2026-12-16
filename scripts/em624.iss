#ifndef SourceDir
  #error SourceDir must point to the packaged Windows x64 files
#endif

#ifndef AppVersion
  #error AppVersion must be supplied by the build
#endif

[Setup]
AppId={{D6190F56-A7D0-4A92-A784-6B267B7FBA64}
AppName=E-DRA EM624 Configurator
AppVersion={#AppVersion}
AppPublisher=AlexAn75541
LicenseFile={#SourceDir}\LICENSE
DefaultDirName={autopf}\E-DRA EM624 Configurator
DisableDirPage=yes
DisableProgramGroupPage=yes
DefaultGroupName=E-DRA EM624 Configurator
PrivilegesRequired=admin
ArchitecturesAllowed=x64
ArchitecturesInstallIn64BitMode=x64
UninstallDisplayName=E-DRA EM624 Configurator
UninstallDisplayIcon={app}\em624-config.exe
OutputBaseFilename=em624-setup-windows-x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern

[Files]
Source: "{#SourceDir}\em624-driver.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\em624-config.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\em624-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Dirs]
Name: "{app}\em624"; Permissions: users-modify

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Shortcut locations:"; Flags: unchecked
Name: "startmenuicon"; Description: "Add to Start menu app list"; GroupDescription: "Shortcut locations:"; Flags: checkedonce

[Icons]
Name: "{autodesktop}\E-DRA EM624 Configurator"; Filename: "{app}\em624-config.exe"; WorkingDir: "{app}"; Tasks: desktopicon
Name: "{group}\E-DRA EM624 Configurator"; Filename: "{app}\em624-config.exe"; WorkingDir: "{app}"; Tasks: startmenuicon
