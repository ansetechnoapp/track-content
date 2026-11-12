$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$source = Join-Path $PSScriptRoot 'baseline-user-capture.png'
if (-not (Test-Path -LiteralPath $source)) { throw "Capture source manquante : $source" }

$script:C = @{
    panel = [System.Drawing.Color]::FromArgb(255, 27, 27, 31)
    raised = [System.Drawing.Color]::FromArgb(255, 36, 36, 42)
    input = [System.Drawing.Color]::FromArgb(255, 22, 22, 26)
    separator = [System.Drawing.Color]::FromArgb(255, 61, 61, 68)
    text = [System.Drawing.Color]::FromArgb(255, 228, 232, 232)
    muted = [System.Drawing.Color]::FromArgb(255, 157, 160, 166)
    disabled = [System.Drawing.Color]::FromArgb(255, 106, 108, 114)
    accent = [System.Drawing.Color]::FromArgb(255, 0, 193, 205)
    dark = [System.Drawing.Color]::FromArgb(255, 7, 38, 41)
}

$script:F = @{
    body = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Regular)
    small = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Regular)
    strong = New-Object System.Drawing.Font('Segoe UI', 10, [System.Drawing.FontStyle]::Bold)
    title = New-Object System.Drawing.Font('Segoe UI', 11.5, [System.Drawing.FontStyle]::Bold)
}

function Draw-Text($g, [string]$value, [float]$x, [float]$y, $font, $color, [float]$width = 0, [float]$height = 0) {
    $brush = New-Object System.Drawing.SolidBrush($color)
    try {
        if ($width -gt 0 -and $height -gt 0) {
            $rect = New-Object System.Drawing.RectangleF($x, $y, $width, $height)
            $format = New-Object System.Drawing.StringFormat
            $format.Trimming = [System.Drawing.StringTrimming]::EllipsisWord
            $g.DrawString($value, $font, $brush, $rect, $format)
            $format.Dispose()
        } else {
            $g.DrawString($value, $font, $brush, $x, $y)
        }
    } finally { $brush.Dispose() }
}

function Draw-Rounded($g, [float]$x, [float]$y, [float]$w, [float]$h, [float]$r, $fill, $stroke) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = [Math]::Max(2, $r * 2)
    $path.AddArc($x, $y, $d, $d, 180, 90)
    $path.AddArc(($x + $w - $d), $y, $d, $d, 270, 90)
    $path.AddArc(($x + $w - $d), ($y + $h - $d), $d, $d, 0, 90)
    $path.AddArc($x, ($y + $h - $d), $d, $d, 90, 90)
    $path.CloseFigure()
    $fillBrush = New-Object System.Drawing.SolidBrush($fill)
    $pen = New-Object System.Drawing.Pen($stroke, 1)
    try {
        $g.FillPath($fillBrush, $path)
        $g.DrawPath($pen, $path)
    } finally { $pen.Dispose(); $fillBrush.Dispose(); $path.Dispose() }
}

function Draw-Button($g, [string]$label, [float]$x, [float]$y, [float]$w, [bool]$enabled = $true, [bool]$primary = $false) {
    $fill = if ($primary) { $script:C.accent } else { $script:C.raised }
    $ink = if (-not $enabled) { $script:C.disabled } elseif ($primary) { $script:C.dark } else { $script:C.text }
    $stroke = if ($primary) { $script:C.accent } else { $script:C.separator }
    Draw-Rounded $g $x $y $w 30 5 $fill $stroke
    $size = $g.MeasureString($label, $script:F.small)
    Draw-Text $g $label ($x + [Math]::Max(8, ($w - $size.Width) / 2)) ($y + 8) $script:F.small $ink
}

function Draw-Field($g, [string]$label, [string]$hint, [float]$x, [float]$y, [float]$w, [float]$h) {
    Draw-Text $g $label $x $y $script:F.strong $script:C.text
    Draw-Rounded $g $x ($y + 21) $w $h 4 $script:C.input $script:C.separator
    Draw-Text $g $hint ($x + 10) ($y + 29) $script:F.small $script:C.muted ($w - 20) ($h - 12)
}

function Draw-Header($g, [float]$x, [float]$y, [bool]$gemini) {
    Draw-Text $g 'Générer une voix' ($x + 16) ($y + 15) $script:F.title $script:C.text
    $selectedFill = [System.Drawing.Color]::FromArgb(255, 12, 58, 63)
    if (-not $gemini) {
        Draw-Rounded $g ($x + 147) ($y + 11) 72 28 5 $selectedFill $selectedFill
        Draw-Text $g 'Edge TTS' ($x + 158) ($y + 18) $script:F.small $script:C.accent
        Draw-Text $g 'Google Gemini' ($x + 245) ($y + 18) $script:F.small $script:C.text
    } else {
        Draw-Text $g 'Edge TTS' ($x + 155) ($y + 18) $script:F.small $script:C.text
        Draw-Rounded $g ($x + 235) ($y + 11) 97 28 5 $selectedFill $selectedFill
        Draw-Text $g 'Google Gemini' ($x + 245) ($y + 18) $script:F.small $script:C.accent
    }
    Draw-Rounded $g ($x + 533) ($y + 11) 30 28 5 $script:C.raised $script:C.raised
    Draw-Text $g '×' ($x + 543) ($y + 14) $script:F.body $script:C.muted
}

function Draw-EdgeWorkflow($g, [float]$x, [float]$y) {
    Draw-Text $g '1  Tester la voix' $x $y $script:F.small $script:C.accent
    Draw-Text $g '›' ($x + 100) $y $script:F.small $script:C.muted
    Draw-Text $g '2  Narration complète' ($x + 118) $y $script:F.small $script:C.muted
    Draw-Text $g '›' ($x + 276) $y $script:F.small $script:C.muted
    Draw-Text $g '3  Timeline' ($x + 294) $y $script:F.small $script:C.muted
}

function Draw-GeminiWorkflow($g, [float]$x, [float]$y) {
    Draw-Text $g '1  Essai' $x $y $script:F.small $script:C.accent
    Draw-Text $g '›' ($x + 58) $y $script:F.small $script:C.muted
    Draw-Text $g '2  Narration' ($x + 76) $y $script:F.small $script:C.muted
    Draw-Text $g '›' ($x + 164) $y $script:F.small $script:C.muted
    Draw-Text $g '3  Timeline' ($x + 182) $y $script:F.small $script:C.muted
}

function Draw-EdgeBody($g, [float]$x, [float]$y, [float]$w) {
    Draw-EdgeWorkflow $g $x $y
    Draw-Text $g 'Texte de narration' $x ($y + 35) $script:F.small $script:C.text
    Draw-Text $g "Saisis le texte complet à lire (max 20 000 caractères). L’extrait d’essai se règle séparément juste en dessous." $x ($y + 55) $script:F.small $script:C.muted ($w - 4) 34
    Draw-Rounded $g $x ($y + 94) $w 88 4 $script:C.input $script:C.separator
    Draw-Text $g 'Texte complet à faire lire…' ($x + 10) ($y + 104) $script:F.small $script:C.muted
    Draw-Text $g '0 / 20 000 caractères · 0 mots' $x ($y + 198) $script:F.small $script:C.muted
    Draw-Rounded $g $x ($y + 230) $w 34 4 $script:C.raised $script:C.separator
    Draw-Text $g '›  Extrait pour tester la voix · 1 500 caractères max' ($x + 10) ($y + 239) $script:F.small $script:C.text
    Draw-Text $g 'Langue et voix' $x ($y + 277) $script:F.body $script:C.text
    Draw-Text $g 'Langue :' $x ($y + 306) $script:F.small $script:C.muted
    Draw-Rounded $g ($x + 54) ($y + 300) 176 29 4 $script:C.raised $script:C.separator
    Draw-Text $g 'Français (France)  ▾' ($x + 63) ($y + 307) $script:F.small $script:C.text
    Draw-Text $g 'Rechercher :' ($x + 253) ($y + 306) $script:F.small $script:C.muted
    Draw-Rounded $g ($x + 322) ($y + 300) ($w - 322) 29 4 $script:C.input $script:C.separator
    Draw-Text $g 'Nom, région, genre...' ($x + 331) ($y + 307) $script:F.small $script:C.muted
    Draw-Text $g 'Voix disponibles · 5 voix en français (15 dans le catalogue)' $x ($y + 354) $script:F.small $script:C.muted
    Draw-Rounded $g $x ($y + 378) $w 130 4 $script:C.input $script:C.separator
    $selectedVoice = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 35, 48, 50))
    try { $g.FillRectangle($selectedVoice, ($x + 2), ($y + 372), ($w - 4), 25) } finally { $selectedVoice.Dispose() }
    $rows = @(
        @('Vivienne · défaut', 'France · Féminine · fr-FR', $script:C.accent),
        @('Rémy', 'France · Masculine · fr-FR', $script:C.text),
        @('Denise', 'France · Féminine · fr-FR', $script:C.text),
        @('Ariane', 'Suisse romande · Féminine · fr-CH', $script:C.text),
        @('Charline', 'Belgique · Féminine · fr-BE', $script:C.text)
    )
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $rowY = $y + 385 + ($i * 25)
        Draw-Text $g '○' ($x + 8) $rowY $script:F.small $(if ($i -eq 0) { $script:C.accent } else { $script:C.muted })
        Draw-Text $g $rows[$i][0] ($x + 32) $rowY $script:F.small $rows[$i][2]
        Draw-Text $g $rows[$i][1] ($x + 205) $rowY $script:F.small $script:C.muted
    }
    Draw-Rounded $g $x ($y + 519) $w 32 4 $script:C.panel $script:C.separator
    Draw-Text $g '›  Réglages vocaux' ($x + 10) ($y + 528) $script:F.small $script:C.muted
}

function Draw-GeminiBody($g, [float]$x, [float]$y, [float]$w) {
    Draw-GeminiWorkflow $g $x $y
    Draw-Text $g 'Texte de narration' $x ($y + 35) $script:F.small $script:C.text
    Draw-Rounded $g $x ($y + 55) $w 90 4 $script:C.input $script:C.separator
    Draw-Text $g 'Texte complet à faire lire…' ($x + 10) ($y + 64) $script:F.small $script:C.muted
    Draw-Text $g '0 caractères · essai limité aux 1 500 premiers caractères' $x ($y + 151) $script:F.small $script:C.muted
    Draw-Text $g 'Voix' $x ($y + 186) $script:F.small $script:C.text
    Draw-Rounded $g ($x + 55) ($y + 179) 136 29 4 $script:C.raised $script:C.separator
    Draw-Text $g 'Kore  ▾' ($x + 66) ($y + 186) $script:F.small $script:C.text
    Draw-Text $g 'Modèle' ($x + 215) ($y + 186) $script:F.small $script:C.text
    Draw-Rounded $g ($x + 268) ($y + 179) 250 29 4 $script:C.raised $script:C.separator
    Draw-Text $g 'Gemini 3.8 Flash TTS  ▾' ($x + 279) ($y + 186) $script:F.small $script:C.text
    Draw-Text $g 'La langue est détectée automatiquement à partir du texte.' $x ($y + 222) $script:F.small $script:C.muted
    Draw-Text $g 'Consigne de style en anglais' $x ($y + 286) $script:F.small $script:C.text
    Draw-Rounded $g $x ($y + 307) $w 42 4 $script:C.input $script:C.separator
    Draw-Text $g 'calm and documentary' ($x + 10) ($y + 316) $script:F.small $script:C.muted
    Draw-Text $g '0 / 500 caractères' $x ($y + 358) $script:F.small $script:C.muted
    Draw-Text $g 'Pas de clé à coller ici : le moteur lit la variable Windows GEMINI_API_KEY.' $x ($y + 384) $script:F.small $script:C.muted ($w - 4) 24
    Draw-Text $g "Utilise un projet AI Studio en offre gratuite. Le texte est envoyé à Google : les entrées et sorties peuvent servir à améliorer ses produits et être examinées par des personnes. Tester ou générer autorise cet envoi. Aucun repère mot à mot n’est fourni." $x ($y + 414) $script:F.small $script:C.muted ($w - 4) 54
}

function Render-Proposal([bool]$gemini) {
    $bitmap = [System.Drawing.Bitmap]::FromFile($source)
    $g = [System.Drawing.Graphics]::FromImage($bitmap)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
    try {
        # Replace the red-marked dual entry with the single launch action.
        $sourcesPanel = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, 37, 37, 37))
        try { $g.FillRectangle($sourcesPanel, 13, 118, 264, 101) } finally { $sourcesPanel.Dispose() }
        Draw-Rounded $g 23 135 200 32 5 $script:C.raised $script:C.accent
        Draw-Text $g '+ Générer une voix' 33 143 $script:F.small $script:C.accent

        # Dim the Studio workspace, leaving the native title/menu strip visible.
        $veil = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(143, 0, 0, 0))
        try { $g.FillRectangle($veil, 0, 82, $bitmap.Width, ($bitmap.Height - 82)) } finally { $veil.Dispose() }

        $modalW = 580.0; $modalX = ($bitmap.Width - $modalW) / 2.0
        $modalH = if ($gemini) { 600.0 } else { 720.0 }
        $modalY = (($bitmap.Height + 40.0) - $modalH) / 2.0
        $shadow = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(128, 0, 0, 0))
        try { $g.FillRectangle($shadow, $modalX + 5, $modalY + 7, $modalW, $modalH) } finally { $shadow.Dispose() }
        Draw-Rounded $g $modalX $modalY $modalW $modalH 8 $script:C.panel $script:C.separator
        Draw-Header $g $modalX $modalY $gemini

        $bodyX = $modalX + 22
        $bodyY = $modalY + 72
        $bodyW = $modalW - 44
        if ($gemini) { Draw-GeminiBody $g $bodyX $bodyY $bodyW } else { Draw-EdgeBody $g $bodyX $bodyY $bodyW }

        $rule = New-Object System.Drawing.Pen($script:C.separator, 1)
        try { $g.DrawLine($rule, ($modalX + 20), ($modalY + $modalH - 56), ($modalX + $modalW - 20), ($modalY + $modalH - 56)) } finally { $rule.Dispose() }
        Draw-Button $g 'Fermer' ($modalX + 20) ($modalY + $modalH - 43) 90 $true $false
        if ($gemini) {
            Draw-Button $g 'Tester la voix' ($modalX + 119) ($modalY + $modalH - 43) 112 $false $false
            Draw-Button $g 'Insérer dans la timeline' ($modalX + 239) ($modalY + $modalH - 43) 180 $false $false
        } else {
            Draw-Button $g 'Tester la voix' ($modalX + $modalW - 380) ($modalY + $modalH - 43) 168 $false $false
            Draw-Button $g 'Insérer dans la timeline' ($modalX + $modalW - 204) ($modalY + $modalH - 43) 180 $false $false
        }
        $name = if ($gemini) { 'proposal-gemini.png' } else { 'proposal-edge.png' }
        $bitmap.Save((Join-Path $PSScriptRoot $name), [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $g.Dispose()
        $bitmap.Dispose()
    }
}

Render-Proposal $false
Render-Proposal $true
foreach ($font in $script:F.Values) { $font.Dispose() }
