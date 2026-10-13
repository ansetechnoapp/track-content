param([switch]$CompactMenu)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$designRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
$baselinePath = Join-Path $designRoot 'baseline\home-library-closed-1920x1058.png'
$titlebarPath = Join-Path $designRoot 'baseline\user-window-titlebar.png'
$revisionSuffix = if ($CompactMenu) { '-v2' } else { '' }
$collapsedPath = Join-Path $designRoot "proposed-collapsed$revisionSuffix.png"
$openPath = Join-Path $designRoot "proposed-menu-open$revisionSuffix.png"
$menuWidth = if ($CompactMenu) { 158 } else { 244 }

foreach ($path in @($baselinePath, $titlebarPath)) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Image source absente : $path"
    }
}
foreach ($path in @($collapsedPath, $openPath)) {
    if (Test-Path -LiteralPath $path) {
        throw "La sortie existe déjà; conserver cette exploration et choisir un nouveau nom : $path"
    }
}

$baseline = [System.Drawing.Bitmap]::new($baselinePath)
$titlebar = [System.Drawing.Bitmap]::new($titlebarPath)
if ($baseline.Width -ne 1920 -or $baseline.Height -ne 1058 -or $titlebar.Width -ne 1920 -or $titlebar.Height -ne 22) {
    throw "Tailles inattendues : contenu $($baseline.Width)x$($baseline.Height), titre $($titlebar.Width)x$($titlebar.Height)."
}

function New-RoundedRectanglePath([float]$x, [float]$y, [float]$width, [float]$height, [float]$radius) {
    $diameter = $radius * 2
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddArc($x, $y, $diameter, $diameter, 180, 90)
    $path.AddArc($x + $width - $diameter, $y, $diameter, $diameter, 270, 90)
    $path.AddArc($x + $width - $diameter, $y + $height - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($x, $y + $height - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    return $path
}

function Draw-Selector([System.Drawing.Graphics]$graphics, [bool]$menuOpen) {
    $toolbarColor = $baseline.GetPixel(1280, 10)
    $toolbarBrush = [System.Drawing.SolidBrush]::new($toolbarColor)
    # The existing four labels occupy this span; the divider at y=60 stays visible.
    $graphics.FillRectangle($toolbarBrush, 1295, 22, 475, 38)

    $buttonBounds = [System.Drawing.RectangleF]::new(1304, 27, 158, 28)
    $buttonPath = New-RoundedRectanglePath $buttonBounds.X $buttonBounds.Y $buttonBounds.Width $buttonBounds.Height 4
    $buttonFill = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(226, 235, 208))
    $buttonBorder = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(86, 124, 41), 1)
    $graphics.FillPath($buttonFill, $buttonPath)
    $graphics.DrawPath($buttonBorder, $buttonPath)

    $font = [System.Drawing.Font]::new('Segoe UI', 9.25, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Point)
    $activeText = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(91, 119, 43))
    $textFormat = [System.Drawing.StringFormat]::new()
    $textFormat.Alignment = [System.Drawing.StringAlignment]::Near
    $textFormat.LineAlignment = [System.Drawing.StringAlignment]::Center
    $graphics.DrawString('Atelier natif', $font, $activeText, [System.Drawing.RectangleF]::new(1313, 27, 116, 28), $textFormat)

    $caret = [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(1440, 38),
        [System.Drawing.PointF]::new(1448, 38),
        [System.Drawing.PointF]::new(1444, 43)
    )
    $graphics.FillPolygon($activeText, $caret)

    if ($menuOpen) {
        $menuX = 1304
        $menuY = 58
        $rowHeight = 30
        $menuHeight = 128
        $shadow = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(34, 25, 34, 28))
        $panel = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 255, 254, 252))
        $panelBorder = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(207, 217, 210), 1)
        $graphics.FillRectangle($shadow, $menuX + 3, $menuY + 4, $menuWidth, $menuHeight)
        $graphics.FillRectangle($panel, $menuX, $menuY, $menuWidth, $menuHeight)
        $graphics.DrawRectangle($panelBorder, $menuX, $menuY, $menuWidth, $menuHeight)

        $items = @('Atelier natif', 'Outils web', 'Studio de montage', 'HyperFrames Studio')
        for ($index = 0; $index -lt $items.Count; $index++) {
            $rowY = $menuY + 4 + ($index * $rowHeight)
            if ($index -eq 0) {
                $selectedRow = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(235, 242, 222))
                $graphics.FillRectangle($selectedRow, $menuX + 1, $rowY, $menuWidth - 2, $rowHeight)
                $selectedRow.Dispose()
            }
            $itemText = if ($index -eq 0) { $activeText } else { [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(52, 65, 69)) }
            $graphics.DrawString($items[$index], $font, $itemText, [System.Drawing.RectangleF]::new($menuX + 13, $rowY, $menuWidth - 26, $rowHeight), $textFormat)
            if ($index -ne 0) { $itemText.Dispose() }
        }

        $shadow.Dispose()
        $panel.Dispose()
        $panelBorder.Dispose()
    }

    $toolbarBrush.Dispose()
    $buttonPath.Dispose()
    $buttonFill.Dispose()
    $buttonBorder.Dispose()
    $font.Dispose()
    $activeText.Dispose()
    $textFormat.Dispose()
}

function Save-Mockup([string]$path, [bool]$menuOpen) {
    $canvas = [System.Drawing.Bitmap]::new(1920, 1080, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($canvas)
    $graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceOver
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
    $graphics.DrawImage($titlebar, 0, 0, 1920, 22)
    $graphics.DrawImage($baseline, 0, 22, 1920, 1058)
    Draw-Selector $graphics $menuOpen
    $canvas.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $graphics.Dispose()
    $canvas.Dispose()
}

try {
    Save-Mockup $collapsedPath $false
    Save-Mockup $openPath $true
} finally {
    $baseline.Dispose()
    $titlebar.Dispose()
}

Get-Item -LiteralPath $collapsedPath, $openPath | Select-Object FullName, Length
