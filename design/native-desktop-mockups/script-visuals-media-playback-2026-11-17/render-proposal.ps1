$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$folder = Split-Path -Parent $MyInvocation.MyCommand.Path
$sourcePath = Join-Path $folder 'baseline/live-visuals-1280x820.png'
$outputPath = Join-Path $folder 'proposal/script-visuals-media-playback-1280x820.png'
$bitmap = [System.Drawing.Bitmap]::new($sourcePath)
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit

$script:fontRegular = [System.Drawing.Font]::new('Segoe UI', 10, [System.Drawing.FontStyle]::Regular)
$script:fontSmall = [System.Drawing.Font]::new('Segoe UI', 8.5, [System.Drawing.FontStyle]::Regular)
$script:fontStrong = [System.Drawing.Font]::new('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
$script:fontTitle = [System.Drawing.Font]::new('Segoe UI', 13, [System.Drawing.FontStyle]::Bold)
$script:fontTiny = [System.Drawing.Font]::new('Segoe UI', 7, [System.Drawing.FontStyle]::Regular)
$script:colorText = [System.Drawing.Color]::FromArgb(232, 234, 237)
$script:colorMuted = [System.Drawing.Color]::FromArgb(155, 161, 171)
$script:colorPanel = [System.Drawing.Color]::FromArgb(31, 33, 39)
$script:colorCard = [System.Drawing.Color]::FromArgb(39, 43, 51)
$script:colorLine = [System.Drawing.Color]::FromArgb(64, 73, 88)
$script:colorAccent = [System.Drawing.Color]::FromArgb(37, 203, 213)
$script:colorGreen = [System.Drawing.Color]::FromArgb(67, 186, 149)

function Fill-Rect([int]$x, [int]$y, [int]$w, [int]$h, [System.Drawing.Color]$color) {
    $brush = [System.Drawing.SolidBrush]::new($color)
    $graphics.FillRectangle($brush, $x, $y, $w, $h)
    $brush.Dispose()
}

function Stroke-Rect([int]$x, [int]$y, [int]$w, [int]$h, [System.Drawing.Color]$color, [float]$width = 1) {
    $pen = [System.Drawing.Pen]::new($color, $width)
    $graphics.DrawRectangle($pen, $x, $y, $w, $h)
    $pen.Dispose()
}

function Draw-Text([string]$text, [float]$x, [float]$y, [System.Drawing.Font]$font, [System.Drawing.Color]$color) {
    $brush = [System.Drawing.SolidBrush]::new($color)
    $graphics.DrawString($text, $font, $brush, $x, $y)
    $brush.Dispose()
}

function Fill-RoundRect([int]$x, [int]$y, [int]$w, [int]$h, [int]$radius, [System.Drawing.Color]$color) {
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $diameter = $radius * 2
    $path.AddArc($x, $y, $diameter, $diameter, 180, 90)
    $path.AddArc($x + $w - $diameter, $y, $diameter, $diameter, 270, 90)
    $path.AddArc($x + $w - $diameter, $y + $h - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($x, $y + $h - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    $brush = [System.Drawing.SolidBrush]::new($color)
    $graphics.FillPath($brush, $path)
    $brush.Dispose()
    $path.Dispose()
}

function Stroke-RoundRect([int]$x, [int]$y, [int]$w, [int]$h, [int]$radius, [System.Drawing.Color]$color, [float]$width = 1) {
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $diameter = $radius * 2
    $path.AddArc($x, $y, $diameter, $diameter, 180, 90)
    $path.AddArc($x + $w - $diameter, $y, $diameter, $diameter, 270, 90)
    $path.AddArc($x + $w - $diameter, $y + $h - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($x, $y + $h - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    $pen = [System.Drawing.Pen]::new($color, $width)
    $graphics.DrawPath($pen, $path)
    $pen.Dispose()
    $path.Dispose()
}

function Draw-Callout([int]$n, [int]$cx, [int]$cy) {
    $brush = [System.Drawing.SolidBrush]::new($script:colorAccent)
    $graphics.FillEllipse($brush, $cx - 12, $cy - 12, 24, 24)
    $brush.Dispose()
    $format = [System.Drawing.StringFormat]::new()
    $format.Alignment = [System.Drawing.StringAlignment]::Center
    $format.LineAlignment = [System.Drawing.StringAlignment]::Center
    $white = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(10, 21, 26))
    $graphics.DrawString([string]$n, $script:fontStrong, $white, [System.Drawing.RectangleF]::new($cx - 12, $cy - 12, 24, 24), $format)
    $white.Dispose()
    $format.Dispose()
}

function Draw-SyntheticThumbnail([int]$x, [int]$y, [int]$w, [int]$h, [int]$variant) {
    $top = if ($variant -eq 1) { [System.Drawing.Color]::FromArgb(63, 92, 119) } else { [System.Drawing.Color]::FromArgb(91, 75, 105) }
    $bottom = if ($variant -eq 1) { [System.Drawing.Color]::FromArgb(205, 154, 103) } else { [System.Drawing.Color]::FromArgb(205, 121, 91) }
    $gradient = [System.Drawing.Drawing2D.LinearGradientBrush]::new([System.Drawing.Rectangle]::new($x, $y, $w, $h), $top, $bottom, 90)
    $graphics.FillRectangle($gradient, $x, $y, $w, $h)
    $gradient.Dispose()
    $sunColor = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(218, 228, 194))
    $graphics.FillEllipse($sunColor, $x + $w - 83, $y + 16, 38, 38)
    $sunColor.Dispose()
    $hill1 = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(62, 88, 89))
    $hill2 = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(38, 61, 64))
    $hill3 = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(25, 43, 49))
    $path1 = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path1.AddPolygon([System.Drawing.Point[]]@(
        [System.Drawing.Point]::new($x, $y + [int]($h * 0.70)),
        [System.Drawing.Point]::new($x + [int]($w * 0.18), $y + [int]($h * 0.28)),
        [System.Drawing.Point]::new($x + [int]($w * 0.36), $y + [int]($h * 0.68)),
        [System.Drawing.Point]::new($x + [int]($w * 0.60), $y + [int]($h * 0.34)),
        [System.Drawing.Point]::new($x + $w, $y + [int]($h * 0.73)),
        [System.Drawing.Point]::new($x + $w, $y + $h),
        [System.Drawing.Point]::new($x, $y + $h)))
    $graphics.FillPath($hill1, $path1)
    $path2 = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $path2.AddPolygon([System.Drawing.Point[]]@(
        [System.Drawing.Point]::new($x, $y + [int]($h * 0.82)),
        [System.Drawing.Point]::new($x + [int]($w * 0.27), $y + [int]($h * 0.56)),
        [System.Drawing.Point]::new($x + [int]($w * 0.49), $y + [int]($h * 0.82)),
        [System.Drawing.Point]::new($x + [int]($w * 0.78), $y + [int]($h * 0.54)),
        [System.Drawing.Point]::new($x + $w, $y + [int]($h * 0.82)),
        [System.Drawing.Point]::new($x + $w, $y + $h),
        [System.Drawing.Point]::new($x, $y + $h)))
    $graphics.FillPath($hill2, $path2)
    Fill-Rect $x ($y + [int]($h * 0.88)) $w ([int]($h * 0.12)) ([System.Drawing.Color]::FromArgb(25, 39, 41))
    $labelBg = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(175, 18, 22, 28))
    $graphics.FillRectangle($labelBg, $x + 5, $y + 5, 155, 17)
    $labelBg.Dispose()
    Draw-Text 'Image synthétique de maquette' ($x + 10) ($y + 6) $script:fontTiny ([System.Drawing.Color]::White)
    $hill1.Dispose(); $hill2.Dispose(); $hill3.Dispose(); $path1.Dispose(); $path2.Dispose()
}

# Preserve the captured native shell and replace only the gallery, inspector, and timeline.
Fill-Rect 8 151 1264 255 $script:colorPanel
Stroke-RoundRect 8 151 1264 255 6 $script:colorLine
Draw-Text 'Galerie visuelle' 19 163 $script:fontTitle $script:colorText
Draw-Text '19 propositions' 145 167 $script:fontSmall $script:colorMuted
Fill-RoundRect 808 160 65 27 5 ([System.Drawing.Color]::FromArgb(23, 67, 75))
Draw-Text 'Tout 19' 823 166 $script:fontSmall $script:colorAccent
Draw-Text 'Agent 19' 889 167 $script:fontSmall $script:colorMuted
Draw-Text 'Mes médias 0' 966 167 $script:fontSmall $script:colorMuted
Fill-RoundRect 1063 160 190 27 5 ([System.Drawing.Color]::FromArgb(28, 31, 37))
Stroke-RoundRect 1063 160 190 27 5 $script:colorLine
Draw-Text 'Rechercher…' 1073 166 $script:fontSmall $script:colorMuted

# Existing upload / URL entry point remains available.
Fill-RoundRect 19 204 218 188 6 ([System.Drawing.Color]::FromArgb(25, 38, 47))
Stroke-RoundRect 19 204 218 188 6 ([System.Drawing.Color]::FromArgb(45, 210, 220))
Draw-Text '＋' 112 223 $script:fontTitle $script:colorAccent
Draw-Text 'Glisser un fichier' 59 258 $script:fontStrong $script:colorText
Draw-Text 'ou coller une URL' 63 281 $script:fontSmall $script:colorMuted
Fill-RoundRect 29 312 198 25 5 ([System.Drawing.Color]::FromArgb(34, 37, 43))
Stroke-RoundRect 29 312 198 25 5 $script:colorLine
Draw-Text 'https://…' 38 317 $script:fontSmall $script:colorMuted
Fill-RoundRect 77 348 104 28 5 ([System.Drawing.Color]::FromArgb(61, 75, 89))
Draw-Text 'Ajouter' 105 354 $script:fontSmall $script:colorText

# Two current gallery cards with clearly synthetic diagnostic thumbnails.
foreach ($card in @(@{ X = 246; Variant = 1; Selected = $true }, @{ X = 751; Variant = 2; Selected = $false })) {
    $x = [int]$card.X
    $border = if ($card.Selected) { $script:colorAccent } else { $script:colorLine }
    Fill-RoundRect $x 204 497 188 6 $script:colorCard
    Stroke-RoundRect $x 204 497 188 6 $border $(if ($card.Selected) { 2 } else { 1 })
    Draw-SyntheticThumbnail ($x + 6) 210 485 90 ([int]$card.Variant)
    Draw-Text 'Référence · titre de démonstration' ($x + 9) 307 $script:fontStrong $script:colorText
    if ($card.Variant -eq 1) {
        Fill-RoundRect ($x + 8) 331 169 20 4 ([System.Drawing.Color]::FromArgb(26, 65, 54))
        Draw-Text 'Aperçu en cache local' ($x + 16) 333 $script:fontTiny ([System.Drawing.Color]::FromArgb(117, 220, 177))
        Draw-Text 'Wikimedia Commons · licence documentée' ($x + 9) 357 $script:fontTiny $script:colorMuted
    } else {
        Fill-RoundRect ($x + 8) 331 125 20 4 ([System.Drawing.Color]::FromArgb(76, 57, 33))
        Draw-Text 'Média en attente' ($x + 16) 333 $script:fontTiny ([System.Drawing.Color]::FromArgb(239, 190, 102))
        Draw-Text 'Pexels · licence documentée' ($x + 9) 357 $script:fontTiny $script:colorMuted
    }
    Fill-RoundRect ($x + 342) 346 143 30 5 ([System.Drawing.Color]::FromArgb(39, 68, 78))
    Stroke-RoundRect ($x + 342) 346 143 30 5 ([System.Drawing.Color]::FromArgb(56, 116, 130))
    Draw-Text 'Télécharger localement' ($x + 350) 353 $script:fontTiny $script:colorText
}
Draw-Callout 1 719 220
Draw-Callout 2 1215 331

Fill-Rect 8 422 1264 183 $script:colorPanel
Stroke-RoundRect 8 422 1264 183 6 $script:colorLine
Draw-Text 'Inspecteur narratif' 19 435 $script:fontTitle $script:colorText
Draw-Text 'Pourquoi ce visuel' 19 466 $script:fontSmall $script:colorMuted
Draw-Text "C’est le lieu réel décrit dans l’ouverture; la date visible empêche de faire passer cette vue actuelle pour une archive de la scène de 2012." 19 486 $script:fontSmall $script:colorText
Stroke-Rect 19 513 1240 1 ([System.Drawing.Color]::FromArgb(61, 67, 78))
Draw-Text 'Fiche du candidat' 19 527 $script:fontTitle $script:colorText
Draw-Text 'Référence' 174 530 $script:fontSmall $script:colorMuted
Draw-Text 'Agent · Recommandé' 19 551 $script:fontSmall $script:colorAccent
Draw-Text 'Le statut du média et son action de téléchargement restent liés au candidat sélectionné.' 19 573 $script:fontSmall $script:colorMuted

Fill-Rect 8 614 1264 206 ([System.Drawing.Color]::FromArgb(27, 31, 39))
Stroke-RoundRect 8 614 1264 206 6 $script:colorLine
Draw-Text 'Timeline synchronisée' 19 628 $script:fontTitle $script:colorText
Draw-Text 'Composition · Script / Voix + Visuels · sans effet avant transfert' 260 633 $script:fontSmall $script:colorMuted
Draw-Text '03:54.883' 19 671 $script:fontStrong $script:colorAccent
Fill-RoundRect 107 663 74 29 5 ([System.Drawing.Color]::FromArgb(35, 62, 75))
Stroke-RoundRect 107 663 74 29 5 ([System.Drawing.Color]::FromArgb(56, 116, 130))
Draw-Text '▶  Lire' 119 670 $script:fontSmall $script:colorText
Draw-Text 'Espace · lecture / pause' 191 671 $script:fontTiny $script:colorMuted
Draw-Text 'Zoom' 375 671 $script:fontSmall $script:colorMuted
Fill-RoundRect 414 672 94 7 3 ([System.Drawing.Color]::FromArgb(70, 77, 89))
Fill-RoundRect 414 672 47 7 3 $script:colorAccent
Fill-RoundRect 454 663 15 24 4 ([System.Drawing.Color]::FromArgb(226, 228, 231))
Draw-Text '100%' 516 671 $script:fontSmall $script:colorText
Fill-RoundRect 560 663 31 29 5 ([System.Drawing.Color]::FromArgb(55, 61, 71))
Draw-Text '−' 570 668 $script:fontRegular $script:colorText
Fill-RoundRect 599 663 31 29 5 ([System.Drawing.Color]::FromArgb(55, 61, 71))
Draw-Text '+' 609 668 $script:fontRegular $script:colorText
Fill-RoundRect 638 663 77 29 5 ([System.Drawing.Color]::FromArgb(55, 61, 71))
Draw-Text 'Tout voir' 650 671 $script:fontSmall $script:colorText
Draw-Text '00:00.000' 121 702 $script:fontTiny $script:colorMuted
Draw-Text '02:00' 263 702 $script:fontTiny $script:colorMuted
Draw-Text '04:00' 405 702 $script:fontTiny $script:colorMuted
Draw-Text '06:00' 547 702 $script:fontTiny $script:colorMuted
Draw-Text '08:00' 689 702 $script:fontTiny $script:colorMuted
Draw-Text '10:00' 831 702 $script:fontTiny $script:colorMuted
Draw-Text '12:00' 973 702 $script:fontTiny $script:colorMuted
Draw-Text '14:00' 1115 702 $script:fontTiny $script:colorMuted
Draw-Text '15:42.969' 1194 702 $script:fontTiny $script:colorMuted
Draw-Text 'Script / Voix' 20 739 $script:fontSmall $script:colorMuted
Draw-Text 'Visuels' 20 773 $script:fontSmall $script:colorMuted
Fill-Rect 121 724 1138 23 ([System.Drawing.Color]::FromArgb(34, 39, 48))
Fill-Rect 123 731 1134 8 $script:colorGreen
Fill-Rect 121 757 1138 25 ([System.Drawing.Color]::FromArgb(34, 39, 48))
Draw-Text 'Aucun placement visuel' 568 762 $script:fontTiny $script:colorMuted
$playheadX = 405
$playheadPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(249, 196, 69), 2)
$graphics.DrawLine($playheadPen, $playheadX, 697, $playheadX, 786)
$playheadPen.Dispose()
$headBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(249, 196, 69))
$graphics.FillEllipse($headBrush, $playheadX - 5, 695, 10, 10)
$headBrush.Dispose()
Draw-Callout 3 1238 678

$graphics.Dispose()
$bitmap.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()
foreach ($font in @($script:fontRegular, $script:fontSmall, $script:fontStrong, $script:fontTitle, $script:fontTiny)) { $font.Dispose() }
Write-Output "Created $outputPath"
