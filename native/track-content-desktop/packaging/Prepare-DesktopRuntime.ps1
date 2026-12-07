[CmdletBinding()]
param(
    [string] $RuntimeRoot,
    [string] $CacheRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$desktopRoot = Split-Path -Parent $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $desktopRoot '..\..')).Path
if ([string]::IsNullOrWhiteSpace($RuntimeRoot)) { $RuntimeRoot = Join-Path $desktopRoot 'runtime' }
if ([string]::IsNullOrWhiteSpace($CacheRoot)) { $CacheRoot = Join-Path $env:TEMP 'TrackContentDesktopRuntimeBuildCache' }
$runtimeFull = [IO.Path]::GetFullPath($RuntimeRoot)
$cacheFull = [IO.Path]::GetFullPath($CacheRoot)
$buildId = [guid]::NewGuid().ToString('N')
$staging = "$runtimeFull.staging-$buildId"
$buildCache = Join-Path $cacheFull "build-$buildId"
$downloadCache = Join-Path $cacheFull 'downloads'

# Versions pinned from the official Python/Chrome release feeds and PyPI JSON API.
$pythonVersion = '3.14.8'
$pythonUrl = "https://www.python.org/ftp/python/$pythonVersion/python-$pythonVersion-embed-amd64.zip"
$pythonSha256 = 'a93abe456ab01bd96d7a085b3cdb6566b3063f4241360d114142fbdb07f0a310'
$pythonExpectedBytes = 12601679
$vtracerVersion = '0.6.12'
$pillowVersion = '12.3.0'
$numpyVersion = '2.5.4'
$onnxRuntimeVersion = '1.31.1'
$flatbuffersVersion = '25.12.19'
$packagingVersion = '26.3'
$protobufVersion = '7.36.2'
$hyperframesVersion = '0.8.41'
$chromeVersion = '154.0.8037.92'
$chromeUrl = "https://storage.googleapis.com/chrome-for-testing-public/$chromeVersion/win64/chrome-headless-shell-win64.zip"
$chromeExpectedBytes = 120822223
$nodeExpectedVersion = '22.23.3'
$bunExpectedVersion = '1.3.5'
$pnpmExpectedVersion = '10.25.0'

function Get-RequiredCommand([string] $Name) {
    $command = Get-Command $Name -ErrorAction SilentlyContinue
    if (-not $command) { throw "Commande requise absente du poste de preparation : $Name" }
    return $command
}

function Resolve-CommandFile([string] $CommandPath) {
    $item = Get-Item -LiteralPath $CommandPath -Force
    $resolved = $item.FullName
    if ($item.LinkType -and $item.Target) {
        $target = [string]$item.Target
        $resolved = if ([IO.Path]::IsPathRooted($target)) { $target } else { Join-Path $item.DirectoryName $target }
        $resolved = [IO.Path]::GetFullPath($resolved)
    }
    if (-not (Test-Path -LiteralPath $resolved -PathType Leaf)) { throw "La commande liee ne pointe pas vers un executable : $CommandPath -> $resolved" }
    return $resolved
}

function Get-Download([string] $Uri, [string] $Destination, [long] $ExpectedBytes) {
    New-Item -ItemType Directory -Path (Split-Path -Parent $Destination) -Force | Out-Null
    if (Test-Path -LiteralPath $Destination -PathType Leaf) {
        $currentBytes = (Get-Item -LiteralPath $Destination).Length
        if ($currentBytes -eq $ExpectedBytes) { return }
        if ($currentBytes -gt $ExpectedBytes) { Remove-Item -LiteralPath $Destination -Force }
    }
    $curl = Get-RequiredCommand 'curl.exe'
    & $curl.Source --fail --location --retry 2 --connect-timeout 20 --max-time 900 --continue-at - --output $Destination $Uri
    if ($LASTEXITCODE -ne 0) { throw "Telechargement interrompu (curl $LASTEXITCODE) : $Uri" }
    if (-not (Test-Path -LiteralPath $Destination -PathType Leaf) -or (Get-Item -LiteralPath $Destination).Length -ne $ExpectedBytes) {
        throw "Taille de telechargement inattendue pour $Uri."
    }
}

function Get-PyPiWheel([string] $Package, [string] $Version, [string] $Filename) {
    $metadata = Invoke-RestMethod -Uri "https://pypi.org/pypi/$Package/$Version/json" -Method Get
    $release = @($metadata.urls | Where-Object { $_.filename -ceq $Filename }) | Select-Object -First 1
    if (-not $release) { throw "PyPI ne publie pas le wheel Windows CPython 3.14 attendu : $Filename" }
    $destination = Join-Path $downloadCache $Filename
    Get-Download $release.url $destination ([long]$release.size)
    $actual = (Get-FileHash -LiteralPath $destination -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $release.digests.sha256.ToLowerInvariant()) { throw "Empreinte PyPI incorrecte pour $Filename." }
    return [ordered]@{ filename = $Filename; path = $destination; version = $Version; sha256 = $actual; source = $release.url }
}

function Expand-Wheel([string] $WheelPath, [string] $Destination) {
    if (-not ([System.IO.Compression.ZipFile] -as [type])) { Add-Type -AssemblyName System.IO.Compression.FileSystem }
    [IO.Compression.ZipFile]::ExtractToDirectory($WheelPath, $Destination)
}

$os = Get-CimInstance Win32_OperatingSystem
$freeMemoryMiB = [math]::Floor($os.FreePhysicalMemory / 1024)
$minimumFreeMemoryMiB = 8192
if ($env:TRACK_RESOURCE_MIN_FREE_MIB -match '^\d+$') { $minimumFreeMemoryMiB = [int]$env:TRACK_RESOURCE_MIN_FREE_MIB }
if ($freeMemoryMiB -lt $minimumFreeMemoryMiB) { throw "Precontrole arrete : $freeMemoryMiB Mio libres; $minimumFreeMemoryMiB Mio doivent rester disponibles." }
New-Item -ItemType Directory -Path (Split-Path -Parent $runtimeFull) -Force | Out-Null
$volumeRoot = [IO.Path]::GetPathRoot($runtimeFull)
$volume = Get-Volume -FilePath $volumeRoot
$freeDiskMiB = [math]::Floor($volume.SizeRemaining / 1MB)
if ($freeDiskMiB -lt 8192) { throw "Precontrole arrete : $freeDiskMiB Mio libres sur le volume runtime; 8192 Mio sont requis." }
New-Item -ItemType Directory -Path $cacheFull -Force | Out-Null
New-Item -ItemType Directory -Path $buildCache -Force | Out-Null
New-Item -ItemType Directory -Path $downloadCache -Force | Out-Null

$node = Get-RequiredCommand 'node.exe'
$bun = Get-RequiredCommand 'bun.exe'
$pnpm = Get-RequiredCommand 'pnpm.cmd'
$ffmpegCommand = Get-RequiredCommand 'ffmpeg.exe'
$ffprobeCommand = Get-RequiredCommand 'ffprobe.exe'
$nodeVersion = (& $node.Source --version | Out-String).Trim().TrimStart('v')
$nodeExitCode = $LASTEXITCODE
$bunVersion = (& $bun.Source --version | Out-String).Trim()
$bunExitCode = $LASTEXITCODE
$pnpmVersion = (& $pnpm.Source --version | Out-String).Trim()
$pnpmExitCode = $LASTEXITCODE
if ($nodeExitCode -ne 0 -or $nodeVersion -ne $nodeExpectedVersion) { throw "Node embarque attendu $nodeExpectedVersion; le poste fournit $nodeVersion." }
if ($bunExitCode -ne 0 -or $bunVersion -ne $bunExpectedVersion) { throw "Bun embarque attendu $bunExpectedVersion; le poste fournit $bunVersion." }
if ($pnpmExitCode -ne 0 -or $pnpmVersion -ne $pnpmExpectedVersion) { throw "pnpm $pnpmExpectedVersion est requis pour preparer les dependances; trouve $pnpmVersion." }

$ffmpegPath = Resolve-CommandFile $ffmpegCommand.Source
$ffprobePath = Resolve-CommandFile $ffprobeCommand.Source
$pythonArchive = Join-Path $downloadCache "python-$pythonVersion-embed-amd64.zip"
$chromeArchive = Join-Path $downloadCache "chrome-headless-shell-$chromeVersion-win64.zip"
Get-Download $pythonUrl $pythonArchive $pythonExpectedBytes
$pythonActualHash = (Get-FileHash -LiteralPath $pythonArchive -Algorithm SHA256).Hash.ToLowerInvariant()
if ($pythonActualHash -ne $pythonSha256) { throw "Empreinte SHA-256 Python officielle incorrecte : $pythonActualHash" }
Get-Download $chromeUrl $chromeArchive $chromeExpectedBytes
$wheelVtracer = Get-PyPiWheel 'vtracer' $vtracerVersion "vtracer-$vtracerVersion-cp314-cp314-win_amd64.whl"
$wheelPillow = Get-PyPiWheel 'pillow' $pillowVersion "pillow-$pillowVersion-cp314-cp314-win_amd64.whl"
$visualRuntimeWheelSpecs = @(
    [ordered]@{ name = 'numpy'; package = 'numpy'; version = $numpyVersion; filename = "numpy-$numpyVersion-cp314-cp314-win_amd64.whl" },
    [ordered]@{ name = 'onnxruntime'; package = 'onnxruntime'; version = $onnxRuntimeVersion; filename = "onnxruntime-$onnxRuntimeVersion-cp314-cp314-win_amd64.whl" },
    [ordered]@{ name = 'flatbuffers'; package = 'flatbuffers'; version = $flatbuffersVersion; filename = "flatbuffers-$flatbuffersVersion-py2.py3-none-any.whl" },
    [ordered]@{ name = 'packaging'; package = 'packaging'; version = $packagingVersion; filename = "packaging-$packagingVersion-py3-none-any.whl" },
    [ordered]@{ name = 'protobuf'; package = 'protobuf'; version = $protobufVersion; filename = "protobuf-$protobufVersion-cp310-abi3-win_amd64.whl" }
)
$visualRuntimeWheels = foreach ($spec in $visualRuntimeWheelSpecs) {
    [ordered]@{ name = $spec.name; wheel = (Get-PyPiWheel $spec.package $spec.version $spec.filename) }
}

New-Item -ItemType Directory -Path $staging -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $staging 'python/Lib/site-packages') -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $staging 'hyperframes/chrome') -Force | Out-Null
Copy-Item -LiteralPath $node.Source -Destination (Join-Path $staging 'node.exe')
Copy-Item -LiteralPath $bun.Source -Destination (Join-Path $staging 'bun.exe')
Copy-Item -LiteralPath $ffmpegPath -Destination (Join-Path $staging 'ffmpeg.exe')
Copy-Item -LiteralPath $ffprobePath -Destination (Join-Path $staging 'ffprobe.exe')
Expand-Archive -LiteralPath $pythonArchive -DestinationPath (Join-Path $staging 'python') -Force
Expand-Wheel $wheelVtracer.path (Join-Path $buildCache 'wheel-vtracer')
Expand-Wheel $wheelPillow.path (Join-Path $buildCache 'wheel-pillow')
Copy-Item -Path (Join-Path $buildCache 'wheel-vtracer\*') -Destination (Join-Path $staging 'python/Lib/site-packages') -Recurse -Force
Copy-Item -Path (Join-Path $buildCache 'wheel-pillow\*') -Destination (Join-Path $staging 'python/Lib/site-packages') -Recurse -Force
foreach ($entry in $visualRuntimeWheels) {
    $wheelDirectory = Join-Path $buildCache "wheel-$($entry.name)"
    Expand-Wheel $entry.wheel.path $wheelDirectory
    Copy-Item -Path (Join-Path $wheelDirectory '*') -Destination (Join-Path $staging 'python/Lib/site-packages') -Recurse -Force
}
$pythonPth = Join-Path $staging 'python/python314._pth'
if (-not (Test-Path -LiteralPath $pythonPth -PathType Leaf)) { throw 'Archive Python embeddable inattendue : python314._pth absent.' }
@('python314.zip', '.', 'Lib\site-packages', 'import site') | Set-Content -LiteralPath $pythonPth -Encoding ascii

$chromeExtract = Join-Path $buildCache "chrome-extract-$buildId"
Expand-Archive -LiteralPath $chromeArchive -DestinationPath $chromeExtract -Force
$chromeSource = Join-Path $chromeExtract 'chrome-headless-shell-win64'
if (-not (Test-Path -LiteralPath (Join-Path $chromeSource 'chrome-headless-shell.exe') -PathType Leaf)) {
    throw 'Archive Chrome for Testing inattendue : Chrome Headless Shell absent.'
}
Copy-Item -Path (Join-Path $chromeSource '*') -Destination (Join-Path $staging 'hyperframes/chrome') -Recurse -Force

$hyperframesStage = Join-Path $buildCache "hyperframes-project-$buildId"
New-Item -ItemType Directory -Path $hyperframesStage -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'hyperframes-runtime/package.json') -Destination (Join-Path $hyperframesStage 'package.json')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'hyperframes-runtime/pnpm-lock.yaml') -Destination (Join-Path $hyperframesStage 'pnpm-lock.yaml')
Push-Location $hyperframesStage
try {
    & $pnpm.Source install --prod --frozen-lockfile --node-linker=hoisted --ignore-scripts --reporter=append-only
    if ($LASTEXITCODE -ne 0) { throw 'Installation HyperFrames verrouillee en erreur; les scripts de paquet sont desactives.' }
} finally { Pop-Location }
$hyperframesPackage = Join-Path $hyperframesStage 'node_modules/hyperframes/package.json'
if (-not (Test-Path -LiteralPath $hyperframesPackage -PathType Leaf)) { throw 'HyperFrames absent apres resolution des dependances.' }
$hyperframesInfo = Get-Content -LiteralPath $hyperframesPackage -Raw | ConvertFrom-Json
if ($hyperframesInfo.version -ne $hyperframesVersion) { throw "HyperFrames attendu $hyperframesVersion; trouve $($hyperframesInfo.version)." }
Copy-Item -LiteralPath (Join-Path $hyperframesStage 'node_modules') -Destination (Join-Path $staging 'hyperframes/node_modules') -Recurse -Force
$offlineFontPatcher = Join-Path $PSScriptRoot 'hyperframes-runtime/patch-offline-fonts.mjs'
& $node.Source $offlineFontPatcher (Join-Path $staging 'hyperframes/node_modules/hyperframes')
if ($LASTEXITCODE -ne 0) { throw 'Correctif des polices distantes HyperFrames echoue; le runtime ne serait pas hors ligne.' }

$python = Join-Path $staging 'python/python.exe'
$priorErrorActionPreference = $ErrorActionPreference
$ErrorActionPreference = 'Continue'
try {
    $visualModel = Join-Path $repoRoot 'tools/models/yolov8n.onnx'
    if (-not (Test-Path -LiteralPath $visualModel -PathType Leaf)) { throw 'Modele YOLO local absent : tools/models/yolov8n.onnx' }
    $pythonOutput = & $python -c 'import sys, PIL, vtracer, numpy, onnxruntime, flatbuffers, packaging, google.protobuf; options = onnxruntime.SessionOptions(); options.intra_op_num_threads = 2; options.inter_op_num_threads = 1; session = onnxruntime.InferenceSession(sys.argv[1], sess_options=options, providers=["CPUExecutionProvider"]); tensor = numpy.zeros((1, 3, 640, 640), dtype=numpy.float32); result = session.run(None, {session.get_inputs()[0].name: tensor}); assert result and result[0].shape[0] == 1; print(314, numpy.__version__, onnxruntime.__version__, session.get_providers())' $visualModel 2>&1
    $pythonExitCode = $LASTEXITCODE
} finally { $ErrorActionPreference = $priorErrorActionPreference }
if ($pythonExitCode -ne 0 -or ($pythonOutput -join "`n") -notmatch '\b314\b') { throw "Python embarque ou moteur ONNX local invalide : $($pythonOutput -join ' ')" }
$chrome = Join-Path $staging 'hyperframes/chrome/chrome-headless-shell.exe'
$chromeReportedVersion = (& $chrome --version 2>&1 | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or $chromeReportedVersion -notmatch [regex]::Escape($chromeVersion)) { throw "Version Chrome Headless Shell inattendue : $chromeReportedVersion" }
$ffmpeg = Join-Path $staging 'ffmpeg.exe'
$ffmpegVersionLine = (& $ffmpeg -version 2>&1 | Select-Object -First 1)
$ffmpegEncoders = (& $ffmpeg -hide_banner -encoders 2>&1 | Out-String)
if ($LASTEXITCODE -ne 0 -or $ffmpegEncoders -notmatch 'libopenh264|libx264') { throw 'FFmpeg embarque doit exposer libopenh264 ou libx264.' }
$ffprobe = Join-Path $staging 'ffprobe.exe'
if ((& $ffprobe -version 2>&1 | Select-Object -First 1) -notmatch '^ffprobe version ') { throw 'FFprobe embarque ne demarre pas.' }

$provenance = [ordered]@{
    schemaVersion = 1
    createdAt = [DateTime]::UtcNow.ToString('o')
    node = [ordered]@{ version = $nodeVersion; sha256 = (Get-FileHash -LiteralPath (Join-Path $staging 'node.exe') -Algorithm SHA256).Hash.ToLowerInvariant(); source = 'local Node.js 22 preparation runtime' }
    bun = [ordered]@{ version = $bunVersion; sha256 = (Get-FileHash -LiteralPath (Join-Path $staging 'bun.exe') -Algorithm SHA256).Hash.ToLowerInvariant(); source = 'local Bun preparation runtime' }
    ffmpeg = [ordered]@{ version = [string]$ffmpegVersionLine; sha256 = (Get-FileHash -LiteralPath $ffmpeg -Algorithm SHA256).Hash.ToLowerInvariant(); source = 'local WinGet FFmpeg package'; encoders = @('libopenh264', 'h264_mf', 'h264_qsv', 'mpeg4') }
    ffprobe = [ordered]@{ sha256 = (Get-FileHash -LiteralPath $ffprobe -Algorithm SHA256).Hash.ToLowerInvariant(); source = 'local WinGet FFmpeg package' }
    python = [ordered]@{ version = $pythonVersion; archive = $pythonUrl; sha256 = $pythonActualHash; wheels = @($wheelVtracer, $wheelPillow) + @($visualRuntimeWheels | ForEach-Object { $_.wheel }) }
    hyperframes = [ordered]@{ version = $hyperframesVersion; resolvedBy = "pnpm $pnpmVersion"; nodeLinker = 'hoisted'; installScripts = 'disabled'; offlineFontPatch = 'TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1'; gpuEncoderProbePatch = 'TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1'; hiddenPreviewPatch = 'TRACK_CONTENT_DESKTOP_HIDDEN_PREVIEW_PATCH_V1' }
    chromium = [ordered]@{ version = $chromeVersion; archive = $chromeUrl; sha256 = (Get-FileHash -LiteralPath $chromeArchive -Algorithm SHA256).Hash.ToLowerInvariant(); executable = 'hyperframes/chrome/chrome-headless-shell.exe' }
}
$provenance | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $staging 'runtime-provenance.json') -Encoding utf8

$reparsePoints = Get-ChildItem -LiteralPath $staging -Force -Recurse | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }
if ($reparsePoints) { throw "Le runtime prepare contient un lien non portable : $($reparsePoints[0].FullName)" }
$backup = $null
if (Test-Path -LiteralPath $runtimeFull) {
    $backup = "$runtimeFull.backup-$([DateTime]::UtcNow.ToString('yyyyMMddHHmmss'))"
    Move-Item -LiteralPath $runtimeFull -Destination $backup
}
try {
    Move-Item -LiteralPath $staging -Destination $runtimeFull
} catch {
    if ($backup -and -not (Test-Path -LiteralPath $runtimeFull)) { Move-Item -LiteralPath $backup -Destination $runtimeFull }
    throw
}
Write-Output "Runtime autonome prepare : $runtimeFull"
Write-Output "Node $nodeVersion * Bun $bunVersion * Python $pythonVersion * HyperFrames $hyperframesVersion * Chrome $chromeVersion"
$provenancePath = Join-Path $runtimeFull 'runtime-provenance.json'
Write-Output "Provenance : $provenancePath"
