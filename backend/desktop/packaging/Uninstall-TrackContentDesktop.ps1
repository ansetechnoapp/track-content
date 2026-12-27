[CmdletBinding()]
param([string] $LocalAppDataRoot = $env:LOCALAPPDATA)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
foreach ($moduleName in @('Microsoft.PowerShell.Utility', 'Microsoft.PowerShell.Management', 'CimCmdlets')) {
    $moduleManifest = Join-Path $PSHOME "Modules/$moduleName/$moduleName.psd1"
    if (Test-Path -LiteralPath $moduleManifest -PathType Leaf) {
        Import-Module -Name $moduleManifest -Force -ErrorAction Stop
    } else {
        throw "Module Windows PowerShell requis absent : $moduleName"
    }
}

function Get-RunningInstallProcesses([string] $InstallRoot) {
    $fullRoot = [IO.Path]::GetFullPath($InstallRoot).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    try {
        $processes = @(Get-CimInstance -ClassName Win32_Process -ErrorAction Stop)
    } catch {
        throw "Impossible de verifier les processus avant la desinstallation; operation annulee par securite : $($_.Exception.Message)"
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
    throw "Track Content Desktop est encore ouvert depuis le dossier a desinstaller :`n$details`nFerme l'application puis relance la desinstallation. Aucun fichier n'a ete supprime."
}

if ([string]::IsNullOrWhiteSpace($LocalAppDataRoot) -or -not [IO.Path]::IsPathRooted($LocalAppDataRoot)) {
    throw 'LOCALAPPDATA doit designer un dossier absolu du compte courant.'
}
if ([string]::IsNullOrWhiteSpace($env:USERPROFILE) -or -not [IO.Path]::IsPathRooted($env:USERPROFILE)) {
    throw 'USERPROFILE doit designer le dossier absolu du profil courant pour localiser les donnees Desktop conservees.'
}
$dataRoot = Join-Path $env:USERPROFILE '.track-content\TrackContent\Desktop'
$programsRoot = [IO.Path]::GetFullPath((Join-Path $LocalAppDataRoot 'Programs'))
$installRoot = [IO.Path]::GetFullPath((Join-Path $programsRoot 'Track Content Desktop'))
if (-not $installRoot.StartsWith($programsRoot.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Chemin de desinstallation hors du dossier Programs du compte courant.'
}
Assert-NoRunningInstallProcesses $installRoot
$item = Get-Item -LiteralPath $installRoot -Force -ErrorAction SilentlyContinue
if ($item) {
    if ($item.LinkType) { throw 'Le dossier cible est un lien; suppression refusee.' }
    Remove-Item -LiteralPath $installRoot -Recurse -Force
}
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Track Content Desktop.lnk'
if (Test-Path -LiteralPath $shortcut -PathType Leaf) { Remove-Item -LiteralPath $shortcut -Force }
Write-Output "Application desinstallee. Donnees conservees : $dataRoot"
