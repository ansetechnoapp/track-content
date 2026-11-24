param(
    [Parameter(Mandatory = $true)][string]$BaselinePath,
    [Parameter(Mandatory = $true)][string]$OutputPath
)

Add-Type -AssemblyName System.Drawing

function Draw-RoundedRectangle {
    param(
        [System.Drawing.Graphics]$Graphics,
        [System.Drawing.RectangleF]$Rect,
        [float]$Radius,
        [System.Drawing.Color]$Fill,
        [System.Drawing.Color]$Stroke
    )

    $path = [System.Drawing.Drawing2D.GraphicsPath]::new()
    $diameter = $Radius * 2
    $path.AddArc($Rect.X, $Rect.Y, $diameter, $diameter, 180, 90)
    $path.AddArc($Rect.Right - $diameter, $Rect.Y, $diameter, $diameter, 270, 90)
    $path.AddArc($Rect.Right - $diameter, $Rect.Bottom - $diameter, $diameter, $diameter, 0, 90)
    $path.AddArc($Rect.X, $Rect.Bottom - $diameter, $diameter, $diameter, 90, 90)
    $path.CloseFigure()

    $brush = [System.Drawing.SolidBrush]::new($Fill)
    $pen = [System.Drawing.Pen]::new($Stroke, 1.0)
    $Graphics.FillPath($brush, $path)
    $Graphics.DrawPath($pen, $path)
    $brush.Dispose()
    $pen.Dispose()
    $path.Dispose()
}

function Draw-NormalizedLines {
    param(
        [System.Drawing.Graphics]$Graphics,
        [float]$X,
        [float]$Y,
        [float]$Size,
        [System.Drawing.Color]$Color,
        [object[]]$Points
    )

    $pen = [System.Drawing.Pen]::new($Color, 1.4)
    $absolute = @(
        foreach ($point in $Points) {
            [System.Drawing.PointF]::new($X + ($Size * [float]$point[0]), $Y + ($Size * [float]$point[1]))
        }
    )
    $Graphics.DrawLines($pen, [System.Drawing.PointF[]]$absolute)
    $pen.Dispose()
}

function Draw-Icon {
    param(
        [System.Drawing.Graphics]$Graphics,
        [string]$Name,
        [float]$X,
        [float]$Y,
        [float]$Size,
        [System.Drawing.Color]$Color
    )

    $center = $Size / 2
    $pen = [System.Drawing.Pen]::new($Color, 1.4)
    switch ($Name) {
        'Home' {
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.12, 0.48), @(0.5, 0.16), @(0.88, 0.48))
            $Graphics.DrawRectangle($pen, $X + ($Size * 0.25), $Y + ($Size * 0.43), $Size * 0.50, $Size * 0.45)
            $Graphics.DrawRectangle($pen, $X + ($Size * 0.43), $Y + ($Size * 0.64), $Size * 0.14, $Size * 0.24)
        }
        'Production' {
            $Graphics.DrawRectangle($pen, $X + ($Size * 0.15), $Y + ($Size * 0.36), $Size * 0.70, $Size * 0.48)
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.15, 0.36), @(0.25, 0.16), @(0.85, 0.16), @(0.75, 0.36))
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.39, 0.16), @(0.29, 0.36))
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.64, 0.16), @(0.54, 0.36))
        }
        'AgentScripts' {
            $Graphics.DrawEllipse($pen, $X + ($Size * 0.12), $Y + ($Size * 0.16), $Size * 0.24, $Size * 0.24)
            $Graphics.DrawEllipse($pen, $X + ($Size * 0.64), $Y + ($Size * 0.16), $Size * 0.24, $Size * 0.24)
            $Graphics.DrawEllipse($pen, $X + ($Size * 0.38), $Y + ($Size * 0.64), $Size * 0.24, $Size * 0.24)
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.35, 0.34), @(0.65, 0.34))
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.32, 0.39), @(0.45, 0.64))
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.68, 0.39), @(0.55, 0.64))
        }
        'Settings' {
            $Graphics.DrawEllipse($pen, $X + ($Size * 0.27), $Y + ($Size * 0.27), $Size * 0.46, $Size * 0.46)
            $inner = [System.Drawing.Pen]::new($Color, 1.3)
            $Graphics.DrawEllipse($inner, $X + ($Size * 0.44), $Y + ($Size * 0.44), $Size * 0.12, $Size * 0.12)
            for ($index = 0; $index -lt 8; $index++) {
                $angle = $index * [Math]::PI / 4
                $start = [System.Drawing.PointF]::new($X + $center + [Math]::Cos($angle) * ($Size * 0.31), $Y + $center + [Math]::Sin($angle) * ($Size * 0.31))
                $end = [System.Drawing.PointF]::new($X + $center + [Math]::Cos($angle) * ($Size * 0.47), $Y + $center + [Math]::Sin($angle) * ($Size * 0.47))
                $Graphics.DrawLine($pen, $start, $end)
            }
            $inner.Dispose()
        }
        'Bell' {
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.22, 0.68), @(0.28, 0.60), @(0.28, 0.42), @(0.36, 0.30), @(0.64, 0.30), @(0.72, 0.42), @(0.72, 0.60), @(0.78, 0.68))
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.18, 0.68), @(0.82, 0.68))
            $Graphics.DrawEllipse($pen, $X + ($Size * 0.40), $Y + ($Size * 0.70), $Size * 0.20, $Size * 0.20)
        }
        'Search' {
            $Graphics.DrawEllipse($pen, $X + ($Size * 0.18), $Y + ($Size * 0.18), $Size * 0.48, $Size * 0.48)
            $Graphics.DrawLine($pen, $X + ($Size * 0.60), $Y + ($Size * 0.60), $X + ($Size * 0.86), $Y + ($Size * 0.86))
        }
        'Plus' {
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.50, 0.16), @(0.50, 0.84))
            Draw-NormalizedLines $Graphics $X $Y $Size $Color @(@(0.16, 0.50), @(0.84, 0.50))
        }
    }
    $pen.Dispose()
}

$source = [System.Drawing.Bitmap]::new($BaselinePath)
$canvas = [System.Drawing.Bitmap]::new($source.Width, $source.Height)
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit
$sidebarWidth = 205
$panelBackground = $source.GetPixel(5, 160)
$backgroundBrush = [System.Drawing.SolidBrush]::new($panelBackground)
$graphics.DrawImageUnscaled($source, 0, 0)
$graphics.FillRectangle($backgroundBrush, 0, 38, $sidebarWidth, $source.Height - 38)

$primary = [System.Drawing.Color]::FromArgb(31, 35, 40)
$secondary = [System.Drawing.Color]::FromArgb(85, 93, 102)
$accent = [System.Drawing.Color]::FromArgb(14, 116, 144)
$surface = [System.Drawing.Color]::White
$stroke = [System.Drawing.Color]::FromArgb(216, 220, 225)
$headerFont = [System.Drawing.Font]::new('Segoe UI', 13.5, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$buttonFont = [System.Drawing.Font]::new('Segoe UI', 10.5, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
$labelFormat = [System.Drawing.StringFormat]::new()
$labelFormat.LineAlignment = [System.Drawing.StringAlignment]::Center
$labelFormat.Alignment = [System.Drawing.StringAlignment]::Near
$primaryBrush = [System.Drawing.SolidBrush]::new($primary)

# Header : une ligne de 28 px, sélecteur à gauche et actions à droite.
$graphics.DrawString('Track Content ˅', $headerFont, $primaryBrush, [System.Drawing.RectangleF]::new(21, 48, 112, 28), $labelFormat)
Draw-RoundedRectangle $graphics ([System.Drawing.RectangleF]::new(139, 49, 26, 26)) 6 $surface $stroke
Draw-RoundedRectangle $graphics ([System.Drawing.RectangleF]::new(169, 49, 26, 26)) 6 $surface $stroke
Draw-Icon $graphics 'Bell' 145 55 14 $secondary
Draw-Icon $graphics 'Search' 175 55 14 $secondary

# Action primaire : le point d’insertion est après la recherche facultative.
Draw-RoundedRectangle $graphics ([System.Drawing.RectangleF]::new(11, 84, 185, 30)) 6 $surface $stroke
Draw-Icon $graphics 'Plus' 20 91 15 $accent
$graphics.DrawString('Nouveau projet / montage', $buttonFont, $primaryBrush, [System.Drawing.RectangleF]::new(45, 84, 143, 30), $labelFormat)

# Quatre capsules de 43 × 26 px, avec 4 px d’espacement et 0,5 px de marge.
$capsules = @(
    @{ X = 11.5; Icon = 'Home' },
    @{ X = 58.5; Icon = 'AgentScripts' },
    @{ X = 105.5; Icon = 'Production' },
    @{ X = 152.5; Icon = 'Settings' }
)
foreach ($capsule in $capsules) {
    Draw-RoundedRectangle $graphics ([System.Drawing.RectangleF]::new([float]$capsule.X, 120, 43, 26)) 6 $surface $stroke
    Draw-Icon $graphics $capsule.Icon ([float]$capsule.X + 14.5) 126 14 $secondary
}

# Séparateur; le contenu Studio existant est remonté sous la barre globale.
$separatorPen = [System.Drawing.Pen]::new($stroke, 1.0)
$graphics.DrawLine($separatorPen, 11, 154, 194, 154)
$graphics.DrawImage(
    $source,
    [System.Drawing.Rectangle]::new(0, 169, $sidebarWidth, 310),
    [System.Drawing.Rectangle]::new(0, 240, $sidebarWidth, 310),
    [System.Drawing.GraphicsUnit]::Pixel
)

# Retire le CTA de son ancien emplacement et remonte l’arborescence Projets.
$graphics.DrawImage(
    $source,
    [System.Drawing.Rectangle]::new(0, 500, $sidebarWidth, $source.Height - 613),
    [System.Drawing.Rectangle]::new(0, 613, $sidebarWidth, $source.Height - 613),
    [System.Drawing.GraphicsUnit]::Pixel
)

$outputDirectory = Split-Path -Parent $OutputPath
New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
$canvasWidth = $canvas.Width
$canvasHeight = $canvas.Height
$canvas.Save($OutputPath, [System.Drawing.Imaging.ImageFormat]::Png)

$primaryBrush.Dispose()
$labelFormat.Dispose()
$headerFont.Dispose()
$buttonFont.Dispose()
$separatorPen.Dispose()
$backgroundBrush.Dispose()
$graphics.Dispose()
$canvas.Dispose()
$source.Dispose()
Write-Output "Proposition enregistrée : $OutputPath ($canvasWidth × $canvasHeight)"
