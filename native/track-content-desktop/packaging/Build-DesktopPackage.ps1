[CmdletBinding()]
param(
    [string] $RuntimeRoot,
    [string] $OutputRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$desktopRoot = Split-Path -Parent $PSScriptRoot
$repoRoot = (Resolve-Path (Join-Path $desktopRoot '..\..')).Path
if ([string]::IsNullOrWhiteSpace($RuntimeRoot)) { $RuntimeRoot = Join-Path $desktopRoot 'runtime' }
if ([string]::IsNullOrWhiteSpace($OutputRoot)) { $OutputRoot = Join-Path $desktopRoot 'dist' }
$runtime = (Resolve-Path -LiteralPath $RuntimeRoot -ErrorAction SilentlyContinue)
if (-not $runtime) { throw "Runtime autonome absent : $RuntimeRoot. L'assembleur ne télécharge aucun moteur." }
$runtime = $runtime.Path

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
$pythonCheck = & $python -c 'import vtracer, PIL; print(PIL.__version__)' 2>&1
if ($LASTEXITCODE -ne 0 -or ($pythonCheck -join "`n") -notmatch '\b\d+\.\d+\.\d+\b') { throw "Le runtime Python doit importer vtracer et Pillow : $($pythonCheck -join ' ')" }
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
if ((Test-Path -LiteralPath $finalPackage) -or (Test-Path -LiteralPath $archivePath)) { throw "La sortie existe déjà; choisis un autre OutputRoot : $finalPackage" }
$stage = Join-Path $outputFull ('.staging-' + [guid]::NewGuid().ToString('N'))

function Copy-Tree([string] $Source, [string] $Destination, [string[]] $ExcludeDirectories = @()) {
    $arguments = @($Source, $Destination, '/E', '/COPY:DAT', '/R:1', '/W:1', '/NP', '/NFL', '/NDL', '/NJH', '/NJS')
    if ($ExcludeDirectories.Count -gt 0) { $arguments += @('/XD') + $ExcludeDirectories }
    & robocopy.exe @arguments | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copie robocopy échouée ($LASTEXITCODE) : $Source" }
}

try {
    New-Item -ItemType Directory -Path $stage | Out-Null
    Copy-Tree (Join-Path $repoRoot 'tools') (Join-Path $stage 'tools')
    Copy-Tree (Join-Path $repoRoot 'remotion') (Join-Path $stage 'remotion')
    Copy-Tree (Join-Path $repoRoot 'app/domain') (Join-Path $stage 'app/domain')
    $staleRuntimeStages = @(Get-ChildItem -LiteralPath $desktopRoot -Directory -Force |
        Where-Object { $_.Name -like 'runtime.staging-*' -or $_.Name -like 'runtime.backup-*' } |
        ForEach-Object { $_.FullName })
    $previousPackageOutputs = @(Get-ChildItem -LiteralPath $desktopRoot -Directory -Force |
        Where-Object { $_.Name -like 'dist-*' } |
        ForEach-Object { $_.FullName })
    $excludedDesktopDirectories = @(
        (Join-Path $desktopRoot 'target'),
        (Join-Path $desktopRoot 'benchmark-results'),
        (Join-Path $desktopRoot 'dist'),
        $runtime,
        $outputFull
    ) + $staleRuntimeStages + $previousPackageOutputs
    Copy-Tree $desktopRoot (Join-Path $stage 'native/track-content-desktop') $excludedDesktopDirectories
    $runtimeDestination = Join-Path $stage 'runtime'
    New-Item -ItemType Directory -Path $runtimeDestination -Force | Out-Null
    foreach ($runtimeFile in @('node.exe', 'bun.exe', 'ffmpeg.exe', 'ffprobe.exe')) {
        Copy-Item -LiteralPath (Join-Path $runtime $runtimeFile) -Destination $runtimeDestination
    }
    Copy-Tree (Join-Path $runtime 'python') (Join-Path $runtimeDestination 'python')
    Copy-Item -LiteralPath (Join-Path $runtime 'runtime-provenance.json') -Destination $runtimeDestination
    $resourceDestination = Join-Path $stage 'resources'
    Copy-Tree (Join-Path $desktopRoot 'resources') $resourceDestination
    Copy-Tree (Join-Path $runtime 'hyperframes') (Join-Path $runtimeDestination 'hyperframes')
    & $node (Join-Path $desktopRoot 'packaging/hyperframes-runtime/patch-offline-fonts.mjs') (Join-Path $runtimeDestination 'hyperframes/node_modules/hyperframes')
    if ($LASTEXITCODE -ne 0) { throw 'Le correctif déterministe des polices HyperFrames a échoué.' }
    $hyperframesCli = Get-Content -LiteralPath (Join-Path $runtimeDestination 'hyperframes/node_modules/hyperframes/dist/cli.js') -Raw
    if ($hyperframesCli -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1') { throw 'HyperFrames incomplet pour le fonctionnement hors ligne.' }
    Copy-Item -LiteralPath (Join-Path $repoRoot 'package.json') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $repoRoot 'pnpm-lock.yaml') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Install-TrackContentDesktop.ps1') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Uninstall-TrackContentDesktop.ps1') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'README.md') -Destination (Join-Path $stage 'INSTALL-README.md')

    Push-Location $stage
    try {
        & $pnpm.Source install --offline --frozen-lockfile --node-linker=hoisted --ignore-scripts --ignore-workspace
        if ($LASTEXITCODE -ne 0) { throw 'Installation pnpm hors ligne échouée; le réseau reste désactivé.' }
    } finally { Pop-Location }

    $manifestModules = @(
        @{ path = 'node_modules/svgo/package.json'; expected = '^4\.' },
        @{ path = 'node_modules/@remotion/bundler/package.json'; expected = '^4\.0\.524$' },
        @{ path = 'node_modules/@remotion/renderer/package.json'; expected = '^4\.0\.524$' }
    )
    foreach ($module in $manifestModules) {
        $modulePath = Join-Path $stage $module.path
        if (-not (Test-Path -LiteralPath $modulePath -PathType Leaf)) { throw "Dépendance Node absente après pnpm install : $($module.path)" }
        $moduleInfo = Get-Content -LiteralPath $modulePath -Raw | ConvertFrom-Json
        if ($moduleInfo.version -notmatch $module.expected) { throw "Version incompatible pour $($module.path) : $($moduleInfo.version)" }
    }

    $releaseBinary = Join-Path $desktopRoot 'target/release/track-content-desktop.exe'
    $cargoStdout = Join-Path $stage 'cargo.stdout.txt'
    $cargoStderr = Join-Path $stage 'cargo.stderr.txt'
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
    $cargoArguments = @('build', '--release', '--locked', '--jobs', [string]$cpuThreads, '--manifest-path', ('"' + (Join-Path $desktopRoot 'Cargo.toml') + '"'))
    $cargoProcess = Start-Process -FilePath $cargoPath -ArgumentList $cargoArguments -WorkingDirectory $repoRoot -NoNewWindow -Wait -PassThru -RedirectStandardOutput $cargoStdout -RedirectStandardError $cargoStderr
    $cargoExitCode = $cargoProcess.ExitCode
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
    Remove-Item -LiteralPath $cargoStdout,$cargoStderr -Force -ErrorAction SilentlyContinue
    $launcher = 'native/track-content-desktop/track-content-desktop.exe'
    $launcherPath = Join-Path $stage $launcher
    New-Item -ItemType Directory -Path (Split-Path $launcherPath) -Force | Out-Null
    Copy-Item -LiteralPath $releaseBinary -Destination $launcherPath
    $releaseHash = (Get-FileHash -LiteralPath $releaseBinary -Algorithm SHA256).Hash
    $stagedLauncherHash = (Get-FileHash -LiteralPath $launcherPath -Algorithm SHA256).Hash
    if ($releaseHash -ne $stagedLauncherHash) { throw 'Le binaire Release copié dans le paquet ne correspond pas au binaire compilé.' }

    $criticalFiles = @(
        $launcher,
        'runtime/node.exe', 'runtime/bun.exe', 'runtime/ffmpeg.exe', 'runtime/ffprobe.exe', 'runtime/python/python.exe', 'runtime/runtime-provenance.json',
        'native/track-content-desktop/script-bridge.mjs',
        'native/track-content-desktop/resource-supervisor.mjs',
        'tools/agent-script-registry.mjs',
        'tools/capcut-control-native-runner.mjs',
        'tools/capcut-control-native-service.mjs',
        'tools/capcut-control-service.mjs',
        'tools/capcut-project-service.mjs',
        'runtime/hyperframes/node_modules/hyperframes/dist/cli.js',
        'runtime/hyperframes/chrome/chrome-headless-shell.exe'
    )
    $manifestFiles = foreach ($relative in $criticalFiles) {
        $path = Join-Path $stage $relative
        if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Fichier d'application requis absent : $relative" }
        @{ path = $relative; sha256 = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant() }
    }
    @{ schemaVersion = 1; version = $version; launcher = $launcher; files = @($manifestFiles) } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $stage 'desktop-package.json') -Encoding utf8

    $reparsePoints = Get-ChildItem -LiteralPath $stage -Force -Recurse | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }
    if ($reparsePoints) { throw "Le paquet contient des jonctions/liens non portables : $($reparsePoints[0].FullName)" }
    & tar.exe -a -c -f $archivePath -C $stage .
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $archivePath -PathType Leaf)) { throw 'Échec de la création du fichier ZIP.' }
    Move-Item -LiteralPath $stage -Destination $finalPackage
    Write-Output "Paquet prêt : $archivePath"
    Write-Output "Taille du paquet : $([math]::Round((Get-Item $archivePath).Length / 1MB, 1)) Mio"
} catch {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    if (Test-Path -LiteralPath $archivePath) { Remove-Item -LiteralPath $archivePath -Force }
    throw
}
