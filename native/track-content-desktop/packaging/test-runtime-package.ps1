[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $PackageRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$package = (Resolve-Path -LiteralPath $PackageRoot).Path
$manifest = Get-Content -LiteralPath (Join-Path $package 'desktop-package.json') -Raw | ConvertFrom-Json
$packagingRoot = $PSScriptRoot
$tempRoot = Join-Path ([IO.Path]::GetTempPath()) ('track-content-runtime-package-test-' + [guid]::NewGuid().ToString('N'))
$localAppDataRoot = Join-Path $tempRoot 'LocalAppData'
$roamingRoot = Join-Path $tempRoot 'Roaming'
$installRoot = Join-Path $localAppDataRoot 'Programs/Track Content Desktop'
$dataRoot = Join-Path $localAppDataRoot 'TrackContent/Desktop'
$node = Join-Path $installRoot 'runtime/node.exe'
$launcher = Join-Path $installRoot $manifest.launcher
$envNames = @(
    'LOCALAPPDATA', 'APPDATA', 'TRACK_CONTENT_DESKTOP_DATA_DIR', 'TRACK_CONTENT_DESKTOP_RUNTIME_DIR',
    'TRACK_CONTENT_DESKTOP_RESOURCES_DIR', 'TRACK_CONTENT_DESKTOP_REMOTION_CHROME_PATH',
    'TRACK_CONTENT_DESKTOP_FFMPEG_PATH', 'HYPERFRAMES_BROWSER_PATH', 'HYPERFRAMES_NO_TELEMETRY',
    'NODE_OPTIONS', 'TRACK_CONTENT_DESKTOP_PACKAGE_NET_LOG'
)
$oldEnvironment = @{}
foreach ($name in $envNames) { $oldEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }
$outsideLocationPushed = $false
$guiProcess = $null

try {
    New-Item -ItemType Directory -Path $localAppDataRoot,$roamingRoot,$dataRoot -Force | Out-Null
    $env:LOCALAPPDATA = $localAppDataRoot
    $env:APPDATA = $roamingRoot
    $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $dataRoot
    & (Join-Path $packagingRoot 'Install-TrackContentDesktop.ps1') -PackageRoot $package -LocalAppDataRoot $localAppDataRoot -SkipShortcut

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

    $catalogText = & $launcher tools
    if ($LASTEXITCODE -ne 0) { throw "La commande CLI tools du binaire installé a échoué." }
    $catalog = ($catalogText -join "`n") | ConvertFrom-Json
    if ($catalog.schema_version -ne 1 -or $catalog.modules.Count -ne 18 -or $catalog.reference_pages.Count -ne 2) {
        throw "Parité CLI installée incorrecte : $($catalog.modules.Count) module(s), $($catalog.reference_pages.Count) page(s) stickman."
    }

    $scriptListText = & $launcher scripts list 2>&1
    $scriptListExitCode = $LASTEXITCODE
    if ($scriptListExitCode -ne 0) {
        throw "Le registre de scripts installé est inaccessible depuis le profil temporaire (code $scriptListExitCode) : $($scriptListText -join ' ')"
    }
    $scriptList = ($scriptListText -join "`n") | ConvertFrom-Json
    $scriptIds = @($scriptList.scripts | ForEach-Object { $_.id })
    if ($scriptList.schema_version -ne 1 -or $scriptIds -notcontains 'audio.tts-preflight' -or $scriptIds -notcontains 'project.dossier-create') {
        throw 'Le registre installé ne contient pas les commandes audio et dossiers attendues.'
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
db.prepare("INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES(?,1,?,'{}','native',?)")
  .run("package-smoke", title, now);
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
  tracks:[{id:"VIDEO-1",type:"video",segments},{id:"VIDEO-2",type:"video",segments:structuredClone(segments)}],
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

    $runner = Join-Path $installRoot 'tools/hyperframes-native-runner.mjs'
    $preflightText = & $node $runner --action preflight --project-id package-smoke --quality preview
    if ($LASTEXITCODE -ne 0) { throw 'Le runner HyperFrames installé a échoué pendant son précontrôle.' }
    $preflight = ($preflightText -join "`n") | ConvertFrom-Json
    if (-not $preflight.ready) { throw "Précontrôle HyperFrames installé bloqué : $($preflight.blockers -join ' ')" }

    $composition = Join-Path $installRoot 'resources/hyperframes-lab'
    $hyperframesCli = Join-Path $installRoot 'runtime/hyperframes/node_modules/hyperframes/bin/hyperframes.mjs'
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
        if (Test-Path -LiteralPath $checkStdout) { $checkOutput += Get-Content -LiteralPath $checkStdout }
        if (Test-Path -LiteralPath $checkStderr) { $checkOutput += Get-Content -LiteralPath $checkStderr }
        if ($checkProcess.ExitCode -ne 0) { throw "Le contrôle HyperFrames depuis le paquet temporaire a échoué (code $($checkProcess.ExitCode)) : $($checkOutput -join ' ')" }
        if (Test-Path -LiteralPath $networkLog) { throw "Le moteur installé a tenté un accès réseau : $((Get-Content -LiteralPath $networkLog) -join ', ')" }
        if (($checkOutput -join "`n") -match 'Fetched .*Google Fonts') { throw 'Le bundle installé a tenté de récupérer une police sur le réseau.' }
        if (($checkOutput -join "`n") -notmatch 'Check passed') { throw "Le moteur installé ne valide pas la composition." }
    } finally { Pop-Location }

    $sentinel = Join-Path $dataRoot 'package-test-data.txt'
    Set-Content -LiteralPath $sentinel -Value 'keep after uninstall' -NoNewline
    & (Join-Path $packagingRoot 'Uninstall-TrackContentDesktop.ps1') -LocalAppDataRoot $localAppDataRoot
    if (Test-Path -LiteralPath $installRoot) { throw 'La désinstallation temporaire a laissé les fichiers applicatifs.' }
    if (-not (Test-Path -LiteralPath $sentinel -PathType Leaf)) { throw 'La désinstallation a supprimé les données Desktop temporaires.' }
    Write-Output "Paquet natif vérifié hors dépôt : installateur par utilisateur, démarrage GUI et base locale, CLI 18/2, $($scriptIds.Count) scripts, aperçu agent Dossiers en lecture seule, audit/plan CapCut sur fixture temporaire, services CapCut embarqués, stickman 3/9 et MP4 décodé par FFmpeg, précontrôle HyperFrames prêt et données conservées après désinstallation."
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
    if ($tempFull.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase) -and
        $tempFull.Length -gt $tempBase.Length -and (Test-Path -LiteralPath $tempFull)) {
        Remove-Item -LiteralPath $tempFull -Recurse -Force
    }
}
