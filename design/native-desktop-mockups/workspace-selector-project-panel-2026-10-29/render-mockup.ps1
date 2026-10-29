$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$sourcePath = Join-Path $PSScriptRoot 'baseline\live-window-open-viewport.png'
$outputPath = Join-Path $PSScriptRoot 'mockup\workspace-selector-in-project-panel-1920x1032.png'
$source = [System.Drawing.Bitmap]::FromFile($sourcePath)
if ($source.Width -ne 1920 -or $source.Height -ne 1032) {
    throw "La capture source doit mesurer 1920 × 1032 px; obtenu $($source.Width) × $($source.Height)."
}

$proposal = $source.Clone(
    [System.Drawing.Rectangle]::new(0, 0, 1920, 1032),
    [System.Drawing.Imaging.PixelFormat]::Format32bppArgb
)
$graphics = [System.Drawing.Graphics]::FromImage($proposal)
$graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
$graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
$toolbarBrush = New-Object System.Drawing.SolidBrush($source.GetPixel(240, 50))
$panelBrush = New-Object System.Drawing.SolidBrush($source.GetPixel(15, 105))

# Clear the old selector slot and shift the existing tab row to the normal left inset.
$graphics.FillRectangle($toolbarBrush, 0, 38, 260, 40)
$graphics.DrawImage(
    $source,
    [System.Drawing.Rectangle]::new(14, 38, 1660, 40),
    [System.Drawing.Rectangle]::new(260, 38, 1660, 40),
    [System.Drawing.GraphicsUnit]::Pixel
)

# Add one selector row above the unchanged Projects heading and list.
$graphics.FillRectangle($panelBrush, 0, 78, 259, 954)
$graphics.DrawImage(
    $source,
    [System.Drawing.Rectangle]::new(0, 114, 259, 918),
    [System.Drawing.Rectangle]::new(0, 78, 259, 918),
    [System.Drawing.GraphicsUnit]::Pixel
)
$graphics.DrawImage(
    $source,
    [System.Drawing.Rectangle]::new(14, 88, 210, 29),
    [System.Drawing.Rectangle]::new(14, 40, 210, 29),
    [System.Drawing.GraphicsUnit]::Pixel
)

$graphics.Dispose()
$toolbarBrush.Dispose()
$panelBrush.Dispose()
$proposal.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
$proposal.Dispose()
$source.Dispose()
Get-Item -LiteralPath $outputPath | Select-Object FullName, Length
