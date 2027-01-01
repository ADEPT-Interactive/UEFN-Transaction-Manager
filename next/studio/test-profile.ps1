# Used only from the isolated Windows capture harness. Never remove a normal profile.
function Remove-StudioCaptureProfile([string]$Path,[switch]$CompletedArchive) {
    $base=Get-Item -LiteralPath (Join-Path $PSScriptRoot 'target') -Force
    $dir=Get-Item -LiteralPath $Path -Force
    $link=[System.IO.FileAttributes]::ReparsePoint
    if(!$dir.PSIsContainer -or $dir.Name -cnotmatch '^ux-[a-f0-9]{32}$' -or
        ($dir.Attributes -band $link) -or ($base.Attributes -band $link) -or
        $dir.Parent.FullName -ne $base.FullName -or
        (Resolve-Path -LiteralPath $dir.FullName).ProviderPath -ne (Join-Path $base.FullName $dir.Name)){
        throw 'Expected an isolated capture directory under Studio target'
    }
    $mark=Join-Path $dir.FullName 'DISPOSABLE-UTM-CAPTURE'
    $isOwn=(Test-Path -LiteralPath $mark -PathType Leaf) -and ((Get-Content -LiteralPath $mark -Raw) -ceq $dir.Name)
    if(!$isOwn){
        if(!$CompletedArchive){throw 'Missing capture marker'}
        # Generated before markers were introduced. Require our trace, exact
        # ABI receipt and a successful end-of-test record.
        $log=Join-Path $dir.FullName 'UTM-Studio/acceptance.jsonl'
        $trace=Join-Path $dir.FullName 'UTM-Studio/trace.txt'
        if(!(Test-Path -LiteralPath $log -PathType Leaf) -or !(Test-Path -LiteralPath $trace -PathType Leaf)){return}
        $first=(Get-Content -LiteralPath $log -First 1)|ConvertFrom-Json
        $last=(Get-Content -LiteralPath $log -Last 1)|ConvertFrom-Json
        if($first.label -ne 'ready' -or $first.runtime.backend -ne 'win32' -or $first.title -ne 'UEFN Transaction Manager' -or
            $last.done -ne $true -or !(Get-Content -LiteralPath $trace -First 12|Select-String -Pattern '^built$')){return}
    }
    $full=$dir.FullName
    if(Get-ChildItem -LiteralPath $full -Recurse -Attributes ReparsePoint -Force -ErrorAction Stop|Select-Object -First 1){
        throw 'Unexpected link inside the disposable runtime'
    }
    $limit=[Diagnostics.Stopwatch]::StartNew()
    do{
        $busy=Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe' OR Name='utm-desktop.exe'"|
            Where-Object {([string]$_.CommandLine).Contains($full,[StringComparison]::OrdinalIgnoreCase)}
        if(!$busy){break}
        if($limit.Elapsed.TotalSeconds -gt 9){throw 'Isolated web view still holds its profile'}
        Start-Sleep -Milliseconds 200
    }while($true)
    $check=Get-Item -LiteralPath $full -Force
    if($check.Parent.FullName -ne $base.FullName -or $check.Name -cne $dir.Name -or ($check.Attributes -band $link)){
        throw 'The test directory changed'
    }
    Remove-Item -LiteralPath $check.FullName -Recurse -Force -ErrorAction Stop
}
