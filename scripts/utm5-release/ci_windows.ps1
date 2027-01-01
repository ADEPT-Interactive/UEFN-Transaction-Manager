# The medium fixture requires a 1092 x 729 client before the first WebView frame.
# Hosted Windows desktops may start at 1024 x 768. Use an advertised mode for
# this session only. Never resize UTM after startup or change a developer PC.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ($env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:GITHUB_ACTIONS -ne 'true' -or $env:GITHUB_REPOSITORY -ne 'ADEPT-Interactive/UEFN-Transaction-Manager') {
    throw 'Only the disposable GitHub-hosted Windows job may run this script.'
}
Set-Location -LiteralPath (Join-Path $PSScriptRoot '../../next')
$modes = @(python -B tests/studio_modes.py windows)
if (!$modes.Count -or $modes -notcontains 'labmedium' -or $modes -notcontains 'developermedium') {
    throw 'Incomplete Windows acceptance inventory'
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Collections.Generic;
public static class UtmRunnerDisplay {
    // DEVMODEW on Windows. Preserve the complete record supplied by the driver.
    [StructLayout(LayoutKind.Explicit, Size = 220)]
    public struct Mode {
        [FieldOffset(68)] public ushort Size;
        [FieldOffset(168)] public uint Bits;
        [FieldOffset(172)] public uint Width;
        [FieldOffset(176)] public uint Height;
        [FieldOffset(184)] public uint Frequency;
        public override string ToString() {
            return Width + "x" + Height + " " + Bits + "bpp " + Frequency + "Hz";
        }
    }
    [DllImport("user32.dll", ExactSpelling=true)]
    static extern bool EnumDisplaySettingsW(IntPtr device, int index, ref Mode mode);
    [DllImport("user32.dll", ExactSpelling=true)]
    static extern int ChangeDisplaySettingsW(ref Mode mode, uint flags);
    static bool Read(int index, out Mode mode) {
        mode = new Mode { Size = (ushort)Marshal.SizeOf<Mode>() };
        return EnumDisplaySettingsW(IntPtr.Zero, index, ref mode);
    }
    public static Mode Current() {
        Mode mode;
        if (!Read(-1, out mode)) throw new Exception("Cannot read the runner display");
        return mode;
    }
    public static void Apply(Mode mode) {
        // CDS_TEST then a dynamic change. No CDS_UPDATEREGISTRY or reboot.
        if (ChangeDisplaySettingsW(ref mode, 2) != 0 || ChangeDisplaySettingsW(ref mode, 0) != 0)
            throw new Exception("Cannot select " + mode);
        Mode actual = Current();
        if (actual.Width != mode.Width || actual.Height != mode.Height || actual.Bits != mode.Bits)
            throw new Exception("Expected " + mode + ", got " + actual);
    }
    public static Mode Choose(Mode original) {
        var choices = new List<Mode>();
        Mode item;
        for (int i = 0; Read(i, out item); ++i) {
            if (item.Bits == original.Bits && item.Width >= 1280 && item.Height >= 900 &&
                item.Width <= 1920 && item.Height <= 1200 && ChangeDisplaySettingsW(ref item, 2) == 0)
                choices.Add(item);
        }
        if (choices.Count == 0) throw new Exception("No supported display for the medium checks");
        choices.Sort((x,y) => (Math.Abs((long)x.Width - 1600) + Math.Abs((long)x.Height - 1050))
            .CompareTo(Math.Abs((long)y.Width - 1600) + Math.Abs((long)y.Height - 1050)));
        return choices[0];
    }
}
'@
$original = [UtmRunnerDisplay]::Current()
$change = $original.Width -lt 1280 -or $original.Height -lt 900
$failed = @()
"Runner display before capture $original"
try {
    if ($change) {
        $target = [UtmRunnerDisplay]::Choose($original)
        [UtmRunnerDisplay]::Apply($target)
    }
    "Runner display for capture $([UtmRunnerDisplay]::Current())"
    foreach ($mode in $modes) {
        $file = if ($mode -eq 'ui') { 'home' } else { '--example' }
        try {
            ./studio/capture.ps1 -Mode $mode -File $file -Name "ci-$mode" -Timeout 75
        } catch {
            $failed += $mode
            Write-Warning "Mode $mode failed. $($_.Exception.Message)"
        }
    }
    if ($failed.Count) { throw "Failed Windows modes $($failed -join ', ')" }
    "All $($modes.Count) Windows scenarios passed"
} finally {
    if ($change) { [UtmRunnerDisplay]::Apply($original) }
}
