param([string]$SdkRoot="$env:TEMP/utm5-nsis-tools-1228",[string]$Build="debug",[string]$Pair,[ValidateSet('standard','first','absent','migration','custom')][string]$Case='standard')
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
. "$PSScriptRoot/uia.ps1"
$root=Join-Path $env:TEMP ('utm-uia-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path "$root/Content/Icons"
$null=New-Item -ItemType File -Path "$root/DISPOSABLE-UTM-TEST"
$project=Join-Path $root "Aurora.uefnproject"
$source=Join-Path $root "Content/managed_transactions.verse"
'{}'|Set-Content -LiteralPath $project -Encoding utf8NoBOM
if($Pair){$exe=Join-Path $Pair "utm-desktop.exe";$cli=Join-Path $Pair 'utm.exe'}
else{$exe=Join-Path $PSScriptRoot "target/$Build/utm-desktop.exe";$cli=Join-Path $PSScriptRoot "../target/release/utm.exe"}
if($Case -ne 'absent'){
    'package presence only' | Set-Content -LiteralPath "$root/Content/Icons/Pass.uasset"
    if($Case -eq 'custom'){
        $source=Join-Path $root 'Content/Crew_Store.verse'
        $original=[IO.File]::ReadAllText("$PSScriptRoot/../tests/static.fixture").Replace('# managed_transactions.verse','# Crew_Store.verse')
        [IO.File]::WriteAllText($source,$original)
        $tagBackup=python "$PSScriptRoot/../tests/tagged_backup.py" $root
    }elseif($Case -eq 'migration'){
        Copy-Item -LiteralPath "$PSScriptRoot/../tests/adoption-before.fixture" -Destination $source
        $manifest=& $cli export $source|ConvertFrom-Json
        foreach($item in $manifest.entitlements){
            if($item.iconTexture -notmatch '^[A-Za-z_][A-Za-z0-9_]*\.[A-Za-z_][A-Za-z0-9_]*$'){throw 'Bad asset reference'}
            $folder,$leaf=$item.iconTexture.Split('.')
            $null=New-Item -ItemType Directory -Path "$root/Content/$folder" -Force
            'fixture only' |Set-Content -LiteralPath "$root/Content/$folder/$leaf.uasset"
        }
    }elseif($Case -eq 'first'){
        $seed=Get-Content "$PSScriptRoot/../tests/catalog.json" -Raw|ConvertFrom-Json
        $seed.entitlements=@();$seed.bundles=@();$seed.storefrontMembership.allOffers=@();$seed.storefrontMembership.focused=@()
        $seed|ConvertTo-Json -Depth 20|Set-Content "$root/empty.json" -Encoding utf8NoBOM
        $generated=& $cli generate "$root/empty.json" | ConvertFrom-Json
        [IO.File]::WriteAllText($source,$generated.verse)
    }else{Copy-Item -LiteralPath "$PSScriptRoot/../tests/static.fixture" -Destination $source}
    $before=(Get-FileHash -LiteralPath $source).Hash
}
$launchArgs=@($project,'--agent-port','0')
if($Case -eq 'custom'){$launchArgs+=@('--target','Crew_Store.verse')}
$p=New-StudioTest $exe $root $launchArgs
$step='initial navigation'
try{
    $ui=Get-StudioRoot $p.Id
    Invoke-StudioButton $ui 'Agent access'
    try{$null=Find-StudioElement $ui 'Stop access' 'Button' 1700}catch{
        Invoke-StudioButton $ui 'Agent access'
        $null=Find-StudioElement $ui 'Stop access'
    }
    $step='read scoped configuration'
    $config=Read-StudioText $ui
    if($config -notmatch 'http://127\.0\.0\.1:\d+/mcp/project/[0-9a-f]{24}'){throw 'Missing endpoint'}
    $url=$Matches[0]
    $env:UTM_STUDIO_UIA="1"
    $step='SDK exchange'
    $result=node "$PSScriptRoot/../tests/http-client.mjs" $SdkRoot $url $p.Id $root $Case
    $step='shared revision and restore'
    if($Case -eq 'absent'){
        if(Test-Path -LiteralPath $source){throw 'Missing source created without asset verification'}
    }else{
        $saved=$result|ConvertFrom-Json
        if(!$saved.revision){throw 'No final revision from SDK'}
        # UIA invalidates a subtree whenever a session closes. Wait for a stable post-close tree.
        $settle=[Diagnostics.Stopwatch]::StartNew()
        do {
            $current=Read-StudioText $ui
            if($current.Contains($saved.revision)){break}
            Start-Sleep -Milliseconds 90
        }while($settle.Elapsed.TotalSeconds -lt 4)
        if(!$current.Contains($saved.revision)){throw "Different desktop and SDK revisions. Expected $($saved.revision) in the disposable project. UIA characters $($current.Length)."}
        if($Case -eq 'migration'){
            $expected=Get-FileHash -LiteralPath "$PSScriptRoot/../tests/adoption-after.golden"
            if((Get-FileHash -LiteralPath $source).Hash -ne $expected.Hash){throw 'Saved Verse differs from 4.6.1'}
        }
        Invoke-StudioButton $ui 'Offers'
        Start-Sleep -Milliseconds 140
        $fields=Read-StudioText $ui
        if(!$fields.Contains($saved.name) -or !$fields.Contains("$($saved.price)")){throw 'Shared offer fields do not match'}
        $old=Get-ChildItem "$root/UTM-Studio/Recovery" -Filter original.utmbak -Recurse
        if((Get-FileHash $old.FullName).Hash -ne $before -or (Get-FileHash $source).Hash -eq $before){throw "Incorrect recovery record"}
        Invoke-StudioButton $ui 'Recovery'
        if($Case -eq 'custom'){
            # Relocated packages do not build Studio in the extraction.
            # Keep the test captures in the excluded output directory.
            $step='capture recovery list'
            $null=[IO.Directory]::CreateDirectory((Join-Path $PSScriptRoot 'target'))
            $Capture=Join-Path $PSScriptRoot 'target/archived'
            . "$PSScriptRoot/window-capture.ps1"
            $h=$p.MainWindowHandle
            $null=Find-StudioElement $ui 'Review'
            Start-Sleep -Milliseconds 350
            Save-View 'list'
            $step='review archived backup'
            Invoke-StudioButton $ui 'Review'
            $null=Find-StudioElement $ui 'Load into draft'
            Start-Sleep -Milliseconds 280
            Save-View 'preview'
            $disk=(Get-FileHash -LiteralPath $source).Hash
            Invoke-StudioButton $ui 'Load into draft'
            $null=Find-StudioElement $ui 'Undo · Ctrl+Z' 'Button' 4200
            if((Get-FileHash $source).Hash -ne $disk){throw 'Draft restore touched disk'}
            $null=Find-StudioElement $ui '2 fields changed' ''
            Invoke-StudioButton $ui 'Undo · Ctrl+Z'
            try{$null=Find-StudioElement $ui 'No changes to review' ''}catch{
                Save-View 'after-undo';throw
            }
            Invoke-StudioButton $ui 'Recovery'
            if((Get-FileHash -LiteralPath $tagBackup).Hash -ne $before){throw 'Legacy backup changed'}
            if(Test-Path -LiteralPath "$root/Content/managed_transactions.verse"){throw 'Wrong default file created'}
        }
        Invoke-StudioButton $ui 'Restore'
        $null=Find-StudioElement $ui 'Review disk restore' '' 
        $buttons=Get-StudioNodes $ui |Where-Object {$_.Current.ControlType.ProgrammaticName -eq "ControlType.Button" -and $_.Current.Name -eq 'Restore'}
        $control=@($buttons)[-1]
        $control.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
        $restoreWait=[Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 75
            $actual=(Get-FileHash -LiteralPath $source).Hash
        } while($actual -ne $before -and $restoreWait.Elapsed.TotalSeconds -lt 8)
        if($actual -ne $before){throw 'Original managed source not restored'}
        # File replacement completes in the backend before the WebView's
        # modal is dismissed. Invoking a background navigation button during
        # that gap can be ignored, even after the original hash is back.
        $step='wait for restored page'
        $settle=[Diagnostics.Stopwatch]::StartNew()
        $stable=0
        $sawPrompt=$false
        $previous=$null
        do{
            try{
                $text=Read-StudioText $ui
                if($text.Contains('Review disk restore')){$sawPrompt=$true}
                $button=if($text.Contains('Agent access') -and !$text.Contains('Review disk restore')){Find-StudioElement $ui 'Agent access' 'Button' 350}
                $rect=$button.Current.BoundingRectangle
                if($button -and !$text.Contains('Review disk restore') -and $text.Contains('Browse backups') -and $button.Current.IsEnabled -and
                   !$button.Current.IsOffscreen -and $rect.Width -gt 20 -and $rect.Height -gt 10 -and
                   $ui.Current.BoundingRectangle.Contains($rect) -and $previous -eq $rect){
                    $stable++
                }else{$stable=0}
                $previous=$rect
            }catch [System.Windows.Automation.ElementNotAvailableException]{$stable=0}
            if($stable -ge 2){break}
            Start-Sleep -Milliseconds 85
        }while($settle.ElapsedMilliseconds -lt 8500)
        if($stable -lt 2){throw 'The restored project did not return to the Recovery page'}
        Write-Output "Desktop after restore · $Case · prompt after hash $sawPrompt · stable control in $($settle.ElapsedMilliseconds) ms"
        $step='navigate from restored page'
        Invoke-StudioButton $ui 'Agent access'
        $null=Find-StudioElement $ui 'Stop access'
    }
    $step='revoke access'
    Invoke-StudioButton $ui 'Stop access'
    $null=Find-StudioElement $ui 'Enable access'
    $socket=[Net.Sockets.TcpClient]::new()
    try{
        $socket.Connect('127.0.0.1',([uri]$url).Port)
        throw 'Old listener still accepts connections'
    }catch [Net.Sockets.SocketException]{}finally{$socket.Dispose()}
    "PASS $Case · native UI Automation and SDK · $result · revoked endpoint"
}catch{
    # Report the observed stage and known UI states only. The actual window
    # contains private endpoints and paths, so never dump its text or pixels.
    $flags=@()
    if($ui -and !$p.HasExited){
        $text=Read-StudioText $ui
        foreach($hint in 'Stop access','Enable access','Agent access','Offer name','Review disk restore','Original source restored','No changes','Recovery','No project linked','Choose project','Dismiss','In progress','Browse backups','Project endpoint','Restore','Offer name','Apply','Studio is busy','An action is in progress'){
            if($text.Contains($hint)){$flags+=$hint}
        }
    }
    Write-Output "SDK scenario $Case · $step · observed [$($flags -join ', ')]"
    throw
}finally{
    Close-StudioTest $p
    if(!$Pair){Write-Output "Test root $root"}
}
