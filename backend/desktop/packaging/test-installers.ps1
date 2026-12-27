$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$packagingRoot = $PSScriptRoot
$tempRoot = Join-Path ([IO.Path]::GetTempPath()) ('track-content-installer-test-' + [guid]::NewGuid().ToString('N'))
$packageRoot = Join-Path $tempRoot 'package'
$localAppDataRoot = Join-Path $tempRoot 'LocalAppData'
$userProfileRoot = Join-Path $tempRoot 'UserProfile'
$dataRoot = Join-Path $userProfileRoot '.track-content/TrackContent/Desktop'
$legacyDataRoot = Join-Path $localAppDataRoot 'TrackContent/Desktop'
$roamingRoot = Join-Path $tempRoot 'Roaming'
$desktopRel = if ($PSScriptRoot -match '[\\/]backend[\\/]desktop[\\/]packaging$') { 'backend/desktop' } else { 'native/track-content-desktop' }
$launcher = "$desktopRel/track-content-desktop.exe"
$launcherPath = Join-Path $packageRoot $launcher
$shortcutPath = Join-Path $roamingRoot 'Microsoft/Windows/Start Menu/Programs/Track Content Desktop.lnk'
$dataSentinel = Join-Path $dataRoot 'keep-me.txt'
$expectedDataRoot = [IO.Path]::GetFullPath($dataRoot)
$holderProcess = $null
$oldUserProfile = [Environment]::GetEnvironmentVariable('USERPROFILE', 'Process')
$oldAppData = [Environment]::GetEnvironmentVariable('APPDATA', 'Process')
$cimCmdletsManifest = Join-Path $PSHOME 'Modules/CimCmdlets/CimCmdlets.psd1'
if (-not (Test-Path -LiteralPath $cimCmdletsManifest -PathType Leaf)) {
    throw 'Module Windows PowerShell requis absent : CimCmdlets.'
}
Import-Module -Name $cimCmdletsManifest -Force -ErrorAction Stop

function Assert-ProcessGuardFailure([string] $OperationName, [scriptblock] $Action, [int] $ExpectedPid, [string] $ExpectedPath, [int] $HarnessPid) {
    $expectedFullPath = [IO.Path]::GetFullPath($ExpectedPath)
    $returned = $false
    $failureMessage = $null
    try {
        & $Action | Out-Null
        $returned = $true
    } catch {
        $failureMessage = $_.Exception.Message
    }

    if ($returned) { throw "$OperationName aurait du etre refuse pendant que le lanceur installe etait actif." }
    if ($failureMessage -notmatch "(?i)PID\s+$ExpectedPid\b" -or
        $failureMessage.IndexOf($expectedFullPath, [StringComparison]::OrdinalIgnoreCase) -lt 0 -or
        $failureMessage -notmatch '(?i)Ferme l.application puis relance') {
        throw "$OperationName a echoue sans le diagnostic de processus attendu : $failureMessage"
    }
    if ($failureMessage -match "(?i)PID\s+$HarnessPid\b") {
        throw "$OperationName a aussi bloque le PowerShell du harnais, qui s'execute hors du dossier installe."
    }
}

function Assert-InstallerState([string] $InstalledLauncher, [string] $ExpectedLauncher, [string] $DataSentinel, [string] $ExpectedData) {
    if ((Get-Content -LiteralPath $InstalledLauncher -Raw) -ne $ExpectedLauncher) {
        throw 'Un refus de cycle de vie a modifie le lanceur installe.'
    }
    if ((Get-Content -LiteralPath $DataSentinel -Raw) -ne $ExpectedData) {
        throw 'Un refus de cycle de vie a modifie les donnees utilisateur.'
    }
}

try {
    New-Item -ItemType Directory -Path (Split-Path $launcherPath) -Force | Out-Null
    New-Item -ItemType Directory -Path $roamingRoot,$userProfileRoot -Force | Out-Null
    $env:APPDATA = $roamingRoot
    $env:USERPROFILE = $userProfileRoot
    Set-Content -LiteralPath $launcherPath -Value 'first build' -NoNewline
    $hash = (Get-FileHash -LiteralPath $launcherPath -Algorithm SHA256).Hash.ToLowerInvariant()
    @{ schemaVersion = 1; launcher = $launcher; files = @(@{ path = $launcher; sha256 = $hash }) } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $packageRoot 'desktop-package.json') -Encoding utf8

    $initialInstallOutput = (& (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot) -join "`n"
    $installedLauncher = Join-Path $localAppDataRoot "Programs/Track Content Desktop/$launcher"
    if (-not (Test-Path -LiteralPath $installedLauncher)) { throw 'Le lanceur manque apres installation.' }
    if (-not (Test-Path -LiteralPath $shortcutPath)) { throw 'Le raccourci du menu Demarrer manque apres installation.' }
    if ($initialInstallOutput.IndexOf($expectedDataRoot, [StringComparison]::OrdinalIgnoreCase) -lt 0) {
        throw "La sortie de l'installation n'annonce pas le profil Desktop courant."
    }
    if (-not (Test-Path -LiteralPath $dataRoot -PathType Container) -or (Test-Path -LiteralPath $legacyDataRoot)) {
        throw "L'installation n'a pas cree uniquement le profil USERPROFILE canonique."
    }
    New-Item -ItemType Directory -Path (Split-Path $dataSentinel) -Force | Out-Null
    Set-Content -LiteralPath $dataSentinel -Value 'user data' -NoNewline

    Set-Content -LiteralPath $launcherPath -Value 'tampered package' -NoNewline
    try {
        & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot -SkipShortcut
        throw 'Le paquet modifie aurait du etre refuse.'
    } catch {
        if ($_.Exception.Message -notmatch 'Empreinte incorrecte') { throw }
    }
    if ((Get-Content -LiteralPath $installedLauncher -Raw) -ne 'first build') { throw 'Un paquet invalide a modifie le binaire installe.' }

    Set-Content -LiteralPath $launcherPath -Value 'second build' -NoNewline
    $hash = (Get-FileHash -LiteralPath $launcherPath -Algorithm SHA256).Hash.ToLowerInvariant()
    @{ schemaVersion = 1; launcher = $launcher; files = @(@{ path = $launcher; sha256 = $hash }) } |
        ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $packageRoot 'desktop-package.json') -Encoding utf8

    $holderExecutable = Join-Path $localAppDataRoot 'Programs/Track Content Desktop/process-holder.exe'
    Copy-Item -LiteralPath (Join-Path $env:SystemRoot 'System32/cmd.exe') -Destination $holderExecutable
    $holderProcess = Start-Process -FilePath $holderExecutable -ArgumentList '/d /c pause' -WindowStyle Hidden -PassThru
    $holderProcess.Refresh()
    if ($holderProcess.HasExited) { throw 'Le process-holder installe a quitte avant le test du precontrole.' }

    $holderInfo = Get-CimInstance -ClassName Win32_Process -Filter "ProcessId = $($holderProcess.Id)" -ErrorAction Stop
    if (-not $holderInfo -or
        [IO.Path]::GetFullPath([string]$holderInfo.ExecutablePath) -ne [IO.Path]::GetFullPath($holderExecutable)) {
        throw 'Le process-holder ne presente pas un ExecutablePath sous le dossier installe.'
    }

    Assert-ProcessGuardFailure -OperationName 'La mise a jour' -Action {
        & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot -SkipShortcut
    } -ExpectedPid $holderProcess.Id -ExpectedPath $holderExecutable -HarnessPid $PID
    Assert-InstallerState $installedLauncher 'first build' $dataSentinel 'user data'

    Assert-ProcessGuardFailure -OperationName 'La desinstallation' -Action {
        & (Join-Path $packagingRoot 'Uninstall-TrackContentDesktop.ps1') -LocalAppDataRoot $localAppDataRoot
    } -ExpectedPid $holderProcess.Id -ExpectedPath $holderExecutable -HarnessPid $PID
    Assert-InstallerState $installedLauncher 'first build' $dataSentinel 'user data'

    Stop-Process -Id $holderProcess.Id -Force
    Wait-Process -Id $holderProcess.Id -Timeout 10
    $holderProcess.Refresh()
    if (-not $holderProcess.HasExited) { throw "Le process-holder n'a pas ferme apres l'arret demande." }
    $holderProcess = $null

    & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $packageRoot -LocalAppDataRoot $localAppDataRoot -SkipShortcut
    if ((Get-Content -LiteralPath $installedLauncher -Raw) -ne 'second build') { throw 'La version installee ne correspond pas au nouveau paquet.' }
    if (-not (Test-Path -LiteralPath $dataSentinel)) { throw 'La mise a jour a supprime les donnees utilisateur.' }

    $env:APPDATA = $roamingRoot
    $uninstallOutput = (& (Join-Path $packagingRoot 'Uninstall-TrackContentDesktop.ps1') -LocalAppDataRoot $localAppDataRoot) -join "`n"
    if ($uninstallOutput.IndexOf($expectedDataRoot, [StringComparison]::OrdinalIgnoreCase) -lt 0) {
        throw "La sortie de la desinstallation n'annonce pas le profil Desktop conserve."
    }
    if (Test-Path -LiteralPath (Join-Path $localAppDataRoot 'Programs/Track Content Desktop')) { throw 'La desinstallation a laisse le dossier applicatif.' }
    if (Test-Path -LiteralPath $shortcutPath) { throw 'La desinstallation a laisse le raccourci du menu Demarrer.' }
    if (-not (Test-Path -LiteralPath $dataSentinel)) { throw 'La desinstallation a supprime les donnees utilisateur.' }
    Write-Output 'Installateur verifie : raccourci, installation, mise a jour et desinstallation preservent les donnees.'
} finally {
    if ($holderProcess) {
        $holderProcess.Refresh()
        if (-not $holderProcess.HasExited) { Stop-Process -Id $holderProcess.Id -Force -ErrorAction SilentlyContinue }
        Wait-Process -Id $holderProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
    }
    [Environment]::SetEnvironmentVariable('USERPROFILE', $oldUserProfile, 'Process')
    [Environment]::SetEnvironmentVariable('APPDATA', $oldAppData, 'Process')
    if (Test-Path -LiteralPath $tempRoot) { Remove-Item -LiteralPath $tempRoot -Recurse -Force }
}
