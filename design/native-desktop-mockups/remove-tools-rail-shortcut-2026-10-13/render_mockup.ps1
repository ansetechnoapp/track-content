$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..\..')).Path
$baseline = Join-Path $repoRoot 'design/native-desktop-mockups/sites-browser-to-dock-2026-10-12/post-build/sites-media-search-1920x1058-final-20261013/sites-media-search.png'
$output = Join-Path $PSScriptRoot 'proposed-tools-rail-removed.png'
if (-not (Test-Path -LiteralPath $baseline)) { throw "Capture de référence absente : $baseline" }

# Re-compose the real diagnostic capture, removing the Outils web rail slot and
# moving the existing separator, Settings, and Sites pixels up by that slot.
$arguments = @(
    $baseline,
    '(', $baseline, '-crop', '76x561+0+497', '+repage', '-write', 'mpr:rail-below-tools', '+delete', ')',
    '-fill', '#f5f7ef', '-draw', 'rectangle 0,437 75,1057',
    'mpr:rail-below-tools', '-geometry', '+0+437', '-compose', 'over', '-composite',
    $output
)
& magick @arguments
if ($LASTEXITCODE -ne 0) { throw "ImageMagick n’a pas pu écrire la maquette : $output" }
Write-Output $output
