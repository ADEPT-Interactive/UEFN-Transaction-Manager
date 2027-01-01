# Observe only windows from benchmark PIDs. No input, global tree crawl, or screen recording.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$null=[System.Windows.Automation.AutomationElement]::RootElement
$all=[System.Windows.Automation.Condition]::TrueCondition
$scope=[System.Windows.Automation.TreeScope]::Descendants
function Write-UtmBenchEvent([string]$Name,[int]$ProcessId,[string]$Detail='') {
    $stamp=[Diagnostics.Stopwatch]::GetTimestamp()/[double][Diagnostics.Stopwatch]::Frequency
    [Console]::WriteLine((@{kind=$Name;id=$ProcessId;time=$stamp;detail=$Detail}|ConvertTo-Json -Compress))
}
Write-UtmBenchEvent 'observer' $PID
while ($line=[Console]::ReadLine()) {
    $proc=Get-Process -Id ([int]$line)
    if ($proc.ProcessName -notin 'utm-desktop','UEFN Transaction Manager') {throw 'Unexpected observer target'}
    $timer=[Diagnostics.Stopwatch]::StartNew()
    $visible=$false
    $found=$false
    $nodeCount=0
    while ($timer.Elapsed.TotalSeconds -lt 28) {
        if($proc.HasExited){break}
        $proc.Refresh()
        $h=$proc.MainWindowHandle
        if ($h -ne [IntPtr]::Zero) {
            try {
                $root=[System.Windows.Automation.AutomationElement]::FromHandle($h)
                if (!$root -or $root.Current.ProcessId -ne $proc.Id) {Start-Sleep -Milliseconds 38; continue}
                $bounds=$root.Current.BoundingRectangle
                if ($root.Current.IsOffscreen -or $bounds.Width -lt 400 -or $bounds.Height -lt 300) {
                    Start-Sleep -Milliseconds 38
                    continue
                }
                if (!$visible) {
                    $visible=$true
                    Write-UtmBenchEvent 'visible' $proc.Id
                }
                $list=$root.FindAll($scope,$all)
                $nodeCount=$list.Count
                foreach($node in $list) {
                    if (([string]$node.Current.Name).Contains('VIP "Pass" {1}') -and !$node.Current.IsOffscreen -and $node.Current.BoundingRectangle.Width -gt 0 -and $node.Current.BoundingRectangle.Height -gt 0) {
                        Write-UtmBenchEvent 'catalog' $proc.Id ([string]$nodeCount)
                        $found=$true
                        break
                    }
                }
            } catch [System.Windows.Automation.ElementNotAvailableException] {}
              catch [System.Runtime.InteropServices.COMException] {}
            if ($found) {break}
        }
        Start-Sleep -Milliseconds 38
    }
    if (!$found) {Write-UtmBenchEvent 'timeout' $proc.Id ([string]$nodeCount)}
    $proc.Dispose()
}
