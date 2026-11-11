Add-Type -AssemblyName System.Drawing

$root = $PSScriptRoot
$nativeCapturePath = Join-Path $root 'baseline\live-audio-compact-native.png'
$browserCapturePath = Join-Path $root 'baseline\audio-compact-user.png'
$timelineCapturePath = Join-Path $root 'baseline\audio-wide-user.png'
$outputPath = Join-Path $root 'mockup\audio-compact-timeline-proposal.png'
$mockupDirectory = Split-Path -Parent $outputPath
New-Item -ItemType Directory -Path $mockupDirectory -Force | Out-Null

$nativeCapture = [System.Drawing.Bitmap]::FromFile($nativeCapturePath)
$browserCapture = [System.Drawing.Bitmap]::FromFile($browserCapturePath)
$timelineCapture = [System.Drawing.Bitmap]::FromFile($timelineCapturePath)
$canvas = [System.Drawing.Bitmap]::new(1280, 820, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$graphics = [System.Drawing.Graphics]::FromImage($canvas)
$graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
$graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half

try {
    $graphics.DrawImage($nativeCapture, 0, 0, 1280, 820)

    # Restore the real embedded browser pixels omitted by the native egui framebuffer capture.
    $browserDestination = [System.Drawing.Rectangle]::new(928, 0, 352, 817)
    $browserSource = [System.Drawing.Rectangle]::new(928, 0, 352, 817)
    $graphics.DrawImage(
        $browserCapture,
        $browserDestination,
        $browserSource,
        [System.Drawing.GraphicsUnit]::Pixel
    )

    # Reuse the same project's live Audio timeline from the supplied wide capture.
    # The first 920 px match the compact Studio area beside the right browser dock.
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
    $browserCapture.Dispose()
    $nativeCapture.Dispose()
}

Write-Output $outputPath
