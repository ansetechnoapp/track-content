$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
$source = Join-Path $root 'source-live.png'
$dialog = Join-Path $root 'dialog-crop.png'
$base = Join-Path $root 'shell.png'
$dimmed = Join-Path $root 'shell-studio-dimmed.png'
$output = Join-Path $root 'scope-corrected.png'

try {
    & magick $source -crop '560x669+360+76' +repage $dialog
    if ($LASTEXITCODE -ne 0) { throw "Impossible de découper la fenêtre TTS." }
    & magick (Join-Path $root 'shell.svg') $base
    if ($LASTEXITCODE -ne 0) { throw "Impossible de générer le cadre Desktop." }
    & magick $base -fill 'rgba(0,0,0,0.518)' -draw 'rectangle 0,70 926,819' $dimmed
    if ($LASTEXITCODE -ne 0) { throw "Impossible de limiter le voile à la zone Studio." }
    & magick $dimmed $dialog -geometry '+183+110' -compose over -composite $output
    if ($LASTEXITCODE -ne 0) { throw "Impossible de composer l'aperçu final." }
}
finally {
    Remove-Item -LiteralPath @($dialog, $base, $dimmed) -ErrorAction SilentlyContinue
}
