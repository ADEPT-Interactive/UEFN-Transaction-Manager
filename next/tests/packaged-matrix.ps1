# Launch exclusively from packaged_matrix.py with an authenticated extracted pair.
param([string]$Exe,[string]$ProfileRoot,[string]$ExpectedHash,[string]$Capture,[ValidateSet('Save','Reopen','Verify')][string]$Phase)
. "$PSScriptRoot/packaged-ui.ps1"
$catalog=Join-Path $ProfileRoot 'Alpine Provisions.json'
if(!(Test-Path -LiteralPath $catalog -PathType Leaf)){throw 'Missing multi-page fixture'}
function Assert-MatrixWindow {
    $p.Refresh()
    if($p.HasExited -or $p.Path -ne $Exe -or $p.MainWindowHandle -ne $h -or $ui.Current.ProcessId -ne $p.Id){
        throw 'Lost the authenticated desktop window'
    }
}
function Wait-MatrixText([string]$Text){
    $clock=[Diagnostics.Stopwatch]::StartNew()
    do {
        Assert-MatrixWindow
        try{
            if((Read-StudioText $ui).Contains($Text)){return}
        }catch [System.Windows.Automation.ElementNotAvailableException]{}
        Start-Sleep -Milliseconds 100
    }while($clock.Elapsed.TotalSeconds -lt 11)
    throw "Expected '$Text' in the disposable $Phase window"
}
function Save-MatrixView([string]$Name,[string]$Text){
    Wait-MatrixText $Text
    Start-Sleep -Milliseconds 480
    Assert-MatrixWindow
    Save-View $Name
    Write-Output "Verified $Name"
}
function Choose-MatrixOutcomes {
    Invoke-StudioButton $ui 'Save cases'
    Wait-MatrixText '12 cases selected'
    $target=Get-StudioNodes $ui|Where-Object {$_.Current.AutomationId -ceq 'matrixPick_cancel'}|Select-Object -First 1
    if(!$target -or !$target.Current.IsEnabled){throw 'Missing accessible cancel checkbox'}
    $toggle=$target.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    if($toggle.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::Off){throw 'Cancel must start unchecked'}
    $toggle.Toggle()
    Wait-MatrixText '24 cases selected'
    Invoke-StudioButton $ui 'Review checks'
    $null=Find-StudioElement $ui 'Add 24 checks' 'Button' 9000
}
$p=New-StudioTest $Exe $ProfileRoot @($catalog) 28
try {
    $h=$p.MainWindowHandle
    $ui=Get-StudioRoot $p.Id
    Wait-StudioCatalog 'Summit Lantern Oil' 'Test bench'
    Invoke-StudioButton $ui 'Test bench'
    Wait-MatrixText 'Scenarios'
    if($Phase -eq 'Save'){
        Invoke-StudioButton $ui 'Run matrix'
        Save-MatrixView 'grid' 'Page 1 of 3'
        Choose-MatrixOutcomes
        Save-MatrixView 'review' 'Review new checks'
        Invoke-StudioButton $ui 'Cancel'
        Wait-MatrixText 'Page 1 of 3'
        if(Get-ChildItem -LiteralPath $ProfileRoot -Recurse -Filter '*.json' -File|Where-Object {$_.Directory.Name -ceq 'Checks'}){
            throw 'Cancel must leave the saved set untouched'
        }
        Choose-MatrixOutcomes
        Invoke-StudioButton $ui 'Add 24 checks'
        Save-MatrixView 'saved' '24 checks added'
    }else{
        Invoke-StudioButton $ui 'Saved checks'
        if($Phase -eq 'Reopen'){
            Wait-MatrixText '24 of 24'
            $search=Get-TestField 'checkSearch'
            (Read-UtmValue $search).SetValue('provision_12')
            Wait-MatrixText '2 of 24'
            Save-MatrixView 'search' 'Pine Valley Trail Rations'
            Invoke-StudioButton $ui 'Replay'
            Save-MatrixView 'replayed' 'BuyOffer returned true'
            Invoke-StudioButton $ui 'Saved checks'
            Wait-MatrixText '24 of 24'
            Invoke-StudioButton $ui 'Undo change'
            Save-MatrixView 'undo' 'Keep a result to compare later'
        }else{
            Save-MatrixView 'verified' 'Keep a result to compare later'
        }
    }
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(12000) -or $p.ExitCode -ne 0){throw 'Could not close the test window normally'}
}catch{
    if(!$p.HasExited -and $p.Path -eq $Exe -and $p.MainWindowHandle -eq $h){Save-View "failed-$Phase"}
    throw
}finally{Close-StudioTest $p}
