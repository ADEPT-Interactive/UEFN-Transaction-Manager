param([string]$Capture,[int]$Runs=1)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class UtmWindow {
    [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr h,int id);
    [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int msg,int n,StringBuilder b);
    [DllImport("user32",CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr h,int m,int w,string s);
    [DllImport("user32")] public static extern bool PrintWindow(IntPtr h,IntPtr dc,int flags);
    [DllImport("user32")] public static extern bool GetClientRect(IntPtr h,[Out] int[] r);
    [DllImport("user32")] public static extern bool SetProcessDPIAware();
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int width,int height,int flags);
    [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr h);
}
'@
[void][UtmWindow]::SetProcessDPIAware()
function Read-Control([int]$id) {
    $b=[Text.StringBuilder]::new(65536)
    [void][UtmWindow]::SendMessage([UtmWindow]::GetDlgItem($h,$id),13,65536,$b)
    $b.ToString()
}
function Invoke-Control([int]$id,[string]$value) {
    $control=[UtmWindow]::GetDlgItem($h,$id)
    $msg=if ($PSBoundParameters.ContainsKey('value')) {12} else {245}
    [void][UtmWindow]::SendMessage($control,$msg,0,$value)
    Start-Sleep -Milliseconds 80
}
function Save-View([string]$name) {
    if (!$Capture) {return}
    $r=[int[]]::new(4)
    [void][UtmWindow]::GetClientRect($h,$r)
    $bmp=[Drawing.Bitmap]::new($r[2],$r[3])
    $g=[Drawing.Graphics]::FromImage($bmp)
    $dc=$g.GetHdc()
    [void][UtmWindow]::PrintWindow($h,$dc,3)
    $g.ReleaseHdc($dc)
    $g.Dispose()
    $bmp.Save("$Capture-$name.png",[Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}
$exe=Join-Path $PSScriptRoot 'target/release/utm-desktop.exe'
$samples=foreach($run in 1..$Runs) {
    $info=[Diagnostics.ProcessStartInfo]::new($exe)
    $info.UseShellExecute=$false
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $p=[Diagnostics.Process]::Start($info)
    try {
        if (!$p.WaitForInputIdle(8000)) {throw 'No idle window'}
        do {
            $p.Refresh()
            $h=$p.MainWindowHandle
            if ($h -and (Read-Control 17) -eq 'Build your island catalog') {break}
            Start-Sleep -Milliseconds 5
        } while ($clock.ElapsedMilliseconds -lt 8000 -and !$p.HasExited)
        $clock.Stop()
        if (!$h -or (Read-Control 17) -ne 'Build your island catalog') {throw "No sample h=$h exit=$($p.HasExited) name=$(Read-Control 107)"}
        $clock.Elapsed.TotalMilliseconds
        if ($run -eq $Runs){
            $p.Refresh()
            $ws=$p.WorkingSet64
            $private=$p.PrivateMemorySize64
            $cpu=$p.TotalProcessorTime
            Start-Sleep -Seconds 2
            $p.Refresh()
            $idle=($p.TotalProcessorTime-$cpu).TotalMilliseconds
            Save-View 'home'
            Invoke-Control 102
            if ((Read-Control 3) -ne 'Sample island' -or (Read-Control 107) -ne 'Explorer Pass') {throw 'Sample did not open'}
            Save-View 'dark' 
            Invoke-Control 104
            Save-View 'light'
            Invoke-Control 105 'crate'
            if ((Read-Control 107) -ne 'Supply crate') {throw 'Search failed'}
            Invoke-Control 129
            if ((Read-Control 131) -notmatch 'On') {throw 'Missing disclosure controls'}
            Invoke-Control 130
            Invoke-Control 109 ''
            Invoke-Control 110
            if ((Read-Control 12) -notmatch 'odds disclosure') {throw 'Missing odds accepted'}
            Invoke-Control 109 'Silver 70%, Gold 30%'
            Save-View 'flags'
            Invoke-Control 110
            Invoke-Control 129
            if ((Read-Control 109) -ne 'Silver 70%, Gold 30%' -or (Read-Control 130) -notmatch 'Off') {throw 'Flags round trip failed'}
            Invoke-Control 113
            Invoke-Control 111
            Invoke-Control 108 '125'
            Invoke-Control 110
            if ((Read-Control 12) -notmatch 'steps of 50') {throw 'Invalid price accepted'}
            $originalShort=Read-Control 115
            Invoke-Control 115 'Updated crate summary'
            Invoke-Control 108 '550'
            Invoke-Control 110
            if ((Read-Control 12) -notmatch 'Draft updated') {throw 'Edit failed'}
            Invoke-Control 113
            if ((Read-Control 114) -notmatch 'box_price<public>:float = 550.0') {throw 'Verse preview failed'}
            Save-View 'verse'
            Invoke-Control 113
            Invoke-Control 111
            if ((Read-Control 108) -ne '500') {throw 'Undo failed'}
            if ((Read-Control 115) -ne $originalShort) {throw 'Short description undo failed'}
            Invoke-Control 120
            Invoke-Control 107 'Icons.Crate'
            Invoke-Control 108 '25'
            Invoke-Control 109 'XYZ'
            Invoke-Control 110
            if ((Read-Control 12) -notmatch 'two-letter') {throw 'Invalid country accepted'}
            Invoke-Control 109 'US, CA'
            Invoke-Control 127 'Unknown platform'
            Invoke-Control 110
            if ((Read-Control 12) -notmatch 'Supported platforms') {throw 'Invalid platform accepted'}
            Invoke-Control 127 'Xbox, iOS'
            Invoke-Control 128 '18'
            Save-View 'settings'
            $scale=[UtmWindow]::GetDpiForWindow($h)/96
            if(![UtmWindow]::SetWindowPos($h,0,0,0,[int](870*$scale),[int](713*$scale),22)){throw 'Resize failed'}
            Start-Sleep -Milliseconds 120
            Save-View 'compact'
            [void][UtmWindow]::SetWindowPos($h,0,0,0,[int](1140*$scale),[int](818*$scale),22)
            Invoke-Control 110
            if ((Read-Control 11) -notmatch 'Icons.Crate') {throw "Settings failed $(Read-Control 12)"}
            Invoke-Control 120
            if ((Read-Control 127) -ne 'Xbox, iOS' -or (Read-Control 128) -ne '18') {throw 'Restriction round trip failed'}
            Invoke-Control 113
            Invoke-Control 111
            if ((Read-Control 11) -match 'Icons.Crate') {throw 'Settings undo failed'}
        }
    } finally {
        if (!$p.HasExited) {$p.Kill();$p.WaitForExit()}
        $p.Dispose()
    }
}
$info.ArgumentList.Add((Resolve-Path (Join-Path $PSScriptRoot '../tests/dynamic.fixture')).Path)
$p=[Diagnostics.Process]::Start($info)
try {
    if (!$p.WaitForInputIdle(8000)) {throw 'Dynamic fixture did not load'}
    $p.Refresh()
    $h=$p.MainWindowHandle
    Invoke-Control 113
    $code=Read-Control 114
    foreach ($symbol in 'MakeLegacyPassDynamicOffer','ExecuteDynamicPurchasePassAlt','ExecuteDynamicPurchaseRestock','MakeStarterKitDynamicOffer','ExecuteDynamicPurchaseSpecial'){
        if (!$code.Contains($symbol)) {throw "Dynamic preview missing $symbol"}
    }
} finally {
    if (!$p.HasExited) {$p.Kill();$p.WaitForExit()}
    $p.Dispose()
}
[ordered]@{sha256=(Get-FileHash $exe).Hash;bytes=(Get-Item $exe).Length;readyMs=@($samples);
    workingSetBytes=$ws;privateBytes=$private;idleCpuMs=$idle} | ConvertTo-Json

