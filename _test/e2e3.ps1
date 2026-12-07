$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Get-Process audio-convert -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
$p = Start-Process -FilePath ".\target\release\audio-convert.exe" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
Write-Host "Service PID=$($p.Id)"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FE3 {
 public delegate bool EnumProc(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
 [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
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
}
'@

$exp = [IntPtr]1515628
$popup = [IntPtr]::Zero
for ($attempt = 1; $attempt -le 5; $attempt++) {
  [FE3]::EnsureForeground($exp) | Out-Null
  Start-Sleep -Milliseconds 150
  [FE3]::CtrlClick(1350, 218)
  for ($w = 0; $w -lt 8; $w++) {
    Start-Sleep -Milliseconds 400
    $popup = [FE3]::FindPopup()
    if ($popup -ne [IntPtr]::Zero) { break }
  }
  if ($popup -ne [IntPtr]::Zero) { Write-Host "Popup found on attempt $attempt (HWND=$($popup.ToInt64()))"; break }
  Write-Host "attempt ${attempt}: no popup yet"
}
if ($popup -eq [IntPtr]::Zero) { Write-Host "POPUP NEVER APPEARED"; Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8; exit 1 }

$r = New-Object FE3+RECT
[FE3]::GetWindowRect($popup, [ref]$r) | Out-Null
$bx = $r.left + 170; $by = $r.top + 109
Write-Host "Popup rect: ($($r.left),$($r.top))-($($r.right),$($r.bottom)); clicking FLAC at ($bx,$by)"
Start-Sleep -Milliseconds 250
[FE3]::Click($bx, $by)

Start-Sleep -Seconds 8
Write-Host "--- LOG TAIL ---"
Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8
$ok = Test-Path ".\_test\real_test.flac"
Write-Host ("real_test.flac exists: $ok")
if ($ok) { Write-Host ("flac size: " + (Get-Item ".\_test\real_test.flac").Length + " bytes") }