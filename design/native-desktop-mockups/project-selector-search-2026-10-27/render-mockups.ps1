Add-Type -AssemblyName System.Drawing

$directory = Split-Path -Parent $MyInvocation.MyCommand.Path
$baselinePath = Join-Path $directory 'baseline-live-closed-2026-10-27.png'

$projects = @(
    [pscustomobject]@{ Id = '00000008'; Title = 'A calm product promo animation for Claude- a Fable 5.5 video'; Selected = $false }
    [pscustomobject]@{ Id = '00000009'; Title = 'Une minute pour commencer'; Selected = $false }
    [pscustomobject]@{ Id = '00000010'; Title = 'Le poisson qui produit de la foudre'; Selected = $false }
    [pscustomobject]@{ Id = '00000011'; Title = 'Une minute pour prendre soin de soi'; Selected = $false }
    [pscustomobject]@{ Id = '00000012'; Title = 'Expérience avec une bouteille Mirinda'; Selected = $true }
    [pscustomobject]@{ Id = '00000013'; Title = "Pourquoi c’est l’enfer d’être apprentie boulangère à Pompéi"; Selected = $false }
)

function Draw-Text {
    param(
        [System.Drawing.Graphics]$Graphics,
        [string]$Text,
        [System.Drawing.Font]$Font,
        [System.Drawing.Brush]$Brush,
        [float]$X,
        [float]$Y,
        [float]$Width,
        [float]$Height
    )
    $rectangle = [System.Drawing.RectangleF]::new($X, $Y, $Width, $Height)
    $format = [System.Drawing.StringFormat]::new()
    $format.Alignment = [System.Drawing.StringAlignment]::Near
    $format.LineAlignment = [System.Drawing.StringAlignment]::Center
    $format.FormatFlags = [System.Drawing.StringFormatFlags]::NoWrap
    $Graphics.DrawString($Text, $Font, $Brush, $rectangle, $format)
    $format.Dispose()
}

function Draw-SearchIcon {
    param([System.Drawing.Graphics]$Graphics, [float]$X, [float]$Y)
    $pen = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(105, 113, 111), 1.4)
    $Graphics.DrawEllipse($pen, $X, $Y, 9, 9)
    $Graphics.DrawLine($pen, $X + 7, $Y + 7, $X + 12, $Y + 12)
    $pen.Dispose()
}

function New-SelectorMockup {
    param(
        [string]$OutputName,
        [string]$Query,
        [string]$CountLabel,
        [object[]]$Rows,
        [int]$PanelHeight
    )

    $bitmap = [System.Drawing.Bitmap]::FromFile($baselinePath)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
    $graphics.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::ClearTypeGridFit

    $x = 248.0
    $y = 68.0
    $width = 470.0
    $graphics.FillRectangle([System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(55, 0, 0, 0)), $x + 2, $y + 3, $width, $PanelHeight)
    $graphics.FillRectangle([System.Drawing.Brushes]::White, $x, $y, $width, $PanelHeight)
    $graphics.DrawRectangle([System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(218, 222, 221), 1), $x, $y, $width, $PanelHeight)

    $fieldX = $x + 11
    $fieldY = $y + 10
    $fieldWidth = $width - 22
    $fieldHeight = 29
    $graphics.FillRectangle([System.Drawing.Brushes]::White, $fieldX, $fieldY, $fieldWidth, $fieldHeight)
    $fieldBorder = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(198, 204, 202), 1)
    $graphics.DrawRectangle($fieldBorder, $fieldX, $fieldY, $fieldWidth, $fieldHeight)
    $fieldBorder.Dispose()
    Draw-SearchIcon -Graphics $graphics -X ($fieldX + 10) -Y ($fieldY + 8)

    $font = [System.Drawing.Font]::new('Segoe UI', 12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $smallFont = [System.Drawing.Font]::new('Segoe UI', 11, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $idFont = [System.Drawing.Font]::new('Consolas', 12, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $normalText = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(54, 63, 62))
    $mutedText = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(119, 126, 124))
    $selectedText = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(83, 116, 41))
    $selectedFill = [System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(229, 237, 211))
    $selectedBorder = [System.Drawing.Pen]::new([System.Drawing.Color]::FromArgb(207, 221, 183), 1)

    if ([string]::IsNullOrWhiteSpace($Query)) {
        Draw-Text -Graphics $graphics -Text 'Rechercher par numéro ou titre…' -Font $font -Brush $mutedText -X ($fieldX + 34) -Y ($fieldY + 1) -Width ($fieldWidth - 42) -Height ($fieldHeight - 2)
    }
    else {
        Draw-Text -Graphics $graphics -Text $Query -Font $font -Brush $normalText -X ($fieldX + 34) -Y ($fieldY + 1) -Width ($fieldWidth - 42) -Height ($fieldHeight - 2)
    }

    Draw-Text -Graphics $graphics -Text $CountLabel -Font $smallFont -Brush $mutedText -X ($x + 12) -Y ($y + 42) -Width ($width - 24) -Height 18
    $graphics.DrawLine([System.Drawing.Pens]::LightGray, $x + 8, $y + 68, $x + $width - 8, $y + 68)

    $rowTop = $y + 75
    $rowHeight = 31.0
    $rowIndex = 0
    foreach ($row in $Rows) {
        $rowY = $rowTop + ($rowIndex * $rowHeight)
        if ($row.Selected) {
            $graphics.FillRectangle($selectedFill, $x + 6, $rowY + 1, $width - 12, $rowHeight - 2)
            $graphics.DrawRectangle($selectedBorder, $x + 6, $rowY + 1, $width - 12, $rowHeight - 2)
        }
        $idBrush = if ($row.Selected) { $selectedText } else { $mutedText }
        $titleBrush = if ($row.Selected) { $selectedText } else { $normalText }
        Draw-Text -Graphics $graphics -Text $row.Id -Font $idFont -Brush $idBrush -X ($x + 13) -Y $rowY -Width 75 -Height $rowHeight
        Draw-Text -Graphics $graphics -Text $row.Title -Font $font -Brush $titleBrush -X ($x + 94) -Y $rowY -Width ($width - 108) -Height $rowHeight
        $rowIndex++
    }

    if ($Rows.Count -eq 0) {
        Draw-Text -Graphics $graphics -Text 'Aucun projet trouvé' -Font $font -Brush $mutedText -X ($x + 13) -Y $rowTop -Width ($width - 26) -Height $rowHeight
    }

    $outputPath = Join-Path $directory $OutputName
    $bitmap.Save($outputPath, [System.Drawing.Imaging.ImageFormat]::Png)

    $normalText.Dispose()
    $mutedText.Dispose()
    $selectedText.Dispose()
    $selectedFill.Dispose()
    $selectedBorder.Dispose()
    $font.Dispose()
    $smallFont.Dispose()
    $idFont.Dispose()
    $graphics.Dispose()
    $bitmap.Dispose()
}

New-SelectorMockup -OutputName 'proposal-open-2026-10-27.png' -Query '' -CountLabel '12 projets' -Rows $projects -PanelHeight 264
New-SelectorMockup -OutputName 'proposal-search-00000013-2026-10-27.png' -Query '00000013' -CountLabel '1 résultat' -Rows @($projects | Where-Object { $_.Id -eq '00000013' }) -PanelHeight 122
