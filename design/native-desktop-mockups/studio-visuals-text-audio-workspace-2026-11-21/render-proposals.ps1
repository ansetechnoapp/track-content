$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$folder = Split-Path -Parent $MyInvocation.MyCommand.Path
$baselineFolder = Join-Path $folder 'baseline'
$proposalFolder = Join-Path $folder 'proposal'
New-Item -ItemType Directory -Path $proposalFolder -Force | Out-Null

$script:colorStrip = [System.Drawing.Color]::FromArgb(48, 48, 48)
$script:colorPanel = [System.Drawing.Color]::FromArgb(38, 38, 38)
$script:colorCanvas = [System.Drawing.Color]::FromArgb(41, 41, 41)
$script:colorRaised = [System.Drawing.Color]::FromArgb(59, 59, 59)
$script:colorCard = [System.Drawing.Color]::FromArgb(39, 39, 39)
$script:colorSelected = [System.Drawing.Color]::FromArgb(36, 54, 62)
$script:colorPreview = [System.Drawing.Color]::FromArgb(16, 16, 16)
$script:colorText = [System.Drawing.Color]::FromArgb(224, 229, 229)
$script:colorMuted = [System.Drawing.Color]::FromArgb(156, 156, 156)
$script:colorDisabled = [System.Drawing.Color]::FromArgb(110, 110, 110)
$script:colorAccent = [System.Drawing.Color]::FromArgb(0, 193, 205)
$script:colorBorder = [System.Drawing.Color]::FromArgb(72, 72, 72)

$script:fontTiny = [System.Drawing.Font]::new('Segoe UI', 9, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$script:fontSmall = [System.Drawing.Font]::new('Segoe UI', 10, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$script:fontBody = [System.Drawing.Font]::new('Segoe UI', 12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$script:fontStrong = [System.Drawing.Font]::new('Segoe UI', 12, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$script:fontTitle = [System.Drawing.Font]::new('Segoe UI', 14, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$script:fontIcon = [System.Drawing.Font]::new('Segoe UI Symbol', 17, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$script:fontEmoji = [System.Drawing.Font]::new('Segoe UI Emoji', 21, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)

function New-Graphics([System.Drawing.Bitmap]$bitmap) {
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    return $g
}

function Fill-Rect([System.Drawing.Graphics]$g, [int]$x, [int]$y, [int]$w, [int]$h, [System.Drawing.Color]$color) {
    $brush = [System.Drawing.SolidBrush]::new($color)
    $g.FillRectangle($brush, $x, $y, $w, $h)
    $brush.Dispose()
}

function Stroke-Rect([System.Drawing.Graphics]$g, [int]$x, [int]$y, [int]$w, [int]$h, [System.Drawing.Color]$color, [float]$width = 1) {
    $pen = [System.Drawing.Pen]::new($color, $width)
    $g.DrawRectangle($pen, $x, $y, $w, $h)
    $pen.Dispose()
}

function Draw-Line([System.Drawing.Graphics]$g, [int]$x1, [int]$y1, [int]$x2, [int]$y2, [System.Drawing.Color]$color, [float]$width = 1) {
    $pen = [System.Drawing.Pen]::new($color, $width)
    $g.DrawLine($pen, $x1, $y1, $x2, $y2)
    $pen.Dispose()
}

function Draw-Text([System.Drawing.Graphics]$g, [string]$text, [float]$x, [float]$y, [System.Drawing.Font]$font, [System.Drawing.Color]$color) {
    $brush = [System.Drawing.SolidBrush]::new($color)
    $g.DrawString($text, $font, $brush, $x, $y)
    $brush.Dispose()
}

function Draw-TextBox([System.Drawing.Graphics]$g, [string]$text, [float]$x, [float]$y, [float]$w, [float]$h, [System.Drawing.Font]$font, [System.Drawing.Color]$color, [bool]$center = $false) {
    $brush = [System.Drawing.SolidBrush]::new($color)
    $format = [System.Drawing.StringFormat]::new()
    $format.Trimming = [System.Drawing.StringTrimming]::EllipsisWord
    $format.Alignment = if ($center) { [System.Drawing.StringAlignment]::Center } else { [System.Drawing.StringAlignment]::Near }
    $format.LineAlignment = [System.Drawing.StringAlignment]::Center
    $g.DrawString($text, $font, $brush, [System.Drawing.RectangleF]::new($x, $y, $w, $h), $format)
    $format.Dispose()
    $brush.Dispose()
}

function Fill-RoundRect([System.Drawing.Graphics]$g, [int]$x, [int]$y, [int]$w, [int]$h, [int]$radius, [System.Drawing.Color]$color) {
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $diameter = $radius * 2
    $path.AddArc($x, $y, $diameter, $diameter, 180, 90)
    $path.AddArc($x + $w - $diameter, $y, $diameter, $diameter, 270, 90)
    $path.AddArc($x + $w - $diameter, $y + $h - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($x, $y + $h - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    $brush = [System.Drawing.SolidBrush]::new($color)
    $g.FillPath($brush, $path)
    $brush.Dispose()
    $path.Dispose()
}

function Draw-Button([System.Drawing.Graphics]$g, [string]$text, [int]$x, [int]$y, [int]$w, [int]$h, [bool]$selected = $false) {
    $fill = if ($selected) { [System.Drawing.Color]::FromArgb(36, 58, 62) } else { $script:colorRaised }
    Fill-RoundRect $g $x $y $w $h 5 $fill
    Stroke-Rect $g $x $y $w $h $script:colorBorder
    Draw-TextBox $g $text ($x + 4) ($y + 1) ($w - 8) ($h - 2) $script:fontSmall $script:colorText $true
}

function Copy-Region([System.Drawing.Graphics]$g, [System.Drawing.Bitmap]$source, [int]$x, [int]$y, [int]$w, [int]$h, [int]$destX, [int]$destY) {
    $g.DrawImage($source, [System.Drawing.Rectangle]::new($destX, $destY, $w, $h), [System.Drawing.Rectangle]::new($x, $y, $w, $h), [System.Drawing.GraphicsUnit]::Pixel)
}

function Assert-Viewport([System.Drawing.Bitmap]$bitmap, [string]$name) {
    if ($bitmap.Width -ne 1280 -or $bitmap.Height -ne 820) {
        throw "$name must be 1280 × 820 pixels; found $($bitmap.Width) × $($bitmap.Height)."
    }
}

$visuals = [System.Drawing.Bitmap]::new((Join-Path $baselineFolder 'live-visuals-1280x820.png'))
$textAudio = [System.Drawing.Bitmap]::new((Join-Path $baselineFolder 'live-text-audio-1280x820.png'))
Assert-Viewport $visuals 'Visuels baseline'
Assert-Viewport $textAudio 'Texte & audio baseline'

# Visuels: keep the real shell and bottom timeline, remove the old title/save strip,
# then compose the remaining gallery beside a locally fixed 380 px inspector.
$visualMockup = [System.Drawing.Bitmap]::new(1280, 820)
$vg = New-Graphics $visualMockup
Fill-Rect $vg 0 0 1280 820 $script:colorPanel
Copy-Region $vg $visuals 0 0 1280 38 0 0
Copy-Region $vg $visuals 0 91 1280 28 0 38
Copy-Region $vg $visuals 0 530 1280 290 0 530

# Section tabs are the existing selectors and count, now directly below the shell.
Fill-Rect $vg 0 66 1280 464 $script:colorPanel
Draw-Line $vg 0 65 1280 65 $script:colorBorder

# Gallery panel: the 380 px inspector stays at the right edge; the remaining width
# fits three cards after the 14 px scrollbar and two 10 px column gaps are reserved.
Fill-RoundRect $vg 7 67 885 461 6 $script:colorPanel
Stroke-Rect $vg 7 67 885 461 $script:colorBorder
Draw-Text $vg 'Galerie visuelle' 11 75 $script:fontTitle $script:colorText
Draw-Text $vg '25 propositions' 119 79 $script:fontTiny $script:colorMuted
Draw-Button $vg 'Tout 25' 320 72 66 26 $true
Draw-Text $vg 'Agent 19' 400 79 $script:fontSmall $script:colorText
Draw-Text $vg 'Mes médias 6' 480 79 $script:fontSmall $script:colorText
Fill-RoundRect $vg 584 73 188 23 4 ([System.Drawing.Color]::FromArgb(30, 30, 30))
Stroke-Rect $vg 584 73 188 23 $script:colorBorder
Draw-Text $vg 'Rechercher…' 592 77 $script:fontSmall $script:colorMuted

# The import tile and each candidate occupy one aligned grid cell.
$tileX = 11; $tileY = 112; $cardW = 277; $tileH = 182
Fill-RoundRect $vg $tileX $tileY $cardW $tileH 6 $script:colorCard
Stroke-Rect $vg $tileX $tileY $cardW $tileH $script:colorAccent
Draw-TextBox $vg '▣' ($tileX + 118) ($tileY + 9) 44 24 $script:fontTitle $script:colorAccent $true
Draw-TextBox $vg 'Glisser un fichier' ($tileX + 10) ($tileY + 34) ($cardW - 20) 18 $script:fontBody $script:colorText $true
Draw-TextBox $vg 'ou coller une URL' ($tileX + 10) ($tileY + 52) ($cardW - 20) 16 $script:fontSmall $script:colorMuted $true
Fill-RoundRect $vg ($tileX + 10) ($tileY + 75) ($cardW - 20) 22 4 ([System.Drawing.Color]::FromArgb(30, 30, 30))
Stroke-Rect $vg ($tileX + 10) ($tileY + 75) ($cardW - 20) 22 $script:colorBorder
Draw-Text $vg 'https://…' ($tileX + 16) ($tileY + 78) $script:fontSmall $script:colorMuted
Draw-Button $vg 'Ajouter la référence' ($tileX + 82) ($tileY + 102) 116 24
Draw-TextBox $vg 'JPG · PNG · WebP · MP4 · SVG en référence' ($tileX + 8) ($tileY + 132) ($cardW - 16) 14 $script:fontTiny $script:colorMuted $true
Draw-TextBox $vg 'Wikimedia, Pexels et Pixabay : aperçu local; le média complet reste séparé.' ($tileX + 8) ($tileY + 147) ($cardW - 16) 30 $script:fontTiny $script:colorMuted $true

$cardX = 298; $cardY = 112; $cardH = 278
Fill-RoundRect $vg $cardX $cardY $cardW $cardH 6 $script:colorSelected
Stroke-Rect $vg $cardX $cardY $cardW $cardH $script:colorAccent 2
Fill-RoundRect $vg ($cardX + 5) ($cardY + 5) ($cardW - 10) 153 6 ([System.Drawing.Color]::FromArgb(24, 43, 51))
Stroke-Rect $vg ($cardX + 5) ($cardY + 5) ($cardW - 10) 153 $script:colorAccent
Draw-TextBox $vg '💡' ($cardX + 105) ($cardY + 45) 70 38 $script:fontEmoji $script:colorText $true
Draw-TextBox $vg 'Idée visuelle / Schéma' ($cardX + 8) ($cardY + 105) ($cardW - 16) 22 $script:fontSmall $script:colorAccent $true
Draw-TextBox $vg 'Parking du Martinet — photo actuelle (2026)' ($cardX + 8) ($cardY + 163) ($cardW - 16) 34 $script:fontSmall $script:colorText
Draw-Text $vg 'Agent · Recommandé' ($cardX + 8) ($cardY + 198) $script:fontTiny $script:colorAccent
Draw-Text $vg 'Wikimedia Commons · Durée inconnue' ($cardX + 8) ($cardY + 214) $script:fontTiny $script:colorMuted
Draw-Text $vg 'Vignette indisponible' ($cardX + 8) ($cardY + 231) $script:fontTiny $script:colorMuted
Draw-Button $vg "Réessayer l’aperçu" ($cardX + 8) ($cardY + 250) ($cardW - 16) 22

$alternateX = 585
Fill-RoundRect $vg $alternateX $cardY $cardW $cardH 6 $script:colorCard
Stroke-Rect $vg $alternateX $cardY $cardW $cardH $script:colorBorder
Fill-RoundRect $vg ($alternateX + 5) ($cardY + 5) ($cardW - 10) 153 6 ([System.Drawing.Color]::FromArgb(26, 31, 39))
Draw-Line $vg ($alternateX + 44) ($cardY + 121) ($alternateX + 136) ($cardY + 35) $script:colorAccent 2
Draw-Line $vg ($alternateX + 136) ($cardY + 35) ($alternateX + 228) ($cardY + 121) $script:colorAccent 2
Draw-TextBox $vg 'Aperçu disponible' ($alternateX + 8) ($cardY + 61) ($cardW - 16) 24 $script:fontSmall $script:colorText $true
Draw-TextBox $vg 'Entrée du parking' ($alternateX + 8) ($cardY + 163) ($cardW - 16) 22 $script:fontSmall $script:colorText
Draw-Text $vg 'Agent · Alternative' ($alternateX + 8) ($cardY + 198) $script:fontTiny $script:colorAccent
Draw-Text $vg 'Média local · 12,4 s' ($alternateX + 8) ($cardY + 214) $script:fontTiny $script:colorMuted
Draw-Text $vg 'Aperçu en cache local' ($alternateX + 8) ($cardY + 231) $script:fontTiny $script:colorMuted
Draw-Button $vg 'Placer sur la timeline' ($alternateX + 8) ($cardY + 250) ($cardW - 16) 22

# A scrollbar is visible because the live gallery contains 25 proposals.
Fill-RoundRect $vg 879 116 5 395 2 ([System.Drawing.Color]::FromArgb(49, 49, 49))
Fill-RoundRect $vg 879 116 5 92 2 ([System.Drawing.Color]::FromArgb(111, 111, 111))

# Right inspector: the preview and details remain inside the viewport at 380 px.
Draw-Line $vg 896 70 896 527 $script:colorBorder
Fill-Rect $vg 900 67 380 461 $script:colorPanel
Draw-Text $vg "Aperçu du média" 912 75 $script:fontStrong $script:colorText
Draw-Line $vg 910 96 1270 96 $script:colorAccent 2
Fill-RoundRect $vg 910 104 360 203 4 $script:colorPreview
Stroke-Rect $vg 910 104 360 203 $script:colorBorder
Draw-Text $vg "00:00.000 / 15:42.969" 912 312 $script:fontSmall $script:colorAccent
Draw-Button $vg '▶' 1192 310 30 26
Draw-Button $vg '■' 1227 310 30 26
Draw-Line $vg 910 344 1270 344 $script:colorBorder
Draw-Text $vg "Détails du média" 912 353 $script:fontTitle $script:colorText
Draw-TextBox $vg "Parking du Martinet — photo actuelle (2026)" 912 380 350 35 $script:fontStrong $script:colorText
Draw-Text $vg "Agent · Recommandé" 912 418 $script:fontSmall $script:colorAccent
Draw-Text $vg "Source · Wikimedia Commons" 912 440 $script:fontSmall $script:colorMuted
Draw-Button $vg "Placer sur la timeline" 912 483 184 27 $true

$visualPath = Join-Path $proposalFolder 'visuals-fixed-preview-1280x820.png'
$visualMockup.Save($visualPath, [System.Drawing.Imaging.ImageFormat]::Png)
$vg.Dispose(); $visualMockup.Dispose()

# Texte & audio: remove the 29 px history strip, retain the current three-panel
# composition and timeline, and move the same undo/redo actions into its toolbar.
$textMockup = [System.Drawing.Bitmap]::new(1280, 820)
$tg = New-Graphics $textMockup
Fill-Rect $tg 0 0 1280 820 $script:colorPanel
Copy-Region $tg $textAudio 0 0 1280 38 0 0
Copy-Region $tg $textAudio 0 67 1280 428 0 38
Copy-Region $tg $textAudio 0 495 1280 325 0 495

# The freed height becomes quiet padding inside the existing panels; no content is squashed.
Fill-Rect $tg 0 466 1280 21 $script:colorPanel
Draw-Line $tg 0 486 1280 486 $script:colorBorder
Draw-Line $tg 435 38 435 486 $script:colorBorder
Draw-Line $tg 881 38 881 486 $script:colorBorder

# Undo/redo are disabled in the captured state; tooltips keep their existing meaning.
Fill-Rect $tg 63 496 153 32 $script:colorStrip
Draw-Button $tg '↶' 66 499 28 25 $false
Draw-TextBox $tg '↶' 66 499 28 25 $script:fontIcon $script:colorDisabled $true
Draw-Button $tg '↷' 97 499 28 25 $false
Draw-TextBox $tg '↷' 97 499 28 25 $script:fontIcon $script:colorDisabled $true
Draw-Line $tg 131 501 131 523 $script:colorBorder
Draw-Button $tg "+ Passage" 138 499 82 25

$textPath = Join-Path $proposalFolder 'text-audio-timeline-history-1280x820.png'
$textMockup.Save($textPath, [System.Drawing.Imaging.ImageFormat]::Png)
$tg.Dispose(); $textMockup.Dispose()

$visuals.Dispose(); $textAudio.Dispose()
Write-Output "Created $visualPath"
Write-Output "Created $textPath"
