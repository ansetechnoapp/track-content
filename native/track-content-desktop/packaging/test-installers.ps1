$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$packagingRoot = $PSScriptRoot
$tempRoot = Join-Path ([IO.Path]::GetTempPath()) ('track-content-installer-test-' + [guid]::NewGuid().ToString('N'))
$packageRoot = Join-Path $tempRoot 'package'
$localAppDataRoot = Join-Path $tempRoot 'LocalAppData'
$roamingRoot = Join-Path $tempRoot 'Roaming'
$launcher = 'native/track-content-desktop/track-content-desktop.exe'
$launcherPath = Join-Path $packageRoot $launcher
$shortcutPath = Join-Path $roamingRoot 'Microsoft/Windows/Start Menu/Programs/Track Content Desktop.lnk'
$dataSentinel = Join-Path $localAppDataRoot 'TrackContent/Desktop/keep-me.txt'
try {
    New-Item -ItemType Directory -Path (Split-Path $launcherPath) -Force | Out-Null
    New-Item -ItemType Directory -Path $roamingRoot -Force | Out-Null
    $env:APPDATA = $roamingRoot
    Set-Content -LiteralPath $launcherPath -Value 'first build' -NoNewline
    $hash = (Get-FileHash -LiteralPath $launcherPath -Algorithm SHA256).Hash.ToLowerInvariant()
    @{ schemaVersion = 1; launcher = $launcher; files = @(@{ path = $launcher; sha256 = $hash }) } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $packageRoot 'desktop-package.json') -Encoding utf8

    & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot
    $installedLauncher = Join-Path $localAppDataRoot "Programs/Track Content Desktop/$launcher"
    if (-not (Test-Path -LiteralPath $installedLauncher)) { throw 'Le lanceur manque après installation.' }
    if (-not (Test-Path -LiteralPath $shortcutPath)) { throw 'Le raccourci du menu Démarrer manque après installation.' }
    New-Item -ItemType Directory -Path (Split-Path $dataSentinel) -Force | Out-Null
    Set-Content -LiteralPath $dataSentinel -Value 'user data' -NoNewline

    Set-Content -LiteralPath $launcherPath -Value 'tampered package' -NoNewline
    try {
        & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot -SkipShortcut
        throw 'Le paquet modifié aurait dû être refusé.'
    } catch {
        if ($_.Exception.Message -notmatch 'Empreinte incorrecte') { throw }
    }
    if ((Get-Content -LiteralPath $installedLauncher -Raw) -ne 'first build') { throw 'Un paquet invalide a modifié le binaire installé.' }

    Set-Content -LiteralPath $launcherPath -Value 'second build' -NoNewline
    $hash = (Get-FileHash -LiteralPath $launcherPath -Algorithm SHA256).Hash.ToLowerInvariant()
    @{ schemaVersion = 1; launcher = $launcher; files = @(@{ path = $launcher; sha256 = $hash }) } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $packageRoot 'desktop-package.json') -Encoding utf8
    & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot -SkipShortcut
    if ((Get-Content -LiteralPath $installedLauncher -Raw) -ne 'second build') { throw 'La version installée ne correspond pas au nouveau paquet.' }
    if (-not (Test-Path -LiteralPath $dataSentinel)) { throw 'La mise à jour a supprimé les données utilisateur.' }

    $env:APPDATA = $roamingRoot
    & (Join-Path $packagingRoot 'Uninstall-TrackContentDesktop.ps1') -LocalAppDataRoot $localAppDataRoot
    if (Test-Path -LiteralPath (Join-Path $localAppDataRoot 'Programs/Track Content Desktop')) { throw 'La désinstallation a laissé le dossier applicatif.' }
    if (Test-Path -LiteralPath $shortcutPath) { throw 'La désinstallation a laissé le raccourci du menu Démarrer.' }
    if (-not (Test-Path -LiteralPath $dataSentinel)) { throw 'La désinstallation a supprimé les données utilisateur.' }
    Write-Output 'Installateur vérifié : raccourci, installation, mise à jour et désinstallation préservent les données.'
} finally {
    if (Test-Path -LiteralPath $tempRoot) { Remove-Item -LiteralPath $tempRoot -Recurse -Force }
}
