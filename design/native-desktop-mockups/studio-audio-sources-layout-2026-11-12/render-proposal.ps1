$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$sourcePath = Join-Path $root 'baseline-audio-wide-live.png'
$outputPath = Join-Path $root 'proposal-audio-sources-layout.png'
$bitmap = [System.Drawing.Bitmap]::FromFile($sourcePath)
$graphics = $null
$voiceButton = $null
$filters = $null
$sourceOne = $null
$sourceTwo = $null
$sourceThree = $null
$fieldFill = $null
$fieldText = $null
$sortFill = $null
$sortText = $null
$arrowBrush = $null
$panelBrush = $null
$borderPen = $null
$dividerPen = $null
$font = $null

try {
    if ($bitmap.Width -ne 1920 -or $bitmap.Height -ne 1028) {
        throw "La capture de référence attend 1920 × 1028 px, reçu $($bitmap.Width) × $($bitmap.Height)."
    }

    $pixelFormat = $bitmap.PixelFormat
    $voiceButton = $bitmap.Clone([System.Drawing.Rectangle]::new(23, 135, 200, 32), $pixelFormat)
    $filters = $bitmap.Clone([System.Drawing.Rectangle]::new(23, 223, 237, 29), $pixelFormat)
    $sourceOne = $bitmap.Clone([System.Drawing.Rectangle]::new(23, 263, 617, 43), $pixelFormat)
    $sourceTwo = $bitmap.Clone([System.Drawing.Rectangle]::new(23, 319, 617, 43), $pixelFormat)
    $sourceThree = $bitmap.Clone([System.Drawing.Rectangle]::new(23, 375, 617, 43), $pixelFormat)

    $panelColor = $bitmap.GetPixel(320, 136)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

    $panelBrush = [System.Drawing.SolidBrush]::new($panelColor)
    $graphics.FillRectangle($panelBrush, 16, 128, 631, 295)

    # Keep generation in the scrollable Sources content, sharing one toolbar with search and sort.
    $graphics.DrawImage($voiceButton, 23, 135)

    # Expand search into the width left by the existing button and sort control.
    $fieldFill = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(31, 31, 31))
    $fieldText = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(137, 137, 137))
    $sortFill = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(58, 58, 58))
    $sortText = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(174, 174, 174))
    $borderPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(66, 66, 66), 1)
    $font = [System.Drawing.Font]::new('Segoe UI', 12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)

    $graphics.FillRectangle($fieldFill, 231, 138, 297, 26)
    $graphics.DrawRectangle($borderPen, 231, 138, 296, 25)
    $graphics.DrawString(('Rechercher' + [char]0x2026), $font, $fieldText, [System.Drawing.PointF]::new(239, 143))

    $graphics.FillRectangle($sortFill, 536, 138, 104, 26)
    $graphics.DrawRectangle($borderPen, 536, 138, 103, 25)
    $graphics.DrawString('Tri : Nom', $font, $sortText, [System.Drawing.PointF]::new(546, 143))
    $arrowBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(205, 205, 205))
    $graphics.FillPolygon($arrowBrush, [System.Drawing.PointF[]]@(
        [System.Drawing.PointF]::new(623, 153),
        [System.Drawing.PointF]::new(631, 153),
        [System.Drawing.PointF]::new(627, 157)
    ))

    # Preserve the exact filter labels, counts, and active state from the live capture.
    $graphics.DrawImage($filters, 23, 179)

    $dividerPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(63, 63, 63), 1)
    $graphics.DrawLine($dividerPen, 23, 218, 640, 218)

    # Preserve each live source card, including its current controls and values.
    $graphics.DrawImage($sourceOne, 23, 231)
    $graphics.DrawImage($sourceTwo, 23, 286)
    $graphics.DrawImage($sourceThree, 23, 341)

    $bitmap.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
}
finally {
    if ($graphics) { $graphics.Dispose() }
    foreach ($item in @($voiceButton, $filters, $sourceOne, $sourceTwo, $sourceThree, $font, $borderPen, $dividerPen, $panelBrush, $fieldFill, $fieldText, $sortFill, $sortText, $arrowBrush)) {
        if ($item) { $item.Dispose() }
    }
    $bitmap.Dispose()
}
