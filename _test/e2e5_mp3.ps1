$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FE5 {
 public delegate bool EnumProc(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
 [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int ht, bool rep);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool att);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint c, UIntPtr e);
 [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
 public struct RECT { public int left, top, right, bottom; }
 public static void Focus(IntPtr h) {
  IntPtr fg = GetForegroundWindow(); uint pid;
  uint fgt = GetWindowThreadProcessId(fg, out pid);
  uint cur = GetCurrentThreadId();
  AttachThreadInput(cur, fgt, true); SetForegroundWindow(h); AttachThreadInput(cur, fgt, false);
 }
 public static bool EnsureForeground(IntPtr h) {
  for (int i = 0; i < 6; i++) {
   Focus(h);
   if (GetForegroundWindow() == h) return true;
   System.Threading.Thread.Sleep(150);
  }
  return GetForegroundWindow() == h;
 }
 public static void CtrlClick(int x, int y) {
  int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
  mouse_event(0x8001, nx, ny, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(150);
  keybd_event(0x11, 0, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(60);
  mouse_event(0x8002, nx, ny, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(90);
  mouse_event(0x8004, nx, ny, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(60);
  keybd_event(0x11, 0, 2, UIntPtr.Zero);
 }
 public static void Click(int x, int y) {
  int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
  mouse_event(0x8001, nx, ny, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(150);
  mouse_event(0x8002, nx, ny, 0, UIntPtr.Zero);
  System.Threading.Thread.Sleep(90);
  mouse_event(0x8004, nx, ny, 0, UIntPtr.Zero);
 }
 public static IntPtr FindPopup() {
  IntPtr result = IntPtr.Zero;
  EnumProc cb = delegate(IntPtr h, IntPtr l) {
   StringBuilder sb = new StringBuilder(256);
   GetClassName(h, sb, 256);
   if (sb.ToString() == "AudioConvertPopup") { result = h; return false; }
   return true;
  };
  EnumWindows(cb, IntPtr.Zero);
  return result;
 }
 public static IntPtr FindExp() {
  IntPtr result = IntPtr.Zero;
  EnumProc cb = delegate(IntPtr h, IntPtr l) {
   StringBuilder cn = new StringBuilder(256);
   GetClassName(h, cn, 256);
   if (cn.ToString() == "CabinetWClass") {
    StringBuilder wt = new StringBuilder(256);
    GetWindowText(h, wt, 256);
    if (wt.ToString().StartsWith("_test")) { result = h; return false; }
   }
   return true;
  };
  EnumWindows(cb, IntPtr.Zero);
  return result;
 }
}
'@

# 0. Remember mp3 count before
$mp3before = @(Get-ChildItem "_test" -Filter "*.mp3" -ErrorAction SilentlyContinue).Count
Write-Host "mp3 before: $mp3before"

# 1. Open _test in Explorer (reuse or new window)
Start-Process explorer.exe "D:\GitHub\M4A_OGG to FLAC\_test"
Start-Sleep -Seconds 3
$exp = [FE5]::FindExp()
if ($exp -eq [IntPtr]::Zero) { Write-Host "NO EXPLORER WINDOW"; exit 1 }
[FE5]::MoveWindow($exp, 1160, 40, 740, 620, $true) | Out-Null
Start-Sleep -Milliseconds 500
[FE5]::EnsureForeground($exp) | Out-Null
Write-Host "explorer hwnd=$($exp.ToInt64())"

# 2. Scan region for an item with .m4a in name
$scanfile = Join-Path $env:TEMP "scan_mp3.txt"
& ".\target\release\audio-convert.exe" --scan 1180 90 1880 640 24 | Out-File $scanfile -Encoding utf8
$hit = Select-String -Path $scanfile -Pattern '\.m4a' | Select-Object -First 1
if (-not $hit) { Write-Host "NO M4A ITEM FOUND IN SCAN"; Get-Content $scanfile | Select-Object -First 20; exit 1 }
if ($hit.Line -match 'SCAN (\d+) (\d+)') {
  $cx = [int]$Matches[1]; $cy = [int]$Matches[2]
  Write-Host "m4a hit at ($cx,$cy): $($hit.Line)"
} else { Write-Host "BAD SCAN LINE: $($hit.Line)"; exit 1 }

# 3. CTRL+click -> popup
[FE5]::CtrlClick($cx, $cy)
$popup = [IntPtr]::Zero
for ($w = 0; $w -lt 15; $w++) {
  Start-Sleep -Milliseconds 400
  $popup = [FE5]::FindPopup()
  if ($popup -ne [IntPtr]::Zero) { break }
}
if ($popup -eq [IntPtr]::Zero) { Write-Host "POPUP NEVER APPEARED"; Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8; exit 1 }
Write-Host "popup found: $($popup.ToInt64())"

# 4. Click MP3 button (offset y=151 inside 340x224 popup)
$r = New-Object FE5+RECT
[FE5]::GetWindowRect($popup, [ref]$r) | Out-Null
Write-Host "popup rect: ($($r.left),$($r.top))-($($r.right),$($r.bottom))"
Start-Sleep -Milliseconds 300
[FE5]::Click($r.left + 170, $r.top + 151)

# 5. Wait for conversion
Start-Sleep -Seconds 10
$mp3after = @(Get-ChildItem "_test" -Filter "*.mp3" -ErrorAction SilentlyContinue)
Write-Host "mp3 after: $($mp3after.Count)"
if ($mp3after.Count -gt 0) {
  $f = $mp3after | Sort-Object LastWriteTime -Descending | Select-Object -First 1
  Write-Host "newest mp3: $($f.Name) size=$($f.Length) time=$($f.LastWriteTime)"
}
Write-Host "--- LOG TAIL ---"
Get-Content ".\target\release\audio-convert.log" -Tail 5 -Encoding UTF8

# 6. Click Cancel (offset y=193) while popup is still open
$popup2 = [FE5]::FindPopup()
if ($popup2 -eq [IntPtr]::Zero) { Write-Host "POPUP ALREADY CLOSED (unexpected)"; exit 1 }
$r2 = New-Object FE5+RECT
[FE5]::GetWindowRect($popup2, [ref]$r2) | Out-Null
Start-Sleep -Milliseconds 300
[FE5]::Click($r2.left + 170, $r2.top + 193)
Start-Sleep -Milliseconds 800
$popup3 = [FE5]::FindPopup()
if ($popup3 -eq [IntPtr]::Zero) { Write-Host "CANCEL OK: popup closed" } else { Write-Host "CANCEL FAIL: popup still open" }