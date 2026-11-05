[CmdletBinding()]
param(
    [string] $RuntimeRoot,
    [string] $OutputRoot,
    [string] $ModelRoot,
    [string] $SourceRoot,
    [string] $ResumeStagingRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
# Windows PowerShell can inherit a custom module search path from the host. Load
# its installed inbox modules explicitly so hashing and CIM preflights do not
# depend on profile-driven command autoloading.
foreach ($moduleName in @('Microsoft.PowerShell.Utility', 'Microsoft.PowerShell.Management')) {
    $moduleManifest = Join-Path $PSHOME "Modules/$moduleName/$moduleName.psd1"
    if (Test-Path -LiteralPath $moduleManifest -PathType Leaf) {
        Import-Module -Name $moduleManifest -Force -ErrorAction Stop
    } else {
        throw "Module Windows PowerShell requis absent : $moduleName"
    }
}
. (Join-Path $PSScriptRoot 'Invoke-PackageProcess.ps1')
$desktopRoot = Split-Path -Parent $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $desktopRoot '..\..')).Path
if (-not [string]::IsNullOrWhiteSpace($SourceRoot)) {
    $repoRoot = (Resolve-Path -LiteralPath $SourceRoot -ErrorAction Stop).Path
    $desktopRoot = Join-Path $repoRoot 'native/track-content-desktop'
    foreach ($sourceFile in @('package.json', 'pnpm-lock.yaml', 'native/track-content-desktop/Cargo.toml', 'native/track-content-desktop/Cargo.lock')) {
        if (-not (Test-Path -LiteralPath (Join-Path $repoRoot $sourceFile) -PathType Leaf)) { throw "Snapshot source incomplet : $sourceFile" }
    }
}
$requiredBuildAssets = @('public/demos/hyperframes-lab.vtt', 'public/demos/stickman-mocap-5s.json') +
    @(1..9 | ForEach-Object { 'public/demos/stickman-mocap-5s-poses/pose-{0:d2}.png' -f $_ })
# Only explicitly declared demo resources belong in the distribution. Other
# files in public/demos can be user previews or project outputs.
$optionalVideoAssets = @('public/demos/hyperframes-lab.mp4', 'public/demos/hyperframes-lab.webm',
    'public/demos/stickman-mocap-5s.mp4')
$embeddedBuildAssets = @($requiredBuildAssets)
foreach ($asset in $requiredBuildAssets) {
    if (-not (Test-Path -LiteralPath (Join-Path $repoRoot $asset) -PathType Leaf)) { throw "Ressource intégrée Rust absente du snapshot source : $asset" }
}
if ([string]::IsNullOrWhiteSpace($ModelRoot)) { $ModelRoot = Join-Path $repoRoot 'models' }
$modelSourceRoot = (Resolve-Path -LiteralPath $ModelRoot -ErrorAction Stop).Path
$modelFiles = foreach ($modelName in @('ggml-base.bin', 'ggml-silero-v6.2.0.bin')) {
    $modelPath = Join-Path $modelSourceRoot $modelName
    $modelInfo = Get-Item -LiteralPath $modelPath -ErrorAction Stop
    if ($modelInfo.PSIsContainer -or $modelInfo.LinkType -or $modelInfo.Length -lt 1024) { throw "Modèle Whisper local invalide : $modelName" }
    $modelStream = [IO.File]::OpenRead($modelPath)
    try {
        $header = [byte[]]::new(4)
        if ($modelStream.Read($header, 0, 4) -ne 4 -or [BitConverter]::ToUInt32($header, 0) -ne 0x67676d6c) {
            throw "En-tête GGML invalide : $modelName"
        }
    } finally { $modelStream.Dispose() }
    [pscustomobject]@{ path = "models/$modelName"; sourcePath = $modelPath; sha256 = (Get-FileHash -LiteralPath $modelPath -Algorithm SHA256).Hash.ToLowerInvariant(); sizeBytes = $modelInfo.Length }
}
$whisperSourceRoot = Join-Path $repoRoot 'tools/whisper/Release'
$whisperFiles = @('whisper-cli.exe', 'whisper.dll', 'ggml.dll', 'ggml-base.dll')
foreach ($whisperFile in $whisperFiles) {
    if (-not (Test-Path -LiteralPath (Join-Path $whisperSourceRoot $whisperFile) -PathType Leaf)) { throw "Moteur Whisper local incomplet : $whisperFile" }
}
$whisperCpuLibraries = @(Get-ChildItem -LiteralPath $whisperSourceRoot -File -Filter 'ggml-cpu-*.dll')
if ($whisperCpuLibraries.Count -eq 0) { throw 'Aucun backend CPU Whisper local disponible.' }
$whisperProbe = [Diagnostics.Process]::new()
$whisperProbe.StartInfo = [Diagnostics.ProcessStartInfo]::new()
$whisperProbe.StartInfo.FileName = Join-Path $whisperSourceRoot 'whisper-cli.exe'
$whisperProbe.StartInfo.Arguments = '--help'
$whisperProbe.StartInfo.UseShellExecute = $false
$whisperProbe.StartInfo.CreateNoWindow = $true
$whisperProbe.StartInfo.RedirectStandardOutput = $true
$whisperProbe.StartInfo.RedirectStandardError = $true
try {
    if (-not $whisperProbe.Start()) { throw 'Le moteur Whisper local ne démarre pas.' }
    $whisperStdout = $whisperProbe.StandardOutput.ReadToEndAsync()
    $whisperStderr = $whisperProbe.StandardError.ReadToEndAsync()
    if (-not $whisperProbe.WaitForExit(20000)) { $whisperProbe.Kill(); throw 'Le précontrôle Whisper dépasse 20 secondes.' }
    $whisperHelp = $whisperStdout.GetAwaiter().GetResult() + $whisperStderr.GetAwaiter().GetResult()
    if ($whisperProbe.ExitCode -ne 0 -or $whisperHelp -notmatch 'model') { throw 'Le moteur Whisper local ne démarre pas avec ses bibliothèques.' }
} finally { $whisperProbe.Dispose() }
if ([string]::IsNullOrWhiteSpace($RuntimeRoot)) { $RuntimeRoot = Join-Path $desktopRoot 'runtime' }
if ([string]::IsNullOrWhiteSpace($OutputRoot)) { $OutputRoot = Join-Path $desktopRoot 'dist' }
$runtime = (Resolve-Path -LiteralPath $RuntimeRoot -ErrorAction SilentlyContinue)
if (-not $runtime) { throw "Runtime autonome absent : $RuntimeRoot. L'assembleur ne télécharge aucun moteur." }
$runtime = $runtime.Path
$cefVersion = '154.0.34'
$cefRuntimeRoot = Join-Path $runtime "cef/$cefVersion"
$cefFiles = @('track-content-browser.exe', 'track-content-browser.dll', 'libcef.dll', 'icudtl.dat', 'resources.pak', 'runtime.json', 'CREDITS.html', 'locales/en-US.pak')
foreach ($cefFile in $cefFiles) {
    $cefPath = Join-Path $cefRuntimeRoot $cefFile
    if (-not (Test-Path -LiteralPath $cefPath -PathType Leaf)) {
        throw "Composant navigateur absent : $cefPath. Construire browser-runtime/build.mjs avant l'assemblage."
    }
}
$cefManifestPath = Join-Path $cefRuntimeRoot 'runtime.json'
$cefManifest = Get-Content -LiteralPath $cefManifestPath -Raw | ConvertFrom-Json
if ($cefManifest.schema_version -ne 2 -or $cefManifest.protocol_version -ne 9 -or
    $cefManifest.cef -ne $cefVersion -or $cefManifest.chromium -ne '154.0.8037.98' -or
    $cefManifest.architecture -ne 'x64' -or $cefManifest.sandbox -ne 'cef_bootstrap' -or
    $cefManifest.proprietary_codecs -ne $true -or $cefManifest.ffmpeg_branding -ne 'Chrome' -or
    ([string]$cefManifest.cef_distribution) -notlike 'cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal*') {
    throw "Manifeste CEF incompatible : protocole 9, runtime schema 2 et codecs H.264/AAC requis dans $cefManifestPath."
}
foreach ($cefName in @('track-content-browser.exe', 'track-content-browser.dll', 'libcef.dll')) {
    $expectedHash = [string]$cefManifest.files.$cefName
    if ($expectedHash -notmatch '^[0-9a-fA-F]{64}$') {
        throw "Empreinte $cefName absente du manifeste CEF."
    }
    $actualHash = (Get-FileHash -LiteralPath (Join-Path $cefRuntimeRoot $cefName) -Algorithm SHA256).Hash
    if ($actualHash -ne $expectedHash) {
        throw "Empreinte $cefName différente du manifeste CEF."
    }
}

function Require-File([string] $RelativePath) {
    $path = Join-Path $runtime $RelativePath
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Runtime incomplet : $RelativePath est absent." }
    return $path
}

$node = Require-File 'node.exe'
$bun = Require-File 'bun.exe'
$ffmpeg = Require-File 'ffmpeg.exe'
$ffprobe = Require-File 'ffprobe.exe'
$python = Require-File 'python/python.exe'
$hyperframesPackage = Require-File 'hyperframes/node_modules/hyperframes/package.json'
$chromium = Require-File 'hyperframes/chrome/chrome-headless-shell.exe'
$nodeVersion = (& $node --version | Out-String).Trim().TrimStart('v')
if ($LASTEXITCODE -ne 0 -or [version]$nodeVersion -lt [version]'22.13') { throw "Node 22.13 ou plus récent est requis; version runtime : $nodeVersion" }
$bunVersion = (& $bun --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0 -or [string]::IsNullOrWhiteSpace($bunVersion)) { throw 'Bun doit pouvoir exécuter les scripts qui le déclarent dans le registre.' }
$pythonCheck = & $python -c 'import vtracer, PIL, numpy, onnxruntime, flatbuffers, packaging, google.protobuf; print(PIL.__version__, numpy.__version__, onnxruntime.__version__)' 2>&1
if ($LASTEXITCODE -ne 0 -or ($pythonCheck -join "`n") -notmatch '\b\d+\.\d+\.\d+\b') { throw "Le runtime Python doit importer VTracer, Pillow, NumPy et ONNX Runtime : $($pythonCheck -join ' ')" }
$ffmpegEncoders = & $ffmpeg -hide_banner -encoders 2>&1 | Out-String
if ($LASTEXITCODE -ne 0 -or $ffmpegEncoders -notmatch 'libopenh264|libx264') { throw 'FFmpeg doit exposer au moins un encodeur H.264 pris en charge (libopenh264 ou libx264).' }
$hyperframes = Get-Content -LiteralPath $hyperframesPackage -Raw | ConvertFrom-Json
if ($hyperframes.version -ne '0.8.41') { throw "HyperFrames 0.8.41 est requis; runtime : $($hyperframes.version)" }
if (-not (Test-Path -LiteralPath $chromium -PathType Leaf)) { throw 'Chrome Headless Shell est absent.' }

$os = Get-CimInstance Win32_OperatingSystem
$freeMemoryMiB = [math]::Floor($os.FreePhysicalMemory / 1024)
 $minimumFreeMemoryMiB = 8192
if ($env:TRACK_RESOURCE_MIN_FREE_MIB -match '^\d+$') { $minimumFreeMemoryMiB = [int]$env:TRACK_RESOURCE_MIN_FREE_MIB }
if ($freeMemoryMiB -lt $minimumFreeMemoryMiB) { throw "Précontrôle arrêté : $freeMemoryMiB Mio libres; $minimumFreeMemoryMiB Mio doivent rester disponibles." }
$logicalCpuCount = [Environment]::ProcessorCount
$cpuThreads = [math]::Max(1, [math]::Floor($logicalCpuCount / 2))
if ($env:TRACK_RESOURCE_CPU_THREADS -match '^\d+$') { $cpuThreads = [int]$env:TRACK_RESOURCE_CPU_THREADS }
if ($cpuThreads -lt 1 -or $cpuThreads -gt $logicalCpuCount) { throw "Budget CPU invalide : $cpuThreads threads pour $logicalCpuCount processeurs logiques." }
$outputFull = [IO.Path]::GetFullPath($OutputRoot)
$runtimeFull = [IO.Path]::GetFullPath($runtime)
$recursiveCopyRoots = @(
    [IO.Path]::GetFullPath((Join-Path $repoRoot 'tools')),
    [IO.Path]::GetFullPath((Join-Path $repoRoot 'app/domain')),
    [IO.Path]::GetFullPath((Join-Path $desktopRoot 'resources')),
    [IO.Path]::GetFullPath((Join-Path $runtime 'python')),
    [IO.Path]::GetFullPath((Join-Path $runtime 'hyperframes'))
)
function Test-PathWithinCopySource([string] $Candidate, [string] $Source) {
    $candidateFull = [IO.Path]::GetFullPath($Candidate)
    $sourceFull = [IO.Path]::GetFullPath($Source)
    $sourcePrefix = if ($sourceFull.EndsWith('\')) { $sourceFull } else { "$sourceFull\" }
    return $candidateFull.Equals($sourceFull, [StringComparison]::OrdinalIgnoreCase) -or
        $candidateFull.StartsWith($sourcePrefix, [StringComparison]::OrdinalIgnoreCase)
}
foreach ($copyRoot in $recursiveCopyRoots) {
    if (Test-PathWithinCopySource $outputFull $copyRoot) {
        throw "OutputRoot ne peut pas se trouver dans un arbre recopié : $copyRoot"
    }
}
if ($runtimeFull.StartsWith($outputFull.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
    $outputFull.StartsWith($runtimeFull.TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
    $runtimeFull.Equals($outputFull, [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Les dossiers du runtime et du paquet doivent rester distincts et séparés.'
}
New-Item -ItemType Directory -Path $outputFull -Force | Out-Null
$driveRoot = [IO.Path]::GetPathRoot($outputFull)
$volume = Get-Volume -FilePath $driveRoot
$freeDiskMiB = [math]::Floor($volume.SizeRemaining / 1MB)
if ($freeDiskMiB -lt 8192) { throw "Précontrôle arrêté : $freeDiskMiB Mio libres sur le volume de sortie; 8192 Mio sont requis." }
$pnpm = Get-Command pnpm.cmd -ErrorAction SilentlyContinue
if (-not $pnpm) { throw 'pnpm est requis pour assembler les dépendances hors ligne.' }

$versionLine = (Get-Content (Join-Path $desktopRoot 'Cargo.toml') | Where-Object { $_ -match '^version\s*=' } | Select-Object -First 1)
if (-not $versionLine -or $versionLine -notmatch '"([^"]+)"') { throw 'Version du binaire introuvable dans Cargo.toml.' }
$version = $Matches[1]
$packageName = "TrackContentDesktop-$version"
$finalPackage = Join-Path $outputFull $packageName
$archivePath = "$finalPackage.zip"
if (Test-Path -LiteralPath $finalPackage) { throw "Le dossier de paquet existe déjà; choisis un autre OutputRoot : $finalPackage" }
$stage = Join-Path $outputFull ('.staging-' + [guid]::NewGuid().ToString('N'))
if (-not [string]::IsNullOrWhiteSpace($ResumeStagingRoot)) {
    $stage = (Resolve-Path -LiteralPath $ResumeStagingRoot -ErrorAction Stop).Path
    if (-not ([IO.Path]::GetDirectoryName($stage).Equals($outputFull, [StringComparison]::OrdinalIgnoreCase)) -or
        [IO.Path]::GetFileName($stage) -notmatch '^\.staging-[a-f0-9]+$' -or
        ((Get-Item -LiteralPath $stage -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'La reprise exige un dossier .staging-* réel directement dans OutputRoot.'
    }
    if ($stage.Equals($repoRoot, [StringComparison]::OrdinalIgnoreCase)) { throw 'Le snapshot source et le staging repris doivent rester distincts.' }
}

function Copy-Tree([string] $Source, [string] $Destination, [string[]] $ExcludeDirectories = @()) {
    $arguments = @($Source, $Destination, '/E', '/COPY:DAT', '/R:1', '/W:1', '/NP', '/NFL', '/NDL', '/NJH', '/NJS')
    if ($ExcludeDirectories.Count -gt 0) { $arguments += @('/XD') + $ExcludeDirectories }
    & robocopy.exe @arguments | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copie robocopy échouée ($LASTEXITCODE) : $Source" }
}

$buildLockPath = Join-Path $outputFull '.desktop-package-build.lock'
try {
    $buildLock = [IO.File]::Open($buildLockPath, [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
} catch {
    throw "Un autre assemblage Desktop utilise déjà ce dossier de sortie : $outputFull"
}

try {
    $leaseVerifier = Join-Path $PSScriptRoot 'verify-package-build-lease.mjs'
    $leaseVerification = @(& $node $leaseVerifier '--cpu-threads' ([string]$cpuThreads) 2>&1)
    if ($LASTEXITCODE -ne 0) {
        throw "L’assemblage Desktop doit être lancé avec son bail de ressources partagé : $($leaseVerification -join ' ')"
    }
    Write-Output ($leaseVerification -join ' ')
    if (Test-Path -LiteralPath $archivePath) {
        if ([string]::IsNullOrWhiteSpace($ResumeStagingRoot)) {
            throw "L’archive de sortie existe déjà; choisis un autre OutputRoot ou reprends explicitement le staging : $archivePath"
        }
        $existingArchive = Get-Item -LiteralPath $archivePath -Force
        if ($existingArchive.PSIsContainer -or $existingArchive.LinkType -or ($existingArchive.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "L’archive déjà présente n’est pas un fichier ordinaire; reprise refusée."
        }
        $preservedArchive = Join-Path $outputFull ("TrackContentDesktop-$version.partial-" + [guid]::NewGuid().ToString('N') + '.zip')
        Move-Item -LiteralPath $archivePath -Destination $preservedArchive
        Write-Output "Archive précédente conservée comme fichier partiel : $preservedArchive"
    }
    if ([string]::IsNullOrWhiteSpace($ResumeStagingRoot)) { New-Item -ItemType Directory -Path $stage | Out-Null }
    $embeddedBuildAssets = @($requiredBuildAssets)
    foreach ($asset in $requiredBuildAssets) {
        $assetDestination = Join-Path $stage $asset
        New-Item -ItemType Directory -Path (Split-Path -Parent $assetDestination) -Force | Out-Null
        Copy-Item -LiteralPath (Join-Path $repoRoot $asset) -Destination $assetDestination
    }
    foreach ($asset in $optionalVideoAssets) {
        $assetSource = Join-Path $repoRoot $asset
        $assetDestination = Join-Path $stage $asset
        if (Test-Path -LiteralPath $assetSource -PathType Leaf) {
            $assetInfo = Get-Item -LiteralPath $assetSource -Force
            if ($assetInfo.LinkType -or ($assetInfo.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                Write-Warning "Vidéo facultative ignorée car elle est un lien : $asset"
            } else {
                New-Item -ItemType Directory -Path (Split-Path -Parent $assetDestination) -Force | Out-Null
                Copy-Item -LiteralPath $assetSource -Destination $assetDestination
            }
        }
        if (Test-Path -LiteralPath $assetDestination -PathType Leaf) { $embeddedBuildAssets += $asset }
    }
    $stagedDemoRoot = Join-Path $stage 'public/demos'
    if (Test-Path -LiteralPath $stagedDemoRoot -PathType Container) {
        $stagedDemoRootFull = [IO.Path]::GetFullPath($stagedDemoRoot).TrimEnd('\') + '\'
        foreach ($video in @(Get-ChildItem -LiteralPath $stagedDemoRoot -Recurse -File | Where-Object { $_.Extension.ToLowerInvariant() -in @('.mp4', '.webm') })) {
            $relativeVideo = 'public/demos/' + $video.FullName.Substring($stagedDemoRootFull.Length).Replace('\', '/')
            if ($optionalVideoAssets -notcontains $relativeVideo) {
                throw "Vidéo non déclarée dans le staging repris : $relativeVideo. Choisir un staging vérifié sans sortie de projet."
            }
        }
    }
    $embeddedBuildAssets = @($embeddedBuildAssets | Select-Object -Unique)
    Copy-Tree (Join-Path $repoRoot 'tools') (Join-Path $stage 'tools')
    Copy-Tree (Join-Path $repoRoot 'app/domain') (Join-Path $stage 'app/domain')
    New-Item -ItemType Directory -Path (Join-Path $stage 'models') -Force | Out-Null
    foreach ($model in $modelFiles) {
        Copy-Item -LiteralPath $model.sourcePath -Destination (Join-Path $stage $model.path)
        if ((Get-FileHash -LiteralPath (Join-Path $stage $model.path) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $model.sha256) { throw "Copie du modèle modifiée : $($model.path)" }
    }
    [ordered]@{
        schemaVersion = 1; source = 'existing-local-project-models'; engine = 'whisper.cpp'
        files = @($modelFiles | Select-Object path,sha256,sizeBytes)
    } | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $stage 'models/models-provenance.json') -Encoding UTF8
    $runtimeValidationTests = @(
        'tests/capcut-comparison-append-integration.test.mjs',
        'tests/capcut-compilation-native-runner.test.mjs',
        'tests/capcut-caption-native-runner.test.mjs',
        'tests/native-tts-runner.test.mjs',
        'tests/speech-native-runner.test.mjs',
        'tests/native-script-bridge-policy.test.mjs',
        'tests/resource-scheduler-inheritance.test.mjs',
        'tests/hyperframes-process-lifecycle.test.mjs'
    )
    New-Item -ItemType Directory -Path (Join-Path $stage 'tests') -Force | Out-Null
    foreach ($relativeTest in $runtimeValidationTests) {
        Copy-Item -LiteralPath (Join-Path $repoRoot $relativeTest) -Destination (Join-Path $stage $relativeTest)
    }
    $staleRuntimeStages = @(Get-ChildItem -LiteralPath $desktopRoot -Directory -Force |
        Where-Object { $_.Name -like 'runtime.staging-*' -or $_.Name -like 'runtime.backup-*' } |
        ForEach-Object { $_.FullName })
    $previousPackageOutputs = @(Get-ChildItem -LiteralPath $desktopRoot -Directory -Force |
        Where-Object { $_.Name -like 'dist-*' } |
        ForEach-Object { $_.FullName })
    $diagnosticSnapshotDirectories = @(Get-ChildItem -LiteralPath $desktopRoot -Directory -Force |
        Where-Object { $_.Name -like 'gui-diagnostics-*' } |
        ForEach-Object { $_.FullName })
    $excludedDesktopDirectories = @(
        (Join-Path $desktopRoot 'target'),
        (Join-Path $desktopRoot 'benchmark-results'),
        (Join-Path $desktopRoot 'dist'),
        $runtime,
        $outputFull
    ) + $staleRuntimeStages + $previousPackageOutputs + $diagnosticSnapshotDirectories
    Copy-Tree $desktopRoot (Join-Path $stage 'native/track-content-desktop') $excludedDesktopDirectories
    $runtimeDestination = Join-Path $stage 'runtime'
    New-Item -ItemType Directory -Path $runtimeDestination -Force | Out-Null
    foreach ($runtimeFile in @('node.exe', 'bun.exe', 'ffmpeg.exe', 'ffprobe.exe')) {
        Copy-Item -LiteralPath (Join-Path $runtime $runtimeFile) -Destination $runtimeDestination
    }
    Copy-Tree (Join-Path $runtime 'python') (Join-Path $runtimeDestination 'python')
    Copy-Tree (Join-Path $runtime "cef/$cefVersion") (Join-Path $runtimeDestination "cef/$cefVersion")
    Copy-Item -LiteralPath (Join-Path $runtime 'runtime-provenance.json') -Destination $runtimeDestination
    $resourceDestination = Join-Path $stage 'resources'
    Copy-Tree (Join-Path $desktopRoot 'resources') $resourceDestination
    Copy-Tree (Join-Path $runtime 'hyperframes') (Join-Path $runtimeDestination 'hyperframes')
    & $node (Join-Path $desktopRoot 'packaging/hyperframes-runtime/patch-offline-fonts.mjs') (Join-Path $runtimeDestination 'hyperframes/node_modules/hyperframes')
    if ($LASTEXITCODE -ne 0) { throw 'Le correctif déterministe des polices HyperFrames a échoué.' }
    $hyperframesCli = Get-Content -LiteralPath (Join-Path $runtimeDestination 'hyperframes/node_modules/hyperframes/dist/cli.js') -Raw
    if ($hyperframesCli -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1' -or
        $hyperframesCli -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1' -or
        $hyperframesCli -notmatch 'TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1' -or
        $hyperframesCli -notmatch 'TRACK_CONTENT_DESKTOP_HIDDEN_PREVIEW_PATCH_V1' -or
        $hyperframesCli -match 'mod\.checkForUpdate\(\)\.catch\(\(\) => null\)') {
        throw 'HyperFrames doit embarquer ses correctifs hors ligne, le délai GPU adapté à Windows et le masquage de la console de prévisualisation.'
    }
    Copy-Item -LiteralPath (Join-Path $repoRoot 'package.json') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $repoRoot 'pnpm-lock.yaml') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $desktopRoot 'packaging/Install-TrackContentDesktop.ps1') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $desktopRoot 'packaging/Uninstall-TrackContentDesktop.ps1') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $desktopRoot 'packaging/README.md') -Destination (Join-Path $stage 'INSTALL-README.md')

    Push-Location $stage
    try {
        & $pnpm.Source install --offline --frozen-lockfile --node-linker=hoisted --ignore-scripts --ignore-workspace
        if ($LASTEXITCODE -ne 0) { throw 'Installation pnpm hors ligne échouée; le réseau reste désactivé.' }
    } finally { Pop-Location }

    $manifestModules = @(
        @{ path = 'node_modules/svgo/package.json'; expected = '^4\.' }
    )
    foreach ($module in $manifestModules) {
        $modulePath = Join-Path $stage $module.path
        if (-not (Test-Path -LiteralPath $modulePath -PathType Leaf)) { throw "Dépendance Node absente après pnpm install : $($module.path)" }
        $moduleInfo = Get-Content -LiteralPath $modulePath -Raw | ConvertFrom-Json
        if ($moduleInfo.version -notmatch $module.expected) { throw "Version incompatible pour $($module.path) : $($moduleInfo.version)" }
    }
    $stagedHyperframesPackage = Join-Path $runtimeDestination 'hyperframes/node_modules/hyperframes/package.json'
    if (-not (Test-Path -LiteralPath $stagedHyperframesPackage -PathType Leaf)) {
        throw 'Dépendance HyperFrames absente après copie du runtime : runtime/hyperframes/node_modules/hyperframes/package.json'
    }
    $stagedHyperframes = Get-Content -LiteralPath $stagedHyperframesPackage -Raw | ConvertFrom-Json
    if ($stagedHyperframes.version -ne '0.8.41') {
        throw "HyperFrames 0.8.41 est requis dans le runtime copié; version : $($stagedHyperframes.version)"
    }
    foreach ($legacyPath in @('node_modules/remotion', 'node_modules/@remotion')) {
        if (Test-Path -LiteralPath (Join-Path $stage $legacyPath)) { throw "Le paquet contient encore la dépendance Remotion supprimée : $legacyPath" }
    }

    $buildTargetRoot = if ($env:CARGO_TARGET_DIR) { [IO.Path]::GetFullPath($env:CARGO_TARGET_DIR) } else { Join-Path $desktopRoot 'target' }
    $releaseBinary = Join-Path $buildTargetRoot 'release/track-content-desktop.exe'
    $cargoStdout = Join-Path $outputFull 'cargo.stdout.txt'
    $cargoStderr = Join-Path $outputFull 'cargo.stderr.txt'
    $rustupCommand = Get-Command rustup.exe -ErrorAction SilentlyContinue
    $cargoPath = $null
    if ($rustupCommand) {
        $toolchainCargo = @(& $rustupCommand.Source which cargo 2>$null)
        if ($LASTEXITCODE -eq 0 -and $toolchainCargo.Count -gt 0) {
            $candidateCargo = $toolchainCargo[-1].ToString().Trim()
            if (Test-Path -LiteralPath $candidateCargo -PathType Leaf) { $cargoPath = $candidateCargo }
        }
    }
    if (-not $cargoPath) { $cargoPath = (Get-Command cargo.exe -ErrorAction Stop).Source }
    # Compile the same immutable source snapshot that is shipped. Building from
    # the live checkout can otherwise mix later edits with staged dependencies.
    $cargoArguments = @('build', '--release', '--locked', '--jobs', [string]$cpuThreads, '--target-dir', ('"' + $buildTargetRoot + '"'), '--manifest-path', ('"' + (Join-Path $stage 'native/track-content-desktop/Cargo.toml') + '"'))
    Write-Output "Compilation Cargo Release avec $cpuThreads processeurs logiques; les journaux sont conservés dans le dossier de sortie."
    $cargoExitCode = Invoke-PackageProcess -FilePath $cargoPath -Arguments $cargoArguments -WorkingDirectory $repoRoot -StdoutPath $cargoStdout -StderrPath $cargoStderr
    $cargoOutput = @()
    if (Test-Path -LiteralPath $cargoStdout -PathType Leaf) { $cargoOutput += Get-Content -LiteralPath $cargoStdout }
    if (Test-Path -LiteralPath $cargoStderr -PathType Leaf) { $cargoOutput += Get-Content -LiteralPath $cargoStderr }
    if ($cargoExitCode -ne 0) {
        $cargoTail = $cargoOutput | Select-Object -Last 40
        throw "Compilation Release du binaire natif échouée (code $cargoExitCode) : $($cargoTail -join ' ')"
    }
    if (-not (Test-Path -LiteralPath $releaseBinary -PathType Leaf)) {
        throw "Cargo a réussi mais le binaire Release est absent : $releaseBinary"
    }
    Write-Output 'Compilation Release réussie; journaux conservés hors du paquet.'
    $launcher = 'native/track-content-desktop/track-content-desktop.exe'
    $launcherPath = Join-Path $stage $launcher
    New-Item -ItemType Directory -Path (Split-Path $launcherPath) -Force | Out-Null
    Copy-Item -LiteralPath $releaseBinary -Destination $launcherPath
    Write-Output 'Binaire Release copié dans le staging.'
    $releaseHash = (Get-FileHash -LiteralPath $releaseBinary -Algorithm SHA256).Hash
    $stagedLauncherHash = (Get-FileHash -LiteralPath $launcherPath -Algorithm SHA256).Hash
    if ($releaseHash -ne $stagedLauncherHash) { throw 'Le binaire Release copié dans le paquet ne correspond pas au binaire compilé.' }

    $criticalFiles = @(
        $launcher,
        'runtime/node.exe', 'runtime/bun.exe', 'runtime/ffmpeg.exe', 'runtime/ffprobe.exe', 'runtime/python/python.exe', 'runtime/runtime-provenance.json',
        'runtime/cef/154.0.34/track-content-browser.exe', 'runtime/cef/154.0.34/track-content-browser.dll',
        'runtime/cef/154.0.34/libcef.dll', 'runtime/cef/154.0.34/icudtl.dat', 'runtime/cef/154.0.34/resources.pak',
        'runtime/cef/154.0.34/runtime.json', 'runtime/cef/154.0.34/CREDITS.html', 'runtime/cef/154.0.34/locales/en-US.pak',
        'native/track-content-desktop/script-bridge.mjs',
        'native/track-content-desktop/agent-control.mjs',
        'native/track-content-desktop/agent-control/core.mjs',
        'native/track-content-desktop/agent-control/cdp.mjs',
        'native/track-content-desktop/docs/agent-first/live-control.md',
        'native/track-content-desktop/schemas/desktop-command.v1.schema.json',
        'native/track-content-desktop/resource-supervisor.mjs',
        'native/track-content-desktop/sites-resource-supervisor.mjs',
        'native/track-content-desktop/docs/sites-integration.md',
        'native/track-content-desktop/docs/agent-first-cli.md',
        'native/track-content-desktop/packaging/Install-TrackContentDesktop.ps1',
        'native/track-content-desktop/packaging/Uninstall-TrackContentDesktop.ps1',
        'native/track-content-desktop/packaging/README.md',
        'native/track-content-desktop/packaging/test-project-dossier-create.test.mjs',
        'Install-TrackContentDesktop.ps1',
        'Uninstall-TrackContentDesktop.ps1',
        'INSTALL-README.md',
        'native/track-content-desktop/resources/motion-template-catalog.v1.json',
        'native/track-content-desktop/schemas/capcut-voice-sync-request.v1.schema.json',
        'native/track-content-desktop/schemas/agent-context.v1.schema.json',
          'native/track-content-desktop/schemas/agent-artifact-text.v1.schema.json',
        'native/track-content-desktop/schemas/agent-projects.v1.schema.json',
        'native/track-content-desktop/schemas/agent-history-pages.v1.schema.json',
        'native/track-content-desktop/schemas/agent-next-task.v1.schema.json',
        'native/track-content-desktop/schemas/agent-run-summary.v1.schema.json',
        'native/track-content-desktop/schemas/agent-task-accepted.v1.schema.json',
        'native/track-content-desktop/schemas/agent-cli-error.v1.schema.json',
        'native/track-content-desktop/schemas/voice-tts-request.v1.schema.json',
        'native/track-content-desktop/schemas/voice-tts-batch-request.v2.schema.json',
        'tools/agent-script-registry.mjs',
        'tools/studio-composition-render.mjs',
        'tools/studio-hyperframes-composition-render.mjs',
        'tools/studio-hyperframes-scene.mjs',
        'tools/studio-hyperframes-audio.mjs',
        'tools/studio-composition-render-browser.mjs',
        'tools/studio-composition-render-client.js',
        'tools/studio-composition-render-page.html',
        'tools/canvas-desktop-browser.mjs',
        'tools/hyperframes-native-runner.mjs',
        'tools/hyperframes-project.mjs',
        'tools/render-dimensions.mjs',
        'tools/render-duration.mjs',
        'tools/desktop-data-root.mjs',
        'tools/hyperframes-render-resources.mjs',
        'tools/resource-scheduler.mjs',
        'tools/local-process.mjs',
        'native/track-content-desktop/renderer-runtime/package.json',
        'native/track-content-desktop/renderer-runtime/package-lock.json',
        'native/track-content-desktop/renderer-runtime/pixi-entry.js',
        'native/track-content-desktop/renderer-runtime/build.mjs',
        'native/track-content-desktop/src/editing_studio/pixi-studio.bundle.js',
        'native/track-content-desktop/src/editing_studio/composition-renderer.js',
        'native/track-content-desktop/src/editing_studio/creative-motion-renderer.js',
        'native/track-content-desktop/src/editing_studio/player.html',
        'native/track-content-desktop/resources/editing-studio/text-audio-creative-catalog.json',
        'tools/project-dossier-manager.mjs',
        'tools/project-dossier-desktop-runner.mjs',
        'tools/motion-template-desktop-runner.mjs',
        'tools/capcut-control-native-runner.mjs',
        'tools/capcut-control-native-service.mjs',
        'tools/capcut-caption-conversion-service.mjs',
        'tools/capcut-caption-native-runner.mjs',
        'tools/capcut-voice-sync-native-service.mjs',
        'tools/capcut-compilation-service.mjs',
        'tools/capcut-compilation-native-runner.mjs',
        'tools/capcut-frame-animation-service.mjs',
        'tools/capcut-frame-animation-native-runner.mjs',
        'tools/capcut-comparison-service.mjs',
        'tools/capcut-comparison-native-runner.mjs',
        'tools/capcut-visual-variation-service.mjs',
        'tools/capcut-visual-variation-native-runner.mjs',
        'tools/ffmpeg-capabilities.mjs',
        'tools/capcut-append-transaction-service.mjs',
        'tools/capcut-control-service.mjs',
        'tools/capcut-project-service.mjs',
        'tools/speech-removal-server.mjs', 'tools/speech-composition-runner.mjs', 'tools/speech-composition-analysis.mjs',
        'tools/speech-detection.mjs', 'tools/visual-human-detection.mjs', 'tools/visual-human-detection.py', 'tools/models/yolov8n.onnx',
        'tools/capcut_split.py', 'tools/capcut_adapters.py', 'tools/tts-voice-catalog.mjs',
        'native/track-content-desktop/packaging/test-capcut-append-runtime.mjs',
        'native/track-content-desktop/packaging/test-speech-separation-runtime.mjs',
        'native/track-content-desktop/packaging/test-hyperframes-render.test.mjs',
        'native/track-content-desktop/packaging/test-runtime-package.ps1',
        'native/track-content-desktop/packaging/test-whisper-runtime.test.mjs',
        'models/models-provenance.json',
        'runtime/hyperframes/node_modules/hyperframes/package.json',
        'runtime/hyperframes/node_modules/hyperframes/dist/cli.js',
        'runtime/hyperframes/chrome/chrome-headless-shell.exe'
    )
    $entrypointListText = & $node (Join-Path $desktopRoot 'packaging/agent-script-package-audit.mjs') --paths
    if ($LASTEXITCODE -ne 0) { throw 'Agent script entrypoint audit failed.' }
    $entrypointList = ($entrypointListText -join "`n") | ConvertFrom-Json
    if ($entrypointList.schemaVersion -ne 1 -or $entrypointList.registeredScripts -lt 1 -or $entrypointList.files.Count -lt 1) {
        throw 'Agent script entrypoint audit failed.'
    }
    $whisperCriticalFiles = @($whisperFiles + @($whisperCpuLibraries | ForEach-Object Name) | ForEach-Object { "tools/whisper/Release/$_" })
    $criticalFiles = @($criticalFiles + $embeddedBuildAssets + @($modelFiles | ForEach-Object path) + $whisperCriticalFiles + $runtimeValidationTests + @($entrypointList.files) + 'native/track-content-desktop/packaging/agent-script-package-audit.mjs' | Select-Object -Unique)
    $manifestFiles = foreach ($relative in $criticalFiles) {
        $path = Join-Path $stage $relative
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Fichier d'application requis absent : $relative" }
        @{ path = $relative; sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() }
    }
    @{ schemaVersion = 1; version = $version; launcher = $launcher; files = @($manifestFiles) } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $stage 'desktop-package.json') -Encoding utf8
    Write-Output "Manifeste écrit : $($manifestFiles.Count) empreinte(s) critique(s)."
    $entrypointAuditPath = Join-Path $stage 'native/track-content-desktop/packaging/agent-script-package-audit.mjs'
    $entrypointAuditText = & $node $entrypointAuditPath --verify $stage
    if ($LASTEXITCODE -ne 0) { throw 'Agent script entrypoint audit failed.' }
    $entrypointAudit = ($entrypointAuditText -join "`n") | ConvertFrom-Json
    if ($entrypointAudit.failures.Count -ne 0 -or $entrypointAudit.verifiedFiles -ne $entrypointAudit.referencedFiles) {
        throw 'Agent script entrypoint audit failed.'
    }
    Write-Output "Points d’entrée agents vérifiés : $($entrypointAudit.registeredScripts) scripts, $($entrypointAudit.verifiedFiles) fichiers présents et hachés."

    Write-Output 'Vérification des points de réanalyse dans le staging.'
    $reparsePoints = Get-ChildItem -LiteralPath $stage -Force -Recurse | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }
    if ($reparsePoints) { throw "Le paquet contient des jonctions/liens non portables : $($reparsePoints[0].FullName)" }
    Write-Output "Aucun point de réanalyse détecté; création de l’archive ZIP."
    $archiveStdout = Join-Path $outputFull 'archive.stdout.txt'
    $archiveStderr = Join-Path $outputFull 'archive.stderr.txt'
    $sevenZip = Get-Command 7z.exe -ErrorAction SilentlyContinue
    if ($sevenZip) {
        $archiveArguments = @('a', '-tzip', '-mx=1', ("-mmt=$cpuThreads"), '-y', ('"' + $archivePath + '"'), '.\*', '-r')
        $archiveExitCode = Invoke-PackageProcess -FilePath $sevenZip.Source `
            -Arguments $archiveArguments -WorkingDirectory $stage -StdoutPath $archiveStdout -StderrPath $archiveStderr -TimeoutSeconds 3600
        if ($archiveExitCode -ne 0 -or -not (Test-Path -LiteralPath $archivePath -PathType Leaf)) { throw 'Échec de la création du ZIP avec 7-Zip; consulter archive.stderr.txt.' }
        $archiveTestExitCode = Invoke-PackageProcess -FilePath $sevenZip.Source `
            -Arguments @('t', ('"' + $archivePath + '"')) -WorkingDirectory $stage `
            -StdoutPath (Join-Path $outputFull 'archive-test.stdout.txt') -StderrPath (Join-Path $outputFull 'archive-test.stderr.txt') -TimeoutSeconds 3600
        if ($archiveTestExitCode -ne 0) { throw 'Le contrôle CRC 7-Zip du ZIP a échoué; consulter archive-test.stderr.txt.' }
        Write-Output 'ZIP créé et contrôle CRC 7-Zip réussi.'
    } else {
        $tarExitCode = Invoke-PackageProcess -FilePath (Get-Command tar.exe -ErrorAction Stop).Source `
            -Arguments @('-a', '-c', '-f', ('"' + $archivePath + '"'), '-C', ('"' + $stage + '"'), '.') `
            -WorkingDirectory $repoRoot -StdoutPath $archiveStdout -StderrPath $archiveStderr -TimeoutSeconds 7200
        if ($tarExitCode -ne 0 -or -not (Test-Path -LiteralPath $archivePath -PathType Leaf)) { throw 'Échec de la création du ZIP avec tar.exe; consulter archive.stderr.txt.' }
        Write-Output 'ZIP créé avec le fallback tar.exe.'
    }
    Write-Output 'Archive ZIP créée.'
    Move-Item -LiteralPath $stage -Destination $finalPackage
    Write-Output "Archive construite et CRC vérifié; smoke d’installation requis avant de qualifier le paquet de prêt : $archivePath"
    Write-Output "Taille du paquet : $([math]::Round((Get-Item $archivePath).Length / 1MB, 1)) Mio"
} catch {
    Write-Warning "Assemblage interrompu; diagnostic et sortie partielle conservés : $outputFull"
    throw
} finally {
    if ($buildLock) { $buildLock.Dispose() }
}
