param(
    [string]$Source = (Join-Path $PSScriptRoot '..\navigation-rail-order-2026-10-11\after-live.png')
)

Add-Type -AssemblyName System.Drawing

$sourcePath = (Resolve-Path -LiteralPath $Source).Path
$sourceBitmap = [System.Drawing.Bitmap]::new($sourcePath)
$fontFamily = [System.Drawing.FontFamily]::new('Segoe UI')
$background = [System.Drawing.Color]::FromArgb(255, 17, 23, 25)
$cardFill = [System.Drawing.Color]::FromArgb(255, 23, 33, 36)
$cardBorder = [System.Drawing.Color]::FromArgb(255, 52, 71, 75)
$text = [System.Drawing.Color]::FromArgb(255, 229, 237, 235)
$muted = [System.Drawing.Color]::FromArgb(255, 149, 164, 163)
$accent = [System.Drawing.Color]::FromArgb(255, 192, 236, 98)
$success = [System.Drawing.Color]::FromArgb(255, 125, 211, 128)

function Draw-Label(
    [System.Drawing.Graphics]$Graphics,
    [string]$Value,
    [float]$X,
    [float]$Y,
    [float]$Size,
    [System.Drawing.Color]$Color,
    [bool]$Bold = $false
) {
    $style = if ($Bold) { [System.Drawing.FontStyle]::Bold } else { [System.Drawing.FontStyle]::Regular }
    $font = [System.Drawing.Font]::new($fontFamily, $Size, $style, [System.Drawing.GraphicsUnit]::Pixel)
    $brush = [System.Drawing.SolidBrush]::new($Color)
    $Graphics.DrawString($Value, $font, $brush, $X, $Y)
    $brush.Dispose()
    $font.Dispose()
}

function New-ContextCanvas {
    $bitmap = [System.Drawing.Bitmap]::new($sourceBitmap.Width, $sourceBitmap.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
    $graphics.DrawImageUnscaled($sourceBitmap, 0, 0)
    # The right dock no longer owns the active context; this space is available
    # to the workspace or to another real dock tool such as Terminal.
    $backgroundBrush = [System.Drawing.SolidBrush]::new($background)
    $graphics.FillRectangle($backgroundBrush, 1145, 70, $bitmap.Width - 1145, $bitmap.Height - 70)
    $backgroundBrush.Dispose()
    return @{ Bitmap = $bitmap; Graphics = $graphics }
}

function New-RoundedRectanglePath([int]$X, [int]$Y, [int]$Width, [int]$Height, [int]$Radius) {
    $diameter = $Radius * 2
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddArc($X, $Y, $diameter, $diameter, 180, 90)
    $path.AddArc($X + $Width - $diameter, $Y, $diameter, $diameter, 270, 90)
    $path.AddArc($X + $Width - $diameter, $Y + $Height - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($X, $Y + $Height - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    return $path
}

function Draw-CardBase([System.Drawing.Graphics]$Graphics, [int]$X, [int]$Y, [int]$Width, [int]$Height) {
    $shadow = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(140, 0, 0, 0))
    $fill = [System.Drawing.SolidBrush]::new($cardFill)
    $border = [System.Drawing.Pen]::new($cardBorder, 1.0)
    $accentBrush = [System.Drawing.SolidBrush]::new($accent)
    $shadowPath = New-RoundedRectanglePath ($X + 5) ($Y + 7) $Width $Height 9
    $cardPath = New-RoundedRectanglePath $X $Y $Width $Height 9
    $accentPath = New-RoundedRectanglePath $X ($Y + 8) 3 ($Height - 16) 2
    $Graphics.FillPath($shadow, $shadowPath)
    $Graphics.FillPath($fill, $cardPath)
    $Graphics.DrawPath($border, $cardPath)
    $Graphics.FillPath($accentBrush, $accentPath)
    # Small pointer ties the card to the existing context icon in the toolbar.
    $pointer = [System.Drawing.Point[]]@(
        [System.Drawing.Point]::new($X + $Width - 34, $Y),
        [System.Drawing.Point]::new($X + $Width - 18, $Y),
        [System.Drawing.Point]::new(1644, 69)
    )
    $pointerBrush = [System.Drawing.SolidBrush]::new($cardFill)
    $Graphics.FillPolygon($pointerBrush, $pointer)
    $pointerBrush.Dispose()
    $shadow.Dispose()
    $fill.Dispose()
    $border.Dispose()
    $accentBrush.Dispose()
    $shadowPath.Dispose()
    $cardPath.Dispose()
    $accentPath.Dispose()
}

try {
    $hover = New-ContextCanvas
    $g = $hover.Graphics
    Draw-CardBase $g 1292 82 378 250
    Draw-Label $g 'CONTEXTE ACTIF' 1310 101 11 $accent $true
    Draw-Label $g 'Accueil agents' 1310 124 23 $text $true
    $divider = [System.Drawing.Pen]::new($cardBorder, 1)
    $g.DrawLine($divider, 1310, 164, 1652, 164)
    Draw-Label $g 'PROJET ACTIF' 1310 179 11 $accent $true
    Draw-Label $g 'La discipline bat la motivation' 1310 202 17 $text $true
    Draw-Label $g 'Un projet CapCut est associé.' 1310 233 13 $success
    $g.DrawLine($divider, 1310, 269, 1652, 269)
    Draw-Label $g "Survoler l’icône pour lire le contenu." 1310 281 11 $muted
    Draw-Label $g "Cliquer pour garder la fiche ouverte." 1310 298 11 $muted
    $divider.Dispose()
    $hover.Bitmap.Save((Join-Path $PSScriptRoot 'hover-context.png'), [System.Drawing.Imaging.ImageFormat]::Png)
    $hover.Graphics.Dispose()
    $hover.Bitmap.Dispose()

    $toast = New-ContextCanvas
    $g = $toast.Graphics
    Draw-CardBase $g 1388 82 282 83
    Draw-Label $g 'CONTEXTE ACTIF' 1404 97 10 $accent $true
    Draw-Label $g 'Accueil agents' 1404 117 15 $text $true
    Draw-Label $g 'La discipline bat la motivation' 1404 139 12 $muted
    $timer = [System.Drawing.SolidBrush]::new($accent)
    $g.FillRectangle($timer, 1398, 161, 258, 2)
    $timer.Dispose()
    $toast.Bitmap.Save((Join-Path $PSScriptRoot 'change-notification.png'), [System.Drawing.Imaging.ImageFormat]::Png)
    $toast.Graphics.Dispose()
    $toast.Bitmap.Dispose()
}
finally {
    $sourceBitmap.Dispose()
    $fontFamily.Dispose()
}
