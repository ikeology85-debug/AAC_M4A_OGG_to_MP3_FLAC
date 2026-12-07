$ErrorActionPreference = 'Stop'
Set-Location "D:\GitHub\M4A_OGG to FLAC"

# 1. Open _test folder in Explorer
Start-Process explorer.exe "D:\GitHub\M4A_OGG to FLAC\_test"
Start-Sleep -Seconds 3

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
using System.Text;
public class FO {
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
 public struct RECT { public int left, top, right, bottom; }
 public static void Focus(IntPtr h) {
   IntPtr fg = GetForegroundWindow(); uint pid;
   uint fgt = GetWindowThreadProcessId(fg, out pid);
   uint cur = GetCurrentThreadId();
   AttachThreadInput(cur, fgt, true); SetForegroundWindow(h); AttachThreadInput(cur, fgt, false);
 }
}
'@

# 2. Find the _test window (title starts with "_test")
$target = [IntPtr]::Zero
$cb = [FO+EnumProc]{ param($h,$l)
  $cn = New-Object System.Text.StringBuilder 256
  [FO]::GetClassName($h, $cn, 256) | Out-Null
  if ($cn.ToString() -eq 'CabinetWClass') {
    $wt = New-Object System.Text.StringBuilder 256
    [FO]::GetWindowText($h, $wt, 256) | Out-Null
    if ($wt.ToString() -like '_test*') { $script:target = $h; return $false }
  }
  return $true
}
[FO]::EnumWindows($cb, [IntPtr]::Zero) | Out-Null
if ($target -eq [IntPtr]::Zero) { Write-Host "NO _test WINDOW FOUND"; exit 1 }
Write-Host "_test window HWND=$($target.ToInt64())"

# 3. Move to test area and focus
[FO]::MoveWindow($target, 1160, 40, 740, 620, $true) | Out-Null
Start-Sleep -Milliseconds 400
for ($i = 0; $i -lt 6; $i++) {
  [FO]::Focus($target)
  if ([FO]::GetForegroundWindow() -eq $target) { Write-Host "Focused OK"; break }
  Start-Sleep -Milliseconds 200
}
Write-Host ("Foreground now: " + [FO]::GetForegroundWindow().ToInt64())