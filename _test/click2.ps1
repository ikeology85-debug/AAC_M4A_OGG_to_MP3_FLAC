$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Get-Process audio-convert -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
$p = Start-Process -FilePath ".\target\release\audio-convert.exe" -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 2
Write-Host "Service PID=$($p.Id)"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class FG2 {
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool att);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
 [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint md, fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk, sc; public uint fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct INPUT {
   public uint type; public U u;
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
 public static void Send(uint t, MI mi, KI ki) {
   INPUT i = new INPUT(); i.type = t; i.u.mi = mi; i.u.ki = ki;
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
}
'@

$exp = [IntPtr]1515628
[FG2]::Focus($exp)
Start-Sleep -Milliseconds 300
Write-Host ("Foreground: " + [FG2]::GetForegroundWindow().ToInt64())
[FG2]::CtrlClick(1350, 218)
Start-Sleep -Seconds 3
Write-Host "--- LOG ---"
Get-Content ".\target\release\audio-convert.log" -Tail 6 -Encoding UTF8