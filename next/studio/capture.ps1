param([switch]$NativePackage,[switch]$TaggedIcons,[switch]$KeepProfile,[string]$Mode="catalog",[string]$File="--example",[string]$Build="debug",[string]$Name="first",[int]$Timeout=18,[string]$SdkRoot="$env:TEMP/utm5-nsis-tools-1228")
$ErrorActionPreference="Stop"
$root=Join-Path $PSScriptRoot ("target/ux-"+[Guid]::NewGuid().ToString("N"))
$null=New-Item -ItemType Directory -Path $root
. "$PSScriptRoot/test-profile.ps1"
[IO.File]::WriteAllText((Join-Path $root 'DISPOSABLE-UTM-CAPTURE'),[IO.Path]::GetFileName($root))
$completed=$false
$Capture=Join-Path $PSScriptRoot "target/$Name"
. "$PSScriptRoot/window-capture.ps1"
$exe=Join-Path $PSScriptRoot "target/$Build/utm-desktop.exe"
$info=[Diagnostics.ProcessStartInfo]::new($exe)
$info.WorkingDirectory=$root
$info.UseShellExecute=$false
$info.Environment.Clear()
foreach($key in 'SystemRoot','SystemDrive','WINDIR','COMSPEC','NUMBER_OF_PROCESSORS','PROCESSOR_ARCHITECTURE','PATHEXT'){
    $info.Environment[$key]=[Environment]::GetEnvironmentVariable($key)
}
$info.Environment['PATH']="$env:SystemRoot\System32"
foreach($key in 'TEMP','TMP','LOCALAPPDATA','APPDATA','HOME','USERPROFILE','UEM_AGENT_HOME'){$info.Environment[$key]=$root}
# Only the disposable visual harness needs compositing while another window covers it.
$info.Environment['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']='--disable-backgrounding-occluded-windows'
if($Mode.StartsWith('accesscontrast')){
    $info.Environment['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']+=' --force-high-contrast --force-prefers-reduced-motion'
}
if($Mode -eq 'accessscale'){
    $info.Environment['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS']+=' --force-device-scale-factor=1.5'
}
$info.Environment['UTM_STUDIO_TEST']=$Mode
$info.Environment['UEM_TEST_NO_GLOBAL_UEFN_PROBE']='1'
if($Mode -eq 'shared' -or $Mode.StartsWith('drafts') -or $Mode.StartsWith('developer') -or $Mode.StartsWith('artwork')){
    $File=python "$PSScriptRoot/../tests/replay.py" --create $root
    if($LASTEXITCODE -or !(Test-Path -LiteralPath $File)){throw 'Failed to prepare fixture'}
}
if($Mode -eq 'shared'){
    python "$PSScriptRoot/../tests/shared_session.py" prepare $root
    if($LASTEXITCODE){throw 'Could not prepare synthetic shared draft'}
}
if($Mode -eq 'filmagent'){
    $sourceFile=Join-Path $PSScriptRoot 'target/film-example.json'
    if(!(Test-Path -LiteralPath $sourceFile)){throw 'Capture film mode first'}
    $null=New-Item -ItemType File -Path (Join-Path $root 'DISPOSABLE-UTM-TEST')
    $dir=Join-Path $root 'SummitIsles'
    $null=New-Item -ItemType Directory -Path "$dir/Content"
    $File=Join-Path $dir 'SummitIsles.uefnproject'
    [IO.File]::WriteAllText($File,'{"title":"Summit Isles","plugins":[{"name":"SummitIsles","bIsRoot":true}]}')
    $out = & "$PSScriptRoot/../target/debug/utm.exe" generate $sourceFile | ConvertFrom-Json
    if($LASTEXITCODE -or !$out.verse){throw 'Failed to generate a real managed file for the local capture'}
    [IO.File]::WriteAllText("$dir/Content/managed_transactions.verse",[string]$out.verse)
}
if($Mode.StartsWith('settings')){
    $fixtureArgs=@("$PSScriptRoot/../tests/update_fixture.py",$root)
    if($NativePackage){$fixtureArgs+='--native'}
    $pin=python @fixtureArgs
    if($LASTEXITCODE -or $pin -notmatch '^[0-9a-f]{64}$'){throw 'Could not prepare package fixture'}
    $info.Environment['UTM_TEST_MANIFEST_SHA']=$pin
}
if($Mode.StartsWith('incoming')){
    $fixture=python "$PSScriptRoot/../tests/incoming_fixture.py" $root
    if($LASTEXITCODE -or !(Test-Path -LiteralPath $fixture)){throw 'Could not create drop fixtures'}
}
if($Mode -eq 'themefailure'){
    # A non-file target in this test's private root makes rename fail on every host.
    $null=New-Item -ItemType Directory -Path (Join-Path $root 'UTM-Studio/studio.json') -Force
}
if($Mode.StartsWith('matrixpages')){
    $File=python "$PSScriptRoot/../tests/matrix_fixture.py" $root
    if($LASTEXITCODE -or !(Test-Path -LiteralPath $File)){throw 'Could not prepare multi-page listing fixture'}
}
if($Mode.StartsWith('checks')){
    $File=python "$PSScriptRoot/../tests/validation_fixture.py" $root
    if($LASTEXITCODE -or !(Test-Path -LiteralPath $File)){throw 'Could not create validation fixture'}
}
if($Mode.StartsWith('artwork')){
    $opts=@()
    if($TaggedIcons){$opts+=@('--modules',"$SdkRoot/node_modules")}
    $artInventory=python "$PSScriptRoot/../tests/tagged_icons.py" --create $root @opts
    if($LASTEXITCODE){throw 'Cannot prepare legacy PNGs'}
    [IO.File]::WriteAllText("$Capture-icons.json",$artInventory)
    Copy-Item -LiteralPath "$PSScriptRoot/../../electron/assets/adept-insignia.png" -Destination (Join-Path $root 'UTM-Studio/artwork.png')
}
if($Mode.StartsWith('guides')){
    python "$PSScriptRoot/../tests/guide_history.py" --seed $root
    if($LASTEXITCODE){throw 'Cannot prepare legacy agent guides'}
}
if($File -and $File -ne 'home'){$info.ArgumentList.Add($File)}
$log=Join-Path $root 'UTM-Studio/acceptance.jsonl'
$watch=[Diagnostics.Stopwatch]::StartNew()
$p=[Diagnostics.Process]::Start($info)
try{
    if($Mode -eq 'startupdead'){
        . "$PSScriptRoot/uia.ps1"
        $condition=[System.Windows.Automation.AndCondition]::new(
            [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ProcessIdProperty,$p.Id),
            [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty,'#32770'))
        do{
            Start-Sleep -Milliseconds 125
            $p.Refresh()
            $ui=[System.Windows.Automation.AutomationElement]::RootElement.FindFirst([System.Windows.Automation.TreeScope]::Children,$condition)
        }while(!$p.HasExited -and !$ui -and $watch.Elapsed.TotalSeconds -lt 22)
        if($p.HasExited -or !$ui -or $ui.Current.ProcessId -ne $p.Id){throw 'No visible startup diagnosis'}
        $h=[IntPtr]$ui.Current.NativeWindowHandle
        $help=Read-StudioText $ui
        if(!$help.Contains('did not respond after a retry') -or !$help.Contains('repair Microsoft Edge WebView2') -or !$help.Contains('local drafts')){throw 'Incomplete startup diagnosis'}
        Save-View 'diagnosis'
        # Some sessions expose MB_OK as an HWND Button with IDCANCEL and
        # ControlType.Pane. Require the sole enabled native button on our
        # already identified message box, and verify its control ID and PID.
        $buttons=@(Get-StudioNodes $ui | Where-Object { $_.Current.ClassName -eq 'Button' })
        if($buttons.Count -ne 1){throw 'Expected one native dismissal control'}
        $button=$buttons[0].Current
        $id=[int]$button.AutomationId
        $child=[IntPtr]$button.NativeWindowHandle
        if($id -notin @(1,2) -or !$button.IsEnabled -or $button.ProcessId -ne $p.Id -or
           $child -eq [IntPtr]::Zero -or [UtmWindow]::GetDlgItem($h,$id) -ne $child){
            throw 'Invalid dismissal control in startup diagnosis'
        }
        "Verified unique Button with native ID $id on the correct process and diagnosis window"
        [void][UtmWindow]::SendMessage($child,0x00F5,0,[string]'') # BM_CLICK
        if(!$p.WaitForExit(5000)){throw 'No exit after diagnosis'}
        $contents=@(Get-Content -LiteralPath (Join-Path $root 'UTM-Studio/trace.txt'))
        $steps=($contents|Where-Object {$_ -like 'startup *'}) -join '/'
        if($p.ExitCode -ne 1 -or $steps -ne 'startup Ping/startup Reload/startup Explain' -or $contents -contains 'presented'){throw "Unexpected startup path $steps"}
        $contents|Set-Content -LiteralPath "$Capture.log"
        $completed=$true
        "Permanent blank showed and dismissed the Windows diagnosis after one reload"
        return
    }
    do{
        $p.Refresh()
        if($p.HasExited){throw "Launch failed $($p.ExitCode)"}
        $h=$p.MainWindowHandle
        if($h -ne [IntPtr]::Zero -and (Test-Path -LiteralPath $log)){break}
        Start-Sleep -Milliseconds 50
    }while($watch.Elapsed.TotalSeconds -lt $Timeout)
    if(!(Test-Path -LiteralPath $log)){Get-Content (Join-Path $root "UTM-Studio/trace.txt") -ErrorAction SilentlyContinue;throw "Missing UI report in $root"}
    if($h -eq [IntPtr]::Zero){throw "Missing window in $root"}
    "Ready $($watch.ElapsedMilliseconds) ms incl 360ms settle · PID $($p.Id) · DPI $([UtmWindow]::GetDpiForWindow($h))"
    if($Mode -ne 'catalog'){
        # Compact and medium tests use the same initial logical client size
        # as Linux. Never resize a window after its first renderer receipt.
        $i=0
        $done=$false
        while(!$done -and $watch.Elapsed.TotalSeconds -lt [Math]::Max(80,$Timeout) -and !$p.HasExited){
            $lines=@(Get-Content -LiteralPath $log)
            while($i -lt $lines.Count){
                if(!$lines[$i].EndsWith("}")){break}
                $row=$lines[$i] | ConvertFrom-Json
                $i++
                if($Mode -eq 'shared' -and $row.localPeer){
                    $peer=python "$PSScriptRoot/../tests/shared_session.py" verify $root
                    if($LASTEXITCODE){throw 'Two-client revision check failed'}
                    $peer | Set-Content -LiteralPath "$Capture-peer.json" -Encoding utf8NoBOM
                }
                if($Mode -eq 'filmagent' -and $row.filmPeer){
                    $peer=& node "$PSScriptRoot/../tests/film-client.mjs" $SdkRoot $row.filmPeer $root
                    if($LASTEXITCODE){throw 'Local peer test failed'}
                    $peer | Set-Content -LiteralPath "$Capture-peer.json" -Encoding utf8NoBOM
                }
                if($Mode -eq 'film' -and $row.demoCatalog){
                    [IO.File]::WriteAllText((Join-Path $PSScriptRoot 'target/film-example.json'),($row.demoCatalog|ConvertTo-Json -Compress -Depth 70))
                }
                if($row.label -eq 'ready' -and $row.runtime.backend -eq 'win32' -and $i -eq 1){
                    $client=if($Mode.EndsWith('compact')){@(708,609)}elseif($Mode.EndsWith('medium')){@(1092,729)}else{$null}
                    if($client -and ([math]::Abs($row.width-$client[0]) -gt 2 -or [math]::Abs($row.height-$client[1]) -gt 2)){
                        throw "Unexpected initial viewport $($row.width) by $($row.height) for $Mode"
                    }
                }
                if($row.capture -and $row.label -match '^[a-z0-9-]+$'){
                    if (!$row.sequence) { throw 'Missing frame sequence' }
                    Save-View $row.label $row.panel
                    [IO.File]::WriteAllText((Join-Path $root 'UTM-Studio/capture.ack'),[string]$row.sequence)
                    if($row.overflow.Count){
                        Copy-Item -LiteralPath $log -Destination "$Capture.jsonl" -Force
                        throw "Overflow $($row.label) $($row.overflow|ConvertTo-Json -Compress)"
                    }
                }
                if($row.label -eq 'ready' -and ($row.runtime.backend -ne 'win32' -or !$row.runtime.engine)){
                    throw "Missing WebView2 runtime receipt"
                }
                if($row.error){
                    Save-View 'failure'
                    Copy-Item -LiteralPath $log -Destination "$Capture.jsonl" -Force
                    throw "Interaction failed $($row | ConvertTo-Json -Compress)"
                }
                if($row.done){$done=$true;break}
            }
            Start-Sleep -Milliseconds 80
        }
        if($Mode -eq 'shared'){
            Get-Content -LiteralPath $log | Where-Object {$_ -notmatch '"localPeer"'} | Set-Content -LiteralPath "$Capture.jsonl" -Encoding utf8NoBOM
        }else{Copy-Item -LiteralPath $log -Destination "$Capture.jsonl" -Force}
        if(!$done){throw "Timeout with $i events"}
        if($Mode.StartsWith('artwork')){
            $old=($artInventory | ConvertFrom-Json -AsHashtable).files
            $content=Join-Path $root 'Pine Ridge/Content'
            if(@(Get-ChildItem -Force -File -Recurse -LiteralPath $content).Count -ne $old.Count){throw 'Project inventory changed'}
            foreach($key in $old.Keys){
                if((Get-FileHash -LiteralPath (Join-Path $content $key)).Hash -ne $old[$key]){throw "Artwork changed $key"}
            }
            "Preserved all $($old.Count) original project files"
        }
        if($Mode.StartsWith('guides')){
            python "$PSScriptRoot/../tests/guide_history.py" --verify $root
            if($LASTEXITCODE){throw 'Guide upgrade did not preserve the exact originals'}
        }
        if($Mode.StartsWith('startup')){
            $contents=@(Get-Content -LiteralPath (Join-Path $root 'UTM-Studio/trace.txt'))
            $steps=($contents|Where-Object {$_ -like 'startup *'}) -join '/'
            $expected=if($Mode -eq 'startupblank'){'startup Ping/startup Reload'}else{'startup dropped/startup Ping'}
            if($steps -ne $expected){throw "Unexpected startup path $steps"}
            $contents|Set-Content -LiteralPath "$Capture.log"
        }
        $completed=$true
        "$Mode passed with $i receipts"
        return
    }
    Start-Sleep -Milliseconds 1450
    Save-View 'start'
    foreach ($v in @(@(1050,736,'medium'),@(761,626,'compact'),@(1456,920,'standard'))){
        $r=[int[]]::new(4)
        [void][UtmWindow]::GetClientRect($h,$r)
        [void][UtmWindow]::SetWindowPos($h,[IntPtr]::Zero,0,0,$v[0],$v[1],22)
        Start-Sleep -Milliseconds 880
        Save-View $v[2]
    }
    if(Test-Path -LiteralPath $log){Get-Content $log;Copy-Item -LiteralPath $log -Destination "$Capture.jsonl" -Force}
    else{throw "No renderer receipt in $root"}
    $completed=$true
}finally{
    $p.Refresh()
    if(!$p.HasExited){[void]$p.CloseMainWindow();if(!$p.WaitForExit(3500)){$p.Kill();[void]$p.WaitForExit(3000)}}
    $stopped=$p.HasExited
    $p.Dispose()
    if($completed -and $stopped -and !$KeepProfile){
        try{Remove-StudioCaptureProfile $root}
        catch {Write-Warning "Cleanup deferred for $root. $($_.Exception.Message)"}
    }else{"Retained disposable runtime $root"}
}
