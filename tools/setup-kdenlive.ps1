$ErrorActionPreference = "Stop"

$candidates = @(
  $env:KDENLIVE_PATH,
  "C:\Program Files\Kdenlive\bin\kdenlive.exe",
  "C:\Program Files (x86)\Kdenlive\bin\kdenlive.exe",
  (Join-Path $env:LOCALAPPDATA "Programs\Kdenlive\bin\kdenlive.exe")
) | Where-Object { $_ -and $_.Trim() } | Select-Object -Unique

$installed = $candidates | Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
if ($installed) {
  Write-Host "Kdenlive est déjà installé : $installed"
  return
}

if (-not (Get-Command winget -ErrorAction SilentlyContinue)) {
  throw "winget est introuvable. Installez Kdenlive depuis son site officiel, sans abonnement."
}

& winget install --id KDE.Kdenlive --exact --source winget --scope user --accept-source-agreements --accept-package-agreements
if ($LASTEXITCODE -ne 0) { throw "L’installation de Kdenlive a échoué." }

Write-Host "Kdenlive est installé. Relancez PowerShell puis pnpm run video:check."
