[CmdletBinding()]
param(
    [string]$BridgeRoot = "",
    [string[]]$Scope = @(),
    [double]$PollSeconds = 1.5,
    [int]$DebounceSeconds = 4,
    [int]$Jobs = 0,
    [int]$KeepOk = 5,
    [int]$KeepErr = 5,
    [int]$KeepBundles = 3,
    [int]$KeepFailedBundles = 2,
    [switch]$AllowCargoToml,
    [switch]$WithRepomix,
    [switch]$Once,
    [switch]$PruneNow
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.IO.Compression.FileSystem

$script:WatcherVersion = "3.0.3"
$script:WatcherPidOwned = $false

$ProjectRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
# Desktop and UI folders, relative to the repository root. The former native/
# folder is retired: no bundle path under it is accepted.
$DesktopRel = "backend/desktop"
$UiRel = "frontend/desktop-ui"
$DesktopRoot = Join-Path $ProjectRoot $DesktopRel.Replace("/", "\")
$CargoManifest = Join-Path $DesktopRoot "Cargo.toml"
$UiV2Root = Join-Path $ProjectRoot $UiRel.Replace("/", "\")
$ScopeFilePath = Join-Path $ProjectRoot ".bridge-scope.txt"
$BackupRoot = Join-Path $ProjectRoot ".bridge-backups"
$LegacyStatePath = Join-Path $ProjectRoot ".bridge-state.json"
$LocalStateRoot = Join-Path $ProjectRoot ".bridge-state"
$ProcessedBundlesPath = Join-Path $LocalStateRoot "processed-bundles.json"
$WatcherLogPath = Join-Path $LocalStateRoot "watcher.log"
$WatcherPidPath = Join-Path $LocalStateRoot "watcher.pid"
$RejectedEphemeralRoot = Join-Path $LocalStateRoot "rejected-ephemeral"

function Resolve-BridgeRoot {
    param([string]$Explicit)
    if (-not [string]::IsNullOrWhiteSpace($Explicit)) {
        return [System.IO.Path]::GetFullPath($Explicit)
    }
    $candidates = @(
        "G:\My Drive\Allproject\_track_content_desktop_bridge",
        "G:\Mon Drive\Allproject\_track_content_desktop_bridge"
    )
    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate) {
            return $candidate
        }
    }
    return $candidates[0]
}

$BridgeRoot = Resolve-BridgeRoot -Explicit $BridgeRoot
$BundlesDir = Join-Path $BridgeRoot "03_bundles"
$ReportsDir = Join-Path $BridgeRoot "04_reports"
$ContextDir = Join-Path $BridgeRoot "05_context"
$LiveDir = Join-Path $ReportsDir "live"
$EphemeralDir = Join-Path $ReportsDir "ephemeral"
$ScopeRequestPath = Join-Path $ContextDir "scope-request.txt"
$QueryRequestPath = Join-Path $ContextDir "query-request.txt"
$PerfRequestPath = Join-Path $ContextDir "perf-request.txt"
$SnapshotPath = Join-Path $ContextDir "codebase-snapshot.md"
$IndexPath = Join-Path $ContextDir "codebase-index.md"
$RulesPath = Join-Path $ContextDir "bridge-rules.md"
$PulsePath = Join-Path $ContextDir "repo-pulse.json"
$ReportPath = Join-Path $ReportsDir "bridge-report.md"
$StatusPath = Join-Path $ReportsDir "bridge-status.json"
$QueryResultPath = Join-Path $ReportsDir "query-result.md"
$PerfBaselinePath = Join-Path $ReportsDir "perf-baseline.json"
$LatestErrorsPath = Join-Path $LiveDir "latest-errors.md"
$RuntimeTailPath = Join-Path $LiveDir "runtime-tail.log"
$BuildHistoryPath = Join-Path $LiveDir "build-history.jsonl"
$CapturePerfPath = Join-Path $DesktopRoot "packaging\Capture-PerfBaseline.ps1"

foreach ($directory in @(
        $BundlesDir, $ReportsDir, $ContextDir, $BackupRoot, $LocalStateRoot,
        $LiveDir, $EphemeralDir, $RejectedEphemeralRoot
    )) {
    if (-not (Test-Path -LiteralPath $directory)) {
        New-Item -ItemType Directory -Path $directory -Force | Out-Null
    }
}

$AllowedPrefixes = @(
    "$DesktopRel/src/",
    "$DesktopRel/crates/",
    "$DesktopRel/tests/",
    "$DesktopRel/resources/",
    "$DesktopRel/schemas/",
    "$DesktopRel/docs/",
    "$DesktopRel/packaging/",
    "$DesktopRel/browser-runtime/",
    "$DesktopRel/renderer-runtime/",
    "$UiRel/"
)
$AllowedExact = @("$DesktopRel/build.rs")
$TrackedExtensions = @(
    ".rs", ".toml", ".json", ".md", ".ps1", ".mjs", ".js", ".ts",
    ".yaml", ".yml", ".txt", ".sql", ".css", ".html", ".svelte", ".svg"
)
$ExcludedDirNames = @(
    "runtime", "work", "target", "target_check", "dist", "benchmark-results",
    "node_modules", ".git", ".bridge-backups", ".bridge-state", "out", "build"
)
$ExcludedLogDirNames = @(
    "ui-v2-webview", "EBWebView", "CEF", "cef-browser", "cef-canvas-renderer",
    "leveldb", "Local Storage", "Session Storage", "IndexedDB", "Cache",
    "Code Cache", "GPUCache", "Service Worker"
)

$script:InternalErrors = New-Object System.Collections.Generic.List[string]
$script:BuildContext = $null
$script:PerfContext = $null
$script:LastPulseSha = ""
$script:LastPulseAt = [DateTime]::MinValue
$script:LastRuntimeTailSha = ""
$script:LastRuntimeTailAt = [DateTime]::MinValue
$script:LastErrorsAt = [DateTime]::MinValue
$script:NextLogScanAt = [DateTime]::MinValue
$script:LogScanJob = $null
$script:LogSourceErrors = @()
$script:ApplicationLogPaths = @()
$script:ErrorsDirty = $true
$script:LastMaintenanceAt = [DateTime]::MinValue
$script:LastStatusAt = [DateTime]::MinValue
$script:LastHeartbeatAt = [DateTime]::MinValue
$script:CurrentStage = "idle"
$script:CurrentStageStartedAt = [DateTime]::UtcNow
$script:BuildStartedAt = [DateTime]::UtcNow
$script:IndexCountBefore = 0

function Write-BridgeLog {
    param(
        [string]$Message,
        [ValidateSet("INFO", "EVENT", "BUILD", "OK", "WARN", "ERROR", "PURGE")]
        [string]$Level = "INFO"
    )
    if ([string]::IsNullOrWhiteSpace($Message)) { return }
    $clean = ($Message -replace '[\r\n]+', ' ').Trim()
    $stamp = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    $line = "$stamp [$Level] $clean"
    $color = switch ($Level) {
        "EVENT" { "Cyan" }
        "BUILD" { "Yellow" }
        "OK" { "Green" }
        "WARN" { "DarkYellow" }
        "ERROR" { "Red" }
        "PURGE" { "Magenta" }
        default { "Gray" }
    }
    try {
        Write-Host $line -ForegroundColor $color
    } catch {}
    try {
        Add-Content -LiteralPath $WatcherLogPath -Value $line -Encoding UTF8
    } catch {}
}

function Get-WatcherProcessInfo {
    param([int]$TargetProcessId)
    $info = $null
    try {
        $info = Get-CimInstance -ClassName Win32_Process -Filter "ProcessId = $TargetProcessId" -ErrorAction Stop |
            Select-Object -First 1
    } catch {
        $info = $null
    }
    return $info
}

function Stop-ExistingWatcher {
    if (-not (Test-Path -LiteralPath $WatcherPidPath -PathType Leaf)) { return }
    $raw = ""
    try { $raw = [string](Get-Content -LiteralPath $WatcherPidPath -Raw -Encoding UTF8) } catch { $raw = "" }
    $oldPid = 0
    if (-not [int]::TryParse($raw.Trim(), [ref]$oldPid) -or $oldPid -le 0) {
        Remove-Item -LiteralPath $WatcherPidPath -Force -ErrorAction SilentlyContinue
        Write-BridgeLog -Level WARN -Message "watcher.pid illisible: fichier remplace."
        return
    }
    if ($oldPid -eq $PID) { return }
    $info = Get-WatcherProcessInfo -TargetProcessId $oldPid
    if ($null -eq $info) {
        Remove-Item -LiteralPath $WatcherPidPath -Force -ErrorAction SilentlyContinue
        Write-BridgeLog -Level INFO -Message "watcher.pid orphelin ($oldPid) nettoye."
        return
    }
    if ([string]$info.CommandLine -notmatch '(?i)bridge-watch\.ps1') {
        Remove-Item -LiteralPath $WatcherPidPath -Force -ErrorAction SilentlyContinue
        Write-BridgeLog -Level WARN -Message "pid $oldPid n'est pas un watcher bridge: pid file ignore."
        return
    }
    Write-BridgeLog -Level EVENT -Message "Arret de l'ancien watcher pid $oldPid."
    try {
        Stop-Process -Id $oldPid -ErrorAction Stop
    } catch {
        Write-BridgeLog -Level WARN -Message "Signal d'arret refuse pour pid $oldPid`: $($_.Exception.Message)"
    }
    $deadline = (Get-Date).AddSeconds(10)
    while ((Get-Date) -lt $deadline -and $null -ne (Get-WatcherProcessInfo -TargetProcessId $oldPid)) {
        Start-Sleep -Milliseconds 250
    }
    if ($null -ne (Get-WatcherProcessInfo -TargetProcessId $oldPid)) {
        Write-BridgeLog -Level WARN -Message "pid $oldPid toujours actif: arret force."
        try { Stop-Process -Id $oldPid -Force -ErrorAction Stop } catch {}
        Start-Sleep -Milliseconds 500
    }
    Remove-Item -LiteralPath $WatcherPidPath -Force -ErrorAction SilentlyContinue
}

function Enter-WatcherInstance {
    Stop-ExistingWatcher
    try {
        $encoding = New-Object System.Text.UTF8Encoding($false)
        [System.IO.File]::WriteAllText($WatcherPidPath, "$PID`n", $encoding)
        $script:WatcherPidOwned = $true
    } catch {
        Write-BridgeLog -Level WARN -Message "Impossible d'ecrire watcher.pid : $($_.Exception.Message)"
    }
}

function Remove-WatcherPidFile {
    if (-not $script:WatcherPidOwned) { return }
    $script:WatcherPidOwned = $false
    if (-not (Test-Path -LiteralPath $WatcherPidPath -PathType Leaf)) { return }
    try {
        $raw = (Get-Content -LiteralPath $WatcherPidPath -Raw -Encoding UTF8)
        $owner = 0
        if ($null -ne $raw -and [int]::TryParse($raw.Trim(), [ref]$owner) -and $owner -ne $PID) { return }
        Remove-Item -LiteralPath $WatcherPidPath -Force -ErrorAction SilentlyContinue
    } catch {}
}

function Add-InternalError {
    param([string]$Message)
    if ([string]::IsNullOrWhiteSpace($Message)) { return }
    $script:InternalErrors.Add(($Message -replace "[`r`n]+", " ").Trim())
    $script:ErrorsDirty = $true
    if ($script:InternalErrors.Count -gt 300) {
        $script:InternalErrors.RemoveRange(0, $script:InternalErrors.Count - 300)
    }
    Write-BridgeLog -Level ERROR -Message $Message
}

function Get-StringSha256 {
    param([string]$Text)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($Text)
        return ([System.BitConverter]::ToString($sha.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()
    } finally {
        $sha.Dispose()
    }
}

function Limit-Utf8Bytes {
    param([string]$Text, [int]$MaxBytes)
    $encoding = New-Object System.Text.UTF8Encoding($false)
    if ($encoding.GetByteCount($Text) -le $MaxBytes) { return $Text }
    $low = 0
    $high = $Text.Length
    while ($low -lt $high) {
        $middle = [int][Math]::Ceiling(($low + $high) / 2.0)
        if ($encoding.GetByteCount($Text.Substring(0, $middle)) -le $MaxBytes) {
            $low = $middle
        } else {
            $high = $middle - 1
        }
    }
    return $Text.Substring(0, $low)
}

function Get-FileSha256Safe {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return "" }
    try {
        return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    } catch {
        return ""
    }
}

function Write-DriveFileAtomic {
    param([string]$Path, [string]$Content)
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    $bytes = $utf8.GetBytes($Content)
    $shaProvider = [System.Security.Cryptography.SHA256]::Create()
    try {
        $sha = ([System.BitConverter]::ToString($shaProvider.ComputeHash($bytes))).Replace("-", "").ToLowerInvariant()
    } finally {
        $shaProvider.Dispose()
    }
    $existingSha = Get-FileSha256Safe -Path $Path
    if ($existingSha -eq $sha) { return $false }
    $delays = @(250, 500, 1000, 1500, 2000)
    for ($attempt = 0; $attempt -lt 5; $attempt++) {
        try {
            $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write, [System.IO.FileShare]::Read)
            try {
                $stream.Write($bytes, 0, $bytes.Length)
                $stream.Flush()
            } finally {
                $stream.Dispose()
            }
            return $true
        } catch [System.IO.IOException] {
            if ($attempt -eq 4) { throw }
            Start-Sleep -Milliseconds $delays[$attempt]
        } catch [System.UnauthorizedAccessException] {
            if ($attempt -eq 4) { throw }
            Start-Sleep -Milliseconds $delays[$attempt]
        }
    }
    return $false
}

function Normalize-RelPath {
    param([string]$Rel)
    $norm = $Rel.Trim().Replace("\", "/")
    while ($norm.StartsWith("./")) { $norm = $norm.Substring(2) }
    while ($norm.StartsWith("/")) { $norm = $norm.Substring(1) }
    return $norm
}

function Test-AllowedBundlePath {
    param([string]$RelPath)
    $norm = Normalize-RelPath -Rel $RelPath
    if ([string]::IsNullOrWhiteSpace($norm)) { return $false }
    if ($norm.Contains("..") -or $norm.Contains(":")) { return $false }
    if ($norm.StartsWith("native/", [System.StringComparison]::OrdinalIgnoreCase)) { return $false }
    if ($norm -eq "$DesktopRel/Cargo.toml") {
        return [bool]$AllowCargoToml
    }
    if ($AllowedExact -contains $norm) { return $true }
    foreach ($prefix in $AllowedPrefixes) {
        if ($norm.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }
    return $false
}

function Get-ObjectPropertyNames {
    param($Object)
    if ($null -eq $Object) { return }
    foreach ($property in $Object.PSObject.Properties) {
        $property.Name
    }
}

function Load-BridgeState {
    $state = [pscustomobject]@{
        lastSnapshotSha256 = ""
        lastBundle = ""
        lastStatus = "IDLE"
        processedBundles = @()
    }
    $legacy = $null
    if (Test-Path -LiteralPath $LegacyStatePath) {
        try {
            $legacy = (Get-Content -LiteralPath $LegacyStatePath -Raw -Encoding UTF8) | ConvertFrom-Json
            if ($null -ne $legacy) {
                $state.lastSnapshotSha256 = [string]$legacy.lastSnapshotSha256
                $state.lastBundle = [string]$legacy.lastBundle
                $state.lastStatus = [string]$legacy.lastStatus
            }
        } catch {
            Add-InternalError -Message "Unable to read legacy bridge state: $($_.Exception.Message)"
        }
    }
    if (Test-Path -LiteralPath $ProcessedBundlesPath) {
        try {
            $parsed = (Get-Content -LiteralPath $ProcessedBundlesPath -Raw -Encoding UTF8) | ConvertFrom-Json
            if ($null -ne $parsed -and $parsed.entries) {
                $state.processedBundles = @($parsed.entries)
                foreach ($entry in $state.processedBundles) {
                    if ($entry.status -eq "CONFLICT") { $entry.status = "CONFLIT DETECTE" }
                    if ($entry.status -eq "ERROR") { $entry.status = "ERREURS DETECTEES" }
                    $processedAtProperty = $entry.PSObject.Properties["processedAt"]
                    if ($null -eq $processedAtProperty -or [string]::IsNullOrWhiteSpace([string]$entry.processedAt)) {
                        if ($null -eq $processedAtProperty) {
                            $entry | Add-Member -NotePropertyName processedAt -NotePropertyValue (Get-Date).ToString("o") | Out-Null
                        } else {
                            $entry.processedAt = (Get-Date).ToString("o")
                        }
                    }
                    if ($entry.sha256.Length -eq 12) {
                        $zipPath = Join-Path $BundlesDir $entry.fileName
                        $fullSha = Get-FileSha256Safe -Path $zipPath
                        if ($fullSha.StartsWith($entry.sha256, [System.StringComparison]::OrdinalIgnoreCase)) {
                            $entry.sha256 = $fullSha
                        }
                    }
                }
            }
        } catch {
            Add-InternalError -Message "Unable to read processed-bundles.json: $($_.Exception.Message)"
        }
    } elseif ($null -ne $legacy) {
        try {
            $names = @(Get-ObjectPropertyNames -Object $legacy.processedBundles)
            foreach ($name in $names) {
                $parts = $name -split ":"
                $fileName = $parts[0]
                $sha = if ($parts.Count -gt 1) { $parts[1] } else { "" }
                $zipPath = Join-Path $BundlesDir $fileName
                $fullSha = Get-FileSha256Safe -Path $zipPath
                if ($fullSha.StartsWith($sha, [System.StringComparison]::OrdinalIgnoreCase)) { $sha = $fullSha }
                $legacyStatus = [string]$legacy.processedBundles.$name
                if ($legacyStatus -eq "CONFLICT") { $legacyStatus = "CONFLIT DETECTE" }
                $state.processedBundles += [pscustomobject]@{
                    fileName = $fileName
                    sha256 = $sha
                    status = $legacyStatus
                    processedAt = (Get-Date).ToString("o")
                    }
            }
        } catch {
            Add-InternalError -Message "Unable to migrate legacy bridge state: $($_.Exception.Message)"
        }
    }
    return $state
}

function Save-ProcessedBundles {
    param($State)
    $payload = [ordered]@{
        schemaVersion = 1
        entries = @($State.processedBundles)
    }
    $json = ($payload | ConvertTo-Json -Depth 5) + "`n"
    Write-DriveFileAtomic -Path $ProcessedBundlesPath -Content $json | Out-Null
}

function Save-LegacyBridgeState {
    param($State)
    $processed = [ordered]@{}
    foreach ($entry in @($State.processedBundles)) {
        $shortSha = if ($entry.sha256.Length -ge 12) { $entry.sha256.Substring(0, 12) } else { $entry.sha256 }
        $processed["$($entry.fileName):$shortSha"] = $entry.status
    }
    $payload = [ordered]@{
        lastSnapshotSha256 = $State.lastSnapshotSha256
        lastBundle = $State.lastBundle
        lastStatus = $State.lastStatus
        processedBundles = $processed
    }
    $json = ($payload | ConvertTo-Json -Depth 6) + "`n"
    [IO.File]::WriteAllText($LegacyStatePath, $json, (New-Object System.Text.UTF8Encoding($false)))
}

function Get-ProcessedEntry {
    param($State, [string]$FileName, [string]$Sha256)
    foreach ($entry in @($State.processedBundles)) {
        if ($entry.fileName -eq $FileName -and $entry.sha256 -eq $Sha256) {
            return $entry
        }
    }
    return $null
}

function Set-ProcessedEntry {
    param($State, [string]$FileName, [string]$Sha256, [string]$Status)
    $existing = Get-ProcessedEntry -State $State -FileName $FileName -Sha256 $Sha256
    if ($null -ne $existing) {
        $existing.status = $Status
        $existing.processedAt = (Get-Date).ToString("o")
    } else {
        $State.processedBundles += [pscustomobject]@{
            fileName = $FileName
            sha256 = $Sha256
            status = $Status
            processedAt = (Get-Date).ToString("o")
        }
    }
    Save-ProcessedBundles -State $State
}

function Get-TrackedFiles {
    $results = New-Object System.Collections.Generic.List[string]
    $roots = @(
        $DesktopRoot,
        (Join-Path $ProjectRoot "scripts\bridge-watch.ps1")
    )
    $roots += $UiV2Root
    $setup = Join-Path $ProjectRoot "scripts\setup-bridge.ps1"
    if (Test-Path -LiteralPath $setup) { $roots += $setup }
    foreach ($root in $roots) {
        if (Test-Path -LiteralPath $root -PathType Leaf) {
            $results.Add($root.Substring($ProjectRoot.Length + 1).Replace("\", "/"))
            continue
        }
        if (-not (Test-Path -LiteralPath $root)) { continue }
        $stack = New-Object System.Collections.Generic.Stack[string]
        $stack.Push($root)
        while ($stack.Count -gt 0) {
            $current = $stack.Pop()
            foreach ($directory in [System.IO.Directory]::GetDirectories($current)) {
                $name = Split-Path -Leaf $directory
                if ($ExcludedDirNames -contains $name) { continue }
                $stack.Push($directory)
            }
            foreach ($file in [System.IO.Directory]::GetFiles($current)) {
                $extension = [System.IO.Path]::GetExtension($file).ToLowerInvariant()
                if ($TrackedExtensions -contains $extension) {
                    $results.Add($file.Substring($ProjectRoot.Length + 1).Replace("\", "/"))
                }
            }
        }
    }
    $array = $results.ToArray()
    [Array]::Sort($array)
    return ,([string[]]$array)
}

function Read-ActiveScope {
    if ($Scope.Count -gt 0) {
        $items = @($Scope | ForEach-Object { Normalize-RelPath -Rel $_ } | Where-Object { $_ -ne "" })
        return ,([string[]]$items)
    }
    if (Test-Path -LiteralPath $ScopeFilePath) {
        $items = New-Object System.Collections.Generic.List[string]
        foreach ($line in @(Get-Content -LiteralPath $ScopeFilePath -Encoding UTF8)) {
            $trimmed = [string]$line
            $trimmed = $trimmed.Trim()
            if ($trimmed -eq "" -or $trimmed.StartsWith("#")) { continue }
            $items.Add((Normalize-RelPath -Rel $trimmed))
        }
        return ,([string[]]$items.ToArray())
    }
    return ,([string[]]@())
}

function Test-MatchesScope {
    param([string]$RelPath, [string[]]$ActiveScope)
    if ($ActiveScope.Count -eq 0) { return $true }
    foreach ($entry in $ActiveScope) {
        if ($RelPath.Equals($entry, [System.StringComparison]::OrdinalIgnoreCase)) { return $true }
        $prefix = if ($entry.EndsWith("/")) { $entry } else { $entry + "/" }
        if ($RelPath.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    return $false
}

function Get-WorkspaceFingerprint {
    param([string[]]$Files, [string[]]$ActiveScope)
    $builder = New-Object System.Text.StringBuilder
    [void]$builder.AppendLine("SCOPE:" + ($ActiveScope -join ","))
    foreach ($rel in $Files) {
        $full = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
        if (Test-Path -LiteralPath $full -PathType Leaf) {
            $item = Get-Item -LiteralPath $full
            [void]$builder.AppendLine("$rel|$($item.Length)|$($item.LastWriteTimeUtc.Ticks)")
        }
    }
    return Get-StringSha256 -Text $builder.ToString()
}

function Get-LangTag {
    param([string]$RelPath)
    switch ([System.IO.Path]::GetExtension($RelPath).ToLowerInvariant()) {
        ".rs" { "rust" }
        ".toml" { "toml" }
        ".json" { "json" }
        ".ps1" { "powershell" }
        ".mjs" { "javascript" }
        ".js" { "javascript" }
        ".ts" { "typescript" }
        ".svelte" { "svelte" }
        ".css" { "css" }
        ".html" { "html" }
        ".svg" { "xml" }
        ".md" { "markdown" }
        ".yaml" { "yaml" }
        ".yml" { "yaml" }
        default { "text" }
    }
}

function Get-IndexFileCount {
    if (-not (Test-Path -LiteralPath $IndexPath)) { return 0 }
    try {
        return @((Get-Content -LiteralPath $IndexPath -Encoding UTF8) | Where-Object { $_ -match '^- `[^`]+` \(' }).Count
    } catch {
        return 0
    }
}

function Publish-ContextSnapshot {
    param([string[]]$AllTracked, [string[]]$ActiveScope, $State, [switch]$Force)
    $included = New-Object System.Collections.Generic.List[string]
    foreach ($rel in $AllTracked) {
        if (Test-MatchesScope -RelPath $rel -ActiveScope $ActiveScope) {
            $included.Add($rel)
        }
    }
    foreach ($entry in $ActiveScope) {
        $full = Join-Path $ProjectRoot ($entry.Replace("/", "\"))
        if ((Test-Path -LiteralPath $full -PathType Leaf) -and -not $included.Contains($entry)) {
            $included.Add($entry)
        }
    }
    $includedArray = $included.ToArray()
    [Array]::Sort($includedArray)

    $body = New-Object System.Text.StringBuilder
    foreach ($rel in $includedArray) {
        $full = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
        if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { continue }
        $raw = [System.IO.File]::ReadAllText($full, [System.Text.Encoding]::UTF8)
        [void]$body.AppendLine("## ``$rel``")
        [void]$body.AppendLine("")
        [void]$body.AppendLine("``````$(Get-LangTag -RelPath $rel)")
        [void]$body.AppendLine($raw.TrimEnd("`r", "`n"))
        [void]$body.AppendLine("``````")
        [void]$body.AppendLine("")
    }
    $snapshotSha = Get-StringSha256 -Text $body.ToString()
    Write-BridgeRules
    if (-not $Force -and $snapshotSha -eq $State.lastSnapshotSha256 -and (Test-Path -LiteralPath $SnapshotPath)) {
        return @{ Changed = $false; Sha = $snapshotSha; Count = $includedArray.Count }
    }

    $modeTitle = if ($ActiveScope.Count -gt 0) { "Scoped" } else { "Rust Desktop" }
    $scopeDescription = if ($ActiveScope.Count -gt 0) {
        "Target (.bridge-scope.txt / -Scope): " + ($ActiveScope -join ", ")
    } else {
        "Full $DesktopRel/ and $UiRel/ plus bridge scripts"
    }
    $header = @(
        "# Codebase Snapshot - Track Content ($modeTitle)",
        "- Generated: $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))",
        "- Snapshot SHA-256: ``$snapshotSha``",
        "- Files included: $($includedArray.Count)",
        "- Active scope: $scopeDescription",
        ""
    ) -join "`n"
    Write-DriveFileAtomic -Path $SnapshotPath -Content ($header + "`n" + $body.ToString()) | Out-Null

    $index = New-Object System.Text.StringBuilder
    [void]$index.AppendLine("# Codebase Index - Track Content Desktop")
    [void]$index.AppendLine("- Total tracked source/config/test files: $($AllTracked.Count)")
    [void]$index.AppendLine("- Snapshot files included: $($includedArray.Count)")
    [void]$index.AppendLine("- Active scope: $scopeDescription")
    [void]$index.AppendLine("- Read-only bridge scripts: scripts/bridge-watch.ps1")
    [void]$index.AppendLine("")
    foreach ($rel in $AllTracked) {
        $full = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
        $length = if (Test-Path -LiteralPath $full -PathType Leaf) { (Get-Item -LiteralPath $full).Length } else { 0 }
        [void]$index.AppendLine("- ``$rel`` ($length B)")
    }
    Write-DriveFileAtomic -Path $IndexPath -Content $index.ToString() | Out-Null

    $State.lastSnapshotSha256 = $snapshotSha
    Save-LegacyBridgeState -State $State
    return @{ Changed = $true; Sha = $snapshotSha; Count = $includedArray.Count }
}

function Write-BridgeRules {
    $rules = @'
# Bridge Rules - Track Content Desktop

## Read-only cloud context
- `codebase-index.md` and `codebase-snapshot.md` expose the repository context.
- `scripts/bridge-watch.ps1` and `scripts/setup-bridge.ps1` are read-only in `scope-request.txt`.
- Never add `scripts/` to the automatic bundle write scope.

## Cloud-to-local requests
- `05_context/scope-request.txt`: update `.bridge-scope.txt`.
- `05_context/query-request.txt`: read-only commands only.
- `05_context/perf-request.txt`: bounded performance capture.

## Runtime files
- `05_context/repo-pulse.json`: compact repository/process/storage pulse.
- `04_reports/live/`: bounded fixed-name logs and build history.
- `04_reports/ephemeral/`: bounded one-shot artifacts, 3 files maximum.
- Bundle purge: keep 3 successful bundles and up to 2 recent failed bundles.

## Bundle contract
- Archive paths must remain inside the approved Desktop paths.
- Desktop sources live under `backend/desktop/`, the UI under `frontend/desktop-ui/`.
- The former `native/` folder is retired: never create, restore or reference it.
  Any bundle path under `native/` is rejected.
- `release-manifest.json` may define `summary`, `baseSnapshotSha256`, and `delete`.
- Cargo.toml is denied unless `-AllowCargoToml` is explicitly used.
- UI sources (`frontend/desktop-ui/`) are checked and built when touched without a committed dist/index.html.

## Validation
- Cargo uses one clippy pass (`--bins --tests -- -D warnings`) and cargo check only on clippy failure.
- Docs-only bundles skip pnpm and Cargo.
- `"skipBuild": true` in the manifest skips pnpm and Cargo (mode `code-only`, no validation).
'@
    Write-DriveFileAtomic -Path $RulesPath -Content $rules | Out-Null
}

function ConvertTo-ProcessArgument {
    param([string]$Value)
    if ($Value -notmatch '[\s"]') { return $Value }
    return '"' + ($Value.Replace('"', '\"')) + '"'
}

function Invoke-ProcessCapture {
    param(
        [string]$FileName,
        [string[]]$ArgumentList,
        [int]$TimeoutSeconds,
        [string]$WorkingDirectory = $ProjectRoot
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FileName
    $psi.Arguments = ($ArgumentList | ForEach-Object { ConvertTo-ProcessArgument -Value $_ }) -join " "
    $psi.WorkingDirectory = $WorkingDirectory
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $psi
    try {
        [void]$process.Start()
        $stdoutTask = $process.StandardOutput.ReadToEndAsync()
        $stderrTask = $process.StandardError.ReadToEndAsync()
        if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
            try { $process.Kill() } catch {}
            return @{ ExitCode = 124; Output = "[TIMEOUT after $TimeoutSeconds s]" }
        }
        $process.WaitForExit()
        $stdout = $stdoutTask.GetAwaiter().GetResult()
        $stderr = $stderrTask.GetAwaiter().GetResult()
        return @{ ExitCode = $process.ExitCode; Output = ($stdout + "`n" + $stderr).Trim() }
    } finally {
        $process.Dispose()
    }
}

function Get-Jobs {
    $logical = [Environment]::ProcessorCount
    if ($Jobs -gt 0) { return [Math]::Max(1, $Jobs) }
    $jobs = 0
    if ($env:TRACK_RESOURCE_CPU_THREADS -and [int]::TryParse($env:TRACK_RESOURCE_CPU_THREADS, [ref]$jobs) -and $jobs -gt 0) {
        return [Math]::Max(1, $jobs)
    }
    return [Math]::Max(1, [int][Math]::Floor($logical / 2))
}

function Invoke-RepomixSync {
    if (-not $WithRepomix) { return }
    $result = Invoke-ProcessCapture -FileName "pnpm.cmd" -ArgumentList @("exec", "repomix", "--config", "repomix.config.json") -TimeoutSeconds 600
    if ($result.ExitCode -ne 0) {
        Add-InternalError -Message "Repomix failed with exit $($result.ExitCode): $($result.Output)"
    }
}

function Get-ProcessName {
    param($Process)
    if ($null -ne $Process.PSObject.Properties["Name"]) { return [string]$Process.Name }
    if ($null -ne $Process.PSObject.Properties["ProcessName"]) { return [string]$Process.ProcessName }
    return ""
}

function Get-DesktopProcessSnapshot {
    $processes = @()
    try {
        $processes = @(Get-CimInstance -ClassName Win32_Process -ErrorAction Stop)
    } catch {
        try {
            $processes = @(Get-Process -ErrorAction Stop)
        } catch {
            $processes = @()
        }
    }
    $desktop = @($processes | Where-Object { (Get-ProcessName -Process $_) -match '(?i)^track-content-desktop(?:\.exe)?$' })
    $descendantIds = @{}
    foreach ($process in $desktop) {
        if ($null -ne $process.PSObject.Properties["ProcessId"]) {
            $descendantIds[[int]$process.ProcessId] = $true
        } elseif ($null -ne $process.PSObject.Properties["Id"]) {
            $descendantIds[[int]$process.Id] = $true
        }
    }
    do {
        $addedDescendant = $false
        foreach ($process in $processes) {
            $processIdProperty = $process.PSObject.Properties["ProcessId"]
            $parentIdProperty = $process.PSObject.Properties["ParentProcessId"]
            if ($null -eq $processIdProperty -or $null -eq $parentIdProperty) { continue }
            $processId = [int]$processIdProperty.Value
            $parentId = [int]$parentIdProperty.Value
            if ($descendantIds.ContainsKey($parentId) -and -not $descendantIds.ContainsKey($processId)) {
                $descendantIds[$processId] = $true
                $addedDescendant = $true
            }
        }
    } while ($addedDescendant)
    $desktopTree = @($processes | Where-Object {
            $idProperty = $_.PSObject.Properties["ProcessId"]
            if ($null -eq $idProperty) { $idProperty = $_.PSObject.Properties["Id"] }
            $null -ne $idProperty -and $descendantIds.ContainsKey([int]$idProperty.Value)
        })
    return @{
        Desktop = @($desktop)
        Webview = @($desktopTree | Where-Object { (Get-ProcessName -Process $_) -match '(?i)^msedgewebview2(?:\.exe)?$' })
        Cef = @($desktopTree | Where-Object { (Get-ProcessName -Process $_) -match '(?i)^track-content-browser(?:\.exe)?$' })
        Node = @($desktopTree | Where-Object { (Get-ProcessName -Process $_) -match '(?i)^node(?:\.exe)?$' })
    }
}

function Get-AppRunning {
    $snapshot = Get-DesktopProcessSnapshot
    return $snapshot.Desktop.Count -gt 0
}

function Get-GitValue {
    param([string[]]$Arguments)
    $result = Invoke-ProcessCapture -FileName "git.exe" -ArgumentList $Arguments -TimeoutSeconds 5
    if ($result.ExitCode -ne 0) { return $null }
    return [string]$result.Output
}

function Get-FileKb {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return $null }
    return [Math]::Round((Get-Item -LiteralPath $Path).Length / 1024.0, 1)
}

function Update-RepoPulse {
    $gitBranch = $null
    $gitHead = $null
    $gitSubject = $null
    $dirtyFiles = @()
    $recentCommits = @()
    try {
        $branch = Get-GitValue -Arguments @("rev-parse", "--abbrev-ref", "HEAD")
        $head = Get-GitValue -Arguments @("rev-parse", "--short", "HEAD")
        $subject = Get-GitValue -Arguments @("log", "-1", "--pretty=%s")
        $statusRaw = Get-GitValue -Arguments @("status", "--porcelain")
        $logRaw = Get-GitValue -Arguments @("log", "--oneline", "-n", "10", "--no-decorate")
        if ($null -ne $branch) { $gitBranch = $branch.Trim() }
        if ($null -ne $head) { $gitHead = $head.Trim() }
        if ($null -ne $subject) { $gitSubject = $subject.Trim() }
        if ($null -ne $statusRaw) {
            $dirtyFiles = @($statusRaw -split "`r?`n" | Where-Object { $_ -ne "" })
        }
        if ($null -ne $logRaw) {
            $recentCommits = @($logRaw -split "`r?`n" | Where-Object { $_ -ne "" })
        }
    } catch {
        Add-InternalError -Message "Git pulse unavailable: $($_.Exception.Message)"
    }
    $dirtyCount = $dirtyFiles.Count
    if ($dirtyFiles.Count -gt 40) {
        $dirtyFiles = @($dirtyFiles[0..39]) + "..."
    }

    $distIndex = Join-Path $UiV2Root "dist\index.html"
    $uiMtime = if (Test-Path -LiteralPath $distIndex -PathType Leaf) {
        (Get-Item -LiteralPath $distIndex).LastWriteTimeUtc.ToString("yyyy-MM-ddTHH:mm:ssZ")
    } else { $null }
    $desktopData = if ($env:TRACK_CONTENT_DESKTOP_DATA_DIR) {
        $env:TRACK_CONTENT_DESKTOP_DATA_DIR
    } elseif ($env:USERPROFILE) {
        Join-Path $env:USERPROFILE ".track-content\TrackContent\Desktop"
    } else {
        Join-Path $env:LOCALAPPDATA "TrackContent\Desktop"
    }
    $sqliteCandidates = @(
        (Join-Path $desktopData "track-content.db"),
        (Join-Path $env:LOCALAPPDATA "TrackContent\Desktop\track-content.db")
    )
    $sqlitePath = $sqliteCandidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
    $snapshot = Get-DesktopProcessSnapshot
    $bundleFiles = @(Get-ChildItem -LiteralPath $BundlesDir -Filter "*.zip" -File -ErrorAction SilentlyContinue)
    $backupDirs = @(Get-ChildItem -LiteralPath $BackupRoot -Directory -ErrorAction SilentlyContinue)
    $ephemeralFiles = @(Get-ChildItem -LiteralPath $EphemeralDir -File -ErrorAction SilentlyContinue)
    $payload = [ordered]@{
        schemaVersion = 3
        updatedAt = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssK")
        git = [ordered]@{
            branch = $gitBranch
            headShort = $gitHead
            headSubject = $gitSubject
            dirtyCount = $dirtyCount
            dirtyFiles = @($dirtyFiles)
            recentCommits = @($recentCommits)
        }
        artifacts = [ordered]@{
            uiDistIndexKb = Get-FileKb -Path $distIndex
            uiDistMtimeUtc = $uiMtime
            debugExeKb = Get-FileKb -Path (Join-Path $DesktopRoot "target\debug\track-content-desktop.exe")
            releaseExeKb = Get-FileKb -Path (Join-Path $DesktopRoot "target\release\track-content-desktop.exe")
            sqliteDbKb = if ($null -ne $sqlitePath) { Get-FileKb -Path $sqlitePath } else { $null }
        }
        processes = [ordered]@{
            watcherPid = $PID
            desktopRunning = $snapshot.Desktop.Count -gt 0
            desktopPids = @($snapshot.Desktop | ForEach-Object {
                    if ($null -ne $_.PSObject.Properties["ProcessId"]) { [int]$_.ProcessId }
                    elseif ($null -ne $_.PSObject.Properties["Id"]) { [int]$_.Id } else { 0 }
                })
            webviewCount = $snapshot.Webview.Count
            cefBrowserCount = $snapshot.Cef.Count
        }
        storage = [ordered]@{
            bundlesCount = $bundleFiles.Count
            bundlesTotalKb = [Math]::Round(($bundleFiles | Measure-Object Length -Sum).Sum / 1024.0, 1)
            localBackupsCount = $backupDirs.Count
            ephemeralCount = $ephemeralFiles.Count
        }
    }
    $json = ($payload | ConvertTo-Json -Depth 8) + "`n"
    $changed = Write-DriveFileAtomic -Path $PulsePath -Content $json
    $script:LastPulseSha = Get-StringSha256 -Text $json
    $script:LastPulseAt = Get-Date
    return $changed
}

function Write-BridgeStatus {
    param(
        [string]$RunState,
        [string]$Stage,
        [string[]]$ActiveScope,
        [string]$SnapshotSha,
        [string]$LastBundle,
        [string]$LastStatus,
        [int]$FilesIncluded,
        [double]$ElapsedSec,
        [string[]]$TailLines = @()
    )
    $gitHead = Get-GitValue -Arguments @("rev-parse", "--short", "HEAD")
    if ($null -eq $gitHead) { $gitHead = $null } else { $gitHead = $gitHead.Trim() }
    $payload = [ordered]@{
        watcherVersion = $script:WatcherVersion
        state = $RunState
        stage = $Stage
        elapsedSec = [Math]::Round($ElapsedSec, 1)
        heartbeatAt = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssK")
        fastPathReady = $true
        gitHead = $gitHead
        appRunning = Get-AppRunning
        tailLines = @($TailLines)
        updatedAt = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssK")
        pid = $PID
        mode = if ($ActiveScope.Count -gt 0) { "Scoped" } else { "Full" }
        filesIncluded = $FilesIncluded
        activeScope = @($ActiveScope)
        snapshotSha256 = $SnapshotSha
        lastBundle = $LastBundle
        lastStatus = $LastStatus
    }
    $json = ($payload | ConvertTo-Json -Depth 5) + "`n"
    Write-DriveFileAtomic -Path $StatusPath -Content $json | Out-Null
}

function Get-TailLines {
    param([string]$Path, [int]$Count = 8)
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { return @() }
    try {
        return @((Get-Content -LiteralPath $Path -Tail $Count -Encoding UTF8) | Where-Object { $_ -ne "" })
    } catch {
        return @()
    }
}

function Test-ExcludedLogPath {
    param([string]$Path)
    foreach ($segment in ($Path -split '[\\/]')) {
        if ($ExcludedLogDirNames -contains $segment) { return $true }
    }
    return $false
}

function Test-TextLogFile {
    param([string]$Path)
    $stream = [System.IO.File]::Open($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
    try {
        $buffer = New-Object byte[] 512
        $read = $stream.Read($buffer, 0, $buffer.Length)
        for ($i = 0; $i -lt $read; $i++) {
            if ($buffer[$i] -eq 0) { return $false }
        }
        return $true
    } finally {
        $stream.Dispose()
    }
}

function Test-UsefulErrorLine {
    param([string]$Line)
    if ($Line -match '(?i)"level"\s*:\s*"INFO"|\berror\s*=\s*NONE\b') { return $false }
    return $Line -match 'ERROR|WARN|PANIC|FATAL|Exception|panicked|cargo|pnpm'
}

function Normalize-LogMessage {
    param([string]$Message)
    $normalized = $Message.Trim()
    $normalized = [regex]::Replace($normalized, '\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?\b', '<timestamp>')
    $normalized = [regex]::Replace($normalized, '\b\d{2}:\d{2}:\d{2}(?:[.,]\d+)?\b', '<time>')
    $normalized = [regex]::Replace($normalized, '(?i)\b(?:pid|process(?:id)?)\s*[:=]\s*\d+\b', 'pid=<pid>')
    $normalized = [regex]::Replace($normalized, '(?i)\[\s*pid\s+\d+\s*\]', '[pid=<pid>]')
    return [regex]::Replace($normalized, '\s+', ' ').Trim()
}

function Start-LogSourceScan {
    if ($null -ne $script:LogScanJob -or (Get-Date) -lt $script:NextLogScanAt) { return }
    $roots = New-Object System.Collections.Generic.List[string]
    $workRoot = Join-Path $ProjectRoot "work"
    if (Test-Path -LiteralPath $workRoot) { $roots.Add($workRoot) }
    $desktopData = if ($env:TRACK_CONTENT_DESKTOP_DATA_DIR) {
        $env:TRACK_CONTENT_DESKTOP_DATA_DIR
    } elseif ($env:USERPROFILE) {
        Join-Path $env:USERPROFILE ".track-content\TrackContent\Desktop"
    } else {
        Join-Path $env:LOCALAPPDATA "TrackContent\Desktop"
    }
    if (Test-Path -LiteralPath $desktopData) { $roots.Add($desktopData) }
    $scanConfig = [pscustomobject]@{
        Roots = [string[]]$roots.ToArray()
        ExcludedNames = [string[]]$ExcludedLogDirNames
    }
    $script:LogScanJob = Start-Job -ArgumentList (,$scanConfig) -ScriptBlock {
        param($Config)
        $ScanRoots = @($Config.Roots)
        $ExcludedNames = @($Config.ExcludedNames)
        function Test-UsefulErrorLine {
            param([string]$Line)
            if ($Line -match '(?i)"level"\s*:\s*"INFO"|\berror\s*=\s*NONE\b') { return $false }
            return $Line -match 'ERROR|WARN|PANIC|FATAL|Exception|panicked|cargo|pnpm'
        }
        function Normalize-LogMessage {
            param([string]$Message)
            $normalized = $Message.Trim()
            $normalized = [regex]::Replace($normalized, '\b\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}:\d{2}(?:[.,]\d+)?(?:Z|[+-]\d{2}:?\d{2})?\b', '<timestamp>')
            $normalized = [regex]::Replace($normalized, '\b\d{2}:\d{2}:\d{2}(?:[.,]\d+)?\b', '<time>')
            $normalized = [regex]::Replace($normalized, '(?i)\b(?:pid|process(?:id)?)\s*[:=]\s*\d+\b', 'pid=<pid>')
            $normalized = [regex]::Replace($normalized, '(?i)\[\s*pid\s+\d+\s*\]', '[pid=<pid>]')
            return [regex]::Replace($normalized, '\s+', ' ').Trim()
        }
        $cutoff = [DateTime]::UtcNow.AddHours(-24)
        $entries = New-Object System.Collections.Generic.List[object]
        $paths = New-Object System.Collections.Generic.List[string]
        $candidates = New-Object System.Collections.Generic.List[object]
        foreach ($root in $ScanRoots) {
            $stack = New-Object System.Collections.Generic.Stack[string]
            $stack.Push($root)
            while ($stack.Count -gt 0) {
                $current = $stack.Pop()
                foreach ($directory in @(Get-ChildItem -LiteralPath $current -Directory -ErrorAction SilentlyContinue)) {
                    if ($ExcludedNames -contains $directory.Name) { continue }
                    $stack.Push($directory.FullName)
                }
                foreach ($file in @(Get-ChildItem -LiteralPath $current -File -ErrorAction SilentlyContinue)) {
                    $extension = [System.IO.Path]::GetExtension($file.Name).ToLowerInvariant()
                    if ($extension -notin @(".log", ".jsonl")) { continue }
                    if ($file.LastWriteTimeUtc -lt $cutoff -or $file.Length -gt 10MB) { continue }
                    $stream = $null
                    $hasNullByte = $false
                    try {
                        $stream = [System.IO.File]::Open($file.FullName, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, ([System.IO.FileShare]::ReadWrite -bor [System.IO.FileShare]::Delete))
                        $buffer = New-Object byte[] 512
                        $read = $stream.Read($buffer, 0, $buffer.Length)
                        for ($i = 0; $i -lt $read; $i++) {
                            if ($buffer[$i] -eq 0) { $hasNullByte = $true; break }
                        }
                    } catch {
                        $message = "ERROR: Unable to inspect log $($file.Name): $($_.Exception.Message)"
                        $entries.Add([pscustomobject]@{ Message = $message; NormalizedMessage = (Normalize-LogMessage -Message $message); At = [DateTime]::UtcNow })
                        continue
                    } finally {
                        if ($null -ne $stream) { $stream.Dispose() }
                    }
                    if (-not $hasNullByte) { $candidates.Add($file) }
                }
            }
        }
        foreach ($file in @($candidates | Sort-Object LastWriteTimeUtc -Descending)) {
            $paths.Add($file.FullName)
            try {
                foreach ($line in @(Get-Content -LiteralPath $file.FullName -Tail 500 -Encoding UTF8)) {
                    if (Test-UsefulErrorLine -Line $line) {
                        $message = $line.Trim()
                        $entries.Add([pscustomobject]@{ Message = $message; NormalizedMessage = (Normalize-LogMessage -Message $message); At = $file.LastWriteTimeUtc })
                    }
                }
            } catch {
                $message = "ERROR: Unable to read log $($file.Name): $($_.Exception.Message)"
                $entries.Add([pscustomobject]@{ Message = $message; NormalizedMessage = (Normalize-LogMessage -Message $message); At = [DateTime]::UtcNow })
            }
        }
        [pscustomobject]@{ Entries = @($entries.ToArray()); Paths = @($paths | Select-Object -First 5) }
    }
    $script:NextLogScanAt = (Get-Date).AddSeconds(60)
}

function Update-LiveLogs {
    $now = Get-Date
    if ($null -ne $script:LogScanJob -and $script:LogScanJob.State -in @("Completed", "Failed", "Stopped")) {
        if ($script:LogScanJob.State -eq "Completed") {
            $scan = @(Receive-Job -Job $script:LogScanJob -ErrorAction SilentlyContinue)
            if ($scan.Count -gt 0) {
                $script:LogSourceErrors = @($scan[-1].Entries)
                $script:ApplicationLogPaths = @($scan[-1].Paths)
                $script:ErrorsDirty = $true
            }
        } else {
            Add-InternalError -Message "Background log scan ended in state $($script:LogScanJob.State)."
        }
        Remove-Job -Job $script:LogScanJob -Force -ErrorAction SilentlyContinue
        $script:LogScanJob = $null
    }
    if (-not $PruneNow) { Start-LogSourceScan }
    if ($script:ErrorsDirty -or ($now - $script:LastErrorsAt).TotalSeconds -ge 60) {
        $errorEntries = New-Object System.Collections.Generic.List[object]
        foreach ($message in @($script:InternalErrors)) {
            $errorEntries.Add([pscustomobject]@{ Message = $message; NormalizedMessage = (Normalize-LogMessage -Message $message); At = $now })
        }
        foreach ($entry in @($script:LogSourceErrors)) {
            if (Test-UsefulErrorLine -Line ([string]$entry.Message)) { $errorEntries.Add($entry) }
        }
        if ($script:State.lastStatus -and $script:State.lastStatus -ne "SUCCES" -and (Test-Path -LiteralPath $ReportPath)) {
            foreach ($line in @(Get-Content -LiteralPath $ReportPath -Tail 500 -Encoding UTF8)) {
                if (Test-UsefulErrorLine -Line $line) {
                    $message = $line.Trim()
                    $errorEntries.Add([pscustomobject]@{ Message = $message; NormalizedMessage = (Normalize-LogMessage -Message $message); At = $now })
                }
            }
        }
        $grouped = @($errorEntries | Group-Object NormalizedMessage | Sort-Object @{ Expression = { ($_.Group | Measure-Object At -Maximum).Maximum }; Ascending = $false } |
            Select-Object -First 150)
        $builder = New-Object System.Text.StringBuilder
        [void]$builder.AppendLine("# Latest Errors")
        [void]$builder.AppendLine("")
        foreach ($group in $grouped) {
            $latestEntry = $group.Group | Sort-Object At -Descending | Select-Object -First 1
            [void]$builder.AppendLine("- $($latestEntry.At.ToString('o')) x$($group.Count) $($latestEntry.Message)")
        }
        $text = Limit-Utf8Bytes -Text $builder.ToString() -MaxBytes 102400
        Write-DriveFileAtomic -Path $LatestErrorsPath -Content $text | Out-Null
        $script:LastErrorsAt = $now
        $script:ErrorsDirty = $false
    }

    if (($now - $script:LastRuntimeTailAt).TotalSeconds -ge 20) {
        $applicationLines = New-Object System.Collections.Generic.List[string]
        foreach ($source in @($script:ApplicationLogPaths)) {
            if (Test-ExcludedLogPath -Path $source) { continue }
            try {
                if ((Test-Path -LiteralPath $source -PathType Leaf) -and (Test-TextLogFile -Path $source)) {
                    foreach ($line in @(Get-Content -LiteralPath $source -Tail 300 -Encoding UTF8)) { $applicationLines.Add($line) }
                }
            } catch {
                Add-InternalError -Message "Unable to update runtime tail from $source`: $($_.Exception.Message)"
            }
        }
        $watcherLines = @()
        try {
            if ((Test-Path -LiteralPath $WatcherLogPath -PathType Leaf) -and
                -not (Test-ExcludedLogPath -Path $WatcherLogPath) -and
                (Test-TextLogFile -Path $WatcherLogPath)) {
                $watcherLines = @(Get-Content -LiteralPath $WatcherLogPath -Tail 50 -Encoding UTF8)
            }
        } catch {
            Add-InternalError -Message "Unable to update watcher runtime tail: $($_.Exception.Message)"
        }
        $watcherLines = @($watcherLines | Select-Object -Last 50)
        $watcherEncoding = New-Object System.Text.UTF8Encoding($false)
        $maxWatcherLineBytes = 2980
        for ($i = 0; $i -lt $watcherLines.Count; $i++) {
            if ($watcherEncoding.GetByteCount($watcherLines[$i]) -gt $maxWatcherLineBytes) {
                $watcherLines[$i] = Limit-Utf8Bytes -Text $watcherLines[$i] -MaxBytes $maxWatcherLineBytes
            }
        }
        $watcherText = $watcherLines -join "`n"
        $watcherBytes = $watcherEncoding.GetByteCount($watcherText)
        $applicationBudget = [Math]::Max(0, 153600 - $watcherBytes - 1)
        $applicationText = Limit-Utf8Bytes -Text (@($applicationLines | Select-Object -Last 250) -join "`n") -MaxBytes $applicationBudget
        $tailText = if ([string]::IsNullOrEmpty($applicationText)) { $watcherText } else { "$applicationText`n$watcherText" }
        $tail = Limit-Utf8Bytes -Text $tailText -MaxBytes 153600
        $sha = Get-StringSha256 -Text $tail
        if ($sha -ne $script:LastRuntimeTailSha) {
            Write-DriveFileAtomic -Path $RuntimeTailPath -Content ($tail + "`n") | Out-Null
            $script:LastRuntimeTailSha = $sha
        }
        $script:LastRuntimeTailAt = $now
    }
}

function Invoke-EphemeralMaintenance {
    $now = Get-Date
    $files = @(Get-ChildItem -LiteralPath $EphemeralDir -File -ErrorAction SilentlyContinue)
    foreach ($file in $files) {
        if (($now.ToUniversalTime() - $file.LastWriteTimeUtc).TotalHours -gt 48) {
            Remove-Item -LiteralPath $file.FullName -Force
            continue
        }
        if ($file.Length -gt 5MB) {
            $target = Join-Path $RejectedEphemeralRoot $file.Name
            Move-Item -LiteralPath $file.FullName -Destination $target -Force
            Add-InternalError -Message "Rejected oversized ephemeral file: $($file.Name)"
        }
    }
    $remaining = @(Get-ChildItem -LiteralPath $EphemeralDir -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc)
    if ($remaining.Count -gt 3) {
        foreach ($file in @($remaining | Select-Object -First ($remaining.Count - 3))) {
            Remove-Item -LiteralPath $file.FullName -Force
        }
    }
}

function Invoke-BundlePruning {
    param($State)
    $zips = @(Get-ChildItem -LiteralPath $BundlesDir -Filter "*.zip" -File -ErrorAction SilentlyContinue |
            Sort-Object LastWriteTimeUtc -Descending)
    $success = New-Object System.Collections.Generic.List[object]
    $failed = New-Object System.Collections.Generic.List[object]
    $deleteNames = New-Object System.Collections.Generic.List[string]
    foreach ($zip in $zips) {
        $sha = Get-FileSha256Safe -Path $zip.FullName
        $entry = Get-ProcessedEntry -State $State -FileName $zip.Name -Sha256 $sha
        if ($null -ne $entry -and $entry.status -eq "SUCCES") {
            $success.Add($zip)
        } elseif ($null -ne $entry -and @("ERREURS DETECTEES", "CONFLIT DETECTE") -contains $entry.status) {
            $failed.Add($zip)
        }
    }
    $latestSuccessZip = $success | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
    $latestSuccessTime = if ($null -ne $latestSuccessZip) { $latestSuccessZip.LastWriteTimeUtc } else { $null }
    if ($null -eq $latestSuccessTime -and $State.lastStatus -eq "SUCCES" -and $State.lastBundle) {
        $latestSuccessFileInfo = $zips | Where-Object { $_.Name -eq $State.lastBundle } | Select-Object -First 1
        if ($null -ne $latestSuccessFileInfo) { $latestSuccessTime = $latestSuccessFileInfo.LastWriteTimeUtc }
    }
    foreach ($zip in @($success | Select-Object -Skip $KeepBundles)) {
        $deleteNames.Add($zip.Name)
    }
    foreach ($zip in $failed) {
        if ($null -ne $latestSuccessTime -and $zip.LastWriteTimeUtc -lt $latestSuccessTime) {
            $deleteNames.Add($zip.Name)
        }
    }
    $postSuccessFailed = @($failed | Where-Object { $null -eq $latestSuccessTime -or $_.LastWriteTimeUtc -ge $latestSuccessTime } |
            Sort-Object LastWriteTimeUtc -Descending | Select-Object -Skip $KeepFailedBundles)
    foreach ($zip in $postSuccessFailed) {
        $deleteNames.Add($zip.Name)
    }
    if ($null -ne $latestSuccessTime) {
        $historical = @($zips | Where-Object {
                $_.LastWriteTimeUtc -lt $latestSuccessTime -and
                $_.Name -ne $State.lastBundle -and
                $null -eq (Get-ProcessedEntry -State $State -FileName $_.Name -Sha256 (Get-FileSha256Safe -Path $_.FullName))
            })
        $keepHistorical = @($zips | Select-Object -First $KeepBundles | ForEach-Object { $_.Name })
        foreach ($zip in $historical) {
            if ($keepHistorical -notcontains $zip.Name) { $deleteNames.Add($zip.Name) }
        }
    }

    $purged = 0
    foreach ($name in @($deleteNames | Sort-Object -Unique)) {
        $zip = $zips | Where-Object { $_.Name -eq $name } | Select-Object -First 1
        if ($null -eq $zip) { continue }
        if ($zip.Name -eq $State.lastBundle) { continue }
        try {
            Remove-Item -LiteralPath $zip.FullName -Force
            $purged++
        } catch {
            Add-InternalError -Message "Unable to prune $($zip.Name): $($_.Exception.Message)"
        }
    }
    $backupDirs = @(Get-ChildItem -LiteralPath $BackupRoot -Directory -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc -Descending)
    $maxBackups = $KeepBundles + $KeepFailedBundles
    $backupPurged = 0
    foreach ($directory in @($backupDirs | Select-Object -Skip $maxBackups)) {
        try {
            Remove-Item -LiteralPath $directory.FullName -Recurse -Force
            $backupPurged++
        } catch {
            Add-InternalError -Message "Unable to prune backup $($directory.Name): $($_.Exception.Message)"
        }
    }
    Update-MaintenanceReport -Purged $purged -BackupsPurged $backupPurged
    if ($purged -gt 0 -or $backupPurged -gt 0) {
        Write-BridgeLog -Level PURGE -Message "Purge: $purged bundle(s), $backupPurged backup(s)."
    }
    return @{ Bundles = $purged; Backups = $backupPurged }
}

function Update-MaintenanceReport {
    param([int]$Purged, [int]$BackupsPurged)
    $existing = ""
    if (Test-Path -LiteralPath $ReportPath) {
        $existing = Get-Content -LiteralPath $ReportPath -Raw -Encoding UTF8
    }
    $line = "- **Maintenance :** $Purged bundle(s) purges (keep $KeepBundles), $BackupsPurged backup(s) purges"
    if ($existing -match '(?m)^- \*\*Maintenance :\*\*.*$') {
        $existing = [regex]::Replace($existing, '(?m)^- \*\*Maintenance :\*\*.*$', $line)
    } elseif ($existing -ne "") {
        $existing = $existing.TrimEnd() + "`n" + $line + "`n"
    } else {
        $existing = "# Bridge Report - Track Content Desktop`n`n" + $line + "`n"
    }
    Write-DriveFileAtomic -Path $ReportPath -Content $existing | Out-Null
}

function Add-BuildHistory {
    param(
        [string]$Bundle,
        [string]$Sha,
        [string]$Status,
        [double]$DurationSec,
        [string]$Mode,
        [int]$FilesApplied,
        [string]$Summary
    )
    $entries = @()
    if (Test-Path -LiteralPath $BuildHistoryPath) {
        $entries = @(Get-Content -LiteralPath $BuildHistoryPath -Encoding UTF8 | Where-Object { $_ -ne "" })
    }
    $payload = [ordered]@{
        at = (Get-Date).ToString("o")
        bundle = $Bundle
        sha256 = $Sha.Substring(0, [Math]::Min(12, $Sha.Length))
        status = $Status
        durationSec = [Math]::Round($DurationSec, 1)
        mode = $Mode
        filesApplied = $FilesApplied
        summary = if ($Summary.Length -gt 300) { $Summary.Substring(0, 300) } else { $Summary }
    }
    $entries += ($payload | ConvertTo-Json -Compress)
    $entries = @($entries | Select-Object -Last 25)
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    $text = ($entries -join "`n") + "`n"
    while ($entries.Count -gt 1 -and $utf8.GetByteCount($text) -gt 15360) {
        $entries = @($entries | Select-Object -Skip 1)
        $text = ($entries -join "`n") + "`n"
    }
    $text = Limit-Utf8Bytes -Text $text -MaxBytes 15360
    Write-DriveFileAtomic -Path $BuildHistoryPath -Content $text | Out-Null
}

function Test-DocsOnlyBundle {
    param([string[]]$Paths)
    if ($Paths.Count -eq 0) { return $false }
    foreach ($path in $Paths) {
        $normalized = Normalize-RelPath -Rel $path
        if (-not $normalized.StartsWith("$DesktopRel/docs/", [System.StringComparison]::OrdinalIgnoreCase) -or
            [System.IO.Path]::GetExtension($normalized).ToLowerInvariant() -ne ".md") {
            return $false
        }
    }
    return $true
}

function Start-AsyncCommand {
    param([string]$Stage, [string[]]$Arguments)
    $logPath = Join-Path $LocalStateRoot "current-build-$Stage.log"
    $command = $Arguments -join " "
    $quotedCommand = $Arguments | ForEach-Object {
        if ($_ -match '[\s"]') { '"' + $_.Replace('"', '\"') + '"' } else { $_ }
    }
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "cmd.exe"
    $psi.Arguments = '/d /s /c "' + ($quotedCommand -join " ") + ' > "' + $logPath + '" 2>&1"'
    $psi.WorkingDirectory = $ProjectRoot
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $psi
    [void]$process.Start()
    $script:CurrentStage = $Stage
    $script:CurrentStageStartedAt = [DateTime]::UtcNow
    Write-BridgeLog -Level BUILD -Message "Etape build demarree: $Stage."
    return @{ Process = $process; LogPath = $logPath; Command = $command; Stage = $Stage }
}

function Start-BuildStep {
    param([string]$Step)
    $jobs = Get-Jobs
    switch ($Step) {
        "pnpm_check" {
            return Start-AsyncCommand -Stage "pnpm_check" -Arguments @("pnpm.cmd", "--dir", $UiV2Root, "check")
        }
        "pnpm_build" {
            return Start-AsyncCommand -Stage "pnpm_build" -Arguments @("pnpm.cmd", "--dir", $UiV2Root, "build")
        }
        "cargo_clippy" {
            return Start-AsyncCommand -Stage "cargo_clippy" -Arguments @(
                "cargo.exe", "clippy", "--manifest-path", $CargoManifest,
                "--bins", "--tests", "--jobs", [string]$jobs, "--", "-D", "warnings"
            )
        }
        "cargo_check" {
            return Start-AsyncCommand -Stage "cargo_check" -Arguments @(
                "cargo.exe", "check", "--manifest-path", $CargoManifest,
                "--bins", "--tests", "--jobs", [string]$jobs
            )
        }
        "cargo_test" {
            return Start-AsyncCommand -Stage "cargo_test" -Arguments @(
                "cargo.exe", "test", "--manifest-path", $CargoManifest,
                "--bins", "--tests", "--jobs", [string]$jobs, "--", "--test-threads=1"
            )
        }
        default { throw "Unknown build step: $Step" }
    }
}

function Get-NextBuildStep {
    param([string]$CompletedStep, [int]$ExitCode, [bool]$ClippyFailed = $false)
    if ($CompletedStep -eq "pnpm_check" -and $ExitCode -eq 0) { return "pnpm_build" }
    if ($CompletedStep -eq "pnpm_build" -and $ExitCode -eq 0) { return "cargo_clippy" }
    if ($CompletedStep -eq "cargo_clippy" -and $ExitCode -eq 0) { return "cargo_test" }
    if ($CompletedStep -eq "cargo_clippy") { return "cargo_check" }
    if ($CompletedStep -eq "cargo_check" -and $ExitCode -eq 0 -and -not $ClippyFailed) { return "cargo_test" }
    return ""
}

function Start-BundleBuild {
    param($Context)
    $steps = New-Object System.Collections.Generic.List[string]
    if ($Context.UiTouched) {
        $steps.Add("pnpm_check")
        $steps.Add("pnpm_build")
    }
    $steps.Add("cargo_clippy")
    $Context.Steps = @($steps)
    $Context.StepIndex = 0
    $Context.StepResults = @{}
    $Context.CurrentStep = $Context.Steps[0]
    $Context.Async = Start-BuildStep -Step $Context.CurrentStep
    $Context.BuildStartedAt = [DateTime]::UtcNow
    $script:BuildStartedAt = $Context.BuildStartedAt
    $script:CurrentStage = $Context.CurrentStep
    $script:CurrentStageStartedAt = [DateTime]::UtcNow
}

function Write-BundleReport {
    param($Context, [string]$Status)
    $duration = ((Get-Date).ToUniversalTime() - $Context.BuildStartedAt).TotalSeconds
    $docsOnly = $Context.Mode -eq "docs-only"
    $noBuild = $docsOnly -or $Context.Mode -eq "code-only"
    $skipLabel = if ($docsOnly) { "SKIP (docs-only bundle)" } else { "SKIP (skipBuild manifest)" }
    $pnpmCheck = if ($noBuild) { $skipLabel } elseif ($Context.StepResults.ContainsKey("pnpm_check")) { $Context.StepResults["pnpm_check"] } else { "SKIP (not required)" }
    $pnpmBuild = if ($noBuild) { $skipLabel } elseif ($Context.StepResults.ContainsKey("pnpm_build")) { $Context.StepResults["pnpm_build"] } else { "SKIP (not required)" }
    $cargoClippy = if ($noBuild) { $skipLabel } elseif ($Context.StepResults.ContainsKey("cargo_clippy")) { $Context.StepResults["cargo_clippy"] } else { "SKIP (not run)" }
    if ($noBuild) {
        $cargoCheck = $skipLabel
        $cargoTest = $skipLabel
    } elseif ($Context.StepResults.ContainsKey("cargo_check")) {
        $cargoCheck = $Context.StepResults["cargo_check"]
        $cargoTest = if ($Context.StepResults.ContainsKey("cargo_test")) { $Context.StepResults["cargo_test"] } else { "SKIP (not run)" }
    } elseif ($Context.StepResults.ContainsKey("cargo_clippy") -and $Context.StepResults["cargo_clippy"] -eq "OK") {
        $cargoCheck = "OK (proven by clippy)"
        $cargoTest = if ($Context.StepResults.ContainsKey("cargo_test")) { $Context.StepResults["cargo_test"] } else { "SKIP (not run)" }
    } else {
        $cargoCheck = "SKIP (not run)"
        $cargoTest = if ($Context.StepResults.ContainsKey("cargo_test")) { $Context.StepResults["cargo_test"] } elseif ($Context.StepResults.ContainsKey("cargo_clippy") -and $Context.StepResults["cargo_clippy"] -match "^ERROR") { "SKIP (clippy failed)" } else { "SKIP (not run)" }
    }
    $builder = New-Object System.Text.StringBuilder
    [void]$builder.AppendLine("# Bridge Report - Track Content Desktop")
    [void]$builder.AppendLine("")
    [void]$builder.AppendLine("- **Date :** $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))")
    [void]$builder.AppendLine("- **Bundle :** ``$($Context.ZipName)`` (sha256: ``$($Context.Sha.Substring(0, [Math]::Min(12, $Context.Sha.Length)))``)")
    [void]$builder.AppendLine("- **Statut global :** **$Status**")
    [void]$builder.AppendLine("- **Duration :** $([Math]::Round($duration, 1)) s")
    [void]$builder.AppendLine("- **Mode :** $($Context.Mode)")
    [void]$builder.AppendLine("- **pnpm check :** $pnpmCheck")
    [void]$builder.AppendLine("- **pnpm build :** $pnpmBuild")
    [void]$builder.AppendLine("- **cargo clippy :** $cargoClippy")
    [void]$builder.AppendLine("- **cargo check :** $cargoCheck")
    [void]$builder.AppendLine("- **cargo test :** $cargoTest")
    [void]$builder.AppendLine("- **Backup local :** ``$($Context.BackupDir)``")
    [void]$builder.AppendLine("- **Resume :** $($Context.Summary)")
    [void]$builder.AppendLine("")
    [void]$builder.AppendLine("## Fichiers appliques ($($Context.AppliedFiles.Count))")
    foreach ($file in $Context.AppliedFiles) {
        [void]$builder.AppendLine("- ``$file``")
    }
    if ($Context.SkippedFiles.Count -gt 0) {
        [void]$builder.AppendLine("")
        [void]$builder.AppendLine("## Fichiers ignores hors perimetre ($($Context.SkippedFiles.Count))")
        foreach ($file in $Context.SkippedFiles) {
            [void]$builder.AppendLine("- ``$file``")
        }
    }
    foreach ($result in @($Context.StepResults.GetEnumerator() | Where-Object { $_.Value -match 'ERROR|FAIL|TIMEOUT' })) {
        $logPath = Join-Path $LocalStateRoot "current-build-$($result.Key).log"
        [void]$builder.AppendLine("")
        [void]$builder.AppendLine("## Sortie $($result.Key)")
        [void]$builder.AppendLine('```text')
        if (Test-Path -LiteralPath $logPath) {
            [void]$builder.AppendLine(((Get-Content -LiteralPath $logPath -Tail 120 -Encoding UTF8) -join "`n"))
        }
        [void]$builder.AppendLine('```')
    }
    Write-DriveFileAtomic -Path $ReportPath -Content $builder.ToString() | Out-Null
    Add-BuildHistory -Bundle $Context.ZipName -Sha $Context.Sha -Status $Status -DurationSec $duration -Mode $Context.Mode -FilesApplied $Context.AppliedFiles.Count -Summary $Context.Summary
}

function Complete-Bundle {
    param($Context, [string]$Status)
    $script:CurrentStage = "finalizing"
    $script:CurrentStageStartedAt = [DateTime]::UtcNow
    Write-BridgeStatus -RunState "building" -Stage "finalizing" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $Context.ZipName -LastStatus $state.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0 -TailLines (Get-TailLines -Path (Join-Path $LocalStateRoot "current-build-$($Context.CurrentStep).log"))
    Write-BundleReport -Context $Context -Status $Status
    Set-ProcessedEntry -State $state -FileName $Context.ZipName -Sha256 $Context.Sha -Status $Status
    $verdictLevel = if ($Status -eq "SUCCES") { "OK" } else { "ERROR" }
    $verdictSeconds = [Math]::Round(((Get-Date).ToUniversalTime() - $Context.BuildStartedAt).TotalSeconds, 1)
    Write-BridgeLog -Level $verdictLevel -Message "Verdict $Status pour $($Context.ZipName) ($($Context.AppliedFiles.Count) fichier(s), mode $($Context.Mode), $verdictSeconds s)."
    $state.lastBundle = $Context.ZipName
    $state.lastStatus = $Status
    Save-LegacyBridgeState -State $state
    Invoke-BundlePruning -State $state | Out-Null
    Update-RepoPulse | Out-Null
    $script:BuildContext = $null
    $script:CurrentStage = "idle"
    Write-BridgeStatus -RunState "idle" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0
}

function Process-BuildStep {
    if ($null -eq $script:BuildContext) { return }
    $context = $script:BuildContext
    if ($null -eq $context.Async) { return }
    $process = $context.Async.Process
    if (-not $process.HasExited) {
        $elapsed = ((Get-Date).ToUniversalTime() - $script:CurrentStageStartedAt).TotalSeconds
        if (((Get-Date).ToUniversalTime() - $script:LastStatusAt).TotalSeconds -ge 15) {
            $tail = Get-TailLines -Path $context.Async.LogPath
            Write-BridgeStatus -RunState "building" -Stage $script:CurrentStage -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec $elapsed -TailLines $tail
            $script:LastStatusAt = [DateTime]::UtcNow
        }
        return
    }
    $exitCode = $process.ExitCode
    $context.StepResults[$context.CurrentStep] = if ($exitCode -eq 0) { "OK" } else { "ERROR (code $exitCode)" }
    $process.Dispose()
    $stepSeconds = [int][Math]::Round(((Get-Date).ToUniversalTime() - $script:CurrentStageStartedAt).TotalSeconds)
    if ($exitCode -eq 0) {
        Write-BridgeLog -Level OK -Message "Etape build $($context.CurrentStep) OK en ${stepSeconds} s."
    } else {
        Write-BridgeLog -Level ERROR -Message "Etape build $($context.CurrentStep) en echec: exit $exitCode apres ${stepSeconds} s."
    }
    $clippyFailed = $context.StepResults.ContainsKey("cargo_clippy") -and ($context.StepResults["cargo_clippy"] -match "^ERROR")
    $next = Get-NextBuildStep -CompletedStep $context.CurrentStep -ExitCode $exitCode -ClippyFailed $clippyFailed
    if ($next -ne "") {
        $context.CurrentStep = $next
        $context.Async = Start-BuildStep -Step $next
        $tail = Get-TailLines -Path $context.Async.LogPath
        Write-BridgeStatus -RunState "building" -Stage $script:CurrentStage -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0 -TailLines $tail
        return
    }
    $hasErrors = @($context.StepResults.Values | Where-Object { $_ -match "^ERROR" }).Count -gt 0
    $status = if ($exitCode -eq 0 -and $context.CurrentStep -eq "cargo_test" -and -not $hasErrors) { "SUCCES" } else { "ERREURS DETECTEES" }
    Complete-Bundle -Context $context -Status $status
}

function Process-IncomingBundle {
    param([System.IO.FileInfo]$ZipFile, $State)
    $sha = Get-FileSha256Safe -Path $ZipFile.FullName
    if ($sha -eq "") { return }
    $existing = Get-ProcessedEntry -State $State -FileName $ZipFile.Name -Sha256 $sha
    if ($null -ne $existing) { return }
    Write-BridgeLog -Level EVENT -Message "Bundle .zip detecte: $($ZipFile.Name) (sha256 $($sha.Substring(0, [Math]::Min(12, $sha.Length))))."

    $summary = "(sans resume)"
    $baseSha = ""
    $skipBuild = $false
    $deleteList = @()
    $applied = New-Object System.Collections.Generic.List[string]
    $skipped = New-Object System.Collections.Generic.List[string]
    $bundleContainsDistIndex = $false
    Write-BridgeStatus -RunState "building" -Stage "extracting" -ActiveScope $activeScope -SnapshotSha $State.lastSnapshotSha256 -LastBundle $ZipFile.Name -LastStatus $State.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0
    try {
        $archive = [System.IO.Compression.ZipFile]::OpenRead($ZipFile.FullName)
    } catch {
        Add-InternalError -Message "ZIP invalid or locked: $($ZipFile.Name)"
        return
    }
    try {
        $manifestEntry = $archive.Entries | Where-Object { (Normalize-RelPath -Rel $_.FullName) -eq "release-manifest.json" } | Select-Object -First 1
        if ($null -ne $manifestEntry) {
            $reader = New-Object System.IO.StreamReader($manifestEntry.Open(), [System.Text.Encoding]::UTF8)
            try { $manifestRaw = $reader.ReadToEnd() } finally { $reader.Dispose() }
            $manifest = $manifestRaw | ConvertFrom-Json
            $properties = @(Get-ObjectPropertyNames -Object $manifest)
            if ($properties -contains "summary" -and $manifest.summary) { $summary = [string]$manifest.summary }
            if ($properties -contains "baseSnapshotSha256" -and $manifest.baseSnapshotSha256) {
                $baseSha = ([string]$manifest.baseSnapshotSha256).Trim().ToLowerInvariant()
            }
            if ($properties -contains "skipBuild" -and $manifest.skipBuild -is [bool]) {
                $skipBuild = $manifest.skipBuild
            }
            if ($properties -contains "delete" -and $null -ne $manifest.delete) {
                $deleteList = @($manifest.delete | Where-Object { $null -ne $_ })
            }
        }
        if ($baseSha -ne "" -and $State.lastSnapshotSha256 -ne "" -and $baseSha -ne $State.lastSnapshotSha256) {
            $conflict = @"
# Bridge Report - Track Content Desktop

- **Date :** $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))
- **Bundle :** ``$($ZipFile.Name)`` (sha256: ``$($sha.Substring(0, 12))``)
- **Statut global :** **CONFLIT DETECTE**
- **baseSnapshotSha256 attendu :** ``$baseSha``
- **Snapshot local actuel :** ``$($State.lastSnapshotSha256)``
- **Action :** Aucun fichier local n'a ete ecrase.
"@
            Write-DriveFileAtomic -Path $ReportPath -Content $conflict | Out-Null
            Set-ProcessedEntry -State $State -FileName $ZipFile.Name -Sha256 $sha -Status "CONFLIT DETECTE"
            Write-BridgeLog -Level ERROR -Message "Verdict CONFLIT DETECTE pour $($ZipFile.Name): baseSnapshotSha256 different du snapshot local."
            $State.lastBundle = $ZipFile.Name
            $State.lastStatus = "CONFLIT DETECTE"
            Save-LegacyBridgeState -State $State
            Add-BuildHistory -Bundle $ZipFile.Name -Sha $sha -Status "CONFLIT DETECTE" -DurationSec 0 -Mode "full" -FilesApplied 0 -Summary $summary
            Invoke-BundlePruning -State $State | Out-Null
            Update-RepoPulse | Out-Null
            Write-BridgeStatus -RunState "idle" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $State.lastSnapshotSha256 -LastBundle $State.lastBundle -LastStatus $State.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0 -TailLines @()
            return
        }

        $stamp = (Get-Date).ToString("yyyyMMdd_HHmmss")
        $baseName = [System.IO.Path]::GetFileNameWithoutExtension($ZipFile.Name)
        $backupDir = Join-Path $BackupRoot "${stamp}_${baseName}"
        New-Item -ItemType Directory -Path $backupDir -Force | Out-Null
        $allChangedPaths = New-Object System.Collections.Generic.List[string]
        foreach ($entry in $archive.Entries) {
            if ($entry.FullName.EndsWith("/") -or $entry.FullName.EndsWith("\")) { continue }
            $rel = Normalize-RelPath -Rel $entry.FullName
            if ($rel -eq "release-manifest.json") { continue }
            if ($rel -ieq "$UiRel/dist/index.html") {
                $bundleContainsDistIndex = $true
            }
            $allChangedPaths.Add($rel)
            if (-not (Test-AllowedBundlePath -RelPath $rel)) {
                $skipped.Add($rel)
                continue
            }
            $destination = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $backupPath = Join-Path $backupDir ($rel.Replace("/", "\"))
                $backupParent = Split-Path -Parent $backupPath
                if (-not (Test-Path -LiteralPath $backupParent)) {
                    New-Item -ItemType Directory -Path $backupParent -Force | Out-Null
                }
                Copy-Item -LiteralPath $destination -Destination $backupPath -Force
            }
            $destinationParent = Split-Path -Parent $destination
            if (-not (Test-Path -LiteralPath $destinationParent)) {
                New-Item -ItemType Directory -Path $destinationParent -Force | Out-Null
            }
            $inputStream = $entry.Open()
            try {
                $output = [System.IO.File]::Create($destination)
                try { $inputStream.CopyTo($output) } finally { $output.Dispose() }
            } finally {
                $inputStream.Dispose()
            }
            $applied.Add($rel)
        }
        foreach ($deleteItem in $deleteList) {
            $rel = Normalize-RelPath -Rel ([string]$deleteItem)
            $allChangedPaths.Add($rel)
            if (-not (Test-AllowedBundlePath -RelPath $rel)) { continue }
            $destination = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $backupPath = Join-Path $backupDir ($rel.Replace("/", "\"))
                $backupParent = Split-Path -Parent $backupPath
                if (-not (Test-Path -LiteralPath $backupParent)) {
                    New-Item -ItemType Directory -Path $backupParent -Force | Out-Null
                }
                Copy-Item -LiteralPath $destination -Destination $backupPath -Force
                Remove-Item -LiteralPath $destination -Force
                $applied.Add($rel)
            }
        }
    } finally {
        $archive.Dispose()
    }

    $docsOnly = Test-DocsOnlyBundle -Paths $allChangedPaths.ToArray()
    $uiTouched = $false
    foreach ($path in $allChangedPaths) {
        if ($path.StartsWith("$UiRel/src/", [System.StringComparison]::OrdinalIgnoreCase)) {
            $uiTouched = $true
        }
    }
    if ($uiTouched -and $bundleContainsDistIndex) {
        $uiTouched = $false
    }
    $context = [pscustomobject]@{
        ZipName = $ZipFile.Name
        Sha = $sha
        Summary = $summary
        BackupDir = $backupDir
        AppliedFiles = @($applied)
        SkippedFiles = @($skipped)
        UiTouched = $uiTouched
        Mode = if ($docsOnly) { "docs-only" } elseif ($skipBuild) { "code-only" } else { "full" }
        BuildStartedAt = [DateTime]::UtcNow
        StepResults = @{}
        Steps = @()
        StepIndex = 0
        Async = $null
        CurrentStep = ""
    }
    if ($docsOnly -or $skipBuild) {
        Complete-Bundle -Context $context -Status "SUCCES"
        return
    }
    $script:BuildContext = $context
    Start-BundleBuild -Context $context
    $script:BuildStartedAt = $context.BuildStartedAt
    Write-BridgeStatus -RunState "building" -Stage $context.CurrentStep -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0 -TailLines @()
}

function Split-CommandLine {
    param([string]$Line)
    $tokens = New-Object System.Collections.Generic.List[string]
    $builder = New-Object System.Text.StringBuilder
    $quote = [char]0
    $escaped = $false
    for ($index = 0; $index -lt $Line.Length; $index++) {
        $char = $Line[$index]
        if ($escaped) {
            [void]$builder.Append($char)
            $escaped = $false
            continue
        }
        if ($char -eq '\' -and $quote -eq '"') {
            $escaped = $true
            continue
        }
        if ($char -eq '"' -or $char -eq "'") {
            if ($quote -eq [char]0) { $quote = $char; continue }
            if ($quote -eq $char) { $quote = [char]0; continue }
        }
        if ([char]::IsWhiteSpace($char) -and $quote -eq [char]0) {
            if ($builder.Length -gt 0) {
                $tokens.Add($builder.ToString())
                $builder.Clear() | Out-Null
            }
            continue
        }
        [void]$builder.Append($char)
    }
    if ($quote -ne [char]0) { throw "Unclosed quote." }
    if ($builder.Length -gt 0) { $tokens.Add($builder.ToString()) }
    return @($tokens)
}

function Test-RepoRelativePath {
    param([string]$RelPath)
    if ([string]::IsNullOrWhiteSpace($RelPath) -or $RelPath.Contains("..") -or [System.IO.Path]::IsPathRooted($RelPath)) {
        return $false
    }
    $full = [System.IO.Path]::GetFullPath((Join-Path $ProjectRoot ($RelPath.Replace("/", "\"))))
    $root = [System.IO.Path]::GetFullPath($ProjectRoot).TrimEnd("\") + "\"
    return $full.StartsWith($root, [System.StringComparison]::OrdinalIgnoreCase)
}

function Test-TextFilePath {
    param([string]$Path)
    return [System.IO.Path]::GetExtension($Path).ToLowerInvariant() -in @(
        ".rs", ".toml", ".json", ".md", ".ps1", ".mjs", ".js", ".ts",
        ".yaml", ".yml", ".txt", ".sql", ".css", ".html", ".svelte", ".svg", ".log", ".jsonl"
    )
}

function Invoke-QueryRequest {
    if (-not (Test-Path -LiteralPath $QueryRequestPath)) { return $false }
    $started = [DateTime]::UtcNow
    $lines = @()
    try {
        $lines = @(Get-Content -LiteralPath $QueryRequestPath -Encoding UTF8)
    } catch {
        Add-InternalError -Message "Unable to read query-request.txt: $($_.Exception.Message)"
    }
    $requestList = New-Object System.Collections.Generic.List[string]
    foreach ($line in $lines) {
        $valueProperty = $line.PSObject.Properties["value"]
        if ($null -ne $valueProperty) {
            $requestLine = [string]$valueProperty.Value
        } else {
            $requestLine = [string]$line
        }
        if ([string]::IsNullOrWhiteSpace($requestLine) -or $requestLine.Trim().StartsWith("#")) { continue }
        $requestList.Add($requestLine)
        if ($requestList.Count -ge 8) { break }
    }
    $requests = @($requestList.ToArray())
    Write-BridgeLog -Level EVENT -Message "query-request traitee: $($requests.Count) requete(s)."
    $results = New-Object System.Collections.Generic.List[string]
    foreach ($line in $requests) {
        $request = [string]$line
        $result = [ordered]@{ Request = $request; Status = "OK"; Output = ""; DurationMs = 0 }
        $requestStarted = [DateTime]::UtcNow
        try {
            if ($request.Contains(";") -or $request.Contains("|") -or $request.Contains("&") -or
                $request.Contains([char]96) -or $request.Contains('$' + '(') -or $request.Contains(">") -or
                $request.Contains("<") -or $request.Contains([char]0)) {
                throw "Shell metacharacter rejected."
            }
            $tokens = @(Split-CommandLine -Line $request)
            if ($tokens.Count -eq 0) { throw "Empty query." }
            $command = $tokens[0]
            switch ($command) {
                "rg" {
                    if ($tokens.Count -lt 2) { throw "rg requires a pattern." }
                    $pattern = $tokens[1]
                    $path = $ProjectRoot
                    $glob = ""
                    for ($i = 2; $i -lt $tokens.Count; $i++) {
                        if ($tokens[$i] -eq "--path" -and $i + 1 -lt $tokens.Count) {
                            $pathRel = $tokens[$i + 1]
                            if (-not (Test-RepoRelativePath -RelPath $pathRel)) { throw "Path outside repository." }
                            $path = Join-Path $ProjectRoot ($pathRel.Replace("/", "\"))
                            $i++
                        } elseif ($tokens[$i] -eq "--glob" -and $i + 1 -lt $tokens.Count) {
                            $glob = $tokens[$i + 1]
                            $i++
                        } else {
                            throw "Unsupported rg argument."
                        }
                    }
                    $rgArguments = @("--line-number", "--no-heading", "--color", "never", "--max-count", "20")
                    if ($glob -ne "") { $rgArguments += @("--glob", $glob) }
                    $rgArguments += @("--", $pattern, $path)
                    $rg = Get-Command "rg.exe" -ErrorAction SilentlyContinue
                    if ($null -ne $rg) {
                        $captured = Invoke-ProcessCapture -FileName $rg.Source -ArgumentList $rgArguments -TimeoutSeconds 10
                        $result.Output = ($captured.Output -split "`r?`n" | Select-Object -First 80) -join "`n"
                        if ($captured.ExitCode -notin @(0, 1)) { throw "rg failed with exit $($captured.ExitCode)." }
                    } else {
                        $relativePath = if ($path.Equals($ProjectRoot, [System.StringComparison]::OrdinalIgnoreCase)) {
                            ""
                        } else {
                            $path.Substring($ProjectRoot.Length).TrimStart([char[]]@("\", "/"))
                        }
                        $relativeSegments = @($relativePath -split '[\\/]')
                        if (@($relativeSegments | Where-Object { $ExcludedDirNames -contains $_ }).Count -gt 0) {
                            throw "Path is in an excluded directory."
                        }
                        $files = New-Object System.Collections.Generic.List[object]
                        if (Test-Path -LiteralPath $path -PathType Leaf) {
                            $file = Get-Item -LiteralPath $path
                            if (($glob -eq "" -or $file.Name -like $glob) -and (Test-TextFilePath -Path $file.FullName)) {
                                $files.Add($file)
                            }
                        } elseif (Test-Path -LiteralPath $path -PathType Container) {
                            $stack = New-Object System.Collections.Generic.Stack[string]
                            $stack.Push($path)
                            while ($stack.Count -gt 0) {
                                $current = $stack.Pop()
                                foreach ($directory in @(Get-ChildItem -LiteralPath $current -Directory -ErrorAction SilentlyContinue)) {
                                    if ($ExcludedDirNames -contains $directory.Name) { continue }
                                    $stack.Push($directory.FullName)
                                }
                                foreach ($file in @(Get-ChildItem -LiteralPath $current -File -ErrorAction SilentlyContinue)) {
                                    if ((Test-TextFilePath -Path $file.FullName) -and ($glob -eq "" -or $file.Name -like $glob)) {
                                        $files.Add($file)
                                    }
                                }
                            }
                        } else {
                            throw "Path not found."
                        }
                        $hitLines = New-Object System.Collections.Generic.List[string]
                        foreach ($file in $files) {
                            if ($file.Length -gt 5MB) { continue }
                            $lineNo = 0
                            foreach ($line in @(Get-Content -LiteralPath $file.FullName -Encoding UTF8 -ErrorAction SilentlyContinue)) {
                                $lineNo++
                                if ($line -match $pattern) {
                                    $hitLines.Add("$($file.FullName.Substring($ProjectRoot.Length + 1)):${lineNo}:$line")
                                    if ($hitLines.Count -ge 80) { break }
                                }
                            }
                            if ($hitLines.Count -ge 80) { break }
                        }
                        $result.Output = $hitLines -join "`n"
                    }
                }
                "git-status" {
                    if ($tokens.Count -ne 1) { throw "git-status accepts no arguments." }
                    $captured = Invoke-ProcessCapture -FileName "git.exe" -ArgumentList @("status", "--short") -TimeoutSeconds 10
                    if ($captured.ExitCode -ne 0) { throw "git-status failed." }
                    $result.Output = $captured.Output
                }
                "git-log" {
                    $count = 10
                    $path = ""
                    for ($i = 1; $i -lt $tokens.Count; $i++) {
                        if ($tokens[$i] -eq "--n" -and $i + 1 -lt $tokens.Count) {
                            if (-not [int]::TryParse($tokens[$i + 1], [ref]$count) -or $count -lt 1 -or $count -gt 25) {
                                throw "git-log --n must be 1..25."
                            }
                            $i++
                        } elseif ($tokens[$i] -eq "--path" -and $i + 1 -lt $tokens.Count) {
                            $path = $tokens[$i + 1]
                            if (-not (Test-RepoRelativePath -RelPath $path)) { throw "Path outside repository." }
                            $i++
                        } else { throw "Unsupported git-log argument." }
                    }
                    $args = @("log", "--oneline", "--no-decorate", "-n", [string]$count)
                    if ($path -ne "") { $args += @("--", $path) }
                    $captured = Invoke-ProcessCapture -FileName "git.exe" -ArgumentList $args -TimeoutSeconds 10
                    if ($captured.ExitCode -ne 0) { throw "git-log failed." }
                    $result.Output = $captured.Output
                }
                "git-diff" {
                    $stat = $false
                    $path = ""
                    for ($i = 1; $i -lt $tokens.Count; $i++) {
                        if ($tokens[$i] -eq "--stat") { $stat = $true }
                        elseif ($tokens[$i] -eq "--path" -and $i + 1 -lt $tokens.Count) {
                            $path = $tokens[$i + 1]
                            if (-not (Test-RepoRelativePath -RelPath $path)) { throw "Path outside repository." }
                            $i++
                        } else { throw "Unsupported git-diff argument." }
                    }
                    $args = @("diff")
                    if ($stat) { $args += "--stat" }
                    if ($path -ne "") { $args += @("--", $path) }
                    $captured = Invoke-ProcessCapture -FileName "git.exe" -ArgumentList $args -TimeoutSeconds 10
                    if ($captured.ExitCode -ne 0) { throw "git-diff failed." }
                    $result.Output = ($captured.Output -split "`r?`n" | Select-Object -First 200) -join "`n"
                }
                "stat" {
                    if ($tokens.Count -ne 2 -or -not (Test-RepoRelativePath -RelPath $tokens[1])) {
                        throw "stat requires one repository-relative path."
                    }
                    $full = Join-Path $ProjectRoot ($tokens[1].Replace("/", "\"))
                    if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { throw "File not found." }
                    $item = Get-Item -LiteralPath $full
                    if (-not (Test-TextFilePath -Path $full)) { throw "File is not a supported text file." }
                    $lineCount = if ($item.Length -lt 5MB) {
                        @(Get-Content -LiteralPath $full -Encoding UTF8 -ErrorAction Stop).Count
                    } else { "N/A (>5 MB)" }
                    $result.Output = "sizeBytes=$($item.Length)`nmodifiedUtc=$($item.LastWriteTimeUtc.ToString('o'))`nlines=$lineCount"
                }
                "slice" {
                    if ($tokens.Count -ne 4 -or -not (Test-RepoRelativePath -RelPath $tokens[1])) {
                        throw "slice requires path, startLine, endLine."
                    }
                    $start = 0; $end = 0
                    if (-not [int]::TryParse($tokens[2], [ref]$start) -or
                        -not [int]::TryParse($tokens[3], [ref]$end) -or
                        $start -lt 1 -or $end -lt $start -or ($end - $start + 1) -gt 200) {
                        throw "slice range must be 1.. and at most 200 lines."
                    }
                    $full = Join-Path $ProjectRoot ($tokens[1].Replace("/", "\"))
                    if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { throw "File not found." }
                    $item = Get-Item -LiteralPath $full
                    if (-not (Test-TextFilePath -Path $full)) { throw "File is not a supported text file." }
                    if ($item.Length -ge 5MB) { throw "File exceeds 5 MB." }
                    $result.Output = (Get-Content -LiteralPath $full -Encoding UTF8 |
                        Select-Object -Skip ($start - 1) -First ([Math]::Min(200, $end - $start + 1))) -join "`n"
                }
                default { throw "Command is not allowed." }
            }
        } catch {
            $result.Status = "ERROR"
            $result.Output = $_.Exception.Message
        }
        $result.DurationMs = [int][Math]::Round(((Get-Date).ToUniversalTime() - $requestStarted).TotalMilliseconds)
        $results.Add(($result | ConvertTo-Json -Compress))
    }
    $builder = New-Object System.Text.StringBuilder
    [void]$builder.AppendLine("# Query Result")
    [void]$builder.AppendLine("")
    [void]$builder.AppendLine("- Timestamp: $((Get-Date).ToString('o'))")
    [void]$builder.AppendLine("- Total duration: $([int][Math]::Round(((Get-Date).ToUniversalTime() - $started).TotalMilliseconds)) ms")
    [void]$builder.AppendLine("- Requests: $($requests.Count)")
    [void]$builder.AppendLine("")
    foreach ($json in $results) {
        $item = $json | ConvertFrom-Json
        [void]$builder.AppendLine("## ``$($item.Request)``")
        [void]$builder.AppendLine("- Status: **$($item.Status)**")
        [void]$builder.AppendLine("- Duration: $($item.DurationMs) ms")
        [void]$builder.AppendLine("")
        [void]$builder.AppendLine('```text')
        [void]$builder.AppendLine([string]$item.Output)
        [void]$builder.AppendLine('```')
        [void]$builder.AppendLine("")
    }
    $text = $builder.ToString()
    $marker = "`n[TRUNCATED at 60 KB]`n"
    $utf8 = New-Object System.Text.UTF8Encoding($false)
    if ($utf8.GetByteCount($text) -gt 61440) {
        $text = (Limit-Utf8Bytes -Text $text -MaxBytes (61440 - $utf8.GetByteCount($marker))) + $marker
    }
    Write-DriveFileAtomic -Path $QueryResultPath -Content $text | Out-Null
    Remove-Item -LiteralPath $QueryRequestPath -Force
    return $true
}

function Process-CloudScopeRequest {
    if (-not (Test-Path -LiteralPath $ScopeRequestPath)) { return $false }
    Start-Sleep -Milliseconds 300
    try {
        $rawLines = @(Get-Content -LiteralPath $ScopeRequestPath -Encoding UTF8)
    } catch {
        Add-InternalError -Message "Unable to read scope-request.txt: $($_.Exception.Message)"
        return $false
    }
    $clean = New-Object System.Collections.Generic.List[string]
    $reset = $false
    foreach ($line in $rawLines) {
        $trimmed = ([string]$line).Trim()
        if ($trimmed -eq "" -or $trimmed.StartsWith("#")) { continue }
        if ($trimmed -in @("FULL", "RESET", "*")) { $reset = $true; break }
        $norm = Normalize-RelPath -Rel $trimmed
        if (-not $norm.Contains("..") -and -not $norm.Contains(":")) {
            $clean.Add($norm)
        }
    }
    if ($reset) {
        Remove-Item -LiteralPath $ScopeFilePath -Force -ErrorAction SilentlyContinue
        Write-BridgeLog -Level EVENT -Message "scope-request: retour au scope complet."
    } elseif ($clean.Count -gt 0) {
        Write-DriveFileAtomic -Path $ScopeFilePath -Content (($clean -join "`n") + "`n") | Out-Null
        Write-BridgeLog -Level EVENT -Message "scope-request applique: $($clean.Count) entree(s) -> $($clean -join ', ')."
    }
    Remove-Item -LiteralPath $ScopeRequestPath -Force -ErrorAction SilentlyContinue
    return $true
}

function Start-PerfCapture {
    if (-not (Test-Path -LiteralPath $CapturePerfPath -PathType Leaf)) {
        Add-InternalError -Message "Capture-PerfBaseline.ps1 is missing."
        return
    }
    $raw = ""
    if (Test-Path -LiteralPath $PerfRequestPath) {
        $raw = Get-Content -LiteralPath $PerfRequestPath -Raw -Encoding UTF8
    }
    $samples = 3
    $inspect = $false
    foreach ($match in [regex]::Matches([string]$raw, '(?i)(samples|inspect)\s*=\s*([^\s]+)')) {
        if ($match.Groups[1].Value -eq "samples") {
            [void][int]::TryParse($match.Groups[2].Value, [ref]$samples)
        } elseif ($match.Groups[2].Value -match '(?i)^true$') {
            $inspect = $true
        }
    }
    $samples = [Math]::Max(1, [Math]::Min(10, $samples))
    $arguments = @(
        "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", $CapturePerfPath,
        "-Samples", [string]$samples, "-IntervalSeconds", "2", "-OutputPath", $PerfBaselinePath
    )
    if ($inspect) { $arguments += "-IncludeCliInspect" }
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "pwsh.exe"
    $psi.Arguments = ($arguments | ForEach-Object { ConvertTo-ProcessArgument -Value $_ }) -join " "
    $psi.WorkingDirectory = $ProjectRoot
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $process = New-Object System.Diagnostics.Process
    $process.StartInfo = $psi
    [void]$process.Start()
    $script:PerfContext = @{ Process = $process; StartedAt = [DateTime]::UtcNow }
    Write-BridgeLog -Level EVENT -Message "perf-request demarree: $samples echantillon(s), inspect $inspect."
}

function Process-PerfCapture {
    if ($null -eq $script:PerfContext) { return }
    $context = $script:PerfContext
    if (-not $context.Process.HasExited -and ((Get-Date).ToUniversalTime() - $context.StartedAt).TotalSeconds -lt 25) {
        return
    }
    if (-not $context.Process.HasExited) {
        try { $context.Process.Kill() } catch {}
        Add-InternalError -Message "Performance capture timed out after 25 s."
        Write-BridgeLog -Level ERROR -Message "perf-request interrompue apres 25 s."
    } elseif ($context.Process.ExitCode -ne 0) {
        Add-InternalError -Message "Performance capture failed with exit $($context.Process.ExitCode)."
        Write-BridgeLog -Level ERROR -Message "perf-request en echec: exit $($context.Process.ExitCode)."
    } else {
        Write-BridgeLog -Level OK -Message "perf-request terminee: baseline $PerfBaselinePath."
    }
    $context.Process.Dispose()
    $script:PerfContext = $null
    Remove-Item -LiteralPath $PerfRequestPath -Force -ErrorAction SilentlyContinue
}

function Initialize-Bridge {
    $script:IndexCountBefore = Get-IndexFileCount
    $state = Load-BridgeState
    Save-ProcessedBundles -State $state
    $activeScope = Read-ActiveScope
    $allTracked = Get-TrackedFiles
    $pub = Publish-ContextSnapshot -AllTracked $allTracked -ActiveScope $activeScope -State $state
    $script:FilesIncluded = $pub.Count
    $script:LastFingerprint = Get-WorkspaceFingerprint -Files $allTracked -ActiveScope $activeScope
    $script:PendingSince = $null
    $script:ActiveScope = $activeScope
    $script:State = $state
    Update-RepoPulse
    Invoke-EphemeralMaintenance
    $prune = Invoke-BundlePruning -State $state
    Update-LiveLogs
    Write-BridgeStatus -RunState "idle" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $pub.Count -ElapsedSec 0
    $script:InitialPrune = $prune
    $script:InitialPub = $pub
    return @{ State = $state; ActiveScope = $activeScope; Pub = $pub; Prune = $prune }
}

function Write-InitialArtifacts {
    if (-not (Test-Path -LiteralPath $LatestErrorsPath)) {
        Write-DriveFileAtomic -Path $LatestErrorsPath -Content "# Latest Errors`n" | Out-Null
    }
    if (-not (Test-Path -LiteralPath $RuntimeTailPath)) {
        Write-DriveFileAtomic -Path $RuntimeTailPath -Content "" | Out-Null
    }
    if (-not (Test-Path -LiteralPath $BuildHistoryPath)) {
        Write-DriveFileAtomic -Path $BuildHistoryPath -Content "" | Out-Null
    }
}

$script:State = $null
$script:ActiveScope = @()
$script:FilesIncluded = 0
$script:LastFingerprint = ""
$script:PendingSince = $null
$script:InitialPrune = @{ Bundles = 0; Backups = 0 }
$script:InitialPub = $null

Enter-WatcherInstance
Register-EngineEvent -SourceIdentifier PowerShell.Exiting -MessageData @{ Path = $WatcherPidPath; OwnerPid = $PID } -Action {
    $data = $Event.MessageData
    try {
        if (Test-Path -LiteralPath $data.Path -PathType Leaf) {
            $raw = [string](Get-Content -LiteralPath $data.Path -Raw -Encoding UTF8)
            if ($raw.Trim() -eq [string]$data.OwnerPid) {
                Remove-Item -LiteralPath $data.Path -Force -ErrorAction SilentlyContinue
            }
        }
    } catch {}
} | Out-Null
Write-BridgeLog -Level EVENT -Message "Watcher v$($script:WatcherVersion) demarre (pid $PID, bridge $BridgeRoot)."

Write-InitialArtifacts
Initialize-Bridge | Out-Null
$state = $script:State
$activeScope = $script:ActiveScope
$pub = $script:InitialPub
$scopeLabel = if ($activeScope.Count -gt 0) { "scope $($activeScope.Count) entree(s)" } else { "scope complet" }
Write-BridgeLog -Level INFO -Message "Bridge initialise: $($script:FilesIncluded) fichier(s) dans le snapshot, $scopeLabel, bundle courant $($state.lastBundle), statut $($state.lastStatus)."
if ($WithRepomix -and ($pub.Changed -or -not (Test-Path -LiteralPath (Join-Path $ProjectRoot "repomix-output.md")))) {
    Invoke-RepomixSync
}

if ($PruneNow) {
    Write-BridgeLog -Level PURGE -Message "Prune complete: $($script:InitialPrune.Bundles) bundle(s), $($script:InitialPrune.Backups) backup(s)."
    Remove-WatcherPidFile
    exit 0
}

if ($Once) {
    Remove-WatcherPidFile
    exit 0
}

while ($true) {
    Start-Sleep -Milliseconds ([int]($PollSeconds * 1000))
    try {
    $now = Get-Date

    $scopeChanged = Process-CloudScopeRequest
    $currentScope = Read-ActiveScope
    if ($scopeChanged -or (($currentScope -join "|") -ne ($activeScope -join "|"))) {
        $activeScope = $currentScope
        $script:ActiveScope = $activeScope
        Write-BridgeStatus -RunState "syncing" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded 0 -ElapsedSec 0
        $allTracked = Get-TrackedFiles
        $pub = Publish-ContextSnapshot -AllTracked $allTracked -ActiveScope $activeScope -State $state -Force
        $script:FilesIncluded = $pub.Count
        $script:LastFingerprint = Get-WorkspaceFingerprint -Files $allTracked -ActiveScope $activeScope
        $script:PendingSince = $null
        Write-BridgeStatus -RunState "idle" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $pub.Sha -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $pub.Count -ElapsedSec 0
    }

    Invoke-QueryRequest | Out-Null
    if ((Test-Path -LiteralPath $PerfRequestPath) -and $null -eq $script:PerfContext) {
        Start-PerfCapture
    }
    Process-PerfCapture
    Process-BuildStep

    if ($null -eq $script:BuildContext) {
        $zips = @(Get-ChildItem -LiteralPath $BundlesDir -Filter "*.zip" -File -ErrorAction SilentlyContinue |
                Sort-Object LastWriteTimeUtc)
        foreach ($zip in $zips) {
            Process-IncomingBundle -ZipFile $zip -State $state
            if ($null -ne $script:BuildContext) { break }
        }
    }

    $allTracked = Get-TrackedFiles
    $fingerprint = Get-WorkspaceFingerprint -Files $allTracked -ActiveScope $activeScope
    if ($fingerprint -ne $script:LastFingerprint) {
        if ($null -eq $script:PendingSince) {
            $script:PendingSince = $now
        } elseif (($now - $script:PendingSince).TotalSeconds -ge $DebounceSeconds) {
            Write-BridgeStatus -RunState "syncing" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded 0 -ElapsedSec 0
            $pub = Publish-ContextSnapshot -AllTracked $allTracked -ActiveScope $activeScope -State $state
            $script:FilesIncluded = $pub.Count
            if ($WithRepomix -and ($pub.Changed -or -not (Test-Path -LiteralPath (Join-Path $ProjectRoot "repomix-output.md")))) {
                Invoke-RepomixSync
            }
            $script:LastFingerprint = $fingerprint
            $script:PendingSince = $null
            Update-RepoPulse | Out-Null
            Write-BridgeStatus -RunState "idle" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $pub.Sha -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $pub.Count -ElapsedSec 0
        }
    } else {
        $script:PendingSince = $null
    }

    if (($now - $script:LastHeartbeatAt).TotalSeconds -ge 60 -and $null -eq $script:BuildContext) {
        Write-BridgeStatus -RunState "idle" -Stage "idle" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $script:FilesIncluded -ElapsedSec 0
        $script:LastHeartbeatAt = $now
    }
    if (($now - $script:LastPulseAt).TotalSeconds -ge 60) {
        Update-RepoPulse | Out-Null
    }
    if (($now - $script:LastMaintenanceAt).TotalSeconds -ge 300) {
        Invoke-EphemeralMaintenance | Out-Null
        Invoke-BundlePruning -State $state | Out-Null
        $script:LastMaintenanceAt = $now
    }
    Update-LiveLogs | Out-Null
    } catch {
        Write-BridgeLog -Level ERROR -Message "Watcher loop error: $($_.Exception.Message)"
    }
}
