# Only dot-source from the digest-checked, unregistered package tests.
$ErrorActionPreference='Stop'
. "$PSScriptRoot/../studio/uia.ps1"
. "$PSScriptRoot/../studio/window-capture.ps1"
$profileDir=[IO.DirectoryInfo]$ProfileRoot
if($profileDir.Name -ne 'Synthetic' -or $profileDir.Parent.Name -notlike 'utm-restart-*' -or
    $profileDir.Parent.Parent.FullName -ne [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') -or
    $Exe -ne (Join-Path $profileDir.Parent.FullName 'New UTM copy/utm-desktop.exe') -or
    (Get-FileHash -LiteralPath $Exe).Hash -ne $ExpectedHash -or
    !(Test-Path -LiteralPath "$ProfileRoot/DISPOSABLE-UTM-TEST")) {throw 'Expected a disposable Studio release'}
# A WebView2 provider may publish navigation controls before the first offer
# has a screen rectangle. Do not invoke an offscreen or still-moving control.
function Wait-StudioCatalog([string]$Original,[string]$Action){
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $prev=$null
    $stable=0
    do{
        if($p.HasExited -or $p.Path -ne $Exe -or $ui.Current.ProcessId -ne $p.Id){throw 'Lost the disposable application'}
        try{
            $first=Get-TestField 'offerName'
            $button=Find-StudioElement $ui $Action 'Button' 9000
            $rect=$button.Current.BoundingRectangle
            $form=$first.Current.BoundingRectangle
            $window=$ui.Current.BoundingRectangle
            $layout="$rect/$form"
            if((Read-UtmValue $first).Current.Value -ceq $Original -and $button.Current.IsEnabled -and
               !$button.Current.IsOffscreen -and !$first.Current.IsOffscreen -and $rect.Width -gt 20 -and
               $form.Height -gt 20 -and $window.Contains($rect) -and $window.Contains($form) -and $prev -eq $layout){
                $stable++
            }else{$stable=0}
            $prev=$layout
        }catch [System.Windows.Automation.ElementNotAvailableException]{$stable=0}
        if($stable -ge 2){return}
        Start-Sleep -Milliseconds 110
    }while($clock.ElapsedMilliseconds -lt 12000)
    throw "Initial form did not settle ($Action)"
}
function Read-UtmValue($Control){
    $Control.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
}
function Get-TestField([string]$Name){
    $end=[Diagnostics.Stopwatch]::StartNew()
    do {
        foreach($e in (Get-StudioNodes $ui)){
            if($e.Current.ControlType.ProgrammaticName -in 'ControlType.ComboBox','ControlType.Edit' -and
               ($e.Current.Name -ceq $Name -or $e.Current.AutomationId -ceq $Name)){
                $pattern=$null
                if($e.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern,[ref]$pattern)){return $e}
            }
        }
        Start-Sleep -Milliseconds 75
    }while($end.ElapsedMilliseconds -lt 7500)
    $names=(Get-StudioNodes $ui)|Where-Object {$_.Current.ControlType.ProgrammaticName -in 'ControlType.ComboBox','ControlType.Edit'}|ForEach-Object {$_.Current.AutomationId}
    throw "Missing test input $Name [$(($names -join ' / '))]"
}
