#requires -Version 7.4
# Run from a new pwsh -NoProfile process. No registry, live editor, signing or feed access.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('Build','Package','Studio','Sdk','Matrix','Interruption','PrivateSetup')][string]$Phase,
    [string]$SdkRoot,
    [string]$MakeNsis,
    [string[]]$Modes,
    [ValidatePattern('^[a-z0-9][-a-z0-9]{0,48}$')][string]$Label=('review-'+(Get-Date -Format 'yyyyMMdd-HHmmss'))
)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if(!$IsWindows -or [IntPtr]::Size -ne 8){throw 'Run on x86-64 Windows'}
if($env:PYTHONOPTIMIZE -or $env:CARGO_TARGET_DIR -or $env:CARGO_BUILD_TARGET -or $env:DOCS_RS){throw 'Use the standard build directories, a native compiler and Python assertions'}
function Test-UtmResources {
    $ram=[math]::Round((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory/1MB,2)
    $free=[math]::Round((Get-PSDrive -Name ([IO.Path]::GetPathRoot($PSScriptRoot).Substring(0,1))).Free/1GB,2)
    if($ram -lt 7 -or $free -lt 20){throw "Pause for resource pressure. RAM $ram GiB, disk $free GiB available."}
}
function Set-UtmLoader([string]$Profile) {
    $dest="studio/target/$Profile/WebView2Loader.dll"
    if($triple -eq 'x86_64-pc-windows-msvc'){
        if(Test-Path -LiteralPath $dest){throw 'Use a clean MSVC build with the linked loader'}
        return
    }
    $pin='86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5'
    $cache=if($env:CARGO_HOME){$env:CARGO_HOME}else{Join-Path $HOME '.cargo'}
    $dll=Get-Item "$cache/registry/src/*/webview2-com-sys-0.39.1/x64/WebView2Loader.dll" |
        Where-Object {(Get-FileHash -LiteralPath $_.FullName).Hash -eq $pin} | Select-Object -First 1
    if(!$dll){throw 'Review the locked x64 WebView2 loader digest.'}
    $signer='5edd84352db3d8a11accdd6ea17483e07a61162ddecb01611632823a21923027'
    $review=& "$PSScriptRoot/../bridge/audit_windows.ps1" -File $dll.FullName -Sha256 $pin -SignerSha256 $signer
    if(!$review.signerVerified){throw 'Review the WebView2 loader publisher.'}
    if(Test-Path -LiteralPath $dest){
        if((Get-FileHash -LiteralPath $dest).Hash -ne $pin){throw "Unrecognized loader in $Profile"}
    }else{Copy-Item -LiteralPath $dll.FullName -Destination $dest}
}
function Test-UtmSuite([string]$Cli) {
    foreach($test in 'offline','parity','catalog','agent','recovery','sync','tagged_matrix','skill'){
        python "tests/$test.py" $Cli
    }
    python tests/guide_history.py
    python tests/tagged_backup.py --verify
    python tests/tagged_preset.py --cli $Cli
    python tests/tagged_validation.py --offline --cli $Cli
    python tests/editor_script.py
    python tests/replay.py --cli $Cli
    python tests/parity_inventory.py
    python tests/notices.py
    python tests/bridge_sources.py
    python tests/tagged_icons.py
}
$env:CARGO_NET_OFFLINE='true'
$env:CARGO_BUILD_JOBS='1'
$env:RUST_TEST_THREADS='2'
$env:PYTHONUTF8='1'
$env:UEM_TEST_NO_GLOBAL_UEFN_PROBE='1'
[Diagnostics.Process]::GetCurrentProcess().PriorityClass='BelowNormal'
Push-Location -LiteralPath (Split-Path $PSScriptRoot)
try {
    Test-UtmResources
    $triple=(rustc -vV|Select-String '^host: ').Line.Substring(6)
    if($triple -notin 'x86_64-pc-windows-gnu','x86_64-pc-windows-msvc'){throw 'Use a native Rust 64-bit Windows toolchain'}
    if($Phase -eq 'Build'){
        rustc -vV
        foreach($file in 'Cargo.toml','desktop/Cargo.toml','studio/Cargo.toml'){
            Test-UtmResources
            cargo test --manifest-path $file --locked --offline -j1
        }
    }
    if($Phase -in 'Build','Package'){
        python tests/build_paths.py
        Test-UtmResources
        python release_build.py cli
        Test-UtmResources
        python release_build.py studio
        Set-UtmLoader 'release'
        Test-UtmSuite 'target/release/utm.exe'
        python package_native.py
        python tests/native_pair.py
        return
    }
    $receipt=Get-Content -LiteralPath 'target/native-package.json' -Raw | ConvertFrom-Json
    if($receipt.release -ne $false -or $receipt.target -ne $triple -or $receipt.name -ne [IO.Path]::GetFileName($receipt.name) -or
       (Get-FileHash -LiteralPath (Join-Path 'target' $receipt.name)).Hash -ne $receipt.sha256){throw 'Check the private native archive before continuing'}
    Write-Output "Testing $($receipt.sha256)"
    switch($Phase){
      'Studio' {
        cargo build --manifest-path studio/Cargo.toml --features acceptance --offline --locked -j1
        Set-UtmLoader 'debug'
        $available=@(python tests/studio_modes.py windows)
        if(!$available.Count){throw 'Missing Windows acceptance inventory'}
        if(!$Modes){$Modes=$available}
        $failed=@()
        foreach($mode in $Modes){
            if($mode -cnotin $available){throw 'Unknown interface check'}
            Test-UtmResources
            $name="$Label-$mode"
            $log="studio/target/$name-run.log"
            if(Test-Path -LiteralPath $log){throw "Already recorded $name"}
            $file=if($mode -eq 'ui'){'home'}else{'--example'}
            try{
                & ./studio/capture.ps1 -Mode $mode -Name $name -File $file -NativePackage -Timeout 100 *> $log
                Write-Output "$mode $(Get-Content -LiteralPath $log -Tail 1)"
            }catch{
                $failed+=$mode
                $_.Exception.Message | Add-Content -LiteralPath $log
                Write-Warning "$mode failed. Inspect $log."
            }
        }
        if($failed){throw "Failed $($failed -join ', ')"}
        Write-Output "Passed $($Modes.Count) modes in $Label"
      }
      'Sdk' {
        if(!$SdkRoot -or !(Test-Path -LiteralPath (Join-Path $SdkRoot 'node_modules/@modelcontextprotocol/sdk/package.json'))){throw 'Supply the existing 4.6.1 SDK root'}
        node tests/bridge_receipts.cjs
        node tests/legacy_config.cjs
        python tests/native_pair.py $SdkRoot
      }
      'Matrix' {
        Test-UtmResources
        python tests/packaged_matrix.py
      }
      'Interruption' {
        python tests/packaged_checks.py
        Test-UtmResources
        python tests/packaged_recovery.py
        foreach($iteration in 1..3){
            Test-UtmResources
            python tests/packaged_recovery.py --rapid --iteration $iteration
        }
      }
      'PrivateSetup' {
        if(!$MakeNsis -or (Get-FileHash -LiteralPath $MakeNsis).Hash -ne 'f2b2b7726ac0d4e720dff52bfca11a5518d550fc75ed34a48dc47921527293f0'){throw 'Supply the reviewed NSIS compiler'}
        python studio/windows/package.py $MakeNsis
        python tests/windows_install.py
      }
    }
}finally{Pop-Location}
