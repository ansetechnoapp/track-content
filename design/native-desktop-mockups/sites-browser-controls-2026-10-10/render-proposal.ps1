param(
    [Parameter(Mandatory = $true)]
    [string] $SourcePath,
    [Parameter(Mandatory = $true)]
    [string] $OutputPath
)

Add-Type -AssemblyName System.Drawing

$sourceImage = [System.Drawing.Bitmap]::FromFile($SourcePath)
$canvas = [System.Drawing.Bitmap]::new($sourceImage.Width, $sourceImage.Height)
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
$graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit
$graphics.DrawImageUnscaled($sourceImage, 0, 0)

$nativeBackground = [System.Drawing.Color]::FromArgb(17, 23, 25)
$addressBackground = [System.Drawing.Color]::FromArgb(10, 14, 16)
$inputBorder = [System.Drawing.Color]::FromArgb(52, 68, 72)
$activeButton = [System.Drawing.Color]::FromArgb(60, 60, 60)
$disabledButton = [System.Drawing.Color]::FromArgb(38, 41, 42)
$mainText = [System.Drawing.Color]::FromArgb(232, 236, 236)
$mutedText = [System.Drawing.Color]::FromArgb(155, 166, 169)
$disabledText = [System.Drawing.Color]::FromArgb(112, 119, 121)
$buttonBorder = [System.Drawing.Color]::FromArgb(73, 76, 77)

# Replace the annotated media row and arrows with the native panel background.
$graphics.FillRectangle(
    [System.Drawing.SolidBrush]::new($nativeBackground),
    75,
    249,
    $sourceImage.Width - 75,
    105
)
$graphics.FillRectangle(
    [System.Drawing.SolidBrush]::new([System.Drawing.Color]::Black),
    75,
    354,
    $sourceImage.Width - 75,
    38
)

# Reflow the clean Flow page upward into the space freed by moving the controls.
$graphics.DrawImage(
    $sourceImage,
    [System.Drawing.Rectangle]::new(75, 354, $sourceImage.Width - 75, $sourceImage.Height - 354),
    [System.Drawing.Rectangle]::new(75, 392, $sourceImage.Width - 75, $sourceImage.Height - 392),
    [System.Drawing.GraphicsUnit]::Pixel
)

# Redraw the address line with the media actions adjacent to Aller.
$rowTop = 198
$rowHeight = 28
$inputLeft = 75
$goWidth = 50
$selectWidth = 157
$importWidth = 90
$spacing = 8
$inputWidth = $sourceImage.Width - $inputLeft - $goWidth - $selectWidth - $importWidth - 3 * $spacing
$goLeft = $inputLeft + $inputWidth + $spacing
$selectLeft = $goLeft + $goWidth + $spacing
$importLeft = $selectLeft + $selectWidth + $spacing

$graphics.FillRectangle(
    [System.Drawing.SolidBrush]::new($addressBackground),
    $inputLeft,
    $rowTop,
    $inputWidth,
    $rowHeight
)
$graphics.DrawRectangle(
    [System.Drawing.Pen]::new($inputBorder, 1),
    $inputLeft,
    $rowTop,
    $inputWidth - 1,
    $rowHeight - 1
)

$addressFont = [System.Drawing.Font]::new('Segoe UI', 13, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$buttonFont = [System.Drawing.Font]::new('Segoe UI', 13, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$smallFont = [System.Drawing.Font]::new('Segoe UI', 9, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
$inputFormat = [System.Drawing.StringFormat]::new()
$inputFormat.Alignment = [System.Drawing.StringAlignment]::Near
$inputFormat.LineAlignment = [System.Drawing.StringAlignment]::Center
$buttonFormat = [System.Drawing.StringFormat]::new()
$buttonFormat.Alignment = [System.Drawing.StringAlignment]::Center
$buttonFormat.LineAlignment = [System.Drawing.StringAlignment]::Center
$graphics.DrawString(
    'https://flow.google.com/project/28209a96-ccf6-4282-8781-d64855f54f6d',
    $addressFont,
    [System.Drawing.SolidBrush]::new($mainText),
    [System.Drawing.RectangleF]::new($inputLeft + 5, $rowTop, $inputWidth - 10, $rowHeight),
    $inputFormat
)

function Draw-ToolbarButton {
    param(
        [System.Drawing.Graphics] $Graphics,
        [int] $X,
        [int] $Y,
        [int] $Width,
        [int] $Height,
        [string] $Label,
        [System.Drawing.Color] $Fill,
        [System.Drawing.Color] $TextColor,
        [System.Drawing.Font] $Font,
        [System.Drawing.StringFormat] $Format,
        [System.Drawing.Color] $Border
    )

    $Graphics.FillRectangle([System.Drawing.SolidBrush]::new($Fill), $X, $Y, $Width, $Height)
    $Graphics.DrawRectangle([System.Drawing.Pen]::new($Border, 1), $X, $Y, $Width - 1, $Height - 1)
    $Graphics.DrawString(
        $Label,
        $Font,
        [System.Drawing.SolidBrush]::new($TextColor),
        [System.Drawing.RectangleF]::new($X + 2, $Y, $Width - 4, $Height),
        $Format
    )
}

Draw-ToolbarButton $graphics $goLeft $rowTop $goWidth $rowHeight 'Aller' $activeButton $mainText $buttonFont $buttonFormat $buttonBorder
Draw-ToolbarButton $graphics $selectLeft $rowTop $selectWidth $rowHeight 'Sélectionner les médias' $activeButton $mainText $buttonFont $buttonFormat $buttonBorder
Draw-ToolbarButton $graphics $importLeft $rowTop $importWidth $rowHeight 'Importer (0)' $disabledButton $disabledText $buttonFont $buttonFormat $buttonBorder

# Keep the project and status copy from the same controlled, empty-selection state.
$statusLines = @(
    'Projet cible : La discipline bat la motivation',
    'Clique sur « Sélectionner les médias », puis sur les vignettes Flow. Pour récupérer un original, lance son téléchargement dans Flow : il sera rattaché au même projet.',
    '2 média(s) enregistré(s) dans le projet.',
    'Navigateur intégré · sélection et import des médias disponibles.'
)
$statusY = @(258, 281, 303, 326)
for ($index = 0; $index -lt $statusLines.Count; $index++) {
    $graphics.DrawString(
        $statusLines[$index],
        $smallFont,
        [System.Drawing.SolidBrush]::new($mutedText),
        [single] 76,
        [single] $statusY[$index]
    )
}

$canvas.Save($OutputPath, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$canvas.Dispose()
$sourceImage.Dispose()
