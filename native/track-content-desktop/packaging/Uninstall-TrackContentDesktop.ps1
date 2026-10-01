[CmdletBinding()]
param([string] $LocalAppDataRoot = $env:LOCALAPPDATA)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
if ([string]::IsNullOrWhiteSpace($LocalAppDataRoot) -or -not [IO.Path]::IsPathRooted($LocalAppDataRoot)) {
    throw 'LOCALAPPDATA doit désigner un dossier absolu du compte courant.'
}
$programsRoot = [IO.Path]::GetFullPath((Join-Path $LocalAppDataRoot 'Programs'))
$installRoot = [IO.Path]::GetFullPath((Join-Path $programsRoot 'Track Content Desktop'))
if (-not $installRoot.StartsWith($programsRoot.TrimEnd('\') + '\', [StringComparison]::OrdinalIgnoreCase)) {
    throw 'Chemin de désinstallation hors du dossier Programs du compte courant.'
}
$item = Get-Item -LiteralPath $installRoot -Force -ErrorAction SilentlyContinue
if ($item) {
    if ($item.LinkType) { throw 'Le dossier cible est un lien; suppression refusée.' }
    Remove-Item -LiteralPath $installRoot -Recurse -Force
}
$shortcut = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\Track Content Desktop.lnk'
if (Test-Path -LiteralPath $shortcut -PathType Leaf) { Remove-Item -LiteralPath $shortcut -Force }
Write-Output "Application désinstallée. Données conservées : $(Join-Path $LocalAppDataRoot 'TrackContent\Desktop')"
