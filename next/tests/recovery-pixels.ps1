# A stable PrintWindow frame can still belong to the previous page. Check
# for a visible modal transition independent of theme, position or screen size.
function Test-ReviewPaint([string]$Previous,[string]$Current) {
    $old=[Drawing.Bitmap]::new([IO.Path]::GetFullPath($Previous))
    try {
        $new=[Drawing.Bitmap]::new([IO.Path]::GetFullPath($Current))
        try {
            if($old.Width -ne $new.Width -or $old.Height -ne $new.Height){throw 'Unexpected resize during the review'}
            $changed=0
            for($i=1;$i -lt 32;$i++){
                for($j=1;$j -lt 20;$j++){
                    $x=[int]($new.Width*$i/32)
                    $y=[int]($new.Height*$j/20)
                    $a=$old.GetPixel($x,$y)
                    $b=$new.GetPixel($x,$y)
                    if(([Math]::Abs($a.R-$b.R)+[Math]::Abs($a.G-$b.G)+[Math]::Abs($a.B-$b.B)) -gt 12){$changed++}
                }
            }
            # Opening this modal dims the rest of the application. A caret,
            # focus change or disappearing status message is insufficient.
            return $changed -gt 0.2*31*19
        }finally{$new.Dispose()}
    }finally{$old.Dispose()}
}
