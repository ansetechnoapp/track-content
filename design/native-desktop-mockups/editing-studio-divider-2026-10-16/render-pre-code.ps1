$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$directory = Split-Path -Parent $MyInvocation.MyCommand.Path
$source = Join-Path $directory 'baseline-native.png'
$destination = Join-Path $directory 'mockup-pre-code.png'
$bitmap = [System.Drawing.Bitmap]::FromFile($source)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$background = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 14, 20, 22))
$edge = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(255, 54, 69, 70), 1)

try {
    # This reference capture is 1280x820: inner Studio right edge x=432,
    # SidePanel edge x=440, CEF resize reserve extends to x=447.
    $graphics.FillRectangle($background, 432, 40, 8, 772)
    $graphics.DrawLine($edge, 440, 40, 440, 811)
    $graphics.FillRectangle($background, 441, 40, 6, 772)
    $bitmap.Save($destination, [System.Drawing.Imaging.ImageFormat]::Png)
}
finally {
    $edge.Dispose()
    $background.Dispose()
    $graphics.Dispose()
    $bitmap.Dispose()
}

Get-FileHash -Algorithm SHA256 $destination | Select-Object Path, Hash
