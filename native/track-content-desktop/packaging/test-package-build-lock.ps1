[CmdletBinding()]
param(
    [string] $RuntimeRoot
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$desktopRoot = Split-Path -Parent $PSScriptRoot
$builder = Join-Path $PSScriptRoot 'Build-DesktopPackage.ps1'
if ([string]::IsNullOrWhiteSpace($RuntimeRoot)) { $RuntimeRoot = Join-Path $desktopRoot 'runtime' }
$runtime = (Resolve-Path -LiteralPath $RuntimeRoot -ErrorAction Stop).Path
$testRoot = Join-Path ([IO.Path]::GetTempPath()) ('track-content-build-lock-test-' + [guid]::NewGuid().ToString('N'))
$lock = $null

try {
    New-Item -ItemType Directory -Path $testRoot -Force | Out-Null
    $lockPath = Join-Path $testRoot '.desktop-package-build.lock'
    $lock = [IO.File]::Open($lockPath, [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
    $previousErrorActionPreference = $ErrorActionPreference
    try {
        $ErrorActionPreference = 'Continue'
        $childOutput = & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $builder -RuntimeRoot $runtime -OutputRoot $testRoot 2>&1
        $childExitCode = $LASTEXITCODE
    } finally { $ErrorActionPreference = $previousErrorActionPreference }
    $combinedOutput = $childOutput -join "`n"
    if ($childExitCode -eq 0 -or $combinedOutput -notmatch 'Un autre assemblage' -or $combinedOutput -notmatch 'dossier de sortie') {
        throw "Une deuxième construction du même dossier n’a pas été refusée comme prévu (code $childExitCode) : $combinedOutput"
    }
    Write-Output 'Verrou exclusif vérifié : une construction concurrente sur le même OutputRoot est refusée avant la compilation.'
} finally {
    if ($lock) { $lock.Dispose() }
    $tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath()).TrimEnd([IO.Path]::DirectorySeparatorChar) + [IO.Path]::DirectorySeparatorChar
    $resolvedTestRoot = [IO.Path]::GetFullPath($testRoot)
    if ($resolvedTestRoot.StartsWith($tempRoot, [StringComparison]::OrdinalIgnoreCase) -and
        (Split-Path -Leaf $resolvedTestRoot).StartsWith('track-content-build-lock-test-', [StringComparison]::OrdinalIgnoreCase) -and
        (Test-Path -LiteralPath $resolvedTestRoot)) {
        Remove-Item -LiteralPath $resolvedTestRoot -Recurse -Force
    }
}
