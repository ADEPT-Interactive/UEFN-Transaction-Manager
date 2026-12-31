param([string]$Exe,[string]$ProfileRoot,[string]$ExpectedHash,[string]$Capture,[switch]$Rapid)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../studio/uia.ps1"
. "$PSScriptRoot/../studio/window-capture.ps1"
$profileDir=[IO.DirectoryInfo]$ProfileRoot
if($profileDir.Name -ne 'Synthetic' -or $profileDir.Parent.Name -notlike 'utm-restart-*' -or
    $profileDir.Parent.Parent.FullName -ne [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') -or
    $Exe -ne (Join-Path $profileDir.Parent.FullName 'New UTM copy/utm-desktop.exe') -or
    (Get-FileHash -LiteralPath $Exe).Hash -ne $ExpectedHash -or
    !(Test-Path -LiteralPath "$ProfileRoot/DISPOSABLE-UTM-TEST")) {throw 'An isolated extracted Windows application is required'}
$project=Join-Path $ProfileRoot 'Summit.uefnproject'
$before='VIP "Pass" {1}'
$after='Overlook pass'
function Find-RecoveryControl([string]$Text,[switch]$InputValue){
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do{
        foreach($entry in (Get-StudioNodes $ui)){
          try{
            if($InputValue){
                if($entry.Current.ControlType -ne [System.Windows.Automation.ControlType]::Edit){continue}
                $item=$entry.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
                if($item.Current.Value -ceq $Text){return $entry}
            }elseif(([string]$entry.Current.Name).StartsWith($Text) -and $entry.Current.IsEnabled){
                $pattern=$null
                foreach($type in [System.Windows.Automation.TogglePattern]::Pattern,[System.Windows.Automation.InvokePattern]::Pattern){
                    if($entry.TryGetCurrentPattern($type,[ref]$pattern)){return $entry}
                }
            }
          }catch [System.Windows.Automation.ElementNotAvailableException]{}
        }
        Start-Sleep -Milliseconds 90
    }while($timer.Elapsed.TotalSeconds -lt 7)
    throw "No matching accessible control for $Text"
}
function Select-RecoveryPage([string]$Page='Recovery'){
    $landmark=if($Page -eq 'Recovery'){'Before restoring'}elseif($Page -eq 'Offers'){'New offer'}else{throw 'Unsafe navigation retry'}
    # A UIA invoke during the first WebView2 focus change can set focus
    # without navigating. Retrying this navigation never toggles a preference.
    for($n=0;$n -lt 3;$n++){
        try {Invoke-StudioButton $ui $Page}
        catch [System.Management.Automation.MethodInvocationException] {
            Assert-OwnWindow
            Write-Output "Provider rejected navigation to $Page on attempt $($n+1). Checking for the page before retrying."
        }
        $watch=[Diagnostics.Stopwatch]::StartNew()
        do{
            if((Read-StudioText $ui).Contains($landmark)){return}
            Start-Sleep -Milliseconds 100
        }while($watch.Elapsed.TotalSeconds -lt 1.5)
    }
    throw "The $Page page was not presented"
}
function Assert-OwnWindow(){
    $p.Refresh()
    if($p.HasExited -or $p.Path -ne $Exe -or $p.MainWindowHandle -eq [IntPtr]::Zero -or
       !(Get-CimInstance Win32_Process -Filter "ProcessId=$($p.Id)").CommandLine.Contains($project)){
        throw 'Lost the verified test process'
    }
}
. "$PSScriptRoot/recovery-pixels.ps1"
function Save-RecoveryView([string]$Name,[string]$Previous=''){
    # PrintWindow can return while a WebView2 dialog is still compositing.
    # Capture the same window until two successive complete frames agree.
    $last=''
    Start-Sleep -Milliseconds 450
    for($sample=0;$sample -lt 18;$sample++){
        Save-View $Name
        $digest=(Get-FileHash -LiteralPath "$Capture-$Name.png").Hash
        if($digest -eq $last -and (!$Previous -or (Test-ReviewPaint "$Capture-$Previous.png" "$Capture-$Name.png"))){
            if($Previous){
                $null=Find-StudioElement $ui 'Restore draft'
                if(!(Read-StudioText $ui).Contains($after)){throw 'Lost the verified draft comparison'}
            }
            return
        }
        $last=$digest
        Start-Sleep -Milliseconds 210
    }
    throw "The renderer did not settle for $Name"
}
$p=$null
try{
    $windowTimer=[Diagnostics.Stopwatch]::StartNew()
    $p=New-StudioTest $Exe $ProfileRoot @($project) -WindowSeconds 28
    Write-Output "Visible window $($windowTimer.ElapsedMilliseconds) ms"
    Assert-OwnWindow
    $h=$p.MainWindowHandle
    $ui=Get-StudioRoot $p.Id
    $null=Find-RecoveryControl $before -InputValue
    Select-RecoveryPage
    $toggle=Find-RecoveryControl 'Save applied edits automatically'
    $toggle.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do{
        $option=Get-ChildItem -LiteralPath "$ProfileRoot/UTM-Studio" -Filter 'project-*.json' -File|Select-Object -First 1
        if($option -and (Get-Content -LiteralPath $option.FullName -Raw | ConvertFrom-Json).keepDraft){break}
        Start-Sleep -Milliseconds 80
    }while($timer.Elapsed.TotalSeconds -lt 7)
    if(!$option -or !(Get-Content -LiteralPath $option.FullName -Raw | ConvertFrom-Json).keepDraft){throw 'Automatic recovery preference was not saved'}
    Select-RecoveryPage 'Offers'
    $field=Find-RecoveryControl $before -InputValue
    $field.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($after)
    Start-Sleep -Milliseconds 200
    Invoke-StudioButton $ui 'Apply'
    $null=Find-RecoveryControl $after -InputValue
    $timer.Restart()
    do{
        $files=@(Get-ChildItem -LiteralPath "$ProfileRoot/UTM-Studio" -Recurse -Filter '*.utm-work' -File)
        if($files.Count -eq 1 -and (Read-StudioText $ui).Contains('Saved locally')){break}
        Start-Sleep -Milliseconds 90
    }while($timer.Elapsed.TotalSeconds -lt 8)
    if($files.Count -ne 1 -or (Get-Content -LiteralPath $files[0].FullName -Raw | ConvertFrom-Json -Depth 100).catalog.entitlements[0].name -ne $after){throw 'No applied recovery copy'}
    Start-Sleep -Milliseconds 350
    Save-RecoveryView 'applied'
    Assert-OwnWindow
    $p.Kill()
    if(!$p.WaitForExit(6000)){throw 'Test instance did not stop'}
    $p.Dispose();$p=$null
    Write-Output 'Interrupted only the disposable process after the automatic copy reached disk.'
    $elapsed=[Diagnostics.Stopwatch]::StartNew()
    if($Rapid){
        Start-Sleep -Milliseconds 850
    }else{
        # A process exit is not a browser exit. Wait only for WebView2 instances
        # using the exact synthetic user data folder to close their handles.
        do{
            $ending=@(Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'"|Where-Object {([string]$_.CommandLine).Contains($ProfileRoot)})
            if(!$ending.Count){break}
            if($elapsed.Elapsed.TotalSeconds -gt 18){throw 'The isolated WebView2 tree did not exit'}
            Start-Sleep -Milliseconds 175
        }while($true)
    }
    Write-Output "Restart requested after $($elapsed.ElapsedMilliseconds) ms | rapid mode $Rapid"
    $windowTimer=[Diagnostics.Stopwatch]::StartNew()
    $p=New-StudioTest $Exe $ProfileRoot @($project) -WindowSeconds 28
    Write-Output "Visible window $($windowTimer.ElapsedMilliseconds) ms"
    Assert-OwnWindow
    $h=$p.MainWindowHandle
    $ui=Get-StudioRoot $p.Id
    $null=Find-RecoveryControl $before -InputValue
    $null=Find-StudioElement $ui 'Compare draft'
    if(!(Read-StudioText $ui).Contains('A local draft differs from this project')){throw 'Missing verified local draft suggestion'}
    Save-RecoveryView 'suggested'
    if($Rapid) {
        # Exercise the full archive route on rapid restarts and check focus.
        Invoke-StudioButton $ui 'Dismiss until next launch'
        if((Read-StudioText $ui).Contains('A local draft differs from this project')){throw 'Draft suggestion was not dismissed'}
        Select-RecoveryPage
        $null=Find-RecoveryControl 'Compare draft 1'
        Save-RecoveryView 'reopened'
        $entry=Find-RecoveryControl 'Compare draft 1'
        $entry.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    }else{
        Invoke-StudioButton $ui 'Compare draft'
    }
    $null=Find-StudioElement $ui 'Restore draft'
    Start-Sleep -Milliseconds 500
    if(!(Read-StudioText $ui).Contains($after)){throw 'Preview did not show the new value'}
    Save-RecoveryView 'compared' $(if($Rapid){'reopened'}else{'suggested'})
    Invoke-StudioButton $ui 'Restore draft'
    $null=Find-StudioElement $ui 'Undo · Ctrl+Z'
    Select-RecoveryPage 'Offers'
    $null=Find-RecoveryControl $after -InputValue
    Invoke-StudioButton $ui 'Undo draft edit · Ctrl+Z'
    $null=Find-RecoveryControl $before -InputValue
    Assert-OwnWindow
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(7000) -or $p.ExitCode -ne 0){throw 'Clean application exit failed'}
    Write-Output 'Reopened the saved source first, then restored the reviewed copy, verified its offer, undid it and closed normally.'
}catch{
    if($p -and !$p.HasExited -and $ui){Save-View 'unexpected'}
    throw
}finally{
    if($p){Close-StudioTest $p}
}
