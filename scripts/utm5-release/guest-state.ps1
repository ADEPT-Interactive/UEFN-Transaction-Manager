#requires -Version 7.4
# Observation only. Never writes a registry value, installs a program or changes networking.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$DisposableGuest,
    [string]$SignaturePath
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows -or [IntPtr]::Size -ne 8 -or !$env:COMPUTERNAME -or
    $DisposableGuest -cne $env:COMPUTERNAME) { throw 'This check is for the explicitly authorized Windows guest only.' }
$identity = [Security.Principal.WindowsIdentity]::GetCurrent()
if (!$identity.IsAuthenticated -or $identity.IsSystem -or $identity.Groups.Value -contains 'S-1-5-32-544') {
    throw 'A standard non-administrator guest user is required.'
}
if ([System.Net.NetworkInformation.NetworkInterface]::GetIsNetworkAvailable()) {
    throw 'Use an offline disposable guest with isolated loopback. Never change a workstation network.'
}
$operatingSystem = Get-CimInstance Win32_OperatingSystem
if ($operatingSystem.FreePhysicalMemory -lt (7 * 1MB) -or
    ([IO.DriveInfo]::new([IO.Path]::GetPathRoot($env:LOCALAPPDATA))).AvailableFreeSpace -lt 20GB) {
    throw 'Insufficient guest resources.'
}
if (Get-Process -Name UnrealEditor,UnrealEditorFortnite,ShaderCompileWorker,FortniteClient*,cargo,rustc,link,makensis -ErrorAction SilentlyContinue) {
    throw 'Keep the guest dedicated to the registered test.'
}
if ($SignaturePath) {
    [ordered]@{signature=(Get-AuthenticodeSignature -LiteralPath $SignaturePath).Status.ToString()} | ConvertTo-Json -Compress
    exit 0
}
$guid = '17dc548b-ded7-59b3-844c-78d26cbe8d5a'
$name = 'UEFN Transaction Manager'
$oldName = 'UEFN Entitlement Manager'
$entries = [Collections.Generic.List[object]]::new()
$locations = [Collections.Generic.List[object]]::new()
foreach ($hive in @('CurrentUser','LocalMachine')) {
    foreach ($view in @('Registry64','Registry32')) {
        $base = [Microsoft.Win32.RegistryKey]::OpenBaseKey([Microsoft.Win32.RegistryHive]$hive, [Microsoft.Win32.RegistryView]$view)
        try {
            $record = $base.OpenSubKey("Software\$guid", $false)
            if ($record) {
                try { $locations.Add([ordered]@{hive=$hive; path=$record.GetValue('InstallLocation')}) }
                finally { $record.Dispose() }
            }
            $uninstall = $base.OpenSubKey('Software\Microsoft\Windows\CurrentVersion\Uninstall',$false)
            if (!$uninstall) { continue }
            try {
                foreach ($key in $uninstall.GetSubKeyNames()) {
                    $item = $uninstall.OpenSubKey($key, $false)
                    if (!$item) { throw 'Guest registry changed while observing.' }
                    try {
                        $display = $item.GetValue('DisplayName')
                        if ($key -ieq $guid -or $display -like "$name*" -or $display -like "$oldName*") {
                            $entries.Add([ordered]@{hive=$hive; key=$key; display=$display
                                version=$item.GetValue('DisplayVersion'); uninstall=$item.GetValue('UninstallString')})
                        }
                    } finally { $item.Dispose() }
                }
            } finally { $uninstall.Dispose() }
        } finally { $base.Dispose() }
    }
}
# HKCU\Software is shared between registry views on ordinary x64 Windows.
# Preserve all distinct entries. Do not infer success from one matching view.
$desktop = [Environment]::GetFolderPath([Environment+SpecialFolder]::DesktopDirectory)
$programs = [Environment]::GetFolderPath([Environment+SpecialFolder]::Programs)
$shell = New-Object -ComObject WScript.Shell
$links = [ordered]@{}
try {
    foreach ($kind in @('desktop','menu')) {
        $folder = if ($kind -eq 'desktop') { $desktop } else { $programs }
        if (!$folder) { throw 'Expected local guest shell folders.' }
        foreach ($baseName in @($name, $oldName)) {
            $path = Join-Path $folder "$baseName.lnk"
            if (!(Test-Path -LiteralPath $path -PathType Leaf)) { continue }
            if ((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw 'Redirected link'
            }
            $shortcut = $shell.CreateShortcut($path)
            try {
                $links["$kind/$baseName"] = [ordered]@{target=$shortcut.TargetPath; args=$shortcut.Arguments}
            } finally { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($shortcut) }
        }
    }
} finally { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($shell) }
$active = @(Get-CimInstance Win32_Process -Filter "Name='UEFN Transaction Manager.exe' or Name='UEFN Entitlement Manager.exe' or Name='utm-desktop.exe' or Name='utm.exe'" |
    ForEach-Object { [ordered]@{name=$_.Name; path=$_.ExecutablePath; pid=$_.ProcessId} })
[ordered]@{
    bootTicks=$operatingSystem.LastBootUpTime.ToUniversalTime().Ticks
    observedTicks=[DateTime]::UtcNow.Ticks
    entries=$entries.ToArray()
    locations=$locations.ToArray()
    links=$links
    active=$active
    home=[Environment]::GetFolderPath([Environment+SpecialFolder]::UserProfile)
    local=[Environment]::GetFolderPath([Environment+SpecialFolder]::LocalApplicationData)
    roaming=[Environment]::GetFolderPath([Environment+SpecialFolder]::ApplicationData)
    desktop=$desktop
    menu=$programs
} | ConvertTo-Json -Depth 5 -Compress
