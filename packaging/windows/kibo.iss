; Inno Setup 6 script for the native Kibo Windows installer.
#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef Arch
  #define Arch "x86_64"
#endif
#ifndef StageDir
  #define StageDir "..\..\build\windows\Kibo-" + AppVersion + "-windows-" + Arch
#endif
#ifndef OutputDir
  #define OutputDir "..\..\dist"
#endif
#ifndef SetupIcon
  #define SetupIcon "kibo.ico"
#endif
#if Arch == "arm64"
  #define ArchAllowed "arm64"
#else
  #define ArchAllowed "x64compatible"
#endif

#define AppName "Kibo"
#define AppExeName "kibo.exe"
#define AppId "{{B7D4F2A6-5C1E-4E8B-9A3F-6D2C8E1F4B70}"

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Alaa Hussein
AppPublisherURL=https://github.com/Alaa91H/Kibo
AppSupportURL=https://github.com/Alaa91H/Kibo/issues
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#ArchAllowed}
ArchitecturesInstallIn64BitMode={#ArchAllowed}
MinVersion=10.0
OutputDir={#OutputDir}
OutputBaseFilename=kibo-windows-{#Arch}-{#AppVersion}-setup
SetupIconFile={#SetupIcon}
UninstallDisplayIcon={app}\share\icons\kibo.ico
UninstallDisplayName={#AppName}
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
UsePreviousAppDir=yes
AllowNoIcons=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "startup"; Description: "Start Kibo when I sign in to Windows"; GroupDescription: "Startup:"; Flags: checkedonce
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\share\icons\kibo.ico"; Comment: "Kibo virtual keyboard"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\share\icons\kibo.ico"; Comment: "Kibo virtual keyboard"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "Kibo"; ValueData: """{app}\{#AppExeName}"" --minimized"; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent

[Code]
function KiboWindow(): HWND;
begin
  Result := FindWindowByClassName('Kibo.TrayWindow');
end;

procedure QuitKibo();
var
  ResultCode: Integer;
  Tries: Integer;
begin
  if not FileExists(ExpandConstant('{app}\kibo.exe')) then
    Exit;
  { Nothing to stop when no tray instance is running; launching kibo.exe
    anyway would start and disconnect the D-Bus helper and lock its files. }
  if KiboWindow() = 0 then
    Exit;
  Exec(ExpandConstant('{app}\kibo.exe'), 'quit', ExpandConstant('{app}'), SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Tries := 0;
  while (KiboWindow() <> 0) and (Tries < 60) do
  begin
    Sleep(100);
    Tries := Tries + 1;
  end;
  { Kibo's kill-on-close job terminates its autolaunched gdbus.exe session
    bus when the app exits; without the job, GLib's bus exits three seconds
    after its last client. Wait for Windows to release the bundled DLLs before
    the installer or uninstaller deletes files. }
  if KiboWindow() = 0 then
    Sleep(3500);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
    QuitKibo();
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    QuitKibo();
end;
