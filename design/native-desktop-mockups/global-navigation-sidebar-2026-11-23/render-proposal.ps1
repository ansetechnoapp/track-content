param(
    [Parameter(Mandatory = $true)] [string] $InputPath,
    [Parameter(Mandatory = $true)] [string] $OutputPath
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

if (-not (Test-Path -LiteralPath $InputPath -PathType Leaf)) {
    throw "Capture de référence introuvable : $InputPath"
}
if (Test-Path -LiteralPath $OutputPath) {
    throw "La maquette existe déjà; choisir une nouvelle destination : $OutputPath"
}

$source = [System.Drawing.Bitmap]::FromFile($InputPath)
$canvas = $null
$graphics = $null
$font = $null
$brushes = [System.Collections.Generic.List[System.IDisposable]]::new()
$pens = [System.Collections.Generic.List[System.IDisposable]]::new()
$paths = [System.Collections.Generic.List[System.IDisposable]]::new()

function New-SolidBrush([int] $r, [int] $g, [int] $b) {
    $brush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, $r, $g, $b))
    $brushes.Add($brush)
    return $brush
}

function New-Stroke([int] $r, [int] $g, [int] $b, [single] $width) {
    $pen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(255, $r, $g, $b), $width)
    $pen.StartCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.EndCap = [System.Drawing.Drawing2D.LineCap]::Round
    $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
    $pens.Add($pen)
    return $pen
}

function Fill-RoundedRectangle($Graphics, $Brush, [single] $X, [single] $Y, [single] $Width, [single] $Height, [single] $Radius) {
    $diameter = $Radius * 2
    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $paths.Add($path)
    $path.AddArc($X, $Y, $diameter, $diameter, 180, 90)
    $path.AddArc($X + $Width - $diameter, $Y, $diameter, $diameter, 270, 90)
    $path.AddArc($X + $Width - $diameter, $Y + $Height - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($X, $Y + $Height - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()
    $Graphics.FillPath($Brush, $path)
}

function Draw-NavIcon($Graphics, [string] $Name, [single] $X, [single] $Y, $Pen) {
    switch ($Name) {
        'Home' {
            $Graphics.DrawLine($Pen, $X + 1, $Y + 7, $X + 7.5, $Y + 1.5)
            $Graphics.DrawLine($Pen, $X + 7.5, $Y + 1.5, $X + 14, $Y + 7)
            $Graphics.DrawLine($Pen, $X + 3.4, $Y + 6, $X + 3.4, $Y + 14)
            $Graphics.DrawLine($Pen, $X + 3.4, $Y + 14, $X + 11.6, $Y + 14)
            $Graphics.DrawLine($Pen, $X + 11.6, $Y + 14, $X + 11.6, $Y + 6)
            $Graphics.DrawLine($Pen, $X + 6.2, $Y + 14, $X + 6.2, $Y + 9)
            $Graphics.DrawLine($Pen, $X + 6.2, $Y + 9, $X + 8.8, $Y + 9)
            $Graphics.DrawLine($Pen, $X + 8.8, $Y + 9, $X + 8.8, $Y + 14)
        }
        'Production' {
            $Graphics.DrawRectangle($Pen, $X + 1.5, $Y + 5.5, 12, 8)
            $Graphics.DrawLine($Pen, $X + 1.5, $Y + 5.5, $X + 3.5, $Y + 2)
            $Graphics.DrawLine($Pen, $X + 3.5, $Y + 2, $X + 6.5, $Y + 5.5)
            $Graphics.DrawLine($Pen, $X + 6.5, $Y + 5.5, $X + 9, $Y + 2)
            $Graphics.DrawLine($Pen, $X + 9, $Y + 2, $X + 12.5, $Y + 5.5)
            $Graphics.DrawLine($Pen, $X + 4, $Y + 7.5, $X + 4, $Y + 12)
            $Graphics.DrawLine($Pen, $X + 8, $Y + 7.5, $X + 8, $Y + 12)
            $Graphics.DrawLine($Pen, $X + 12, $Y + 7.5, $X + 12, $Y + 12)
        }
        'Settings' {
            $Graphics.DrawEllipse($Pen, $X + 3, $Y + 3, 9, 9)
            $Graphics.DrawEllipse($Pen, $X + 5.6, $Y + 5.6, 3.8, 3.8)
            foreach ($angle in @(0, 45, 90, 135)) {
                $radians = $angle * [Math]::PI / 180
                $dx = [Math]::Cos($radians)
                $dy = [Math]::Sin($radians)
                $Graphics.DrawLine($Pen, [single]($X + 7.5 - $dx * 6.4), [single]($Y + 7.5 - $dy * 6.4), [single]($X + 7.5 + $dx * 6.4), [single]($Y + 7.5 + $dy * 6.4))
            }
        }
    }
}

try {
    if ($source.Width -lt 900 -or $source.Height -lt 600) {
        throw "Dimensions de capture inattendues : $($source.Width) × $($source.Height)."
    }

    $canvas = [System.Drawing.Bitmap]::new($source.Width, $source.Height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [System.Drawing.Graphics]::FromImage($canvas)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
    $graphics.DrawImageUnscaled($source, 0, 0)

    $sidebarWidth = 270
    $railWidth = 76
    $contentTop = 70
    $sourceContentX = $sidebarWidth + $railWidth
    $destinationWidth = $source.Width - $sidebarWidth
    $sourceWidth = $source.Width - $sourceContentX
    $contentHeight = $source.Height - $contentTop
    $graphics.DrawImage(
        $source,
        [System.Drawing.Rectangle]::new($sidebarWidth, $contentTop, $destinationWidth, $contentHeight),
        [System.Drawing.Rectangle]::new($sourceContentX, $contentTop, $sourceWidth, $contentHeight),
        [System.Drawing.GraphicsUnit]::Pixel
    )

    $panelBackground = $source.GetPixel(5, 160)
    $panelBrush = New-SolidBrush $panelBackground.R $panelBackground.G $panelBackground.B
    $sidebarSourceY = 156
    $sidebarShift = 114
    $graphics.FillRectangle($panelBrush, 0, $sidebarSourceY, $sidebarWidth, $source.Height - $sidebarSourceY)
    $sidebarSourceHeight = $source.Height - $sidebarSourceY
    $graphics.DrawImage(
        $source,
        [System.Drawing.Rectangle]::new(0, $sidebarSourceY + $sidebarShift, $sidebarWidth, $sidebarSourceHeight),
        [System.Drawing.Rectangle]::new(0, $sidebarSourceY, $sidebarWidth, $sidebarSourceHeight),
        [System.Drawing.GraphicsUnit]::Pixel
    )

    $activeFill = New-SolidBrush 20 57 61
    $activeStroke = New-Stroke 8 110 119 1
    $accentBrush = New-SolidBrush 0 193 205
    $accentPen = New-Stroke 0 193 205 1.6
    $primaryPen = New-Stroke 240 240 245 1.6
    $secondaryPen = New-Stroke 160 169 178 1.6
    $primaryBrush = New-SolidBrush 240 240 245
    $secondaryBrush = New-SolidBrush 160 169 178
    $separatorPen = New-Stroke 54 60 67 1
    $font = [System.Drawing.Font]::new('Segoe UI', 12.0, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)

    $rows = @(
        @{ Name = 'Home'; Label = 'Accueil agents'; Y = 159; Active = $true },
        @{ Name = 'Production'; Label = 'Nouvelle production'; Y = 196; Active = $false },
        @{ Name = 'Settings'; Label = 'Paramètres'; Y = 233; Active = $false }
    )
    foreach ($row in $rows) {
        $x = 11
        $y = [single]$row.Y
        $width = 249
        $height = 31
        if ($row.Active) {
            Fill-RoundedRectangle $graphics $activeFill $x $y $width $height 6
            $graphics.DrawPath($activeStroke, $paths[$paths.Count - 1])
            Fill-RoundedRectangle $graphics $accentBrush $x $y 3 $height 2
            $graphics.FillEllipse($accentBrush, 248, $y + 13, 6, 6)
        }
        $iconPen = if ($row.Active) { $accentPen } else { $secondaryPen }
        Draw-NavIcon $graphics $row.Name 22 ([single]($y + 8)) $iconPen
        $textBrush = if ($row.Active) { $primaryBrush } else { $secondaryBrush }
        $graphics.DrawString($row.Label, $font, $textBrush, 48, $y + 8)
    }

    $graphics.DrawLine($separatorPen, 11, 272, 260, 272)
    $canvas.Save($OutputPath, [System.Drawing.Imaging.ImageFormat]::Png)
    Write-Output "Maquette enregistrée : $OutputPath ($($canvas.Width) × $($canvas.Height))"
}
finally {
    if ($font) { $font.Dispose() }
    if ($graphics) { $graphics.Dispose() }
    if ($canvas) { $canvas.Dispose() }
    if ($source) { $source.Dispose() }
    foreach ($path in $paths) { $path.Dispose() }
    foreach ($pen in $pens) { $pen.Dispose() }
    foreach ($brush in $brushes) { $brush.Dispose() }
}
