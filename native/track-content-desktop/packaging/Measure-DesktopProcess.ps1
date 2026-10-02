param(
    [Parameter(Mandatory = $true)][int]$RootProcessId,
    [Parameter(Mandatory = $true)][string]$OutputPath,
    [ValidateRange(1, 60)][int]$IntervalSeconds = 5
)
$ErrorActionPreference = 'Stop'
$outputFile = [IO.Path]::GetFullPath($OutputPath)
if (Test-Path -LiteralPath $outputFile) { throw 'Le rapport existe déjà; aucun écrasement autorisé.' }
$root = Get-CimInstance Win32_Process -Filter "ProcessId = $RootProcessId"
if (-not $root) { throw 'Processus racine absent.' }
$rootCreated = $root.CreationDate.ToUniversalTime().ToString('o')
$known = @{}
$lastCpu = @{}
$samples = [Collections.Generic.List[object]]::new()
$processes = @{}
$observedAt = [DateTime]::UtcNow
$previousAt = $observedAt
$logicalProcessors = [Environment]::ProcessorCount
$totalObservedCpuSeconds = 0.0
while ($true) {
    $all = @(Get-CimInstance Win32_Process)
    $currentRoot = $all | Where-Object { $_.ProcessId -eq $RootProcessId -and $_.CreationDate.ToUniversalTime().ToString('o') -eq $rootCreated } | Select-Object -First 1
    $tree = @{}
    foreach ($process in $all) {
        $key = "$($process.ProcessId):$($process.CreationDate.ToUniversalTime().ToString('o'))"
        if ($known.ContainsKey($key) -or ($currentRoot -and $process.ProcessId -eq $RootProcessId)) { $tree[$process.ProcessId] = $process }
    }
    do {
        $added = $false
        foreach ($process in $all) {
            if (-not $tree.ContainsKey($process.ProcessId) -and $tree.ContainsKey($process.ParentProcessId) -and $process.CreationDate -ge $tree[$process.ParentProcessId].CreationDate) {
                $tree[$process.ProcessId] = $process
                $added = $true
            }
        }
    } while ($added)
    if ($tree.Count -eq 0) { break }
    $sampleAt = [DateTime]::UtcNow
    $elapsedSeconds = ($sampleAt - $previousAt).TotalSeconds
    $workingSetBytes = 0L
    $privateBytes = 0L
    $cpuDelta = 0.0
    foreach ($process in $tree.Values) {
        $created = $process.CreationDate.ToUniversalTime().ToString('o')
        $key = "$($process.ProcessId):$created"
        $known[$key] = $true
        $cpuSeconds = ([double]$process.KernelModeTime + [double]$process.UserModeTime) / 10000000.0
        if ($lastCpu.ContainsKey($key)) { $cpuDelta += [Math]::Max(0, $cpuSeconds - $lastCpu[$key]) }
        elseif ($process.CreationDate.ToUniversalTime() -ge $observedAt) { $cpuDelta += $cpuSeconds }
        $lastCpu[$key] = $cpuSeconds
        $workingSetBytes += [long]$process.WorkingSetSize
        $privateBytes += [long]$process.PrivatePageCount
        $processes[$key] = [ordered]@{ pid = [int]$process.ProcessId; name = $process.Name; createdAt = $created; lastObservedAt = $sampleAt.ToString('o') }
    }
    $totalObservedCpuSeconds += $cpuDelta
    $cpuPercent = if ($samples.Count -gt 0 -and $elapsedSeconds -gt 0) { 100 * $cpuDelta / $elapsedSeconds / $logicalProcessors } else { $null }
    $samples.Add([pscustomobject][ordered]@{ at = $sampleAt.ToString('o'); processes = $tree.Count; workingSetBytes = $workingSetBytes; privateBytes = $privateBytes; cpuPercentOfMachine = $cpuPercent })
    $previousAt = $sampleAt
    Start-Sleep -Seconds $IntervalSeconds
}
$completedAt = [DateTime]::UtcNow
$report = [ordered]@{
    schemaVersion = 1; rootPid = $RootProcessId; rootCreatedAt = $rootCreated
    observedFrom = $observedAt.ToString('o'); observedUntil = $completedAt.ToString('o')
    intervalSeconds = $IntervalSeconds; logicalProcessors = $logicalProcessors
    measurement = 'sampled-process-tree'; measuresWholeRun = $false
    limitations = @('Observation seulement à partir de observedFrom.', 'Processus terminés entre deux échantillons possiblement absents.', 'Somme des working sets: pages partagées possiblement comptées plusieurs fois.', 'Pics échantillonnés, pas maxima matériels garantis.', 'Durée totale inconnue sans horodatages du gestionnaire de scripts.')
    sampledPeakWorkingSetBytes = ($samples | Measure-Object workingSetBytes -Maximum).Maximum
    sampledPeakPrivateBytes = ($samples | Measure-Object privateBytes -Maximum).Maximum
    sampledPeakCpuPercentOfMachine = ($samples | Measure-Object cpuPercentOfMachine -Maximum).Maximum
    observedCpuSeconds = $totalObservedCpuSeconds
    processes = @($processes.Values); samples = @($samples.ToArray())
}
$parent = Split-Path -Parent $outputFile
New-Item -ItemType Directory -Path $parent -Force | Out-Null
$encoded = $report | ConvertTo-Json -Depth 8
$stream = [IO.File]::Open($outputFile, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::Read)
try {
    $bytes = [Text.UTF8Encoding]::new($false).GetBytes($encoded)
    $stream.Write($bytes, 0, $bytes.Length)
} finally { $stream.Dispose() }
Write-Output "Rapport d'échantillonnage enregistré : $outputFile"
