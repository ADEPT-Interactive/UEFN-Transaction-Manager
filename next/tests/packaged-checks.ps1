param([string]$Exe,[string]$ProfileRoot,[string]$ExpectedHash,[string]$Capture,[ValidateSet('Save','Reopen','Verify')][string]$Phase)
. "$PSScriptRoot/packaged-ui.ps1"
$catalog=Join-Path $ProfileRoot 'Summit.json'
if(!(Test-Path -LiteralPath $catalog -PathType Leaf)){throw 'Missing synthetic catalog'}
function Wait-CheckText([string]$Needle){
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        if((Read-StudioText $ui).Contains($Needle)){return}
        Start-Sleep -Milliseconds 100
    }while($timer.ElapsedMilliseconds -lt 6800)
    $actions=Get-StudioNodes $ui | Where-Object {$_.Current.ControlType.ProgrammaticName -eq 'ControlType.Button'} | ForEach-Object {$_.Current.Name}
    throw "Expected $Needle in disposable test window. Actions [$($actions -join ', ')]"
}
function Confirm-CheckState([string]$View,[string]$Needle){
    Wait-CheckText $Needle
    Start-Sleep -Milliseconds 440
    $p.Refresh()
    if($p.HasExited -or $p.Path -ne $Exe -or $p.MainWindowHandle -ne $h -or $ui.Current.ProcessId -ne $p.Id){throw 'Lost the authenticated test process'}
    Save-View $View
    Write-Output "Verified $View"
}
$p=New-StudioTest $Exe $ProfileRoot @($catalog) 25
try{
    $h=$p.MainWindowHandle
    $ui=Get-StudioRoot $p.Id
    Wait-StudioCatalog 'Summit pass' 'Test bench'
    Invoke-StudioButton $ui 'Test bench'
    Wait-CheckText 'Scenarios'
    if($Phase -eq 'Save'){
        Invoke-StudioButton $ui 'Run scenario'
        Invoke-StudioButton $ui 'Save check'
        $inputName=Get-TestField 'caseName'
        (Read-UtmValue $inputName).SetValue('Summit pass first purchase')
        Invoke-StudioButton $ui 'Save check'
        Confirm-CheckState 'recorded' 'Matches the saved result'
    }else{
        Invoke-StudioButton $ui 'Saved checks'
        Confirm-CheckState $Phase.ToLowerInvariant() 'Matches the saved result'
        Wait-CheckText 'Summit pass first purchase'
        if($Phase -eq 'Reopen'){
            Invoke-StudioButton $ui 'Inspect listing'
            # WebView2 exposes numeric inputs as spinners, separate from text edits.
            Invoke-StudioButton $ui 'Decrease by 50'
            Invoke-StudioButton $ui 'Apply'
            $null=Find-StudioElement $ui 'Undo draft edit · Ctrl+Z'
            Invoke-StudioButton $ui 'Changes'
            Wait-CheckText 'One saved check needs review'
            Invoke-StudioButton $ui 'Edit prices'
            Invoke-StudioButton $ui 'Select all'
            Wait-CheckText 'Allowed change for this selection'
            Invoke-StudioButton $ui 'Review changes'
            Wait-CheckText 'The saved check matches'
            Wait-CheckText '1 restored'
            Wait-CheckText '700 → 750'
            Invoke-StudioButton $ui 'Back to prices'
            Wait-CheckText 'Allowed change for this selection'
            Invoke-StudioButton $ui 'Review changes'
            Wait-CheckText '700 → 750'
            Invoke-StudioButton $ui 'Cancel'
            Wait-CheckText 'One saved check needs review'
            Write-Output 'Verified projected price repair, then canceled and preserved the changed draft'
            Invoke-StudioButton $ui 'View checks'
            Confirm-CheckState 'different' 'Simulated spend'
            Wait-CheckText '700 V-Bucks'
            Wait-CheckText '750 V-Bucks'
            Invoke-StudioButton $ui 'Use current result'
            Invoke-StudioButton $ui 'Cancel'
            Wait-CheckText 'Simulated spend'
            Invoke-StudioButton $ui 'Use current result'
            Invoke-StudioButton $ui 'Update check'
            Wait-CheckText 'Matches the saved result'
            Invoke-StudioButton $ui 'Undo change'
            Wait-CheckText 'Simulated spend'
            Invoke-StudioButton $ui 'Undo draft edit · Ctrl+Z'
            Confirm-CheckState 'reverted' 'Matches the saved result'
            Invoke-StudioButton $ui 'Replay'
            Wait-CheckText 'BuyOffer returned true'
            Confirm-CheckState 'replayed' 'Simulated cost'
        }
    }
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(12000) -or $p.ExitCode -ne 0){throw 'Could not close test application normally'}
}catch{
    if(!$p.HasExited -and $p.Path -eq $Exe -and $p.MainWindowHandle -eq $h){Save-View "failed-$Phase"}
    throw
}finally{Close-StudioTest $p}
