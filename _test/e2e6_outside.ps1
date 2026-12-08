$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FE6 {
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

# 1. Open _test in Explorer, fix its position
Start-Process explorer.exe "D:\GitHub\M4A_OGG to FLAC\_test"
Start-Sleep -Seconds 3
$exp = [FE6]::FindExp()
if ($exp -eq [IntPtr]::Zero) { Write-Host "NO EXPLORER WINDOW"; exit 1 }
[FE6]::MoveWindow($exp, 1160, 40, 740, 620, $true) | Out-Null
Start-Sleep -Milliseconds 500
[FE6]::EnsureForeground($exp) | Out-Null
Write-Host "explorer hwnd=$($exp.ToInt64())"

# 2. Scan for .m4a item
$scanfile = Join-Path $env:TEMP "scan_outside.txt"
& ".\target\release\audio-convert.exe" --scan 1180 90 1880 640 24 | Out-File $scanfile -Encoding utf8
$hit = Select-String -Path $scanfile -Pattern '\.m4a' | Select-Object -First 1
if (-not $hit) { Write-Host "NO M4A ITEM FOUND"; Get-Content $scanfile | Select-Object -First 20; exit 1 }
if ($hit.Line -match 'SCAN (\d+) (\d+)') {
  $cx = [int]$Matches[1]; $cy = [int]$Matches[2]
  Write-Host "m4a hit at ($cx,$cy)"
} else { Write-Host "BAD SCAN LINE"; exit 1 }

# 3. CTRL+click -> popup must appear
[FE6]::CtrlClick($cx, $cy)
$popup = [IntPtr]::Zero
for ($w = 0; $w -lt 15; $w++) {
  Start-Sleep -Milliseconds 400
  $popup = [FE6]::FindPopup()
  if ($popup -ne [IntPtr]::Zero) { break }
}
if ($popup -eq [IntPtr]::Zero) { Write-Host "POPUP NEVER APPEARED"; Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8; exit 1 }
Write-Host "popup found: $($popup.ToInt64())"

# 4. Click far outside the popup (bottom-left of desktop)
Start-Sleep -Milliseconds 400
[FE6]::Click(150, 950)
Start-Sleep -Milliseconds 800
$popup2 = [FE6]::FindPopup()
if ($popup2 -eq [IntPtr]::Zero) { Write-Host "OUTSIDE-CLICK OK: popup closed" } else { Write-Host "OUTSIDE-CLICK FAIL: popup still open" }

# 5. Sanity: popup can be reopened and Cancel still works inside
[FE6]::EnsureForeground($exp) | Out-Null
Start-Sleep -Milliseconds 300
[FE6]::CtrlClick($cx, $cy)
$popup3 = [IntPtr]::Zero
for ($w = 0; $w -lt 15; $w++) {
  Start-Sleep -Milliseconds 400
  $popup3 = [FE6]::FindPopup()
  if ($popup3 -ne [IntPtr]::Zero) { break }
}
if ($popup3 -eq [IntPtr]::Zero) { Write-Host "REOPEN FAIL"; exit 1 }
$r3 = New-Object FE6+RECT
[FE6]::GetWindowRect($popup3, [ref]$r3) | Out-Null
Start-Sleep -Milliseconds 300
[FE6]::Click($r3.left + 170, $r3.top + 193)
Start-Sleep -Milliseconds 800
$popup4 = [FE6]::FindPopup()
if ($popup4 -eq [IntPtr]::Zero) { Write-Host "CANCEL OK: popup closed" } else { Write-Host "CANCEL FAIL: popup still open" }