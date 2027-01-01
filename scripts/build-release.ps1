param(
    [switch]$SkipTests,
    [switch]$ReuseVerifiedBuild,
    [string]$VersionOverride,
    [string]$ReleaseDirectory = "release",
    [string]$PublicBridgeArchive
)

$ErrorActionPreference = "Stop"
$toolRoot = Split-Path -Parent $PSScriptRoot
$canonicalVersion = (Get-Content -LiteralPath (Join-Path $toolRoot "version.json") -Raw | ConvertFrom-Json).version
$appVersion = if ($VersionOverride) { $VersionOverride.Trim() } else { $canonicalVersion }
$sourceRevision = (& git -C $toolRoot rev-parse HEAD).Trim()
if ($sourceRevision -notmatch '^[0-9a-f]{40}$') { throw "Could not resolve the exact source revision used for this release: $sourceRevision" }
$worktreeStatus = (& git -C $toolRoot status --porcelain)
if ($worktreeStatus) { throw "Release builds require a clean worktree at source revision $sourceRevision." }
# Only the CI verification workflow may package the exact artifacts it just tested.
# Standalone builds and the publishing workflow continue to run their existing checks.
if ($ReuseVerifiedBuild -and (-not $SkipTests -or $VersionOverride -or $env:GITHUB_ACTIONS -ne 'true' -or $env:GITHUB_WORKFLOW -ne 'CI' -or $env:GITHUB_SHA -ne $sourceRevision)) {
    throw "Reusing a verified build requires the CI workflow, -SkipTests and the exact checked-out revision."
}

# The public compatibility bridge is a normal monotonic 4.x release.
# Never substitute the private 5.0.0 offline fixture for this input.
$publicBridge = $appVersion -eq "4.7.0"
if ($publicBridge -and (-not $PublicBridgeArchive -or $VersionOverride)) {
    throw "The canonical 4.7.0 bridge requires the exact public UTM 5 archive."
}
if (-not $publicBridge -and $PublicBridgeArchive) {
    throw "A bridge archive is only supported by the reviewed 4.7.0 source."
}

if ($appVersion -notmatch '^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$') {
    throw "Release version is not valid semantic version syntax: $appVersion"
}
$installerFileName = "UEFN-Transaction-Manager-Setup-$appVersion.exe"
$portableFileName = "UEFN-Transaction-Manager-$appVersion-Portable.zip"
# Electron Builder uses the first prerelease identifier as the update channel.
$updateChannel = if ($appVersion -match '^\d+\.\d+\.\d+-([0-9A-Za-z-]+)') { $Matches[1] } else { "latest" }
$metadataFileName = "$updateChannel.yml"
$releaseRoot = if ([IO.Path]::IsPathRooted($ReleaseDirectory)) { [IO.Path]::GetFullPath($ReleaseDirectory) } else { Join-Path $toolRoot $ReleaseDirectory }
$stagingRoot = Join-Path ([IO.Path]::GetTempPath()) ("uem-electron-release-" + [guid]::NewGuid().ToString("N"))
$stagingApp = Join-Path $stagingRoot "app"
$builderOutput = Join-Path $stagingRoot "builder-output"
$builderConfigPath = Join-Path $stagingRoot "electron-builder.json"

function Invoke-NativeChecked {
    param(
        [Parameter(Mandatory = $true)] [string]$FilePath,
        [Parameter(Mandatory = $true)] [string[]]$ArgumentList,
        [Parameter(Mandatory = $true)] [string]$Description
    )
    Write-Host "`n> $Description" -ForegroundColor Cyan
    & $FilePath @ArgumentList
    if ($LASTEXITCODE -ne 0) { throw "$Description failed with exit code $LASTEXITCODE." }
}

function Copy-AppFile {
    param([Parameter(Mandatory = $true)] [string]$RelativePath)
    $source = Join-Path $toolRoot $RelativePath
    $destination = Join-Path $stagingApp $RelativePath
    if (-not (Test-Path -LiteralPath $source -PathType Leaf)) { throw "Required release file is missing: $RelativePath" }
    New-Item -ItemType Directory -Path (Split-Path -Parent $destination) -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination -Force
}

function Copy-AppDirectory {
    param([Parameter(Mandatory = $true)] [string]$RelativePath)
    $source = Join-Path $toolRoot $RelativePath
    $destination = Join-Path $stagingApp $RelativePath
    if (-not (Test-Path -LiteralPath $source -PathType Container)) { throw "Required release directory is missing: $RelativePath" }
    New-Item -ItemType Directory -Path (Split-Path -Parent $destination) -Force | Out-Null
    Copy-Item -LiteralPath $source -Destination $destination -Recurse -Force
}

function Copy-AppVersion {
    $destination = Join-Path $stagingApp "version.json"
    New-Item -ItemType Directory -Path (Split-Path -Parent $destination) -Force | Out-Null
    [IO.File]::WriteAllText($destination, (([ordered]@{ version = $appVersion; sourceRevision = $sourceRevision } | ConvertTo-Json) + [Environment]::NewLine), [Text.UTF8Encoding]::new($false))
}

function Add-ReleaseChecksum {
    param([Parameter(Mandatory = $true)] [string]$Path, [Parameter(Mandatory = $true)] [AllowEmptyCollection()] [System.Collections.Generic.List[string]]$Lines)
    $item = Get-Item -LiteralPath $Path
    $hash = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    [void]$Lines.Add("$hash  $($item.Name)")
}

Push-Location $toolRoot
try {
    $npm = Get-Command npm.cmd -ErrorAction Stop
    $builder = Join-Path $toolRoot "node_modules\.bin\electron-builder.cmd"
    if (-not (Test-Path -LiteralPath $builder -PathType Leaf)) { throw "electron-builder is not installed. Run npm ci first." }
    if ($ReuseVerifiedBuild) {
        Write-Host "Packaging the artifacts verified by CI at $sourceRevision."
    }
    elseif ($SkipTests) {
        Invoke-NativeChecked -FilePath $npm.Source -ArgumentList @("run", "build") -Description "Building Electron, frontend, and bridge"
    }
    else {
        Invoke-NativeChecked -FilePath $npm.Source -ArgumentList @("run", "test:all") -Description "Running complete source verification"
    }

    $builderConfig = Get-Content -LiteralPath (Join-Path $toolRoot "electron-builder.json") -Raw | ConvertFrom-Json
    $builderConfig | Add-Member -NotePropertyName directories -NotePropertyValue ([pscustomobject]@{ output = $builderOutput }) -Force
    $electronVersion = (Get-Content -LiteralPath (Join-Path $toolRoot "node_modules\electron\package.json") -Raw | ConvertFrom-Json).version
    $builderConfig | Add-Member -NotePropertyName electronVersion -NotePropertyValue $electronVersion -Force
    New-Item -ItemType Directory -Path $stagingRoot -Force | Out-Null
    $bridgeInputRoot = $null
    if ($publicBridge) {
        $archive = (Resolve-Path -LiteralPath $PublicBridgeArchive).Path
        $bridgeInputRoot = Join-Path $stagingRoot "public-bridge"
        $python = Get-Command python.exe -ErrorAction Stop
        Invoke-NativeChecked -FilePath $python.Source -ArgumentList @("-B", (Join-Path $toolRoot "scripts/utm5-release/public_bridge_input.py"), $archive, $bridgeInputRoot) -Description "Verify and prepare pinned native UTM release inputs"
        $builderConfig | Add-Member -NotePropertyName extraFiles -NotePropertyValue @(
            [pscustomobject]@{from=(Join-Path $bridgeInputRoot "windows-installed/native");to="native"}
        ) -Force
        $builderConfig | Add-Member -NotePropertyName extraResources -NotePropertyValue @(
            [pscustomobject]@{from=(Join-Path $bridgeInputRoot "attribution");to="utm5-attribution"}
        ) -Force
    }
    [IO.File]::WriteAllText($builderConfigPath, ($builderConfig | ConvertTo-Json -Depth 20), [Text.UTF8Encoding]::new($false))

    New-Item -ItemType Directory -Path $stagingApp -Force | Out-Null
    $runtimePackage = [ordered]@{
        name = "uefn-entitlement-manager"
        version = $appVersion
        description = "Project-scoped In-Island Transactions and Verse transaction manager for UEFN creators"
        author = "AD3PT Interactive Inc."
        private = $true
        main = "dist-electron/main.cjs"
        type = "commonjs"
        dependencies = [ordered]@{
            sharp = (Get-Content -LiteralPath (Join-Path $toolRoot "node_modules\sharp\package.json") -Raw | ConvertFrom-Json).version
            koffi = (Get-Content -LiteralPath (Join-Path $toolRoot "node_modules\koffi\package.json") -Raw | ConvertFrom-Json).version
        }
        build = $builderConfig
    } | ConvertTo-Json -Depth 20
    [IO.File]::WriteAllText((Join-Path $stagingApp "package.json"), $runtimePackage, [Text.UTF8Encoding]::new($false))
    Copy-AppDirectory -RelativePath "dist"
    $skillSource = Join-Path $toolRoot "skills\uefn-transaction-manager"
    $skillDestination = Join-Path $stagingApp "resources\agent-skills\uefn-transaction-manager"
    if (-not (Test-Path -LiteralPath $skillSource -PathType Container)) { throw "Required Agent Skill directory is missing: skills\uefn-transaction-manager" }
    New-Item -ItemType Directory -Path (Split-Path -Parent $skillDestination) -Force | Out-Null
    Copy-Item -LiteralPath $skillSource -Destination $skillDestination -Recurse -Force
    foreach ($file in @(
        "dist-electron\main.cjs",
        "dist-electron\preload.cjs",
        "electron\launcher.html",
        "electron\launcher.js",
        "electron\installer.nsh",
        "electron\portable-update-helper.ps1",
        "electron\assets\uem-icon.ico",
        "electron\assets\uem-icon.svg",
        "electron\assets\discord-icon.svg",
        "electron\assets\adept-insignia.png",
        "entitlement_manager.py",
        "uefn_auto_connector.py",
        "LICENSE",
        "README-USER.txt",
        "THIRD_PARTY_NOTICES.txt",
        "node_modules\sharp\package.json",
        "node_modules\sharp\LICENSE",
        "node_modules\@img\colour\package.json",
        "node_modules\@img\colour\LICENSE.md",
        "node_modules\@img\colour\index.cjs",
        "node_modules\@img\colour\color.cjs",
        "node_modules\@img\sharp-win32-x64\package.json",
        "node_modules\@img\sharp-win32-x64\LICENSE",
        "node_modules\@img\sharp-win32-x64\index.cjs",
        "node_modules\@img\sharp-win32-x64\versions.json",
        "node_modules\detect-libc\package.json",
        "node_modules\detect-libc\LICENSE",
        "node_modules\koffi\package.json",
        "node_modules\koffi\LICENSE.txt",
        "node_modules\koffi\index.cjs",
        "node_modules\koffi\src\koffi\index.cjs",
        "node_modules\koffi\src\koffi\src\static.cjs",
        "node_modules\@koromix\koffi-win32-x64\package.json",
        "node_modules\@koromix\koffi-win32-x64\index.js",
        "node_modules\@koromix\koffi-win32-x64\win32_x64\koffi.node"
    )) { Copy-AppFile -RelativePath $file }
    Copy-AppVersion
    if ($publicBridge) {
        $modules = Join-Path $stagingApp "dist-electron/utm5-migration"
        New-Item -ItemType Directory -Path $modules -Force | Out-Null
        foreach ($name in @("entry","host","payload","review","resume","transition","export","authorization","public_route")) {
            Copy-Item -LiteralPath (Join-Path $toolRoot "next/bridge/$name.cjs") -Destination (Join-Path $modules "$name.cjs")
        }
    }
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $toolRoot "node_modules\sharp\dist") -File -Filter "*.cjs") {
        Copy-AppFile -RelativePath ("node_modules\sharp\dist\" + $file.Name)
    }
    # npm may hoist semver; resolve the dependency from sharp's own location.
    $semverPackage = & node -p "require.resolve('semver/package.json', { paths: [require.resolve('sharp')] })"
    if ($LASTEXITCODE -ne 0) { throw "Could not resolve sharp's semver dependency." }
    $semverRoot = Split-Path -Parent $semverPackage
    foreach ($file in Get-ChildItem -LiteralPath $semverRoot -Recurse -File | Where-Object { $_.Extension -eq ".js" -or $_.Name -in @("package.json", "LICENSE") }) {
        Copy-AppFile -RelativePath ($file.FullName.Substring($toolRoot.Length).TrimStart('\'))
    }
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $toolRoot "node_modules\detect-libc\lib") -File -Filter "*.js") {
        Copy-AppFile -RelativePath ("node_modules\detect-libc\lib\" + $file.Name)
    }
    foreach ($file in Get-ChildItem -LiteralPath (Join-Path $toolRoot "node_modules\@img\sharp-win32-x64\lib") -File) {
        Copy-AppFile -RelativePath ("node_modules\@img\sharp-win32-x64\lib\" + $file.Name)
    }

    Invoke-NativeChecked -FilePath $builder -ArgumentList @("--projectDir", $stagingApp, "--config", $builderConfigPath, "--win", "--x64", "--publish", "never") -Description "Building the x64 NSIS installer"
    $builtInstaller = Join-Path $builderOutput $installerFileName
    $builtPortable = Join-Path $builderOutput $portableFileName
    $builtMetadata = Join-Path $builderOutput $metadataFileName
    $builtBlockmap = Join-Path $builderOutput "$installerFileName.blockmap"
    $portableRoot = Join-Path $stagingRoot "portable\UEFN Transaction Manager"
    New-Item -ItemType Directory -Path (Split-Path -Parent $portableRoot) -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $builderOutput "win-unpacked") -Destination $portableRoot -Recurse -Force
    if ($publicBridge) {
        # The NSIS build includes an installed manifest; the portable archive has
        # the same pinned binaries but its own independently pinned lane.
        Copy-Item -LiteralPath (Join-Path $bridgeInputRoot "windows-portable/native/native.json") -Destination (Join-Path $portableRoot "native/native.json") -Force
        $route = Join-Path $toolRoot "next/bridge/public_route.cjs"
        $installedExe = Join-Path $builderOutput "win-unpacked/UEFN Transaction Manager.exe"
        $portableExe = Join-Path $portableRoot "UEFN Transaction Manager.exe"
        Invoke-NativeChecked -FilePath "node" -ArgumentList @("-e", "const check=require(process.argv[1]).checkedPayload; if(!check(process.argv[2],'installed')||!check(process.argv[3],'portable'))throw Error('Bridge payload mismatch');", $route,$installedExe,$portableExe) -Description "Read back both production native migration lanes"
    }
    $managedFiles = @(Get-ChildItem -LiteralPath $portableRoot -Recurse -File | ForEach-Object { $_.FullName.Substring($portableRoot.Length).TrimStart('\').Replace('\', '/') } | Sort-Object)
    $portableMarker = [ordered]@{
        distribution = "portable"
        version = $appVersion
        sourceRevision = $sourceRevision
        schemaVersion = 1
        managedFiles = @($managedFiles + "portable.json")
    }
    [IO.File]::WriteAllText((Join-Path $portableRoot "portable.json"), ($portableMarker | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    Compress-Archive -LiteralPath $portableRoot -DestinationPath $builtPortable -CompressionLevel Optimal
    foreach ($required in @($builtInstaller, $builtPortable, $builtMetadata, $builtBlockmap)) {
        if (-not (Test-Path -LiteralPath $required -PathType Leaf)) { throw "electron-builder omitted required release artifact: $required" }
    }
    $metadataText = Get-Content -LiteralPath $builtMetadata -Raw
    $metadataTextNormalized = [Uri]::UnescapeDataString($metadataText)
    if ($metadataTextNormalized -notmatch [regex]::Escape($installerFileName)) { Write-Host $metadataText; throw "$metadataFileName does not reference $installerFileName." }
    if ($metadataTextNormalized -notmatch "version: $([regex]::Escape($appVersion))") { throw "$metadataFileName does not declare version $appVersion." }

    New-Item -ItemType Directory -Path $releaseRoot -Force | Out-Null
    Get-ChildItem -LiteralPath $releaseRoot -File -Force | Remove-Item -Force
    foreach ($artifact in @($builtInstaller, $builtPortable, $builtMetadata, $builtBlockmap)) {
        Copy-Item -LiteralPath $artifact -Destination (Join-Path $releaseRoot (Split-Path -Leaf $artifact)) -Force
    }
    $humanInstaller = Join-Path $releaseRoot "UEFN-Transaction-Manager-Installer.exe"
    $humanPortable = Join-Path $releaseRoot "UEFN-Transaction-Manager-Portable.zip"
    Copy-Item -LiteralPath (Join-Path $releaseRoot $installerFileName) -Destination $humanInstaller -Force
    Copy-Item -LiteralPath (Join-Path $releaseRoot $portableFileName) -Destination $humanPortable -Force
    $versionedInstallerHash = (Get-FileHash -LiteralPath (Join-Path $releaseRoot $installerFileName) -Algorithm SHA256).Hash.ToLowerInvariant()
    $humanInstallerHash = (Get-FileHash -LiteralPath $humanInstaller -Algorithm SHA256).Hash.ToLowerInvariant()
    $versionedPortableHash = (Get-FileHash -LiteralPath (Join-Path $releaseRoot $portableFileName) -Algorithm SHA256).Hash.ToLowerInvariant()
    $humanPortableHash = (Get-FileHash -LiteralPath $humanPortable -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($versionedInstallerHash -ne $humanInstallerHash) { throw "Human installer alias is not byte-identical to the versioned installer." }
    if ($versionedPortableHash -ne $humanPortableHash) { throw "Human portable alias is not byte-identical to the versioned portable archive." }
    Write-Host "Verified byte-identical human aliases for installer and portable archive." -ForegroundColor Green
    $portableManifest = [ordered]@{
        version = $appVersion
        sourceRevision = $sourceRevision
        filename = $portableFileName
        path = $portableFileName
        sha256 = $versionedPortableHash
        size = (Get-Item -LiteralPath (Join-Path $releaseRoot $portableFileName)).Length
    }
    [IO.File]::WriteAllText((Join-Path $releaseRoot "portable-latest.json"), ($portableManifest | ConvertTo-Json -Depth 10), [Text.UTF8Encoding]::new($false))
    $checksumLines = [System.Collections.Generic.List[string]]::new()
    $releaseArtifacts = Get-ChildItem -LiteralPath $releaseRoot -File | Where-Object { $_.Name -notin @("SHA256SUMS.txt", "UEFN Transaction Manager.contents.tsv") } | Sort-Object Name
    foreach ($artifact in $releaseArtifacts) { Add-ReleaseChecksum -Path $artifact.FullName -Lines $checksumLines }
    Set-Content -LiteralPath (Join-Path $releaseRoot "SHA256SUMS.txt") -Value $checksumLines -Encoding UTF8
    $inventory = @("SHA256`tBytes`tPath") + @($releaseArtifacts | ForEach-Object {
        $hash = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
        "{0}`t{1}`t{2}" -f $hash, $_.Length, $_.Name
    })
    Set-Content -LiteralPath (Join-Path $releaseRoot "UEFN Transaction Manager.contents.tsv") -Value $inventory -Encoding UTF8
    Write-Host "`nNSIS installer created: $(Join-Path $releaseRoot $installerFileName)" -ForegroundColor Green
    Write-Host "Portable secondary artifact created: $(Join-Path $releaseRoot $portableFileName)"
    Write-Host "Update metadata: $(Join-Path $releaseRoot $metadataFileName)"
    Write-Host "SHA-256: $versionedInstallerHash"
}
finally {
    Pop-Location
    if (Test-Path -LiteralPath $stagingRoot) { Remove-Item -LiteralPath $stagingRoot -Recurse -Force }
}

