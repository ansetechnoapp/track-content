param(
    [string]$InputImage = (Join-Path $PSScriptRoot '..\baseline\audio.png'),
    [string]$OutputImage = (Join-Path $PSScriptRoot 'audio-timeline-full-width.png')
)
$magick = (Get-Command magick -ErrorAction Stop).Source
$draw = @(
    $InputImage,
    '-fill', '#222228', '-draw', 'rectangle 1794,840 1910,864',
    '-fill', '#1b1b1f', '-draw', 'rectangle 1794,865 1910,903',
    '-fill', '#1e1e24', '-draw', 'rectangle 1794,904 1910,942',
    '-fill', '#1b1b1f', '-draw', 'rectangle 1794,943 1910,981',
    '-fill', '#1e1e24', '-draw', 'rectangle 1794,982 1910,1017',
    '-stroke', '#292930', '-strokewidth', '1',
    '-draw', 'line 1794,864 1910,864',
    '-draw', 'line 1794,903 1910,903',
    '-draw', 'line 1794,942 1910,942',
    '-draw', 'line 1794,981 1910,981',
    '-draw', 'line 1794,1017 1910,1017',
    '-stroke', '#28282f', '-strokewidth', '1',
    '-draw', 'line 1810,840 1810,1017',
    '-draw', 'line 1850,840 1850,1017',
    '-draw', 'line 1890,840 1890,1017',
    '-stroke', '#414149', '-strokewidth', '1',
    '-draw', 'line 1810,857 1810,864',
    '-draw', 'line 1850,856 1850,864',
    '-draw', 'line 1890,857 1890,864',
    '-font', 'C:/Windows/Fonts/segoeui.ttf', '-pointsize', '9', '-fill', '#77777f', '-stroke', 'none',
    '-draw', "text 1813,852 '00:20.5'",
    '-draw', "text 1853,852 '00:21.0'",
    '-draw', "text 1893,852 '00:21.5'",
    $OutputImage
)
& $magick @draw
if ($LASTEXITCODE -ne 0) { throw 'Échec du rendu de la proposition.' }
