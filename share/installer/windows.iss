#ifndef MyAppVersion
  #define MyAppVersion "5.0.0"
#endif
#ifndef MyDistDir
  #define MyDistDir "..\..\dist\win64"
#endif
#ifndef MyOutputDir
  #define MyOutputDir "..\..\dist"
#endif
#ifndef MyOutputName
  #define MyOutputName "ScreenTranslator-v" + MyAppVersion + "-win64-setup"
#endif

[Setup]
AppId={{8F4C7B2A-91E4-4A6D-B62F-3A91C75E10B8}
AppName=ScreenTranslator
AppVersion={#MyAppVersion}
AppPublisher=ScreenTranslator
DefaultDirName={autopf}\ScreenTranslator
DefaultGroupName=ScreenTranslator
AllowNoIcons=yes
LicenseFile=..\..\LICENSE.md
SetupIconFile=..\..\share\images\icon.ico
UninstallDisplayIcon={app}\screen-translator.exe
OutputDir={#MyOutputDir}
OutputBaseFilename={#MyOutputName}
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
WizardStyle=modern
CloseApplications=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
Name: "startup"; Description: "Run ScreenTranslator at Windows startup"; GroupDescription: "Startup:"; Flags: unchecked

[Files]
Source: "{#MyDistDir}\screen-translator.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MyDistDir}\*.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#MyDistDir}\assets\*"; DestDir: "{app}\assets"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\ScreenTranslator"; Filename: "{app}\screen-translator.exe"
Name: "{group}\{cm:UninstallProgram,ScreenTranslator}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\ScreenTranslator"; Filename: "{app}\screen-translator.exe"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "ScreenTranslator"; ValueData: """{app}\screen-translator.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\screen-translator.exe"; Description: "{cm:LaunchProgram,ScreenTranslator}"; Flags: nowait postinstall skipifsilent
