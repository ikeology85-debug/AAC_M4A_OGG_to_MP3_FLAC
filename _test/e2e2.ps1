$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Get-Process audio-convert -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
$p = Start-Process -FilePath ".\target\release\audio-convert.exe" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
Write-Host "Service PID=$($p.Id) running=$(-not $p.HasExited)"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FE {
 public delegate bool EnumProc(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
 [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
 [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int ht, bool rep);
 [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool att);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
 public struct RECT { public int left, top, right, bottom; }
 [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint md, fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk, sc; public uint fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct INPUT {
   public uint type;
   public U u;
   [StructLayout(LayoutKind.Explicit)]
   public struct U { [FieldOffset(0)] public MI mi; [FieldOffset(0)] public KI ki; }
 }
 [DllImport("user32.dll")] public static extern uint SendInput(uint n, ref INPUT p, int cb);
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
 public static void Send(uint t, MI mi, KI ki) {
   INPUT i = new INPUT();
   i.type = t; i.u.mi = mi; i.u.ki = ki;
   SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
 }
 public static void CtrlClick(int x, int y) {
   int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
   MI m = new MI(); KI k = new KI();
   k.vk = 0x11; k.fl = 0; Send(1, m, k);
   System.Threading.Thread.Sleep(60);
   m.dx = nx; m.dy = ny; m.fl = 0x8001; Send(0, m, k);
   System.Threading.Thread.Sleep(120);
   m.fl = 0x8002; Send(0, m, k);
   System.Threading.Thread.Sleep(60);
   m.fl = 0x8004; Send(0, m, k);
   System.Threading.Thread.Sleep(60);
   k.fl = 2; Send(1, m, k);
 }
 public static void Click(int x, int y) {
   int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
   MI m = new MI();
   m.dx = nx; m.dy = ny; m.fl = 0x8001; Send(0, m, new KI());
   System.Threading.Thread.Sleep(120);
   m.fl = 0x8002; Send(0, m, new KI());
   System.Threading.Thread.Sleep(60);
   m.fl = 0x8004; Send(0, m, new KI());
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
$logPath = ".\target\release\audio-convert.log"

# 1. Trigger gesture with retries until popup window exists
$popup = [IntPtr]::Zero
for ($attempt = 1; $attempt -le 4; $attempt++) {
  [FE]::EnsureForeground($exp) | Out-Null
  Start-Sleep -Milliseconds 200
  [FE]::CtrlClick(1350, 218)
  for ($w = 0; $w -lt 8; $w++) {
    Start-Sleep -Milliseconds 400
    $popup = [FE]::FindPopup()
    if ($popup -ne [IntPtr]::Zero) { break }
  }
  if ($popup -ne [IntPtr]::Zero) { Write-Host "Popup found on attempt $attempt (HWND=$($popup.ToInt64()))"; break }
  Write-Host "attempt ${attempt}: no popup yet"
}
if ($popup -eq [IntPtr]::Zero) { Write-Host "POPUP NEVER APPEARED"; exit 1 }

# 2. Get popup rect, click FLAC button (client 170,109 -> screen)
$r = New-Object FE+RECT
[FE]::GetWindowRect($popup, [ref]$r) | Out-Null
Write-Host "Popup rect: ($($r.left),$($r.top))-($($r.right),$($r.bottom))"
Start-Sleep -Milliseconds 300
[FE]::Click($r.left + 170, $r.top + 109)
Write-Host "FLAC button clicked at ($($r.left + 170), $($r.top + 109))"

# 3. Wait and verify
Start-Sleep -Seconds 8
Write-Host "--- LOG TAIL ---"
Get-Content $logPath -Tail 6 -Encoding UTF8
Write-Host ("real_test.flac exists: " + (Test-Path ".\_test\real_test.flac"))
if (Test-Path ".\_test\real_test.flac") {
  $f = Get-Item ".\_test\real_test.flac"
  Write-Host ("flac size: " + $f.Length + " bytes")
}