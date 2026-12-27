# Closed local development launcher repair; no arbitrary executable or shell input.
$ErrorActionPreference = 'Stop'
$repository = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$reportRoot = Join-Path $repository 'work/desktop-project-validation'
trap {
  [PSCustomObject]@{Error=$_.Exception.Message;CompletedAt=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $reportRoot 'start-menu-physical-error.json') -Encoding utf8
  exit 1
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class TrackContentPackageIdentity {
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)]
  public static extern int GetCurrentPackageFullName(ref uint length, System.Text.StringBuilder name);
}
'@
$identityLength = [uint32]0
$identityStatus = [TrackContentPackageIdentity]::GetCurrentPackageFullName([ref]$identityLength, $null)
if ($identityStatus -ne 15700) { throw 'Ce helper doit etre lance par Windows hors du contexte AppX pour reparer le raccourci reel.' }
$repository = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../../..'))
$desktopRel = if (Test-Path -LiteralPath (Join-Path $repository 'backend/desktop/Cargo.toml')) { 'backend/desktop' } else { 'native/track-content-desktop' }
$binary = Join-Path $repository "$desktopRel/target/debug/track-content-desktop.exe"
if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw 'Le binaire source corrige est absent.' }
$shortcutPath = Join-Path $env:APPDATA 'Microsoft/Windows/Start Menu/Programs/Track Content Desktop.lnk'
$shell = New-Object -ComObject WScript.Shell
$shortcut = $shell.CreateShortcut($shortcutPath)
$currentTarget = if ($shortcut.TargetPath) { [System.IO.Path]::GetFullPath($shortcut.TargetPath) } else { '' }
$expectedBinary = [System.IO.Path]::GetFullPath($binary)
$allowedLegacy = @(
  [System.IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/Track Content Desktop/backend/desktop/track-content-desktop.exe')),
  [System.IO.Path]::GetFullPath((Join-Path $env:LOCALAPPDATA 'Programs/Track Content Desktop/native/track-content-desktop/track-content-desktop.exe'))
)
$repoNorm = [System.IO.Path]::GetFullPath($repository).TrimEnd('\')
$agentUpdatePattern = '^' + [regex]::Escape($repoNorm) + '\\(backend\\desktop|native\\track-content-desktop)\\target\\agent-updates\\[^\\]+\\track-content-desktop\.exe$'
$isAllowedTarget = (-not $currentTarget) -or
  ($currentTarget -ieq $expectedBinary) -or
  ($allowedLegacy | Where-Object { $_ -ieq $currentTarget }) -or
  ($currentTarget -imatch $agentUpdatePattern)
if (-not $isAllowedTarget) { throw 'Le raccourci a une cible inattendue; elle est conservee.' }
$reportRoot = Join-Path $repository 'work/desktop-project-validation'
New-Item -ItemType Directory -Force -Path $reportRoot | Out-Null
$backup = Join-Path $reportRoot 'start-menu-physical-before.json'
if (-not (Test-Path -LiteralPath $backup)) {
  [PSCustomObject]@{Target=$shortcut.TargetPath;Arguments=$shortcut.Arguments;WorkingDirectory=$shortcut.WorkingDirectory} | ConvertTo-Json | Set-Content -LiteralPath $backup -Encoding utf8
}
$shortcut.TargetPath = $binary
$shortcut.Arguments = ''
$shortcut.WorkingDirectory = $repository
$shortcut.Description = 'Track Content Desktop -- registre canonique et creation agents'
$shortcut.Save()
$verified = $shell.CreateShortcut($shortcutPath)
if ($verified.TargetPath -ne $binary) { throw 'La relecture du raccourci physique ne confirme pas le binaire.' }
[PSCustomObject]@{PackageContext='unpackaged';Shortcut=$shortcutPath;VerifiedTarget=$verified.TargetPath;BinarySha256=(Get-FileHash -LiteralPath $binary -Algorithm SHA256).Hash;CompletedAt=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $reportRoot 'start-menu-physical-verified.json') -Encoding utf8
$projectsJson = (& $binary --compact projects list | Out-String).Trim()
if ($LASTEXITCODE -ne 0) { throw 'Le binaire Windows normal ne retourne pas la liste des projets.' }
$projects = $projectsJson | ConvertFrom-Json
$canonicalFolders = @(Get-ChildItem -LiteralPath (Join-Path $repository 'project') -Directory | Where-Object { $_.Name -match '^\d{8,}$' })
if ($projects.total -ne $canonicalFolders.Count -or -not $projects.synchronization.verified) { throw 'Le registre Windows normal ne confirme pas les projets canoniques.' }
foreach ($folder in $canonicalFolders) {
  if (-not ($projects.projects | Where-Object { $_.folder_id -eq $folder.Name })) { throw 'Un dossier canonique manque dans la liste Windows normale.' }
}
[PSCustomObject]@{PackageContext='unpackaged';Binary=$binary;Total=$projects.total;Active=$projects.active;Archived=$projects.archived;Synchronization=$projects.synchronization;FolderIds=@($projects.projects | ForEach-Object { $_.folder_id });CompletedAt=[DateTime]::UtcNow.ToString('o')} | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $reportRoot 'projects-unpackaged-verified.json') -Encoding utf8
