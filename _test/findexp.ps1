$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FW2 {
 public delegate bool EnumProc(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
 [DllImport("user32.dll")] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 public struct RECT { public int left, top, right, bottom; }
}
'@

Write-Host ("Foreground HWND: " + [FW2]::GetForegroundWindow().ToInt64())
$cb = [FW2+EnumProc]{ param($h,$l)
  $cn = New-Object System.Text.StringBuilder 256
  [FW2]::GetClassName($h, $cn, 256) | Out-Null
  if ($cn.ToString() -in @('CabinetWClass','ExploreWClass')) {
    $wt = New-Object System.Text.StringBuilder 256
    [FW2]::GetWindowText($h, $wt, 256) | Out-Null
    $r = New-Object FW2+RECT
    [FW2]::GetWindowRect($h, [ref]$r) | Out-Null
    Write-Host ("Explorer HWND=$($h.ToInt64()) visible=$([FW2]::IsWindowVisible($h)) title=[$($wt.ToString())] rect=($($r.left),$($r.top))-($($r.right),$($r.bottom))")
  }
  return $true
}
[FW2]::EnumWindows($cb, [IntPtr]::Zero) | Out-Null