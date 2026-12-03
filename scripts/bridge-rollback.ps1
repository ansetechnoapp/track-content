[CmdletBinding()]
param(
    [string]$BackupName,
    [string]$BridgeDriveRoot = "G:\My Drive\Allproject\_track_content_desktop_bridge"
)

$ErrorActionPreference = "Stop"
$ProjectRoot = Split-Path -Parent $PSScriptRoot
$BackupsRoot = Join-Path $ProjectRoot ".bridge-backups"
$ReportsDir  = Join-Path $BridgeDriveRoot "04_reports"
$Utf8NoBom   = New-Object System.Text.UTF8Encoding($false)

function Write-Utf8NoBom {
    param([string]$Path, [string]$Content)
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    [System.IO.File]::WriteAllText($Path, $Content, $Utf8NoBom)
}

if (-not (Test-Path -LiteralPath $BackupsRoot -PathType Container)) {
    if ($BackupName) {
        throw "Aucun dossier .bridge-backups trouve (impossible de restaurer '$BackupName')."
    }
    Write-Host "[ROLLBACK] Aucune sauvegarde disponible (aucun bundle applique pour le moment)." -ForegroundColor Yellow
    exit 0
}

if (-not $BackupName) {
    $latest = Get-ChildItem -LiteralPath $BackupsRoot -Directory | Sort-Object Name -Descending | Select-Object -First 1
    if (-not $latest) {
        Write-Host "[ROLLBACK] Aucune sauvegarde disponible dans .bridge-backups." -ForegroundColor Yellow
        exit 0
    }
    $BackupName = $latest.Name
}

$backupDir = Join-Path $BackupsRoot $BackupName
if (-not (Test-Path -LiteralPath $backupDir -PathType Container)) {
    throw "Sauvegarde introuvable : $backupDir"
}

Write-Host "[ROLLBACK] Restauration depuis $BackupName..." -ForegroundColor Cyan

$removedFiles  = New-Object System.Collections.Generic.List[string]
$restoredFiles = New-Object System.Collections.Generic.List[string]
$bundleLabel   = $BackupName

$metaPath = Join-Path $backupDir ".bridge-meta.json"
if (Test-Path -LiteralPath $metaPath) {
    $meta = Get-Content -LiteralPath $metaPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($meta.bundle) { $bundleLabel = [string]$meta.bundle }
    foreach ($rel in @($meta.addedFiles)) {
        $target = Join-Path $ProjectRoot $rel
        if (Test-Path -LiteralPath $target -PathType Leaf) {
            Remove-Item -LiteralPath $target -Force
            $removedFiles.Add($rel)
            Write-Host "  [REMOVE]  $rel" -ForegroundColor DarkYellow
        }
    }
}

Get-ChildItem -LiteralPath $backupDir -Recurse -File | ForEach-Object {
    $rel = $_.FullName.Substring($backupDir.Length).TrimStart("\")
    if ($rel -eq ".bridge-meta.json") { return }
    $dest = Join-Path $ProjectRoot $rel
    $parent = Split-Path -Parent $dest
    if (-not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    Copy-Item -LiteralPath $_.FullName -Destination $dest -Force
    $restoredFiles.Add($rel)
    Write-Host "  [RESTORE] $rel" -ForegroundColor Green
}

# Rapport de rollback pour informer immediatement le Cloud (si Drive est accessible)
$report = @(
    "# Bridge Report - Track Content Desktop",
    "",
    "- **Date :** $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))",
    "- **Action :** **ROLLBACK LOCAL EFFECTUE**",
    "- **Sauvegarde restauree :** ``$BackupName`` (bundle: ``$bundleLabel``)",
    "- **Note :** ``bridge-watch.ps1`` mettra automatiquement a jour ``05_context/codebase-snapshot.md`` avec l'etat restaure sans reappliquer l'ancien bundle."
)
if ($restoredFiles.Count -gt 0) {
    $report += @("", "## Fichiers restaures ($($restoredFiles.Count))", "")
    foreach ($f in $restoredFiles) { $report += "- ``$f``" }
}
if ($removedFiles.Count -gt 0) {
    $report += @("", "## Fichiers supprimes ($($removedFiles.Count))", "")
    foreach ($f in $removedFiles) { $report += "- ``$f``" }
}
$reportText = ($report -join "`n") + "`n"
Write-Utf8NoBom -Path (Join-Path $ProjectRoot "bridge-report.md") -Content $reportText
if (Test-Path -LiteralPath $BridgeDriveRoot) {
    try {
        Write-Utf8NoBom -Path (Join-Path $ReportsDir "bridge-report.md") -Content $reportText
    } catch {
        Write-Host "[ROLLBACK][WARN] Impossible d'ecrire bridge-report.md sur Drive : $($_.Exception.Message)" -ForegroundColor Yellow
    }
}

# Note: .bridge-state.json est conserve tel quel pour eviter que bridge-watch.ps1 ne reapplique en boucle le meme .zip depuis 03_bundles.
Write-Host "[ROLLBACK] Restauration terminee depuis $BackupName." -ForegroundColor Green
