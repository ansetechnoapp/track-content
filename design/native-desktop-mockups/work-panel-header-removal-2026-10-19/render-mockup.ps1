param(
    [Parameter(Mandatory = $true)]
    [string]$CapturePath
)

$ErrorActionPreference = 'Stop'
$outputDirectory = Split-Path -Parent $MyInvocation.MyCommand.Path
$capture = (Resolve-Path -LiteralPath $CapturePath).Path
$magick = (Get-Command magick.exe -ErrorAction Stop).Source
$dimensions = (& $magick identify -format '%wx%h' $capture).Trim()
if ($LASTEXITCODE -ne 0 -or $dimensions -ne '1920x1028') {
    throw "La capture doit mesurer 1920x1028; dimensions reçues : $dimensions"
}

$scratchRoot = [System.IO.Path]::GetFullPath($env:TEMP)
$scratchDirectory = Join-Path $scratchRoot ("track-content-ui-mockup-" + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $scratchDirectory
$resolvedScratch = (Resolve-Path -LiteralPath $scratchDirectory).Path
if (-not $resolvedScratch.StartsWith($scratchRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'Le dossier temporaire est hors du répertoire temporaire attendu.'
}

function Invoke-Magick {
    param([string[]]$Arguments)
    & $magick @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "ImageMagick a échoué (code $LASTEXITCODE)."
    }
}

$header = Join-Path $scratchDirectory 'header.png'
$leftPlaceholder = Join-Path $scratchDirectory 'left-placeholder.png'
$dockHeader = Join-Path $scratchDirectory 'dock-header.png'
$dockBody = Join-Path $scratchDirectory 'dock-body-redacted.png'
$canvas = Join-Path $scratchDirectory 'canvas.png'
$stageOne = Join-Path $scratchDirectory 'stage-one.png'
$stageTwo = Join-Path $scratchDirectory 'stage-two.png'
$stageThree = Join-Path $scratchDirectory 'stage-three.png'
$baseline = Join-Path $outputDirectory 'baseline-live-sanitized.png'
$covered = Join-Path $scratchDirectory 'covered.png'
$shifted = Join-Path $scratchDirectory 'shifted.png'
$mockupBase = Join-Path $outputDirectory 'mockup-base.png'
$terminalClearButton = Join-Path $scratchDirectory 'terminal-clear-button.png'
$terminalControlsAdjusted = Join-Path $scratchDirectory 'terminal-controls-adjusted.png'
$terminalControlsWithMovedClear = Join-Path $scratchDirectory 'terminal-controls-with-moved-clear.png'
$terminalFocusBase = Join-Path $scratchDirectory 'terminal-focus-base.png'

try {
    Invoke-Magick @($capture, '-crop', '1920x78+0+0', '+repage', $header)
    Invoke-Magick @('-size', '1185x950', 'xc:#101819', '-fill', '#0e1516', '-draw', 'rectangle 0,0 1184,73', '-fill', '#172122', '-stroke', '#364546', '-strokewidth', '1', '-draw', 'roundrectangle 8,84 1176,136 7,7', '-fill', '#dfeaca', '-stroke', '#a2bd70', '-draw', 'roundrectangle 17,92 181,128 5,5', '-fill', '#131b1d', '-stroke', '#364546', '-draw', 'roundrectangle 8,152 658,942 8,8', '-fill', '#172021', '-draw', 'roundrectangle 670,152 1176,606 8,8', $leftPlaceholder)
    Invoke-Magick @($capture, '-crop', '735x47+1185+78', '+repage', $dockHeader)
    Invoke-Magick @($capture, '-crop', '735x903+1185+125', '+repage', '-fill', '#020617', '-draw', 'rectangle 210,75 734,110', $dockBody)

    Invoke-Magick @('-size', '1920x1028', 'xc:#101819', $canvas)
    Invoke-Magick @($canvas, $header, '-geometry', '+0+0', '-composite', $stageOne)
    Invoke-Magick @($stageOne, $leftPlaceholder, '-geometry', '+0+78', '-composite', $stageTwo)
    Invoke-Magick @($stageTwo, $dockHeader, '-geometry', '+1185+78', '-composite', $stageThree)
    Invoke-Magick @($stageThree, $dockBody, '-geometry', '+1185+125', '-composite', $baseline)

    Invoke-Magick @($baseline, '-fill', '#0e1416', '-draw', 'rectangle 1184,78 1919,1027', $covered)
    Invoke-Magick @($covered, $dockBody, '-geometry', '+1185+78', '-composite', $shifted)
    Invoke-Magick @($shifted, '-fill', '#0e1416', '-draw', 'rectangle 1185,981 1392,1027', '-fill', '#020617', '-draw', 'rectangle 1394,981 1919,1027', '-fill', '#364546', '-draw', 'line 1184,78 1184,1027', '-draw', 'line 1393,981 1393,1027', $mockupBase)

    # Make room for Agrandir between the existing Effacer and Play/Stop buttons.
    Invoke-Magick @($mockupBase, '-crop', '28x28+1856+95', '+repage', $terminalClearButton)
    Invoke-Magick @($mockupBase, '-fill', '#0e1416', '-draw', 'rectangle 1856,95 1883,122', $terminalControlsAdjusted)
    Invoke-Magick @($terminalControlsAdjusted, $terminalClearButton, '-geometry', '+1820+95', '-composite', $terminalControlsWithMovedClear)

    Push-Location $outputDirectory
    try {
        Invoke-Magick @('-background', 'none', 'mockup-toolbar-overlay.svg', 'mockup-toolbar-overlay.png')
        Invoke-Magick @('-background', 'none', 'mockup-terminal-focus-overlay.svg', 'mockup-terminal-focus-overlay.png')
        Invoke-Magick @('-background', 'none', 'mockup-global-plus-open-overlay.svg', 'mockup-global-plus-open-overlay.png')
        Invoke-Magick @($terminalControlsWithMovedClear, 'mockup-terminal-focus-overlay.png', '-compose', 'over', '-composite', $terminalFocusBase)
        Invoke-Magick @($terminalFocusBase, 'mockup-toolbar-overlay.png', '-compose', 'over', '-composite', 'mockup-header-removed-1920x1028.png')
        Invoke-Magick @($terminalFocusBase, 'mockup-global-plus-open-overlay.png', '-compose', 'over', '-composite', 'mockup-global-plus-open-1920x1028.png')
    }
    finally {
        Pop-Location
    }
}
finally {
    foreach ($temporaryFile in Get-ChildItem -LiteralPath $scratchDirectory -File -ErrorAction SilentlyContinue) {
        Remove-Item -LiteralPath $temporaryFile.FullName
    }
    Remove-Item -LiteralPath $scratchDirectory
    foreach ($temporaryName in @('mockup-base.png', 'mockup-toolbar-overlay.png', 'mockup-terminal-focus-overlay.png', 'mockup-global-plus-open-overlay.png')) {
        $temporaryPath = Join-Path $outputDirectory $temporaryName
        if (Test-Path -LiteralPath $temporaryPath) {
            Remove-Item -LiteralPath $temporaryPath
        }
    }
}

Get-Item -LiteralPath $baseline, (Join-Path $outputDirectory 'mockup-header-removed-1920x1028.png'), (Join-Path $outputDirectory 'mockup-global-plus-open-1920x1028.png') |
    Select-Object Name, Length, FullName
