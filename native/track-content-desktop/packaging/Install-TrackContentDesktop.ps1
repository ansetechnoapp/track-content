[CmdletBinding()]
param(
    [string] $PackageRoot = $PSScriptRoot,
    [string] $LocalAppDataRoot = $env:LOCALAPPDATA,
    [switch] $SkipShortcut
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
# Windows PowerShell may inherit a custom module search path from its host.
# Resolve the inbox modules from this PowerShell installation explicitly so
# hash checks work even when invoked with -NoProfile.
foreach ($moduleName in @('Microsoft.PowerShell.Utility', 'Microsoft.PowerShell.Management')) {
    $moduleManifest = Join-Path $PSHOME "Modules/$moduleName/$moduleName.psd1"
    if (Test-Path -LiteralPath $moduleManifest -PathType Leaf) {
        Import-Module -Name $moduleManifest -Force -ErrorAction Stop
    } else {
        throw "Module Windows PowerShell requis absent : $moduleName"
    }
}

function Assert-ContainedPath([string] $Root, [string] $Candidate) {
    $fullRoot = [IO.Path]::GetFullPath($Root).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $fullCandidate = [IO.Path]::GetFullPath($Candidate)
    if (-not $fullCandidate.StartsWith($fullRoot, [StringComparison]::OrdinalIgnoreCase)) {
        throw "Chemin hors du dossier autorisé : $fullCandidate"
    }
    return $fullCandidate
}

if ([string]::IsNullOrWhiteSpace($LocalAppDataRoot) -or -not [IO.Path]::IsPathRooted($LocalAppDataRoot)) {
    throw 'LOCALAPPDATA doit désigner un dossier absolu du compte courant.'
}
$package = (Resolve-Path -LiteralPath $PackageRoot).Path
$manifestPath = Join-Path $package 'desktop-package.json'
if (-not (Test-Path -LiteralPath $manifestPath -PathType Leaf)) {
    throw "Le manifeste desktop-package.json est absent de $package."
}
$manifest = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
if ($manifest.schemaVersion -ne 1 -or [string]::IsNullOrWhiteSpace([string]$manifest.launcher) -or $manifest.files.Count -lt 1) {
    throw 'Le manifeste du paquet est invalide ou vide.'
}
$launcherManifestEntry = @($manifest.files | Where-Object { $_.path -eq $manifest.launcher })
if ($launcherManifestEntry.Count -ne 1) {
    throw 'Le manifeste doit contrôler le fichier du lanceur.'
}

foreach ($entry in $manifest.files) {
    if ([string]::IsNullOrWhiteSpace([string]$entry.path) -or [string]$entry.path -match '(^[\\/]|(^|[\\/])\.\.([\\/]|$))') {
        throw 'Le manifeste contient un chemin relatif invalide.'
    }
    $file = Assert-ContainedPath $package (Join-Path $package $entry.path)
    if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Fichier requis absent : $($entry.path)" }
    $actualHash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actualHash -ne ([string]$entry.sha256).ToLowerInvariant()) { throw "Empreinte incorrecte : $($entry.path)" }
}

$launcherSource = Assert-ContainedPath $package (Join-Path $package $manifest.launcher)
if (-not (Test-Path -LiteralPath $launcherSource -PathType Leaf)) { throw 'Le binaire de lancement manque au paquet.' }
$programsRoot = Join-Path $LocalAppDataRoot 'Programs'
$installRoot = Join-Path $programsRoot 'Track Content Desktop'
$dataRoot = Join-Path $LocalAppDataRoot 'TrackContent\Desktop'
$fullProgramsRoot = [IO.Path]::GetFullPath($programsRoot).TrimEnd('\') + '\'
if ($fullProgramsRoot.StartsWith($package.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase) -or
    [IO.Path]::GetFullPath($package).Equals([IO.Path]::GetFullPath($programsRoot), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Le dossier source ne peut pas contenir Programs, cible de cette installation.'
}
New-Item -ItemType Directory -Path $programsRoot -Force | Out-Null
New-Item -ItemType Directory -Path $dataRoot -Force | Out-Null

$oldInstall = Get-Item -LiteralPath $installRoot -Force -ErrorAction SilentlyContinue
if ($oldInstall -and $oldInstall.LinkType) { throw 'Le dossier installé est un lien; remplacement refusé.' }
$stage = Join-Path $programsRoot ('.TrackContentDesktop-' + [guid]::NewGuid().ToString('N'))
$backup = Join-Path $programsRoot ('.TrackContentDesktop-backup-' + [guid]::NewGuid().ToString('N'))
$movedOld = $false
try {
    New-Item -ItemType Directory -Path $stage | Out-Null
    $copyArguments = @($package, $stage, '/E', '/COPY:DAT', '/R:1', '/W:1', '/NP', '/NFL', '/NDL', '/NJH', '/NJS', '/XJ', '/SL')
    & robocopy.exe @copyArguments | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copie du paquet vers le dossier temporaire échouée (robocopy $LASTEXITCODE)." }
    if (-not (Test-Path -LiteralPath (Join-Path $stage $manifest.launcher) -PathType Leaf)) {
        throw 'Copie du lanceur incomplète.'
    }
    if (Test-Path -LiteralPath $installRoot) {
        Move-Item -LiteralPath $installRoot -Destination $backup
        $movedOld = $true
    }
    Move-Item -LiteralPath $stage -Destination $installRoot
    if ($movedOld) { Remove-Item -LiteralPath $backup -Recurse -Force }
} catch {
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
    if ($movedOld -and -not (Test-Path -LiteralPath $installRoot) -and (Test-Path -LiteralPath $backup)) {
        Move-Item -LiteralPath $backup -Destination $installRoot
    }
    throw
}

if (-not $SkipShortcut) {
    $startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
    New-Item -ItemType Directory -Path $startMenu -Force | Out-Null
    $shortcutPath = Join-Path $startMenu 'Track Content Desktop.lnk'
    $shell = New-Object -ComObject WScript.Shell
    $shortcut = $shell.CreateShortcut($shortcutPath)
    $shortcut.TargetPath = Join-Path $installRoot $manifest.launcher
    $shortcut.WorkingDirectory = $installRoot
    $shortcut.Description = 'Track Content Desktop'
    $shortcut.Save()
}

Write-Output "Installation terminée : $installRoot"
Write-Output "Données conservées séparément : $dataRoot"
