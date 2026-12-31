; NihiPerfCAD Windows Installer Script (Inno Setup 6)
; Supports both x64 and ARM64 builds via preprocessor definitions:
;   ISCC /DAppVersion=0.1.0 /DArchLabel=x64 /DArchAllowed=x64compatible /DStageDir=..\..\dist\stage-windows-x64 NihiPerfCAD.iss
;   ISCC /DAppVersion=0.1.0 /DArchLabel=arm64 /DArchAllowed=arm64 /DStageDir=..\..\dist\stage-windows-arm64 NihiPerfCAD.iss

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef ArchLabel
  #define ArchLabel "x64"
#endif
#ifndef ArchAllowed
  #define ArchAllowed "x64compatible"
#endif
#ifndef StageDir
  #define StageDir "..\..\dist\stage-windows-x64"
#endif
#ifndef OutputDirPath
  #define OutputDirPath "..\..\dist"
#endif

[Setup]
AppId={{8F4B9E32-2D64-4F92-9D1C-6A7B3E54C019}
AppName=NihiPerfCAD
AppVersion={#AppVersion}
AppVerName=NihiPerfCAD {#AppVersion} ({#ArchLabel})
AppPublisher=nihinihikun
AppPublisherURL=https://github.com/nihinihikun/NihiPerfCAD
DefaultDirName={autopf}\NihiPerfCAD
DefaultGroupName=NihiPerfCAD
AllowNoIcons=yes
LicenseFile=..\..\LICENSE
OutputDir={#OutputDirPath}
OutputBaseFilename=NihiPerfCAD-{#AppVersion}-windows-{#ArchLabel}-setup
SetupIconFile=..\..\assets\icon.ico
UninstallDisplayIcon={app}\NihiPerfCAD.exe
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
ChangesAssociations=yes
ChangesEnvironment=yes

[Languages]
Name: "japanese"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "associate"; Description: "Associate .npcad / .npass project files with NihiPerfCAD"; GroupDescription: "File Associations:"
Name: "addpath"; Description: "Add NihiPerfCAD CLI (nihiperfcad-cli.exe) to User PATH"; GroupDescription: "CLI / Automation:"

[Files]
Source: "{#StageDir}\NihiPerfCAD.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\NihiPerfCAD-LibEditor.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\nihiperfcad-cli.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\README.en.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\README.zh-CN.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#StageDir}\library\*"; DestDir: "{app}\library"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "{#StageDir}\docs\*"; DestDir: "{app}\docs"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\NihiPerfCAD"; Filename: "{app}\NihiPerfCAD.exe"
Name: "{group}\NihiPerfCAD Library Editor"; Filename: "{app}\NihiPerfCAD-LibEditor.exe"
Name: "{group}\User Manual (Japanese PDF)"; Filename: "{app}\docs\manual\NihiPerfCAD_User_Manual_ja.pdf"
Name: "{group}\User Manual (English PDF)"; Filename: "{app}\docs\manual\NihiPerfCAD_User_Manual_en.pdf"
Name: "{group}\{cm:UninstallProgram,NihiPerfCAD}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\NihiPerfCAD"; Filename: "{app}\NihiPerfCAD.exe"; Tasks: desktopicon

[Registry]
; File associations (.npcad & legacy .npass) under HKCU/HKLM via HKA
Root: HKA; Subkey: "Software\Classes\.npcad"; ValueType: string; ValueName: ""; ValueData: "NihiPerfCAD.Project"; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\.npass"; ValueType: string; ValueName: ""; ValueData: "NihiPerfCAD.Project"; Flags: uninsdeletevalue; Tasks: associate
Root: HKA; Subkey: "Software\Classes\NihiPerfCAD.Project"; ValueType: string; ValueName: ""; ValueData: "NihiPerfCAD Perfboard Project"; Flags: uninsdeletekey; Tasks: associate
Root: HKA; Subkey: "Software\Classes\NihiPerfCAD.Project\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: "{app}\NihiPerfCAD.exe,0"; Tasks: associate
Root: HKA; Subkey: "Software\Classes\NihiPerfCAD.Project\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\NihiPerfCAD.exe"" ""%1"""; Tasks: associate

[Run]
Filename: "{app}\NihiPerfCAD.exe"; Description: "{cm:LaunchProgram,NihiPerfCAD}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurStepChanged(CurStep: TSetupStep);
var
  OrigPath: string;
  AppDir: string;
begin
  if (CurStep = ssPostInstall) and WizardIsTaskSelected('addpath') then
  begin
    AppDir := ExpandConstant('{app}');
    if RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', OrigPath) then
    begin
      if Pos(Lowercase(AppDir), Lowercase(OrigPath)) = 0 then
      begin
        if (Length(OrigPath) > 0) and (OrigPath[Length(OrigPath)] <> ';') then
          OrigPath := OrigPath + ';';
        RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', OrigPath + AppDir);
      end;
    end
    else
      RegWriteExpandStringValue(HKEY_CURRENT_USER, 'Environment', 'Path', AppDir);
  end;
end;
