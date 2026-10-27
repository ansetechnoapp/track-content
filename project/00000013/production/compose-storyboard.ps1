param(
    [Parameter(Mandatory = $true)]
    [string]$PreparedFramesDir
)

$ErrorActionPreference = 'Stop'
$productionRoot = Join-Path $PSScriptRoot ''
$sceneDir = Join-Path $productionRoot 'design-frames\scene-01'
$overlayDir = Join-Path $productionRoot 'typography'
$projectRoot = Split-Path -Parent $productionRoot
$gimpOutputRoot = [System.IO.Path]::GetFullPath((Join-Path $productionRoot 'gimp-image-treatment'))
$preparedCandidate = if ([System.IO.Path]::IsPathRooted($PreparedFramesDir)) { $PreparedFramesDir } else { Join-Path $projectRoot $PreparedFramesDir }
$preparedRoot = (Resolve-Path -LiteralPath $preparedCandidate).Path
if (-not $preparedRoot.StartsWith($gimpOutputRoot + [System.IO.Path]::DirectorySeparatorChar, [System.StringComparison]::OrdinalIgnoreCase)) {
    throw 'PreparedFramesDir must be a completed directory below production/gimp-image-treatment/.'
}

$reportPath = Join-Path $preparedRoot 'gimp-image-treatment-report.json'
if (-not (Test-Path -LiteralPath $reportPath -PathType Leaf)) { throw 'GIMP treatment report is missing.' }
$gimpReport = Get-Content -LiteralPath $reportPath -Raw | ConvertFrom-Json
if ($gimpReport.format -ne 'track-content-gimp-image-treatment-report' -or $gimpReport.schemaVersion -ne 1 -or $gimpReport.status -ne 'gimp-export-verified') {
    throw 'The treatment report does not attest verified GIMP 3 outputs.'
}
if ($gimpReport.gimp.exitCode -ne 0 -or $gimpReport.gimp.version -notmatch '^3\.') { throw 'The treatment report does not confirm a successful GIMP 3 run.' }
if ($gimpReport.localProjectId -ne '00000013' -or $gimpReport.projectId -ne 'projet-f51d50ce-4c24-470f-b11e-9aeceff8e95f') {
    throw 'The GIMP treatment report belongs to another project.'
}
$projectRootFull = [System.IO.Path]::GetFullPath($projectRoot).TrimEnd('\')
$preparedRelative = $preparedRoot.Substring($projectRootFull.Length + 1).Replace('\', '/')
if ($gimpReport.outputDirectory -ne $preparedRelative) { throw 'The GIMP report output directory does not match PreparedFramesDir.' }
if ($gimpReport.review.status -ne 'approved') { throw 'Complete the visual review in the GIMP treatment report before ImageMagick.' }
foreach ($check in @('nativeSize', 'protectedDetails', 'sequenceContinuity', 'signatureDistinct')) {
    if ($gimpReport.review.checks.$check -ne $true) { throw "Visual review check '$check' is not approved." }
}
if ([string]::IsNullOrWhiteSpace([string]$gimpReport.review.reviewer) -or [string]::IsNullOrWhiteSpace([string]$gimpReport.review.notes)) {
    throw 'The visual review must name the reviewer and record its notes.'
}
if ($gimpReport.assets.Count -ne 12) { throw 'The GIMP report must contain exactly 12 source frames for this storyboard.' }

$preparedFrames = @{}
for ($i = 1; $i -le 12; $i++) {
    $number = '{0:D2}' -f $i
    $assetId = "frame-$number"
    $sourceName = if ($i -eq 5) { 'frame-05-v2.png' } elseif ($i -eq 9) { 'frame-09-v2.png' } else { "frame-$number.png" }
    $expectedSource = "production/source-frames/$sourceName"
    $asset = @($gimpReport.assets | Where-Object { $_.id -eq $assetId })
    if ($asset.Count -ne 1) { throw "GIMP report must contain exactly one $assetId asset." }
    $asset = $asset[0]
    if ($asset.sourcePath -ne $expectedSource -or $asset.pngPath -ne "$assetId.png" -or $asset.xcfPath -ne "$assetId.xcf") {
        throw "GIMP report paths do not match the expected source and output for $assetId."
    }
    if ($asset.sourceSha256After -ne $asset.sourceSha256) {
        throw "The GIMP report does not confirm that the source stayed unchanged: $sourceName."
    }
    $originalPath = Join-Path $projectRoot $expectedSource
    $pngPath = Join-Path $preparedRoot $asset.pngPath
    $xcfPath = Join-Path $preparedRoot $asset.xcfPath
    if ((Get-FileHash -LiteralPath $originalPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $asset.sourceSha256) {
        throw "The original source changed after GIMP preparation: $sourceName."
    }
    if ((Get-FileHash -LiteralPath $pngPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $asset.pngSha256) {
        throw "The GIMP PNG changed after its report was written: $assetId."
    }
    if (-not (Test-Path -LiteralPath $xcfPath -PathType Leaf)) { throw "The editable GIMP XCF is missing: $assetId." }
    if ((Get-FileHash -LiteralPath $xcfPath -Algorithm SHA256).Hash.ToLowerInvariant() -ne $asset.xcfSha256) {
        throw "The editable GIMP XCF changed after its report was written: $assetId."
    }
    $preparedFrames[$assetId] = $pngPath
}
$captions = @(
    @{ Text = 'POV : tu aides à la boulangerie.'; Eyebrow = 'POMPÉI · 79 APR. J.-C.' },
    @{ Text = 'Tu fais tourner la meule.'; Eyebrow = '' },
    @{ Text = 'Tu pétris. Tu enfournes.'; Eyebrow = '' },
    @{ Text = 'La fournée est presque prête.'; Eyebrow = '' },
    @{ Text = 'Puis, le sol tremble.'; Eyebrow = '' },
    @{ Text = 'Le Vésuve entre en éruption.'; Eyebrow = '' },
    @{ Text = 'La pierre ponce tombe.'; Eyebrow = '' },
    @{ Text = 'Les lapilli gagnent les toits.'; Eyebrow = '' },
    @{ Text = 'Leur poids fait céder les toits.'; Eyebrow = '' },
    @{ Text = "Tu quittes l'atelier."; Eyebrow = '' },
    @{ Text = ''; Eyebrow = '' },
    @{ Text = 'Personnage fictif · éruption réelle.'; Eyebrow = '' }
)

New-Item -ItemType Directory -Force -Path $sceneDir, $overlayDir | Out-Null
for ($i = 1; $i -le 12; $i++) {
    $number = '{0:D2}' -f $i
    $source = $preparedFrames["frame-$number"]
    $target = Join-Path $sceneDir "frame-$number.png"

    if ($i -eq 11) {
        Copy-Item -LiteralPath $source -Destination $target -Force
        continue
    }

    $caption = $captions[$i - 1].Text
    $args = @($source, '-fill', 'rgba(33,31,28,0.92)', '-draw', 'roundrectangle 56,818 1616,910 12,12')
    if ($captions[$i - 1].Eyebrow) {
        $args[-1] = 'roundrectangle 56,793 1616,911 12,12'
        $eyebrow = $captions[$i - 1].Eyebrow
        $args += @('-fill', '#D17750', '-draw', 'roundrectangle 82,812 88,890 3,3')
        $args += @('-font', 'C:/Windows/Fonts/arialbd.ttf', '-pointsize', '17', '-fill', '#D9A17E', '-draw', ('text 112,840 "' + $eyebrow + '"'))
        $args += @('-pointsize', '40', '-fill', '#F5F0E7', '-draw', ('text 112,884 "' + $caption + '"'))
    } else {
        $args += @('-fill', '#D17750', '-draw', 'roundrectangle 82,837 88,891 3,3')
        $args += @('-font', 'C:/Windows/Fonts/arialbd.ttf', '-pointsize', '42', '-fill', '#F5F0E7', '-draw', ('text 112,878 "' + $caption + '"'))
    }
    $args += @('-strip', '-define', 'png:compression-level=6', $target)
    & magick @args
    if ($LASTEXITCODE -ne 0) { throw "Composition failed for frame $number." }
}

$sheet = Join-Path $productionRoot 'storyboard-preview.jpg'
$montageArgs = @('montage', '-font', 'C:/Windows/Fonts/arial.ttf', '-pointsize', '20', '-background', '#25221f', '-fill', '#f2eadc', '-stroke', '#25221f', '-strokewidth', '1')
for ($i = 1; $i -le 12; $i++) {
    $number = '{0:D2}' -f $i
    $montageArgs += @('-label', "F$number", (Join-Path $sceneDir "frame-$number.png"))
}
$montageArgs += @('-geometry', '520x293+14+14', '-tile', '3x4', '-gravity', 'center', '-depth', '8', '-quality', '88', $sheet)
& magick @montageArgs
if ($LASTEXITCODE -ne 0) { throw 'Contact sheet rendering failed.' }
