$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FW {
 public delegate bool EnumProc(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
 [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 public struct RECT { public int left, top, right, bottom; }
}
'@

Write-Host ("Service running: " + [bool](Get-Process audio-convert -ErrorAction SilentlyContinue))
Write-Host ("Foreground HWND: " + [FW]::GetForegroundWindow().ToInt64())
$found = $false
$cb = [FW+EnumProc]{ param($h,$l)
  $sb = New-Object System.Text.StringBuilder 256
  [FW]::GetClassName($h, $sb, 256) | Out-Null
  if ($sb.ToString() -eq 'AudioConvertPopup') {
    $r = New-Object FW+RECT
    [FW]::GetWindowRect($h, [ref]$r) | Out-Null
    Write-Host ("POPUP HWND=" + $h.ToInt64() + " visible=" + [FW]::IsWindowVisible($h) + " rect=(" + $r.left + "," + $r.top + ")-(" + $r.right + "," + $r.bottom + ")")
    $script:found = $true
  }
  return $true
}
[FW]::EnumWindows($cb, [IntPtr]::Zero) | Out-Null
if (-not $found) { Write-Host "POPUP WINDOW NOT FOUND" }