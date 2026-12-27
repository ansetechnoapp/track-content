[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string] $PackageRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$package = (Resolve-Path -LiteralPath $PackageRoot).Path
$node = Join-Path $package 'runtime/node.exe'
$desktopRel = if ($PSScriptRoot -match '[\\/]backend[\\/]desktop[\\/]packaging$') { 'backend/desktop' } else { 'native/track-content-desktop' }
$launcher = Join-Path $package "$desktopRel/track-content-desktop.exe"
$test = Join-Path $PSScriptRoot 'test-project-dossier-create.test.mjs'
foreach ($required in @($node, $launcher, $test)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) { throw "Fichier du smoke test absent : $required" }
}

$tempRoot = Join-Path ([IO.Path]::GetTempPath()) ('track-content-project-create-e2e-' + [guid]::NewGuid().ToString('N'))
$localAppDataRoot = Join-Path $tempRoot 'LocalAppData'
$roamingRoot = Join-Path $tempRoot 'Roaming'
$dataRoot = Join-Path $localAppDataRoot 'TrackContent/Desktop'
$names = @('LOCALAPPDATA', 'APPDATA', 'TRACK_CONTENT_DESKTOP_DATA_DIR', 'TRACK_CONTENT_TEST_PACKAGE_ROOT', 'TRACK_CONTENT_DESKTOP_EXECUTABLE', 'TRACK_CONTENT_RESOURCE_LEASE', 'TRACK_RESOURCE_SCHEDULER_DIR')
$oldEnvironment = @{}
foreach ($name in $names) { $oldEnvironment[$name] = [Environment]::GetEnvironmentVariable($name, 'Process') }

try {
    New-Item -ItemType Directory -Path $localAppDataRoot,$roamingRoot,$dataRoot -Force | Out-Null
    $env:LOCALAPPDATA = $localAppDataRoot
    $env:APPDATA = $roamingRoot
    $env:TRACK_CONTENT_DESKTOP_DATA_DIR = $dataRoot
    $env:TRACK_CONTENT_TEST_PACKAGE_ROOT = $package
    $env:TRACK_CONTENT_DESKTOP_EXECUTABLE = $launcher
    $env:TRACK_CONTENT_RESOURCE_LEASE = $null
    $env:TRACK_RESOURCE_SCHEDULER_DIR = Join-Path $dataRoot 'resource-scheduler'
    & $node --test $test
    if ($LASTEXITCODE -ne 0) { throw "Le smoke test de creation/reprise projet a echoue (code $LASTEXITCODE)." }
} finally {
    foreach ($name in $names) {
        $value = $oldEnvironment[$name]
        [Environment]::SetEnvironmentVariable($name, $value, 'Process')
    }
    $tempBase = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $resolvedTemp = Resolve-Path -LiteralPath $tempRoot -ErrorAction SilentlyContinue
    if ($resolvedTemp -and $resolvedTemp.Path.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase)) {
        Remove-Item -LiteralPath $resolvedTemp.Path -Recurse -Force
    }
}
