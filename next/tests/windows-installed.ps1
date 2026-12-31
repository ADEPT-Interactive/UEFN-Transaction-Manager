# Uninstrumented binary, resolved shortcut and PID-scoped controls. No global desktop input.
param([Parameter(Mandatory)][string]$ProfilePath,[Parameter(Mandatory)][string]$ExpectedSHA)
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../studio/uia.ps1"
$root=(Resolve-Path -LiteralPath $ProfilePath).Path
$guard=Join-Path $root 'DISPOSABLE-UTM-TEST'
if([IO.File]::ReadAllText($guard) -ne "utm.private.install.1`n"){throw "Missing private profile"}
$link=Join-Path $root 'Menu/UEFN Transaction Manager 5.lnk'
$w=New-Object -ComObject WScript.Shell
$shortcut=$w.CreateShortcut($link)
$target=$shortcut.TargetPath
$expected=(Resolve-Path -LiteralPath (Join-Path $root 'Programs/UEFN Transaction Manager 5/native/utm-desktop.exe')).Path
if($target -ne $expected -or $shortcut.Arguments -or $shortcut.WorkingDirectory -ne $root -or (Get-FileHash -LiteralPath $expected).Hash -ne $ExpectedSHA){throw 'Invalid desktop link'}
# Launch the resolved target with an explicit isolated profile. Do not hand off to Explorer.
$p=New-StudioTest $target $root @('--example')
try{
    $ui=Get-StudioRoot $p.Id
    $null=Find-StudioElement $ui 'Agent access' 'Button' 15000
    Invoke-StudioButton $ui 'Agent access'
    Invoke-StudioButton $ui 'Set up skill'
    Invoke-StudioButton $ui 'Codex'
    Invoke-StudioButton $ui 'Install skill…'
    Invoke-StudioButton $ui 'Install skill'
    $null=Find-StudioElement $ui 'Open folder' 'Button' 10000
    $file=Join-Path $root '.agents/skills/uefn-transaction-manager/SKILL.md'
    if(!(Test-Path -LiteralPath $file)){throw 'Expected guide in disposable HOME'}
    Invoke-StudioButton $ui 'Close dialog'
    Invoke-StudioButton $ui 'Economy audit'
    Invoke-StudioButton $ui 'Bundle value'
    $watch=[Diagnostics.Stopwatch]::StartNew()
    do {
        $summary=Read-StudioText $ui
        if($summary -match 'Base Camp Bundle' -and $summary -match '850'){break}
        Start-Sleep -Milliseconds 85
    }while($watch.Elapsed.TotalSeconds -lt 10)
    if($summary -notmatch 'Base Camp Bundle' -or $summary -notmatch '850'){throw 'Expected the verified sample bundle name and price in the value comparison'}
    Write-Output 'Resolved shortcut, launched verified native target under disposable profile, applied guide through UI Automation and opened economy audit'
}finally{
    if(!$p.HasExited){
        [void]$p.CloseMainWindow()
        if(!$p.WaitForExit(12000)){$p.Kill();throw "Failed graceful close"}
    }
    $p.Dispose()
}
