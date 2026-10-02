[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'Invoke-PackageProcess.ps1')
$root = Join-Path ([IO.Path]::GetTempPath()) ('desktop-process-test-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$node = (Get-Command node.exe -ErrorAction Stop).Source
$script = Join-Path $root 'fixture.cjs'
@'
const fs = require('node:fs');
const {spawn} = require('node:child_process');
const mode = process.argv[2];
if (mode === 'timeout') {
  fs.writeFileSync(process.argv[3], String(process.pid));
  setInterval(() => {}, 1000);
} else if (mode === 'descendant') {
  const child = spawn(process.execPath, ['-e', 'setTimeout(() => {}, 30000)'], {stdio:'ignore', windowsHide:true, detached:true});
  fs.writeFileSync(process.argv[3], String(child.pid));
  child.unref();
} else {
  console.log('stdout fixture');
  console.error('stderr fixture');
  process.exit(Number(mode));
}
'@ | Set-Content -LiteralPath $script -Encoding ascii
$parameters = @{
    FilePath = $node; WorkingDirectory = $root
    StdoutPath = (Join-Path $root 'stdout.txt'); StderrPath = (Join-Path $root 'stderr.txt')
}
$code = Invoke-PackageProcess @parameters -Arguments @(('"' + $script + '"'), '7') -TimeoutSeconds 10
if ($code -ne 7) { throw "Exit code lost: $code" }
if ((Get-Content $parameters.StdoutPath -Raw) -notmatch 'stdout fixture' -or
    (Get-Content $parameters.StderrPath -Raw) -notmatch 'stderr fixture') { throw 'Missing captured logs.' }
$pidFile = Join-Path $root 'pid.txt'
$descendantId = $null
try {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $code = Invoke-PackageProcess @parameters -Arguments @(('"' + $script + '"'), 'descendant', ('"' + $pidFile + '"')) -TimeoutSeconds 10
    $descendantId = [int](Get-Content $pidFile -Raw)
    if ($code -ne 0 -or $clock.Elapsed.TotalSeconds -gt 10) { throw 'Parent exit did not release wait.' }
    if (-not (Get-Process -Id $descendantId -ErrorAction SilentlyContinue)) { throw 'Fixture descendant should still be alive.' }
} finally {
    if ($descendantId) { Stop-Process -Id $descendantId -ErrorAction SilentlyContinue }
}
$timedOut = $false
try {
    Invoke-PackageProcess @parameters -Arguments @(('"' + $script + '"'), 'timeout', ('"' + $pidFile + '"')) -TimeoutSeconds 2 | Out-Null
} catch {
    if ($_.Exception.Message -notmatch 'PID') { throw }
    $timedOut = $true
}
if (-not $timedOut) { throw 'Timeout was not enforced.' }
$timedOutId = [int](Get-Content $pidFile -Raw)
if (Get-Process -Id $timedOutId -ErrorAction SilentlyContinue) { throw 'Timed-out process survived.' }
Write-Output "PASS: exit codes, stdout/stderr, independent descendant, timeout cleanup. Logs: $root"
