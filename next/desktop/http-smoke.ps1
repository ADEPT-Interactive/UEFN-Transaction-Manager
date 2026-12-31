param([string]$Pair,[switch]$Absent,[switch]$First,[Parameter(Mandatory)][string]$SdkRoot,[string]$Build='debug',[string]$Capture)
$ErrorActionPreference="Stop"
$PSNativeCommandUseErrorActionPreference=$true
$src=Get-Content "$PSScriptRoot/smoke.ps1" -Raw
Invoke-Expression $src.Substring($src.IndexOf('$ErrorActionPreference'),$src.IndexOf('$exe=')-$src.IndexOf('$ErrorActionPreference'))
$exe=Join-Path $PSScriptRoot "target/$Build/utm-desktop.exe"
if($Pair){
 $exe=Join-Path $Pair 'utm-desktop.exe'
 $expected=(Get-Content "$PSScriptRoot/evidence/windows-gui.json" -Raw | ConvertFrom-Json).sha256
 if((Get-FileHash -LiteralPath $exe).Hash -ne $expected){throw "Unexpected archive binary"}
}
$dir=Join-Path $env:TEMP ("utm-shared-"+[guid]::NewGuid())
$project=Join-Path $dir 'Aurora.uefnproject'
$file=Join-Path $dir 'Content/managed_transactions.verse'
New-Item -ItemType Directory "$dir/Content" | Out-Null
'{}' | Set-Content -LiteralPath $project -Encoding utf8NoBOM
New-Item -ItemType Directory "$dir/Content/Icons" | Out-Null
Set-Content -LiteralPath "$dir/Content/Icons/Pass.uasset" -Value 'synthetic package presence only'
if($Absent){
 if($First){throw "Choose one project fixture"}
}elseif($First){
 $empty=Get-Content -LiteralPath "$PSScriptRoot/../tests/catalog.json" -Raw | ConvertFrom-Json
 $empty.entitlements=@()
 $empty.bundles=@()
 $empty.storefrontMembership.focused=@()
 $empty.storefrontMembership.allOffers=@()
 $empty | ConvertTo-Json -Depth 12 | Set-Content -LiteralPath "$dir/empty.json" -Encoding utf8NoBOM
 $result=& "$PSScriptRoot/../target/release/utm.exe" generate "$dir/empty.json" | ConvertFrom-Json
 [IO.File]::WriteAllText($file,$result.verse)
}else{
Copy-Item "$PSScriptRoot/../tests/static.fixture" $file
}
if(!$Absent){$hash=(Get-FileHash $file).Hash}
$info=[Diagnostics.ProcessStartInfo]::new($exe)
$info.UseShellExecute=$false
$info.Environment["LOCALAPPDATA"]=$dir
foreach($value in $project,'--agent-port','0'){$info.ArgumentList.Add($value)}
$p=[Diagnostics.Process]::Start($info)
try{
 if(!$p.WaitForInputIdle(8000)){throw 'no window'}
 $p.Refresh()
 $h=$p.MainWindowHandle
 $label=Read-Control 15
 if($label -notmatch 'http://127\.0\.0\.1:\d+/mcp'){throw "No server $label $(Read-Control 12)"}
 $url=$Matches[0]
 if($Absent){
    node "$PSScriptRoot/../tests/http-client.mjs" $SdkRoot $url $p.Id $dir absent
    if(Test-Path -LiteralPath $file){throw 'Unauthorized first-source initialization'}
    "First-run texture references refused without authenticated editor."
    return
 }
 if($First){
    $new=node "$PSScriptRoot/../tests/http-client.mjs" $SdkRoot $url $p.Id $dir first | ConvertFrom-Json
    if((Read-Control 107) -ne 'Shore pass' -or (Read-Control 108) -ne '750' -or !(Read-Control 15).Contains($new.revision)){throw 'First catalog GUI mismatch'}
    $bak=Get-ChildItem "$dir/UTM5-preview" -Filter original.utmbak -Recurse
    if((Get-FileHash $bak.FullName).Hash -ne $hash -or (Get-FileHash $file).Hash -eq $hash){throw 'Creation recovery mismatch'}
    Save-View 'initial'
    "Empty managed catalog CRUD and approval passed with shared revision $($new.revision)."
    return
 }
 # Exercise the human import path with a foreign mount. No editor call is permitted.
 Add-Type -AssemblyName UIAutomationClient
 Add-Type -AssemblyName UIAutomationTypes
 $window=[System.Windows.Automation.AutomationElement]::FromHandle($h)
 Invoke-Control 120
 $foreign='/Other/Icons/Pass.Pass'
 Invoke-Control 107 $foreign
 Invoke-Control 110
 Start-Sleep -Milliseconds 250
 $nodes=$window.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
 $dialog=$nodes[0].Current
 if($dialog.Name -ne 'Adopt project texture' -or $dialog.ClassName -ne '#32770' -or $dialog.ProcessId -ne $p.Id -or !$nodes[3].Current.Name.Contains($foreign)){throw "Wrong adoption confirmation"}
 [void][UtmWindow]::SendMessage([UtmWindow]::GetDlgItem([intptr]$dialog.NativeWindowHandle,6),245,0,0)
 $timeout=[Diagnostics.Stopwatch]::StartNew()
 while((Read-Control 12) -notmatch 'EDITOR_PROJECT_MISMATCH' -and $timeout.ElapsedMilliseconds -lt 4000){Start-Sleep -Milliseconds 50}
 if((Read-Control 12) -notmatch 'EDITOR_PROJECT_MISMATCH' -or (Read-Control 107) -ne $foreign -or (Read-Control 15) -ne $label -or (Get-FileHash $file).Hash -ne $hash){throw "Foreign adoption changed draft or source $(Read-Control 12)"}
 Save-View 'wrong-project'
 Invoke-Control 113
 "Windows settings retained invalid path for correction and refused foreign import without a revision change."
 $reply=node "$PSScriptRoot/../tests/http-client.mjs" $SdkRoot $url | ConvertFrom-Json
 if((Read-Control 107) -ne $reply.name -or (Read-Control 108) -ne "$($reply.price)" -or !(Read-Control 15).Contains($reply.revision)){throw "GUI mismatch $(Read-Control 15) $(Read-Control 107)"}
 if((Get-FileHash $file).Hash -ne $hash){throw 'Source changed'}
 Save-View 'shared'
 Invoke-Control 111
 if((Read-Control 108) -eq '650' -or (Read-Control 15).Contains($reply.revision)){throw 'GUI undo did not advance shared revision'}
 $saved=node "$PSScriptRoot/../tests/http-client.mjs" $SdkRoot $url $p.Id $dir | ConvertFrom-Json
 if((Get-FileHash $file).Hash -eq $hash -or !(Read-Control 15).Contains($saved.revision)){throw 'No matching GUI save revision'}
 $bak=Get-ChildItem "$dir/UTM5-preview" -Filter original.utmbak -Recurse
 if((Get-FileHash $bak.FullName).Hash -ne $hash){throw 'Backup mismatch'}
 Save-View 'saved'
 "Authorized agent save advanced to $($saved.revision), verified clean matching revision and source backup."
 "MCP SDK and desktop agree on revision $($reply.revision), name and price. Undo advanced the revision. Source unchanged until separate save approval."
}finally{
 if(!$p.HasExited){$p.Kill();$p.WaitForExit()}
 $p.Dispose()
 if($dir.StartsWith((Join-Path $env:TEMP 'utm-shared-')) -and (Split-Path $dir) -eq $env:TEMP){Remove-Item -LiteralPath $dir -Recurse -Force}
}
