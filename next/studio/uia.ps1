# Windows only. Resolve semantic controls inside an already identified, disposable process.
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
function Get-StudioRoot([int]$ProcessId) {
    $proc=Get-Process -Id $ProcessId
    if ($proc.ProcessName -ne 'utm-desktop' -or $proc.MainWindowHandle -eq [IntPtr]::Zero) {throw 'Expected a visible Studio test window'}
    $element=[System.Windows.Automation.AutomationElement]::FromHandle($proc.MainWindowHandle)
    if($element.Current.ProcessId -ne $ProcessId){throw 'The window is no longer owned by the test application'}
    $element
}
function Get-StudioNodes($Root) {
    $Root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
}
function Find-StudioElement($Root,[string]$Name,[string]$Role="Button",[int]$Timeout=5000) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        $condition=[System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty,$Name)
        $nodes=$Root.FindAll([System.Windows.Automation.TreeScope]::Descendants,$condition)
        foreach($node in $nodes) {
            if (!$Role -or $node.Current.ControlType.ProgrammaticName -eq "ControlType.$Role") {return $node}
        }
        Start-Sleep -Milliseconds 80
    } while ($clock.ElapsedMilliseconds -lt $Timeout)
    throw "Missing $Role named $Name"
}
function Invoke-StudioButton($Root,[string]$Name) {
    $el=Find-StudioElement $Root $Name
    if(!$el.Current.IsEnabled){throw "Disabled control $Name"}
    $supported=$null
    if($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$supported)){$supported.Invoke()}
    elseif($el.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern,[ref]$supported)){$supported.Toggle()}
    elseif($el.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern,[ref]$supported)){$supported.Select()}
    # WebView2 can expose buttons with aria-haspopup as a collapsed popup.
    elseif($el.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern,[ref]$supported)){
        $state=$supported.Current.ExpandCollapseState
        if($state -eq [System.Windows.Automation.ExpandCollapseState]::Expanded){throw "Popup already expanded on $Name"}
        Write-Verbose "Expand $Name ($state)"
        $supported.Expand()
    }
    else{throw "No accessible action on $Name ($($el.GetSupportedPatterns().ProgrammaticName -join ', '))"}
    Start-Sleep -Milliseconds 120
}
function Read-StudioText($Root) {
    $text=foreach($el in (Get-StudioNodes $Root)) {
        try {
            if($el.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit) {
                $value=$null
                if($el.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$value)){$value.Current.Value}
            }
            $el.Current.Name
        }catch [System.Windows.Automation.ElementNotAvailableException] {}
    }
    $text -join "`n"
}
function New-StudioTest([string]$Exe,[string]$Directory,[string[]]$Arguments,[int]$WindowSeconds=15) {
    if(!(Test-Path -LiteralPath (Join-Path $Directory 'DISPOSABLE-UTM-TEST'))) {throw 'Missing fixture sentinel'}
    $info=[Diagnostics.ProcessStartInfo]::new($Exe)
    $info.UseShellExecute=$false
    $info.WorkingDirectory=$Directory
    $info.Environment.Clear()
    foreach($key in 'SystemRoot','SystemDrive','WINDIR','COMSPEC','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE','PATHEXT'){
        $info.Environment[$key]=[Environment]::GetEnvironmentVariable($key)
    }
    $info.Environment['UEM_TEST_NO_GLOBAL_UEFN_PROBE']='1'
    $info.Environment['PATH']="$env:SystemRoot\System32"
    foreach($key in 'TEMP','TMP','LOCALAPPDATA','APPDATA','HOME','USERPROFILE','UEM_AGENT_HOME'){$info.Environment[$key]=$Directory}
    foreach($arg in $Arguments){$info.ArgumentList.Add($arg)}
    $proc=[Diagnostics.Process]::Start($info)
    try {
        $clock=[Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 50
            $proc.Refresh()
            if($proc.HasExited){throw "Studio failed $($proc.ExitCode)"}
            if($proc.MainWindowHandle -ne [IntPtr]::Zero -and $proc.MainWindowTitle -like '*UEFN Transaction Manager*'){return $proc}
        }while($clock.Elapsed.TotalSeconds -lt $WindowSeconds)
        $web=@(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Where-Object {([string]$_.CommandLine).Contains($Directory)})
        throw "Window timed out after $WindowSeconds s. Visible handle $($proc.MainWindowHandle). CPU seconds $($proc.CPU). Isolated runtime process count $($web.Count)."
    } catch {
        if(!$proc.HasExited){$proc.Kill()}
        throw
    }
}
function Close-StudioTest($Proc) {
    $Proc.Refresh()
    if(!$Proc.HasExited){[void]$Proc.CloseMainWindow();if(!$Proc.WaitForExit(2800)){$Proc.Kill()}}
    $Proc.Dispose()
}
