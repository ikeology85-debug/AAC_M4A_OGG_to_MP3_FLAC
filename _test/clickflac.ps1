$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class FC {
 [StructLayout(LayoutKind.Sequential)] public struct MI { public int dx, dy; public uint md, fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct KI { public ushort vk, sc; public uint fl, tm; public UIntPtr ex; }
 [StructLayout(LayoutKind.Sequential)] public struct INPUT {
   public uint type;
   public U u;
   [StructLayout(LayoutKind.Explicit)]
   public struct U { [FieldOffset(0)] public MI mi; [FieldOffset(0)] public KI ki; }
 }
 [DllImport("user32.dll")] public static extern uint SendInput(uint n, ref INPUT p, int cb);
 public static void ClickAt(int x, int y, bool ctrl) {
   int nx = (int)(x * 65535 / 1920.0); int ny = (int)(y * 65535 / 1080.0);
   INPUT i = new INPUT();
   if (ctrl) {
     i.type = 1; i.u.ki.vk = 0x11; i.u.ki.fl = 0;
     SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
     System.Threading.Thread.Sleep(60);
   }
   i = new INPUT();
   i.type = 0; i.u.mi.dx = nx; i.u.mi.dy = ny; i.u.mi.fl = 0x8001;
   SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
   System.Threading.Thread.Sleep(120);
   i.u.mi.fl = 0x8002;
   SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
   System.Threading.Thread.Sleep(60);
   i.u.mi.fl = 0x8004;
   SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
   System.Threading.Thread.Sleep(60);
   if (ctrl) {
     i = new INPUT();
     i.type = 1; i.u.ki.vk = 0x11; i.u.ki.fl = 2;
     SendInput(1, ref i, Marshal.SizeOf(typeof(INPUT)));
   }
 }
}
'@

$logPath = ".\target\release\audio-convert.log"

# Popup currently at (1357,241): FLAC button center = (px+170, py+109)
$last = Select-String -Path $logPath -Pattern '\((\d+),(\d+)\) ' -Encoding UTF8 | Select-Object -Last 1
if ($last) {
  $px = [int]$last.Matches[0].Groups[1].Value
  $py = [int]$last.Matches[0].Groups[2].Value
  Write-Host "Popup at ($px,$py); click FLAC at ($($px+170), $($py+109))"
  [FC]::ClickAt($px + 170, $py + 109, $false)
} else {
  Write-Host "No popup line found; clicking default spot"
  [FC]::ClickAt(1527, 350, $false)
}

Start-Sleep -Seconds 8
Write-Host "--- LOG AFTER FLAC CLICK ---"
Get-Content $logPath -Tail 6 -Encoding UTF8
Write-Host ("real_test.flac exists: " + (Test-Path ".\_test\real_test.flac"))