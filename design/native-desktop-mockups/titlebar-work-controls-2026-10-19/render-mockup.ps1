param(
    [string]$OutputPath = (Join-Path $PSScriptRoot 'mockup-titlebar-work-controls-1920x78.png')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

function New-ColorBrush([int]$Red, [int]$Green, [int]$Blue) {
    return [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb($Red, $Green, $Blue))
}

function Draw-Icon([System.Drawing.Graphics]$Graphics, [string]$Name, [single]$CenterX, [single]$CenterY, [System.Drawing.Pen]$Pen) {
    switch ($Name) {
        'browser' {
            $Graphics.DrawRectangle($Pen, $CenterX - 8, $CenterY - 7, 16, 14)
            $Graphics.DrawLine($Pen, $CenterX - 7, $CenterY - 2.3, $CenterX + 7, $CenterY - 2.3)
            $Graphics.DrawEllipse($Pen, $CenterX - 4, $CenterY - 2, 8, 8)
            $Graphics.DrawLine($Pen, $CenterX - 4, $CenterY + 2, $CenterX + 4, $CenterY + 2)
            $Graphics.DrawLine($Pen, $CenterX, $CenterY - 1.5, $CenterX, $CenterY + 5.5)
        }
        'context' {
            $Graphics.DrawRectangle($Pen, $CenterX - 6, $CenterY - 8, 12, 16)
            $dotBrush = New-ColorBrush 196 199 202
            $Graphics.FillEllipse($dotBrush, $CenterX - 0.7, $CenterY - 5, 1.4, 1.4)
            $dotBrush.Dispose()
            $Graphics.DrawLine($Pen, $CenterX, $CenterY - 1.6, $CenterX, $CenterY + 4.1)
        }
        'right-panel' {
            $Graphics.DrawRectangle($Pen, $CenterX - 8, $CenterY - 7, 16, 14)
            $Graphics.DrawLine($Pen, $CenterX + 2.3, $CenterY - 6.7, $CenterX + 2.3, $CenterY + 6.7)
            $Graphics.DrawLine($Pen, $CenterX + 4, $CenterY - 2, $CenterX + 6.5, $CenterY - 2)
            $Graphics.DrawLine($Pen, $CenterX + 4, $CenterY + 0, $CenterX + 6.5, $CenterY + 0)
            $Graphics.DrawLine($Pen, $CenterX + 4, $CenterY + 2, $CenterX + 6.5, $CenterY + 2)
        }
        'bottom-panel' {
            $Graphics.DrawRectangle($Pen, $CenterX - 8, $CenterY - 7, 16, 14)
            $Graphics.DrawLine($Pen, $CenterX - 7.8, $CenterY + 1.4, $CenterX + 7.8, $CenterY + 1.4)
            $Graphics.DrawLine($Pen, $CenterX - 3.5, $CenterY + 4.2, $CenterX + 3.5, $CenterY + 4.2)
        }
    }
}

$baselinePath = Join-Path $PSScriptRoot 'baseline-live-shell-1920x78.png'
$image = [System.Drawing.Bitmap]::FromFile($baselinePath)
$graphics = [System.Drawing.Graphics]::FromImage($image)
$graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias

try {
    # Clear the old global controls. The remaining + moves to the end of the row.
    $toolbarWhite = New-ColorBrush 255 255 255
    $graphics.FillRectangle($toolbarWhite, 1698, 38, 222, 40)
    $toolbarWhite.Dispose()

    $plusFill = New-ColorBrush 239 240 240
    $plusBorder = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(190, 194, 194), 1)
    $plusInk = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(74, 82, 84), 1.4)
    $graphics.FillRectangle($plusFill, 1878, 43, 28, 28)
    $graphics.DrawRectangle($plusBorder, 1878, 43, 28, 28)
    $graphics.DrawLine($plusInk, 1892, 50, 1892, 64)
    $graphics.DrawLine($plusInk, 1885, 57, 1899, 57)
    $plusFill.Dispose()
    $plusBorder.Dispose()
    $plusInk.Dispose()

    # The four requested controls sit in the titlebar just before the Windows controls.
    $selectedFill = New-ColorBrush 40 55 26
    $accentPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(198, 237, 114), 1)
    $graphics.FillRectangle($selectedFill, 1709, 4, 32, 30)
    $graphics.DrawRectangle($accentPen, 1709, 4, 31, 29)
    $selectedFill.Dispose()

    $normalPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(196, 199, 202), 1.5)
    $disabledPen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(115, 119, 122), 1.5)
    Draw-Icon $graphics 'browser' 1661 19 $normalPen
    Draw-Icon $graphics 'context' 1693 19 $normalPen
    Draw-Icon $graphics 'right-panel' 1725 19 $accentPen
    Draw-Icon $graphics 'bottom-panel' 1757 19 $disabledPen
    $normalPen.Dispose()
    $accentPen.Dispose()
    $disabledPen.Dispose()

    $image.Save($OutputPath, [System.Drawing.Imaging.ImageFormat]::Png)
} finally {
    $graphics.Dispose()
    $image.Dispose()
}

Write-Output $OutputPath
