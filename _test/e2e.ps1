$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Get-Process audio-convert -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$p = Start-Process -FilePath ".\target\release\audio-convert.exe" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
Write-Host "Service PID=$($p.Id) running=$(-not $p.HasExited)"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class F8 {
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint c, UIntPtr e);
 [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
 [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int ht, bool rep);
 [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool att);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 public struct RECT { public int left, top, right, bottom; }
 public static void Focus(IntPtr h) {
   IntPtr fg = GetForegroundWindow(); uint pid;
   uint fgt = GetWindowThreadProcessId(fg, out pid);
   uint cur = GetCurrentThreadId();
   AttachThreadInput(cur, fgt, true); SetForegroundWindow(h); AttachThreadInput(cur, fgt, false);
 }
 public static bool EnsureForeground(IntPtr h) {
   RECT r; GetWindowRect(h, out r);
   if (r.left < -10000) { ShowWindow(h, 9); MoveWindow(h, 1160, 40, 740, 620, true); }
   for (int i = 0; i < 8; i++) {
     Focus(h);
     if (GetForegroundWindow() == h) return true;
     System.Threading.Thread.Sleep(150);
   }
   return GetForegroundWindow() == h;
 }
}
'@

$exp = [IntPtr]1515628
function CtrlClick($x, $y) {
  $nx = [int]($x * 65535 / 1920); $ny = [int]($y * 65535 / 1080)
  [F8]::mouse_event(0x8001, $nx, $ny, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 150
  [F8]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [F8]::mouse_event(0x8002, $nx, $ny, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 90
  [F8]::mouse_event(0x8004, $nx, $ny, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [F8]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)
}

$logPath = ".\target\release\audio-convert.log"

$ok = [F8]::EnsureForeground($exp)
Write-Host "Explorer foreground ensured: $ok"

# Жест с повтором: ждём увеличения числа строк «ЖЕСТ» в логе
$before = @(Get-Content $logPath -Encoding UTF8 | Where-Object { $_ -match 'ЖЕСТ' }).Count
for ($attempt = 1; $attempt -le 3; $attempt++) {
  [F8]::EnsureForeground($exp) | Out-Null
  Start-Sleep -Milliseconds 150
  CtrlClick 1350 218
  $found = $false
  for ($w = 0; $w -lt 10; $w++) {
    Start-Sleep -Milliseconds 400
    $now = @(Get-Content $logPath -Encoding UTF8 | Where-Object { $_ -match 'ЖЕСТ' }).Count
    if ($now -gt $before) { $found = $true; break }
  }
  Write-Host "attempt $attempt done, gesture logged: $found"
  if ($found) { break }
}

Start-Sleep -Seconds 2
Write-Host "--- LOG AFTER GESTURE ---"
Get-Content $logPath -Tail 5 -Encoding UTF8

$m = Select-String -Path ".\target\release\audio-convert.log" -Pattern 'попап показан в \((\d+),(\d+)\)' | Select-Object -Last 1
if (-not $m) { Write-Host "POPUP NOT FOUND IN LOG"; exit 1 }
$px = [int]$m.Matches[0].Groups[1].Value
$py = [int]$m.Matches[0].Groups[2].Value
$bx = $px + 170; $by = $py + 109
Write-Host "Popup at ($px,$py); clicking FLAC button at ($bx,$by)"

$nxb = [int]($bx * 65535 / 1920); $nyb = [int]($by * 65535 / 1080)
[F8]::mouse_event(0x8001, $nxb, $nyb, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 150
[F8]::mouse_event(0x8002, $nxb, $nyb, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 90
[F8]::mouse_event(0x8004, $nxb, $nyb, 0, [UIntPtr]::Zero)
Start-Sleep -Seconds 8

Write-Host "--- LOG AFTER FLAC CLICK ---"
Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8
Write-Host ("real_test.flac exists: " + (Test-Path ".\_test\real_test.flac"))