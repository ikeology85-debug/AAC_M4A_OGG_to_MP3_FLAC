$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FE4 {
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

$exp = [IntPtr]930764
$fx = 1780; $fy = 510

[FE4]::EnsureForeground($exp) | Out-Null
Start-Sleep -Milliseconds 150
[FE4]::CtrlClick($fx, $fy)

$popup = [IntPtr]::Zero
for ($w = 0; $w -lt 15; $w++) {
  Start-Sleep -Milliseconds 400
  $popup = [FE4]::FindPopup()
  if ($popup -ne [IntPtr]::Zero) { break }
}
if ($popup -eq [IntPtr]::Zero) { Write-Host "POPUP NEVER APPEARED"; Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8; exit 1 }
Write-Host "Popup found: HWND=$($popup.ToInt64())"

$r = New-Object FE4+RECT
[FE4]::GetWindowRect($popup, [ref]$r) | Out-Null
$bx = $r.left + 170; $by = $r.top + 109
Write-Host "Popup rect: ($($r.left),$($r.top))-($($r.right),$($r.bottom)); click FLAC at ($bx,$by)"
Start-Sleep -Milliseconds 250
[FE4]::Click($bx, $by)

Start-Sleep -Seconds 8
Write-Host "--- LOG TAIL ---"
Get-Content ".\target\release\audio-convert.log" -Tail 7 -Encoding UTF8
$flacs = @(Get-ChildItem "_test" -Filter "*.flac" | Sort-Object LastWriteTime -Descending)
Write-Host ("flac count: " + $flacs.Count)
if ($flacs.Count -gt 0) {
  $f = $flacs[0]
  Write-Host ("newest flac: " + $f.Name + " size=" + $f.Length + " modified=" + $f.LastWriteTime)
}