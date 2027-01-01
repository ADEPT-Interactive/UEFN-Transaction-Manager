param([Parameter(Mandatory)][string]$Binary)
$ErrorActionPreference = "Stop"
$binaryPath = (Resolve-Path -LiteralPath $Binary).Path
$root = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ("utm-bench-" + [guid]::NewGuid()))
try {
    $fixture = Join-Path $root.FullName 'catalog.json'
    $items = @(1..100 | ForEach-Object { @{id="id$_";verseKey="Key$_";name="Offer $_"} })
    @{schemaVersion=4;entitlements=$items;bundles=@()} | ConvertTo-Json -Depth 5 -Compress | Set-Content -LiteralPath $fixture -Encoding utf8
    $archive = Join-Path $root.FullName 'utm.zip'
    Compress-Archive -LiteralPath $binaryPath -DestinationPath $archive
    $info = [Diagnostics.ProcessStartInfo]::new($binaryPath)
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardOutput = $true
    $info.Arguments = 'inspect "' + $fixture + '"'
    $times = foreach ($i in 0..20) {
        $watch = [Diagnostics.Stopwatch]::StartNew()
        $p = [Diagnostics.Process]::Start($info)
        $response = $p.StandardOutput.ReadToEnd()
        $p.WaitForExit()
        $watch.Stop()
        if ($p.ExitCode -ne 0 -or ($response | ConvertFrom-Json).records -ne 100) { throw "inspect failed" }
        if ($i -gt 0) { $watch.Elapsed.TotalMilliseconds } else { $firstMs=$watch.Elapsed.TotalMilliseconds }
        $p.Dispose()
    }
    $info.Arguments = 'mcp "' + $fixture + '"'
    $info.RedirectStandardInput = $true
    $p = [Diagnostics.Process]::Start($info)
    try {
        $p.StandardInput.WriteLine('{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"utm_inspect"}}')
        $reply = $p.StandardOutput.ReadLine() | ConvertFrom-Json
        if ($reply.result.isError) { throw "MCP failed" }
        $p.Refresh()
        $ws = $p.WorkingSet64
        $private = $p.PrivateMemorySize64
        $cpu = $p.TotalProcessorTime
        Start-Sleep -Seconds 2
        $p.Refresh()
        $ordered = @($times | Sort-Object)
        [ordered]@{firstLaunchMs=$firstMs;sha256=(Get-FileHash -LiteralPath $binaryPath).Hash;binaryBytes=(Get-Item $binaryPath).Length;zipBytes=(Get-Item $archive).Length;
            p50Ms=$ordered[9];p95Ms=$ordered[18];workingSetBytes=$ws;privateBytes=$private;
            idleCpuMs=($p.TotalProcessorTime-$cpu).TotalMilliseconds} | ConvertTo-Json
    } finally { $p.StandardInput.Close(); $p.WaitForExit(); $p.Dispose() }
} finally {
    Remove-Item -LiteralPath $fixture,$archive -ErrorAction SilentlyContinue
    $root.Delete()
}

