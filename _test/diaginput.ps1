$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FD {
 [DllImport("user32.dll")] public static extern bool GetCursorPos(out P p);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
 [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint md, fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct INPUT {
   public uint type;
   public U u;
   [StructLayout(LayoutKind.Explicit)]
   public struct U { [FieldOffset(0)] public MI mi; }
 }
 [DllImport("user32.dll")] public static extern uint SendInput(uint n, ref INPUT p, int cb);
 [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint acc, bool inh, uint pid);
 [DllImport("kernel32.dll")] public static extern bool QueryFullProcessImageName(IntPtr h, uint fl, StringBuilder s, ref uint sz);
 public static string FgProc() {
   IntPtr h = GetForegroundWindow(); uint pid;
   GetWindowThreadProcessId(h, out pid);
   IntPtr pr = OpenProcess(0x1000, false, pid);
   if (pr == IntPtr.Zero) return "pid=" + pid + " (open denied)";
   StringBuilder sb = new StringBuilder(512); uint sz = 512;
   QueryFullProcessImageName(pr, 0, sb, ref sz);
   return pid + " " + sb.ToString();
 }
 public static uint TryMove(int x, int y) {
   int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
   INPUT i = new INPUT();
   i.type = 0; i.u.mi.dx = nx; i.u.mi.dy = ny; i.u.mi.fl = 0x8001;
   return SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
 }
}
'@

$p0 = New-Object FD+P
[FD]::GetCursorPos([ref]$p0) | Out-Null
Write-Host "Cursor before: ($($p0.x),$($p0.y))"
Write-Host "Foreground process: $([FD]::FgProc())"
$n = [FD]::TryMove(960, 540)
Start-Sleep -Milliseconds 300
$p1 = New-Object FD+P
[FD]::GetCursorPos([ref]$p1) | Out-Null
Write-Host "SendInput returned: $n"
Write-Host "Cursor after move to (960,540): ($($p1.x),$($p1.y))"