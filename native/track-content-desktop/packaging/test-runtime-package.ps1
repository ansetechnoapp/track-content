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
$localAppDataRoot = Join-Path $tempRoot 'LocalAppData'
$roamingRoot = Join-Path $tempRoot 'Roaming'
$installRoot = Join-Path $localAppDataRoot 'Programs/Track Content Desktop'
$dataRoot = Join-Path $localAppDataRoot 'TrackContent/Desktop'
$package = $null
$manifest = $null
$node = $null
$launcher = $null
$envNames = @(
    'LOCALAPPDATA', 'APPDATA', 'TRACK_CONTENT_DESKTOP_DATA_DIR', 'TRACK_CONTENT_DESKTOP_RUNTIME_DIR',
    'TRACK_CONTENT_DESKTOP_RESOURCES_DIR', 'TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH',
    'TRACK_CONTENT_DESKTOP_FFMPEG_PATH', 'HYPERFRAMES_BROWSER_PATH', 'HYPERFRAMES_NO_TELEMETRY',
    'NODE_OPTIONS', 'TRACK_CONTENT_DESKTOP_PACKAGE_NET_LOG', 'TRACK_CONTENT_TEST_PACKAGE_ROOT', 'TRACK_CONTENT_DESKTOP_EXECUTABLE',
    'TRACK_CONTENT_RESOURCE_LEASE', 'TRACK_RESOURCE_SCHEDULER_DIR'
)
$oldEnvironment = @{}
foreach ($name in $envNames) { $oldEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$outsideLocationPushed = $false
$guiProcess = $null
$testCompleted = $false

try {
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
    Write-Output 'Test du paquet : vérification du manifeste et installation isolée.'
    $windowsPowerShell = Join-Path $env:SystemRoot 'System32/WindowsPowerShell/v1.0/powershell.exe'
    if (-not (Test-Path -LiteralPath $windowsPowerShell -PathType Leaf)) { throw "Windows PowerShell 5.1 est requis pour tester l’installation sans profil." }
    & $windowsPowerShell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $package 'Install-TrackContentDesktop.ps1') -PackageRoot $package -LocalAppDataRoot $localAppDataRoot -SkipShortcut
    if ($LASTEXITCODE -ne 0) { throw "Le script d’installation inclus dans le ZIP a échoué." }

    $env:TRACK_CONTENT_DESKTOP_RUNTIME_DIR = Join-Path $installRoot 'runtime'
    $env:TRACK_CONTENT_DESKTOP_RESOURCES_DIR = Join-Path $installRoot 'resources'
    $env:TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH = Join-Path $installRoot 'runtime/hyperframes/chrome/chrome-headless-shell.exe'
    $env:TRACK_CONTENT_DESKTOP_FFMPEG_PATH = Join-Path $installRoot 'runtime/ffmpeg.exe'
    $env:HYPERFRAMES_BROWSER_PATH = $env:TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH
    $env:HYPERFRAMES_NO_TELEMETRY = '1'

    $outsideWorkDirectory = Join-Path $tempRoot 'outside-repository'
    New-Item -ItemType Directory -Path $outsideWorkDirectory -Force | Out-Null
    Push-Location -LiteralPath $outsideWorkDirectory
    $outsideLocationPushed = $true

    $guiProcess = Start-Process -FilePath $launcher -WorkingDirectory $outsideWorkDirectory -WindowStyle Hidden -PassThru
    $guiReady = $false
    for ($attempt = 0; $attempt -lt 15; $attempt++) {
        $guiProcess.Refresh()
        if ($guiProcess.HasExited) { throw "La GUI Desktop a quitté pendant son démarrage (code $($guiProcess.ExitCode))." }
        if (Test-Path -LiteralPath (Join-Path $dataRoot 'track-content.db') -PathType Leaf) { $guiReady = $true; break }
        Start-Sleep -Seconds 1
    }
    if (-not $guiReady) { throw "La GUI Desktop est restée active mais n’a pas initialisé la base locale dans le délai imparti." }
    Stop-Process -Id $guiProcess.Id -Force
    Wait-Process -Id $guiProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
    $guiProcess = $null
    Write-Output 'Test du paquet : démarrage GUI avec le chemin de données explicite réussi.'

    $fallbackLocalAppDataRoot = Join-Path $tempRoot 'FallbackLocalAppData'
    $fallbackDataRoot = Join-Path $fallbackLocalAppDataRoot 'TrackContent/Desktop'
    $previousLocalAppData = [Environment]::GetEnvironmentVariable('LOCALAPPDATA', 'Process')
    $previousDesktopDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        New-Item -ItemType Directory -Path $fallbackLocalAppDataRoot -Force | Out-Null
        $env:LOCALAPPDATA = $fallbackLocalAppDataRoot
        Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue
        if ([Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')) {
            throw "Le précontrôle du démarrage par défaut n’a pas supprimé TRACK_CONTENT_DESKTOP_DATA_DIR."
        }
        Write-Output 'Test du paquet : démarrage GUI sans override des données, vérification du fallback LOCALAPPDATA.'
        $guiProcess = Start-Process -FilePath $launcher -WorkingDirectory $outsideWorkDirectory -WindowStyle Hidden -PassThru
        $fallbackGuiReady = $false
        for ($attempt = 0; $attempt -lt 15; $attempt++) {
            $guiProcess.Refresh()
            if ($guiProcess.HasExited) { throw "La GUI Desktop a quitté pendant le démarrage sans override (code $($guiProcess.ExitCode))." }
            if (Test-Path -LiteralPath (Join-Path $fallbackDataRoot 'track-content.db') -PathType Leaf) { $fallbackGuiReady = $true; break }
            Start-Sleep -Seconds 1
        }
        if (-not $fallbackGuiReady) { throw "La GUI Desktop n’a pas initialisé la base au chemin par défaut : $fallbackDataRoot" }
        Stop-Process -Id $guiProcess.Id -Force
        Wait-Process -Id $guiProcess.Id -Timeout 10 -ErrorAction SilentlyContinue
        $guiProcess = $null
    } finally {
        if ($guiProcess) {
            $guiProcess.Refresh()
            if (-not $guiProcess.HasExited) { Stop-Process -Id $guiProcess.Id -Force -ErrorAction SilentlyContinue }
            $guiProcess = $null
        }
        if ($null -eq $previousLocalAppData) { Remove-Item Env:LOCALAPPDATA -ErrorAction SilentlyContinue }
        else { $env:LOCALAPPDATA = $previousLocalAppData }
        if ($null -eq $previousDesktopDataDir) { Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue }
        else { $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $previousDesktopDataDir }
    }
    Write-Output 'Test du paquet : démarrage GUI et SQLite réussi; contrôle de la CLI.'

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
    if ($LASTEXITCODE -ne 0) { throw "Impossible de créer les fixtures synthétiques d’aperçu D1/navigateur." }

    $d1FixturePath = Join-Path $importFixtureRoot 'd1-import-fixture.sqlite'
    $browserFixturePath = Join-Path $importFixtureRoot 'browser-export-fixture.json'
    $d1FixtureHashBefore = (Get-FileHash -LiteralPath $d1FixturePath -Algorithm SHA256).Hash
    $browserFixtureHashBefore = (Get-FileHash -LiteralPath $browserFixturePath -Algorithm SHA256).Hash
    $previewLocalAppDataRoot = Join-Path $tempRoot 'ImportPreviewLocalAppData'
    $previousPreviewLocalAppData = [Environment]::GetEnvironmentVariable('LOCALAPPDATA', 'Process')
    $previousPreviewDataDir = [Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')
    try {
        New-Item -ItemType Directory -Path $previewLocalAppDataRoot -Force | Out-Null
        $env:LOCALAPPDATA = $previewLocalAppDataRoot
        Remove-Item Env:TRACK_CONTENT_DESKTOP_DATA_DIR -ErrorAction SilentlyContinue
        if ([Environment]::GetEnvironmentVariable('TRACK_CONTENT_DESKTOP_DATA_DIR', 'Process')) {
            throw "Le contrôle import n’a pas supprimé TRACK_CONTENT_DESKTOP_DATA_DIR avant de lancer le binaire installé."
        }

        $d1PreviewText = & $launcher import-d1-preview $d1FixturePath 2>&1
        if ($LASTEXITCODE -ne 0) { throw "L’aperçu D1 du binaire installé a échoué : $($d1PreviewText -join ' ')" }
        $d1Preview = ($d1PreviewText -join "`n") | ConvertFrom-Json
        if ($d1Preview.schema_version -ne 1 -or $d1Preview.project_count -ne 1 -or
            $d1Preview.new_projects -ne 1 -or $d1Preview.safe_links -ne 1 -or $d1Preview.blocked_links -ne 0 -or
            $d1Preview.projects.Count -ne 1 -or $d1Preview.projects[0].project_id -ne 'package-d1-import-smoke' -or
            $d1Preview.projects[0].title -ne 'D1 package import smoke' -or
            $d1Preview.projects[0].draft_id -ne 'PACKAGE-D1-IMPORT-SMOKE' -or
            $d1Preview.source_fingerprint -notmatch '^[0-9A-Fa-f]{64}$') {
            throw "L’aperçu D1 installé ne correspond pas à la fixture synthétique ou ne fournit pas une empreinte SHA-256."
        }

        $browserPreviewText = & $launcher browser-export-preview $browserFixturePath 2>&1
        if ($LASTEXITCODE -ne 0) { throw "L’aperçu navigateur du binaire installé a échoué : $($browserPreviewText -join ' ')" }
        $browserPreview = ($browserPreviewText -join "`n") | ConvertFrom-Json
        if ($browserPreview.schema_version -ne 1 -or $browserPreview.local_storage_key_count -ne 2 -or
            $browserPreview.indexed_database_count -ne 2 -or $browserPreview.indexed_store_count -ne 3 -or
            $browserPreview.indexed_record_count -ne 1 -or $browserPreview.tool_runs_found -ne 1 -or
            $browserPreview.embedded_binary_bytes -ne 4 -or $browserPreview.project_versions_found -ne 1 -or
            $browserPreview.new_projects -ne 1 -or $browserPreview.safe_links -ne 1 -or
            $browserPreview.blocked_links -ne 0 -or
            $browserPreview.source_fingerprint -notmatch '^[0-9A-Fa-f]{64}$') {
            throw "L’aperçu navigateur installé ne correspond pas aux entrées synthétiques ou ne fournit pas une empreinte SHA-256."
        }

        $projectsAfterPreviewText = & $launcher projects list 0 100 2>&1
        if ($LASTEXITCODE -ne 0) { throw "La vérification du profil isolé après aperçu a échoué : $($projectsAfterPreviewText -join ' ')" }
        $projectsAfterPreview = ($projectsAfterPreviewText -join "`n") | ConvertFrom-Json
        if ($projectsAfterPreview.total -ne 0 -or @($projectsAfterPreview.projects).Count -ne 0) {
            throw "Un aperçu d’import a écrit un projet dans le profil temporaire; aucune application GUI n’a été confirmée."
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
        throw "Un aperçu d’import a modifié une fixture source; les empreintes SHA-256 avant/après diffèrent."
    }
    Write-Output 'Test du paquet : aperçus D1 et navigateur installés vérifiés en lecture seule sur fixtures synthétiques.'

    $catalogText = & $launcher tools
    if ($LASTEXITCODE -ne 0) { throw "La commande CLI tools du binaire installé a échoué." }
    $catalog = ($catalogText -join "`n") | ConvertFrom-Json
    if ($catalog.schema_version -ne 1 -or $catalog.modules.Count -ne 18 -or $catalog.reference_pages.Count -ne 2) {
        throw "Parité CLI installée incorrecte : $($catalog.modules.Count) module(s), $($catalog.reference_pages.Count) page(s) stickman."
    }
    $sitesCatalogText = & $launcher sites catalog
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Sites du binaire installé a échoué.' }
    $sitesCatalog = ($sitesCatalogText -join "`n") | ConvertFrom-Json
    $siteProviderIds = @($sitesCatalog.providers | ForEach-Object { $_.id })
    $expectedSiteProviders = @('meta-ai', 'google-flow', 'google-vids', 'pexels', 'pixabay')
    $siteModule = @($sitesCatalog.module)
    if ($sitesCatalog.schema_version -ne 1 -or $siteModule.Count -ne 1 -or
        $siteModule[0].historical_module_count -ne 18 -or $catalog.modules.Count -ne 18 -or
        ($siteProviderIds -join ',') -ne ($expectedSiteProviders -join ',') -or
        $sitesCatalog.browser.browser_extension_required -ne $false -or
        $sitesCatalog.commands -notcontains 'sites runtime') {
        throw "Le catalogue Sites installé doit publier les cinq fournisseurs dans l'ordre demandé, hors des 18 modules historiques."
    }
    foreach ($providerId in @('meta-ai', 'google-flow', 'google-vids')) {
        $provider = @($sitesCatalog.providers | Where-Object { $_.id -eq $providerId })[0]
        if (@($provider.actions | Where-Object { $_.ready }).Count -ne 0) {
            throw "Le parcours $providerId ne peut pas être marqué disponible sans vérification connectée."
        }
    }
    $sitesRuntimeText = & $launcher sites runtime
    if ($LASTEXITCODE -ne 0) { throw 'Le contrôle du runtime WebView2 installé a échoué.' }
    $sitesRuntime = ($sitesRuntimeText -join "`n") | ConvertFrom-Json
    if ($sitesRuntime.schema_version -ne 1 -or -not ($sitesRuntime.available -is [bool]) -or
        $sitesRuntime.automatic_download -ne $false -or
        ($sitesRuntime.available -and [string]::IsNullOrWhiteSpace($sitesRuntime.version)) -or
        (-not $sitesRuntime.available -and [string]::IsNullOrWhiteSpace($sitesRuntime.message))) {
        throw 'Le contrôle WebView2 doit donner une version ou un diagnostic, sans téléchargement automatique.'
    }
    $sitesOpenText = & $launcher sites open meta-ai
    if ($LASTEXITCODE -ne 0) { throw 'La commande Sites open du binaire installé a échoué.' }
    $sitesOpen = ($sitesOpenText -join "`n") | ConvertFrom-Json
    if ($sitesOpen.schema_version -ne 1 -or $sitesOpen.provider -ne 'meta-ai' -or $sitesOpen.status -ne 'waiting_for_desktop') {
        throw 'La commande Sites open doit déposer la navigation pour la GUI installée.'
    }
    foreach ($relative in @('native/track-content-desktop/sites-resource-supervisor.mjs', 'native/track-content-desktop/docs/sites-integration.md')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le paquet Sites installé ne contient pas son superviseur ou sa documentation : $relative"
        }
    }
    $hyperframesModule = @($catalog.modules | Where-Object { $_.id -eq 'hyperframes' })
    if ($hyperframesModule.Count -ne 1 -or
        @($hyperframesModule[0].available_native_commands) -notcontains 'hyperframes resources' -or
        @($hyperframesModule[0].available_native_commands) -notcontains 'hyperframes export-reference <mp4|webm|captions> <absolute-directory>') {
        throw 'Le catalogue HyperFrames installé ne publie pas les ressources de référence embarquées.'
    }
    $referenceCatalogText = & $launcher hyperframes resources
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue de ressources HyperFrames installé a échoué.' }
    $referenceCatalog = ($referenceCatalogText -join "`n") | ConvertFrom-Json
    if ($referenceCatalog.schema_version -ne 1 -or $referenceCatalog.format -ne 'track-content-hyperframes-reference-resources-v1' -or
        $referenceCatalog.resources.Count -ne 3) {
        throw 'Le catalogue des ressources HyperFrames doit publier MP4, WebM et VTT versionnés.'
    }
    foreach ($resourceId in @('mp4', 'webm', 'captions')) {
        $resourceDirectory = Join-Path $tempRoot (Join-Path 'hyperframes-reference' $resourceId)
        New-Item -ItemType Directory -Path $resourceDirectory -Force | Out-Null
        $exportText = & $launcher hyperframes export-reference $resourceId $resourceDirectory
        if ($LASTEXITCODE -ne 0) { throw "L’export HyperFrames installé a échoué : $resourceId" }
        $export = ($exportText -join "`n") | ConvertFrom-Json
        $catalogEntry = @($referenceCatalog.resources | Where-Object { $_.id -eq $resourceId })
        if ($export.schema_version -ne 1 -or $export.resource_id -ne $resourceId -or $catalogEntry.Count -ne 1 -or
            -not (Test-Path -LiteralPath $export.path -PathType Leaf) -or
            (Get-Item -LiteralPath $export.path).Length -ne $catalogEntry[0].size_bytes -or
            (Get-FileHash -LiteralPath $export.path -Algorithm SHA256).Hash.ToLowerInvariant() -ne $catalogEntry[0].sha256) {
            throw "L’export HyperFrames installé ne correspond pas aux octets du catalogue : $resourceId"
        }
        if ($resourceId -ne 'captions') {
            $probeText = & (Join-Path $installRoot 'runtime/ffprobe.exe') -v error -show_entries 'stream=width,height,r_frame_rate' -show_entries 'format=duration' -of json $export.path
            if ($LASTEXITCODE -ne 0) { throw "FFprobe embarqué ne peut pas lire la ressource HyperFrames $resourceId." }
            $probe = ($probeText -join "`n") | ConvertFrom-Json
            if ($probe.streams.Count -ne 1 -or $probe.streams[0].width -ne 1080 -or $probe.streams[0].height -ne 1920 -or
                $probe.streams[0].r_frame_rate -ne '30/1' -or [Math]::Abs([double]$probe.format.duration - 10.0) -gt 0.01) {
                throw "Les dimensions de référence HyperFrames diffèrent de la source web : $resourceId"
            }
        }
    }
    Write-Output "Test HyperFrames : fichiers MP4, WebM et VTT exportés depuis l’installation; empreintes contrôlées, deux vidéos validées par FFprobe."
    $comparisonToolText = & $launcher tool comparison
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Comparaison du binaire installé a échoué.' }
    $comparisonTool = ($comparisonToolText -join "`n") | ConvertFrom-Json
    $comparisonActions = @($comparisonTool.module.actions)
    $comparisonActionText = $comparisonActions -join "`n"
    $comparisonStatus = [string]$comparisonTool.module.native_status
    $comparisonScripts = @($comparisonTool.module.available_script_ids)
    if ($comparisonTool.schema_version -ne 1 -or $comparisonTool.module.id -ne 'comparison' -or
        $comparisonActionText -notmatch 'projectId courant' -or
        $comparisonActionText -notmatch 'A, B et l' -or
        $comparisonStatus -notmatch 'A/B/intro depuis Desktop' -or
        $comparisonStatus -notmatch 'SHA-256.*annulation' -or
        $comparisonScripts -notcontains 'capcut.comparison-append-preflight' -or
        $comparisonScripts -notcontains 'capcut.comparison-append') {
        throw 'Le catalogue Comparaison installé ne publie pas ses aperçus protégés et son append CapCut allowlisté.'
    }
    foreach ($command in @(
        'artifacts <project-id>',
        'artifacts text <project-id> <artifact-id>',
        'artifacts export <project-id> <artifact-id> <absolute-destination>'
    )) {
        if ($catalog.artifact_commands -notcontains $command) {
            throw "Les commandes communes de consultation des résultats ne sont pas publiées dans le catalogue installé : $command"
        }
    }

    $scriptListText = & $launcher scripts list 2>&1
    $scriptListExitCode = $LASTEXITCODE
    if ($scriptListExitCode -ne 0) {
        throw "Le registre de scripts installé est inaccessible depuis le profil temporaire (code $scriptListExitCode) : $($scriptListText -join ' ')"
    }
    $scriptList = ($scriptListText -join "`n") | ConvertFrom-Json
    $scriptIds = @($scriptList.scripts | ForEach-Object { $_.id })
    if ($scriptList.schema_version -ne 1 -or $scriptIds -notcontains 'audio.tts-preflight' -or
        $scriptIds -notcontains 'audio.capcut-sync-preflight' -or $scriptIds -notcontains 'audio.capcut-sync-apply' -or
        $scriptIds -notcontains 'project.dossier-create' -or $scriptIds -notcontains 'desktop.project-dossier-create') {
        throw 'Le registre installé ne contient pas les commandes audio, synchronisation CapCut et création native attendues.'
    }
    $voiceTtsV1Path = Join-Path $installRoot 'native/track-content-desktop/schemas/voice-tts-request.v1.schema.json'
    $voiceTtsBatchV2Path = Join-Path $installRoot 'native/track-content-desktop/schemas/voice-tts-batch-request.v2.schema.json'
    if (-not (Test-Path -LiteralPath $voiceTtsV1Path -PathType Leaf) -or
        -not (Test-Path -LiteralPath $voiceTtsBatchV2Path -PathType Leaf)) {
        throw 'Les schémas TTS simple v1 et batch v2 doivent être présents dans le paquet installé.'
    }
    $voiceTtsV1Schema = Get-Content -LiteralPath $voiceTtsV1Path -Raw | ConvertFrom-Json
    $voiceTtsBatchV2Schema = Get-Content -LiteralPath $voiceTtsBatchV2Path -Raw | ConvertFrom-Json
    if ($voiceTtsV1Schema.properties.schema_version.const -ne 1 -or
        $voiceTtsBatchV2Schema.properties.schema_version.const -ne 2 -or
        $voiceTtsBatchV2Schema.properties.profiles.minItems -ne 4 -or
        $voiceTtsBatchV2Schema.properties.profiles.maxItems -ne 4 -or
        $voiceTtsBatchV2Schema.properties.profiles.allOf.Count -ne 4) {
        throw 'Le contrat TTS empaqueté doit conserver la compatibilité v1 et les quatre profils distincts du schéma v2.'
    }
    $entrypointAuditPath = Join-Path $installRoot 'native/track-content-desktop/packaging/agent-script-package-audit.mjs'
    if (-not (Test-Path -LiteralPath $entrypointAuditPath -PathType Leaf)) {
        throw 'The packaged agent script auditor is missing.'
    }
    $entrypointAuditText = & $node $entrypointAuditPath --verify $installRoot
    $entrypointAuditExitCode = $LASTEXITCODE
    $entrypointAudit = ($entrypointAuditText -join "`n") | ConvertFrom-Json
    # These four legacy CapCut writes stay registered and package-audited, but
    # Desktop intentionally hides them until their inputs bind to the selected draft.
    $hiddenUnboundCapCutScriptCount = 4
    if ($entrypointAuditExitCode -ne 0 -or $entrypointAudit.schemaVersion -ne 1 -or
        ($entrypointAudit.registeredScripts - $scriptIds.Count) -ne $hiddenUnboundCapCutScriptCount -or
        $entrypointAudit.verifiedFiles -ne $entrypointAudit.referencedFiles -or
        $entrypointAudit.failures.Count -ne 0) {
        throw 'Agent script entrypoint audit failed.'
    }
    foreach ($relative in @('tools/project-dossier-manager.mjs', 'tools/project-dossier-desktop-runner.mjs', 'tools/capcut-comparison-service.mjs', 'tools/capcut-comparison-native-runner.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours de création locale Dossiers est absent du paquet installé : $relative"
        }
    }

    foreach ($relative in @('tools/capcut-compilation-service.mjs', 'tools/capcut-compilation-native-runner.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours Compilation CapCut est absent du paquet installé : $relative"
        }
    }
    $compilationToolText = & $launcher tool compilation
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Compilation du binaire installé a échoué.' }
    $compilationTool = ($compilationToolText -join "`n") | ConvertFrom-Json
    $compilationScripts = @($compilationTool.module.available_script_ids)
    $compilationStatus = [string]$compilationTool.module.native_status
    if ($compilationTool.schema_version -ne 1 -or $compilationTool.module.id -ne 'compilation' -or
        $compilationScripts -notcontains 'capcut.compilation-inspect' -or
        $compilationScripts -notcontains 'capcut.compilation-preflight' -or
        $compilationScripts -notcontains 'capcut.compilation-run' -or
        $compilationStatus -notmatch 'projectId actif' -or
        $compilationStatus -notmatch 'actions de consultation/copie/export partagées') {
        throw 'Le catalogue Compilation installé doit publier ses commandes enregistrées et la portée des résultats par projectId.'
    }
    foreach ($relative in @('tools/capcut-caption-conversion-service.mjs', 'tools/capcut-caption-native-runner.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours de conversion des légendes CapCut est absent du paquet installé : $relative"
        }
    }
    $reuseToolText = & $launcher tool reuse
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue de conversion des légendes CapCut du binaire installé a échoué.' }
    $reuseTool = ($reuseToolText -join "`n") | ConvertFrom-Json
    $reuseScripts = @($reuseTool.module.available_script_ids)
    if ($reuseTool.schema_version -ne 1 -or $reuseTool.module.id -ne 'reuse' -or
        $reuseScripts -notcontains 'capcut.caption-conversion-preflight' -or
        $reuseScripts -notcontains 'capcut.caption-conversion-apply') {
        throw 'Le catalogue de conversion des légendes installé publie des scripts que le paquet ne peut pas garantir.'
    }

    foreach ($relative in @('tools/motion-template-desktop-runner.mjs', 'resources/motion-template-catalog.v1.json')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le workspace Motion Remotion est absent du paquet installé : $relative"
        }
    }
    $motionTemplatesText = & $launcher motion templates catalog
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Motion Remotion installé ne peut pas être lu par la CLI.' }
    $motionTemplates = ($motionTemplatesText -join "`n") | ConvertFrom-Json
    if ($motionTemplates.templates.Count -ne 123) { throw "Le paquet doit exposer 123 templates Motion, pas $($motionTemplates.templates.Count)." }
    $motionToolText = & $launcher tool motion
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Motion du binaire installé a échoué.' }
    $motionTool = ($motionToolText -join "`n") | ConvertFrom-Json
    if ([string]$motionTool.module.native_status -notmatch 'lecteur partagé des artefacts') {
        throw 'Le catalogue Motion installé ne publie pas la consultation MP4 dans le lecteur partagé Desktop.'
    }

    foreach ($moduleId in @('dynamic-text', 'quiz-video')) {
        $moduleToolText = & $launcher tool $moduleId
        if ($LASTEXITCODE -ne 0) { throw "Le catalogue $moduleId du binaire installé a échoué." }
        $moduleTool = ($moduleToolText -join "`n") | ConvertFrom-Json
        if ([string]$moduleTool.module.native_status -notmatch 'lecteur vidéo partagé') {
            throw "Le catalogue $moduleId installé ne publie pas l’aperçu vidéo partagé."
        }
    }

    foreach ($relative in @('tools/capcut-voice-sync-native-service.mjs', 'tools/capcut-append-transaction-service.mjs', 'native/track-content-desktop/schemas/capcut-voice-sync-request.v1.schema.json')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le service de synchronisation vocale CapCut natif est absent du paquet installé : $relative"
        }
    }

    $dossiersToolText = & $launcher tool dossiers
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Dossiers du binaire installé a échoué.' }
    $dossiersTool = ($dossiersToolText -join "`n") | ConvertFrom-Json
    if ($dossiersTool.schema_version -ne 1 -or $dossiersTool.module.id -ne 'dossiers' -or
        $dossiersTool.module.available_script_ids -notcontains 'desktop.project-dossier-create' -or
        $dossiersTool.module.available_native_commands -notcontains 'dossiers project-preview <title> <project-id> [draft-id]' -or
        $dossiersTool.module.available_native_commands -notcontains 'dossiers project-create <request.json>') {
        throw 'Le catalogue Dossiers installé ne fournit pas le précontrôle et la création native attendus.'
    }

    $voiceToolText = & $launcher tool voice
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue Voix du binaire installé a échoué.' }
    $voiceTool = ($voiceToolText -join "`n") | ConvertFrom-Json
    if ($voiceTool.schema_version -ne 1 -or $voiceTool.module.id -ne 'voice' -or
        $voiceTool.module.available_script_ids -notcontains 'audio.capcut-sync-preflight' -or
        $voiceTool.module.available_script_ids -notcontains 'audio.capcut-sync-apply') {
        throw "Le catalogue Voix installé ne fournit pas le précontrôle et l’action de synchronisation CapCut."
    }

    $capcutToolText = & $launcher tool capcut
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue CapCut du binaire installé a échoué.' }
    $capcutTool = ($capcutToolText -join "`n") | ConvertFrom-Json
    if ($capcutTool.schema_version -ne 1 -or $capcutTool.module.id -ne 'capcut' -or
        $capcutTool.module.available_native_commands -notcontains 'capcut audit <project-id>' -or
        $capcutTool.module.available_native_commands -notcontains 'capcut transitions-plan <request.json>') {
        throw 'Le catalogue du binaire installé ne fournit pas les commandes natives d audit et de planification CapCut.'
    }
    foreach ($relative in @('tools/capcut-control-native-service.mjs', 'tools/capcut-control-native-runner.mjs')) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le service CapCut natif est absent du paquet installé : $relative"
        }
    }

    $stickmanText = & $launcher stickman
    if ($LASTEXITCODE -ne 0) { throw 'Le catalogue stickman du binaire installé a échoué.' }
    $stickman = ($stickmanText -join "`n") | ConvertFrom-Json
    if ($stickman.presets.Count -ne 3 -or $stickman.poses.Count -ne 9) {
        throw "Catalogue stickman incomplet : $($stickman.presets.Count) preset(s), $($stickman.poses.Count) pose(s)."
    }

    $ffmpeg = Join-Path $installRoot 'runtime/ffmpeg.exe'
    if (-not (Test-Path -LiteralPath $ffmpeg -PathType Leaf)) { throw 'FFmpeg manque au runtime installé; les pages stickman ne pourront pas lire leur aperçu vidéo.' }
    $stickmanExportText = & $launcher stickman export mp4
    if ($LASTEXITCODE -ne 0) { throw "Échec de l'export MP4 stickman depuis le binaire installé." }
    $stickmanExport = ($stickmanExportText -join "`n") | ConvertFrom-Json
    if (-not $stickmanExport.exported -or $stickmanExport.paths.Count -ne 1 -or -not (Test-Path -LiteralPath $stickmanExport.paths[0] -PathType Leaf)) {
        throw "Le MP4 stickman intégré n'a pas été exporté vers le profil temporaire."
    }
    & $ffmpeg -hide_banner -loglevel error -i $stickmanExport.paths[0] -frames:v 1 -f null -
    if ($LASTEXITCODE -ne 0) { throw 'FFmpeg du paquet installé ne décode pas le MP4 stickman exporté.' }

    $initializeDatabase = & $launcher operations package-smoke
    if ($LASTEXITCODE -ne 0) { throw 'Le schéma SQLite installé ne peut pas être initialisé.' }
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
    if ($LASTEXITCODE -ne 0) { throw 'Impossible de créer le projet SQLite temporaire pour le précontrôle installé.' }

    $mediaSearchText = & $launcher media search package-smoke 'SCENE-7 narration' 2>&1
    if ($LASTEXITCODE -ne 0) { throw "La recherche médias CLI installée a échoué : $($mediaSearchText -join ' ')" }
    $mediaSearch = ($mediaSearchText -join "`n") | ConvertFrom-Json
    if ($mediaSearch.schema_version -ne 1 -or $mediaSearch.project_id -ne 'package-smoke' -or
        $mediaSearch.query -ne 'SCENE-7 narration' -or $mediaSearch.media.Count -ne 1 -or
        $mediaSearch.media[0].mediaId -ne 'fixture:scene-7') {
        throw 'La recherche médias CLI installée ne retrouve pas le média synthétique par son identité et sa note.'
    }
    $mediaNoMatchText = & $launcher media search package-smoke 'term-no-match' 2>&1
    if ($LASTEXITCODE -ne 0) { throw "La recherche médias sans résultat a échoué : $($mediaNoMatchText -join ' ')" }
    $mediaNoMatch = ($mediaNoMatchText -join "`n") | ConvertFrom-Json
    if ($mediaNoMatch.media.Count -ne 0 -or $mediaNoMatch.summary.media_count -ne 0) {
        throw 'La recherche médias doit retourner un catalogue vide pour une requête sans correspondance.'
    }

    $agentInputs = Join-Path $dataRoot 'agent-inputs'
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
    $dynamicTextPreflightText = & $launcher scripts run $dynamicTextScriptRequestPath 2>&1
    if ($LASTEXITCODE -ne 0) { throw "Le précontrôle Texte dynamique du paquet installé a échoué : $($dynamicTextPreflightText -join ' ')" }
    $dynamicTextRun = ($dynamicTextPreflightText -join "`n") | ConvertFrom-Json
    if ($dynamicTextRun.schema_version -ne 1 -or $dynamicTextRun.run.status -ne 'completed') {
        throw 'Le script agent de précontrôle Texte dynamique ne termine pas avec succès.'
    }
    $dynamicTextStdout = @($dynamicTextRun.run.logs | Where-Object stream -eq 'stdout' | ForEach-Object message) -join "`n"
    if ($dynamicTextStdout -notmatch 'track-content-dynamic-text-preflight-v1' -or
        $dynamicTextStdout -notmatch '"ready":true' -or $dynamicTextStdout -notmatch '"width":540' -or
        $dynamicTextStdout -notmatch '"height":960' -or (Test-Path -LiteralPath (Join-Path $dataRoot 'artifacts/dynamic-text'))) {
        throw 'Le précontrôle Texte dynamique installé doit valider les dimensions portrait et ne créer aucun dossier de rendu.'
    }

    $transitionRequest = Join-Path $tempRoot 'capcut-transition-plan.json'
    [IO.File]::WriteAllText($transitionRequest, '{"schema_version":1,"project_id":"package-smoke","action":"remove-all"}', [Text.UTF8Encoding]::new($false))
    $transitionPlanText = & $launcher capcut transitions-plan $transitionRequest 2>&1
    if ($LASTEXITCODE -ne 0) { throw "Le planificateur CapCut installé a échoué : $($transitionPlanText -join ' ')" }
    $transitionPlan = ($transitionPlanText -join "`n") | ConvertFrom-Json
    if ($transitionPlan.format -ne 'track-content-capcut-transition-plan-v1' -or
        $transitionPlan.projectId -ne 'package-smoke' -or $transitionPlan.draftId -ne 'PACKAGE-SMOKE-DRAFT' -or
        $transitionPlan.action -ne 'remove-all' -or $transitionPlan.audit.transitionMaterialCount -ne 1) {
        throw 'Le planificateur CapCut installé ne conserve pas le lien exact et le plan attendu.'
    }

    $dossierRegistry = Join-Path $dataRoot 'project-dossiers'
    New-Item -ItemType Directory -Path (Join-Path $dossierRegistry '_registry') -Force | Out-Null
    $dossierIndex = '# Index importe' + [Environment]::NewLine + ('- Dernier identifiant attribu' + [char]0x00E9 + ' : `00000000`') + [Environment]::NewLine
    [IO.File]::WriteAllText((Join-Path $dossierRegistry '_registry/Index.md'), $dossierIndex, [Text.UTF8Encoding]::new($false))
    $dossierPreviewText = & $launcher dossiers preview-create package-smoke
    if ($LASTEXITCODE -ne 0) { throw "L’aperçu agent de création de dossier a échoué : $($dossierPreviewText -join ' ')" }
    $dossierPreview = ($dossierPreviewText -join "`n") | ConvertFrom-Json
    if ($dossierPreview.schema_version -ne 1 -or $dossierPreview.format -ne 'track-content-dossier-create-preview-v1' -or
        -not $dossierPreview.approval_required_in_desktop -or $dossierPreview.preview.folder_id -ne '00000001' -or
        $dossierPreview.preview.project_id -ne 'package-smoke' -or $dossierPreview.preview.draft_id -ne 'PACKAGE-SMOKE-DRAFT' -or
        (Test-Path -LiteralPath (Join-Path $dossierRegistry '00000001/Info.md'))) {
        throw "Aperçu agent Dossiers : la liaison doit être préservée, le prochain ID réservé et l’action rester en lecture seule."
    }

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
        throw "Le contrat du runner Paroles natif a échoué dans l’installation : $($speechRunnerOutput -join ' ')"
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
        throw "Le contrat Edge TTS natif a échoué dans l’installation : $($ttsRunnerOutput -join ' ')"
    }
    $nativeScriptBridgeTest = Join-Path $installRoot 'tests/native-script-bridge-policy.test.mjs'
    $nativeScriptBridgeOutput = & $node --disable-warning=ExperimentalWarning --test $nativeScriptBridgeTest 2>&1
    $nativeScriptBridgeExitCode = $LASTEXITCODE
    $nativeScriptBridgeOutputText = $nativeScriptBridgeOutput -join "`n"
    if ($nativeScriptBridgeExitCode -ne 0 -or
        $nativeScriptBridgeOutputText -notmatch 'native script bridge hides unbound CapCut writes' -or
        $nativeScriptBridgeOutputText -notmatch '# pass 1' -or $nativeScriptBridgeOutputText -match '# skipped [1-9]') {
        throw "Le pont Desktop a exposé une action CapCut non liée dans l’installation : $($nativeScriptBridgeOutput -join ' ')"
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
    if ($LASTEXITCODE -ne 0) { throw 'La création du plan natif de contrôle a échoué.' }
    $workerPlan = ($workerCreate -join "`n") | ConvertFrom-Json
    foreach ($iteration in 1..2) {
        $workerChecks = & $launcher run-checks $workerPlan.run_id 2>&1
        if ($LASTEXITCODE -ne 0) { throw "Le worker natif installé ne trouve pas son bail partagé : $($workerChecks -join ' ')" }
        $workerResult = ($workerChecks -join "`n") | ConvertFrom-Json
        $localTask = @($workerResult.tasks | Where-Object { $_.id -eq 'inspect-data' })
        if ($workerResult.status -ne 'checks_completed' -or $localTask.Count -ne 1 -or $localTask[0].status -ne 'completed') {
            throw 'Le contrôle local du CSV installé ou sa reprise a échoué.'
        }
    }
    if ((Get-FileHash -LiteralPath $workerSource -Algorithm SHA256).Hash -ne $workerSourceHash) { throw 'Le worker a modifié le CSV source.' }
    $dossierCreateTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-project-dossier-create.test.mjs'
    $dossierCreateTestOutput = & $node --test $dossierCreateTest 2>&1
    $dossierCreateTestExitCode = $LASTEXITCODE
    $dossierCreateTestOutputText = $dossierCreateTestOutput -join "`n"
    if ($dossierCreateTestExitCode -ne 0 -or $dossierCreateTestOutputText -notmatch 'packaged runner creates and resumes a linked project' -or $dossierCreateTestOutputText -notmatch '# pass 1' -or $dossierCreateTestOutputText -match '# skipped 1') {
        throw "La création/reprise native d’un projet Desktop a échoué sur le profil CapCut synthétique (code $dossierCreateTestExitCode) : $($dossierCreateTestOutput -join ' ')"
    }

    $comparisonAppendTest = Join-Path $installRoot 'tests/capcut-comparison-append-integration.test.mjs'
    $comparisonAppendOutput = & $node --disable-warning=ExperimentalWarning --test $comparisonAppendTest 2>&1
    $comparisonAppendExitCode = $LASTEXITCODE
    $comparisonAppendOutputText = $comparisonAppendOutput -join "`n"
    if ($comparisonAppendExitCode -ne 0 -or
        $comparisonAppendOutputText -notmatch 'comparison appends transactionally to the exact synthetic CapCut draft' -or
        $comparisonAppendOutputText -notmatch '# pass 1' -or $comparisonAppendOutputText -match '# skipped 1') {
        throw "L’ajout Comparaison depuis le paquet installé a échoué sur le brouillon synthétique (code $comparisonAppendExitCode) : $($comparisonAppendOutput -join ' ')"
    }

    $compilationTest = Join-Path $installRoot 'tests/capcut-compilation-native-runner.test.mjs'
    $compilationOutput = & $node --disable-warning=ExperimentalWarning --test $compilationTest 2>&1
    $compilationExitCode = $LASTEXITCODE
    $compilationOutputText = $compilationOutput -join "`n"
    if ($compilationExitCode -ne 0 -or $compilationOutputText -notmatch '# pass 5' -or
        $compilationOutputText -match '# skipped [1-9]') {
        throw "Le runner Compilation chargé depuis le paquet installé a échoué (code $compilationExitCode) : $($compilationOutput -join ' ')"
    }

    $captionTest = Join-Path $installRoot 'tests/capcut-caption-native-runner.test.mjs'
    $captionOutput = & $node --disable-warning=ExperimentalWarning --test $captionTest 2>&1
    $captionExitCode = $LASTEXITCODE
    $captionOutputText = $captionOutput -join "`n"
    if ($captionExitCode -ne 0 -or $captionOutputText -notmatch '# pass 4' -or
        $captionOutputText -match '# skipped [1-9]') {
        throw "Les services de conversion des légendes depuis le paquet installé ont échoué (code $captionExitCode) : $($captionOutput -join ' ')"
    }

    foreach ($relative in @(
        'tools/capcut-frame-animation-service.mjs', 'tools/capcut-frame-animation-native-runner.mjs',
        'tools/capcut-visual-variation-service.mjs', 'tools/capcut-visual-variation-native-runner.mjs',
        'native/track-content-desktop/packaging/test-capcut-append-runtime.mjs'
    )) {
        if (-not (Test-Path -LiteralPath (Join-Path $installRoot $relative) -PathType Leaf)) {
            throw "Le parcours d’ajout de piste CapCut est absent du paquet installé : $relative"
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
    if ($capcutAppendExitCode -ne 0 -or $capcutAppendOutputText -notmatch 'Paquet CapCut validé : miroir et animation des captures ajoutés comme nouvelles pistes') {
        throw "L’ajout empaqueté des pistes Variation visuelle et Animation des captures a échoué sur le brouillon synthétique (code $capcutAppendExitCode) : $($capcutAppendOutput -join ' ')"
    }

    $runner = Join-Path $installRoot 'tools/hyperframes-native-runner.mjs'
    $speechSeparationTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-speech-separation-runtime.mjs'
    if (-not (Test-Path -LiteralPath $speechSeparationTest -PathType Leaf)) { throw 'Le test de séparation Paroles sur copie est absent.' }
    & $node --disable-warning=ExperimentalWarning $speechSeparationTest
    if ($LASTEXITCODE -ne 0) { throw 'La séparation Paroles sur copie synthétique a échoué dans le paquet installé.' }
    $preflightText = & $node $runner --action preflight --project-id package-smoke --quality preview
    if ($LASTEXITCODE -ne 0) { throw 'Le runner HyperFrames installé a échoué pendant son précontrôle.' }
    $preflight = ($preflightText -join "`n") | ConvertFrom-Json
    if (-not $preflight.ready) { throw "Précontrôle HyperFrames installé bloqué : $($preflight.blockers -join ' ')" }

    $composition = Join-Path $installRoot 'resources/hyperframes-lab'
    $hyperframesCli = Join-Path $installRoot 'runtime/hyperframes/node_modules/hyperframes/bin/hyperframes.mjs'
    $hyperframesCliBundle = Join-Path $installRoot 'runtime/hyperframes/node_modules/hyperframes/dist/cli.js'
    $hyperframesSource = Get-Content -LiteralPath $hyperframesCliBundle -Raw
    if ($hyperframesSource -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_FONTS_PATCH_V1' -or
        $hyperframesSource -notmatch 'TRACK_CONTENT_DESKTOP_OFFLINE_AUTO_CHECKS_PATCH_V1' -or
        $hyperframesSource -match 'mod\.checkForUpdate\(\)\.catch\(\(\) => null\)' -or
        $hyperframesSource -match 'mod\.checkSkillsForUpdate\(\)\.catch\(\(\) => null\)') {
        throw "Le moteur HyperFrames installé n'est pas configuré pour rester hors ligne et versionné avec Desktop."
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
        if ($checkProcess.ExitCode -ne 0) { throw "Le contrôle HyperFrames depuis le paquet temporaire a échoué (code $($checkProcess.ExitCode)) : $($checkOutput -join ' ')" }
        if (Test-Path -LiteralPath $networkLog) { throw "Le moteur installé a tenté un accès réseau : $((Get-Content -LiteralPath $networkLog) -join ', ')" }
        if (($checkOutput -join "`n") -match 'Fetched .*Google Fonts') { throw 'Le bundle installé a tenté de récupérer une police sur le réseau.' }
        if (($checkOutput -join "`n") -notmatch 'Check passed') { throw "Le moteur installé ne valide pas la composition." }
    } finally { Pop-Location }

    if ($RenderHyperFrames) {
        Write-Output 'Test du paquet : rendu HyperFrames réel et annulation.'
        & $node --test (Join-Path $installRoot 'native/track-content-desktop/packaging/test-hyperframes-render.test.mjs')
        if ($LASTEXITCODE -ne 0) { throw 'Le rendu HyperFrames depuis le runtime installé a échoué.' }
        if (Test-Path -LiteralPath $networkLog) { throw "Le rendu installé a tenté un accès réseau : $((Get-Content -LiteralPath $networkLog) -join ', ')" }
    }

    Write-Output 'Test du paquet : modèles Whisper et VAD embarqués, chargement CPU hors dépôt.'
    $whisperRuntimeTest = Join-Path $installRoot 'native/track-content-desktop/packaging/test-whisper-runtime.test.mjs'
    if (-not (Test-Path -LiteralPath $whisperRuntimeTest -PathType Leaf)) { throw 'Le test des modèles Whisper embarqués est absent.' }
    & $node --test $whisperRuntimeTest
    if ($LASTEXITCODE -ne 0) { throw 'Le chargement des modèles Whisper/VAD depuis le paquet installé a échoué.' }

    $sentinel = Join-Path $dataRoot 'package-test-data.txt'
    Set-Content -LiteralPath $sentinel -Value 'keep after uninstall' -NoNewline
    & $windowsPowerShell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $package 'Uninstall-TrackContentDesktop.ps1') -LocalAppDataRoot $localAppDataRoot
    if ($LASTEXITCODE -ne 0) { throw 'Le script de désinstallation inclus dans le ZIP a échoué.' }
    if (Test-Path -LiteralPath $installRoot) { throw 'La désinstallation temporaire a laissé les fichiers applicatifs.' }
    if (-not (Test-Path -LiteralPath $sentinel -PathType Leaf)) { throw 'La désinstallation a supprimé les données Desktop temporaires.' }
    Write-Output "Paquet natif vérifié hors dépôt : installateur par utilisateur, démarrages GUI avec override et fallback LOCALAPPDATA, base locale, CLI 18/2, $($scriptIds.Count) scripts exposés sur $($entrypointAudit.registeredScripts) enregistrés (4 écritures CapCut non liées masquées), $($entrypointAudit.verifiedFiles) points d’entrée hachés, recherche médias et précontrôle Texte dynamique Remotion/FFmpeg/Chromium, synchronisation vocale, Compilation et conversion des légendes CapCut allowlistées, création/reprise projet-Dossier sur fixture CapCut, append Comparaison exécuté depuis les services empaquetés, tests Compilation et légendes Pro chargés depuis les services empaquetés, ajout Variation visuelle et Animation des captures sur de nouvelles pistes synthétiques, aperçu Dossiers en lecture seule, audit/plan CapCut, services CapCut embarqués, stickman 3/9 et MP4 décodé par FFmpeg, précontrôle HyperFrames prêt et données conservées après désinstallation."
    $testCompleted = $true
} catch {
    Write-Output "Échec du test du paquet : $($_.Exception.Message)"
    if ($KeepFailedProfile) { Write-Output "Profil de diagnostic conservé : $tempRoot" }
    throw
} finally {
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
