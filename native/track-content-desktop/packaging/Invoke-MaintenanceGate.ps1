<#
.SYNOPSIS
    Unified one-shot verification gate for Track Content Desktop maintenance & UI v2 parity.
.DESCRIPTION
    Runs all verification gates in a single pass and writes a structured Markdown report:
      1. Workspace hygiene (residual build/log artifacts & pure-ASCII PowerShell scripts)
      2. Modularity budget (Rust & UI v2 file size audit against 200 KB / 100 KB thresholds)
      3. Rust build & quality (cargo clippy -D warnings, which also proves compilation; cargo test)
      4. UI v2 frontend (pnpm check + pnpm build + dist/index.html freshness)
    Speed notes:
      - Gates 3 and 4 share ONE clippy pass (clippy runs the full compiler). A separate
        `cargo check` only runs when clippy fails, to tell compile errors from lints.
      - Targets are `--bins --tests`: both binaries plus every test harness Cargo will
        actually run. The agent-update binary has `test = false`, so its test-mode build
        (compiled by `--all-targets` but never executed) is skipped.
      - Each gate's duration is written to the report.
.PARAMETER SkipTests
    Skip full `cargo test` (still runs `cargo clippy`).
.PARAMETER SkipUiBuild
    Skip `pnpm check` and `pnpm build`.
.PARAMETER Jobs
    Cargo parallelism. Default (0): TRACK_RESOURCE_CPU_THREADS when set, otherwise all
    logical processors (max-performance build rule, memory/agents/02).
.PARAMETER ReportPath
    Output Markdown report path (default: native/track-content-desktop/docs/maintenance-gate-report.md).
.PARAMETER BridgeReportsDir
    Path to `_track_content_desktop_bridge/04_reports` to mirror the report for Cloud review.
    Default: auto-detected under G:\My Drive\Allproject or G:\Mon Drive\Allproject.
#>
[CmdletBinding()]
param(
    [switch]$SkipTests,
    [switch]$SkipUiBuild,
    [int]$Jobs = 0,
    [string]$ReportPath = "",
    [string]$BridgeReportsDir = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$DesktopDir = Split-Path -Parent $ScriptDir
$RepoRoot = Split-Path -Parent (Split-Path -Parent $DesktopDir)
$CargoToml = Join-Path $DesktopDir "Cargo.toml"
$UiV2Dir = Join-Path $DesktopDir "..\..\frontend\desktop-ui"
if (-not (Test-Path -LiteralPath (Join-Path $UiV2Dir "package.json") -PathType Leaf)) {
    $UiV2Dir = Join-Path $DesktopDir "resources\ui-v2"
}

if ([string]::IsNullOrWhiteSpace($ReportPath)) {
    $ReportPath = Join-Path $DesktopDir "docs\maintenance-gate-report.md"
}

# Cargo parallelism: explicit -Jobs, else TRACK_RESOURCE_CPU_THREADS, else all logical CPUs.
$LogicalCpus = [Environment]::ProcessorCount
$JobsSource = "-Jobs parameter"
if ($Jobs -le 0) {
    $envThreads = 0
    if ([int]::TryParse([string]$env:TRACK_RESOURCE_CPU_THREADS, [ref]$envThreads) -and $envThreads -gt 0) {
        $Jobs = $envThreads
        $JobsSource = "TRACK_RESOURCE_CPU_THREADS"
    } else {
        $Jobs = [Math]::Max(1, $LogicalCpus)
        $JobsSource = "all $LogicalCpus logical CPUs (max-performance default)"
    }
}

# Drive bridge mirror: auto-detect the folder used by scripts/bridge-watch.ps1.
if ([string]::IsNullOrWhiteSpace($BridgeReportsDir)) {
    foreach ($candidate in @(
        "G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports",
        "G:\Mon Drive\Allproject\_track_content_desktop_bridge\04_reports"
    )) {
        if (Test-Path $candidate) { $BridgeReportsDir = $candidate; break }
    }
}

$CargoTargets = @("--workspace", "--bins", "--tests")
$CargoTargetsLabel = $CargoTargets -join " "

$StartedAt = Get-Date
$Results = New-Object System.Collections.Generic.List[object]
$GateWatch = [System.Diagnostics.Stopwatch]::StartNew()

function Add-GateResult {
    param(
        [string]$Gate,
        [string]$Status,
        [string]$Summary,
        [string]$Details = "",
        [double]$Seconds = -1
    )
    if ($Seconds -lt 0) { $Seconds = $GateWatch.Elapsed.TotalSeconds }
    $Results.Add([PSCustomObject]@{
        Gate    = $Gate
        Status  = $Status
        Summary = $Summary
        Details = $Details
        Seconds = [Math]::Round($Seconds, 1)
    })
    $color = switch ($Status) {
        "PASS" { "Green" }
        "WARN" { "Yellow" }
        "SKIP" { "DarkGray" }
        default { "Red" }
    }
    Write-Host ("[{0}] {1} -- {2} ({3:N1}s)" -f $Status, $Gate, $Summary, $Seconds) -ForegroundColor $color
    $GateWatch.Restart()
}

Write-Host "=== Track Content Desktop - Unified Verification Gate ===" -ForegroundColor Cyan
Write-Host ("Repo root : {0}" -f $RepoRoot)
Write-Host ("Cargo.toml: {0}" -f $CargoToml)
Write-Host ("Cargo jobs: {0} ({1})" -f $Jobs, $JobsSource)
Write-Host ""

# ---------------------------------------------------------------------------
# Gate 1: Workspace Hygiene & PowerShell ASCII Integrity
# ---------------------------------------------------------------------------
$hygieneIssues = New-Object System.Collections.Generic.List[string]
$targetCheckDir = Join-Path $DesktopDir "target_check"
if (Test-Path $targetCheckDir) {
    $hygieneIssues.Add("Residual folder present: native/track-content-desktop/target_check/")
}
$tmpMjs = Join-Path $DesktopDir "packaging\test-gui-snapshots-studio-rebuild.tmp.mjs"
if (Test-Path $tmpMjs) {
    $hygieneIssues.Add("Residual temp script present: packaging/test-gui-snapshots-studio-rebuild.tmp.mjs")
}
$workDir = Join-Path $RepoRoot "work"
if (Test-Path $workDir) {
    $oldLogs = @(Get-ChildItem -Path $workDir -Filter "flow-media-picker-cef-2026-11-02*" -ErrorAction SilentlyContinue)
    if ($oldLogs.Count -gt 0) {
        $hygieneIssues.Add(("Residual 2026-11-02 CEF logs in work/: {0} item(s)" -f $oldLogs.Count))
    }
}
$ps1Files = @(Get-ChildItem -Path (Join-Path $DesktopDir "packaging") -Filter "*.ps1" -ErrorAction SilentlyContinue)
foreach ($f in $ps1Files) {
    $bytes = [System.IO.File]::ReadAllBytes($f.FullName)
    $nonAscii = @($bytes | Where-Object { $_ -gt 127 }).Count
    if ($nonAscii -gt 0) {
        $hygieneIssues.Add(("Non-ASCII bytes ({0}) in {1}" -f $nonAscii, $f.Name))
    }
}

if ($hygieneIssues.Count -eq 0) {
    Add-GateResult -Gate "1. Workspace Hygiene" -Status "PASS" -Summary "No residual artifacts or non-ASCII .ps1 issues."
} else {
    Add-GateResult -Gate "1. Workspace Hygiene" -Status "WARN" -Summary ("{0} hygiene item(s) remaining" -f $hygieneIssues.Count) -Details ($hygieneIssues -join "`n")
}

# ---------------------------------------------------------------------------
# Gate 2: Modularity Budget (Rust src/ & UI v2 src/)
# ---------------------------------------------------------------------------
$srcRoot = Join-Path $DesktopDir "src"
$rustRoots = @($srcRoot)
$cratesRoot = Join-Path $DesktopDir "crates"
if (Test-Path $cratesRoot) {
    foreach ($crateDir in Get-ChildItem -LiteralPath $cratesRoot -Directory -ErrorAction SilentlyContinue) {
        $crateSrcRoot = Join-Path $crateDir.FullName "src"
        if (Test-Path $crateSrcRoot) { $rustRoots += $crateSrcRoot }
    }
}
$rustFiles = @()
foreach ($rustRoot in $rustRoots) {
    $rustFiles += @(Get-ChildItem -Path $rustRoot -Recurse -Filter "*.rs" -File -ErrorAction SilentlyContinue)
}
$rustOver200 = @($rustFiles | Where-Object { $_.Length -ge 204800 } | Sort-Object Length -Descending)
$rust100To200 = @($rustFiles | Where-Object { $_.Length -ge 102400 -and $_.Length -lt 204800 } | Sort-Object Length -Descending)

$uiFiles = @()
$uiSrcRoot = Join-Path $UiV2Dir "src"
if (Test-Path $uiSrcRoot) {
    $uiFiles = @(Get-ChildItem -Path $uiSrcRoot -Recurse -File -ErrorAction SilentlyContinue | Where-Object { $_.Length -ge 46080 } | Sort-Object Length -Descending)
}

$modLines = New-Object System.Collections.Generic.List[string]
$modLines.Add(("Rust > 200 KB: {0}" -f $rustOver200.Count))
foreach ($f in $rustOver200) {
    $rel = $f.FullName.Substring($DesktopDir.Length + 1).Replace("\", "/")
    $modLines.Add(("  - {0} ({1:N1} KB)" -f $rel, ($f.Length / 1024.0)))
}
$modLines.Add(("Rust 100-200 KB: {0}" -f $rust100To200.Count))
foreach ($f in $rust100To200) {
    $rel = $f.FullName.Substring($DesktopDir.Length + 1).Replace("\", "/")
    $modLines.Add(("  - {0} ({1:N1} KB)" -f $rel, ($f.Length / 1024.0)))
}
$modLines.Add(("UI v2 src/ > 45 KB: {0}" -f $uiFiles.Count))
foreach ($f in $uiFiles) {
    $rel = $f.FullName.Substring($DesktopDir.Length + 1).Replace("\", "/")
    $modLines.Add(("  - {0} ({1:N1} KB)" -f $rel, ($f.Length / 1024.0)))
}

$modStatus = if ($rustOver200.Count -eq 0 -and $uiFiles.Count -eq 0) { "PASS" } else { "WARN" }
Add-GateResult -Gate "2. Modularity Budget" -Status $modStatus -Summary ("Rust >200KB: {0} | Rust 100-200KB: {1} | UI v2 >45KB: {2}" -f $rustOver200.Count, $rust100To200.Count, $uiFiles.Count) -Details ($modLines -join "`n")

# ---------------------------------------------------------------------------
# Gates 3 + 4: one clippy pass (clippy runs the whole compiler, so a clean clippy
# run also proves compilation). cargo check only runs if clippy fails.
# ---------------------------------------------------------------------------
Write-Host ("Running cargo clippy {0} --jobs {1} -- -D warnings..." -f $CargoTargetsLabel, $Jobs) -ForegroundColor DarkCyan
$GateWatch.Restart()
$clippyOut = & cargo clippy --manifest-path $CargoToml @CargoTargets --jobs $Jobs -- -D warnings 2>&1
$clippyExit = $LASTEXITCODE
$clippySeconds = $GateWatch.Elapsed.TotalSeconds
$clippyLines = @($clippyOut | ForEach-Object { $_.ToString() })
$clippyErrCount = @($clippyLines | Where-Object { $_ -match "^error(\[.*\])?:" }).Count

if ($clippyExit -eq 0) {
    $checkExit = 0
    Add-GateResult -Gate "3. Cargo Check" -Status "PASS" -Summary ("0 compile errors ({0}), proven by the clippy pass." -f $CargoTargetsLabel) -Seconds 0
    Add-GateResult -Gate "4. Cargo Clippy (-D warnings)" -Status "PASS" -Summary ("0 Clippy warnings/errors ({0})." -f $CargoTargetsLabel) -Seconds $clippySeconds
} else {
    Write-Host "Clippy failed; running cargo check to separate compile errors from lints..." -ForegroundColor DarkCyan
    $GateWatch.Restart()
    $checkOut = & cargo check --manifest-path $CargoToml @CargoTargets --jobs $Jobs 2>&1
    $checkExit = $LASTEXITCODE
    if ($checkExit -eq 0) {
        Add-GateResult -Gate "3. Cargo Check" -Status "PASS" -Summary ("cargo check {0} succeeded (0 errors)." -f $CargoTargetsLabel)
    } else {
        $tail = ($checkOut | Select-Object -Last 40) -join "`n"
        Add-GateResult -Gate "3. Cargo Check" -Status "FAIL" -Summary ("Exit code {0}" -f $checkExit) -Details $tail
    }
    $tail = ($clippyLines | Select-Object -Last 60) -join "`n"
    Add-GateResult -Gate "4. Cargo Clippy (-D warnings)" -Status "FAIL" -Summary ("Exit code {0} (~{1} error lines)" -f $clippyExit, $clippyErrCount) -Details $tail -Seconds $clippySeconds
}

# ---------------------------------------------------------------------------
# Gate 5: Cargo Test (--all-targets / --lib + --bins)
# ---------------------------------------------------------------------------
if ($SkipTests) {
    Add-GateResult -Gate "5. Cargo Test" -Status "SKIP" -Summary "Skipped via -SkipTests."
} elseif ($checkExit -ne 0) {
    Add-GateResult -Gate "5. Cargo Test" -Status "SKIP" -Summary "Skipped because cargo check failed."
} else {
    Write-Host "Running cargo test..." -ForegroundColor DarkCyan
    $testOut = & cargo test --manifest-path $CargoToml @CargoTargets --jobs $Jobs -- --test-threads=1 2>&1
    $testExit = $LASTEXITCODE
    $testLines = @($testOut | ForEach-Object { $_.ToString() })
    $summaryLines = @($testLines | Where-Object { $_ -match "^test result:" })
    if ($testExit -eq 0) {
        $sum = if ($summaryLines.Count -gt 0) { $summaryLines -join " | " } else { "All tests passed." }
        Add-GateResult -Gate "5. Cargo Test" -Status "PASS" -Summary $sum
    } else {
        $tail = ($testLines | Select-Object -Last 60) -join "`n"
        Add-GateResult -Gate "5. Cargo Test" -Status "FAIL" -Summary ("Exit code {0}" -f $testExit) -Details $tail
    }
}

# ---------------------------------------------------------------------------
# Gate 6: UI v2 Frontend (pnpm check + pnpm build)
# ---------------------------------------------------------------------------
if ($SkipUiBuild) {
    Add-GateResult -Gate "6. UI v2 (pnpm check & build)" -Status "SKIP" -Summary "Skipped via -SkipUiBuild."
} else {
    Write-Host "Running pnpm check & pnpm build..." -ForegroundColor DarkCyan
    $pnpmCheckOut = & pnpm --dir $UiV2Dir check 2>&1
    $pnpmCheckExit = $LASTEXITCODE
    $pnpmBuildOut = & pnpm --dir $UiV2Dir build 2>&1
    $pnpmBuildExit = $LASTEXITCODE
    $distIndex = Join-Path $UiV2Dir "dist\index.html"
    $distRoot = Join-Path $UiV2Dir "dist"
    $distAssetsRoot = Join-Path $distRoot "assets"
    $distExists = Test-Path $distIndex
    $distFiles = @(Get-ChildItem -LiteralPath $distRoot -Recurse -File -ErrorAction SilentlyContinue)
    $assetFiles = @(Get-ChildItem -LiteralPath $distAssetsRoot -Recurse -File -ErrorAction SilentlyContinue)
    $jsFiles = @($assetFiles | Where-Object { $_.Extension -ieq ".js" })
    $entryJsFile = $jsFiles | Where-Object { $_.Name -like "index-*.js" } | Select-Object -First 1
    if (-not $entryJsFile -and $distExists) {
        $html = Get-Content -LiteralPath $distIndex -Raw
        $entryRef = [regex]::Match($html, '(?i)<script[^>]+src=["''](?:\./)?([^"'']+\.js)["'']')
        if ($entryRef.Success) {
            $entryPath = Join-Path $distRoot $entryRef.Groups[1].Value.Replace("/", [IO.Path]::DirectorySeparatorChar)
            if (Test-Path -LiteralPath $entryPath -PathType Leaf) { $entryJsFile = Get-Item -LiteralPath $entryPath }
        }
    }
    $entryJsBytes = if ($entryJsFile) { [long]$entryJsFile.Length } else { 0 }
    $entryJsKb = [Math]::Round($entryJsBytes / 1024.0, 1)
    $largestChunkKb = if ($jsFiles.Count -gt 0) {
        [Math]::Round((($jsFiles | Sort-Object Length -Descending | Select-Object -First 1).Length) / 1024.0, 1)
    } else { 0 }
    $totalDistBytes = [long](($distFiles | Measure-Object -Property Length -Sum).Sum)
    $totalDistKb = [Math]::Round($totalDistBytes / 1024.0, 1)
    $chunkCount = $assetFiles.Count
    if ($pnpmCheckExit -eq 0 -and $pnpmBuildExit -eq 0 -and $distExists -and $jsFiles.Count -gt 0 -and $entryJsFile -and $entryJsBytes -le (205 * 1024)) {
        Add-GateResult -Gate "6. UI v2 (pnpm check & build)" -Status "PASS" -Summary ("0 svelte-check errors, dist built (entry: {0} KB (limit 205 KB), largest: {1} KB, total: {2} KB, {3} assets)." -f $entryJsKb, $largestChunkKb, $totalDistKb, $chunkCount)
    } else {
        $details = "=== pnpm check (exit $pnpmCheckExit) ===`n" + (($pnpmCheckOut | Select-Object -Last 30) -join "`n") + "`n=== pnpm build (exit $pnpmBuildExit) ===`n" + (($pnpmBuildOut | Select-Object -Last 30) -join "`n")
        $details += "`nentry: $entryJsKb KB (limit 205 KB; $entryJsBytes bytes)"
        Add-GateResult -Gate "6. UI v2 (pnpm check & build)" -Status "FAIL" -Summary ("check={0}, build={1}, distExists={2}, jsChunks={3}, entryBytes={4}" -f $pnpmCheckExit, $pnpmBuildExit, $distExists, $jsFiles.Count, $entryJsBytes) -Details $details
    }
}

# ---------------------------------------------------------------------------
# Write Markdown Report
# ---------------------------------------------------------------------------
$FinishedAt = Get-Date
$DurationSec = [Math]::Round(($FinishedAt - $StartedAt).TotalSeconds, 1)
$FailedCount = @($Results | Where-Object { $_.Status -eq "FAIL" }).Count
$WarnCount = @($Results | Where-Object { $_.Status -eq "WARN" }).Count
$Overall = if ($FailedCount -gt 0) { "FAIL" } elseif ($WarnCount -gt 0) { "PASS_WITH_WARNINGS" } else { "PASS" }

$md = New-Object System.Collections.Generic.List[string]
$md.Add("# Maintenance & Quality Gate Report - Track Content Desktop")
$md.Add("")
$md.Add(("- **Date :** {0}" -f $FinishedAt.ToString("yyyy-MM-dd HH:mm:ss")))
$md.Add(("- **Duration :** {0}s" -f $DurationSec))
$md.Add(("- **Cargo jobs :** {0} ({1}); targets: {2}" -f $Jobs, $JobsSource, $CargoTargetsLabel))
$md.Add(("- **Overall Status :** **{0}** (FAIL: {1}, WARN: {2})" -f $Overall, $FailedCount, $WarnCount))
$md.Add("")
$md.Add("## Gate Summary")
$md.Add("")
$md.Add("| Gate | Status | Duration | Summary |")
$md.Add("| :--- | :--- | ---: | :--- |")
foreach ($r in $Results) {
    $safeSummary = $r.Summary.Replace("|", "\|")
    $md.Add(("| {0} | **{1}** | {2:N1}s | {3} |" -f $r.Gate, $r.Status, $r.Seconds, $safeSummary))
}

foreach ($r in $Results) {
    if (-not [string]::IsNullOrWhiteSpace($r.Details)) {
        $md.Add("")
        $md.Add(("## Details: {0}" -f $r.Gate))
        $md.Add("")
        $md.Add('```text')
        $md.Add($r.Details)
        $md.Add('```')
    }
}

$reportDir = Split-Path -Parent $ReportPath
if (-not (Test-Path $reportDir)) {
    New-Item -ItemType Directory -Path $reportDir -Force | Out-Null
}
[System.IO.File]::WriteAllText($ReportPath, ($md -join "`n") + "`n", [System.Text.UTF8Encoding]::new($false))
Write-Host ""
Write-Host ("Report written to: {0}" -f $ReportPath) -ForegroundColor Cyan

if (-not [string]::IsNullOrWhiteSpace($BridgeReportsDir)) {
    if (Test-Path $BridgeReportsDir) {
        $bridgeCopy = Join-Path $BridgeReportsDir "maintenance-gate-report.md"
        Copy-Item -Path $ReportPath -Destination $bridgeCopy -Force
        Write-Host ("Mirrored report to Drive bridge: {0}" -f $bridgeCopy) -ForegroundColor Cyan
    } else {
        Write-Host ("Drive bridge folder not found, report NOT mirrored: {0}" -f $BridgeReportsDir) -ForegroundColor Yellow
    }
}

if ($FailedCount -gt 0) {
    exit 1
}
exit 0
