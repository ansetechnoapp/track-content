$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function Color([string]$hex) {
    [System.Drawing.ColorTranslator]::FromHtml($hex)
}

function Draw-Text($graphics, [string]$text, [float]$x, [float]$y, [float]$size, [string]$hex, [string]$style = 'Regular') {
    $fontStyle = [System.Drawing.FontStyle]::$style
    $font = New-Object System.Drawing.Font('Segoe UI', $size, $fontStyle, [System.Drawing.GraphicsUnit]::Pixel)
    $brush = New-Object System.Drawing.SolidBrush((Color $hex))
    $graphics.DrawString($text, $font, $brush, $x, $y)
    $brush.Dispose()
    $font.Dispose()
}

function Draw-RoundedRect($graphics, [float]$x, [float]$y, [float]$width, [float]$height, [float]$radius, [string]$fill, [string]$stroke = '', [float]$strokeWidth = 1) {
    $diameter = $radius * 2
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $path.AddArc($x, $y, $diameter, $diameter, 180, 90)
    $path.AddArc(($x + $width - $diameter), $y, $diameter, $diameter, 270, 90)
    $path.AddArc(($x + $width - $diameter), ($y + $height - $diameter), $diameter, $diameter, 0, 90)
    $path.AddArc($x, ($y + $height - $diameter), $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    $fillBrush = New-Object System.Drawing.SolidBrush((Color $fill))
    $graphics.FillPath($fillBrush, $path)
    $fillBrush.Dispose()
    if ($stroke) {
        $pen = New-Object System.Drawing.Pen((Color $stroke), $strokeWidth)
        $graphics.DrawPath($pen, $path)
        $pen.Dispose()
    }
    $path.Dispose()
}

function Draw-Button($graphics, [float]$x, [float]$y, [float]$width, [float]$height, [string]$label, [float]$size = 12) {
    Draw-RoundedRect $graphics $x $y $width $height 6 '#29292F'
    Draw-Text $graphics $label ($x + 8) ($y + 3) $size '#D7D7DA'
}

$folder = Split-Path -Parent $PSScriptRoot
$baselinePath = Join-Path $folder 'evidence\reference-library-before.png'
$outputPath = Join-Path $PSScriptRoot 'library-half-width-50-percent.png'
$bitmap = [System.Drawing.Bitmap]::FromFile($baselinePath)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit

$panelWidth = [float]($bitmap.Width * 0.5)
$panelLeft = [float]($bitmap.Width - 18 - $panelWidth)
$panelTop = 78.0
$panelHeight = [float]($bitmap.Height - $panelTop - 8)
$innerLeft = $panelLeft + 14
$innerRight = $panelLeft + $panelWidth - 14

# Keep the captured application as the background, then redraw only its existing Library panel.
Draw-RoundedRect $graphics $panelLeft $panelTop $panelWidth $panelHeight 12 '#1B1B1F' '#08C1CF' 1

Draw-Text $graphics 'Bibliothèque' ($innerLeft + 1) 99 16 '#D8D8DB' 'Bold'
Draw-Button $graphics ($innerRight - 57) 99 57 18 'Fermer' 12
$separator = New-Object System.Drawing.Pen((Color '#303035'), 1)
$graphics.DrawLine($separator, $innerLeft, 133, $innerRight, 133)

Draw-Text $graphics 'Compositions' ($innerLeft + 21) 165 13 '#D0D0D3'
Draw-Text $graphics 'Assets' ($innerLeft + 131) 165 13 '#D0D0D3'
Draw-RoundedRect $graphics ($innerLeft + 185) 157 62 27 6 '#075F68'
Draw-Text $graphics 'Rendus' ($innerLeft + 195) 165 13 '#10D4E0'

Draw-RoundedRect $graphics $innerLeft 204 ($innerRight - $innerLeft) 20 6 '#151518' '#34343A'
Draw-Text $graphics 'Rechercher dans le projet…' ($innerLeft + 5) 207 12 '#8C8C91'
Draw-Button $graphics ($innerLeft + 1) 249 76 18 'Actualiser'
Draw-Button $graphics ($innerLeft + 85) 249 145 18 '□ Ajouter un rendu…'
$graphics.DrawLine($separator, $innerLeft, 291, $innerRight, 291)

Draw-Text $graphics 'Rendus' ($innerLeft + 1) 311 15 '#D8D8DB' 'Bold'
Draw-Text $graphics '1' ($innerLeft + 62) 313 13 '#D0D0D3'
$graphics.DrawLine($separator, $innerLeft, 344, $innerRight, 344)

$cardLeft = $innerLeft + 10
$cardTop = 355.0
$cardWidth = $panelWidth - 52
Draw-RoundedRect $graphics $cardLeft $cardTop $cardWidth 383 7 '#123F44' '#263C40'
Draw-RoundedRect $graphics ($cardLeft + 8) 364 235 40 6 '#07575F'
Draw-Text $graphics '60 secondes pour commencer v6 final' ($cardLeft + 17) 372 13 '#08D4E0'
$graphics.FillRectangle((New-Object System.Drawing.SolidBrush((Color '#080809'))), ($cardLeft + 8), 412, 47, 84)
Draw-Text $graphics '1 version(s) · 0 remarque(s) ouverte(s)' ($cardLeft + 8) 504 11 '#D9D9DC'
$graphics.DrawLine($separator, ($cardLeft + 8), 534, ($cardLeft + $cardWidth - 8), 534)
Draw-RoundedRect $graphics ($cardLeft + 8) 546 137 27 6 '#075F68'
Draw-Text $graphics 'Version 1 · Présentée' ($cardLeft + 16) 553 12 '#10D4E0'
Draw-Text $graphics '00:39.900 · 1080 × 1920 · agent' ($cardLeft + 8) 585 11 '#D9D9DC'
Draw-Text $graphics 'Présentée le 2026-11-01T17:39:52+01:00' ($cardLeft + 8) 608 11 '#D9D9DC'
Draw-Button $graphics ($cardLeft + 8) 631 55 27 'Ouvrir'
Draw-Button $graphics ($cardLeft + 8) 668 150 27 'Enregistrer une copie…'
Draw-Button $graphics ($cardLeft + 8) 705 138 27 'Voir les informations'

$separator.Dispose()
$graphics.Dispose()
$bitmap.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
Write-Output $outputPath
