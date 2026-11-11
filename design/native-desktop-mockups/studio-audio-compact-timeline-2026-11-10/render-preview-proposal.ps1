Add-Type -AssemblyName System.Drawing

$root = $PSScriptRoot
$nativeCapturePath = Join-Path $root 'baseline\live-audio-compact-native.png'
$browserCapturePath = Join-Path $root 'baseline\audio-compact-user.png'
$previewCapturePath = Join-Path $root 'baseline\montage-video-compact-user.png'
$timelineCapturePath = Join-Path $root 'baseline\audio-wide-user.png'
$outputPath = Join-Path $root 'mockup\audio-compact-preview-timeline-proposal.png'
$mockupDirectory = Split-Path -Parent $outputPath
New-Item -ItemType Directory -Path $mockupDirectory -Force | Out-Null

$nativeCapture = [System.Drawing.Bitmap]::FromFile($nativeCapturePath)
$browserCapture = [System.Drawing.Bitmap]::FromFile($browserCapturePath)
$previewCapture = [System.Drawing.Bitmap]::FromFile($previewCapturePath)
$timelineCapture = [System.Drawing.Bitmap]::FromFile($timelineCapturePath)
$canvas = [System.Drawing.Bitmap]::new(1280, 820, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality

try {
    $graphics.DrawImage($nativeCapture, 0, 0, 1280, 820)

    # Restore the real browser pixels omitted by the native egui framebuffer capture.
    $browserDestination = [System.Drawing.Rectangle]::new(928, 0, 352, 817)
    $browserSource = [System.Drawing.Rectangle]::new(928, 0, 352, 817)
    $graphics.DrawImage(
        $browserCapture,
        $browserDestination,
        $browserSource,
        [System.Drawing.GraphicsUnit]::Pixel
    )

    # Show Aperçu as the unselected-state default, using the shared preview from the compact reference.
    $panelBackground = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 25, 25, 29))
    $graphics.FillRectangle($panelBackground, 0, 198, 920, 386)
    $panelBackground.Dispose()

    $tabBackground = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 24, 24, 27))
    $graphics.FillRectangle($tabBackground, 0, 198, 230, 32)
    $tabBackground.Dispose()

    $mutedBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 142, 144, 151))
    $accentBrush = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(255, 0, 190, 202))
    $tabFont = [System.Drawing.Font]::new('Segoe UI', 8.0, [System.Drawing.FontStyle]::Regular)
    $graphics.DrawString('Sources & Skills', $tabFont, $mutedBrush, 7, 201)
    $graphics.DrawString('Aperçu', $tabFont, $accentBrush, 94, 201)
    $graphics.DrawString('Mixage', $tabFont, $mutedBrush, 144, 201)
    $tabFont.Dispose()
    $mutedBrush.Dispose()
    $accentBrush.Dispose()

    $previewSource = [System.Drawing.Rectangle]::new(20, 184, 885, 386)
    $previewScale = [Math]::Min(920.0 / $previewSource.Width, 354.0 / $previewSource.Height)
    $previewWidth = [int][Math]::Round($previewSource.Width * $previewScale)
    $previewHeight = [int][Math]::Round($previewSource.Height * $previewScale)
    $previewDestination = [System.Drawing.Rectangle]::new(
        [int][Math]::Round((920 - $previewWidth) / 2.0),
        230 + [int][Math]::Round((354 - $previewHeight) / 2.0),
        $previewWidth,
        $previewHeight
    )
    $graphics.DrawImage(
        $previewCapture,
        $previewDestination,
        $previewSource,
        [System.Drawing.GraphicsUnit]::Pixel
    )

    # Reuse the same project's live Audio timeline; only its vertical placement changes.
    $timelineDestination = [System.Drawing.Rectangle]::new(0, 584, 920, 227)
    $timelineSource = [System.Drawing.Rectangle]::new(0, 584, 920, 227)
    $graphics.DrawImage(
        $timelineCapture,
        $timelineDestination,
        $timelineSource,
        [System.Drawing.GraphicsUnit]::Pixel
    )

    $canvas.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)
}
finally {
    $graphics.Dispose()
    $canvas.Dispose()
    $timelineCapture.Dispose()
    $previewCapture.Dispose()
    $browserCapture.Dispose()
    $nativeCapture.Dispose()
}

Write-Output $outputPath
