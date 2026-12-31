param([int]$TestProcess,[string]$Directory,[string]$Revision,[ValidateSet('save','pending','reset','adopt','decline')][string]$Action='save')
$ErrorActionPreference='Stop'
. "$PSScriptRoot/uia.ps1"
$dir=Get-Item -LiteralPath $Directory
if($dir.Parent.FullName.TrimEnd('\') -ne $env:TEMP.TrimEnd('\') -or $dir.Name -notmatch '^utm-uia-[a-f0-9]{32}$' -or !(Test-Path -LiteralPath "$Directory/DISPOSABLE-UTM-TEST")) {throw "Expected a disposable test root"}
$project=Join-Path $Directory 'Aurora.uefnproject'
if(!(Get-CimInstance Win32_Process -Filter "ProcessId=$TestProcess").CommandLine.Contains($project)){throw 'Wrong project'}
$ui=Get-StudioRoot $TestProcess
if($Action -eq 'decline'){
    Invoke-StudioButton $ui 'Decline'
    exit 0
}
if($Action -eq 'adopt'){
    $Capture=Join-Path $PSScriptRoot 'target/migration'
    . "$PSScriptRoot/window-capture.ps1"
    $h=(Get-Process -Id $TestProcess).MainWindowHandle
    $null=Find-StudioElement $ui 'Review migration'
    Save-View 'request'
    Invoke-StudioButton $ui 'Review migration'
    $confirm=Find-StudioElement $ui 'Allow draft migration'
    $text=Read-StudioText $ui
    if(!$text.Contains($project) -or !$text.Contains($Revision) -or !$text.Contains('power_pass') -or !$text.Contains('Partial migration')){
        throw 'Wrong review, project, scope or revision'
    }
    Start-Sleep -Milliseconds 275
    Save-View 'review'
    [void][UtmWindow]::SetWindowPos($h,[IntPtr]::Zero,0,0,740,670,22)
    Start-Sleep -Milliseconds 420
    Save-View 'compact'
    [void][UtmWindow]::SetWindowPos($h,[IntPtr]::Zero,0,0,1420,960,22)
    Start-Sleep -Milliseconds 260
    Invoke-StudioButton $ui 'Allow draft migration'
    exit 0
}
if($Action -eq 'pending'){
    if(!(Read-StudioText $ui).Contains($Revision)){throw 'The agent is attached to a different revision'}
    Invoke-StudioButton $ui 'Offers'
    Invoke-StudioButton $ui 'Increase by 50'
    $null=Find-StudioElement $ui 'Unapplied edits' ''
    exit 0
}
if($Action -eq 'reset'){
    Invoke-StudioButton $ui 'Reset'
    Invoke-StudioButton $ui 'Agent access'
    $null=Find-StudioElement $ui 'Stop access'
    exit 0
}
Invoke-StudioButton $ui 'Authorize one save' 
$confirm=Find-StudioElement $ui 'Authorize save'
$text=Read-StudioText $ui
if(!$text.Contains($project) -or !$text.Contains($Revision)){throw 'Approval does not identify this exact project and revision'}
$confirm.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Start-Sleep -Milliseconds 175
