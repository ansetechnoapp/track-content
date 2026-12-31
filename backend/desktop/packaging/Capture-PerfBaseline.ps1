[CmdletBinding()]
param(
    [int]$Samples = 3,
    [int]$IntervalSeconds = 2,
    [switch]$IncludeCliInspect,
    [string]$OutputPath = ""
)
Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"
$Samples = [Math]::Max(1, [Math]::Min(10, $Samples))
$IntervalSeconds = [Math]::Max(1, [Math]::Min(10, $IntervalSeconds))
$started = [DateTime]::UtcNow
$watch = [Diagnostics.Stopwatch]::StartNew()
$desktopRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$repoRoot = (Resolve-Path (Join-Path $desktopRoot "..\..")).Path
$bridge = @("G:\My Drive\Allproject\_track_content_desktop_bridge", "G:\Mon Drive\Allproject\_track_content_desktop_bridge") |
    Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if ([string]::IsNullOrWhiteSpace($OutputPath)) {
    if ($bridge) { $OutputPath = Join-Path $bridge "04_reports\perf-baseline.json" }
    else { $OutputPath = Join-Path $repoRoot ".bridge-state\perf-baseline.json" }
}
$OutputPath = [IO.Path]::GetFullPath($OutputPath)

function Get-SizeKb {
    param([string]$Path)
    if (Test-Path -LiteralPath $Path -PathType Leaf) { return [Math]::Round((Get-Item -LiteralPath $Path).Length / 1024.0, 2) }
    return $null
}

function Get-JsonProp {
    param($Obj, [string[]]$Names)
    if ($null -eq $Obj) { return $null }
    foreach ($n in $Names) {
        $prop = $Obj.PSObject.Properties.Match($n) | Select-Object -First 1
        if ($null -ne $prop) { return $prop.Value }
    }
    return $null
}

function Get-TopFiles {
    param([string]$Root, [string]$Filter = "*")
    if (-not (Test-Path -LiteralPath $Root -PathType Container)) { return @() }
    return @(Get-ChildItem -LiteralPath $Root -Recurse -File -Filter $Filter -ErrorAction SilentlyContinue |
        Sort-Object Length -Descending | Select-Object -First 12 | ForEach-Object {
            [ordered]@{ path = $_.FullName.Substring($repoRoot.Length + 1).Replace("\", "/"); sizeBytes = [long]$_.Length; sizeKb = [Math]::Round($_.Length / 1024.0, 2) }
        })
}

function Get-Category {
    param([string]$Name)
    $map = @{ "track-content-desktop.exe" = "rustHost"; "msedgewebview2.exe" = "webview2"; "track-content-browser.exe" = "cefBrowser"; "node.exe" = "nodeScripts" }
    if ($map.ContainsKey($Name.ToLowerInvariant())) { return $map[$Name.ToLowerInvariant()] }
    return "other"
}

function Get-ProcessTree {
    $all = @(Get-CimInstance -ClassName Win32_Process -ErrorAction Stop)
    $tree = @{}
    foreach ($process in $all) { if ($process.Name -ieq "track-content-desktop.exe") { $tree[[int]$process.ProcessId] = $process } }
    do {
        $added = $false
        foreach ($process in $all) {
            $childId = [int]$process.ProcessId
            $parentId = [int]$process.ParentProcessId
            if (-not $tree.ContainsKey($childId) -and $tree.ContainsKey($parentId) -and $process.CreationDate -ge $tree[$parentId].CreationDate) {
                $tree[$childId] = $process; $added = $true
            }
        }
    } while ($added)
    return @($tree.Values)
}

$logical = [Environment]::ProcessorCount
$totalRamMb = $null
$availableRamMb = $null
try {
    $os = Get-CimInstance -ClassName Win32_OperatingSystem -ErrorAction Stop
    $totalRamMb = [Math]::Round(([double]$os.TotalVisibleMemorySize * 1KB) / 1MB, 2)
    $availableRamMb = [Math]::Round(([double]$os.FreePhysicalMemory * 1KB) / 1MB, 2)
} catch {
    Write-Error "Unable to read machine memory: $($_.Exception.Message)"
}

$names = @("rustHost", "webview2", "cefBrowser", "nodeScripts", "other", "total")
$samplesByCategory = @{}
foreach ($name in $names) { $samplesByCategory[$name] = New-Object System.Collections.Generic.List[object] }
$lastCpu = @{}
$previousAt = $null
$sampleErrors = New-Object System.Collections.Generic.List[string]
$effectiveInterval = $IntervalSeconds
if ($Samples -gt 1) {
    $effectiveInterval = [Math]::Min($IntervalSeconds, [Math]::Max(1, [int][Math]::Floor(11 / ($Samples - 1))))
}
$deadline = $started.AddSeconds($(if ($IncludeCliInspect) { 9.5 } else { 13.5 }))
$collected = 0
$appRunning = $false
for ($sample = 0; $sample -lt $Samples; $sample++) {
    if ($sample -gt 0) {
        $remaining = ($deadline - [DateTime]::UtcNow).TotalSeconds
        if ($remaining -le 0) { break }
        Start-Sleep -Milliseconds ([int](1000 * [Math]::Min($effectiveInterval, $remaining)))
    }
    try {
        if ([DateTime]::UtcNow -ge $deadline) { break }
        $tree = @(Get-ProcessTree)
        if ($tree.Count -gt 0) { $appRunning = $true }
        $at = [DateTime]::UtcNow
        $elapsed = if ($null -ne $previousAt) { ($at - $previousAt).TotalSeconds } else { 0.0 }
        $current = @{}
        $point = @{}
        foreach ($name in $names) {
            $point[$name] = [ordered]@{ count = 0; working = 0.0; private = 0.0; peak = 0.0; cpu = 0.0 }
        }
        foreach ($process in $tree) {
            $category = Get-Category -Name ([string]$process.Name)
            $key = "$($process.ProcessId):$($process.CreationDate.ToUniversalTime().Ticks)"
            $cpuSeconds = ([double]$process.KernelModeTime + [double]$process.UserModeTime) / 10000000.0
            $delta = if ($lastCpu.ContainsKey($key)) { [Math]::Max(0.0, $cpuSeconds - $lastCpu[$key]) } else { 0.0 }
            $current[$key] = $cpuSeconds
            foreach ($target in @($category, "total")) {
                $point[$target].count++
                $point[$target].working += [double]$process.WorkingSetSize / 1MB
                $point[$target].private += [double]$process.PrivatePageCount / 1MB
                $point[$target].peak = [Math]::Max($point[$target].peak, $point[$target].working)
                $point[$target].cpu += $delta
            }
        }
        foreach ($name in $names) {
            $percent = if ($elapsed -gt 0) { 100.0 * $point[$name].cpu / $elapsed / [Math]::Max(1, $logical) } else { 0.0 }
            $samplesByCategory[$name].Add([pscustomobject]@{
                count = $point[$name].count
                working = $point[$name].working
                private = $point[$name].private
                peak = $point[$name].peak
                cpu = $percent
            })
        }
        $lastCpu = $current
        $previousAt = $at
        $collected++
    } catch {
        $sampleErrors.Add($_.Exception.Message)
        break
    }
}

$processSummary = [ordered]@{}
foreach ($name in $names) {
    $points = @($samplesByCategory[$name].ToArray())
    $last = if ($points.Count -gt 0) { $points[$points.Count - 1] } else { $null }
    $peakWorking = if ($points.Count -gt 0) { ($points | Measure-Object peak -Maximum).Maximum } else { 0.0 }
    $avgWorking = if ($points.Count -gt 0) { ($points | Measure-Object working -Average).Average } else { 0.0 }
    $avgPrivate = if ($points.Count -gt 0) { ($points | Measure-Object private -Average).Average } else { 0.0 }
    $cpuValues = @($points | Select-Object -Skip 1 | ForEach-Object { $_.cpu })
    $avgCpu = if ($cpuValues.Count -gt 0) { ($cpuValues | Measure-Object -Average).Average } else { 0.0 }
    $processSummary[$name] = [ordered]@{
        count = if ($last) { [int]$last.count } else { 0 }
        workingSetMb = [Math]::Round($avgWorking, 2)
        privateMb = [Math]::Round($avgPrivate, 2)
        peakWorkingSetMb = [Math]::Round($peakWorking, 2)
        avgCpuPercent = [Math]::Round($avgCpu, 2)
    }
}

$uiRoot = Join-Path $repoRoot "frontend\desktop-ui"
if (-not (Test-Path -LiteralPath (Join-Path $uiRoot "package.json") -PathType Leaf)) {
    $uiRoot = Join-Path $desktopRoot "resources\ui-v2"
}
$debugExe = Join-Path $desktopRoot "target\debug\track-content-desktop.exe"
$releaseExe = Join-Path $desktopRoot "target\release\track-content-desktop.exe"
$dataRoots = @()
if ($env:TRACK_CONTENT_DESKTOP_DATA_DIR) { $dataRoots += $env:TRACK_CONTENT_DESKTOP_DATA_DIR }
if ($env:USERPROFILE) { $dataRoots += (Join-Path $env:USERPROFILE ".track-content\TrackContent\Desktop") }
if ($env:LOCALAPPDATA) { $dataRoots += (Join-Path $env:LOCALAPPDATA "TrackContent\Desktop") }
$database = $null
foreach ($root in $dataRoots) {
    $candidate = Join-Path $root "track-content.db"
    if (Test-Path -LiteralPath $candidate -PathType Leaf) { $database = $candidate; break }
}

$gate = [ordered]@{ durationSec = $null; cargoClippySec = $null; cargoTestSec = $null; uiBuildSec = $null }
$gatePath = Join-Path $desktopRoot "docs\maintenance-gate-report.md"
if (Test-Path -LiteralPath $gatePath -PathType Leaf) {
    $gateText = Get-Content -LiteralPath $gatePath -Raw -Encoding UTF8
    $patterns = [ordered]@{
        durationSec = '(?im)^\s*-\s*\*\*Duration\s*:\*\*\s*([0-9]+(?:[.,][0-9]+)?)\s*s'
        cargoClippySec = '(?im)^\s*\|\s*4\.\s*Cargo Clippy[^|]*\|\s*\*\*[^*]+\*\*\s*\|\s*([0-9]+(?:[.,][0-9]+)?)s'
        cargoTestSec = '(?im)^\s*\|\s*5\.\s*Cargo Test[^|]*\|\s*\*\*[^*]+\*\*\s*\|\s*([0-9]+(?:[.,][0-9]+)?)s'
        uiBuildSec = '(?im)^\s*\|\s*6\.\s*UI v2[^|]*\|\s*\*\*[^*]+\*\*\s*\|\s*([0-9]+(?:[.,][0-9]+)?)s'
    }
    foreach ($key in $patterns.Keys) {
        $match = [regex]::Match($gateText, $patterns[$key])
        if ($match.Success) {
            $raw = $match.Groups[1].Value
            $gate[$key] = [double]::Parse($raw.Replace(',', '.'), [Globalization.CultureInfo]::InvariantCulture)
        }
    }
}

$inspection = $null
$binary = $null
if (Test-Path -LiteralPath $releaseExe -PathType Leaf) {
    if (-not (Test-Path -LiteralPath $debugExe -PathType Leaf) -or
        (Get-Item -LiteralPath $releaseExe).LastWriteTimeUtc -gt (Get-Item -LiteralPath $debugExe).LastWriteTimeUtc) {
        $binary = $releaseExe
    }
}
if (-not $binary -and (Test-Path -LiteralPath $debugExe -PathType Leaf)) { $binary = $debugExe }
if (-not $binary -and (Test-Path -LiteralPath $releaseExe -PathType Leaf)) { $binary = $releaseExe }
if ($IncludeCliInspect -and $appRunning -and $binary -and [DateTime]::UtcNow.AddSeconds(5) -lt $started.AddSeconds(14.5)) {
    $process = New-Object Diagnostics.Process
    $process.StartInfo.FileName = $binary
    $process.StartInfo.Arguments = "desktop inspect --depth summary"
    $process.StartInfo.WorkingDirectory = $repoRoot
    $process.StartInfo.UseShellExecute = $false
    $process.StartInfo.CreateNoWindow = $true
    $process.StartInfo.RedirectStandardOutput = $true
    $process.StartInfo.RedirectStandardError = $true
    $inspectSw = [Diagnostics.Stopwatch]::StartNew()
    [void]$process.Start()
    $stdoutTask = $process.StandardOutput.ReadToEndAsync()
    $stderrTask = $process.StandardError.ReadToEndAsync()
    if ($process.WaitForExit(5000)) {
        $process.WaitForExit()
        $inspectSw.Stop()
        $binaryProfile = if ($binary -eq $releaseExe) { "release" } else { "debug" }
        if ($process.ExitCode -eq 0) {
            try {
                $jsonOutput = $stdoutTask.GetAwaiter().GetResult() | ConvertFrom-Json
                $resultProp = Get-JsonProp -Obj $jsonOutput -Names @("result")
                $data = if ($null -ne $resultProp) { $resultProp } else { $jsonOutput }
                $activeComp = Get-JsonProp -Obj $data -Names @("active_composition", "activeComposition")
                $nativeAudio = Get-JsonProp -Obj $data -Names @("native_audio", "nativeAudio")
                $clipCountVal = Get-JsonProp -Obj $data -Names @("clipCount", "clip_count")
                if ($null -eq $clipCountVal) { $clipCountVal = Get-JsonProp -Obj $activeComp -Names @("clip_count", "clipCount") }
                $trackCountVal = Get-JsonProp -Obj $data -Names @("trackCount", "track_count")
                if ($null -eq $trackCountVal) { $trackCountVal = Get-JsonProp -Obj $activeComp -Names @("track_count", "trackCount") }
                $nativeAudioAvail = Get-JsonProp -Obj $data -Names @("nativeAudioAvailable", "native_audio_available")
                if ($null -eq $nativeAudioAvail) { $nativeAudioAvail = Get-JsonProp -Obj $nativeAudio -Names @("available") }
                $inspection = [ordered]@{
                    binaryProfile = $binaryProfile
                    elapsedMs = [Math]::Round($inspectSw.Elapsed.TotalMilliseconds, 1)
                    activeScreen = Get-JsonProp -Obj $data -Names @("active_screen", "activeScreen")
                    activeStudioView = Get-JsonProp -Obj $data -Names @("active_studio_view", "activeStudioView")
                    clipCount = $clipCountVal
                    trackCount = $trackCountVal
                    nativeAudioAvailable = $nativeAudioAvail
                }
            } catch { $inspection = [ordered]@{ binaryProfile = $binaryProfile; elapsedMs = [Math]::Round($inspectSw.Elapsed.TotalMilliseconds, 1); error = "CLI inspect output was not valid JSON." } }
        } else { $inspection = [ordered]@{ binaryProfile = $binaryProfile; elapsedMs = [Math]::Round($inspectSw.Elapsed.TotalMilliseconds, 1); error = "CLI inspect exited with code $($process.ExitCode)." } }
    } else {
        try { $process.Kill() } catch {}
        $inspection = [ordered]@{ error = "CLI inspect timed out after 5 seconds." }
    }
    $process.Dispose()
} elseif ($IncludeCliInspect -and $appRunning -and $binary) {
    $inspection = [ordered]@{ error = "CLI inspect skipped to preserve the 15 second capture limit." }
}

$uiDistRoot = Join-Path $uiRoot "dist"
$uiDistAssetsRoot = Join-Path $uiDistRoot "assets"
$uiDistFiles = @(Get-ChildItem -LiteralPath $uiDistRoot -Recurse -File -ErrorAction SilentlyContinue)
$uiDistAssetFiles = @(Get-ChildItem -LiteralPath $uiDistAssetsRoot -Recurse -File -ErrorAction SilentlyContinue)
$uiDistJsFiles = @($uiDistAssetFiles | Where-Object { $_.Extension -ieq ".js" })
$uiDistEntryJs = $uiDistJsFiles | Where-Object { $_.Name -like "index-*.js" } | Select-Object -First 1
if (-not $uiDistEntryJs -and (Test-Path -LiteralPath (Join-Path $uiDistRoot "index.html") -PathType Leaf)) {
    $indexHtml = Get-Content -LiteralPath (Join-Path $uiDistRoot "index.html") -Raw
    $entryRef = [regex]::Match($indexHtml, '(?i)<script[^>]+src=["''](?:\./)?([^"'']+\.js)["'']')
    if ($entryRef.Success) {
        $entryPath = Join-Path $uiDistRoot $entryRef.Groups[1].Value.Replace("/", [IO.Path]::DirectorySeparatorChar)
        if (Test-Path -LiteralPath $entryPath -PathType Leaf) { $uiDistEntryJs = Get-Item -LiteralPath $entryPath }
    }
}
$uiDistTotalBytes = [long](($uiDistFiles | Measure-Object -Property Length -Sum).Sum)
$uiDistLargestJs = $uiDistJsFiles | Sort-Object Length -Descending | Select-Object -First 1

$payload = [ordered]@{
    schemaVersion = 1
    capturedAt = [DateTime]::Now.ToString("yyyy-MM-ddTHH:mm:ssK")
    durationSec = [Math]::Round($watch.Elapsed.TotalSeconds, 2)
    machine = [ordered]@{ logicalProcessors = $logical; totalRamMb = $totalRamMb; availableRamMb = $availableRamMb }
    appRunning = $appRunning
    sampleCount = $collected
    intervalSeconds = $effectiveInterval
    processes = $processSummary
    sampleErrors = @($sampleErrors.ToArray())
    artifacts = [ordered]@{
        uiDistIndexKb = Get-SizeKb -Path (Join-Path $uiRoot "dist\index.html")
        uiDistEntryJsKb = if ($uiDistEntryJs) { [Math]::Round($uiDistEntryJs.Length / 1024.0, 2) } else { 0 }
        uiDistLargestChunkKb = if ($uiDistLargestJs) { [Math]::Round($uiDistLargestJs.Length / 1024.0, 2) } else { 0 }
        uiDistTotalKb = [Math]::Round($uiDistTotalBytes / 1024.0, 2)
        uiDistChunkCount = $uiDistAssetFiles.Count
        uiDistAssetCount = $uiDistAssetFiles.Count
        uiSourceTop12 = Get-TopFiles -Root (Join-Path $uiRoot "src")
        rustSourceTop12 = Get-TopFiles -Root (Join-Path $desktopRoot "src") -Filter "*.rs"
        debugExeKb = Get-SizeKb -Path $debugExe
        releaseExeKb = Get-SizeKb -Path $releaseExe
        sqliteDbKb = if ($database) { Get-SizeKb -Path $database } else { $null }
    }
    qualityGate = $gate
    cliInspect = $inspection
}
$payload.durationSec = [Math]::Round($watch.Elapsed.TotalSeconds, 2)
$text = ($payload | ConvertTo-Json -Depth 9) + "`n"
$parent = Split-Path -Parent $OutputPath
if (-not (Test-Path -LiteralPath $parent -PathType Container)) {
    New-Item -ItemType Directory -Path $parent -Force | Out-Null
}
$bytes = [Text.UTF8Encoding]::new($false).GetBytes($text)
$stream = [IO.File]::Open($OutputPath, [IO.FileMode]::Create, [IO.FileAccess]::Write, [IO.FileShare]::Read)
try { $stream.Write($bytes, 0, $bytes.Length); $stream.Flush() } finally { $stream.Dispose() }
Write-Output "Performance baseline saved: $OutputPath"
