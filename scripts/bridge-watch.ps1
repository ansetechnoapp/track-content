param(
    [string]$BridgeRoot = "",
    [string[]]$Scope = @(),
    [int]$PollSeconds = 5,
    [int]$DebounceSeconds = 4,
    [int]$KeepOk = 5,
    [int]$KeepErr = 5,
    [switch]$AllowCargoToml,
    [switch]$WithRepomix,
    [switch]$Once
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

Add-Type -AssemblyName System.IO.Compression.FileSystem

$ProjectRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$DesktopRoot = Join-Path $ProjectRoot "native\track-content-desktop"
$CargoManifest = Join-Path $DesktopRoot "Cargo.toml"
$ScopeFilePath = Join-Path $ProjectRoot ".bridge-scope.txt"
$BackupRoot = Join-Path $ProjectRoot ".bridge-backups"
$StateFilePath = Join-Path $ProjectRoot ".bridge-state.json"

function Resolve-BridgeRoot {
    param([string]$Explicit)
    if (-not [string]::IsNullOrWhiteSpace($Explicit)) {
        return $Explicit
    }
    $candidates = @(
        "G:\My Drive\Allproject\_track_content_desktop_bridge",
        "G:\Mon Drive\Allproject\_track_content_desktop_bridge"
    )
    foreach ($c in $candidates) {
        if (Test-Path -LiteralPath $c) {
            return $c
        }
    }
    return $candidates[0]
}

$BridgeRoot = Resolve-BridgeRoot -Explicit $BridgeRoot
$BundlesDir = Join-Path $BridgeRoot "03_bundles"
$ReportsDir = Join-Path $BridgeRoot "04_reports"
$ContextDir = Join-Path $BridgeRoot "05_context"
$ScopeRequestPath = Join-Path $ContextDir "scope-request.txt"
$SnapshotPath = Join-Path $ContextDir "codebase-snapshot.md"
$IndexPath = Join-Path $ContextDir "codebase-index.md"
$RulesPath = Join-Path $ContextDir "bridge-rules.md"
$ReportPath = Join-Path $ReportsDir "bridge-report.md"
$StatusPath = Join-Path $ReportsDir "bridge-status.json"

foreach ($dir in @($BundlesDir, $ReportsDir, $ContextDir, $BackupRoot)) {
    if (-not (Test-Path -LiteralPath $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
}

$AllowedPrefixes = @(
    "native/track-content-desktop/src/",
    "native/track-content-desktop/tests/",
    "native/track-content-desktop/resources/",
    "native/track-content-desktop/schemas/",
    "native/track-content-desktop/docs/",
    "native/track-content-desktop/packaging/",
    "native/track-content-desktop/browser-runtime/",
    "native/track-content-desktop/renderer-runtime/",
    "native/track-content-desktop/resources/ui-v2/src/"
)
$AllowedExact = @(
    "native/track-content-desktop/build.rs"
)

$TrackedExtensions = @(
    ".rs", ".toml", ".json", ".md", ".ps1", ".mjs", ".js", ".ts", ".yaml", ".yml", ".txt", ".sql", ".css", ".html", ".svelte", ".svg"
)
$ExcludedDirNames = @(
    "target", "node_modules", ".git", ".bridge-backups", "dist", "parity", "build", "out"
)

function Get-StringSha256 {
    param([string]$Text)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = [System.Text.Encoding]::UTF8.GetBytes($Text)
        $hash = $sha.ComputeHash($bytes)
        return ([System.BitConverter]::ToString($hash)).Replace("-", "").ToLowerInvariant()
    } finally {
        $sha.Dispose()
    }
}

function Get-FileSha256Safe {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) { return "" }
    try {
        return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    } catch {
        return ""
    }
}

function Write-Utf8NoBom {
    param([string]$Path, [string]$Content)
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Content, $utf8NoBom)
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
    if ($norm -eq "native/track-content-desktop/Cargo.toml") {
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
    foreach ($p in $Object.PSObject.Properties) {
        $p.Name
    }
}

function Load-BridgeState {
    $state = [pscustomobject]@{
        lastSnapshotSha256 = ""
        lastBundle = ""
        lastStatus = "IDLE"
        processedBundles = [pscustomobject]@{}
    }
    if (Test-Path -LiteralPath $StateFilePath) {
        try {
            $raw = Get-Content -LiteralPath $StateFilePath -Raw -Encoding UTF8
            $obj = $raw | ConvertFrom-Json
            if ($null -ne $obj) {
                $props = @(Get-ObjectPropertyNames -Object $obj)
                if ($props -contains "lastSnapshotSha256" -and $null -ne $obj.lastSnapshotSha256) {
                    $state.lastSnapshotSha256 = [string]$obj.lastSnapshotSha256
                }
                if ($props -contains "lastBundle" -and $null -ne $obj.lastBundle) {
                    $state.lastBundle = [string]$obj.lastBundle
                }
                if ($props -contains "lastStatus" -and $null -ne $obj.lastStatus) {
                    $state.lastStatus = [string]$obj.lastStatus
                }
                if ($props -contains "processedBundles" -and $null -ne $obj.processedBundles -and ($obj.processedBundles -is [pscustomobject])) {
                    $state.processedBundles = $obj.processedBundles
                }
            }
        } catch {}
    }
    return $state
}

function Save-BridgeState {
    param($State)
    $json = $State | ConvertTo-Json -Depth 6
    Write-Utf8NoBom -Path $StateFilePath -Content $json
}

function Write-BridgeStatus {
    param(
        [string]$RunState,
        [string[]]$ActiveScope,
        [string]$SnapshotSha,
        [string]$LastBundle,
        [string]$LastStatus,
        [int]$FilesIncluded
    )
    $modeLabel = if ($ActiveScope.Count -gt 0) { "Scoped" } else { "Full" }
    $payload = [ordered]@{
        state = $RunState
        updatedAt = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssK")
        pid = $PID
        mode = $modeLabel
        filesIncluded = $FilesIncluded
        activeScope = @($ActiveScope)
        snapshotSha256 = $SnapshotSha
        lastBundle = $LastBundle
        lastStatus = $LastStatus
    }
    $json = ($payload | ConvertTo-Json -Depth 4) + "`n"
    Write-Utf8NoBom -Path $StatusPath -Content $json
}

function Read-ActiveScope {
    if ($Scope.Count -gt 0) {
        $items = @($Scope | ForEach-Object { Normalize-RelPath -Rel $_ } | Where-Object { $_ -ne "" })
        return ,([string[]]$items)
    }
    if (Test-Path -LiteralPath $ScopeFilePath) {
        $lines = @(Get-Content -LiteralPath $ScopeFilePath -Encoding UTF8)
        $items = @()
        foreach ($line in $lines) {
            if ($null -eq $line) { continue }
            $trimmed = $line.Trim()
            if ($trimmed -eq "" -or $trimmed.StartsWith("#")) { continue }
            $items += (Normalize-RelPath -Rel $trimmed)
        }
        return ,([string[]]$items)
    }
    return ,([string[]]@())
}

function Process-CloudScopeRequest {
    if (-not (Test-Path -LiteralPath $ScopeRequestPath)) {
        return $false
    }
    Start-Sleep -Milliseconds 300
    try {
        $rawLines = @(Get-Content -LiteralPath $ScopeRequestPath -Encoding UTF8)
    } catch {
        return $false
    }
    $clean = @()
    $resetRequested = $false
    foreach ($line in $rawLines) {
        if ($null -eq $line) { continue }
        $t = $line.Trim()
        if ($t -eq "" -or $t.StartsWith("#")) { continue }
        if ($t -eq "FULL" -or $t -eq "RESET" -or $t -eq "*") {
            $resetRequested = $true
            break
        }
        $norm = Normalize-RelPath -Rel $t
        if (-not $norm.Contains("..") -and -not $norm.Contains(":")) {
            $clean += $norm
        }
    }
    if ($resetRequested) {
        if (Test-Path -LiteralPath $ScopeFilePath) {
            Remove-Item -LiteralPath $ScopeFilePath -Force
        }
        Write-Host "[BRIDGE] Scope reinitialise (mode Full) via 05_context/scope-request.txt" -ForegroundColor Cyan
    } elseif ($clean.Count -gt 0) {
        $content = ($clean -join "`n") + "`n"
        Write-Utf8NoBom -Path $ScopeFilePath -Content $content
        Write-Host ("[BRIDGE] Scope mis a jour (" + $clean.Count + " entree(s)) via 05_context/scope-request.txt") -ForegroundColor Cyan
    }
    try {
        Remove-Item -LiteralPath $ScopeRequestPath -Force -ErrorAction SilentlyContinue
    } catch {}
    return $true
}

function Get-TrackedFiles {
    $results = New-Object System.Collections.Generic.List[string]
    if (-not (Test-Path -LiteralPath $DesktopRoot)) { return ,([string[]]@()) }
    $stack = New-Object System.Collections.Generic.Stack[string]
    $stack.Push($DesktopRoot)
    while ($stack.Count -gt 0) {
        $curr = $stack.Pop()
        foreach ($d in [System.IO.Directory]::GetDirectories($curr)) {
            $name = Split-Path -Leaf $d
            if ($ExcludedDirNames -contains $name) { continue }
            $stack.Push($d)
        }
        foreach ($f in [System.IO.Directory]::GetFiles($curr)) {
            $ext = [System.IO.Path]::GetExtension($f).ToLowerInvariant()
            if ($TrackedExtensions -contains $ext) {
                $rel = $f.Substring($ProjectRoot.Length + 1).Replace("\", "/")
                $results.Add($rel)
            }
        }
    }
    $arr = $results.ToArray()
    [Array]::Sort($arr)
    return ,([string[]]$arr)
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

function Get-LangTag {
    param([string]$RelPath)
    switch ([System.IO.Path]::GetExtension($RelPath).ToLowerInvariant()) {
        ".rs"   { return "rust" }
        ".toml" { return "toml" }
        ".json" { return "json" }
        ".ps1"  { return "powershell" }
        ".mjs"  { return "javascript" }
        ".js"   { return "javascript" }
        ".ts"   { return "typescript" }
        ".svelte" { return "svelte" }
        ".css"  { return "css" }
        ".html" { return "html" }
        ".svg"  { return "xml" }
        ".md"   { return "markdown" }
        ".yaml" { return "yaml" }
        ".yml"  { return "yaml" }
        default { return "text" }
    }
}

function Get-WorkspaceFingerprint {
    param([string[]]$Files, [string[]]$ActiveScope)
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.AppendLine("SCOPE:" + ($ActiveScope -join ","))
    foreach ($rel in $Files) {
        $full = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
        if (Test-Path -LiteralPath $full) {
            $fi = Get-Item -LiteralPath $full
            [void]$sb.AppendLine("$rel|$($fi.Length)|$($fi.LastWriteTimeUtc.Ticks)")
        }
    }
    return Get-StringSha256 -Text $sb.ToString()
}

function Publish-ContextSnapshot {
    param(
        [string[]]$AllTracked,
        [string[]]$ActiveScope,
        $State,
        [switch]$Force
    )
    $included = New-Object System.Collections.Generic.List[string]
    foreach ($rel in $AllTracked) {
        if (Test-MatchesScope -RelPath $rel -ActiveScope $ActiveScope) {
            $included.Add($rel)
        }
    }
    foreach ($entry in $ActiveScope) {
        $full = Join-Path $ProjectRoot ($entry.Replace("/", "\"))
        if ((Test-Path -LiteralPath $full -PathType Leaf) -and (-not $included.Contains($entry))) {
            $included.Add($entry)
        }
    }
    $incArr = $included.ToArray()
    [Array]::Sort($incArr)

    $bodySb = New-Object System.Text.StringBuilder
    foreach ($rel in $incArr) {
        $full = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
        if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { continue }
        $lang = Get-LangTag -RelPath $rel
        $raw = [System.IO.File]::ReadAllText($full, [System.Text.Encoding]::UTF8)
        [void]$bodySb.AppendLine("## ``$rel``")
        [void]$bodySb.AppendLine("")
        [void]$bodySb.AppendLine("``````$lang")
        [void]$bodySb.AppendLine($raw.TrimEnd("`r", "`n"))
        [void]$bodySb.AppendLine("``````")
        [void]$bodySb.AppendLine("")
    }

    $bodyText = $bodySb.ToString()
    $snapSha = Get-StringSha256 -Text $bodyText

    if (-not $Force -and $snapSha -eq $State.lastSnapshotSha256 -and (Test-Path -LiteralPath $SnapshotPath)) {
        return @{ Changed = $false; Sha = $snapSha; Count = $incArr.Count }
    }

    $nowStr = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
    $modeTitle = if ($ActiveScope.Count -gt 0) { "Scoped" } else { "Rust Desktop" }
    $scopeDesc = if ($ActiveScope.Count -gt 0) {
        "Cible (.bridge-scope.txt / -Scope) : " + ($ActiveScope -join ", ")
    } else {
        "Complet Rust Desktop (native/track-content-desktop/)"
    }

    $snapHeader = @(
        "# Codebase Snapshot - Track Content ($modeTitle)",
        "- Generated: $nowStr",
        "- Snapshot SHA-256: ``$snapSha``",
        "- Files included: $($incArr.Count) (voir codebase-index.md pour l'arbre complet et bridge-rules.md pour les regles)",
        "- Active scope: $scopeDesc",
        ""
    ) -join "`n"
    Write-Utf8NoBom -Path $SnapshotPath -Content ($snapHeader + "`n" + $bodyText)

    $idxSb = New-Object System.Text.StringBuilder
    [void]$idxSb.AppendLine("# Codebase Index - Track Content Desktop (Rust)")
    [void]$idxSb.AppendLine("- Total tracked source/config/test files: $($AllTracked.Count)")
    [void]$idxSb.AppendLine("- Snapshot files included: $($incArr.Count)")
    [void]$idxSb.AppendLine("- Active scope: $scopeDesc")
    [void]$idxSb.AppendLine("")
    foreach ($rel in $AllTracked) {
        $full = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
        $len = if (Test-Path -LiteralPath $full) { (Get-Item -LiteralPath $full).Length } else { 0 }
        [void]$idxSb.AppendLine("- ``$rel`` ($len B)")
    }
    Write-Utf8NoBom -Path $IndexPath -Content $idxSb.ToString()

    $rulesText = @"
# Bridge Rules - Track Content Desktop (Rust)

## Synchronisation bidirectionnelle automatique
- **Local -> Cloud :** toute modification locale (edition, ajout, suppression, git pull, rollback, .bridge-scope.txt) est detectee automatiquement avec anti-rafale (${DebounceSeconds}s) et republiee dans ``05_context/`` uniquement si le SHA-256 du contenu change.
- **Pilotage du scope depuis le Cloud :** ecrire une liste de chemins relatifs (1 par ligne, ou ``FULL`` pour reinitialiser) dans ``05_context/scope-request.txt``. Le watcher met a jour ``.bridge-scope.txt``, regenere ``codebase-snapshot.md`` et supprime ``scope-request.txt`` automatiquement.
- **Etat temps reel :** ``04_reports/bridge-status.json`` indique l'etat du watcher (idle/syncing/building), le scope actif et le dernier SHA-256 publie.
- **Cloud -> Local :** tout ``.zip`` depose dans ``03_bundles/`` est verifie (integrite ZIP + SHA-256 + detection de conflit), sauvegarde dans ``.bridge-backups/``, applique en local, controle par Cargo, puis rapporte dans ``04_reports/bridge-report.md``.

## Stack active
- Application desktop native Rust sous ``native/track-content-desktop/`` (Rust edition 2024, rust-version 1.90, eframe/egui 0.33.3, wry, rusqlite).
- Le code React/web historique (app/, components/, db/, worker/) est abandonne : ne jamais y toucher ni proposer de code React/Next.js.
- Compilation, tests et execution ont lieu uniquement en local via ``scripts/bridge-watch.ps1``.

## Contexte fourni dans 05_context/
- ``codebase-index.md`` : arbre complet des fichiers suivis du perimetre actif avec leur taille.
- ``codebase-snapshot.md`` : code source du perimetre actif (mode courant : $scopeDesc) avec son ``Snapshot SHA-256`` en en-tete.
- ``bridge-rules.md`` : ce fichier de contrat minimal.

## Contrat de livraison (03_bundles/)
- Deposer uniquement un ``.zip`` SemVer (ex. ``tc_v0.1.0_scope.zip``) contenant les chemins relatifs exacts depuis la racine du depot.
- Inclure a la racine du zip ``release-manifest.json`` : ``{"summary": "...", "delete": ["chemin/relatif"], "baseSnapshotSha256": "(optionnel)"}``.
- Perimetre accepte : ``native/track-content-desktop/{src,resources,tests,schemas,docs,packaging,browser-runtime,renderer-runtime,build.rs}``.
- UI v2 : sources Svelte/TS/CSS sous ``native/track-content-desktop/resources/ui-v2/src/`` ; ``resources/ui-v2/dist/`` (bundle genere) et ``resources/ui-v2/parity/`` (shell egui de reference) sont exclus du snapshot.
- REGLE ABSOLUE UI v2 (non transgressible, autorite: ``memory/agents/07-logiciel-de-bureau.md``) : migration stricte 1:1 de l'interface ``egui`` existante (jamais de refonte de zero). Conserver exactement les memes dispositions, emplacements, libelles francais, boutons, options, caracteristiques, comportements, actions, menus, raccourcis et etats. Corriger uniquement : (1) typographie DirectWrite/ClearType nette, (2) physique d'interaction (transitions douces, inertie, ombres multi-couches), (3) finition a ilots arrondis et gouttieres nettes sans bordures 1 px omnipresentes ni cyan agressif. Toujours comparer l'ancien (``egui``) et le nouveau (``--ui=v2``) controle par controle avant livraison. Toujours livrer les sources ``resources/ui-v2/src/`` synchronisees avec ``resources/ui-v2/dist/index.html`` (outillage ``pnpm`` exclusivement).
- Ne pas modifier Cargo.toml (ignore sans -AllowCargoToml).

## Qualite et modularite
- Checks locaux automatiques : ``cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets``, ``cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets -- -D warnings``, ``cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop``.
- Modularite : placer chaque nouvelle responsabilite dans un sous-module coherent; ne pas grossir les fichiers centraux deja lourds (``app.rs``, ``editing_studio_composition_ui.rs``, ``composition_editor.rs``, ``timeline_edit.rs``, ``storage.rs``, ``sites.rs``).
- Scripts ``.ps1`` en ASCII pur uniquement.
"@
    Write-Utf8NoBom -Path $RulesPath -Content $rulesText

    $State.lastSnapshotSha256 = $snapSha
    Save-BridgeState -State $State

    $sizeMb = [Math]::Round(((Get-Item -LiteralPath $SnapshotPath).Length / 1MB), 2)
    Write-Host "[BRIDGE] Snapshot mis a jour sur Drive ($($incArr.Count) fichiers, $sizeMb Mo, mode: $modeTitle)." -ForegroundColor Green
    return @{ Changed = $true; Sha = $snapSha; Count = $incArr.Count }
}

function Invoke-RepomixSync {
    if (-not $WithRepomix) { return }
    Write-Host "[BRIDGE] Regeneration Repomix (stack Desktop)..." -ForegroundColor DarkCyan
    try {
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $psi.FileName = "cmd.exe"
        $psi.Arguments = "/c pnpm exec repomix --config repomix.config.json"
        $psi.WorkingDirectory = $ProjectRoot
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $proc = New-Object System.Diagnostics.Process
        $proc.StartInfo = $psi
        [void]$proc.Start()
        [void]$proc.StandardOutput.ReadToEnd()
        [void]$proc.StandardError.ReadToEnd()
        $proc.WaitForExit()
        if ($proc.ExitCode -eq 0) {
            Write-Host "[BRIDGE] Repomix mis a jour (repomix-output.md)." -ForegroundColor DarkCyan
        } else {
            Write-Host "[BRIDGE] Repomix avertissement (code $($proc.ExitCode))" -ForegroundColor DarkYellow
        }
    } catch {
        Write-Host "[BRIDGE] Repomix indisponible : $($_.Exception.Message)" -ForegroundColor DarkYellow
    }
}

function Invoke-CargoStep {
    param(
        [string[]]$CargoArgs,
        [int]$TimeoutSeconds = 1200
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "cargo"
    $psi.Arguments = ($CargoArgs -join " ")
    $psi.WorkingDirectory = $ProjectRoot
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $proc = New-Object System.Diagnostics.Process
    $proc.StartInfo = $psi
    try {
        [void]$proc.Start()
        # Drain stdout and stderr concurrently to avoid pipe buffer deadlocks.
        $stdoutTask = $proc.StandardOutput.ReadToEndAsync()
        $stderrTask = $proc.StandardError.ReadToEndAsync()
        $exited = $proc.WaitForExit($TimeoutSeconds * 1000)
        if (-not $exited) {
            try {
                & taskkill /PID $proc.Id /T /F | Out-Null
            } catch {}
            $stdout = if ($stdoutTask.IsCompleted) { $stdoutTask.Result } else { "" }
            $stderr = if ($stderrTask.IsCompleted) { $stderrTask.Result } else { "" }
            $combined = ($stdout + "`n" + $stderr + "`n[BRIDGE] Timeout apres ${TimeoutSeconds}s sur cargo.").Trim()
            if ($combined.Length -gt 8000) {
                $combined = $combined.Substring($combined.Length - 8000)
            }
            return @{
                ExitCode = 124
                Command  = "cargo " + ($CargoArgs -join " ")
                Output   = $combined
            }
        }
        $proc.WaitForExit()
        $stdout = $stdoutTask.GetAwaiter().GetResult()
        $stderr = $stderrTask.GetAwaiter().GetResult()
        $combined = ($stdout + "`n" + $stderr).Trim()
        if ($combined.Length -gt 8000) {
            $combined = $combined.Substring($combined.Length - 8000)
        }
        return @{
            ExitCode = $proc.ExitCode
            Command  = "cargo " + ($CargoArgs -join " ")
            Output   = $combined
        }
    } finally {
        $proc.Dispose()
    }
}

function Cleanup-OldBackups {
    $dirs = @(Get-ChildItem -LiteralPath $BackupRoot -Directory | Sort-Object LastWriteTimeUtc -Descending)
    $maxKeep = $KeepOk + $KeepErr
    $purged = 0
    if ($dirs.Count -gt $maxKeep) {
        foreach ($d in ($dirs | Select-Object -Skip $maxKeep)) {
            Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction SilentlyContinue
            $purged++
        }
    }
    return $purged
}

function Process-IncomingBundle {
    param(
        [System.IO.FileInfo]$ZipFile,
        $State,
        [string[]]$ActiveScope,
        [int]$FilesIncluded = 0
    )
    $zipSha = Get-FileSha256Safe -Path $ZipFile.FullName
    if ([string]::IsNullOrWhiteSpace($zipSha)) { return }
    $shortSha = $zipSha.Substring(0, 12)
    $key = "$($ZipFile.Name):$shortSha"
    $processedNames = @(Get-ObjectPropertyNames -Object $State.processedBundles)
    if ($processedNames -contains $key) {
        return
    }

    $summary = "(sans resume)"
    $baseSha = ""
    $deleteList = @()
    $appliedFiles = New-Object System.Collections.Generic.List[string]
    $skippedFiles = New-Object System.Collections.Generic.List[string]

    try {
        $archive = [System.IO.Compression.ZipFile]::OpenRead($ZipFile.FullName)
    } catch {
        Write-Host "[BRIDGE] ZIP invalide ou en cours d'upload : $($ZipFile.Name)" -ForegroundColor DarkYellow
        return
    }

    Write-Host "[BRIDGE] Nouveau bundle detecte : $($ZipFile.Name) ($shortSha)" -ForegroundColor Yellow
    Write-BridgeStatus -RunState "building" -ActiveScope $ActiveScope -SnapshotSha $State.lastSnapshotSha256 -LastBundle $ZipFile.Name -LastStatus "BUILDING" -FilesIncluded $FilesIncluded

    try {
        $manifestEntry = $archive.Entries | Where-Object { (Normalize-RelPath -Rel $_.FullName) -eq "release-manifest.json" } | Select-Object -First 1
        if ($null -ne $manifestEntry) {
            $sr = New-Object System.IO.StreamReader($manifestEntry.Open(), [System.Text.Encoding]::UTF8)
            $manifestRaw = $sr.ReadToEnd()
            $sr.Dispose()
            $manifest = $manifestRaw | ConvertFrom-Json
            $mProps = @(Get-ObjectPropertyNames -Object $manifest)
            if ($mProps -contains "summary" -and $manifest.summary) {
                $summary = [string]$manifest.summary
            }
            if ($mProps -contains "baseSnapshotSha256" -and $manifest.baseSnapshotSha256) {
                $baseSha = ([string]$manifest.baseSnapshotSha256).Trim().ToLowerInvariant()
            }
            if ($mProps -contains "delete" -and $null -ne $manifest.delete) {
                $deleteList = @($manifest.delete | Where-Object { $null -ne $_ })
            }
        }

        if ($baseSha -ne "" -and $State.lastSnapshotSha256 -ne "" -and $baseSha -ne $State.lastSnapshotSha256) {
            $conflictReport = @"
# Bridge Report - Track Content Desktop

- **Date :** $((Get-Date).ToString("yyyy-MM-dd HH:mm:ss"))
- **Bundle :** ``$($ZipFile.Name)`` (sha256: ``$shortSha``)
- **Statut global :** **CONFLIT DETECTE**
- **baseSnapshotSha256 attendu :** ``$baseSha``
- **Snapshot local actuel :** ``$($State.lastSnapshotSha256)``
- **Action :** Aucun fichier local n'a ete ecrase. Le snapshot ``05_context/codebase-snapshot.md`` est a jour pour re-generer le bundle.
"@
            Write-Utf8NoBom -Path $ReportPath -Content $conflictReport
            $State.processedBundles | Add-Member -NotePropertyName $key -NotePropertyValue "CONFLICT" -Force
            $State.lastBundle = $ZipFile.Name
            $State.lastStatus = "CONFLICT"
            Save-BridgeState -State $State
            Write-BridgeStatus -RunState "idle" -ActiveScope $ActiveScope -SnapshotSha $State.lastSnapshotSha256 -LastBundle $State.lastBundle -LastStatus $State.lastStatus -FilesIncluded $FilesIncluded
            Write-Host "[BRIDGE] Conflit detecte sur $($ZipFile.Name) (baseSnapshotSha256 obsolete)" -ForegroundColor Red
            return
        }

        $stamp = (Get-Date).ToString("yyyyMMdd_HHmmss")
        $baseName = [System.IO.Path]::GetFileNameWithoutExtension($ZipFile.Name)
        $backupDir = Join-Path $BackupRoot "${stamp}_${baseName}"
        New-Item -ItemType Directory -Path $backupDir -Force | Out-Null

        foreach ($entry in $archive.Entries) {
            if ($entry.FullName.EndsWith("/") -or $entry.FullName.EndsWith("\")) { continue }
            $rel = Normalize-RelPath -Rel $entry.FullName
            if ($rel -eq "release-manifest.json") { continue }
            if (-not (Test-AllowedBundlePath -RelPath $rel)) {
                $skippedFiles.Add($rel)
                continue
            }
            $destPath = Join-Path $ProjectRoot ($rel.Replace("/", "\"))
            if (Test-Path -LiteralPath $destPath -PathType Leaf) {
                $bkPath = Join-Path $backupDir ($rel.Replace("/", "\"))
                $bkParent = Split-Path -Parent $bkPath
                if (-not (Test-Path -LiteralPath $bkParent)) {
                    New-Item -ItemType Directory -Path $bkParent -Force | Out-Null
                }
                Copy-Item -LiteralPath $destPath -Destination $bkPath -Force
            }
            $destParent = Split-Path -Parent $destPath
            if (-not (Test-Path -LiteralPath $destParent)) {
                New-Item -ItemType Directory -Path $destParent -Force | Out-Null
            }
            $inStream = $entry.Open()
            try {
                $outStream = [System.IO.File]::Create($destPath)
                try {
                    $inStream.CopyTo($outStream)
                } finally {
                    $outStream.Dispose()
                }
            } finally {
                $inStream.Dispose()
            }
            $appliedFiles.Add($rel.Replace("/", "\"))
        }

        foreach ($delItem in $deleteList) {
            $relDel = Normalize-RelPath -Rel ([string]$delItem)
            if (-not (Test-AllowedBundlePath -RelPath $relDel)) { continue }
            $delPath = Join-Path $ProjectRoot ($relDel.Replace("/", "\"))
            if (Test-Path -LiteralPath $delPath -PathType Leaf) {
                $bkPath = Join-Path $backupDir ($relDel.Replace("/", "\"))
                $bkParent = Split-Path -Parent $bkPath
                if (-not (Test-Path -LiteralPath $bkParent)) {
                    New-Item -ItemType Directory -Path $bkParent -Force | Out-Null
                }
                Copy-Item -LiteralPath $delPath -Destination $bkPath -Force
                Remove-Item -LiteralPath $delPath -Force
            }
        }
    } finally {
        $archive.Dispose()
    }

    $manifestArg = "`"$CargoManifest`""
    $checkRes = Invoke-CargoStep -CargoArgs @("check", "--manifest-path", $manifestArg, "--all-targets", "--jobs", "2")
    $clippyStatus = "SKIPPED"
    $clippyRes = $null
    $testStatus = "SKIPPED"
    $testRes = $null

    if ($checkRes.ExitCode -eq 0) {
        $clippyRes = Invoke-CargoStep -CargoArgs @("clippy", "--manifest-path", $manifestArg, "--all-targets", "--jobs", "2", "--", "-D", "warnings")
        $clippyStatus = if ($clippyRes.ExitCode -eq 0) { "OK" } else { "ERROR (code $($clippyRes.ExitCode))" }
        if ($clippyRes.ExitCode -eq 0) {
            $testRes = Invoke-CargoStep -CargoArgs @("test", "--manifest-path", $manifestArg, "--bin", "track-content-desktop", "--jobs", "2")
            $testStatus = if ($testRes.ExitCode -eq 0) { "OK" } else { "ERROR (code $($testRes.ExitCode))" }
        }
    }

    $checkStatus = if ($checkRes.ExitCode -eq 0) { "OK" } else { "ERROR (code $($checkRes.ExitCode))" }
    $globalOk = ($checkRes.ExitCode -eq 0) -and ($null -ne $clippyRes -and $clippyRes.ExitCode -eq 0) -and ($null -ne $testRes -and $testRes.ExitCode -eq 0)
    $globalStatus = if ($globalOk) { "SUCCES" } else { "ERREURS DETECTEES" }
    $purgedBackups = Cleanup-OldBackups

    $repSb = New-Object System.Text.StringBuilder
    [void]$repSb.AppendLine("# Bridge Report - Track Content Desktop")
    [void]$repSb.AppendLine("")
    [void]$repSb.AppendLine("- **Date :** $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))")
    [void]$repSb.AppendLine("- **Bundle :** ``$($ZipFile.Name)`` (sha256: ``$shortSha``)")
    [void]$repSb.AppendLine("- **Statut global :** **$globalStatus**")
    [void]$repSb.AppendLine("- **cargo check (--jobs 2) :** $checkStatus")
    [void]$repSb.AppendLine("- **cargo clippy (--jobs 2) :** $clippyStatus")
    [void]$repSb.AppendLine("- **cargo test (--jobs 2) :** $testStatus")
    [void]$repSb.AppendLine("- **Backup local :** ``.bridge-backups/${stamp}_${baseName}``")
    [void]$repSb.AppendLine("- **Maintenance :** $purgedBackups backup(s) purges")
    [void]$repSb.AppendLine("- **Resume :** $summary")
    [void]$repSb.AppendLine("")
    [void]$repSb.AppendLine("## Fichiers appliques ($($appliedFiles.Count))")
    [void]$repSb.AppendLine("")
    foreach ($af in $appliedFiles) {
        [void]$repSb.AppendLine("- ``$af``")
    }
    if ($skippedFiles.Count -gt 0) {
        [void]$repSb.AppendLine("")
        [void]$repSb.AppendLine("## Fichiers ignores hors perimetre ($($skippedFiles.Count))")
        foreach ($sf in $skippedFiles) {
            [void]$repSb.AppendLine("- ``$sf``")
        }
    }
    if ($checkRes.ExitCode -ne 0) {
        [void]$repSb.AppendLine("")
        [void]$repSb.AppendLine("## Sortie cargo check")
        [void]$repSb.AppendLine("Commande : ``$($checkRes.Command)``")
        [void]$repSb.AppendLine('```text')
        [void]$repSb.AppendLine($checkRes.Output)
        [void]$repSb.AppendLine('```')
    } elseif ($null -ne $clippyRes -and $clippyRes.ExitCode -ne 0) {
        [void]$repSb.AppendLine("")
        [void]$repSb.AppendLine("## Sortie cargo clippy")
        [void]$repSb.AppendLine("Commande : ``$($clippyRes.Command)``")
        [void]$repSb.AppendLine('```text')
        [void]$repSb.AppendLine($clippyRes.Output)
        [void]$repSb.AppendLine('```')
    } elseif ($null -ne $testRes -and $testRes.ExitCode -ne 0) {
        [void]$repSb.AppendLine("")
        [void]$repSb.AppendLine("## Sortie cargo test")
        [void]$repSb.AppendLine("Commande : ``$($testRes.Command)``")
        [void]$repSb.AppendLine('```text')
        [void]$repSb.AppendLine($testRes.Output)
        [void]$repSb.AppendLine('```')
    }

    Write-Utf8NoBom -Path $ReportPath -Content $repSb.ToString()
    $State.processedBundles | Add-Member -NotePropertyName $key -NotePropertyValue $globalStatus -Force
    $State.lastBundle = $ZipFile.Name
    $State.lastStatus = $globalStatus
    Save-BridgeState -State $State
    Write-BridgeStatus -RunState "idle" -ActiveScope $ActiveScope -SnapshotSha $State.lastSnapshotSha256 -LastBundle $State.lastBundle -LastStatus $State.lastStatus -FilesIncluded $FilesIncluded

    $color = if ($globalOk) { "Green" } else { "Red" }
    Write-Host "[BRIDGE] Bundle traite : $($ZipFile.Name) -> $globalStatus" -ForegroundColor $color
}

$state = Load-BridgeState
$activeScope = Read-ActiveScope

Write-Host "============================================================" -ForegroundColor Cyan
Write-Host " Track Content Auto-Bridge (Bidirectionnel Intelligent v2)" -ForegroundColor Cyan
Write-Host " Projet   : $ProjectRoot"
Write-Host " Manifest : $CargoManifest"
Write-Host " Scope    : $(if ($activeScope.Count -gt 0) { $activeScope -join ', ' } else { 'Full Rust Desktop' })"
Write-Host " Local->Drv : ACTIF (poll ${PollSeconds}s, debounce ${DebounceSeconds}s, hot-reload scope)"
Write-Host " Drv->Local : $BundlesDir (keep $KeepOk ok / $KeepErr err)"
Write-Host " Reports  : $ReportsDir (bridge-report.md + bridge-status.json)"
Write-Host " Context  : $ContextDir (incl. scope-request.txt)"
Write-Host " Repomix  : $(if ($WithRepomix) { 'ACTIF (repomix.config.json -> repomix-output.md)' } else { 'inactif (-WithRepomix ou pnpm bridge:watch:repomix)' })"
Write-Host "============================================================" -ForegroundColor Cyan

$allTracked = Get-TrackedFiles
$pub = Publish-ContextSnapshot -AllTracked $allTracked -ActiveScope $activeScope -State $state
if ($WithRepomix -and ($pub.Changed -or -not (Test-Path -LiteralPath (Join-Path $ProjectRoot "repomix-output.md")))) { Invoke-RepomixSync }
$lastFingerprint = Get-WorkspaceFingerprint -Files $allTracked -ActiveScope $activeScope
$pendingSince = $null
Write-BridgeStatus -RunState "idle" -ActiveScope $activeScope -SnapshotSha $pub.Sha -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $pub.Count

if ($Once) {
    exit 0
}

while ($true) {
    Start-Sleep -Seconds $PollSeconds

    $scopeChangedFromCloud = Process-CloudScopeRequest
    $currentScope = Read-ActiveScope
    $scopeChanged = $scopeChangedFromCloud -or (($currentScope -join "|") -ne ($activeScope -join "|"))
    if ($scopeChanged) {
        $activeScope = $currentScope
        Write-BridgeStatus -RunState "syncing" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded 0
        $allTracked = Get-TrackedFiles
        $pub = Publish-ContextSnapshot -AllTracked $allTracked -ActiveScope $activeScope -State $state -Force
        $lastFingerprint = Get-WorkspaceFingerprint -Files $allTracked -ActiveScope $activeScope
        $pendingSince = $null
        Write-BridgeStatus -RunState "idle" -ActiveScope $activeScope -SnapshotSha $pub.Sha -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $pub.Count
    }

    # Check incoming bundles in 03_bundles/
    $zips = @(Get-ChildItem -LiteralPath $BundlesDir -Filter "*.zip" -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc)
    foreach ($z in $zips) {
        Process-IncomingBundle -ZipFile $z -State $state -ActiveScope $activeScope -FilesIncluded $pub.Count
    }

    # Check local file changes with debounce
    $allTracked = Get-TrackedFiles
    $fp = Get-WorkspaceFingerprint -Files $allTracked -ActiveScope $activeScope
    if ($fp -ne $lastFingerprint) {
        if ($null -eq $pendingSince) {
            $pendingSince = Get-Date
        } elseif (((Get-Date) - $pendingSince).TotalSeconds -ge $DebounceSeconds) {
            Write-BridgeStatus -RunState "syncing" -ActiveScope $activeScope -SnapshotSha $state.lastSnapshotSha256 -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded 0
            $pub = Publish-ContextSnapshot -AllTracked $allTracked -ActiveScope $activeScope -State $state
            Invoke-RepomixSync
            $lastFingerprint = $fp
            $pendingSince = $null
            Write-BridgeStatus -RunState "idle" -ActiveScope $activeScope -SnapshotSha $pub.Sha -LastBundle $state.lastBundle -LastStatus $state.lastStatus -FilesIncluded $pub.Count
        }
    } else {
        $pendingSince = $null
    }
}
