param(
    [string]$Source = (Join-Path $PSScriptRoot 'user-capture-error-state-1919x1027.png'),
    [string]$Output = (Join-Path $PSScriptRoot 'proposal-message-center.png')
)

Add-Type -AssemblyName System.Drawing

$sourcePath = (Resolve-Path -LiteralPath $Source).Path
$sourceBitmap = [System.Drawing.Bitmap]::new($sourcePath)
$bitmap = [System.Drawing.Bitmap]::new($sourceBitmap.Width, $sourceBitmap.Height)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$fontFamily = [System.Drawing.FontFamily]::new('Segoe UI')
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
$graphics.DrawImageUnscaled($sourceBitmap, 0, 0)

$pageBackground = [System.Drawing.Color]::FromArgb(255, 20, 20, 20)
$surface = [System.Drawing.Color]::FromArgb(255, 23, 31, 34)
$messageFill = [System.Drawing.Color]::FromArgb(255, 30, 40, 43)
$border = [System.Drawing.Color]::FromArgb(255, 52, 68, 72)
$text = [System.Drawing.Color]::FromArgb(255, 236, 241, 236)
$muted = [System.Drawing.Color]::FromArgb(255, 165, 179, 180)
$accent = [System.Drawing.Color]::FromArgb(255, 198, 237, 114)
$error = [System.Drawing.Color]::FromArgb(255, 255, 145, 145)
$success = [System.Drawing.Color]::FromArgb(255, 136, 221, 136)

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

function New-RoundedRectanglePath(
    [int]$X,
    [int]$Y,
    [int]$Width,
    [int]$Height,
    [int]$Radius
) {
    $diameter = $Radius * 2
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path.AddArc($X, $Y, $diameter, $diameter, 180, 90)
    $path.AddArc($X + $Width - $diameter, $Y, $diameter, $diameter, 270, 90)
    $path.AddArc($X + $Width - $diameter, $Y + $Height - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($X, $Y + $Height - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    return $path
}

try {
    # Remove the inline render-status card marked in the user's screenshot.
    $backgroundBrush = [System.Drawing.SolidBrush]::new($pageBackground)
    $graphics.FillRectangle($backgroundBrush, 2, 206, 286, 82)
    $backgroundBrush.Dispose()

    # Red badge keeps the existing Context icon in view while indicating an error.
    $badgeCenter = [System.Drawing.PointF]::new(1675, 9)
    $badgeBrush = [System.Drawing.SolidBrush]::new($error)
    $graphics.FillEllipse($badgeBrush, 1669, 3, 12, 12)
    $badgeBrush.Dispose()
    Draw-Label $graphics '!' 1672.6 2.3 8.2 ([System.Drawing.Color]::White) $true

    # The popover stays anchored to the existing Context icon.
    $panelX = 1303
    $panelY = 76
    $panelWidth = 378
$panelHeight = 304
    $shadowColor = [System.Drawing.Color]::FromArgb(150, 0, 0, 0)
    $shadowBrush = [System.Drawing.SolidBrush]::new($shadowColor)
    $surfaceBrush = [System.Drawing.SolidBrush]::new($surface)
    $panelBorder = [System.Drawing.Pen]::new($accent, 1.2)
    $panelShadowPath = New-RoundedRectanglePath ($panelX + 4) ($panelY + 6) $panelWidth $panelHeight 8
    $panelPath = New-RoundedRectanglePath $panelX $panelY $panelWidth $panelHeight 8
    $graphics.FillPath($shadowBrush, $panelShadowPath)
    $graphics.FillPath($surfaceBrush, $panelPath)
    $graphics.DrawPath($panelBorder, $panelPath)

    Draw-Label $graphics 'CONTEXTE ACTIF' 1319 89 10.5 $accent $true
    Draw-Label $graphics 'Studio de montage' 1319 107 18 $text $true
    $divider = [System.Drawing.Pen]::new($border, 1)
    $graphics.DrawLine($divider, 1319, 140, 1665, 140)

    Draw-Label $graphics 'MESSAGES DU STUDIO' 1319 151 10.5 $accent $true
    $messageX = 1319
    $messageY = 173
    $messageWidth = 346
$messageHeight = 96
    $messageBrush = [System.Drawing.SolidBrush]::new($messageFill)
    $messageBorder = [System.Drawing.Pen]::new($border, 1)
    $messageAccent = [System.Drawing.SolidBrush]::new($error)
    $messagePath = New-RoundedRectanglePath $messageX $messageY $messageWidth $messageHeight 6
    $graphics.FillPath($messageBrush, $messagePath)
    $graphics.DrawPath($messageBorder, $messagePath)
    $graphics.FillRectangle($messageAccent, $messageX, $messageY + 8, 3, $messageHeight - 16)
    Draw-Label $graphics 'ÉCHEC DU RENDU' 1332 184 10.5 $error $true
    Draw-Label $graphics 'Le rendu a échoué.' 1332 204 13 $text
    Draw-Label $graphics 'La page de rendu du logiciel a été fermée.' 1332 226 12.2 $error

    $graphics.DrawLine($divider, 1319, 280, 1665, 280)
    Draw-Label $graphics 'PROJET ACTIF' 1319 292 10.5 $accent $true
    Draw-Label $graphics 'Expérience avec une bouteille Mirinda' 1319 313 15.5 $text $true
    Draw-Label $graphics 'Un projet CapCut est associé.' 1319 339 12 $success

    $bitmap.Save($Output, [System.Drawing.Imaging.ImageFormat]::Png)
}
finally {
    $divider.Dispose()
    $messagePath.Dispose()
    $messageAccent.Dispose()
    $messageBorder.Dispose()
    $messageBrush.Dispose()
    $panelPath.Dispose()
    $panelShadowPath.Dispose()
    $panelBorder.Dispose()
    $surfaceBrush.Dispose()
    $shadowBrush.Dispose()
    $graphics.Dispose()
    $bitmap.Dispose()
    $sourceBitmap.Dispose()
    $fontFamily.Dispose()
}
