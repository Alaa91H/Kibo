; Inno Setup 7 script for the native Kibo Windows installer.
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
; Administrative install mode resolves {autopf} to the per-machine Program
; Files directory, so the default target is C:\Program Files\Kibo.
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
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
function GetWindowThreadProcessId(hWnd: HWND; var lpdwProcessId: Longword): Longword;
  external 'GetWindowThreadProcessId@user32.dll stdcall';
function OpenProcess(dwDesiredAccess: Longword; bInheritHandle: Bool; dwProcessId: Longword): THandle;
  external 'OpenProcess@kernel32.dll stdcall';
function WaitForSingleObject(hHandle: THandle; dwMilliseconds: Longword): Longword;
  external 'WaitForSingleObject@kernel32.dll stdcall';
function CloseHandle(hObject: THandle): Bool;
  external 'CloseHandle@kernel32.dll stdcall';

function KeyboardWindow(): HWND;
begin
  Result := FindWindowByClassName('Keyboard.TrayWindow');
end;

procedure QuitKeyboard();
var
  Window: HWND;
  ProcessId: Longword;
  Process: THandle;
  ResultCode: Integer;
  Tries: Integer;
  ExePath: String;
begin
  ExePath := ExpandConstant('{app}\kibo.exe');
  { An older per-user install can still be running when this per-machine
    installer starts; use its executable to send the quit command. }
  if not FileExists(ExePath) then
    ExePath := ExpandConstant('{localappdata}\Programs\Kibo\kibo.exe');
  if not FileExists(ExePath) then
    Exit;
  { Nothing to stop when no tray instance is running; launching kibo.exe
    anyway would start a second instance and briefly lock its files. }
  Window := KeyboardWindow();
  if Window = 0 then
    Exit;
  ProcessId := 0;
  GetWindowThreadProcessId(Window, ProcessId);
  { SYNCHRONIZE access lets us wait until the tray process has exited and
    Windows has released every file handle before files are replaced. }
  Process := OpenProcess($00100000, False, ProcessId);
  Exec(ExePath, 'quit', ExtractFileDir(ExePath), SW_HIDE, ewWaitUntilTerminated, ResultCode);
  if Process <> 0 then
  begin
    WaitForSingleObject(Process, 10000);
    CloseHandle(Process);
  end;
  Tries := 0;
  while (KeyboardWindow() <> 0) and (Tries < 100) do
  begin
    Sleep(100);
    Tries := Tries + 1;
  end;
  { Give Windows a moment to release the exited process's file mappings. }
  Sleep(250);
end;

procedure RemoveLegacyPerUserInstall();
var
  OldUninstaller: String;
  ResultCode: Integer;
begin
  { An older release installed per user under LocalAppData. Remove that copy
    so the machine keeps one Kibo installation and Apps entry. }
  OldUninstaller := ExpandConstant('{localappdata}\Programs\Kibo\unins000.exe');
  if not FileExists(OldUninstaller) then
    Exit;
  Exec(OldUninstaller, '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP-', ExtractFileDir(OldUninstaller), SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    QuitKeyboard();
    RemoveLegacyPerUserInstall();
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    QuitKeyboard();
end;
