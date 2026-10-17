$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$sourcePath = Join-Path $PSScriptRoot 'postbuild-native.png'
$outputPath = Join-Path $PSScriptRoot 'mockup-outer-margins-pre-code.png'
$source = [System.Drawing.Bitmap]::FromFile($sourcePath)
$image = [System.Drawing.Bitmap]::new(2560, 852)
$graphics = [System.Drawing.Graphics]::FromImage($image)
$graphics.Clear([System.Drawing.Color]::FromArgb(245, 247, 239))
$font = [System.Drawing.Font]::new('Segoe UI', 14, [System.Drawing.FontStyle]::Bold)
$labelBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(35, 45, 44))
$canvasBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(14, 20, 22))

$graphics.DrawString('Capture actuelle · marges visibles', $font, $labelBrush, 12, 5)
$graphics.DrawString('Proposition · fond du Studio prolongé', $font, $labelBrush, 1292, 5)
$graphics.DrawImage($source, 0, 32, $source.Width, $source.Height)
$graphics.DrawImage($source, 1280, 32, $source.Width, $source.Height)

# Preserve the existing 8-point content inset; recolor only its exposed outer bands.
$graphics.FillRectangle($canvasBrush, 1280, 32 + 40, 780, 8)
$graphics.FillRectangle($canvasBrush, 1280, 32 + 48, 8, 764)
$graphics.FillRectangle($canvasBrush, 1280, 32 + 812, 780, 8)

$image.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
$canvasBrush.Dispose()
$labelBrush.Dispose()
$font.Dispose()
$graphics.Dispose()
$image.Dispose()
$source.Dispose()
Write-Output "Created $outputPath"
