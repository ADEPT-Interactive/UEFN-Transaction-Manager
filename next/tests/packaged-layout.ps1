param([string]$Exe,[string]$ProfileRoot,[string]$ExpectedHash,[string]$Capture)
. "$PSScriptRoot/packaged-ui.ps1"
$views=[Collections.Generic.List[object]]::new()
function Test-UtmView([string]$Label,[string]$Size,[string]$InputId,[string]$Value,[string]$Button) {
    $p.Refresh()
    if($p.HasExited -or $p.Path -ne $Exe -or $p.MainWindowHandle -ne $h -or $ui.Current.ProcessId -ne $p.Id){throw 'Lost the disposable application'}
    $scale=[UtmWindow]::GetDpiForWindow($h)/96.0
    $requested=switch($Size){
        'standard'{@(1310,842)}
        'medium'{@(1100,760)}
        'compact'{@(716,640)}
        default{throw 'Unexpected size'}
    }
    $width=[int]($requested[0]*$scale)
    $height=[int]($requested[1]*$scale)
    if(![UtmWindow]::SetWindowPos($h,[IntPtr]::Zero,0,0,$width,$height,22)){throw 'Could not resize the test window'}
    $elapsed=[Diagnostics.Stopwatch]::StartNew()
    $stable=0
    do{
        Start-Sleep -Milliseconds 100
        $container=$ui.Current.BoundingRectangle
        $element=Find-StudioElement $ui $Button
        $box=$element.Current.BoundingRectangle
        $control=Get-TestField $InputId
        if((Read-UtmValue $control).Current.Value -cne $Value){throw 'Text changed during resize'}
        $visible=$element.Current.IsEnabled -and !$element.Current.IsOffscreen -and $box.Width -ge 22 -and $container.Contains($box)
        if($visible){$stable++}else{$stable=0}
    }while($elapsed.ElapsedMilliseconds -lt 7000 -and $stable -lt 3)
    if(!$visible -or $stable -lt 3){throw "Lost action $Button in $Size view ($box) $container"}
    if($Label -eq 'find' -and !($container.Contains($control.Current.BoundingRectangle) -and (Read-StudioText $ui).Contains('Expedition Pass'))){throw 'Search result outside the window or lost'}
    $r=[int[]]::new(4)
    if(![UtmWindow]::GetClientRect($h,$r) -or [math]::Abs($r[2]-$width) -gt 35*$scale -or [math]::Abs($r[3]-$height) -gt 65*$scale){throw 'Unexpected client geometry'}
    Save-View "$Label-$Size"
    $views.Add([ordered]@{view="$Label-$Size";w=$r[2];h=$r[3];scale=$scale;button=$Button;valuePreserved=$true})
    Write-Output "Verified $Label $Size $($r[2]) by $($r[3])"
}
$p=New-StudioTest $Exe $ProfileRoot @('--example') 25
try{
    $h=$p.MainWindowHandle
    $ui=Get-StudioRoot $p.Id
    Wait-StudioCatalog 'Expedition Pass' 'Find an offer, project or action'
    Invoke-StudioButton $ui 'Find an offer, project or action'
    $name='Search offers, pages, actions and projects'
    $query=Get-TestField $name
    (Read-UtmValue $query).SetValue('pass')
    foreach($size in 'standard','compact','medium'){Test-UtmView 'find' $size $name 'pass' 'Close quick find'}
    Invoke-StudioButton $ui 'Close quick find'
    Invoke-StudioButton $ui 'New offer'
    $field=Get-TestField 'newName'
    (Read-UtmValue $field).SetValue('Summit lookout')
    foreach($size in 'standard','compact','medium'){Test-UtmView 'form' $size 'newName' 'Summit lookout' 'Create offer'}
    Invoke-StudioButton $ui 'Cancel'
    $null=Find-StudioElement $ui 'New offer'
    if((Read-StudioText $ui).Contains('Summit lookout')){throw 'Canceled changes appeared in the catalog'}
    if(!$p.CloseMainWindow() -or !$p.WaitForExit(10000) -or $p.ExitCode -ne 0){throw 'Could not close the isolated catalog'}
    $views|ConvertTo-Json -Depth 8|Set-Content -LiteralPath "$Capture.viewports.json" -Encoding utf8NoBOM
}finally{Close-StudioTest $p}
