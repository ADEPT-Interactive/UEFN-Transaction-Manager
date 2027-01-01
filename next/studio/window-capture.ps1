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
function Save-View([string]$name,$Panel=$null) {
    if (!$Capture) {return}
    $r=[int[]]::new(4)
    [void][UtmWindow]::GetClientRect($h,$r)
    $bmp=[Drawing.Bitmap]::new($r[2],$r[3])
    try {
        $painted=$false
        $matchesSurface=0
        for($pass=0;$pass -lt 18;$pass++){
            $g=[Drawing.Graphics]::FromImage($bmp)
            $dc=$g.GetHdc()
            try {$ok=[UtmWindow]::PrintWindow($h,$dc,3)}
            finally {$g.ReleaseHdc($dc);$g.Dispose()}
            if(!$ok){throw "PrintWindow failed for $name"}
            # PrintWindow may succeed before WebView has submitted any pixels.
            # Probe interior colors across the app, including the navigation rail.
            # Keep the original full-size bitmap, and never persist a blank frame.
            $colors=[Collections.Generic.HashSet[int]]::new()
            for($row=1;$row -le 16 -and $colors.Count -lt 5;$row++){
                for($col=1;$col -le 29;$col++){
                    [void]$colors.Add($bmp.GetPixel([int]($r[2]*$col/30),[int]($r[3]*$row/17)).ToArgb())
                }
            }
            $painted=$colors.Count -ge 5
            if(!$painted){Start-Sleep -Milliseconds 120;continue}
            if(!$Panel){break}
            # A successful Win32 capture can still return a compositor frame from before a dialog.
            $matchesSurface=0
            foreach($x in $Panel.x){
                $c=$bmp.GetPixel([int]($x*$r[2]),[int]($Panel.y*$r[3]))
                if(([Math]::Abs($c.R-$Panel.rgb[0])+[Math]::Abs($c.G-$Panel.rgb[1])+[Math]::Abs($c.B-$Panel.rgb[2])) -le 8){$matchesSurface++}
            }
            if($matchesSurface -ge 2){break}
            Start-Sleep -Milliseconds 120
        }
        if(!$painted){throw "No rendered client pixels for $name"}
        if($Panel -and $matchesSurface -lt 2){throw "Stale or obscured client capture for $name"}
        $bmp.Save("$Capture-$name.png",[Drawing.Imaging.ImageFormat]::Png)
    }finally{$bmp.Dispose()}
}

