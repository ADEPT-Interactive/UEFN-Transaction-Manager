param([string]$Build='release')
$ErrorActionPreference='Stop'
$src=Get-Content "$PSScriptRoot/smoke.ps1" -Raw
Invoke-Expression $src.Substring($src.IndexOf('$ErrorActionPreference'),$src.IndexOf('$exe=')-$src.IndexOf('$ErrorActionPreference'))
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
$exe=Join-Path $PSScriptRoot "target/$Build/utm-desktop.exe"
$dir=Join-Path $env:TEMP ("utm-detect-"+[guid]::NewGuid())
$log=Join-Path $dir 'UnrealEditorFortnite/Saved/Logs/UnrealEditorFortnite.log'
$proj=Join-Path $dir 'New island/Aurora.uefnproject'
New-Item -ItemType Directory (Split-Path $log),"$dir/New island/Content" | Out-Null
'{}'|Set-Content $proj -Encoding utf8NoBOM
Copy-Item "$PSScriptRoot/../tests/static.fixture" "$dir/New island/Content/managed_transactions.verse"
$info=[Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute=$false
$info.Environment["LOCALAPPDATA"]=$dir
$p=[Diagnostics.Process]::Start($info)
try{
 if(!$p.WaitForInputIdle(8000)){throw 'No window'}
 $p.Refresh()
 $h=$p.MainWindowHandle
 $window=[System.Windows.Automation.AutomationElement]::FromHandle($h)
 Invoke-Control 133
 if((Read-Control 12) -notmatch 'No readable UEFN log'){throw "Missing log $(Read-Control 12)"}
 "Successfully opened project '$proj'`nCurrent project was closed"|Set-Content $log
 Invoke-Control 133
 if((Read-Control 12) -notmatch 'No open project'){throw "Closed project $(Read-Control 12)"}
 "Successfully opened project '$proj'"|Add-Content $log
 foreach($answer in 7,6){
    Invoke-Control 133
    Start-Sleep -Milliseconds 300
    $nodes=$window.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
    $dialog=$nodes[0].Current
    if($dialog.Name -ne 'Open detected project' -or $dialog.ClassName -ne '#32770' -or $dialog.ProcessId -ne $p.Id -or !$nodes[3].Current.Name.Contains($proj)){throw "Wrong project confirmation $(Read-Control 12)"}
    [void][UtmWindow]::SendMessage([UtmWindow]::GetDlgItem([intptr]$dialog.NativeWindowHandle,$answer),245,0,0)
    Start-Sleep -Milliseconds 200
    if($answer -eq 7 -and (Read-Control 107)){throw 'Opened without approval'}
 }
 if((Read-Control 3) -ne 'Aurora' -or (Read-Control 107) -notmatch 'VIP'){throw "Wrong catalog $(Read-Control 12)"}
 "Native project discovery passed for a missing log, a closed project, decline, approval and a descriptor path with spaces."
}finally{
 if(!$p.HasExited){[void]$p.CloseMainWindow();if(!$p.WaitForExit(4000)){$p.Kill();$p.WaitForExit()}}
 $p.Dispose()
 if($dir.StartsWith((Join-Path $env:TEMP 'utm-detect-')) -and (Split-Path $dir) -eq $env:TEMP){Remove-Item -LiteralPath $dir -Recurse -Force}
}
