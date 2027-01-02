param(
  [Parameter(Mandatory = $true)][string]$Version,
  [Parameter(Mandatory = $true)][string]$Arch
)

$ErrorActionPreference = 'Stop'
$version = $Version
$arch = $Arch
$setup = Get-ChildItem dist -Filter "kibo-windows-$arch-$version-setup.exe" | Select-Object -First 1
if (-not $setup) { throw 'setup executable not found' }
$installDir = Join-Path $env:ProgramFiles 'Kibo'
$exe = Join-Path $installDir 'kibo.exe'
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$startMenu = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\Kibo.lnk'
$uninstaller = Join-Path $installDir 'unins000.exe'
$app = $null
try {
  $p = Start-Process -FilePath $setup.FullName -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-','/TASKS=startup' -PassThru -Wait
  if ($p.ExitCode -ne 0) { throw "installer failed: $($p.ExitCode)" }
  foreach ($file in @($exe, "$exe.manifest", (Join-Path $installDir 'share\icons\kibo.ico'), (Join-Path $installDir 'share\glib-2.0\schemas\gschemas.compiled'), $startMenu, $uninstaller)) {
    if (-not (Test-Path $file)) { throw "missing installed file: $file" }
  }
  if (-not (Get-ChildItem (Join-Path $installDir 'lib\gdk-pixbuf-2.0') -Recurse -Filter 'loaders.cache' | Select-Object -First 1)) {
    throw 'loaders.cache missing'
  }
  $run = Get-ItemProperty -Path $runKey -Name 'Kibo' -ErrorAction SilentlyContinue
  if (-not $run -or $run.Kibo -notlike "*$exe*") { throw 'autostart entry missing' }
  if ($run.Kibo -notmatch '--minimized$') { throw 'autostart entry does not start minimized' }

  $verOut = Join-Path $env:RUNNER_TEMP 'kibo-version.out'
  $vp = Start-Process -FilePath $exe -ArgumentList '--version' -PassThru -RedirectStandardOutput $verOut
  if (-not $vp.WaitForExit(15000)) {
    try { $vp.Kill() } catch {}
    throw 'version check timed out'
  }
  if ($vp.ExitCode -ne 0 -or ((Get-Content $verOut -Raw) -notmatch [regex]::Escape($version))) {
    throw "installed kibo.exe --version mismatch: $(Get-Content $verOut -Raw)"
  }

  Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class AppWindow {
  public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumWindowsProc cb, IntPtr lParam);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string cls, string title);
  [DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr hWnd, uint msg, UIntPtr wParam, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hWnd, uint msg, UIntPtr wParam, IntPtr lParam);
  public static int VisibleWindows(int pid) {
    int n = 0;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) n++;
      return true;
    }, IntPtr.Zero);
    return n;
  }
  public static void CloseVisibleWindows(int pid) {
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) PostMessage(h, 0x0010, UIntPtr.Zero, IntPtr.Zero);
      return true;
    }, IntPtr.Zero);
  }
}
"@
  function Wait-Condition([scriptblock]$Test, [int]$Seconds = 10) {
    for ($i = 0; $i -lt ($Seconds * 4); $i++) {
      if (& $Test) { return $true }
      Start-Sleep -Milliseconds 250
    }
    return $false
  }
  function Invoke-Timeout([string]$File, [string[]]$Arguments, [int]$Seconds = 60) {
    $p = Start-Process -FilePath $File -ArgumentList $Arguments -PassThru
    if (-not $p.WaitForExit($Seconds * 1000)) {
      try { $p.Kill() } catch {}
      throw "timeout after $Seconds s: $File $Arguments"
    }
    return $p.ExitCode
  }
  function Send-TrayClick([IntPtr]$Tray) {
    [void][AppWindow]::SendMessage($Tray, 0x8001, [UIntPtr]::Zero, [IntPtr]0x0202)
  }
  function Start-Minimized([string]$LogName) {
    $out = Join-Path $env:RUNNER_TEMP "$LogName.out"
    $err = Join-Path $env:RUNNER_TEMP "$LogName.err"
    $script:trayActive = $false
    $proc = Start-Process -FilePath $exe -ArgumentList '--minimized' -WorkingDirectory $installDir -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
    $ready = Wait-Condition { (Test-Path $out) -and ((Get-Content $out -Raw) -match 'VKBD minimized tray=registered|tray=unavailable') } 20
    if (-not $ready) {
      $text = if (Test-Path $out) { Get-Content $out -Raw } else { '' }
      $errText = if (Test-Path $err) { Get-Content $err -Raw } else { '' }
      throw "Kibo did not start. stdout=$text stderr=$errText"
    }
    $script:trayActive = (Get-Content $out -Raw) -match 'VKBD minimized tray=registered'
    return $proc
  }

  $app = Start-Minimized 'kibo-minimized'
  if ($script:trayActive) {
    if ([AppWindow]::VisibleWindows($app.Id) -ne 0) { throw 'keyboard window is visible after minimized start' }
    $tray = [AppWindow]::FindWindow('Keyboard.TrayWindow', 'Kibo tray')
    if ($tray -eq [IntPtr]::Zero) { throw 'tray window not found' }

    Send-TrayClick $tray
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -gt 0 } 5)) { throw 'tray click did not show the keyboard' }
    [AppWindow]::CloseVisibleWindows($app.Id)
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -eq 0 } 5)) { throw 'keyboard window did not close' }
    Start-Sleep -Milliseconds 500
    if ($app.HasExited) { throw 'Kibo exited instead of staying in the background' }

    $code = Invoke-Timeout $exe @('show') 15
    if ($code -ne 0) { throw "show command failed: $code" }
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -gt 0 } 5)) { throw 'show command did not show the keyboard' }

    Start-Sleep -Milliseconds 600
    Send-TrayClick $tray
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -eq 0 } 5)) { throw 'tray click did not hide the keyboard' }
    Start-Sleep -Milliseconds 600
    Send-TrayClick $tray
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -gt 0 } 5)) { throw 'tray click did not reopen the keyboard' }
  } else {
    # The arm64 runner has no notification area; Kibo must fall back
    # to a visible window and still handle the window commands.
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -gt 0 } 5)) { throw 'keyboard window is not visible when the tray is unavailable' }
    $code = Invoke-Timeout $exe @('hide') 15
    if ($code -ne 0) { throw "hide command failed: $code" }
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -eq 0 } 5)) { throw 'hide command did not hide the keyboard' }
    $code = Invoke-Timeout $exe @('show') 15
    if ($code -ne 0) { throw "show command failed: $code" }
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -gt 0 } 5)) { throw 'show command did not show the keyboard' }
  }

  $code = Invoke-Timeout $exe @('quit') 15
  if ($code -ne 0) { throw "quit command failed: $code" }
  if (-not $app.WaitForExit(10000)) { throw 'Kibo did not exit after quit' }
  if (Get-Process -Name 'gdbus' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($installDir, [System.StringComparison]::OrdinalIgnoreCase) }) {
    throw 'gdbus helper process remains after quit'
  }

  # Start again and uninstall while the instance is running. Only
  # the tray instance can be stopped by the installer; without a
  # tray, quit first and then verify the uninstaller cleans up.
  $app = Start-Minimized 'kibo-uninstall'
  if ($script:trayActive) {
    if ([AppWindow]::VisibleWindows($app.Id) -ne 0) { throw 'keyboard window is visible before uninstall' }
  } else {
    if (-not (Wait-Condition { [AppWindow]::VisibleWindows($app.Id) -gt 0 } 5)) { throw 'keyboard window is not visible before uninstall' }
    $code = Invoke-Timeout $exe @('quit') 15
    if ($code -ne 0) { throw "quit command failed: $code" }
    if (-not $app.WaitForExit(10000)) { throw 'Kibo did not exit after quit' }
    $app = $null
  }
  $code = Invoke-Timeout $uninstaller @('/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-') 90
  if ($code -ne 0) { throw "uninstaller failed: $code" }
  if ($script:trayActive -and -not (Wait-Condition { $app.HasExited } 15)) { throw 'uninstaller did not stop the running tray instance' }
  if (-not (Wait-Condition { -not (Test-Path $installDir) } 20)) { throw 'install directory remains after uninstall' }
  if (Test-Path $startMenu) { throw 'Start Menu shortcut remains after uninstall' }
  if (Get-ItemProperty -Path $runKey -Name 'Kibo' -ErrorAction SilentlyContinue) { throw 'autostart entry remains after uninstall' }
} finally {
  if ($app -and -not $app.HasExited) { try { $app.Kill() } catch {} }
  if ((Test-Path $uninstaller) -and (Test-Path $exe)) {
    try {
      $cleanup = Start-Process -FilePath $uninstaller -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART','/SP-' -PassThru
      [void]$cleanup.WaitForExit(60000)
    } catch {}
  }
}
