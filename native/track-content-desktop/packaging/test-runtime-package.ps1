[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $PackageRoot,
    [switch] $RenderHyperFrames,
    [switch] $KeepFailedProfile
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
# The harness is intentionally launched with -NoProfile. Load the inbox
# modules directly because this host can provide a custom PSModulePath.
foreach ($moduleName in @('Microsoft.PowerShell.Utility', 'Microsoft.PowerShell.Management')) {
    $moduleManifest = Join-Path $PSHOME "Modules/$moduleName/$moduleName.psd1"
    if (Test-Path -LiteralPath $moduleManifest -PathType Leaf) {
        Import-Module -Name $moduleManifest -Force -ErrorAction Stop
    } else {
        throw "Module Windows PowerShell requis absent : $moduleName"
    }
}
$OutputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = $OutputEncoding
$packageInput = (Resolve-Path -LiteralPath $PackageRoot).Path
$tempRoot = Join-Path ([IO.Path]::GetTempPath()) ('track-content-runtime-package-test-' + [guid]::NewGuid().ToString('N'))
$smokeUserProfileRoot = Join-Path $tempRoot 'UserProfile'
$smokeProjectRoot = Join-Path $tempRoot 'ProjectRoot'
$installerProfileDataRoot = Join-Path $smokeUserProfileRoot '.track-content/TrackContent/Desktop'
$localAppDataRoot = Join-Path $tempRoot 'LocalAppData'
$roamingRoot = Join-Path $tempRoot 'Roaming'
$installRoot = Join-Path $localAppDataRoot 'Programs/Track Content Desktop'
$dataRoot = Join-Path $localAppDataRoot 'TrackContent/Desktop'
$package = $null
$manifest = $null
$node = $null
$launcher = $null
$envNames = @(
    'USERPROFILE', 'LOCALAPPDATA', 'APPDATA', 'TRACK_CONTENT_PROJECT_ROOT', 'TRACK_CONTENT_DESKTOP_DATA_DIR', 'TRACK_CONTENT_DESKTOP_RUNTIME_DIR',
    'TRACK_CONTENT_DESKTOP_RESOURCES_DIR', 'HYPERFRAMES_BROWSER_PATH',
    'TRACK_CONTENT_DESKTOP_FFMPEG_PATH', 'HYPERFRAMES_NO_TELEMETRY',
    'NODE_OPTIONS', 'TRACK_CONTENT_DESKTOP_PACKAGE_NET_LOG', 'TRACK_CONTENT_TEST_PACKAGE_ROOT', 'TRACK_CONTENT_DESKTOP_EXECUTABLE',
    'TRACK_CONTENT_RESOURCE_LEASE', 'TRACK_RESOURCE_SCHEDULER_DIR'
)
$oldEnvironment = @{}
foreach ($name in $envNames) { $oldEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$outsideLocationPushed = $false
$guiProcess = $null
$installerGuardProcess = $null
$installerGuardExecutable = $null
$testCompleted = $false

function Invoke-NativeCommandCapture([scriptblock] $Command) {
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        # Windows PowerShell 5.1 promotes native stderr to a terminating
        # NativeCommandError under Stop, even when the caller redirects 2>&1.
        $ErrorActionPreference = 'Continue'
        $output = @(& $Command 2>&1)
        $exitCode = $LASTEXITCODE
        # Preserve the raw native stderr when Windows PowerShell wraps it in an
        # ErrorRecord; formatting can alter both Unicode and line breaks.
        $outputText = (($output | ForEach-Object {
            if ($_ -is [System.Management.Automation.ErrorRecord] -and $_.TargetObject -is [string]) {
                $_.TargetObject
            } elseif ($_ -is [System.Management.Automation.ErrorRecord] -and $_.Exception) {
                $_.Exception.Message
            } else {
                [string] $_
            }
        }) -join "`n") -replace '[\r\n]+', ' '
    } finally {
        $ErrorActionPreference = $previousErrorActionPreference
    }
    return [pscustomobject]@{ OutputText = $outputText; ExitCode = $exitCode }
}

try {
    $tempRootBoundary = [IO.Path]::GetFullPath($tempRoot).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $smokeUserProfileFull = [IO.Path]::GetFullPath($smokeUserProfileRoot)
    $smokeProjectRootFull = [IO.Path]::GetFullPath($smokeProjectRoot)
    $installerProfileDataFull = [IO.Path]::GetFullPath($installerProfileDataRoot)
    if (-not $smokeUserProfileFull.StartsWith($tempRootBoundary, [StringComparison]::OrdinalIgnoreCase) -or
        -not $smokeProjectRootFull.StartsWith($tempRootBoundary, [StringComparison]::OrdinalIgnoreCase) -or
        -not $installerProfileDataFull.StartsWith($tempRootBoundary, [StringComparison]::OrdinalIgnoreCase)) {
        throw "USERPROFILE, project/ et le stockage Desktop doivent rester sous le profil temporaire du smoke : $tempRoot"
    }
    New-Item -ItemType Directory -Path $smokeUserProfileRoot,$smokeProjectRoot -Force | Out-Null
    [IO.File]::WriteAllText((Join-Path $smokeProjectRoot 'AGENTS.md'), "# Smoke registry`n`nTemporary project registry for the packaged Desktop smoke.`n", [Text.UTF8Encoding]::new($false))
    $smokeIndex = '# Index smoke' + [Environment]::NewLine + '- Dernier identifiant attribue : `00000000`' + [Environment]::NewLine
    [IO.File]::WriteAllText((Join-Path $smokeProjectRoot 'Index.md'), $smokeIndex, [Text.UTF8Encoding]::new($false))
    $env:USERPROFILE = $smokeUserProfileRoot
    $env:TRACK_CONTENT_PROJECT_ROOT = $smokeProjectRoot
    Write-Output 'Test du paquet : registre project/ synthetique confine a tempRoot.'

    $packageItem = Get-Item -LiteralPath $packageInput
    if ($packageItem.PSIsContainer) {
        $package = $packageItem.FullName
    } elseif ([IO.Path]::GetExtension($packageInput) -ieq '.zip') {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $package = Join-Path $tempRoot 'package-source'
        New-Item -ItemType Directory -Path $package -Force | Out-Null
        Write-Output 'Test du paquet : extraction du ZIP dans le profil temporaire.'
        [IO.Compression.ZipFile]::ExtractToDirectory($packageInput, $package)
    } else {
        throw 'PackageRoot must name a Desktop package directory or ZIP archive.'
    }
    $manifest = Get-Content -LiteralPath (Join-Path $package 'desktop-package.json') -Raw | ConvertFrom-Json
    $node = Join-Path $installRoot 'runtime/node.exe'
    $launcher = Join-Path $installRoot $manifest.launcher
    New-Item -ItemType Directory -Path $localAppDataRoot,$roamingRoot,$dataRoot -Force | Out-Null
    $env:LOCALAPPDATA = $localAppDataRoot
    $env:APPDATA = $roamingRoot
    $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $dataRoot
    Write-Output 'Test du paquet : verification du manifeste et installation isolee.'
    $windowsPowerShell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    if (-not (Test-Path -LiteralPath $windowsPowerShell -PathType Leaf)) { throw "Windows PowerShell 5.1 est requis pour tester l'installation sans profil." }
    & $windowsPowerShell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $package 'Install-TrackContentDesktop.ps1') -PackageRoot $package -LocalAppDataRoot $localAppDataRoot -SkipShortcut
    if ($LASTEXITCODE -ne 0) { throw "Le script d'installation inclus dans le ZIP a echoue." }
    $installerProfileDataAfterInstall = [IO.Path]::GetFullPath((Join-Path $env:USERPROFILE '.track-content/TrackContent/Desktop'))
    if (-not $installerProfileDataAfterInstall.StartsWith($tempRootBoundary, [StringComparison]::OrdinalIgnoreCase) -or
        $installerProfileDataAfterInstall -ne $installerProfileDataFull -or
        -not (Test-Path -LiteralPath $installerProfileDataAfterInstall -PathType Container)) {
        throw "Le profil Desktop obtenu n'est pas le dossier temporaire attendu : $installerProfileDataAfterInstall"
    }
    Write-Output 'Test du paquet : USERPROFILE et stockage Desktop par defaut confines a tempRoot.'

    $env:TRACK_CONTENT_DESKTOP_RUNTIME_DIR = Join-Path $installRoot 'runtime'
    $env:TRACK_CONTENT_DESKTOP_RESOURCES_DIR = Join-Path $installRoot 'resources'
    $env:HYPERFRAMES_BROWSER_PATH = Join-Path $installRoot 'runtime/hyperframes/chrome/chrome-headless-shell.exe'
    $env:TRACK_CONTENT_DESKTOP_FFMPEG_PATH = Join-Path $installRoot 'runtime/ffmpeg.exe'
    $env:HYPERFRAMES_NO_TELEMETRY = '1'

    $python = Join-Path $installRoot 'runtime/python/python.exe'
    $visualModel = Join-Path $installRoot 'tools/models/yolov8n.onnx'
    $visualRuntimeCheck = Invoke-NativeCommandCapture {
        & $python -c 'import sys, numpy, onnxruntime, flatbuffers, packaging, google.protobuf; options = onnxruntime.SessionOptions(); options.intra_op_num_threads = 2; options.inter_op_num_threads = 1; session = onnxruntime.InferenceSession(sys.argv[1], sess_options=options, providers=["CPUExecutionProvider"]); tensor = numpy.zeros((1, 3, 640, 640), dtype=numpy.float32); result = session.run(None, {session.get_inputs()[0].name: tensor}); assert result and result[0].shape[0] == 1; print(numpy.__version__, onnxruntime.__version__, session.get_providers())' $visualModel
    }
    if ($visualRuntimeCheck.ExitCode -ne 0 -or $visualRuntimeCheck.OutputText -notmatch 'CPUExecutionProvider') {
        throw "Le runtime Python installe ne charge pas le detecteur visuel local : $($visualRuntimeCheck.OutputText)"
    }
    Write-Output 'Test du paquet : le runtime Python isole charge NumPy, ONNX Runtime et le modele YOLO CPU.'

    $outsideWorkDirectory = Join-Path $tempRoot 'outside-repository'
    New-Item -ItemType Directory -Path $outsideWorkDirectory -Force | Out-Null
    Push-Location -LiteralPath $outsideWorkDirectory
    $outsideLocationPushed = $true

    $guiProcess = Start-Process -FilePath $launcher -WorkingDirectory $outsideWorkDirectory -WindowStyle Hidden -PassThru
    $guiReady = $false
    for ($attempt = 0; $attempt -lt 15; $attempt++) {
        $guiProcess.Refresh()
        if ($guiProcess.HasExited) { throw "La GUI Desktop a quitte pendant son demarrage (code $($guiProcess.ExitCode))." }
        if (Test-Path -LiteralPath (Join-Path $dataRoot 'track-content.db') -PathType Leaf) { $guiReady = $true; break }
        Start-Sleep -Seconds 1
    }
    if (-not $guiReady) { throw "La GUI Desktop est restee active mais n'a pas initialise la base locale dans le delai imparti." }
    Stop-Process -Id $guiProcess.Id -Force
    Wait-Process -Id $guiProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
    $guiProcess.Refresh()
    if (-not $guiProcess.HasExited) { throw "La GUI Desktop n'a pas quitte avant le controle de mise a jour." }
    $guiProcess = $null
    Write-Output 'Test du paquet : demarrage GUI avec le chemin de donnees explicite reussi.'

    $installerGuardExecutable = Join-Path $installRoot 'installer-process-holder.exe'
    $installerGuardSource = Join-Path $env:SystemRoot 'System32/cmd.exe'
    $installerGuardSourceHash = (Get-FileHash -LiteralPath $installerGuardSource -Algorithm SHA256).Hash
    $copyAttempt = 0
    while ($true) {
        try {
            Copy-Item -LiteralPath $installerGuardSource -Destination $installerGuardExecutable -Force -ErrorAction Stop
            if ((Get-FileHash -LiteralPath $installerGuardExecutable -Algorithm SHA256).Hash -ne $installerGuardSourceHash) {
                throw 'La copie du processus factice ne correspond pas a cmd.exe.'
            }
            break
        } catch {
            $copyAttempt++
            if ($copyAttempt -ge 20) {
                throw "Impossible de preparer le processus factice empaquete apres $copyAttempt tentatives : $($_.Exception.Message)"
            }
            Start-Sleep -Milliseconds 250
        }
    }
    $installerGuardProcess = Start-Process -FilePath $installerGuardExecutable -ArgumentList '/d /c pause' -WindowStyle Hidden -PassThru
    $installerGuardProcess.Refresh()
    if ($installerGuardProcess.HasExited) { throw 'Le processus factice installe a quitte avant le controle des scripts du paquet.' }
    $installedLauncherHashBeforeGuard = (Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash
    $installedDatabasePath = Join-Path $dataRoot 'track-content.db'
    $installedDatabaseHashBeforeGuard = (Get-FileHash -LiteralPath $installedDatabasePath -Algorithm SHA256).Hash
    $packagedLifecycleChecks = @(
        [pscustomobject]@{
            Operation = 'mise a jour'
            Script = Join-Path $package 'Install-TrackContentDesktop.ps1'
            Arguments = @('-PackageRoot', $package, '-LocalAppDataRoot', $localAppDataRoot, '-SkipShortcut')
        },
        [pscustomobject]@{
            Operation = 'desinstallation'
            Script = Join-Path $package 'Uninstall-TrackContentDesktop.ps1'
            Arguments = @('-LocalAppDataRoot', $localAppDataRoot)
        }
    )
    foreach ($lifecycleCheck in $packagedLifecycleChecks) {
        $operationName = [string]$lifecycleCheck.Operation
        $arguments = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $lifecycleCheck.Script) + @($lifecycleCheck.Arguments)
        $previousErrorActionPreference = $ErrorActionPreference
        try {
            # The child process is expected to fail while the installed holder
            # is running. Windows PowerShell otherwise promotes its stderr to
            # a terminating NativeCommandError before we can inspect the PID,
            # path, exit code, and data-preservation checks below.
            $ErrorActionPreference = 'Continue'
            $guardOutput = & $windowsPowerShell @arguments 2>&1
            $guardExitCode = $LASTEXITCODE
        } finally {
            $ErrorActionPreference = $previousErrorActionPreference
        }
        $guardText = $guardOutput -join "`n"
        $guardTextForMatch = $guardText -replace '[\r\n]+', ''
        $expectedGuardPath = [IO.Path]::GetFullPath($installerGuardExecutable)
        if ($guardExitCode -eq 0 -or $guardTextForMatch -notmatch "(?i)PID\s+$($installerGuardProcess.Id)\b" -or
            $guardTextForMatch.IndexOf($expectedGuardPath, [StringComparison]::OrdinalIgnoreCase) -lt 0 -or
            $guardTextForMatch -notmatch '(?i)Ferme l.application puis relance') {
            throw "Le script empaquete de $operationName n'a pas refuse l'operation avec le PID et le chemin de l'instance active : $guardText"
        }
        if ((Get-FileHash -LiteralPath $launcher -Algorithm SHA256).Hash -ne $installedLauncherHashBeforeGuard -or
            (Get-FileHash -LiteralPath $installedDatabasePath -Algorithm SHA256).Hash -ne $installedDatabaseHashBeforeGuard) {
            throw "Le refus empaquete de $operationName a modifie le binaire ou la base Desktop."
        }
    }
    Stop-Process -Id $installerGuardProcess.Id -Force
    Wait-Process -Id $installerGuardProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
    $installerGuardProcess.Refresh()
    if (-not $installerGuardProcess.HasExited) { throw "Le processus factice installe est reste actif apres l'arret demande." }
    $installerGuardProcess = $null
    $removeAttempt = 0
    while (Test-Path -LiteralPath $installerGuardExecutable -PathType Leaf) {
        try {
            Remove-Item -LiteralPath $installerGuardExecutable -Force -ErrorAction Stop
        } catch {
            $removeAttempt++
            if (-not (Test-Path -LiteralPath $installerGuardExecutable -PathType Leaf)) { break }
            if ($removeAttempt -ge 20) {
                throw "Impossible de supprimer le processus factice empaquete apres $removeAttempt tentatives : $($_.Exception.Message)"
            }
            Start-Sleep -Milliseconds 250
        }
    }
    $installerGuardExecutable = $null
    Write-Output "Test du paquet : ses scripts d'installation et de desinstallation bloquent une ancienne instance sans mutation."

    $fallbackLocalAppDataRoot = Join-Path $tempRoot 'FallbackLocalAppData'
    $fallbackUserProfile = Join-Path $tempRoot 'FallbackUserProfile'
    $fallbackDataRoot = Join-Path $fallbackUserProfile '.track-content/TrackContent/Desktop'
    $previousLocalAppData = [Environment]::GetEnvironmentVariable('LOCALAPPDATA', 'Process')
    $previousUserProfile = [Environment]::GetEnvironmentVariable('USERPROFILE', 'Process')
    $previousDesktopDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        New-Item -ItemType Directory -Path $fallbackLocalAppDataRoot,$fallbackUserProfile -Force | Out-Null
        $env:LOCALAPPDATA = $fallbackLocalAppDataRoot
        $env:USERPROFILE = $fallbackUserProfile
        Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue
        if ([Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')) {
            throw "Le precontrole du demarrage par defaut n'a pas supprime TRACK_CONTENT_DESKTOP_DATA_DIR."
        }
        Write-Output 'Test du paquet : demarrage GUI sans override, USERPROFILE temporaire et fallback Desktop partage.'
        $guiProcess = Start-Process -FilePath $launcher -WorkingDirectory $outsideWorkDirectory -WindowStyle Hidden -PassThru
        $fallbackGuiReady = $false
        for ($attempt = 0; $attempt -lt 15; $attempt++) {
            $guiProcess.Refresh()
            if ($guiProcess.HasExited) { throw "La GUI Desktop a quitte pendant le demarrage sans override (code $($guiProcess.ExitCode))." }
            if (Test-Path -LiteralPath (Join-Path $fallbackDataRoot 'track-content.db') -PathType Leaf) { $fallbackGuiReady = $true; break }
            Start-Sleep -Seconds 1
        }
        if (-not $fallbackGuiReady) { throw "La GUI Desktop n'a pas initialise la base au chemin par defaut : $fallbackDataRoot" }
        Stop-Process -Id $guiProcess.Id -Force
        Wait-Process -Id $guiProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
        $guiProcess.Refresh()
        if (-not $guiProcess.HasExited) { throw "La GUI Desktop fallback n'a pas quitte avant la suite du smoke." }
        $guiProcess = $null
    } finally {
        if ($guiProcess) {
            $guiProcess.Refresh()
            if (-not $guiProcess.HasExited) { Stop-Process -Id $guiProcess.Id -Force -ErrorAction SilentlyContinue }
            $guiProcess = $null
        }
        if ($null -eq $previousLocalAppData) { Remove-Item Env:LOCALAPPDATA -ErrorAction SilentlyContinue }
        else { $env:LOCALAPPDATA = $previousLocalAppData }
        if ($null -eq $previousUserProfile) { Remove-Item Env:USERPROFILE -ErrorAction SilentlyContinue }
        else { $env:USERPROFILE = $previousUserProfile }
        if ($null -eq $previousDesktopDataDir) { Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue }
        else { $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previousDesktopDataDir }
    }
    Write-Output 'Test du paquet : demarrage GUI et SQLite reussi; controle de la CLI.'

    $prototypeMigrationUserProfile = Join-Path $tempRoot 'PrototypeMigrationUserProfile'
    $prototypeMigrationLocalAppData = Join-Path $tempRoot 'PrototypeMigrationLocalAppData'
    $prototypeMigrationSource = Join-Path $prototypeMigrationLocalAppData 'TrackContent/NativePrototype/track-content.db'
    $prototypeMigrationDestination = Join-Path $prototypeMigrationUserProfile '.track-content/TrackContent/Desktop/track-content.db'
    $prototypeFixtureScript = Join-Path $tempRoot 'create-prototype-migration-fixture.mjs'
    $prototypeFixtureSource = @'
import { DatabaseSync } from "node:sqlite";
import { mkdir } from "node:fs/promises";
import path from "node:path";

const databasePath = path.resolve(process.argv[2]);
await mkdir(path.dirname(databasePath), { recursive: true });
const database = new DatabaseSync(databasePath);
database.exec("CREATE TABLE migration_marker(value TEXT NOT NULL); INSERT INTO migration_marker VALUES ('legacy-prototype');");
database.close();
'@
    [IO.File]::WriteAllText($prototypeFixtureScript, $prototypeFixtureSource, [Text.UTF8Encoding]::new($false))
    $prototypeFixtureOutput = & $node --disable-warning=ExperimentalWarning $prototypeFixtureScript $prototypeMigrationSource 2>&1
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path -LiteralPath $prototypeMigrationSource -PathType Leaf)) {
        throw "La fixture de migration NativePrototype n'a pas pu etre creee : $($prototypeFixtureOutput -join ' ')"
    }
    $prototypeMigrationSourceHashBefore = (Get-FileHash -LiteralPath $prototypeMigrationSource -Algorithm SHA256).Hash
    $migrationCheckScript = Join-Path $tempRoot 'verify-prototype-migration.mjs'
    $migrationCheckSource = @'
import { DatabaseSync } from "node:sqlite";
import path from "node:path";

const sourcePath = path.resolve(process.argv[2]);
const destinationPath = path.resolve(process.argv[3]);
const source = new DatabaseSync(sourcePath, { readOnly: true });
const sourceMarker = source.prepare("SELECT value FROM migration_marker").get()?.value ?? null;
source.close();
const destination = new DatabaseSync(destinationPath, { readOnly: true });
const destinationMarker = destination.prepare("SELECT value FROM migration_marker").get()?.value ?? null;
destination.close();
process.stdout.write(JSON.stringify({ sourceMarker, destinationMarker }));
'@
    [IO.File]::WriteAllText($migrationCheckScript, $migrationCheckSource, [Text.UTF8Encoding]::new($false))
    $previousMigrationUserProfile = [Environment]::GetEnvironmentVariable('USERPROFILE', 'Process')
    $previousMigrationLocalAppData = [Environment]::GetEnvironmentVariable('LOCALAPPDATA', 'Process')
    $previousMigrationDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        New-Item -ItemType Directory -Path $prototypeMigrationUserProfile,$prototypeMigrationLocalAppData -Force | Out-Null
        $env:USERPROFILE = $prototypeMigrationUserProfile
        $env:LOCALAPPDATA = $prototypeMigrationLocalAppData
        Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue
        $migrationCliOutput = & $launcher projects list 0 100 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La CLI installee n'a pas migre la base NativePrototype isolee : $($migrationCliOutput -join ' ')" }
        if (-not (Test-Path -LiteralPath $prototypeMigrationDestination -PathType Leaf)) {
            throw "La CLI n'a pas cree la base Desktop au profil utilisateur attendu : $prototypeMigrationDestination"
        }
        $migrationCheckResult = Invoke-NativeCommandCapture { & $node --disable-warning=ExperimentalWarning $migrationCheckScript $prototypeMigrationSource $prototypeMigrationDestination }
        if ($migrationCheckResult.ExitCode -ne 0) { throw "La verification de la migration NativePrototype a echoue : $($migrationCheckResult.OutputText)" }
        $migrationCheck = $migrationCheckResult.OutputText | ConvertFrom-Json
        if ($migrationCheck.sourceMarker -ne 'legacy-prototype' -or $migrationCheck.destinationMarker -ne 'legacy-prototype') {
            throw "Le profil par defaut ne contient pas la base NativePrototype migree, ou la source n'a pas ete conservee."
        }
        if ((Get-FileHash -LiteralPath $prototypeMigrationSource -Algorithm SHA256).Hash -ne $prototypeMigrationSourceHashBefore) {
            throw 'La migration NativePrototype a modifie la base source LocalAppData.'
        }

        $dossierMigrationImportSource = Join-Path $tempRoot 'DossierMigrationImportSource'
        $dossierMigrationProject = Join-Path $dossierMigrationImportSource '00000001'
        New-Item -ItemType Directory -Path $dossierMigrationProject -Force | Out-Null
        [IO.File]::WriteAllText((Join-Path $dossierMigrationImportSource 'AGENTS.md'), "# Fixture import`n", [Text.UTF8Encoding]::new($false))
        [IO.File]::WriteAllText((Join-Path $dossierMigrationImportSource 'Index.md'), "# Fixture import index`n- Dernier identifiant attribue : 00000001`n", [Text.UTF8Encoding]::new($false))
        [IO.File]::WriteAllText((Join-Path $dossierMigrationProject 'Info.md'), "- Titre exact du projet : Projet synthetique`n- Identifiant Studio (``projectId``) : legacy-prototype-project`n- Identifiant CapCut (``draftId``) : legacy-prototype-draft`n", [Text.UTF8Encoding]::new($false))

        foreach ($importAction in @('import-preview', 'import-apply')) {
            $caseName = if ($importAction -eq 'import-preview') { 'Preview' } else { 'Apply' }
            $caseUserProfile = Join-Path $tempRoot "DossierMigration${caseName}UserProfile"
            $caseLocalAppData = Join-Path $tempRoot "DossierMigration${caseName}LocalAppData"
            $caseSource = Join-Path $caseLocalAppData 'TrackContent/NativePrototype/track-content.db'
            $caseDestination = Join-Path $caseUserProfile '.track-content/TrackContent/Desktop/track-content.db'
            New-Item -ItemType Directory -Path $caseUserProfile,(Split-Path -Parent $caseSource) -Force | Out-Null
            Copy-Item -LiteralPath $prototypeMigrationSource -Destination $caseSource
            $caseSourceHashBefore = (Get-FileHash -LiteralPath $caseSource -Algorithm SHA256).Hash
            $env:USERPROFILE = $caseUserProfile
            $env:LOCALAPPDATA = $caseLocalAppData
            if (Test-Path -LiteralPath $caseDestination) {
                throw "La destination doit rester absente avant dossiers $importAction pour prouver l'ordre de migration : $caseDestination"
            }
            if ($importAction -eq 'import-preview') {
                $dossierImportResult = Invoke-NativeCommandCapture { & $launcher dossiers import-preview $dossierMigrationImportSource }
            } else {
                $dossierImportResult = Invoke-NativeCommandCapture { & $launcher dossiers import-apply $dossierMigrationImportSource ('0' * 64) --confirm }
            }
            $expectedDossierError = if ($importAction -eq 'import-preview') {
                'absent de SQLite Desktop'
            } else {
                'de dossiers dans le registre canonique est d' + [char]0x00E9 + 'sactiv' + [char]0x00E9
            }
            if ($dossierImportResult.ExitCode -eq 0 -or $dossierImportResult.OutputText -notlike "*$expectedDossierError*") {
                throw "Le scenario Dossiers $importAction n'a pas atteint le diagnostic attendu  $expectedDossierError  : $($dossierImportResult.OutputText)"
            }
            if (-not (Test-Path -LiteralPath $caseDestination -PathType Leaf)) {
                throw "La commande Dossiers $importAction n'a pas migre la base NativePrototype avant son ouverture : $caseDestination"
            }
            $caseMigrationResult = Invoke-NativeCommandCapture { & $node --disable-warning=ExperimentalWarning $migrationCheckScript $caseSource $caseDestination }
            if ($caseMigrationResult.ExitCode -ne 0) { throw "La verification NativePrototype apres dossiers $importAction a echoue : $($caseMigrationResult.OutputText)" }
            $caseMigration = $caseMigrationResult.OutputText | ConvertFrom-Json
            if ($caseMigration.sourceMarker -ne 'legacy-prototype' -or $caseMigration.destinationMarker -ne 'legacy-prototype') {
                throw "La commande Dossiers $importAction a cree une destination Desktop sans conserver les donnees NativePrototype."
            }
            if ((Get-FileHash -LiteralPath $caseSource -Algorithm SHA256).Hash -ne $caseSourceHashBefore) {
                throw "La commande Dossiers $importAction a modifie la base source NativePrototype."
            }
        }
    } finally {
        if ($null -eq $previousMigrationUserProfile) { Remove-Item Env:USERPROFILE -ErrorAction SilentlyContinue }
        else { $env:USERPROFILE = $previousMigrationUserProfile }
        if ($null -eq $previousMigrationLocalAppData) { Remove-Item Env:LOCALAPPDATA -ErrorAction SilentlyContinue }
        else { $env:LOCALAPPDATA = $previousMigrationLocalAppData }
        if ($null -eq $previousMigrationDataDir) { Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue }
        else { $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previousMigrationDataDir }
    }
    Write-Output 'Test du paquet : migration NativePrototype verifiee pour projects list, dossiers import-preview et dossiers import-apply; sources conservees.'

    $importFixtureRoot = Join-Path $tempRoot 'import-preview-fixtures'
    $importFixtureScript = Join-Path $tempRoot 'create-import-preview-fixtures.mjs'
    $importFixtureSource = @'
import { DatabaseSync } from "node:sqlite";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";

const root = path.resolve(process.argv[2]);
await mkdir(root, { recursive: true });

const d1Path = path.join(root, "d1-import-fixture.sqlite");
const d1 = new DatabaseSync(d1Path);
d1.exec("CREATE TABLE content_production_projects(owner_user_id TEXT, project_id TEXT, title TEXT, project_json TEXT);");
const d1ProjectId = "package-d1-import-smoke";
const d1Title = "D1 package import smoke";
const d1Project = {
  projectId: d1ProjectId,
  title: d1Title,
  capcutDrafts: [{ draftId: "PACKAGE-D1-IMPORT-SMOKE", label: d1Title }],
  revision: 1,
  description: "Synthetic package smoke fixture; no user data"
};
d1.prepare("INSERT INTO content_production_projects(owner_user_id,project_id,title,project_json) VALUES(?,?,?,?)")
  .run("package-smoke-owner", d1ProjectId, d1Title, JSON.stringify(d1Project));
d1.close();

const browserProjectId = "package-browser-import-smoke";
const browserTitle = "Browser package import smoke";
const browserDraftId = "PACKAGE-BROWSER-IMPORT-SMOKE";
const browserProject = {
  projectId: browserProjectId,
  title: browserTitle,
  capcutDrafts: [{ draftId: browserDraftId, label: browserTitle }],
  media: []
};
const browserRun = {
  operationId: "package-smoke-browser-run",
  toolId: "captures",
  projectId: browserProjectId,
  draftId: browserDraftId,
  inputAssetIds: ["package-smoke-asset"],
  inputFingerprints: ["synthetic-package-smoke-input"],
  settings: { mode: "frames" },
  status: "completed",
  outputIds: ["package-smoke-capture"],
  createdAt: "2026-09-30T12:00:00.000Z",
  updatedAt: "2026-09-30T12:00:02.000Z"
};
const browserPayload = {
  schema_version: 1,
  kind: "track-content-browser-storage-export",
  exported_at: "2026-09-30T12:00:00.000Z",
  origin: "http://localhost:3000",
  local_storage: {
    "track-content-projects": JSON.stringify(browserProject),
    "track-content:tools-state:v1": JSON.stringify({ assets: [], runs: [browserRun] })
  },
  indexed_db: [
    {
      name: "TrackContent",
      version: 4,
      stores: [
        {
          name: "assets",
          keyPath: "id",
          autoIncrement: false,
          count: 1,
          entries: [{
            key: "package-smoke-asset",
            value: {
              name: "package-smoke.bin",
              data: {
                $type: "file",
                name: "package-smoke.bin",
                lastModified: 1759320000000,
                mimeType: "application/octet-stream",
                size: 4,
                base64: "AQIDBA=="
              }
            }
          }]
        },
        { name: "generated", keyPath: null, autoIncrement: true, count: 0, entries: [] },
        { name: "compound", keyPath: ["tenantId", "assetId"], autoIncrement: false, count: 0, entries: [] }
      ]
    },
    { name: "EmptyDatabase", version: 7, stores: [] }
  ]
};
await writeFile(path.join(root, "browser-export-fixture.json"), JSON.stringify(browserPayload), "utf8");
'@
    [IO.File]::WriteAllText($importFixtureScript, $importFixtureSource, [Text.UTF8Encoding]::new($false))
    & $node $importFixtureScript $importFixtureRoot
    if ($LASTEXITCODE -ne 0) { throw "Impossible de creer les fixtures synthetiques d'apercu D1/navigateur." }

    $d1FixturePath = Join-Path $importFixtureRoot 'd1-import-fixture.sqlite'
    $browserFixturePath = Join-Path $importFixtureRoot 'browser-export-fixture.json'
    $d1FixtureHashBefore = (Get-FileHash -LiteralPath $d1FixturePath -Algorithm SHA256).Hash
    $browserFixtureHashBefore = (Get-FileHash -LiteralPath $browserFixturePath -Algorithm SHA256).Hash
    $previewLocalAppDataRoot = Join-Path $tempRoot 'ImportPreviewLocalAppData'
    $previewDesktopDataRoot = Join-Path $tempRoot 'ImportPreview/TrackContent/Desktop'
    $previousPreviewLocalAppData = [Environment]::GetEnvironmentVariable('LOCALAPPDATA', 'Process')
    $previousPreviewDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        New-Item -ItemType Directory -Path $previewLocalAppDataRoot -Force | Out-Null
        $env:LOCALAPPDATA = $previewLocalAppDataRoot
        $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previewDesktopDataRoot
        if ([IO.Path]::GetFullPath($env:TRACK_CONTENT_DESKTOP_DATA_DIR) -ne [IO.Path]::GetFullPath($previewDesktopDataRoot) -or
            (Split-Path -Leaf $previewDesktopDataRoot) -ne 'Desktop' -or
            (Split-Path -Leaf (Split-Path -Parent $previewDesktopDataRoot)) -ne 'TrackContent') {
            throw "Les apercus D1/navigateur doivent ouvrir une base Desktop situee sous le profil temporaire."
        }

        $d1PreviewText = & $launcher import-d1-preview $d1FixturePath 2>&1
        if ($LASTEXITCODE -ne 0) { throw "L'apercu D1 du binaire installe a echoue : $($d1PreviewText -join ' ')" }
        $d1Preview = ($d1PreviewText -join "`n") | ConvertFrom-Json
        if ($d1Preview.schema_version -ne 1 -or $d1Preview.project_count -ne 1 -or
            $d1Preview.new_projects -ne 1 -or $d1Preview.safe_links -ne 1 -or $d1Preview.blocked_links -ne 0 -or
            $d1Preview.projects.Count -ne 1 -or $d1Preview.projects[0].project_id -ne 'package-d1-import-smoke' -or
            $d1Preview.projects[0].title -ne 'D1 package import smoke' -or
            $d1Preview.projects[0].draft_id -ne 'PACKAGE-D1-IMPORT-SMOKE' -or
            $d1Preview.source_fingerprint -notmatch '^[0-9A-Fa-f]{64}$') {
            throw "L'apercu D1 installe ne correspond pas a la fixture synthetique ou ne fournit pas une empreinte SHA-256."
        }

        $browserPreviewText = & $launcher browser-export-preview $browserFixturePath 2>&1
        if ($LASTEXITCODE -ne 0) { throw "L'apercu navigateur du binaire installe a echoue : $($browserPreviewText -join ' ')" }
        $browserPreview = ($browserPreviewText -join "`n") | ConvertFrom-Json
        if ($browserPreview.schema_version -ne 1 -or $browserPreview.local_storage_key_count -ne 2 -or
            $browserPreview.indexed_database_count -ne 2 -or $browserPreview.indexed_store_count -ne 3 -or
            $browserPreview.indexed_record_count -ne 1 -or $browserPreview.tool_runs_found -ne 1 -or
            $browserPreview.embedded_binary_bytes -ne 4 -or $browserPreview.project_versions_found -ne 1 -or
            $browserPreview.new_projects -ne 1 -or $browserPreview.safe_links -ne 1 -or
            $browserPreview.blocked_links -ne 0 -or
            $browserPreview.source_fingerprint -notmatch '^[0-9A-Fa-f]{64}$') {
            throw "L'apercu navigateur installe ne correspond pas aux entrees synthetiques ou ne fournit pas une empreinte SHA-256."
        }

        $projectsAfterPreviewText = & $launcher projects list 0 100 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La verification du profil isole apres apercu a echoue : $($projectsAfterPreviewText -join ' ')" }
        $projectsAfterPreview = ($projectsAfterPreviewText -join "`n") | ConvertFrom-Json
        if ($projectsAfterPreview.total -ne 0 -or @($projectsAfterPreview.projects).Count -ne 0) {
            throw "Un apercu d'import a ecrit un projet dans le profil temporaire; aucune application GUI n'a ete confirmee."
        }

        $d1StateScript = Join-Path $tempRoot 'inspect-d1-apply-state.mjs'
        $d1StateSource = @'
import { DatabaseSync } from "node:sqlite";
import path from "node:path";

const databasePath = path.resolve(process.argv[2]);
const projectId = process.argv[3];
const fingerprint = process.argv[4];
const database = new DatabaseSync(databasePath);
database.exec("PRAGMA query_only = ON;");
const project = database.prepare(`
  SELECT p.project_id,p.title,p.current_revision,p.source,
         c.draft_id,c.studio_title,c.capcut_title
  FROM projects p LEFT JOIN capcut_links c ON c.project_id=p.project_id
  WHERE p.project_id=?
`).get(projectId) ?? null;
const projectCount = database.prepare("SELECT COUNT(*) AS count FROM projects").get().count;
const revisionCount = database.prepare("SELECT COUNT(*) AS count FROM project_revisions").get().count;
const linkCount = database.prepare("SELECT COUNT(*) AS count FROM capcut_links").get().count;
const receiptCount = database.prepare("SELECT COUNT(*) AS count FROM import_receipts").get().count;
const matchingReceiptCount = database.prepare("SELECT COUNT(*) AS count FROM import_receipts WHERE source_kind='d1' AND source_fingerprint=?").get(fingerprint).count;
database.close();
process.stdout.write(JSON.stringify({ project, projectCount, revisionCount, linkCount, receiptCount, matchingReceiptCount }));
'@
        [IO.File]::WriteAllText($d1StateScript, $d1StateSource, [Text.UTF8Encoding]::new($false))
        $d1DatabasePath = Join-Path $previewDesktopDataRoot 'track-content.db'

        $unconfirmedApply = Invoke-NativeCommandCapture { & $launcher import-d1-apply $d1FixturePath $d1Preview.source_fingerprint }
        $unconfirmedApplyText = $unconfirmedApply.OutputText
        $unconfirmedApplyExitCode = $unconfirmedApply.ExitCode
        if ($unconfirmedApplyExitCode -eq 0 -or ($unconfirmedApplyText -join "`n") -notmatch '(?i)confirm') {
            throw "L'application D1 sans --confirm doit etre refusee avec un diagnostic explicite : $($unconfirmedApplyText -join ' ')"
        }
        $unconfirmedStateText = & $node --disable-warning=ExperimentalWarning $d1StateScript $d1DatabasePath 'package-d1-import-smoke' $d1Preview.source_fingerprint 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La verification SQLite apres le refus sans confirmation a echoue : $($unconfirmedStateText -join ' ')" }
        $unconfirmedState = ($unconfirmedStateText -join "`n") | ConvertFrom-Json
        if ($unconfirmedState.projectCount -ne 0 -or $unconfirmedState.revisionCount -ne 0 -or
            $unconfirmedState.linkCount -ne 0 -or $unconfirmedState.receiptCount -ne 0 -or
            $unconfirmedState.matchingReceiptCount -ne 0 -or $null -ne $unconfirmedState.project) {
            throw "Le refus sans --confirm a ecrit dans les tables metier de la base Desktop temporaire."
        }

        $staleFingerprint = '0' * 64
        if ($staleFingerprint -eq $d1Preview.source_fingerprint) { $staleFingerprint = '1' * 64 }
        $staleApply = Invoke-NativeCommandCapture { & $launcher import-d1-apply $d1FixturePath $staleFingerprint --confirm }
        $staleApplyText = $staleApply.OutputText
        $staleApplyExitCode = $staleApply.ExitCode
        $expectedStaleMessage = 'La base D1 a chang' + [char] 0x00E9 + " depuis l'aper" + [char] 0x00E7 + 'u'
        if ($staleApplyExitCode -eq 0 -or $staleApplyText -notmatch [regex]::Escape($expectedStaleMessage)) {
            throw "L'application D1 avec une empreinte valide mais perimee doit etre refusee : $($staleApplyText -join ' ')"
        }
        $staleStateText = & $node --disable-warning=ExperimentalWarning $d1StateScript $d1DatabasePath 'package-d1-import-smoke' $d1Preview.source_fingerprint 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La verification SQLite apres le refus de l'empreinte perimee a echoue : $($staleStateText -join ' ')" }
        $staleState = ($staleStateText -join "`n") | ConvertFrom-Json
        if ($staleState.projectCount -ne 0 -or $staleState.revisionCount -ne 0 -or
            $staleState.linkCount -ne 0 -or $staleState.receiptCount -ne 0 -or
            $staleState.matchingReceiptCount -ne 0 -or $null -ne $staleState.project) {
            throw "Le refus de l'empreinte perimee a ecrit dans les tables metier de la base Desktop temporaire."
        }
        $projectsAfterRejectedAppliesText = & $launcher projects list 0 100 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La verification apres refus D1 a echoue : $($projectsAfterRejectedAppliesText -join ' ')" }
        $projectsAfterRejectedApplies = ($projectsAfterRejectedAppliesText -join "`n") | ConvertFrom-Json
        if ($projectsAfterRejectedApplies.total -ne 0 -or @($projectsAfterRejectedApplies.projects).Count -ne 0) {
            throw "Un refus d'application D1 a modifie la base Desktop temporaire."
        }

        $d1ApplyText = & $launcher import-d1-apply $d1FixturePath $d1Preview.source_fingerprint --confirm 2>&1
        if ($LASTEXITCODE -ne 0) { throw "L'application D1 confirmee depuis le binaire installe a echoue : $($d1ApplyText -join ' ')" }
        $d1ApplyReport = ($d1ApplyText -join "`n") | ConvertFrom-Json
        if ($d1ApplyReport.schema_version -ne 1 -or
            $d1ApplyReport.source_fingerprint -ne $d1Preview.source_fingerprint -or
            $d1ApplyReport.projects_imported -ne 1 -or $d1ApplyReport.revisions_added -ne 0 -or
            $d1ApplyReport.history_revisions_added -ne 0 -or $d1ApplyReport.links_added -ne 1 -or
            $d1ApplyReport.conflicts_preserved -ne 0 -or $d1ApplyReport.blocked_links -ne 0 -or
            $d1ApplyReport.archive_states_updated -ne 0 -or
            $d1ApplyReport.idempotent_replay) {
            throw "Le rapport import-d1-apply ne correspond pas a l'application attendue de la fixture : $($d1ApplyText -join ' ')"
        }

        $d1StateText = & $node --disable-warning=ExperimentalWarning $d1StateScript $d1DatabasePath 'package-d1-import-smoke' $d1Preview.source_fingerprint 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La lecture de controle SQLite apres import D1 a echoue : $($d1StateText -join ' ')" }
        $d1State = ($d1StateText -join "`n") | ConvertFrom-Json
        if ($d1State.projectCount -ne 1 -or $d1State.revisionCount -ne 1 -or $d1State.linkCount -ne 1 -or
            $d1State.receiptCount -ne 1 -or $d1State.matchingReceiptCount -ne 1 -or
            $null -eq $d1State.project -or $d1State.project.project_id -ne 'package-d1-import-smoke' -or
            $d1State.project.title -ne 'D1 package import smoke' -or $d1State.project.current_revision -ne 1 -or
            $d1State.project.source -ne 'd1' -or $d1State.project.draft_id -ne 'PACKAGE-D1-IMPORT-SMOKE' -or
            $d1State.project.studio_title -ne 'D1 package import smoke' -or
            $d1State.project.capcut_title -ne 'D1 package import smoke') {
            throw "La base Desktop temporaire ne contient pas exactement le projet et la liaison CapCut importes attendus : $($d1StateText -join ' ')"
        }

        $d1ReplayText = & $launcher import-d1-apply $d1FixturePath $d1Preview.source_fingerprint --confirm 2>&1
        if ($LASTEXITCODE -ne 0) { throw "Le rejeu idempotent D1 a echoue : $($d1ReplayText -join ' ')" }
        $d1ReplayReport = ($d1ReplayText -join "`n") | ConvertFrom-Json
        if ($d1ReplayReport.schema_version -ne 1 -or
            $d1ReplayReport.source_fingerprint -ne $d1Preview.source_fingerprint -or
            -not $d1ReplayReport.idempotent_replay -or $d1ReplayReport.projects_imported -ne 0 -or
            $d1ReplayReport.revisions_added -ne 0 -or $d1ReplayReport.history_revisions_added -ne 0 -or
            $d1ReplayReport.links_added -ne 0 -or $d1ReplayReport.conflicts_preserved -ne 0 -or
            $d1ReplayReport.blocked_links -ne 0 -or $d1ReplayReport.archive_states_updated -ne 0) {
            throw "Le rapport de rejeu D1 n'indique pas une reprise idempotente sans seconde revision : $($d1ReplayText -join ' ')"
        }
        $d1StateAfterReplayText = & $node --disable-warning=ExperimentalWarning $d1StateScript $d1DatabasePath 'package-d1-import-smoke' $d1Preview.source_fingerprint 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La lecture SQLite apres rejeu D1 a echoue : $($d1StateAfterReplayText -join ' ')" }
        $d1StateAfterReplay = ($d1StateAfterReplayText -join "`n") | ConvertFrom-Json
        if ($d1StateAfterReplay.projectCount -ne 1 -or $d1StateAfterReplay.revisionCount -ne 1 -or
            $d1StateAfterReplay.linkCount -ne 1 -or $d1StateAfterReplay.receiptCount -ne 1 -or
            $d1StateAfterReplay.matchingReceiptCount -ne 1 -or
            $d1StateAfterReplay.project.project_id -ne $d1State.project.project_id -or
            $d1StateAfterReplay.project.title -ne $d1State.project.title -or
            $d1StateAfterReplay.project.source -ne $d1State.project.source -or
            $d1StateAfterReplay.project.current_revision -ne $d1State.project.current_revision -or
            $d1StateAfterReplay.project.draft_id -ne $d1State.project.draft_id -or
            $d1StateAfterReplay.project.studio_title -ne $d1State.project.studio_title -or
            $d1StateAfterReplay.project.capcut_title -ne $d1State.project.capcut_title) {
            throw "Le rejeu D1 a cree une seconde revision, un projet ou un recu inattendu."
        }
    } finally {
        if ($null -eq $previousPreviewLocalAppData) { Remove-Item Env:LOCALAPPDATA -ErrorAction SilentlyContinue }
        else { $env:LOCALAPPDATA = $previousPreviewLocalAppData }
        if ($null -eq $previousPreviewDataDir) { Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue }
        else { $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previousPreviewDataDir }
    }
    $d1FixtureHashAfter = (Get-FileHash -LiteralPath $d1FixturePath -Algorithm SHA256).Hash
    $browserFixtureHashAfter = (Get-FileHash -LiteralPath $browserFixturePath -Algorithm SHA256).Hash
    if ($d1FixtureHashAfter -ne $d1FixtureHashBefore -or $browserFixtureHashAfter -ne $browserFixtureHashBefore) {
        throw "Un apercu d'import a modifie une fixture source; les empreintes SHA-256 avant/apres different."
    }
    Write-Output 'Test du paquet : apercus D1/navigateur non destructifs et application D1 confirmee verifies sur fixtures synthetiques et base Desktop isolee.'

    $catalogText = & $launcher tools
    if ($LASTEXITCODE -ne 0) { throw "La commande CLI tools du binaire installe a echoue." }
    $catalog = ($catalogText -join "`n") | ConvertFrom-Json
    if ($catalog.schema_version -ne 1 -or $catalog.modules.Count -ne 18 -or $catalog.reference_pages.Count -ne 0) {
        throw "Parite CLI installee incorrecte : $($catalog.modules.Count) module(s), $($catalog.reference_pages.Count) page(s) de reference."
    }
    $sitesCatalogText = & $launcher sites catalog
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Sites du binaire installe a echoue.' }
    $sitesCatalog = ($sitesCatalogText -join "`n") | ConvertFrom-Json
    $siteProviderIds = @($sitesCatalog.providers | ForEach-Object { $_.id })
    $expectedSiteProviders = @('meta-ai', 'google-flow', 'google-vids', 'pexels', 'pixabay')
    $siteModule = @($sitesCatalog.module)
    if ($sitesCatalog.schema_version -ne 1 -or $siteModule.Count -ne 1 -or
        $siteModule[0].historical_module_count -ne 18 -or $catalog.modules.Count -ne 18 -or
        ($siteProviderIds -join ',') -ne ($expectedSiteProviders -join ',') -or
        $sitesCatalog.browser.browser_extension_required -ne $false -or
        $sitesCatalog.commands -notcontains 'sites runtime') {
        throw "Le catalogue Sites installe doit publier les cinq fournisseurs dans l'ordre demande, hors des 18 modules historiques."
    }
    foreach ($providerId in @('meta-ai', 'google-flow', 'google-vids')) {
        $provider = @($sitesCatalog.providers | Where-Object { $_.id -eq $providerId })[0]
        if (@($provider.actions | Where-Object { $_.ready }).Count -ne 0) {
            throw "Le parcours $providerId ne peut pas etre marque disponible sans verification connectee."
        }
    }
    $sitesRuntimeText = & $launcher sites runtime
    if ($LASTEXITCODE -ne 0) { throw 'Le controle du runtime WebView2 installe a echoue.' }
    $sitesRuntime = ($sitesRuntimeText -join "`n") | ConvertFrom-Json
    if ($sitesRuntime.schema_version -ne 1 -or -not ($sitesRuntime.available -is [bool]) -or
        $sitesRuntime.automatic_download -ne $false -or
        ($sitesRuntime.available -and [string]::IsNullOrWhiteSpace($sitesRuntime.version)) -or
        (-not $sitesRuntime.available -and [string]::IsNullOrWhiteSpace($sitesRuntime.message))) {
        throw 'Le controle WebView2 doit donner une version ou un diagnostic, sans telechargement automatique.'
    }
    $sitesOpenText = & $launcher sites open meta-ai
    if ($LASTEXITCODE -ne 0) { throw 'La commande Sites open du binaire installe a echoue.' }
    $sitesOpen = ($sitesOpenText -join "`n") | ConvertFrom-Json
    if ($sitesOpen.schema_version -ne 1 -or $sitesOpen.provider -ne 'meta-ai' -or $sitesOpen.status -ne 'waiting_for_desktop') {
        throw 'La commande Sites open doit deposer la navigation pour la GUI installee.'
    }
    foreach ($relative in @('native/track-content-desktop/sites-resource-supervisor.mjs', 'native/track-content-desktop/docs/sites-integration.md')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le paquet Sites installe ne contient pas son superviseur ou sa documentation : $relative"
        }
    }
    $hyperframesModule = @($catalog.modules | Where-Object { $_.id -eq 'hyperframes' })
    if ($hyperframesModule.Count -ne 1 -or
        @($hyperframesModule[0].available_native_commands) -notcontains 'hyperframes resources' -or
        @($hyperframesModule[0].available_native_commands) -notcontains 'hyperframes export-reference <mp4|webm|captions> <absolute-directory>') {
        throw 'Le catalogue HyperFrames installe ne publie pas les ressources de reference embarquees.'
    }
    $referenceCatalogText = & $launcher hyperframes resources
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue de ressources HyperFrames installe a echoue.' }
    $referenceCatalog = ($referenceCatalogText -join "`n") | ConvertFrom-Json
    if ($referenceCatalog.schema_version -ne 1 -or $referenceCatalog.format -ne 'track-content-hyperframes-reference-resources-v1' -or
        $referenceCatalog.resources.Count -ne 3) {
        throw 'Le catalogue des ressources HyperFrames doit publier MP4, WebM et VTT versionnes.'
    }
    $availableReferenceVideoCount = 0
    $missingOptionalReferenceVideoCount = 0
    foreach ($resourceId in @('mp4', 'webm', 'captions')) {
        $catalogEntry = @($referenceCatalog.resources | Where-Object { $_.id -eq $resourceId })
        if ($catalogEntry.Count -ne 1) {
            throw "Le catalogue HyperFrames doit publier exactement une entree $resourceId."
        }
        if (-not $catalogEntry[0].available) {
            if ($resourceId -eq 'captions' -or [string]::IsNullOrWhiteSpace([string]$catalogEntry[0].error)) {
                throw "Une ressource HyperFrames requise est indisponible : $resourceId"
            }
            $resourceDirectory = Join-Path $tempRoot (Join-Path 'hyperframes-reference' $resourceId)
            New-Item -ItemType Directory -Path $resourceDirectory -Force | Out-Null
            $missingExport = Invoke-NativeCommandCapture { & $launcher hyperframes export-reference $resourceId $resourceDirectory }
            if ($missingExport.ExitCode -eq 0) { throw "Export inattendu de la ressource absente : $resourceId" }
            $missingExportError = $missingExport.OutputText | ConvertFrom-Json
            if ($missingExportError.error.message -ne $catalogEntry[0].error) {
                throw "L'export HyperFrames ne signale pas l'indisponibilite attendue de la ressource facultative : $resourceId"
            }
            $missingOptionalReferenceVideoCount++
            continue
        }
        if ($resourceId -ne 'captions') { $availableReferenceVideoCount++ }
        $resourceDirectory = Join-Path $tempRoot (Join-Path 'hyperframes-reference' $resourceId)
        New-Item -ItemType Directory -Path $resourceDirectory -Force | Out-Null
        $exportText = & $launcher hyperframes export-reference $resourceId $resourceDirectory
        if ($LASTEXITCODE -ne 0) { throw "L'export HyperFrames installe a echoue : $resourceId" }
        $export = ($exportText -join "`n") | ConvertFrom-Json
        if ($export.schema_version -ne 1 -or $export.resource_id -ne $resourceId -or
            -not (Test-Path -LiteralPath $export.path -PathType Leaf) -or
            (Get-Item -LiteralPath $export.path).Length -ne $catalogEntry[0].size_bytes -or
            (Get-FileHash -LiteralPath $export.path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $catalogEntry[0].sha256) {
            throw "L'export HyperFrames installe ne correspond pas aux octets du catalogue : $resourceId"
        }
        if ($resourceId -ne 'captions') {
            $probeText = & (Join-Path $installRoot 'runtime/ffprobe.exe') -v error -show_entries 'stream=width,height,r_frame_rate' -show_entries 'format=duration' -of json $export.path
            if ($LASTEXITCODE -ne 0) { throw "FFprobe embarque ne peut pas lire la ressource HyperFrames $resourceId." }
            $probe = ($probeText -join "`n") | ConvertFrom-Json
            if ($probe.streams.Count -ne 1 -or $probe.streams[0].width -ne 1080 -or $probe.streams[0].height -ne 1920 -or
                $probe.streams[0].r_frame_rate -ne '30/1' -or [Math]::Abs([double]$probe.format.duration - 10.0) -gt 0.01) {
                throw "Les dimensions de reference HyperFrames different de la source web : $resourceId"
            }
        }
    }
    Write-Output "Test HyperFrames : $availableReferenceVideoCount video(s) de reference disponible(s), $missingOptionalReferenceVideoCount absente(s) et facultative(s); les ressources disponibles et le VTT ont ete verifies."
    foreach ($command in @(
        'artifacts <project-id>',
        'artifacts text <project-id> <artifact-id> [<offset-bytes> <limit-bytes>]',
        'artifacts export <project-id> <artifact-id> <absolute-destination>'
    )) {
        if ($catalog.artifact_commands -notcontains $command) {
            throw "Les commandes communes de consultation des resultats ne sont pas publiees dans le catalogue installe : $command"
        }
    }

    $scriptListText = & $launcher scripts list 2>&1
    $scriptListExitCode = $LASTEXITCODE
    if ($scriptListExitCode -ne 0) {
        throw "Le registre de scripts installe est inaccessible depuis le profil temporaire (code $scriptListExitCode) : $($scriptListText -join ' ')"
    }
    $scriptList = ($scriptListText -join "`n") | ConvertFrom-Json
    $scriptIds = @($scriptList.scripts | ForEach-Object { $_.id })
    if ($scriptList.schema_version -ne 1 -or $scriptIds -notcontains 'audio.tts-preflight' -or
        $scriptIds -notcontains 'audio.capcut-sync-preflight' -or $scriptIds -notcontains 'audio.capcut-sync-apply' -or
        $scriptIds -notcontains 'project.dossier-create' -or $scriptIds -contains 'desktop.project-dossier-create') {
        throw 'Le registre installe ne contient pas les commandes audio et synchronisation CapCut attendues, ou republie la voie historique de creation autonome.'
    }
    $voiceTtsV1Path = Join-Path $installRoot 'native/track-content-desktop/schemas/voice-tts-request.v1.schema.json'
    if (-not (Test-Path -LiteralPath $voiceTtsV1Path -PathType Leaf)) {
        throw 'Le schema TTS individuel v1 doit etre present dans le paquet installe.'
    }
    $voiceTtsV1Schema = Get-Content -LiteralPath $voiceTtsV1Path -Raw | ConvertFrom-Json
    if ($voiceTtsV1Schema.properties.schema_version.const -ne 1) {
        throw 'Le contrat TTS empaquete doit accepter uniquement le schema individuel v1.'
    }
    $entrypointAuditPath = Join-Path $installRoot 'native/track-content-desktop/packaging/agent-script-package-audit.mjs'
    if (-not (Test-Path -LiteralPath $entrypointAuditPath -PathType Leaf)) {
        throw 'The packaged agent script auditor is missing.'
    }
    $entrypointAuditText = & $node $entrypointAuditPath --verify $installRoot
    $entrypointAuditExitCode = $LASTEXITCODE
    $entrypointAudit = ($entrypointAuditText -join "`n") | ConvertFrom-Json
    # These disabled legacy CapCut writes stay registered and audited while their draft is unbound.
    $hiddenUnboundCapCutScriptCount = 4
    if ($entrypointAuditExitCode -ne 0 -or $entrypointAudit.schemaVersion -ne 1 -or
        ($entrypointAudit.registeredScripts - $scriptIds.Count) -ne $hiddenUnboundCapCutScriptCount -or
        $entrypointAudit.verifiedFiles -ne $entrypointAudit.referencedFiles -or
        $entrypointAudit.failures.Count -ne 0) {
        throw 'Agent script entrypoint audit failed.'
    }
    foreach ($relative in @('tools/project-dossier-manager.mjs', 'tools/project-dossier-desktop-runner.mjs', 'tools/capcut-comparison-service.mjs', 'tools/studio-broll-assemble.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours de creation locale Dossiers est absent du paquet installe : $relative"
        }
    }

    foreach ($relative in @('tools/capcut-draft-inspection.mjs', 'tools/capcut-draft-inspection-cli.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours d'inspection CapCut de la Classification des medias est absent du paquet installe : $relative"
        }
    }

    foreach ($relative in @('tools/capcut-caption-conversion-service.mjs', 'tools/capcut-caption-native-runner.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours de conversion des legendes CapCut est absent du paquet installe : $relative"
        }
    }
    $capcutToolText = & $launcher tool capcut
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue CapCut du binaire installe a echoue.' }
    $capcutTool = ($capcutToolText -join "`n") | ConvertFrom-Json
    $capcutScripts = @($capcutTool.module.available_script_ids)
    if ($capcutTool.schema_version -ne 1 -or $capcutTool.module.id -ne 'capcut' -or
        $capcutScripts -notcontains 'capcut.caption-conversion-preflight' -or
        $capcutScripts -notcontains 'capcut.caption-conversion-apply') {
        throw 'Le catalogue CapCut installe ne publie pas les scripts natifs de conversion des legendes.'
    }

    foreach ($relative in @('tools/motion-template-desktop-runner.mjs', 'resources/motion-template-catalog.v1.json')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le workspace Motion HyperFrames est absent du paquet installe : $relative"
        }
    }
    $motionTemplatesText = & $launcher motion templates catalog
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Motion HyperFrames installe ne peut pas etre lu par la CLI.' }
    $motionTemplates = ($motionTemplatesText -join "`n") | ConvertFrom-Json
    if ($motionTemplates.templates.Count -ne 123) { throw "Le paquet doit exposer 123 templates Motion, pas $($motionTemplates.templates.Count)." }
    $motionToolText = & $launcher tool motion
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Motion du binaire installe a echoue.' }
    $motionTool = ($motionToolText -join "`n") | ConvertFrom-Json
    if ([string]$motionTool.module.native_status -notmatch 'lecteur partage des artefacts') {
        throw 'Le catalogue Motion installe ne publie pas la consultation MP4 dans le lecteur partage Desktop.'
    }

    foreach ($moduleId in @('dynamic-text')) {
        $moduleToolText = & $launcher tool $moduleId
        if ($LASTEXITCODE -ne 0) { throw "Le catalogue $moduleId du binaire installe a echoue." }
        $moduleTool = ($moduleToolText -join "`n") | ConvertFrom-Json
        if ([string]$moduleTool.module.native_status -notmatch 'lecteur video partage') {
            throw "Le catalogue $moduleId installe ne publie pas l'apercu video partage."
        }
    }

    foreach ($relative in @('tools/capcut-voice-sync-native-service.mjs', 'tools/capcut-append-transaction-service.mjs', 'native/track-content-desktop/schemas/capcut-voice-sync-request.v1.schema.json')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le service de synchronisation vocale CapCut natif est absent du paquet installe : $relative"
        }
    }

    $dossiersToolText = & $launcher tool dossiers
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Dossiers du binaire installe a echoue.' }
    $dossiersTool = ($dossiersToolText -join "`n") | ConvertFrom-Json
    if ($dossiersTool.schema_version -ne 1 -or $dossiersTool.module.id -ne 'dossiers' -or
        $dossiersTool.module.available_script_ids -notcontains 'project.registry-audit' -or
        $dossiersTool.module.available_script_ids -contains 'desktop.project-dossier-create' -or
        $dossiersTool.module.available_native_commands -notcontains 'projects preview-create <title>' -or
        $dossiersTool.module.available_native_commands -notcontains 'projects create <title> --confirm' -or
        $dossiersTool.module.available_native_commands -notcontains 'projects sync' -or
        $dossiersTool.module.available_native_commands -contains 'dossiers project-create <request.json>') {
        throw 'Le catalogue Dossiers installe doit exposer le coordinateur canonique et retirer les anciennes voies de creation autonome.'
    }

    $voiceToolText = & $launcher tool voice
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Voix du binaire installe a echoue.' }
    $voiceTool = ($voiceToolText -join "`n") | ConvertFrom-Json
    if ($voiceTool.schema_version -ne 1 -or $voiceTool.module.id -ne 'voice' -or
        $voiceTool.module.available_script_ids -notcontains 'audio.capcut-sync-preflight' -or
        $voiceTool.module.available_script_ids -notcontains 'audio.capcut-sync-apply') {
        throw "Le catalogue Voix installe ne fournit pas le precontrole et l'action de synchronisation CapCut."
    }

    $capcutToolText = & $launcher tool capcut
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue CapCut du binaire installe a echoue.' }
    $capcutTool = ($capcutToolText -join "`n") | ConvertFrom-Json
    if ($capcutTool.schema_version -ne 1 -or $capcutTool.module.id -ne 'capcut' -or
        $capcutTool.module.available_native_commands -notcontains 'capcut audit <project-id>' -or
        $capcutTool.module.available_native_commands -notcontains 'capcut transitions-plan <request.json>') {
        throw 'Le catalogue du binaire installe ne fournit pas les commandes natives d audit et de planification CapCut.'
    }
    foreach ($relative in @('tools/capcut-control-native-service.mjs', 'tools/capcut-control-native-runner.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le service CapCut natif est absent du paquet installe : $relative"
        }
    }

    $ffmpeg = Join-Path $installRoot 'runtime/ffmpeg.exe'
    if (-not (Test-Path -LiteralPath $ffmpeg -PathType Leaf)) { throw 'FFmpeg manque au runtime installe; les previsualisations video ne pourront pas lire leur apercu video.' }

    $initializeDatabase = & $launcher operations package-smoke
    if ($LASTEXITCODE -ne 0) { throw 'Le schema SQLite installe ne peut pas etre initialise.' }
    $seedScript = Join-Path $tempRoot 'seed-project.mjs'
    $seedSource = @'
import { DatabaseSync } from "node:sqlite";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
const root = process.env.TRACK_CONTENT_DESKTOP_DATA_DIR;
const db = new DatabaseSync(path.join(root, "track-content.db"));
const title = "Package smoke test";
const draftId = "PACKAGE-SMOKE-DRAFT";
const now = Date.now();
db.prepare("INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?,?,1,'native',?,?)")
  .run("package-smoke", title, now, now);
const media = [{mediaId:"fixture:scene-7",sourceRef:"fixtures/scene-7.mp4",label:"Scene 7",kind:"video",surface:"asset",
  lineage:null,classification:"classified",segments:[{id:"fixture-origin",kind:"source-existante",detail:"brut",
    note:"Narration de test",addedAt:new Date(now).toISOString()}],treatments:[],
  addedAt:new Date(now).toISOString(),updatedAt:new Date(now).toISOString()}];
db.prepare("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,?,?,'native',?)")
  .run("package-smoke", title, JSON.stringify({media}), now);
db.prepare("INSERT INTO capcut_links(project_id,draft_id,studio_title,capcut_title,linked_at_ms) VALUES(?,?,?,?,?)")
  .run("package-smoke", draftId, title, title, now);
db.close();
const capcutRoot = path.join(process.env.LOCALAPPDATA, "CapCut/User Data/Projects/com.lveditor.draft");
const draftDirectory = path.join(capcutRoot, "package-smoke-draft");
await mkdir(draftDirectory, { recursive: true });
const segments = [0,1].map((index) => ({id:`SEG-${index}`,material_id:`MEDIA-${index}`,
  target_timerange:{start:index*1000000,duration:1000000},source_timerange:{start:0,duration:1000000},
  extra_material_refs:["TRANSITION-SMOKE"]}));
const draft = {id:draftId,name:title,version:360000,duration:2000000,fps:30,
  platform:{app_source:"cc",app_version:"9.2.0",os:"windows"},
  tracks:[{id:"VIDEO-1",type:"video",segments:[segments[0]]},{id:"VIDEO-2",type:"video",segments:[segments[1]]}],
  materials:{videos:[{id:"MEDIA-0",path:"C:/smoke/a.mp4"},{id:"MEDIA-1",path:"C:/smoke/b.mp4"}],
    transitions:[{id:"TRANSITION-SMOKE",type:"transition",name:"Package smoke transition"}]}};
const content = JSON.stringify(draft);
await writeFile(path.join(draftDirectory,"draft_content.json"),content);
await writeFile(path.join(draftDirectory,"template-2.tmp"),content);
await writeFile(path.join(draftDirectory,"draft_meta_info.json"),JSON.stringify({draft_id:draftId,draft_name:title}));
'@
    Set-Content -LiteralPath $seedScript -Value $seedSource -Encoding utf8
    & $node $seedScript
    if ($LASTEXITCODE -ne 0) { throw 'Impossible de creer le projet SQLite temporaire pour le precontrole installe.' }

    $mediaSearchText = & $launcher media search package-smoke 'SCENE-7 narration' 2>&1
    if ($LASTEXITCODE -ne 0) { throw "La recherche medias CLI installee a echoue : $($mediaSearchText -join ' ')" }
    $mediaSearch = ($mediaSearchText -join "`n") | ConvertFrom-Json
    if ($mediaSearch.schema_version -ne 1 -or $mediaSearch.project_id -ne 'package-smoke' -or
        $mediaSearch.query -ne 'SCENE-7 narration' -or $mediaSearch.media.Count -ne 1 -or
        $mediaSearch.media[0].mediaId -ne 'fixture:scene-7') {
        throw 'La recherche medias CLI installee ne retrouve pas le media synthetique par son identite et sa note.'
    }
    $mediaNoMatchText = & $launcher media search package-smoke 'term-no-match' 2>&1
    if ($LASTEXITCODE -ne 0) { throw "La recherche medias sans resultat a echoue : $($mediaNoMatchText -join ' ')" }
    $mediaNoMatch = ($mediaNoMatchText -join "`n") | ConvertFrom-Json
    if ($mediaNoMatch.media.Count -ne 0 -or $mediaNoMatch.summary.media_count -ne 0) {
        throw 'La recherche medias doit retourner un catalogue vide pour une requete sans correspondance.'
    }

    $agentInputs = Join-Path $installerProfileDataRoot 'agent-inputs'
    New-Item -ItemType Directory -Path $agentInputs -Force | Out-Null
    $dynamicTextRequestPath = Join-Path $agentInputs 'dynamic-text-smoke.json'
    $dynamicTextRequest = [ordered]@{
        schema_version = 1
        request_id = 'f9ebc0d4-4b7c-4ed9-95fc-345c814ff4b8'
        project_id = 'package-smoke'
        quality = 'preview'
        draft = [ordered]@{
            version = 1; templateId = 'clean-captions'; title = 'Titre de test'; text = 'Bonjour monde'
            durationSeconds = 3
            cues = @(
                [ordered]@{ id = 'cue-0001'; text = 'Bonjour'; startUs = 0; durationUs = 1500000; role = 'important'; emphasis = $true },
                [ordered]@{ id = 'cue-0002'; text = 'monde'; startUs = 1500000; durationUs = 1500000; role = 'cta'; emphasis = $true }
            )
            showProgress = $true; accentColor = '#c9f467'; backgroundColor = '#111827'; updatedAt = '2026-10-02T00:00:00.000Z'
        }
        template = [ordered]@{
            id = 'clean-captions'; version = 1; name = 'Sous-titre propre'; description = 'Lecture stable.'; useCase = 'Voix off.'
            safeZone = 'lower'; maxLines = 2; fontSize = 54; fontWeight = 700; letterSpacing = 0
            primaryColor = '#ffffff'; accentColor = '#c9f467'; backgroundColor = '#111827'
            enterEffect = 'fade-up'; activeEffect = 'highlight-word'; capcutEditable = $true; tags = @('sous-titre')
        }
    }
    [IO.File]::WriteAllText($dynamicTextRequestPath, ($dynamicTextRequest | ConvertTo-Json -Depth 12 -Compress), [Text.UTF8Encoding]::new($false))
    $dynamicTextScriptRequestPath = Join-Path $tempRoot 'dynamic-text-agent-request.json'
    $dynamicTextScriptRequest = [ordered]@{
        schema_version = 1; script_id = 'video.dynamic-text-preflight'; project_id = 'package-smoke'
        inputs = @{ requestPath = $dynamicTextRequestPath }
    }
    [IO.File]::WriteAllText($dynamicTextScriptRequestPath, ($dynamicTextScriptRequest | ConvertTo-Json -Depth 8 -Compress), [Text.UTF8Encoding]::new($false))
    $previousDynamicTextDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $installerProfileDataRoot
        $dynamicTextPreflightText = & $launcher scripts run $dynamicTextScriptRequestPath 2>&1
        $dynamicTextPreflightExitCode = $LASTEXITCODE
    } finally {
        if ($null -eq $previousDynamicTextDataDir) { Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue }
        else { $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previousDynamicTextDataDir }
    }
    if ($dynamicTextPreflightExitCode -ne 0) { throw "Le precontrole Texte dynamique du paquet installe a echoue : $($dynamicTextPreflightText -join ' ')" }
    $dynamicTextRun = ($dynamicTextPreflightText -join "`n") | ConvertFrom-Json
    if ($dynamicTextRun.schema_version -ne 1 -or $dynamicTextRun.run.status -ne 'completed') {
        throw 'Le script agent de precontrole Texte dynamique ne termine pas avec succes.'
    }
    $dynamicTextStdout = @($dynamicTextRun.run.logs | Where-Object stream -eq 'stdout' | ForEach-Object message) -join "`n"
    if ($dynamicTextStdout -notmatch 'track-content-dynamic-text-preflight-v1' -or
        $dynamicTextStdout -notmatch '"ready":true' -or $dynamicTextStdout -notmatch '"width":540' -or
        $dynamicTextStdout -notmatch '"height":960' -or
        (Test-Path -LiteralPath (Join-Path $dataRoot 'artifacts/dynamic-text')) -or
        (Test-Path -LiteralPath (Join-Path $installerProfileDataRoot 'artifacts/dynamic-text'))) {
        throw 'Le precontrole Texte dynamique installe doit valider les dimensions portrait et ne creer aucun dossier de rendu.'
    }

    $transitionRequest = Join-Path $tempRoot 'capcut-transition-plan.json'
    [IO.File]::WriteAllText($transitionRequest, '{"schema_version":1,"project_id":"package-smoke","action":"remove-all"}', [Text.UTF8Encoding]::new($false))
    $transitionPlanText = & $launcher capcut transitions-plan $transitionRequest 2>&1
    if ($LASTEXITCODE -ne 0) { throw "Le planificateur CapCut installe a echoue : $($transitionPlanText -join ' ')" }
    $transitionPlan = ($transitionPlanText -join "`n") | ConvertFrom-Json
    if ($transitionPlan.format -ne 'track-content-capcut-transition-plan-v1' -or
        $transitionPlan.projectId -ne 'package-smoke' -or $transitionPlan.draftId -ne 'PACKAGE-SMOKE-DRAFT' -or
        $transitionPlan.action -ne 'remove-all' -or $transitionPlan.audit.transitionMaterialCount -ne 1) {
        throw 'Le planificateur CapCut installe ne conserve pas le lien exact et le plan attendu.'
    }

    $dossierRegistry = Join-Path $dataRoot 'project-dossiers'
    New-Item -ItemType Directory -Path (Join-Path $dossierRegistry '_registry') -Force | Out-Null
    $dossierIndex = '# Index importe' + [Environment]::NewLine + ('- Dernier identifiant attribu' + [char]0x00E9 + ' : `00000000`') + [Environment]::NewLine
    [IO.File]::WriteAllText((Join-Path $dossierRegistry '_registry/Index.md'), $dossierIndex, [Text.UTF8Encoding]::new($false))
    $dossierPreviewResult = Invoke-NativeCommandCapture { & $launcher dossiers preview-create package-smoke }
    if ($dossierPreviewResult.ExitCode -eq 0) {
        throw 'La creation Dossiers directe ne doit pas contourner le coordinateur du registre canonique.'
    }
    $dossierPreview = $dossierPreviewResult.OutputText | ConvertFrom-Json
    if ($dossierPreview.schema_version -ne 1 -or $dossierPreview.ok -ne $false -or
        $dossierPreview.error.code -ne 'command_failed' -or
        $dossierPreview.error.message -notlike '*project-dossier-manager.mjs*') {
        throw "Le refus Dossiers ne mentionne pas le gestionnaire canonique : $($dossierPreviewResult.OutputText)"
    }
    $unexpectedDossierDirectories = @(Get-ChildItem -LiteralPath $dossierRegistry -Directory | Where-Object Name -ne '_registry')
    if ($unexpectedDossierDirectories.Count -gt 0) {
        throw 'Le refus de creation Dossiers a cree un dossier sous le registre canonique.'
    }
    Write-Output 'Test du paquet : creation Dossiers directe refusee sous project/; coordinateur canonique indique, aucun dossier cree.'

    $env:TRACK_CONTENT_TEST_PACKAGE_ROOT = $installRoot
    $env:TRACK_CONTENT_DESKTOP_EXECUTABLE = $launcher
    $env:TRACK_CONTENT_RESOURCE_LEASE = $null
    $env:TRACK_RESOURCE_SCHEDULER_DIR = Join-Path $dataRoot 'resource-scheduler'
    $speechRunnerTest = Join-Path $installRoot 'tests/speech-native-runner.test.mjs'
    $speechRunnerOutput = & $node --disable-warning=ExperimentalWarning --test $speechRunnerTest 2>&1
    $speechRunnerExitCode = $LASTEXITCODE
    $speechRunnerOutputText = $speechRunnerOutput -join "`n"
    $speechTestCountMatch = [regex]::Match($speechRunnerOutputText, '(?m)^# tests (\d+)$')
    $speechPassCountMatch = [regex]::Match($speechRunnerOutputText, '(?m)^# pass (\d+)$')
    $speechFailCountMatch = [regex]::Match($speechRunnerOutputText, '(?m)^# fail (\d+)$')
    $speechSkipCountMatch = [regex]::Match($speechRunnerOutputText, '(?m)^# skipped (\d+)$')
    $speechTestCount = if ($speechTestCountMatch.Success) { [int]$speechTestCountMatch.Groups[1].Value } else { 0 }
    $speechPassCount = if ($speechPassCountMatch.Success) { [int]$speechPassCountMatch.Groups[1].Value } else { -1 }
    if ($speechRunnerExitCode -ne 0 -or $speechTestCount -lt 1 -or $speechPassCount -ne $speechTestCount -or
        -not $speechFailCountMatch.Success -or [int]$speechFailCountMatch.Groups[1].Value -ne 0 -or
        ($speechSkipCountMatch.Success -and [int]$speechSkipCountMatch.Groups[1].Value -ne 0)) {
        throw "Le contrat du runner Paroles natif a echoue dans l'installation : $($speechRunnerOutput -join ' ')"
    }
    $ttsRunnerTest = Join-Path $installRoot 'tests/native-tts-runner.test.mjs'
    $ttsRunnerOutput = & $node --disable-warning=ExperimentalWarning --test $ttsRunnerTest 2>&1
    $ttsRunnerExitCode = $LASTEXITCODE
    $ttsRunnerOutputText = $ttsRunnerOutput -join "`n"
    $ttsTestCountMatch = [regex]::Match($ttsRunnerOutputText, '(?m)^# tests (\d+)$')
    $ttsPassCountMatch = [regex]::Match($ttsRunnerOutputText, '(?m)^# pass (\d+)$')
    $ttsFailCountMatch = [regex]::Match($ttsRunnerOutputText, '(?m)^# fail (\d+)$')
    $ttsSkipCountMatch = [regex]::Match($ttsRunnerOutputText, '(?m)^# skipped (\d+)$')
    $ttsTestCount = if ($ttsTestCountMatch.Success) { [int]$ttsTestCountMatch.Groups[1].Value } else { 0 }
    $ttsPassCount = if ($ttsPassCountMatch.Success) { [int]$ttsPassCountMatch.Groups[1].Value } else { -1 }
    if ($ttsRunnerExitCode -ne 0 -or $ttsTestCount -lt 1 -or $ttsPassCount -ne $ttsTestCount -or
        -not $ttsFailCountMatch.Success -or [int]$ttsFailCountMatch.Groups[1].Value -ne 0 -or
        ($ttsSkipCountMatch.Success -and [int]$ttsSkipCountMatch.Groups[1].Value -ne 0)) {
        throw "Le contrat Edge TTS natif a echoue dans l'installation : $($ttsRunnerOutput -join ' ')"
    }
    $nativeScriptBridgeTest = Join-Path $installRoot 'tests/native-script-bridge-policy.test.mjs'
    $nativeScriptBridgeOutput = & $node --disable-warning=ExperimentalWarning --test $nativeScriptBridgeTest 2>&1
    $nativeScriptBridgeExitCode = $LASTEXITCODE
    $nativeScriptBridgeOutputText = $nativeScriptBridgeOutput -join "`n"
    if ($nativeScriptBridgeExitCode -ne 0 -or
        $nativeScriptBridgeOutputText -notmatch 'native script bridge hides unbound CapCut writes' -or
        $nativeScriptBridgeOutputText -notmatch '# pass 1' -or $nativeScriptBridgeOutputText -match '# skipped [1-9]') {
        throw "Le pont Desktop a expose une action CapCut non liee dans l'installation : $($nativeScriptBridgeOutput -join ' ')"
    }
    # Exercise the Rust supervisor against the same per-user scheduler used by
    # the installed Node scripts, from a working directory outside the repo.
    $workerSource = Join-Path $tempRoot 'native-worker-source.csv'
    $workerRequest = Join-Path $tempRoot 'native-worker-request.json'
    [IO.File]::WriteAllText($workerSource, "label,value`nfixture,7`n", [Text.UTF8Encoding]::new($false))
    $workerSourceHash = (Get-FileHash -LiteralPath $workerSource -Algorithm SHA256).Hash
    $workerRequestValue = @{
        schema_version = 1; recipe_id = 'data-explainer'; project_id = 'package-smoke'; project_title = 'Package smoke test'
        brief = 'Inspect the fixture CSV before the agent plans the explanation.'
        inputs = @{ data_source = $workerSource }
    } | ConvertTo-Json -Depth 5
    [IO.File]::WriteAllText($workerRequest, $workerRequestValue, [Text.UTF8Encoding]::new($false))
    $workerCreate = & $launcher create $workerRequest
    if ($LASTEXITCODE -ne 0) { throw 'La creation du plan natif de controle a echoue.' }
    $workerPlan = ($workerCreate -join "`n") | ConvertFrom-Json
    foreach ($iteration in 1..2) {
        $workerChecks = & $launcher run-checks $workerPlan.run_id 2>&1
        if ($LASTEXITCODE -ne 0) { throw "Le worker natif installe ne trouve pas son bail partage : $($workerChecks -join ' ')" }
        $workerResult = ($workerChecks -join "`n") | ConvertFrom-Json
        $localTask = @($workerResult.tasks | Where-Object { $_.id -eq 'inspect-data' })
        if ($workerResult.status -ne 'checks_completed' -or $localTask.Count -ne 1 -or $localTask[0].status -ne 'completed') {
            throw 'Le controle local du CSV installe ou sa reprise a echoue.'
        }
    }
    if ((Get-FileHash -LiteralPath $workerSource -Algorithm SHA256).Hash -ne $workerSourceHash) { throw 'Le worker a modifie le CSV source.' }
    $dossierCreateTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-project-dossier-create.test.mjs'
    $dossierCreateTestOutput = & $node --test $dossierCreateTest 2>&1
    $dossierCreateTestExitCode = $LASTEXITCODE
    $dossierCreateTestOutputText = $dossierCreateTestOutput -join "`n"
    if ($dossierCreateTestExitCode -ne 0 -or $dossierCreateTestOutputText -notmatch 'packaged runner refuses direct project/ creation without mutating the Dossier registry or CapCut draft' -or $dossierCreateTestOutputText -notmatch '# pass 1' -or $dossierCreateTestOutputText -match '# skipped 1') {
        throw "Le runner Dossiers empaquete n'a pas refuse la creation directe sans mutation sur le profil CapCut synthetique (code $dossierCreateTestExitCode) : $($dossierCreateTestOutput -join ' ')"
    }

    $brollTest = Join-Path $installRoot 'tests/studio-broll-assemble.test.mjs'
    $brollOutput = & $node --disable-warning=ExperimentalWarning --test $brollTest 2>&1
    $brollExitCode = $LASTEXITCODE
    $brollOutputText = $brollOutput -join "`n"
    if ($brollExitCode -ne 0 -or $brollOutputText -notmatch '# pass 4' -or
        $brollOutputText -match '# skipped [1-9]') {
        throw "Le runner B-roll Studio charge depuis le paquet installe a echoue (code $brollExitCode) : $($brollOutput -join ' ')"
    }

    $captionTest = Join-Path $installRoot 'tests/capcut-caption-native-runner.test.mjs'
    $captionOutput = & $node --disable-warning=ExperimentalWarning --test $captionTest 2>&1
    $captionExitCode = $LASTEXITCODE
    $captionOutputText = $captionOutput -join "`n"
    if ($captionExitCode -ne 0 -or $captionOutputText -notmatch '# pass 4' -or
        $captionOutputText -match '# skipped [1-9]') {
        throw "Les services de conversion des legendes depuis le paquet installe ont echoue (code $captionExitCode) : $($captionOutput -join ' ')"
    }

    foreach ($relative in @(
        'tools/capcut-frame-animation-service.mjs', 'tools/capcut-frame-animation-native-runner.mjs',
        'native/track-content-desktop/packaging/test-capcut-append-runtime.mjs'
    )) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours d'ajout de piste CapCut est absent du paquet installe : $relative"
        }
    }
    $capcutAppendTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-capcut-append-runtime.mjs'
    $capcutAppendStdout = Join-Path $tempRoot 'capcut-append.stdout.txt'
    $capcutAppendStderr = Join-Path $tempRoot 'capcut-append.stderr.txt'
    $capcutAppendProcess = Start-Process -FilePath $node -ArgumentList @('--disable-warning=ExperimentalWarning', ('"' + $capcutAppendTest + '"')) `
        -WorkingDirectory $installRoot -Wait -PassThru -NoNewWindow -RedirectStandardOutput $capcutAppendStdout -RedirectStandardError $capcutAppendStderr
    $capcutAppendExitCode = $capcutAppendProcess.ExitCode
    $capcutAppendOutput = @()
    if (Test-Path -LiteralPath $capcutAppendStdout) { $capcutAppendOutput += Get-Content -LiteralPath $capcutAppendStdout -Encoding UTF8 }
    if (Test-Path -LiteralPath $capcutAppendStderr) { $capcutAppendOutput += Get-Content -LiteralPath $capcutAppendStderr -Encoding UTF8 }
    $capcutAppendOutputText = $capcutAppendOutput -join "`n"
    if ($capcutAppendExitCode -ne 0 -or $capcutAppendOutputText -notmatch 'Paquet CapCut valide : animation des captures ajoutee comme nouvelle piste') {
        throw "L'ajout empaquete de la piste Animation des captures a echoue sur le brouillon synthetique (code $capcutAppendExitCode) : $($capcutAppendOutput -join ' ')"
    }

    $runner = Join-Path $installRoot 'tools/hyperframes-native-runner.mjs'
    $speechSeparationTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-speech-separation-runtime.mjs'
    if (-not (Test-Path -LiteralPath $speechSeparationTest -PathType Leaf)) { throw 'Le test de separation Paroles sur copie est absent.' }
    & $node --disable-warning=ExperimentalWarning $speechSeparationTest
    if ($LASTEXITCODE -ne 0) { throw 'La separation Paroles sur copie synthetique a echoue dans le paquet installe.' }

    $hyperFramesProjectDirectory = Join-Path $smokeProjectRoot '00000008'
    $hyperFramesCompositionRoot = Join-Path $hyperFramesProjectDirectory 'production/hyperframes'
    New-Item -ItemType Directory -Path (Join-Path $hyperFramesCompositionRoot 'vendor'),$installerProfileDataRoot -Force | Out-Null
    $hyperFramesInfo = @(
        '# Dossier de smoke HyperFrames',
        '',
        '- Titre exact du projet : `Packaged HyperFrames smoke`',
        '- Identifiant Studio (`projectId`) : `package-smoke`',
        '- Identifiant CapCut (`draftId`) : `PACKAGE-SMOKE-DRAFT`',
        ''
    ) -join "`n"
    [IO.File]::WriteAllText((Join-Path $hyperFramesProjectDirectory 'Info.md'),$hyperFramesInfo,[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $hyperFramesCompositionRoot 'index.html'),'<html><body><div class="clip" data-duration="2"></div></body></html>',[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $hyperFramesCompositionRoot 'hyperframes.json'),'{"paths":{"assets":"assets"}}',[Text.UTF8Encoding]::new($false))
    [IO.File]::WriteAllText((Join-Path $hyperFramesCompositionRoot 'vendor/gsap.min.js'),'/* isolated package smoke fixture */',[Text.UTF8Encoding]::new($false))
    $hyperFramesDatabaseFixture = Join-Path $tempRoot 'hyperframes-preflight-database.mjs'
    $hyperFramesDatabaseFixtureSource = @'
import path from "node:path";
import { DatabaseSync } from "node:sqlite";
const database = new DatabaseSync(path.join(process.env.TRACK_CONTENT_DESKTOP_DATA_DIR, "track-content.db"));
database.exec(`CREATE TABLE IF NOT EXISTS project_registry (
  folder_id TEXT PRIMARY KEY, project_id TEXT NOT NULL UNIQUE, title TEXT NOT NULL, draft_id TEXT UNIQUE,
  archived INTEGER NOT NULL, link_status TEXT NOT NULL, observed_capcut_title TEXT, link_issue TEXT,
  source_fingerprint TEXT NOT NULL, updated_at_ms INTEGER NOT NULL
)`);
database.prepare(`INSERT OR REPLACE INTO project_registry
  (folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
  VALUES (?,?,?,?,?,?,?,?,?,?)`).run(
    "00000008", "package-smoke", "Packaged HyperFrames smoke", "PACKAGE-SMOKE-DRAFT", 0,
    "verified", "Packaged HyperFrames smoke", "", "package-smoke-fixture-v1", Date.now(),
  );
database.close();
'@
    [IO.File]::WriteAllText($hyperFramesDatabaseFixture,$hyperFramesDatabaseFixtureSource,[Text.UTF8Encoding]::new($false))
    $previousHyperFramesDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $installerProfileDataRoot
        & $node $hyperFramesDatabaseFixture
        if ($LASTEXITCODE -ne 0) { throw 'La fixture SQLite temporaire HyperFrames est invalide.' }
        $preflightText = & $node $runner --action preflight --project-id package-smoke --quality preview
        $hyperFramesPreflightExitCode = $LASTEXITCODE
    } finally {
        if ($null -eq $previousHyperFramesDataDir) { Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue }
        else { $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previousHyperFramesDataDir }
    }
    if ($hyperFramesPreflightExitCode -ne 0) { throw 'Le runner HyperFrames installe a echoue pendant son precontrole.' }
    $preflight = ($preflightText -join "`n") | ConvertFrom-Json
    if (-not $preflight.ready -or $preflight.project.projectId -ne 'package-smoke' -or
        $preflight.projectFolderId -ne '00000008' -or $preflight.compositionRoot -ne $hyperFramesCompositionRoot) {
        throw "Precontrole HyperFrames installe bloque ou hors de la fixture project/ isolee : $($preflight.blockers -join ' ')"
    }

    $composition = Join-Path $installRoot 'resources/hyperframes-lab'
    $hyperframesCli = Join-Path $installRoot 'runtime/hyperframes/node_modules/hyperframes/bin/hyperframes.mjs'
    $hyperframesCliBundle = Join-Path $installRoot 'runtime/hyperframes/node_modules/hyperframes/dist/cli.js'
    $hyperframesSource = Get-Content -LiteralPath $hyperframesCliBundle -Raw
    if ($hyperframesSource -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1' -or
        $hyperframesSource -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1' -or
        $hyperframesSource -notmatch 'TRACK_CONTENT_DESKTOP_GPU_PROBE_TIMEOUT_PATCH_V1' -or
        $hyperframesSource -notmatch 'TRACK_CONTENT_DESKTOP_HIDDEN_PREVIEW_PATCH_V1' -or
        $hyperframesSource -match 'mod\.checkForUpdate\(\)\.catch\(\(\) => null\)' -or
        $hyperframesSource -match 'mod\.checkSkillsForUpdate\(\)\.catch\(\(\) => null\)') {
        throw "Le moteur HyperFrames installe n'est pas configure pour rester hors ligne et versionne avec Desktop."
    }
    $networkGuard = Join-Path $tempRoot 'block-network.mjs'
    $networkLog = Join-Path $tempRoot 'network-attempts.log'
    $networkGuardSource = @'
import { appendFile } from "node:fs/promises";
globalThis.fetch = async (input) => {
  await appendFile(process.env.TRACK_CONTENT_DESKTOP_PACKAGE_NET_LOG, `${String(input)}\n`, "utf8");
  throw new Error(`Network access blocked during package verification: ${String(input)}`);
};
'@
    Set-Content -LiteralPath $networkGuard -Value $networkGuardSource -Encoding utf8
    $env:TRACK_CONTENT_DESKTOP_PACKAGE_NET_LOG = $networkLog
    $env:NODE_OPTIONS = '--import=' + ([Uri]::new($networkGuard).AbsoluteUri)
    $checkStdout = Join-Path $tempRoot 'hyperframes-check.stdout.txt'
    $checkStderr = Join-Path $tempRoot 'hyperframes-check.stderr.txt'
    Push-Location $composition
    try {
        $checkProcess = Start-Process -FilePath $node -ArgumentList @('"' + $hyperframesCli + '"', 'check', '--no-browser-gpu') `
            -WorkingDirectory $composition -Wait -PassThru -NoNewWindow `
            -RedirectStandardOutput $checkStdout -RedirectStandardError $checkStderr
        $checkOutput = @()
        if (Test-Path -LiteralPath $checkStdout) { $checkOutput += Get-Content -LiteralPath $checkStdout -Encoding UTF8 }
        if (Test-Path -LiteralPath $checkStderr) { $checkOutput += Get-Content -LiteralPath $checkStderr -Encoding UTF8 }
        if ($checkProcess.ExitCode -ne 0) { throw "Le controle HyperFrames depuis le paquet temporaire a echoue (code $($checkProcess.ExitCode)) : $($checkOutput -join ' ')" }
        if (Test-Path -LiteralPath $networkLog) { throw "Le moteur installe a tente un acces reseau : $((Get-Content -LiteralPath $networkLog) -join ', ')" }
        if (($checkOutput -join "`n") -match 'Fetched .*Google Fonts') { throw 'Le bundle installe a tente de recuperer une police sur le reseau.' }
        if (($checkOutput -join "`n") -notmatch 'Check passed') { throw "Le moteur installe ne valide pas la composition." }
    } finally { Pop-Location }

    if ($RenderHyperFrames) {
        Write-Output 'Test du paquet : rendu HyperFrames reel et annulation.'
        & $node --test (Join-Path $installRoot 'native/track-content-desktop/packaging/test-hyperframes-render.test.mjs')
        if ($LASTEXITCODE -ne 0) { throw 'Le rendu HyperFrames depuis le runtime installe a echoue.' }
        if (Test-Path -LiteralPath $networkLog) { throw "Le rendu installe a tente un acces reseau : $((Get-Content -LiteralPath $networkLog) -join ', ')" }
    }

    Write-Output 'Test du paquet : modeles Whisper et VAD embarques, chargement CPU hors depot.'
    $whisperRuntimeTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-whisper-runtime.test.mjs'
    if (-not (Test-Path -LiteralPath $whisperRuntimeTest -PathType Leaf)) { throw 'Le test des modeles Whisper embarques est absent.' }
    & $node --test $whisperRuntimeTest
    if ($LASTEXITCODE -ne 0) { throw 'Le chargement des modeles Whisper/VAD depuis le paquet installe a echoue.' }

    $sentinel = Join-Path $dataRoot 'package-test-data.txt'
    Set-Content -LiteralPath $sentinel -Value 'keep after uninstall' -NoNewline
    & $windowsPowerShell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $package 'Uninstall-TrackContentDesktop.ps1') -LocalAppDataRoot $localAppDataRoot
    if ($LASTEXITCODE -ne 0) { throw 'Le script de desinstallation inclus dans le ZIP a echoue.' }
    if (Test-Path -LiteralPath $installRoot) { throw 'La desinstallation temporaire a laisse les fichiers applicatifs.' }
    if (-not (Test-Path -LiteralPath $sentinel -PathType Leaf)) { throw 'La desinstallation a supprime les donnees Desktop temporaires.' }
    Write-Output "Paquet natif verifie hors depot : USERPROFILE/stockage Desktop installateur sous tempRoot, installation par utilisateur, demarrages GUI avec override et fallback USERPROFILE temporaire, base locale, CLI 18/0, $($scriptIds.Count) scripts exposes sur $($entrypointAudit.registeredScripts) enregistres (4 ecritures CapCut non liees masquees), $($entrypointAudit.verifiedFiles) points d'entree haches, apercus D1/navigateur et import D1 applique/rejoue sur fixture avec base Desktop isolee, recherche medias et precontrole Texte dynamique HyperFrames/FFmpeg/Chromium, synchronisation vocale, Compilation CapCut, assemblage B-roll Studio et conversion des legendes CapCut allowlistees, refus du runner Dossiers direct sous project/ sans mutation sur fixture CapCut, append Comparaison execute depuis les services empaquetes, tests Compilation, B-roll Studio et legendes Pro charges depuis les services empaquetes, ajout Variation visuelle et Animation des captures sur de nouvelles pistes synthetiques, apercu Dossiers en lecture seule, audit/plan CapCut, services CapCut embarques, precontrole HyperFrames pret et donnees conservees apres desinstallation."
    $testCompleted = $true
} catch {
    Write-Output "Echec du test du paquet : $($_.Exception.Message)"
    if ($KeepFailedProfile) { Write-Output "Profil de diagnostic conserve : $tempRoot" }
    throw
} finally {
    if ($installerGuardProcess) {
        $installerGuardProcess.Refresh()
        if (-not $installerGuardProcess.HasExited) { Stop-Process -Id $installerGuardProcess.Id -Force -ErrorAction SilentlyContinue }
        Wait-Process -Id $installerGuardProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
    }
    if ($installerGuardExecutable -and (Test-Path -LiteralPath $installerGuardExecutable -PathType Leaf)) {
        Remove-Item -LiteralPath $installerGuardExecutable -Force -ErrorAction SilentlyContinue
    }
    if ($guiProcess) {
        $guiProcess.Refresh()
        if (-not $guiProcess.HasExited) { Stop-Process -Id $guiProcess.Id -Force -ErrorAction SilentlyContinue }
    }
    if ($outsideLocationPushed) { Pop-Location }
    foreach ($name in $envNames) {
        if ($null -eq $oldEnvironment[$name]) { [Environment]::SetEnvironmentVariable($name, $null, 'Process') }
        else { [Environment]::SetEnvironmentVariable($name, $oldEnvironment[$name], 'Process') }
    }
    $tempFull = [IO.Path]::GetFullPath($tempRoot)
    $tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    if (($testCompleted -or -not $KeepFailedProfile) -and
        $tempFull.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase) -and
        $tempFull.Length -gt $tempBase.Length -and (Test-Path -LiteralPath $tempFull)) {
        Remove-Item -LiteralPath $tempFull -Recurse -Force
    }
}
