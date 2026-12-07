$ErrorActionPreference = 'Continue'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$out = @()
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, "CabinetWClass")
$wins = $root.FindAll([System.Windows.Automation.TreeScope]::Children, $cond)
$out += "Explorer windows found: $($wins.Count)"
function Dump($el, $depth) {
    if ($null -eq $el) { return }
    $pad = '  ' * $depth
    $ct = $el.Current.ControlType.ProgrammaticName
    $nm = $el.Current.Name
    $aid = $el.Current.AutomationId
    $cl = $el.Current.ClassName
    $line = "$pad[$ct] Name='$nm' AutoID='$aid' Class='$cl'"
    $script:out += $line
}
foreach ($w in $wins) {
    $out += "=== WINDOW Name='$($w.Current.Name)' Class='$($w.Current.ClassName)' ==="
    # limit depth
    $stack = New-Object System.Collections.Stack
    $stack.Push(@($w, 0))
    $count = 0
    while ($stack.Count -gt 0 -and $count -lt 400) {
        $pair = $stack.Pop()
        $el = $pair[0]; $depth = $pair[1]
        Dump $el $depth
        $count++
        if ($depth -lt 6) {
            try {
                $children = $el.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
                foreach ($c in $children) { $stack.Push(@($c, $depth + 1)) }
            } catch {}
        }
    }
    $out += "dumped $count elements"
}
$out | Out-File -Encoding utf8 'd:\GitHub\M4A_OGG to FLAC\_uia_probe.txt'