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
foreach ($moduleName in @('Microsoft.PowerShell.Utility', 'Microsoft.PowerShell.Management', 'CimCmdlets')) {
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
        throw "Chemin hors du dossier autorise : $fullCandidate"
    }
    return $fullCandidate
}

function Set-CefRuntimeSandboxReadAccess([string] $PackageStage) {
    $cefRuntime = Assert-ContainedPath $PackageStage (Join-Path $PackageStage 'runtime\cef\154.0.34')
    $helper = Join-Path $cefRuntime 'track-content-browser.exe'
    if (-not (Test-Path -LiteralPath $helper -PathType Leaf)) {
        throw 'Le composant bootstrap CEF manque avant la preparation de son acces sandbox.'
    }
    $icacls = Join-Path $env:SystemRoot 'System32\icacls.exe'
    $ace = '*S-1-15-2-2:(OI)(CI)(RX)'
    & $icacls $cefRuntime /grant $ace /T /Q | Out-Null
    if ($LASTEXITCODE -ne 0) { throw 'Impossible de preparer les droits de lecture/execution du runtime CEF pour son sandbox LPAC.' }
    $helperAcl = & $icacls $helper 2>&1
    if ($LASTEXITCODE -ne 0 -or ($helperAcl -join "`n") -notmatch '(?:\*?S-1-15-2-2|ALL RESTRICTED APPLICATION PACKAGES).*?(?:\(I\))?\(RX\)') {
        throw 'Les droits LPAC en lecture/execution du bootstrap CEF ne sont pas verifies.'
    }
}

function Get-RunningInstallProcesses([string] $InstallRoot) {
    $fullRoot = [IO.Path]::GetFullPath($InstallRoot).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    try {
        $processes = @(Get-CimInstance -ClassName Win32_Process -ErrorAction Stop)
    } catch {
        throw "Impossible de verifier les processus avant l'installation ou la mise a jour; operation annulee par securite : $($_.Exception.Message)"
    }

    return @($processes | Where-Object {
        $executablePath = [string]$_.ExecutablePath
        if ([string]::IsNullOrWhiteSpace($executablePath)) {
            $false
        } else {
            try {
                $fullExecutablePath = [IO.Path]::GetFullPath($executablePath)
                $fullExecutablePath.StartsWith($fullRoot, [StringComparison]::OrdinalIgnoreCase)
            } catch {
                $false
            }
        }
    })
}

function Assert-NoRunningInstallProcesses([string] $InstallRoot) {
    $runningProcesses = @(Get-RunningInstallProcesses $InstallRoot)
    if ($runningProcesses.Count -eq 0) { return }

    $details = @($runningProcesses | ForEach-Object {
        "PID $($_.ProcessId) -- $($_.ExecutablePath)"
    }) -join [Environment]::NewLine
    throw "Track Content Desktop est encore ouvert depuis le dossier a remplacer :`n$details`nFerme l'application puis relance l'installation ou la mise a jour. Aucun fichier n'a ete modifie."
}

if ([string]::IsNullOrWhiteSpace($LocalAppDataRoot) -or -not [IO.Path]::IsPathRooted($LocalAppDataRoot)) {
    throw 'LOCALAPPDATA doit designer un dossier absolu du compte courant.'
}
if ([string]::IsNullOrWhiteSpace($env:USERPROFILE) -or -not [IO.Path]::IsPathRooted($env:USERPROFILE)) {
    throw 'USERPROFILE doit designer le dossier absolu du profil courant pour le stockage Desktop.'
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
    throw 'Le manifeste doit controler le fichier du lanceur.'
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
$dataRoot = Join-Path $env:USERPROFILE '.track-content\TrackContent\Desktop'
Assert-NoRunningInstallProcesses $installRoot
$fullProgramsRoot = [IO.Path]::GetFullPath($programsRoot).TrimEnd('\') + '\'
if ($fullProgramsRoot.StartsWith($package.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase) -or
    [IO.Path]::GetFullPath($package).Equals([IO.Path]::GetFullPath($programsRoot), [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Le dossier source ne peut pas contenir Programs, cible de cette installation.'
}
$oldInstall = Get-Item -LiteralPath $installRoot -Force -ErrorAction SilentlyContinue
if ($oldInstall -and $oldInstall.LinkType) { throw 'Le dossier installe est un lien; remplacement refuse.' }
New-Item -ItemType Directory -Path $programsRoot -Force | Out-Null
$stage = Join-Path $programsRoot ('.TrackContentDesktop-' + [guid]::NewGuid().ToString('N'))
$backup = Join-Path $programsRoot ('.TrackContentDesktop-backup-' + [guid]::NewGuid().ToString('N'))
$movedOld = $false
try {
    New-Item -ItemType Directory -Path $stage | Out-Null
    $copyArguments = @($package, $stage, '/E', '/COPY:DAT', '/R:1', '/W:1', '/NP', '/NFL', '/NDL', '/NJH', '/NJS', '/XJ', '/SL')
    & robocopy.exe @copyArguments | Out-Null
    if ($LASTEXITCODE -ge 8) { throw "Copie du paquet vers le dossier temporaire echouee (robocopy $LASTEXITCODE)." }
    if (-not (Test-Path -LiteralPath (Join-Path $stage $manifest.launcher) -PathType Leaf)) {
        throw 'Copie du lanceur incomplete.'
    }
    Set-CefRuntimeSandboxReadAccess $stage
    Assert-NoRunningInstallProcesses $installRoot
    New-Item -ItemType Directory -Path $dataRoot -Force | Out-Null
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

Write-Output "Installation terminee : $installRoot"
Write-Output "Donnees conservees separement : $dataRoot"
