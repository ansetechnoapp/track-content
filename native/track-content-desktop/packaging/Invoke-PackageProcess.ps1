function Invoke-PackageProcess {
    [CmdletBinding()]
    param(
        [Parameter(Mandatory)][string] $FilePath,
        [Parameter(Mandatory)][string[]] $Arguments,
        [Parameter(Mandatory)][string] $WorkingDirectory,
        [Parameter(Mandatory)][string] $StdoutPath,
        [Parameter(Mandatory)][string] $StderrPath,
        [ValidateRange(1, 86400)][int] $TimeoutSeconds = 1800,
        [ValidateRange(1, 600)][int] $HeartbeatSeconds = 30
    )
    # Start-Process -Wait waits for a Windows process tree. Cargo completion must
    # instead be determined by Cargo's own process handle, with a bounded wait.
    $process = Start-Process -FilePath $FilePath -ArgumentList $Arguments -WorkingDirectory $WorkingDirectory `
        -WindowStyle Hidden -PassThru -RedirectStandardOutput $StdoutPath -RedirectStandardError $StderrPath
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $nextHeartbeat = $HeartbeatSeconds
    try {
        $null = $process.Handle
        while (-not $process.WaitForExit(200)) {
            if ($timer.Elapsed.TotalSeconds -ge $TimeoutSeconds) {
                throw "Délai de $TimeoutSeconds s dépassé pour $FilePath (PID $($process.Id)). Journaux : $StdoutPath ; $StderrPath"
            }
            if ($timer.Elapsed.TotalSeconds -ge $nextHeartbeat) {
                Write-Host "Processus $($process.Id) actif depuis $([int]$timer.Elapsed.TotalSeconds) s. Journal : $StderrPath"
                $nextHeartbeat += $HeartbeatSeconds
            }
        }
        return $process.ExitCode
    } finally {
        if (-not $process.HasExited) {
            # Only this invocation's process tree is stopped on timeout/interruption.
            & taskkill.exe /PID $process.Id /T /F 2>&1 | Out-Null
        }
        $process.Dispose()
    }
}
