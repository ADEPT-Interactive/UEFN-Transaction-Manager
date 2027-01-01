param(
    [string]$ArchivePath,
    [string]$InstallerPath,
    [switch]$KeepTestFiles
)

$ErrorActionPreference = "Stop"
# Use the archive module that ships with this shell. When Windows PowerShell 5.1 is started
# from PowerShell 7 it inherits PowerShell 7's module path, and the Microsoft.PowerShell.Archive
# 1.2.7 found there (PowerShell 7.6.10 and later) cannot extract under .NET Framework.
Import-Module -Name (Join-Path $PSHOME "Modules\Microsoft.PowerShell.Archive")
Add-Type -AssemblyName System.Net.Http
$toolRoot = Split-Path -Parent $PSScriptRoot
$privacyCheck = Join-Path $PSScriptRoot "check-repository-privacy.mjs"
if (-not (Test-Path -LiteralPath $privacyCheck -PathType Leaf)) { throw "Repository privacy check is missing: $privacyCheck" }
& node $privacyCheck
if ($LASTEXITCODE -ne 0) { throw "Repository privacy check failed." }
$expectedVersion = (Get-Content -LiteralPath (Join-Path $toolRoot "version.json") -Raw | ConvertFrom-Json).version
$expectedSourceRevision = (& git -C $toolRoot rev-parse HEAD).Trim()
if ($expectedSourceRevision -notmatch '^[0-9a-f]{40}$') { throw "Could not resolve the expected source revision for the packaged release." }
if (-not $ArchivePath) { $ArchivePath = "release\UEFN-Transaction-Manager-$expectedVersion-Portable.zip" }
if (-not $InstallerPath) { $InstallerPath = "release\UEFN-Transaction-Manager-Setup-$expectedVersion.exe" }
$installer = (Resolve-Path -LiteralPath $(if ([IO.Path]::IsPathRooted($InstallerPath)) { $InstallerPath } else { Join-Path $toolRoot $InstallerPath })).Path
$archive = (Resolve-Path -LiteralPath $(if ([IO.Path]::IsPathRooted($ArchivePath)) { $ArchivePath } else { Join-Path $toolRoot $ArchivePath })).Path
$releaseRoot = Split-Path -Parent $installer
$expectedInstallerName = "UEFN-Transaction-Manager-Setup-$expectedVersion.exe"
$expectedPortableName = "UEFN-Transaction-Manager-$expectedVersion-Portable.zip"
$humanInstallerPath = Join-Path $releaseRoot "UEFN-Transaction-Manager-Installer.exe"
$humanPortablePath = Join-Path $releaseRoot "UEFN-Transaction-Manager-Portable.zip"
$updateChannel = if ($expectedVersion -match '^\d+\.\d+\.\d+-([0-9A-Za-z-]+)') { $Matches[1] } else { "latest" }
$metadataPath = Join-Path $releaseRoot "$updateChannel.yml"
$portableManifestPath = Join-Path $releaseRoot "portable-latest.json"
$blockmapPath = Join-Path $releaseRoot "$expectedInstallerName.blockmap"
$checksumPath = Join-Path $releaseRoot "SHA256SUMS.txt"
$extractRoot = Join-Path ([IO.Path]::GetTempPath()) ("uem-electron-release-test-" + [guid]::NewGuid().ToString("N"))
$bridgeProcess = $null
$oldEnvironment = @{}

function Restore-ProcessEnvironment {
    param([Parameter(Mandatory = $true)] [string]$Name)
    $value = $oldEnvironment[$Name]
    if ($null -eq $value) {
        Remove-Item -Path "Env:$Name" -ErrorAction SilentlyContinue
    }
    else {
        [Environment]::SetEnvironmentVariable($Name, $value, "Process")
    }
}

function Get-PeMachine {
    param([Parameter(Mandatory = $true)] [string]$Path)
    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::ReadWrite)
    try {
        $reader = [IO.BinaryReader]::new($stream)
        if ($reader.ReadUInt16() -ne 0x5A4D) { throw "Invalid DOS header: $Path" }
        $stream.Position = 0x3C
        $peOffset = $reader.ReadInt32()
        if ($peOffset -lt 0 -or $peOffset + 6 -gt $stream.Length) { throw "Invalid PE offset: $Path" }
        $stream.Position = $peOffset
        if ($reader.ReadUInt32() -ne 0x00004550) { throw "Invalid PE signature: $Path" }
        return $reader.ReadUInt16()
    }
    finally { $stream.Dispose() }
}

if ((Split-Path -Leaf $installer) -ne $expectedInstallerName) { throw "The installer name does not match the canonical identity/version: $installer" }
if ((Split-Path -Leaf $archive) -ne $expectedPortableName) { throw "The portable archive name does not match the canonical identity/version: $archive" }
$installerMachine = Get-PeMachine -Path $installer
if ($installerMachine -notin @(0x14C, 0x8664)) { throw "The NSIS installer has an unsupported PE architecture: 0x$('{0:X4}' -f $installerMachine)." }
foreach ($metadataFile in @($metadataPath, $portableManifestPath, $blockmapPath, $checksumPath)) { if (-not (Test-Path -LiteralPath $metadataFile -PathType Leaf)) { throw "Required release metadata is missing: $metadataFile" } }
$metadataText = Get-Content -LiteralPath $metadataPath -Raw
if ($metadataText -notmatch [regex]::Escape($expectedInstallerName) -or $metadataText -notmatch "version: $([regex]::Escape($expectedVersion))") { throw "$updateChannel.yml does not match the installer name and version." }
$portableManifest = Get-Content -LiteralPath $portableManifestPath -Raw | ConvertFrom-Json
if ($portableManifest.version -ne $expectedVersion -or $portableManifest.sourceRevision -ne $expectedSourceRevision -or $portableManifest.filename -ne $expectedPortableName -or $portableManifest.path -ne $expectedPortableName) { throw "portable-latest.json does not match the portable archive name, version, and source revision." }
$checksumText = Get-Content -LiteralPath $checksumPath -Raw
$installerHash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
if ($checksumText -notmatch [regex]::Escape("$installerHash  $expectedInstallerName")) { throw "SHA256SUMS.txt does not match the installer." }
foreach ($alias in @($humanInstallerPath, $humanPortablePath)) { if (-not (Test-Path -LiteralPath $alias -PathType Leaf)) { throw "Required human download alias is missing: $alias" } }
if ((Get-FileHash -LiteralPath $humanInstallerPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $installerHash) { throw "Human installer alias is not byte-identical to the versioned installer." }
$portableHash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($portableManifest.sha256 -ne $portableHash -or [int64]$portableManifest.size -ne (Get-Item -LiteralPath $archive).Length) { throw "portable-latest.json does not match the portable archive hash or size." }
if ((Get-FileHash -LiteralPath $humanPortablePath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $portableHash) { throw "Human portable alias is not byte-identical to the versioned portable archive." }
Write-Host "Verified byte-identical human installer and portable aliases."
Write-Host ("Verified installer bootstrap PE architecture 0x{0:X4}, $updateChannel.yml, blockmap, and installer SHA-256 metadata." -f $installerMachine)

New-Item -ItemType Directory -Path $extractRoot -Force | Out-Null
try {
    Expand-Archive -LiteralPath $archive -DestinationPath $extractRoot -Force
    $packageRoot = Join-Path $extractRoot "UEFN Transaction Manager"
    $versionInfo = Get-Content -LiteralPath (Join-Path $packageRoot "resources\app\version.json") -Raw | ConvertFrom-Json
    $appVersion = $versionInfo.version
    if ($appVersion -ne $expectedVersion -or $versionInfo.sourceRevision -ne $expectedSourceRevision) { throw "The portable package version/source revision does not match the pushed source: version=$appVersion sourceRevision=$($versionInfo.sourceRevision)." }
    $portableMarkerPath = Join-Path $packageRoot "portable.json"
    if (-not (Test-Path -LiteralPath $portableMarkerPath -PathType Leaf)) { throw "The portable package is missing portable.json." }
    $portableMarker = Get-Content -LiteralPath $portableMarkerPath -Raw | ConvertFrom-Json
    if ($portableMarker.distribution -ne "portable" -or $portableMarker.version -ne $expectedVersion -or $portableMarker.sourceRevision -ne $expectedSourceRevision -or $portableMarker.schemaVersion -ne 1 -or -not $portableMarker.managedFiles) { throw "The portable package marker is invalid." }
    $updaterConfig = Join-Path $packageRoot "resources\app-update.yml"
    if (-not (Test-Path -LiteralPath $updaterConfig -PathType Leaf)) { throw "The packaged release is missing electron-updater configuration: $updaterConfig" }
    $updaterText = Get-Content -LiteralPath $updaterConfig -Raw
    if ($updaterText -notmatch '(?m)^provider:\s*generic\s*$') { throw "Packaged electron-updater configuration is not generic." }
    if ($updaterText -notmatch '(?m)^url:\s*https://updates\.adeptinteractive\.net/uem/stable/\s*$') { throw "Packaged electron-updater URL is not the ADEPT stable endpoint." }
    if ($updaterText -match '(?i)github|owner:|repo:') { throw "Packaged electron-updater configuration still contains GitHub provider settings." }
    Write-Host "Verified packaged electron-updater configuration: generic ADEPT stable endpoint." -ForegroundColor Green
    $desktopFileName = "UEFN Transaction Manager.exe"
    $desktop = Join-Path $packageRoot $desktopFileName
    $appRoot = Join-Path $packageRoot "resources\app"
    if ($expectedVersion -eq "4.7.0") {
        $route = Join-Path $toolRoot "next/bridge/public_route.cjs"
        $seven = Get-Command 7z.exe -ErrorAction SilentlyContinue
        $sevenPath = if ($seven) { $seven.Source } else { Join-Path $env:ProgramFiles "7-Zip/7z.exe" }
        if (-not (Test-Path -LiteralPath $sevenPath -PathType Leaf)) { throw "7-Zip is required for compatibility installer readback." }
        # NSIS wraps its signed/unsigned app payload in an inner 7z member.
        # Read the exact expected container rather than treating the outer
        # NSIS bootstrap library files as the installed application.
        $outerRoot = Join-Path $extractRoot "installer-container"
        $installedRoot = Join-Path $extractRoot "installed-readback"
        & $sevenPath x $installer "-o$outerRoot" -y | Out-Null
        if ($LASTEXITCODE -notin @(0,1)) { throw "Could not inspect the compatibility installer." }
        $inner = Join-Path $outerRoot '$PLUGINSDIR/app-64.7z'
        if (-not (Test-Path -LiteralPath $inner -PathType Leaf)) { throw "Missing canonical NSIS x64 application archive." }
        & $sevenPath t $inner | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Invalid NSIS application archive." }
        & $sevenPath x $inner "-o$installedRoot" -y | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Could not extract verified NSIS application payload." }
        $installedExe = Join-Path $installedRoot "UEFN Transaction Manager.exe"
        $installedVersion = Get-Content -Raw -LiteralPath (Join-Path $installedRoot "resources/app/version.json") | ConvertFrom-Json
        if ($installedVersion.version -ne $expectedVersion -or $installedVersion.sourceRevision -ne $expectedSourceRevision -or (Test-Path -LiteralPath (Join-Path $installedRoot "portable.json"))) {
            throw "Installer version, source or distribution changed."
        }
        $installedProvider = Get-Content -Raw -LiteralPath (Join-Path $installedRoot "resources/app-update.yml")
        if ($installedProvider -ne $updaterText) { throw "Installer and portable updater configuration differ." }
        foreach ($root in @($packageRoot,$installedRoot)) {
            foreach ($module in @("entry","host","payload","review","resume","transition","export","authorization","public_route")) {
                $source = Join-Path $toolRoot "next/bridge/$module.cjs"
                $deliverable = Join-Path $root "resources/app/dist-electron/utm5-migration/$module.cjs"
                if ((Get-FileHash -LiteralPath $source).Hash -ne (Get-FileHash -LiteralPath $deliverable).Hash) { throw "Changed compatibility module: $module" }
            }
            if (-not (Test-Path -LiteralPath (Join-Path $root "resources/utm5-attribution/LICENSE"))) { throw "Missing native attribution." }
        }
        & node -e "const check=require(process.argv[1]).checkedPayload;if(!check(process.argv[2],'installed')||!check(process.argv[3],'portable'))throw Error('Native bridge payload mismatch');" $route $installedExe $desktop
        if ($LASTEXITCODE -ne 0) { throw "Final compatibility artifact readback failed." }
        Write-Host "Verified final installer and portable native migration inputs, retained modules and production updater configuration."
    }
    $server = Join-Path $appRoot "dist\server.cjs"
    $required = @(
        $desktop,
        (Join-Path $appRoot "dist\index.html"),
        $server,
        (Join-Path $appRoot "dist-electron\main.cjs"),
        (Join-Path $appRoot "dist-electron\preload.cjs"),
        (Join-Path $appRoot "electron\launcher.html"),
        (Join-Path $appRoot "electron\launcher.js"),
        (Join-Path $appRoot "electron\portable-update-helper.ps1"),
        (Join-Path $appRoot "electron\assets\uem-icon.ico"),
        (Join-Path $appRoot "electron\assets\discord-icon.svg"),
        (Join-Path $appRoot "entitlement_manager.py"),
        (Join-Path $appRoot "uefn_auto_connector.py"),
        (Join-Path $appRoot "resources\agent-skills\uefn-transaction-manager\SKILL.md"),
        (Join-Path $appRoot "node_modules\sharp"),
        (Join-Path $appRoot "node_modules\@img\sharp-win32-x64"),
        (Join-Path $appRoot "node_modules\koffi"),
        (Join-Path $appRoot "node_modules\@koromix\koffi-win32-x64"),
        (Join-Path $appRoot "LICENSE"),
        (Join-Path $packageRoot "LICENSE.electron.txt"),
        (Join-Path $packageRoot "LICENSES.chromium.html"),
        (Join-Path $appRoot "THIRD_PARTY_NOTICES.txt")
    )
    $missing = @($required | Where-Object { -not (Test-Path -LiteralPath $_) })
    if ($missing) { throw "The extracted Electron release is incomplete: $($missing -join ', ')" }
    $packagedSkillPath = Join-Path $appRoot "resources\agent-skills\uefn-transaction-manager\SKILL.md"
    $packagedSkill = Get-Content -LiteralPath $packagedSkillPath -Raw
    foreach ($requiredSkillText in @(
        'Reconciliation establishes initial truth. Generated delta events keep current truth current.',
        'persistent listener loop for `Await<Stem>GrantedEvent()`',
        'same-session durable acquisition',
        'join-only flag',
        'Await<Stem>ConsumedEvent()'
    )) {
        if (-not $packagedSkill.Contains($requiredSkillText)) { throw "The packaged Agent Skill is missing the durable lifecycle contract text: $requiredSkillText" }
    }
    Write-Host "Verified packaged Agent Skill durable lifecycle contract: reconciliation plus persistent same-session Granted propagation." -ForegroundColor Green

    $forbiddenNames = @("WebView2Loader.dll", "msedgewebview2.exe", "hostfxr.dll", "hostpolicy.dll", "coreclr.dll", "node.exe")
    $approvedNativeLoader = Join-Path $packageRoot "native/WebView2Loader.dll"
    $forbidden = @(Get-ChildItem -LiteralPath $packageRoot -Recurse -File | Where-Object {
        $pinnedBridgeLoader = $expectedVersion -eq "4.7.0" -and $_.FullName -eq $approvedNativeLoader -and
            (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash -eq "86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5"
        (-not $pinnedBridgeLoader) -and ($forbiddenNames -contains $_.Name -or $_.Name -like "*.runtimeconfig.json" -or $_.FullName -match "[\\/]WebView2Runtime[\\/]" -or $_.FullName -match "[\\/]\.runtime[\\/]")
    })
    if ($forbidden) { throw "The Electron release contains obsolete WebView2, .NET, or standalone Node runtime files: $($forbidden.FullName -join ', ')" }

    $runtimeModuleRoot = Join-Path $appRoot "node_modules"
    $expectedModules = @("@img", "@koromix", "detect-libc", "koffi", "semver", "sharp")
    $unexpectedModules = @(Get-ChildItem -LiteralPath $runtimeModuleRoot -Force | Where-Object { $expectedModules -notcontains $_.Name })
    $unexpectedImgModules = @(Get-ChildItem -LiteralPath (Join-Path $runtimeModuleRoot "@img") -Force | Where-Object { $_.Name -notin @("colour", "sharp-win32-x64") })
    $unexpectedKoromixModules = @(Get-ChildItem -LiteralPath (Join-Path $runtimeModuleRoot "@koromix") -Force | Where-Object { $_.Name -ne "koffi-win32-x64" })
    if ($unexpectedModules -or $unexpectedImgModules -or $unexpectedKoromixModules) {
        throw "The release contains non-required runtime modules: $(@($unexpectedModules.Name) + @($unexpectedImgModules.Name) + @($unexpectedKoromixModules.Name) -join ', ')"
    }
    $sourceCruft = @(Get-ChildItem -LiteralPath $appRoot -Recurse -File | Where-Object {
        $_.Extension -in @(".ts", ".tsx", ".map", ".mjs", ".cc", ".cpp", ".h", ".hh", ".asm", ".lib") -or
        ($_.Extension -eq ".md" -and $_.Name -notmatch "^LICENSE" -and $_.FullName -notmatch "[\\/]resources[\\/]agent-skills[\\/]uefn-transaction-manager[\\/]") -or
        $_.FullName -match "[\\/](doc|docs|test|tests|vendor|install)[\\/]"
    })
    if ($sourceCruft) { throw "The release contains non-runtime source, documentation, test, or build files: $($sourceCruft.FullName -join ', ')" }
    $localeFiles = @(Get-ChildItem -LiteralPath (Join-Path $packageRoot "locales") -File)
    if ($localeFiles.Count -ne 1 -or $localeFiles[0].Name -ne "en-US.pak") { throw "The release contains non-required Electron locale packs." }

    $nativeFiles = @(Get-ChildItem -LiteralPath $packageRoot -Recurse -File | Where-Object { $_.Extension -in @('.exe', '.dll', '.node') })
    $wrongArchitecture = @()
    foreach ($file in $nativeFiles) {
        $machine = Get-PeMachine -Path $file.FullName
        $isElectronElevationHelper = $file.Name -eq "elevate.exe" -and $file.Directory.Name -eq "resources"
        if ($machine -ne 0x8664 -and -not ($isElectronElevationHelper -and $machine -eq 0x14C)) {
            $wrongArchitecture += ("{0}=0x{1:X4}" -f $file.FullName, $machine)
        }
    }
    if ($wrongArchitecture) { throw "The Windows x64 release contains incompatible native architectures: $($wrongArchitecture -join ', ')" }
    Write-Host "Verified $($nativeFiles.Count) x64 PE executables, libraries, and native modules."

    foreach ($name in @("PORT", "UEM_SESSION_TOKEN", "UEM_EDITOR_TOKEN", "UEM_CONTENT_ROOT", "UEM_ASSET_MOUNT", "UEM_PROJECT_PYTHON_ENABLED", "UEM_IDLE_TIMEOUT_MS", "ELECTRON_RUN_AS_NODE")) {
        $oldEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, "Process")
    }
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $port = ([Net.IPEndPoint]$listener.LocalEndpoint).Port
    $listener.Stop()
    $bridgeRoot = Join-Path $extractRoot "bridge-content"
    New-Item -ItemType Directory -Path $bridgeRoot -Force | Out-Null
    $env:PORT = [string]$port
    $env:UEM_SESSION_TOKEN = "release-test-ui-token-0123456789-0123456789"
    $env:UEM_EDITOR_TOKEN = "release-test-editor-token-0123456789-0123456789"
    $env:UEM_CONTENT_ROOT = $bridgeRoot
    $env:UEM_ASSET_MOUNT = "/ReleaseTest"
    # This extracted-package bridge has no .uefnproject descriptor to inspect.
    # Explicitly model the Python-enabled editor state required by the native
    # texture-import smoke test, then restore the caller's environment below.
    $env:UEM_PROJECT_PYTHON_ENABLED = "1"
    $env:UEM_IDLE_TIMEOUT_MS = "120000"
    $env:ELECTRON_RUN_AS_NODE = "1"
    $stdout = Join-Path $extractRoot "bridge.stdout.log"
    $stderr = Join-Path $extractRoot "bridge.stderr.log"
    $bridgeProcess = Start-Process -FilePath $desktop -ArgumentList @(('"' + $server + '"')) -WorkingDirectory $appRoot -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr

    $healthy = $false
    for ($attempt = 0; $attempt -lt 40; $attempt++) {
        Start-Sleep -Milliseconds 250
        $bridgeProcess.Refresh()
        if ($bridgeProcess.HasExited) { break }
        try {
            $response = Invoke-WebRequest -Uri ("http://127.0.0.1:$port/api/health") -UseBasicParsing -TimeoutSec 1
            if ($response.StatusCode -eq 200 -and $response.Content -match "UEFN Entitlement Manager Bridge") { $healthy = $true; break }
        }
        catch {}
    }
    if (-not $healthy) {
        throw "The Electron-owned bridge did not become healthy.`nSTDOUT:`n$(Get-Content -LiteralPath $stdout -Raw -ErrorAction SilentlyContinue)`nSTDERR:`n$(Get-Content -LiteralPath $stderr -Raw -ErrorAction SilentlyContinue)"
    }
    if ($bridgeProcess.MainWindowHandle -ne [IntPtr]::Zero) { throw "The Electron-owned bridge opened an unexpected console window." }
    $baseUri = "http://127.0.0.1:$port"
    $headers = @{ "X-UEM-Token" = $env:UEM_SESSION_TOKEN }
    $frontend = Invoke-WebRequest -Uri "$baseUri/" -UseBasicParsing -TimeoutSec 3
    if ($frontend.StatusCode -ne 200 -or $frontend.Content -notmatch '<div id="root">') { throw "The extracted release did not serve its production frontend." }
    try {
        Invoke-WebRequest -Uri "$baseUri/api/session/heartbeat" -Method Post -ContentType "application/json" -Body "{}" -UseBasicParsing -TimeoutSec 3 | Out-Null
        throw "The release accepted an unauthenticated API request."
    }
    catch { if ($_.Exception.Response.StatusCode.value__ -ne 401) { throw } }
    $heartbeat = Invoke-RestMethod -Uri "$baseUri/api/session/heartbeat" -Method Post -Headers $headers -ContentType "application/json" -Body "{}" -TimeoutSec 3
    if (-not $heartbeat.success) { throw "The authenticated release heartbeat failed." }

    $editorHeaders = @{ "X-UEM-Editor-Token" = $env:UEM_EDITOR_TOKEN }
    $editorSessionBody = @{ contentRoot = $bridgeRoot; assetMount = "/ReleaseTest"; projectReady = $true; processId = $PID } | ConvertTo-Json
    $editorSession = $null
    for ($attempt = 0; $attempt -lt 8 -and -not $editorSession; $attempt++) {
        try {
            $editorSession = Invoke-RestMethod -Uri "$baseUri/api/editor/session" -Method Post -Headers $editorHeaders -ContentType "application/json" -Body $editorSessionBody -TimeoutSec 3
        }
        catch {
            $errorText = "$($_.ErrorDetails.Message) $($_.Exception.Message)"
            if ($errorText -notmatch 'reporting UEFN editor process is not running' -or $attempt -eq 7) { throw }
            Start-Sleep -Milliseconds 500
        }
    }
    if (-not $editorSession.success) { throw "The packaged release could not establish its verified editor test session." }

    # Exercise the packaged bridge with a synthetic existing-project record.
    # The record carries a published identity so the smoke test proves that a
    # renderer-shaped full-record edit is tolerated without changing identity.
    $placeholderPackage = Join-Path $bridgeRoot "EntitlementIcons\UTM_PlaceholderIcon.uasset"
    New-Item -ItemType Directory -Path (Split-Path -Parent $placeholderPackage) -Force | Out-Null
    [IO.File]::WriteAllText($placeholderPackage, "packaged CRUD acceptance fixture", [Text.UTF8Encoding]::new($false))
    function Invoke-PackagedCatalogMutation {
        param([Parameter(Mandatory = $true)] [object]$Operation, [Parameter(Mandatory = $true)] [string]$Revision)
        $body = @{ expectedRevision = $Revision; operation = $Operation } | ConvertTo-Json -Depth 20
        return Invoke-RestMethod -Uri "$baseUri/api/catalog/mutate" -Method Post -Headers $headers -ContentType "application/json" -Body $body -TimeoutSec 5
    }
    $migratedRecord = @{
        id = "packaged-migrated"
        verseKey = "published_offer"
        publicIdentity = @{ apiStem = "PublishedOffer"; metadataStem = "PublishedOffer"; entitlementStem = "PublishedOffer"; priceStem = "published_offer"; offerStem = "published_offer" }
        name = "Packaged migrated offer"
        shortDescription = "Packaged acceptance"
        description = "Packaged acceptance"
        priceVBucks = 100
        itemType = "durable"
        maxCount = 1
        autoConsume = $false
        iconTexture = "EntitlementIcons.UTM_PlaceholderIcon"
        flags = @{ paidRandomItem = $false; paidRandomItemOdds = ""; paidArea = $false; consequentialToGameplay = $true }
        triggers = @{ generateTriggerBinding = $true; generateButtonBinding = $false; generateSuccessTriggerBinding = $true }
    }
    $openBody = @{
        config = @{ targetVerseFileName = "packaged_recovery.verse"; assetFolderName = "EntitlementIcons" }
        recovery = @{ entitlements = @($migratedRecord); bundles = @(); storefrontMembership = @{ allOffers = @(@{ entitlementId = "packaged-migrated" }); focused = @() }; retiredVerseKeys = @() }
    } | ConvertTo-Json -Depth 20
    $openedCatalog = Invoke-RestMethod -Uri "$baseUri/api/catalog/open" -Method Post -Headers $headers -ContentType "application/json" -Body $openBody -TimeoutSec 5
    if (-not $openedCatalog.success -or $openedCatalog.catalog.entitlements.Count -ne 1) { throw "The packaged bridge could not open the CRUD acceptance catalog." }
    $catalogRevision = [string]$openedCatalog.catalog.revision
    $migrated = $openedCatalog.catalog.entitlements[0]
    $migrated.name = "Packaged migrated edit"
    $edited = Invoke-PackagedCatalogMutation -Operation @{ type = "update_entitlement"; entitlementId = $migrated.id; data = $migrated } -Revision $catalogRevision
    if (-not $edited.success -or $edited.catalog.entitlements[0].verseKey -ne "published_offer" -or $edited.catalog.entitlements[0].publicIdentity.apiStem -ne "PublishedOffer") { throw "Packaged migrated full-record edit did not preserve public identity." }
    $catalogRevision = [string]$edited.catalog.revision
    $createdCrud = Invoke-PackagedCatalogMutation -Operation @{ type = "create_entitlement"; data = @{ name = "Packaged CRUD temporary"; shortDescription = "Temporary"; description = "Temporary" } } -Revision $catalogRevision
    $temporary = @($createdCrud.catalog.entitlements | Where-Object { $_.name -eq "Packaged CRUD temporary" })[0]
    if (-not $temporary) { throw "Packaged bridge CRUD create did not return the temporary entitlement." }
    $catalogRevision = [string]$createdCrud.catalog.revision
    $temporary.name = "Packaged CRUD edited"
    $editedCrud = Invoke-PackagedCatalogMutation -Operation @{ type = "update_entitlement"; entitlementId = $temporary.id; data = $temporary } -Revision $catalogRevision
    if (-not $editedCrud.success) { throw "Packaged bridge CRUD edit failed." }
    $catalogRevision = [string]$editedCrud.catalog.revision
    $createdAlternate = Invoke-PackagedCatalogMutation -Operation @{ type = "create_alternate_offer"; data = @{ entitlementId = $temporary.id; name = "Packaged temporary alternate"; shortDescription = "Temporary"; description = "Temporary" } } -Revision $catalogRevision
    $alternate = $createdAlternate.affected
    if (-not $alternate -or -not $alternate.verseKey) { throw "Packaged bridge CRUD alternate create failed." }
    $catalogRevision = [string]$createdAlternate.catalog.revision
    $alternate.name = "Packaged temporary alternate edited"
    $editedAlternate = Invoke-PackagedCatalogMutation -Operation @{ type = "update_alternate_offer"; entitlementId = $temporary.id; alternateOfferId = $alternate.id; data = $alternate } -Revision $catalogRevision
    if (-not $editedAlternate.success) { throw "Packaged bridge CRUD alternate edit failed." }
    $catalogRevision = [string]$editedAlternate.catalog.revision
    $deletedAlternate = Invoke-PackagedCatalogMutation -Operation @{ type = "delete_alternate_offer"; entitlementId = $temporary.id; alternateOfferId = $alternate.id } -Revision $catalogRevision
    $catalogRevision = [string]$deletedAlternate.catalog.revision
    $deletedTemporary = Invoke-PackagedCatalogMutation -Operation @{ type = "delete_entitlement"; entitlementId = $temporary.id } -Revision $catalogRevision
    if ($deletedTemporary.catalog.entitlements.Count -ne 1 -or $deletedTemporary.catalog.entitlements[0].id -ne "packaged-migrated" -or $deletedTemporary.catalog.entitlements[0].verseKey -ne "published_offer") { throw "Packaged bridge CRUD cleanup changed the original migrated record." }
    Write-Host "Verified packaged entitlement and alternate CRUD, migrated full-record edit, identity preservation, and temporary cleanup." -ForegroundColor Green

    $generatePngScript = @'
const importedSharp = require(process.argv[2]);
const sharp = importedSharp.default ?? importedSharp;
sharp({ create: { width: Number(process.argv[4]), height: Number(process.argv[5]), channels: 4, background: { r: 24, g: 180, b: 220, alpha: 1 } } })
  .png().toFile(process.argv[3]).catch(error => { console.error(error); process.exitCode = 1; });
'@
    $inspectPngScript = @'
const importedSharp = require(process.argv[2]);
const sharp = importedSharp.default ?? importedSharp;
sharp(process.argv[3]).ensureAlpha().raw().toBuffer({ resolveWithObject: true }).then(({ data, info }) => {
  let minX = info.width, maxX = -1, minY = info.height, maxY = -1;
  for (let y = 0; y < info.height; y += 1) for (let x = 0; x < info.width; x += 1) {
    if (data[(y * info.width + x) * info.channels + 3] > 0) {
      minX = Math.min(minX, x); maxX = Math.max(maxX, x); minY = Math.min(minY, y); maxY = Math.max(maxY, y);
    }
  }
  process.stdout.write(JSON.stringify({ width: info.width, height: info.height, minX, maxX, minY, maxY }));
}).catch(error => { console.error(error); process.exitCode = 1; });
'@
    $sharpRoot = Join-Path $appRoot "node_modules\sharp"
    $generatePngPath = Join-Path $bridgeRoot "generate-packaged-png.cjs"
    $inspectPngPath = Join-Path $bridgeRoot "inspect-packaged-png.cjs"
    [IO.File]::WriteAllText($generatePngPath, $generatePngScript, [Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText($inspectPngPath, $inspectPngScript, [Text.UTF8Encoding]::new($false))
    function Invoke-PackagedNode {
        param([string]$ScriptPath, [string[]]$Arguments)
        $stdoutPath = Join-Path $bridgeRoot ("packaged-node-" + [guid]::NewGuid().ToString("N") + ".stdout.log")
        $stderrPath = Join-Path $bridgeRoot ("packaged-node-" + [guid]::NewGuid().ToString("N") + ".stderr.log")
        $quotedArguments = @('"' + $ScriptPath.Replace('"', '\"') + '"') + @($Arguments | ForEach-Object { '"' + $_.Replace('"', '\"') + '"' })
        $nodeProcess = Start-Process -FilePath $desktop -ArgumentList $quotedArguments -WorkingDirectory $appRoot -PassThru -Wait -WindowStyle Hidden -RedirectStandardOutput $stdoutPath -RedirectStandardError $stderrPath
        $stdoutText = Get-Content -LiteralPath $stdoutPath -Raw -ErrorAction SilentlyContinue
        $stderrText = Get-Content -LiteralPath $stderrPath -Raw -ErrorAction SilentlyContinue
        if ($nodeProcess.ExitCode -ne 0) { throw "Packaged Electron Node execution failed with exit $($nodeProcess.ExitCode): $stderrText" }
        return $stdoutText
    }
    function New-PackagedTestPng {
        param([string]$Path, [int]$Width, [int]$Height)
        Invoke-PackagedNode -ScriptPath $generatePngPath -Arguments @($sharpRoot, $Path, [string]$Width, [string]$Height) | Out-Null
        if (-not (Test-Path -LiteralPath $Path)) { throw "The packaged sharp runtime could not create a PNG test fixture." }
    }
    function Send-TextureImport {
        param([string]$Path, [string]$AssetName)
        Invoke-RestMethod -Uri "$baseUri/api/editor/session" -Method Post -Headers $editorHeaders -ContentType "application/json" -Body $editorSessionBody -TimeoutSec 3 | Out-Null
        $client = [Net.Http.HttpClient]::new()
        $multipart = [Net.Http.MultipartFormDataContent]::new()
        try {
            $client.DefaultRequestHeaders.Add("X-UEM-Token", $env:UEM_SESSION_TOKEN)
            $multipart.Add([Net.Http.StringContent]::new("EntitlementIcons"), "assetFolderName")
            $multipart.Add([Net.Http.StringContent]::new($AssetName), "assetName")
            $imageContent = [Net.Http.ByteArrayContent]::new([IO.File]::ReadAllBytes($Path))
            $imageContent.Headers.ContentType = [Net.Http.Headers.MediaTypeHeaderValue]::new("image/png")
            $multipart.Add($imageContent, "image", [IO.Path]::GetFileName($Path))
            $response = $client.PostAsync("$baseUri/api/texture/import", $multipart).GetAwaiter().GetResult()
            $body = $response.Content.ReadAsStringAsync().GetAwaiter().GetResult() | ConvertFrom-Json
            if (-not $response.IsSuccessStatusCode -or -not $body.success) { throw "Packaged texture import queue failed: $($body.error)" }
            return $body
        }
        finally { $multipart.Dispose(); $client.Dispose() }
    }
    function Complete-TextureImport {
        param([string]$JobId, [string]$AssetName)
        $body = @{ success = $true; destinationPath = "/ReleaseTest/EntitlementIcons"; assetObjectPath = "/ReleaseTest/EntitlementIcons/$AssetName.$AssetName" } | ConvertTo-Json
        $completed = Invoke-RestMethod -Uri "$baseUri/api/texture/import/$JobId/result" -Method Post -Headers $editorHeaders -ContentType "application/json" -Body $body -TimeoutSec 3
        if ($completed.status -ne "completed") { throw "The packaged texture import could not be completed." }
    }

    $powerOfTwoSource = Join-Path $bridgeRoot "power-of-two-source.png"
    New-PackagedTestPng -Path $powerOfTwoSource -Width 256 -Height 512
    $powerOfTwoJob = Send-TextureImport -Path $powerOfTwoSource -AssetName "PowerOfTwoTest"
    $powerOfTwoClaim = Invoke-RestMethod -Uri "$baseUri/api/texture/import/next" -Headers $editorHeaders -TimeoutSec 3
    if ($powerOfTwoClaim.job.jobId -ne $powerOfTwoJob.jobId) { throw "The packaged release claimed the wrong power-of-two texture job." }
    if ((Get-FileHash -LiteralPath $powerOfTwoSource -Algorithm SHA256).Hash -ne (Get-FileHash -LiteralPath $powerOfTwoClaim.job.sourcePath -Algorithm SHA256).Hash) {
        throw "The packaged release modified a PNG whose dimensions were already powers of two."
    }
    Complete-TextureImport -JobId $powerOfTwoJob.jobId -AssetName "PowerOfTwoTest"

    $nonPowerOfTwoSource = Join-Path $bridgeRoot "non-power-of-two-source.png"
    New-PackagedTestPng -Path $nonPowerOfTwoSource -Width 300 -Height 500
    $nonPowerOfTwoJob = Send-TextureImport -Path $nonPowerOfTwoSource -AssetName "NonPowerOfTwoTest"
    $nonPowerOfTwoClaim = Invoke-RestMethod -Uri "$baseUri/api/texture/import/next" -Headers $editorHeaders -TimeoutSec 3
    if ($nonPowerOfTwoClaim.job.jobId -ne $nonPowerOfTwoJob.jobId) { throw "The packaged release claimed the wrong normalized texture job." }
    $inspectionText = (Invoke-PackagedNode -ScriptPath $inspectPngPath -Arguments @($sharpRoot, $nonPowerOfTwoClaim.job.sourcePath)).Trim()
    $inspection = $inspectionText | ConvertFrom-Json
    if ($inspection.width -ne 256 -or $inspection.height -ne 512 -or $inspection.minX -ne 0 -or $inspection.maxX -ne 255 -or $inspection.minY -ne 42 -or $inspection.maxY -ne 468) {
        throw "The packaged 300x500 texture was not proportionally normalized to the expected 256x512 bounds: $inspectionText"
    }
    Complete-TextureImport -JobId $nonPowerOfTwoJob.jobId -AssetName "NonPowerOfTwoTest"
    Write-Host "Verified packaged power-of-two byte preservation and minimal-padding proportional normalization."

    $saveBody = @{ fileName = "release_smoke.verse"; content = "# release smoke test"; createBackup = $true; expectedHash = $null } | ConvertTo-Json
    $saved = Invoke-RestMethod -Uri "$baseUri/api/verse/save" -Method Post -Headers $headers -ContentType "application/json" -Body $saveBody -TimeoutSec 3
    if (-not $saved.success -or $saved.contentHash -notmatch '^[a-f0-9]{64}$') { throw "The release could not save a revision-tracked Verse file." }
    $loaded = Invoke-RestMethod -Uri "$baseUri/api/verse/load" -Method Post -Headers $headers -ContentType "application/json" -Body '{"fileName":"release_smoke.verse"}' -TimeoutSec 3
    if ($loaded.content -ne "# release smoke test" -or $loaded.contentHash -ne $saved.contentHash) { throw "The release did not load its saved Verse revision losslessly." }
    Invoke-RestMethod -Uri "$baseUri/api/session/shutdown" -Method Post -Headers $headers -ContentType "application/json" -Body "{}" -TimeoutSec 3 | Out-Null
    if (-not $bridgeProcess.WaitForExit(5000)) { throw "The Electron-owned bridge did not exit after authenticated shutdown." }
    $bridgeProcess = $null
    Restore-ProcessEnvironment -Name "ELECTRON_RUN_AS_NODE"

    # Exercise the same renderer assertions against the extracted packaged app.
    # The test still creates its own deterministic showcase fixture and never
    # reads a creator's Documents project or writes screenshots.
    $uiScript = Join-Path $toolRoot "scripts\verify-electron-ui.cjs"
    $oldUiAppRoot = [Environment]::GetEnvironmentVariable("UEM_UI_APP_ROOT", "Process")
    $oldUiElectronPath = [Environment]::GetEnvironmentVariable("UEM_UI_ELECTRON_PATH", "Process")
    try {
        $env:UEM_UI_APP_ROOT = $appRoot
        $env:UEM_UI_ELECTRON_PATH = $desktop
        $uiElectronRunner = Join-Path $toolRoot "node_modules\\electron\\dist\\electron.exe"
        if (-not (Test-Path -LiteralPath $uiElectronRunner -PathType Leaf)) { throw "The Electron runner is missing for packaged renderer verification: $uiElectronRunner" }
        # Windows PowerShell can return immediately for a GUI-subsystem EXE.
        # Wait for the actual renderer process and inspect its own exit code.
        $uiStdoutPath = Join-Path $extractRoot "renderer.stdout.log"
        $uiStderrPath = Join-Path $extractRoot "renderer.stderr.log"
        $uiProcess = Start-Process -FilePath $uiElectronRunner -ArgumentList @('"' + $uiScript + '"') -WorkingDirectory $toolRoot -PassThru -Wait -WindowStyle Hidden -RedirectStandardOutput $uiStdoutPath -RedirectStandardError $uiStderrPath
        Get-Content -LiteralPath $uiStdoutPath -ErrorAction SilentlyContinue | Write-Host
        Get-Content -LiteralPath $uiStderrPath -ErrorAction SilentlyContinue | Write-Host
        if ($uiProcess.ExitCode -ne 0) { throw "The packaged renderer regression check failed with exit code $($uiProcess.ExitCode)." }
        Write-Host "Verified packaged renderer flags, dialogs, constrained scrolling, and native select focus without screenshots." -ForegroundColor Green
    }
    finally {
        [Environment]::SetEnvironmentVariable("UEM_UI_APP_ROOT", $oldUiAppRoot, "Process")
        [Environment]::SetEnvironmentVariable("UEM_UI_ELECTRON_PATH", $oldUiElectronPath, "Process")
    }

    # A first launch from an extracted portable package can spend more than the
    # source-tree check's 30 seconds in Chromium/AV cold start before the
    # dashboard is ready. Keep the same assertions, but give this packaged
    # acceptance run a bounded 60-second startup window.
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $PSScriptRoot "verify-electron-lifecycle.ps1") -ApplicationPath $desktop -PackageRoot $packageRoot -Packaged -Hidden -TimeoutSeconds 60
    if ($LASTEXITCODE -ne 0) { throw "The extracted Electron lifecycle failed with exit code $LASTEXITCODE." }
    Write-Host "Extracted ZIP contents, x64 architecture, image normalization, frontend, authentication, file IO, hidden lifecycle, switching, and shutdown checks passed." -ForegroundColor Green
}
finally {
    if ($bridgeProcess -and -not $bridgeProcess.HasExited) { Stop-Process -Id $bridgeProcess.Id -Force }
    foreach ($name in $oldEnvironment.Keys) { Restore-ProcessEnvironment -Name $name }
    if (-not $KeepTestFiles -and (Test-Path -LiteralPath $extractRoot)) {
        Remove-Item -LiteralPath $extractRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
    elseif ($KeepTestFiles) { Write-Host "Kept extracted test files at $extractRoot" -ForegroundColor Yellow }
}
