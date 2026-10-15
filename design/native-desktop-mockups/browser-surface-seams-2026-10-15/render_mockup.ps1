Add-Type -AssemblyName System.Drawing

$folder = Split-Path -Parent $MyInvocation.MyCommand.Path
$sourcePath = Join-Path $folder 'baseline-user-capture.png'
$nativePath = Join-Path $folder 'post-build-egui-1280x820.png'
$outputPath = Join-Path $folder 'proposed-flush-surface.png'

$source = [System.Drawing.Bitmap]::FromFile($sourcePath)
if ($source.Width -ne 1919 -or $source.Height -ne 1032) {
    $source.Dispose()
    throw "Unexpected baseline dimensions: $($source.Width)x$($source.Height)"
}
$native = [System.Drawing.Bitmap]::FromFile($nativePath)
if ($native.Width -ne 1280 -or $native.Height -ne 820) {
    $source.Dispose()
    $native.Dispose()
    throw "Unexpected post-build dimensions: $($native.Width)x$($native.Height)"
}

$canvas = [System.Drawing.Bitmap]::new($source.Width, $source.Height)
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.DrawImageUnscaled($source, 0, 0)
$graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality

# The supplied screen has labeled media actions; the current post-build native
# capture has the already-requested icon-only actions. Reuse those exact pixels
# for the toolbar while retaining the user's one-tab state in the reference.
$toolbarContextSource = [System.Drawing.Rectangle]::new(220, 0, 876, 66)
$toolbarContextTarget = [System.Drawing.Rectangle]::new(220, 23, 876, 66)
$graphics.DrawImage($native, $toolbarContextTarget, $toolbarContextSource, [System.Drawing.GraphicsUnit]::Pixel)
$plumBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(48, 34, 53))
$graphics.FillRectangle($plumBrush, [System.Drawing.Rectangle]::new(1520, 23, 399, 66))
$plumBrush.Dispose()
$toolbarActionsSource = [System.Drawing.Rectangle]::new(1096, 17, 164, 32)
$toolbarActionsTarget = [System.Drawing.Rectangle]::new(1735, 40, 164, 32)
$graphics.DrawImage($native, $toolbarActionsTarget, $toolbarActionsSource, [System.Drawing.GraphicsUnit]::Pixel)

# The supplied screen shows the CEF child at x=233..1906, y=100..976.
# Extend it to the native shell bounds: x=220..1918, y=89..989. This is a
# deterministic composition: the CEF pixels come from the user capture because
# the current manual browser mode has no CDP screenshot endpoint.
$sourceRect = [System.Drawing.Rectangle]::new(233, 100, 1674, 877)
$targetRect = [System.Drawing.Rectangle]::new(220, 89, 1699, 901)
$graphics.DrawImage($source, $targetRect, $sourceRect, [System.Drawing.GraphicsUnit]::Pixel)

$graphics.Dispose()
$source.Dispose()
$native.Dispose()
$canvas.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
$canvas.Dispose()

Write-Output $outputPath
