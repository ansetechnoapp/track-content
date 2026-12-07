<#
.SYNOPSIS
    Safe, auditable workspace cleanup and bridge-watcher health check for Track Content Desktop.

.DESCRIPTION
    Identifies and optionally removes safe build/test/diagnostic clutter inside
    native/track-content-desktop/ without touching source code, SQLite user data,
    or active runtimes. Runs in DryRun mode by default unless -Apply is specified.

.PARAMETER Apply
    Actually delete the selected targets. Without -Apply, only reports what would be removed.

.PARAMETER IncludeDiagnostics
    Also include root diagnostic JSON files and the residual *.tmp.mjs packaging test file
    (only if no references are found in src/, packaging/, or tests/).

.PARAMETER IncludeCefArchive
    Also include the superseded CEF archive directory
    runtime/cef/154.0.34-protocol5-archive-2026-10-24.

.PARAMETER CheckBridgeWatcher
    Inspect running powershell/cargo processes related to scripts/bridge-watch.ps1
    and print diagnostic guidance if a build appears stalled.
#>
[CmdletBinding()]
param(
    [switch]$Apply,
    [switch]$IncludeDiagnostics,
    [switch]$IncludeCefArchive,
    [switch]$CheckBridgeWatcher
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$PackagingDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$DesktopRoot = (Resolve-Path (Join-Path $PackagingDir '..')).Path
$RepoRoot = (Resolve-Path (Join-Path $DesktopRoot '..\..')).Path

function Assert-InsideDesktopRoot {
    param([Parameter(Mandatory = $true)][string]$CandidatePath)
    $fullDesktop = [System.IO.Path]::GetFullPath($DesktopRoot).TrimEnd('\') + '\'
    $fullCandidate = [System.IO.Path]::GetFullPath($CandidatePath)
    if (-not $fullCandidate.StartsWith($fullDesktop, [System.StringComparison]::OrdinalIgnoreCase)) {
        throw "Safety guard blocked path outside desktop root: $fullCandidate"
    }
}

function Get-PathSizeBytes {
    param([Parameter(Mandatory = $true)][string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) {
        return [int64]0
    }
    $item = Get-Item -LiteralPath $Path -Force
    if (-not $item.PSIsContainer) {
        return [int64]$item.Length
    }
    $sum = [int64]0
    Get-ChildItem -LiteralPath $Path -Recurse -File -Force -ErrorAction SilentlyContinue | ForEach-Object {
        $sum += $_.Length
    }
    return $sum
}

function Format-Size {
    param([int64]$Bytes)
    if ($Bytes -ge 1GB) { return ('{0:N2} GB' -f ($Bytes / 1GB)) }
    if ($Bytes -ge 1MB) { return ('{0:N2} MB' -f ($Bytes / 1MB)) }
    if ($Bytes -ge 1KB) { return ('{0:N1} KB' -f ($Bytes / 1KB)) }
    return "$Bytes B"
}

function Test-FileReferencedInRepo {
    param([Parameter(Mandatory = $true)][string]$FileName)
    $searchDirs = @(
        (Join-Path $DesktopRoot 'src'),
        (Join-Path $DesktopRoot 'packaging'),
        (Join-Path $DesktopRoot 'tests'),
        (Join-Path $RepoRoot 'scripts')
    )
    foreach ($dir in $searchDirs) {
        if (-not (Test-Path -LiteralPath $dir)) { continue }
        $hits = Get-ChildItem -LiteralPath $dir -Recurse -File -ErrorAction SilentlyContinue |
            Where-Object { $_.Name -ne $FileName } |
            Select-String -SimpleMatch -Pattern $FileName -ErrorAction SilentlyContinue
        if ($hits) {
            return $true
        }
    }
    return $false
}

if ($CheckBridgeWatcher) {
    Write-Host '=== Bridge Watcher Health Check ==='
    $bridgeStatusPath = Join-Path $RepoRoot 'scripts\bridge-watch.ps1'
    Write-Host "Repo root   : $RepoRoot"
    Write-Host "Watcher     : $bridgeStatusPath"
    $procs = Get-CimInstance Win32_Process -ErrorAction SilentlyContinue | Where-Object {
        ($_.Name -match 'pwsh|powershell|cargo|rustc|clippy') -and
        ($_.CommandLine -match 'bridge-watch|track-content-desktop')
    }
    if (-not $procs) {
        Write-Host 'Status      : No active bridge-watch or desktop cargo process detected.'
        Write-Host 'Restart cmd : pwsh -NoProfile -ExecutionPolicy Bypass -File scripts/bridge-watch.ps1'
    } else {
        foreach ($p in $procs) {
            Write-Host ("PID {0,-7} {1,-16} {2}" -f $p.ProcessId, $p.Name, $p.CommandLine)
        }
    }
    Write-Host ''
}

$targets = New-Object System.Collections.Generic.List[object]

function Add-CleanupTarget {
    param(
        [string]$RelativePath,
        [string]$Category,
        [string]$Reason,
        [switch]$VerifyUnreferenced
    )
    $fullPath = Join-Path $DesktopRoot $RelativePath
    Assert-InsideDesktopRoot -CandidatePath $fullPath
    if (-not (Test-Path -LiteralPath $fullPath)) {
        return
    }
    if ($VerifyUnreferenced) {
        $leaf = Split-Path -Leaf $fullPath
        if (Test-FileReferencedInRepo -FileName $leaf) {
            Write-Host "[SKIP - REFERENCED] $RelativePath (referenced in repo)"
            return
        }
    }
    $size = Get-PathSizeBytes -Path $fullPath
    $targets.Add([PSCustomObject]@{
        RelativePath = $RelativePath
        FullPath     = $fullPath
        Category     = $Category
        Reason       = $Reason
        SizeBytes    = $size
    })
}

# 1. Always-safe temporary build and historical test run clutter
Add-CleanupTarget -RelativePath 'target_check' -Category 'BuildCache' -Reason 'Separate cargo check directory polluting codebase-index.md (550+ fingerprint files)'

$workDir = Join-Path $DesktopRoot 'work'
if (Test-Path -LiteralPath $workDir) {
    Get-ChildItem -LiteralPath $workDir -Directory -Filter 'flow-media-picker-cef-2026-11-02*' -ErrorAction SilentlyContinue | ForEach-Object {
        $rel = Join-Path 'work' $_.Name
        Add-CleanupTarget -RelativePath $rel -Category 'StaleLogs' -Reason 'Historical CEF picker retry logs from 2026-11-02'
    }
}

# 2. Optional diagnostic artifacts and residual .tmp.mjs file
if ($IncludeDiagnostics) {
    Add-CleanupTarget -RelativePath 'packaging\test-gui-snapshots-studio-rebuild.tmp.mjs' -Category 'TempScript' -Reason 'Residual .tmp.mjs packaging test file' -VerifyUnreferenced
    Add-CleanupTarget -RelativePath '.text-audio-cdp-diagnostic.json' -Category 'Diagnostic' -Reason 'Ad-hoc CDP diagnostic JSON at crate root' -VerifyUnreferenced
    Add-CleanupTarget -RelativePath 'playback-audit-input.json' -Category 'Diagnostic' -Reason 'Ad-hoc playback audit input JSON at crate root' -VerifyUnreferenced
    Add-CleanupTarget -RelativePath 'playback-audit-request.json' -Category 'Diagnostic' -Reason 'Ad-hoc playback audit request JSON at crate root' -VerifyUnreferenced
}

# 3. Optional superseded CEF protocol5 archive
if ($IncludeCefArchive) {
    Add-CleanupTarget -RelativePath 'runtime\cef\154.0.34-protocol5-archive-2026-10-24' -Category 'CefArchive' -Reason 'Superseded CEF protocol5 archive from 2026-10-24'
}

Write-Host '=== Track Content Desktop - Workspace Cleanup ==='
Write-Host ("Mode        : {0}" -f ($(if ($Apply) { 'APPLY (deleting targets)' } else { 'DRY-RUN (preview only, pass -Apply to delete)' })))
Write-Host ("DesktopRoot : {0}" -f $DesktopRoot)
Write-Host ''

if ($targets.Count -eq 0) {
    Write-Host 'Nothing to clean for the selected options.'
    exit 0
}

$totalBytes = [int64]0
foreach ($t in $targets) {
    $totalBytes += $t.SizeBytes
    Write-Host ("[{0,-10}] {1,-58} {2,10}  ({3})" -f $t.Category, $t.RelativePath, (Format-Size $t.SizeBytes), $t.Reason)
}

Write-Host ''
Write-Host ("Total reclaimable: {0} across {1} target(s)." -f (Format-Size $totalBytes), $targets.Count)

if (-not $Apply) {
    Write-Host ''
    Write-Host 'Dry-run complete. Re-run with -Apply (and optionally -IncludeDiagnostics -IncludeCefArchive) to execute.'
    exit 0
}

Write-Host ''
foreach ($t in $targets) {
    Assert-InsideDesktopRoot -CandidatePath $t.FullPath
    Remove-Item -LiteralPath $t.FullPath -Recurse -Force
    Write-Host ("[REMOVED] {0}" -f $t.RelativePath)
}

Write-Host ''
Write-Host ("Cleanup finished. Freed approximately {0}." -f (Format-Size $totalBytes))
