param([int]$LegacyPid,[string]$Path,[string]$Choice,[string]$Expected)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class UTMFixtureDialog {
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr command, IntPtr data);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
}
'@
$proc=Get-Process -Id $LegacyPid
$root=([IO.DirectoryInfo]$Path)
$prefix=[IO.Path]::GetFullPath($env:TEMP).TrimEnd('\')
$cmd=(Get-CimInstance Win32_Process -Filter "ProcessId=$LegacyPid").CommandLine
if($root.Parent.FullName -ne $prefix -or $root.Name -notlike 'utm-compare-*' -or
    !(Test-Path -LiteralPath (Join-Path $root.FullName 'DISPOSABLE-UTM-TEST')) -or
    !$proc.Path.StartsWith($root.FullName+'\',[StringComparison]::OrdinalIgnoreCase) -or
    $proc.ProcessName -ne 'UEFN Transaction Manager' -or !$cmd.Contains('--user-data-dir='+$root.FullName+'\state\data') -or
    !$cmd.Contains($root.FullName+'\state\Aurora\Aurora.uefnproject')){throw 'Unexpected client'}
$predicate=[System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ProcessIdProperty,$proc.Id)
$desktop=[System.Windows.Automation.AutomationElement]::RootElement
$dialogClass=[System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty,'#32770')
$scopedDialog=[System.Windows.Automation.AndCondition]::new($predicate,$dialogClass)
$clock=[Diagnostics.Stopwatch]::StartNew()
$labels=@()
do{
    if($proc.HasExited){throw 'Private host stopped before showing the prompt'}
    # When the dashboard is visible, its TaskDialog can appear below its
    # owner in the accessibility tree. Search only descendants of this PID.
    $owners=@($desktop.FindAll([System.Windows.Automation.TreeScope]::Children,$predicate))
    $windows=@($owners)
    foreach($owner in $owners){
        try{
            if($owner.Current.ClassName -like 'Chrome_WidgetWin*'){
                $windows+=@($owner.FindAll([System.Windows.Automation.TreeScope]::Descendants,$scopedDialog))
            }
        }catch [System.Windows.Automation.ElementNotAvailableException]{}
    }
    if($Choice -ceq 'VerifyActiveDashboard'){
        if($clock.Elapsed.TotalSeconds -gt 12){
            $types=@($windows|ForEach-Object {"$($_.Current.ClassName) enabled=$($_.Current.IsEnabled) offscreen=$($_.Current.IsOffscreen)"})
            throw "Dashboard did not become active. Scoped windows $($types -join ' / ')"
        }
        if($windows|Where-Object {$_.Current.ClassName -eq '#32770'}){throw 'An unexpected prompt blocked the retained client'}
        if($windows|Where-Object {$_.Current.ClassName -like 'Chrome_WidgetWin*' -and $_.Current.IsEnabled -and !$_.Current.IsOffscreen -and $_.Current.Name -match 'Aurora|UEFN Transaction Manager'}){
            Write-Output 'Visible and enabled legacy project window. No approval or error dialog.'
            exit 0
        }
        Start-Sleep -Milliseconds 100
        continue
    }
    foreach($window in $windows){
        if($window.Current.ClassName -ne '#32770'){continue}
        $controls=$window.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
        $labels=@($controls|ForEach-Object {$_.Current.Name.Replace('&','').Trim()})
        $seen=foreach($c in $controls){ "$($c.Current.AutomationId)|$($c.Current.Name.Length)|$($c.Current.IsEnabled)|$($c.Current.ControlType.ProgrammaticName)" }
        if(!($labels -contains $Expected)){continue}
        foreach($el in $controls){
            if($el.Current.AutomationId -match '^CommandButton_(10[0-2])$' -and $el.Current.Name.Replace('&','').Trim() -ceq $Choice -and $el.Current.IsEnabled){
                $id=[int]$Matches[1]
                $invoke=$null
                if($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$invoke)){
                    $invoke.Invoke()
                }else{
                    # A named TaskDialog command can be reported as a pane by UI Automation.
                    $handle=[IntPtr]$window.Current.NativeWindowHandle
                    [uint32]$owner=0
                    [void][UTMFixtureDialog]::GetWindowThreadProcessId($handle,[ref]$owner)
                    if(!$handle -or $owner -ne $proc.Id -or $proc.HasExited -or !$window.Current.IsEnabled){throw 'Invalid fixture dialog'}
                    if(![UTMFixtureDialog]::PostMessage($handle,0x466,[IntPtr]$id,[IntPtr]::Zero)){throw 'Fixture dialog action failed'}
                    Write-Output "Used the named native task dialog action $id"
                }
                Write-Output "Prompt confirmed by UI Automation · $Expected → $Choice"
                return
            }
        }
    }
    Start-Sleep -Milliseconds 150
}while($clock.Elapsed.TotalSeconds -lt 50)
throw "Prompt '$Expected' missing. Observed $($labels -join ' / ') : $($seen -join ' '), expected $Choice"
