$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class FT {
 [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint md, fl, tm; public UIntPtr ex; }
 [DllImport("user32.dll")] public static extern uint SendInput(uint n, ref MI p, int cb);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint c, UIntPtr e);
 public static uint TestSendInputClick(int x, int y) {
   int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
   uint r1 = SendInput(1, mk(nx, ny, 0x8001), Marshal.SizeOf(typeof(MI)));
   System.Threading.Thread.Sleep(100);
   uint r2 = SendInput(1, mk(nx, ny, 0x8002), Marshal.SizeOf(typeof(MI)));
   System.Threading.Thread.Sleep(60);
   uint r3 = SendInput(1, mk(nx, ny, 0x8004), Marshal.SizeOf(typeof(MI)));
   return (r1 & 0xFFFF) * 1000000 + (r2 & 0xFFFF) * 1000 + (r3 & 0xFFFF);
 }
 static GCHandle _h;
 static ref MI mk(int nx, int ny, uint fl) {
   MI m = new MI(); m.dx = nx; m.dy = ny; m.fl = fl;
   _h = GCHandle.Alloc(m, GCHandleType.Pinned);
   return ref Unsafe.AsRef<MI>(_h.AddrOfPinnedObject());
 }
}
'@ -ReferencedAssemblies System.Runtime

Write-Host "SendInput result codes: $([FT]::TestSendInputClick(500, 500))"
Start-Sleep -Milliseconds 500

# И для сравнения — классический mouse_event
$nx = [int](500 * 65535 / 1920); $ny = [int](500 * 65535 / 1080)
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class ME {
 [DllImport("user32.dll")] public static extern void mouse_event(uint f, int dx, int dy, uint c, UIntPtr e);
}
'@
[ME]::mouse_event(0x8001, $nx, $ny, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 100
[ME]::mouse_event(0x8002, $nx, $ny, 0, [UIntPtr]::Zero)
Start-Sleep -Milliseconds 60
[ME]::mouse_event(0x8004, $nx, $ny, 0, [UIntPtr]::Zero)
Start-Sleep -Seconds 2

Get-Content ".\target\release\audio-convert.log" -Tail 5 -Encoding UTF8