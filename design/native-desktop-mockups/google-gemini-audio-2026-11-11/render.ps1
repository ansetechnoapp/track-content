param(
    [switch]$CompactOnly
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

$folder = $PSScriptRoot
$states = Join-Path $folder 'states'
New-Item -ItemType Directory -Force -Path $states | Out-Null

$wideBaseline = Join-Path $folder 'baseline\editing-studio-audio.png'
$compactBaseline = Join-Path $folder 'baseline\editing-studio-audio-compact-preview.png'
if (-not (Test-Path -LiteralPath $wideBaseline)) { throw "Capture large manquante : $wideBaseline" }

$script:FontBody = New-Object System.Drawing.Font('Segoe UI', 10.5, [System.Drawing.FontStyle]::Regular)
$script:FontSmall = New-Object System.Drawing.Font('Segoe UI', 9, [System.Drawing.FontStyle]::Regular)
$script:FontStrong = New-Object System.Drawing.Font('Segoe UI', 10.5, [System.Drawing.FontStyle]::Bold)
$script:FontTitle = New-Object System.Drawing.Font('Segoe UI', 14, [System.Drawing.FontStyle]::Bold)
$script:FontStep = New-Object System.Drawing.Font('Segoe UI', 8.5, [System.Drawing.FontStyle]::Regular)

$script:C = @{
    panel = [System.Drawing.Color]::FromArgb(255, 27, 27, 31)
    panelRaised = [System.Drawing.Color]::FromArgb(255, 36, 36, 42)
    input = [System.Drawing.Color]::FromArgb(255, 22, 22, 26)
    separator = [System.Drawing.Color]::FromArgb(255, 44, 44, 52)
    text = [System.Drawing.Color]::FromArgb(255, 228, 232, 232)
    muted = [System.Drawing.Color]::FromArgb(255, 150, 150, 158)
    disabled = [System.Drawing.Color]::FromArgb(255, 100, 100, 108)
    accent = [System.Drawing.Color]::FromArgb(255, 0, 193, 205)
    onAccent = [System.Drawing.Color]::FromArgb(255, 6, 40, 43)
    warning = [System.Drawing.Color]::FromArgb(255, 208, 169, 100)
    error = [System.Drawing.Color]::FromArgb(255, 237, 145, 122)
    success = [System.Drawing.Color]::FromArgb(255, 91, 164, 126)
}

function New-Brush([System.Drawing.Color]$Color) {
    return New-Object System.Drawing.SolidBrush($Color)
}

function Draw-Text($g, [string]$Text, [float]$X, [float]$Y, $Font, [System.Drawing.Color]$Color, [float]$Width = 0, [float]$Height = 0) {
    $brush = New-Brush $Color
    try {
        if ($Width -gt 0 -and $Height -gt 0) {
            $rect = New-Object System.Drawing.RectangleF($X, $Y, $Width, $Height)
            $format = New-Object System.Drawing.StringFormat
            $format.Trimming = [System.Drawing.StringTrimming]::EllipsisWord
            $g.DrawString($Text, $Font, $brush, $rect, $format)
            $format.Dispose()
        } else {
            $g.DrawString($Text, $Font, $brush, $X, $Y)
        }
    } finally { $brush.Dispose() }
}

function Draw-Rounded($g, [float]$X, [float]$Y, [float]$W, [float]$H, [float]$Radius, [System.Drawing.Color]$Fill, [System.Drawing.Color]$Stroke) {
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = [Math]::Max(2, $Radius * 2)
    $path.AddArc($X, $Y, $d, $d, 180, 90)
    $path.AddArc($X + $W - $d, $Y, $d, $d, 270, 90)
    $path.AddArc($X + $W - $d, $Y + $H - $d, $d, $d, 0, 90)
    $path.AddArc($X, $Y + $H - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    $fillBrush = New-Brush $Fill
    $pen = New-Object System.Drawing.Pen($Stroke, 1)
    try {
        $g.FillPath($fillBrush, $path)
        $g.DrawPath($pen, $path)
    } finally {
        $pen.Dispose(); $fillBrush.Dispose(); $path.Dispose()
    }
}

function Draw-Button($g, [string]$Label, [float]$X, [float]$Y, [float]$W, [bool]$Primary = $false, [bool]$Enabled = $true) {
    if (-not $Enabled) {
        $fill = $script:C.panelRaised; $stroke = $script:C.separator; $ink = $script:C.disabled
    } elseif ($Primary) {
        $fill = $script:C.accent; $stroke = $script:C.accent; $ink = $script:C.onAccent
    } else {
        $fill = $script:C.panelRaised; $stroke = $script:C.separator; $ink = $script:C.text
    }
    Draw-Rounded $g $X $Y $W 30 5 $fill $stroke
    $size = $g.MeasureString($Label, $script:FontSmall)
    Draw-Text $g $Label ($X + [Math]::Max(8, ($W - $size.Width) / 2)) ($Y + 8) $script:FontSmall $ink
}

function Draw-Checkbox($g, [string]$Label, [float]$X, [float]$Y, [bool]$Checked, [bool]$Enabled = $true, [float]$Width = 500) {
    $stroke = if ($Enabled) { $script:C.muted } else { $script:C.disabled }
    $fill = if ($Checked) { $script:C.accent } else { $script:C.input }
    Draw-Rounded $g $X $Y 15 15 2 $fill $stroke
    if ($Checked) {
        $pen = New-Object System.Drawing.Pen($script:C.onAccent, 1.7)
        try {
            $g.DrawLine($pen, ($X + 3), ($Y + 8), ($X + 6), ($Y + 11))
            $g.DrawLine($pen, ($X + 6), ($Y + 11), ($X + 12), ($Y + 4))
        } finally { $pen.Dispose() }
    }
    $ink = if ($Enabled) { $script:C.text } else { $script:C.muted }
    Draw-Text $g $Label ($X + 23) ($Y - 2) $script:FontSmall $ink $Width 36
}

function Draw-Player($g, [string]$Label, [float]$X, [float]$Y, [float]$W, [string]$Elapsed, [string]$Duration, [bool]$AtEnd) {
    Draw-Rounded $g $X $Y $W 52 5 $script:C.input $script:C.separator
    Draw-Rounded $g ($X + 9) ($Y + 10) 30 30 15 $script:C.panelRaised $script:C.separator
    if ($AtEnd) {
        Draw-Text $g 'Ⅱ' ($X + 19) ($Y + 16) $script:FontSmall $script:C.accent
    } else {
        Draw-Text $g '▶' ($X + 19) ($Y + 16) $script:FontSmall $script:C.accent
    }
    Draw-Text $g $Label ($X + 49) ($Y + 7) $script:FontSmall $script:C.text 180 16
    Draw-Text $g "$Elapsed / $Duration" ($X + 49) ($Y + 27) $script:FontSmall $script:C.muted
    $barX = $X + 210
    $barY = $Y + 24
    $barW = $W - 287
    $track = New-Object System.Drawing.Pen($script:C.separator, 4)
    $active = New-Object System.Drawing.Pen($script:C.accent, 4)
    try {
        $g.DrawLine($track, $barX, $barY, $barX + $barW, $barY)
        $fillW = if ($AtEnd) { $barW } else { [Math]::Max(5, $barW * 0.05) }
        $g.DrawLine($active, $barX, $barY, $barX + $fillW, $barY)
    } finally { $track.Dispose(); $active.Dispose() }
}

function Draw-Progress($g, [float]$X, [float]$Y, [float]$W) {
    $back = New-Object System.Drawing.SolidBrush($script:C.separator)
    $front = New-Object System.Drawing.SolidBrush($script:C.accent)
    try {
        $g.FillRectangle($back, $X, $Y, $W, 4)
        $g.FillRectangle($front, $X, $Y, [Math]::Max(32, $W * 0.28), 4)
    } finally { $back.Dispose(); $front.Dispose() }
}

function Draw-State($g, [string]$State, [int]$CanvasW, [int]$CanvasH, [bool]$Compact) {
    # The overlay belongs to Studio's central workspace; the shared Projects rail stays bright.
    $overlay = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(132, 0, 0, 0))
    try { $g.FillRectangle($overlay, 263, 38, ($CanvasW - 263), ($CanvasH - 38)) } finally { $overlay.Dispose() }

    # Proposed second entry point; Edge's existing action remains visible above it.
    Draw-Rounded $g 286 217 235 29 5 $script:C.panelRaised $script:C.accent
    Draw-Text $g 'Générer avec Google Gemini' 296 224 $script:FontSmall $script:C.accent

    $w = if ($Compact) { 560.0 } else { 580.0 }
    $h = if ($Compact) { 620.0 } else { 690.0 }
    $x = [Math]::Round(((263 + $CanvasW) / 2.0) - ($w / 2.0))
    $top = if ($Compact) { 70.0 } else { 38.0 }
    $y = [Math]::Round((($top + $CanvasH) / 2.0) - ($h / 2.0))
    $shadow = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(110, 0, 0, 0))
    try { $g.FillRectangle($shadow, $x + 5, $y + 7, $w, $h) } finally { $shadow.Dispose() }
    Draw-Rounded $g $x $y $w $h 8 $script:C.panel $script:C.separator

    $pad = 20.0
    Draw-Text $g 'Voix Google Gemini' ($x + $pad) ($y + 16) $script:FontTitle $script:C.text
    Draw-Text $g '×' ($x + $w - 38) ($y + 18) $script:FontTitle $script:C.muted

    $steps = switch ($State) {
        'narration' { @('✓  Essai validé', '2  Narration', '3  Insertion') }
        'inserted'  { @('✓  Essai validé', '✓  Narration validée', '✓  Insérée') }
        default     { @('1  Essai', '2  Narration', '3  Insertion') }
    }
    $stepY = $y + 49
    $stepColors = switch ($State) {
        'narration' { @($script:C.success, $script:C.accent, $script:C.muted) }
        'inserted'  { @($script:C.success, $script:C.success, $script:C.success) }
        default     { @($script:C.accent, $script:C.muted, $script:C.muted) }
    }
    for ($i = 0; $i -lt 3; $i++) {
        $stepX = switch ($i) {
            0 { $x + $pad }
            1 { $x + 195 }
            2 { $x + 350 }
        }
        Draw-Text $g $steps[$i] $stepX $stepY $script:FontStep $stepColors[$i]
    }

    $statusText = switch ($State) {
        'waiting' { 'Génération du test en cours…' }
        'error' { 'Échec du test vocal · aucun résultat reçu' }
        'test' { 'Essai prêt · écoute complète requise avant validation' }
        'narration' { 'Narration complète prête · écoute et validation requises' }
        'inserted' { 'Voix insérée sur la piste Voix à la tête de lecture' }
    }
    $statusColor = switch ($State) {
        'error' { $script:C.error }
        'test' { $script:C.accent }
        'narration' { $script:C.accent }
        'inserted' { $script:C.success }
        default { $script:C.warning }
    }
    Draw-Text $g $statusText ($x + $pad) ($y + 77) $script:FontSmall $statusColor ($w - 2 * $pad) 22

    $bodyTop = $y + 105
    if (-not $Compact) {
        Draw-Text $g 'Texte de narration' ($x + $pad) $bodyTop $script:FontStrong $script:C.text
        Draw-Rounded $g ($x + $pad) ($bodyTop + 21) ($w - 2 * $pad) 58 4 $script:C.input $script:C.separator
        Draw-Text $g 'Dans cette vidéo, une idée simple devient un récit clair et naturel.' ($x + $pad + 10) ($bodyTop + 31) $script:FontSmall $script:C.muted ($w - 2 * $pad - 18) 36
        Draw-Text $g "Extrait d’essai · 68 / 1 500 caractères     Reprendre le début de la narration" ($x + $pad) ($bodyTop + 85) $script:FontSmall $script:C.muted ($w - 2 * $pad) 18

        $voiceY = $bodyTop + 111
        Draw-Text $g 'Voix' ($x + $pad) $voiceY $script:FontSmall $script:C.muted
        Draw-Rounded $g ($x + $pad) ($voiceY + 18) 205 30 4 $script:C.input $script:C.separator
        Draw-Text $g 'Kore  ▾' ($x + $pad + 9) ($voiceY + 25) $script:FontSmall $script:C.text
        Draw-Text $g 'Modèle' ($x + $pad + 225) $voiceY $script:FontSmall $script:C.muted
        Draw-Rounded $g ($x + $pad + 225) ($voiceY + 18) 315 30 4 $script:C.input $script:C.separator
        Draw-Text $g 'Gemini 3.8 Flash TTS · modèle à vérifier' ($x + $pad + 234) ($voiceY + 25) $script:FontSmall $script:C.text

        $styleY = $voiceY + 57
        $styleLabel = "Consigne de style en anglais"
        Draw-Text $g $styleLabel ($x + $pad) $styleY $script:FontSmall $script:C.muted
        Draw-Rounded $g ($x + $pad) ($styleY + 17) ($w - 2 * $pad) 40 4 $script:C.input $script:C.separator
        Draw-Text $g 'calm, clear, warm documentary voice' ($x + $pad + 9) ($styleY + 27) $script:FontSmall $script:C.text

        $disclosureY = $styleY + 65
        Draw-Rounded $g ($x + $pad) $disclosureY ($w - 2 * $pad) 48 5 $script:C.panelRaised $script:C.separator
        Draw-Text $g 'Le texte sera envoyé à Google. Le free tier peut utiliser entrées et sorties pour améliorer ses produits; une revue humaine est possible.' ($x + $pad + 9) ($disclosureY + 6) $script:FontSmall $script:C.muted ($w - 2 * $pad - 18) 36
        Draw-Checkbox $g "J’accepte cet envoi pour cette génération." ($x + $pad + 2) ($disclosureY + 54) ($State -ne 'error') ($State -eq 'waiting') ($w - 2 * $pad - 25)
        $panelY = $disclosureY + 80
    } else {
        Draw-Text $g 'Texte · extrait représentatif conservé' ($x + $pad) $bodyTop $script:FontSmall $script:C.text
        Draw-Rounded $g ($x + $pad) ($bodyTop + 18) ($w - 2 * $pad) 43 4 $script:C.input $script:C.separator
        Draw-Text $g 'Dans cette vidéo, une idée simple devient un récit clair…' ($x + $pad + 9) ($bodyTop + 31) $script:FontSmall $script:C.muted ($w - 2 * $pad - 18) 20
        Draw-Text $g 'Voix Kore   ·   Modèle Gemini 3.8 Flash TTS' ($x + $pad) ($bodyTop + 69) $script:FontSmall $script:C.muted ($w - 2 * $pad) 18
        Draw-Text $g 'Style · calm, clear, warm documentary voice' ($x + $pad) ($bodyTop + 92) $script:FontSmall $script:C.muted ($w - 2 * $pad) 18
        Draw-Rounded $g ($x + $pad) ($bodyTop + 118) ($w - 2 * $pad) 45 5 $script:C.panelRaised $script:C.separator
        Draw-Text $g 'Le texte part vers Google; entrées et sorties peuvent servir à améliorer ses produits.' ($x + $pad + 9) ($bodyTop + 124) $script:FontSmall $script:C.muted ($w - 2 * $pad - 18) 34
        Draw-Checkbox $g 'Envoi accepté pour cette génération.' ($x + $pad + 2) ($bodyTop + 171) ($State -ne 'error') ($State -eq 'waiting') ($w - 2 * $pad - 25)
        $panelY = $bodyTop + 197
    }

    $panelX = $x + $pad
    $panelW = $w - 2 * $pad
    $panelH = 74
    $panelFill = $script:C.input
    $panelStroke = $script:C.separator
    if ($State -eq 'error') { $panelStroke = $script:C.error }
    if ($State -eq 'inserted') { $panelStroke = $script:C.success }
    Draw-Rounded $g $panelX $panelY $panelW $panelH 5 $panelFill $panelStroke

    switch ($State) {
        'waiting' {
            Draw-Text $g "Envoi de l’extrait à Gemini…" ($panelX + 12) ($panelY + 11) $script:FontStrong $script:C.text
            Draw-Text $g 'Aucun audio ne sera inséré pendant ce test.' ($panelX + 12) ($panelY + 34) $script:FontSmall $script:C.muted
            Draw-Progress $g ($panelX + 12) ($panelY + 60) ($panelW - 24)
        }
        'error' {
            Draw-Text $g "Google a refusé la demande ou n’a pas renvoyé de WAV valide." ($panelX + 12) ($panelY + 8) $script:FontStrong $script:C.error ($panelW - 24) 20
            Draw-Text $g "Le texte et les réglages sont conservés. Vérifie l’accès et le quota; ne poursuis pas si une facturation est demandée." ($panelX + 12) ($panelY + 31) $script:FontSmall $script:C.muted ($panelW - 24) 38
        }
        'test' {
            Draw-Player $g 'Essai vocal · prêt à écouter' ($panelX + 10) ($panelY + 10) ($panelW - 20) '00:04' '00:04' $true
        }
        'narration' {
            Draw-Player $g 'Narration complète · WAV reçu' ($panelX + 10) ($panelY + 10) ($panelW - 20) '00:00' '00:18' $false
        }
        'inserted' {
            Draw-Text $g '✓  Import terminé' ($panelX + 12) ($panelY + 11) $script:FontStrong $script:C.success
            Draw-Text $g 'Clip Voix ajouté dans « Diagnostic natif — fixture synthétique » à la tête de lecture.' ($panelX + 12) ($panelY + 35) $script:FontSmall $script:C.text ($panelW - 24) 30
        }
    }

    $footerY = $y + $h - 52
    $linePen = New-Object System.Drawing.Pen($script:C.separator, 1)
    try { $g.DrawLine($linePen, $x + $pad, $footerY - 13, $x + $w - $pad, $footerY - 13) } finally { $linePen.Dispose() }
    Draw-Button $g 'Fermer' ($x + $pad) $footerY 82 $false $true
    switch ($State) {
        'waiting' { Draw-Button $g 'Test en cours…' ($x + $w - $pad - 150) $footerY 150 $true $false }
        'error' { Draw-Button $g 'Réessayer le test' ($x + $w - $pad - 165) $footerY 165 $true $true }
        'test' { Draw-Button $g "Valider l’essai" ($x + $w - $pad - 145) $footerY 145 $true $true }
        'narration' {
            Draw-Button $g 'Insérer dans la timeline' ($x + $w - $pad - 190) $footerY 190 $true $false
            Draw-Text $g 'Écoute complète requise' ($x + $w - $pad - 190) ($footerY - 17) $script:FontStep $script:C.muted 190 14
        }
        'inserted' { Draw-Button $g 'Terminé' ($x + $w - $pad - 100) $footerY 100 $true $true }
    }

    if ($State -eq 'error') {
        Draw-Text $g 'Le précontrôle --dry-run ne vérifie ni la clé, ni le quota, ni la gratuité du compte.' ($x + $pad) ($footerY - 38) $script:FontStep $script:C.muted ($w - 2 * $pad) 20
    }
}

function Render-Image([string]$Source, [string]$Name, [string]$State, [bool]$Compact = $false) {
    $base = [System.Drawing.Bitmap]::FromFile($Source)
    $g = [System.Drawing.Graphics]::FromImage($base)
    try {
        $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
        $g.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        Draw-State $g $State $base.Width $base.Height $Compact
        $path = Join-Path $states $Name
        $base.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $g.Dispose()
        $base.Dispose()
    }
}

if (-not $CompactOnly) {
    Render-Image $wideBaseline '01-attente-essai.png' 'waiting'
    Render-Image $wideBaseline '02-erreur-essai.png' 'error'
    Render-Image $wideBaseline '03-essai-pret.png' 'test'
    Render-Image $wideBaseline '04-narration-prete.png' 'narration'
    Render-Image $wideBaseline '05-insertion-confirmee.png' 'inserted'
}

if (Test-Path -LiteralPath $compactBaseline) {
    Render-Image $compactBaseline '06-narration-prete-compact.png' 'narration' $true
}

$script:FontBody.Dispose()
$script:FontSmall.Dispose()
$script:FontStrong.Dispose()
$script:FontTitle.Dispose()
$script:FontStep.Dispose()
Write-Output "Rendus déterministes écrits dans $states"
