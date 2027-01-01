param([string]$Exe,[string]$Snapshot,[string]$Source,[string]$Capture,[int]$ReviewPid,[switch]$Editable,[switch]$CancelBeforeVerse,[switch]$InterruptAfterVerse)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../studio/uia.ps1"
. "$PSScriptRoot/../studio/window-capture.ps1"
# Never automate a user's normal client. Bind to this fixture, current PID, launch args and verified path.
if(!$ReviewPid){throw 'A review process id is required'}
$expected=[IO.Path]::GetFullPath($Exe)
$dir=[IO.DirectoryInfo][IO.Path]::GetDirectoryName($expected)
while($dir -and $dir.Name -notlike 'utm-compare-*'){$dir=$dir.Parent}
if(!$dir -or $dir.Parent.FullName -ne [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\')){throw 'Expected an isolated bridge fixture'}
$prefix=$dir.FullName+'\'
foreach($inputPath in $Snapshot,$Source){
 if(!([IO.Path]::GetFullPath($inputPath)).StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){throw 'Unexpected input path'}
}
$p=Get-Process -Id $ReviewPid
$line=(Get-CimInstance Win32_Process -Filter "ProcessId=$ReviewPid").CommandLine
$flag=if($Editable){'--resume-handoff'}else{'--review-handoff'}
if($p.Path -ne $expected -or !$line.Contains($flag) -or !$line.Contains($Snapshot) -or ($Editable -and !$line.Contains($Source))){throw 'Wrong review process'}
function Find-ReviewName($Root,[string]$Value) {
    $watch=[Diagnostics.Stopwatch]::StartNew()
    do {
        foreach($node in (Get-StudioNodes $Root)){
            if($node.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit){
                try{
                    $pattern=$node.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
                    if($pattern.Current.Value -ceq $Value){return $node}
                }catch [System.Windows.Automation.ElementNotAvailableException] {}
            }
        }
        Start-Sleep -Milliseconds 100
    }while($watch.Elapsed.TotalSeconds -lt 12)
    throw 'Expected offer name was not in the current accessible form'
}
function Wait-TransferState($Root,[string]$Expected,[bool]$Enabled=$false) {
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        try {
            if($Enabled){
                foreach($el in (Get-StudioNodes $Root)){
                    if($el.Current.ControlType -eq [System.Windows.Automation.ControlType]::Button -and $el.Current.Name -ceq $Expected -and $el.Current.IsEnabled){return}
                }
            }elseif((Read-StudioText $Root).Contains($Expected)){return}
        }catch [System.Windows.Automation.ElementNotAvailableException] {}
        Start-Sleep -Milliseconds 150
    }while($clock.Elapsed.TotalSeconds -lt 12)
    throw "The migration view did not expose $Expected"
}
$done=$false
try{
 $watch=[Diagnostics.Stopwatch]::StartNew()
 do {
    $p.Refresh()
    if($p.HasExited){throw 'Review desktop stopped'}
    if($p.MainWindowHandle -ne [IntPtr]::Zero -and $p.MainWindowTitle -like '*UEFN Transaction Manager*'){break}
    Start-Sleep -Milliseconds 90
 }while($watch.Elapsed.TotalSeconds -lt 30)
 $h=$p.MainWindowHandle
 $ui=Get-StudioRoot $p.Id
 $draft=Get-Content -LiteralPath $Snapshot -Raw | ConvertFrom-Json -Depth 100
 $name=$draft.catalog.entitlements[0].name
 if($Editable){Wait-TransferState $ui 'Migrated project'}else{Wait-TransferState $ui 'Read-only migration review'}
 $field=Find-ReviewName $ui $name
 $view=Read-StudioText $ui
 if($Editable){
    if(!$field.Current.IsEnabled -or !$view.Contains('Migrated project')){throw 'No editable project'}
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue('Migration exercise')
    Wait-TransferState $ui 'Apply' $true
    Invoke-StudioButton $ui 'Apply'
    $null=Find-ReviewName $ui 'Migration exercise'
    Wait-TransferState $ui 'Undo draft edit · Ctrl+Z' $true
    Wait-TransferState $ui 'Draft changes'
    Start-Sleep -Milliseconds 450
    Save-View 'editable'
    Invoke-StudioButton $ui 'Undo draft edit · Ctrl+Z'
    $null=Find-ReviewName $ui $name
    Write-Output 'Approved project reopened. An edit was applied and reversed through native UI Automation.'
 }else{
    if($field.Current.IsEnabled -or !$view.Contains('Read-only migration review') -or !$view.Contains('retired key')){throw 'Missing protected review'}
    if($view.Contains('Agent access') -or $view.Contains('Switch project')){throw 'Read-only review offered an editor or agent action'}
    Start-Sleep -Milliseconds 550
    if($CancelBeforeVerse){
        # Hold a valid handle before the click. Get-Process cannot recover an
        # externally launched process exit code after its final handle closes.
        $null=$p.Handle
        Invoke-StudioButton $ui 'Return to 4.x'
        if(!$p.WaitForExit(12000)){throw 'Review did not close through Return to 4.x'}
        if($p.ExitCode -ne 0){throw "Review exit was $($p.ExitCode) after Return to 4.x"}
        $done=$true
        Write-Output 'Returned to the retained host before asking for Verse.'
        return
    }
    Save-View 'review'
    Invoke-StudioButton $ui 'Transfer details'
    Wait-TransferState $ui 'Inspect generated Verse' $true
    foreach($term in 'Saved Verse matched byte for byte','Public names','4.x dashboard','All Offers buttons',$draft.catalog.generatedModuleConfiguration.deviceClassName){
        Wait-TransferState $ui $term
    }
    if($Capture.EndsWith('-tagged')){
        Wait-TransferState $ui 'The dashboard setting differed'
        Wait-TransferState $ui 'AlpineShop.verse'
    }
    Start-Sleep -Milliseconds 400
    Save-View 'transfer'
    Invoke-StudioButton $ui 'Inspect generated Verse'
    $null=Find-StudioElement $ui 'Copy complete source' 'Button' 6500
    Start-Sleep -Milliseconds 550
    Save-View 'verse'
    if($InterruptAfterVerse){
        # Only the verified, disposable, read-only process. This is not a normal return.
        $p.Refresh()
        if($Editable -or $CancelBeforeVerse -or $p.HasExited -or $p.Path -ne $expected -or
           $p.MainWindowHandle -ne $h -or $ui.Current.ProcessId -ne $p.Id -or
           !$expected.StartsWith($prefix,[StringComparison]::OrdinalIgnoreCase)){throw 'Review no longer bound to the fixture'}
        $null=$p.Handle
        $p.Kill()
        if(!$p.WaitForExit(8000) -or $p.ExitCode -eq 0){throw 'Expected the test review to be interrupted'}
        $done=$true
        Write-Output 'Interrupted the verified disposable review after inspecting saved Verse.'
        return
    }
    # The bridge compares the full generated bytes through a private pipe. Do not touch the clipboard.
    Write-Output 'Verified read-only form, migration summary and actual generated source view.'
 }
 $done=$true
}catch{
 # Keep the original UI failure if the disposable draft then blocks closing.
 Write-Warning "Migration driver stopped on line $($_.InvocationInfo.ScriptLineNumber) · $($_.Exception.Message)"
 throw
}finally{
 $clean=$true
 if(!$p.HasExited){
    $p.Refresh()
    $clean=$p.CloseMainWindow() -and $p.WaitForExit(12000)
    if(!$clean -and !$p.HasExited){$p.Kill();$p.WaitForExit()}
 }
 $p.Dispose()
 if($done -and !$clean){throw 'Test window failed graceful shutdown'}
}
