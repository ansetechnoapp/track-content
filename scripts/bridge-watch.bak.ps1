[CmdletBinding()]
param(
    [string]$BridgeDriveRoot = "G:\My Drive\Allproject\_track_content_desktop_bridge",
    [int]$PollSeconds = 3,
    [int]$LocalPollSeconds = 5,
    [int]$DebounceSeconds = 4,
    [int]$KeepBundles = 5,
    [int]$KeepFailedBundles = 5,
    [int]$KeepBackups = 10,
    [int]$Jobs = 2,
    [string[]]$Scope = @(),
    [string]$ScopeFile = "",
    [int]$MaxFileBytes = 655360,
    [switch]$Once,
    [switch]$CleanOnly,
    [switch]$SkipChecks,
    [switch]$SkipTests,
    [switch]$IncludeTools,
    [switch]$WithWebChecks,
    [switch]$AllowCargoToml,
    [switch]$IncludeTestsInSnapshot,
    [switch]$ForceApply,
    [switch]$DisableLocalAutoSync
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.IO.Compression.FileSystem

$ProjectRoot      = Split-Path -Parent $PSScriptRoot
$NativeRelRoot    = "native\track-content-desktop"
$NativePrefix     = "native/track-content-desktop/"
$ManifestPath     = "native/track-content-desktop/Cargo.toml"
$BundlesDir       = Join-Path $BridgeDriveRoot "03_bundles"
$ReportsDir       = Join-Path $BridgeDriveRoot "04_reports"
$ContextDir       = Join-Path $BridgeDriveRoot "05_context"
$StateFile        = Join-Path $ProjectRoot ".bridge-state.json"
$SnapshotHashFile = Join-Path $ProjectRoot ".bridge-snapshot.sha256"
$FileHashesFile   = Join-Path $ProjectRoot ".bridge-file-hashes.json"
$LockFile         = Join-Path $ProjectRoot ".bridge-watch.lock"
$BackupsRoot      = Join-Path $ProjectRoot ".bridge-backups"
$Utf8NoBom        = New-Object System.Text.UTF8Encoding($false)

if ([string]::IsNullOrWhiteSpace($ScopeFile)) {
    $ScopeFile = Join-Path $ProjectRoot ".bridge-scope.txt"
}

# Sous-dossiers autorises dans native/track-content-desktop/
$AllowedNativeSubDirs = @(
    "src", "tests", "resources", "schemas", "docs", "packaging",
    "browser-runtime", "renderer-runtime"
)

# Fichiers racine natifs autorises
$AllowedNativeRootFiles = @("build.rs")
if ($AllowCargoToml) {
    $AllowedNativeRootFiles += "Cargo.toml"
}

# Dossiers hors natif autorises uniquement sur opt-in (-IncludeTools).
# Le code React/web historique (app/, components/, db/, worker/, styles/, etc.) est volontairement interdit.
$AllowedExtraTopDirs = @()
if ($IncludeTools) {
    $AllowedExtraTopDirs = @("tools", "tests", "docs")
}

$AllowedRepoRootFiles = @()
if ($AllowCargoToml -and $IncludeTools) {
    $AllowedRepoRootFiles += "package.json"
}

function Write-Utf8NoBom {
    param([string]$Path, [string]$Content, [int]$MaxAttempts = 5)
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path -LiteralPath $parent)) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }
    for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
        try {
            [System.IO.File]::WriteAllText($Path, $Content, $Utf8NoBom)
            return
        } catch {
            if ($attempt -eq $MaxAttempts) { throw }
            Start-Sleep -Milliseconds (300 * $attempt)
        }
    }
}

function Get-StringSha256 {
    param([string]$Text)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $bytes = $Utf8NoBom.GetBytes($Text)
        $hash = $sha.ComputeHash($bytes)
        return ([System.BitConverter]::ToString($hash)).Replace("-", "").ToLowerInvariant()
    } finally {
        $sha.Dispose()
    }
}

function Get-FileSha256 {
    param([string]$FilePath)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $stream = $null
    try {
        $stream = [System.IO.File]::Open($FilePath, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
        $hash = $sha.ComputeHash($stream)
        return ([System.BitConverter]::ToString($hash)).Replace("-", "").ToLowerInvariant()
    } finally {
        if ($stream) { $stream.Dispose() }
        $sha.Dispose()
    }
}

function Test-ZipArchiveValid {
    param([string]$FilePath)
    $zip = $null
    try {
        $zip = [System.IO.Compression.ZipFile]::OpenRead($FilePath)
        return ($zip.Entries.Count -gt 0)
    } catch {
        return $false
    } finally {
        if ($zip) { $zip.Dispose() }
    }
}

function Acquire-BridgeLock {
    if (Test-Path -LiteralPath $LockFile -PathType Leaf) {
        try {
            $raw = Get-Content -LiteralPath $LockFile -Raw -Encoding UTF8
            if ($raw) {
                $existing = $raw | ConvertFrom-Json
                if ($existing.pid -and ([int]$existing.pid -ne $PID)) {
                    $proc = Get-Process -Id ([int]$existing.pid) -ErrorAction SilentlyContinue
                    if ($proc) {
                        Write-Host "[BRIDGE] Une autre instance de bridge-watch.ps1 est deja active (PID $($existing.pid), demarree le $($existing.startedAt))." -ForegroundColor Yellow
                        Write-Host "[BRIDGE] Ferme l'autre terminal avant d'en lancer une nouvelle." -ForegroundColor Yellow
                        return $false
                    }
                }
            }
        } catch {}
    }

    $lockObj = [PSCustomObject]@{
        pid       = $PID
        startedAt = (Get-Date).ToString("o")
        mode      = if ($Once) { "once" } else { "watch" }
    }
    Write-Utf8NoBom -Path $LockFile -Content ($lockObj | ConvertTo-Json -Depth 3)
    return $true
}

function Release-BridgeLock {
    if (Test-Path -LiteralPath $LockFile -PathType Leaf) {
        try {
            $raw = Get-Content -LiteralPath $LockFile -Raw -Encoding UTF8
            if ($raw) {
                $existing = $raw | ConvertFrom-Json
                if ($existing.pid -and ([int]$existing.pid -ne $PID)) {
                    return
                }
            }
            Remove-Item -LiteralPath $LockFile -Force -ErrorAction SilentlyContinue
        } catch {}
    }
}

function Load-State {
    if (Test-Path -LiteralPath $StateFile) {
        try {
            $raw = Get-Content -LiteralPath $StateFile -Raw -Encoding UTF8
            if ($raw) {
                $obj = $raw | ConvertFrom-Json
                if ($null -ne $obj.applied) { return $obj }
            }
        } catch {}
    }
    return [PSCustomObject]@{ applied = @() }
}

function Save-State {
    param($State)
    Write-Utf8NoBom -Path $StateFile -Content ($State | ConvertTo-Json -Depth 5)
}

function Load-SnapshotFileHashes {
    $map = @{}
    $snapSha = ""
    if (Test-Path -LiteralPath $FileHashesFile -PathType Leaf) {
        try {
            $raw = Get-Content -LiteralPath $FileHashesFile -Raw -Encoding UTF8
            if ($raw) {
                $obj = $raw | ConvertFrom-Json
                if ($obj.snapshotSha256) { $snapSha = [string]$obj.snapshotSha256 }
                if ($obj.files) {
                    foreach ($prop in $obj.files.PSObject.Properties) {
                        $map[$prop.Name.ToLowerInvariant()] = [string]$prop.Value
                    }
                }
            }
        } catch {}
    }
    return [PSCustomObject]@{
        SnapshotSha256 = $snapSha
        Files          = $map
    }
}

function Save-SnapshotFileHashes {
    param([string]$SnapshotSha256, [hashtable]$FileHashMap)
    $ordered = [ordered]@{}
    foreach ($k in ($FileHashMap.Keys | Sort-Object)) {
        $ordered[$k] = $FileHashMap[$k]
    }
    $payload = [PSCustomObject]@{
        snapshotSha256 = $SnapshotSha256
        updatedAt      = (Get-Date).ToString("o")
        files          = $ordered
    }
    Write-Utf8NoBom -Path $FileHashesFile -Content ($payload | ConvertTo-Json -Depth 4)
}

function Test-BundleAlreadyProcessed {
    param($State, [string]$BundleName, [string]$BundleSha256)
    foreach ($entry in @($State.applied)) {
        if ($entry.bundle -ieq $BundleName) {
            if ($entry.sha256) {
                if ([string]$entry.sha256 -ieq $BundleSha256) { return $true }
            } else {
                # Compatibilite avec les anciennes entrees sans sha256
                return $true
            }
        }
    }
    return $false
}

function Wait-FileReady {
    param([string]$FilePath, [int]$MaxWaitSec = 30)
    $lastSize = -1
    $stableTicks = 0
    for ($i = 0; $i -lt $MaxWaitSec; $i++) {
        if (-not (Test-Path -LiteralPath $FilePath)) { return $false }
        try {
            $info = Get-Item -LiteralPath $FilePath
            $stream = [System.IO.File]::Open($FilePath, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::None)
            $stream.Close()
            if ($info.Length -gt 0 -and $info.Length -eq $lastSize) {
                $stableTicks++
                if ($stableTicks -ge 2) { return $true }
            } else {
                $lastSize = $info.Length
                $stableTicks = 0
            }
        } catch {
            $stableTicks = 0
        }
        Start-Sleep -Seconds 1
    }
    return $false
}

function Normalize-ScopeEntry {
    param([string]$Entry)
    $clean = ($Entry -replace "\\", "/").Trim().TrimStart("./").TrimStart("/")
    if ([string]::IsNullOrWhiteSpace($clean)) { return "" }

    $nativeShortPrefixes = @(
        "src", "tests", "resources", "schemas", "docs", "packaging",
        "browser-runtime", "renderer-runtime", "build.rs", "Cargo.toml"
    )
    $firstSeg = ($clean -split "/")[0]
    if ($nativeShortPrefixes -contains $firstSeg) {
        return "$NativePrefix$clean"
    }
    return $clean
}

function Get-EffectiveScope {
    $rawEntries = New-Object System.Collections.Generic.List[string]
    if ($Scope -and $Scope.Count -gt 0) {
        foreach ($s in $Scope) {
            foreach ($part in ($s -split ",")) {
                $t = $part.Trim()
                if ($t) { $rawEntries.Add($t) }
            }
        }
    } elseif (Test-Path -LiteralPath $ScopeFile -PathType Leaf) {
        $lines = Get-Content -LiteralPath $ScopeFile -Encoding UTF8
        foreach ($line in $lines) {
            $trimmed = $line.Trim()
            if (-not $trimmed -or $trimmed.StartsWith("#")) { continue }
            $rawEntries.Add($trimmed)
        }
    }

    $normalized = New-Object System.Collections.Generic.List[string]
    $seen = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($entry in $rawEntries) {
        $norm = Normalize-ScopeEntry -Entry $entry
        if ($norm -and $seen.Add($norm)) {
            $normalized.Add($norm)
        }
    }
    return $normalized.ToArray()
}

function Test-MatchesScopeEntry {
    param([string]$RelPath, [string]$Entry)
    if ($Entry.Contains("*") -or $Entry.Contains("?")) {
        return ($RelPath -like $Entry)
    }
    $cleanEntry = $Entry.TrimEnd("/")
    if ($RelPath.Equals($cleanEntry, [System.StringComparison]::OrdinalIgnoreCase)) {
        return $true
    }
    return $RelPath.StartsWith("$cleanEntry/", [System.StringComparison]::OrdinalIgnoreCase)
}

function Test-IsExactScopeMatch {
    param([string]$RelPath, [string[]]$ScopeEntries)
    foreach ($entry in $ScopeEntries) {
        if (-not ($entry.Contains("*") -or $entry.Contains("?"))) {
            if ($RelPath.Equals($entry.TrimEnd("/"), [System.StringComparison]::OrdinalIgnoreCase)) {
                return $true
            }
        }
    }
    return $false
}

function Test-SafeRelPath {
    param([string]$RelPath)
    if ([string]::IsNullOrWhiteSpace($RelPath)) { return $false }
    $norm = ($RelPath -replace "/", "\").TrimStart("\")
    if ($norm.Contains("..")) { return $false }
    if ([System.IO.Path]::IsPathRooted($norm)) { return $false }

    $parts = $norm -split "\\"
    foreach ($seg in $parts) {
        $lower = $seg.ToLowerInvariant()
        if ($lower -in @(".git", "node_modules", "target", "target_check", ".next", ".vinext", ".wrangler", ".bridge-backups", "runtime", "dist")) {
            return $false
        }
        if ($lower -like "target-*" -or $lower -like "dist-native-*" -or $lower -like ".venv-*") {
            return $false
        }
    }

    if ($parts.Count -eq 1) {
        return ($AllowedRepoRootFiles -contains $parts[0])
    }

    # Chemins sous native/track-content-desktop/
    if ($parts.Count -ge 3 -and $parts[0] -eq "native" -and $parts[1] -eq "track-content-desktop") {
        if ($parts.Count -eq 3) {
            return ($AllowedNativeRootFiles -contains $parts[2])
        }
        if ($AllowedNativeSubDirs -contains $parts[2]) {
            if ($parts[2] -eq "browser-runtime" -and $parts.Count -eq 4 -and $parts[3] -eq "Cargo.toml") {
                return [bool]$AllowCargoToml
            }
            return $true
        }
        return $false
    }

    return ($AllowedExtraTopDirs -contains $parts[0])
}

function Test-IsRustPath {
    param([string]$RelPath)
    $norm = ($RelPath -replace "\\", "/").TrimStart("/")
    return $norm.StartsWith($NativePrefix, [System.StringComparison]::OrdinalIgnoreCase)
}

function Test-IsToolsOrWebPath {
    param([string]$RelPath)
    $norm = ($RelPath -replace "\\", "/").TrimStart("/")
    foreach ($prefix in @("tools/", "tests/")) {
        if ($norm.StartsWith($prefix, [System.StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }
    return ($norm -eq "package.json")
}

function Run-ExternalCommand {
    param(
        [string]$FileName,
        [string[]]$Arguments,
        [string]$WorkingDirectory = $ProjectRoot
    )
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $FileName
    $psi.Arguments = ($Arguments -join " ")
    $psi.WorkingDirectory = $WorkingDirectory
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $proc = [System.Diagnostics.Process]::Start($psi)
    $outTask = $proc.StandardOutput.ReadToEndAsync()
    $errTask = $proc.StandardError.ReadToEndAsync()
    $proc.WaitForExit()
    $out = $outTask.Result
    $err = $errTask.Result
    return [PSCustomObject]@{
        ExitCode = $proc.ExitCode
        Output   = ($out + "`n" + $err).Trim()
    }
}

function Get-TrackedRepoFiles {
    param([string[]]$ActiveScope)

    $pathspecs = New-Object System.Collections.Generic.List[string]
    foreach ($p in @(
        "native/track-content-desktop/src",
        "native/track-content-desktop/tests",
        "native/track-content-desktop/schemas",
        "native/track-content-desktop/packaging",
        "native/track-content-desktop/browser-runtime/src",
        "native/track-content-desktop/renderer-runtime",
        "native/track-content-desktop/build.rs",
        "native/track-content-desktop/Cargo.toml",
        "native/track-content-desktop/browser-runtime/Cargo.toml"
    )) {
        $pathspecs.Add($p)
    }

    $scopeNeedsTools = $false
    foreach ($s in $ActiveScope) {
        if ($s.StartsWith("tools/", [System.StringComparison]::OrdinalIgnoreCase) -or $s -ieq "tools") {
            $scopeNeedsTools = $true
        }
    }
    if ($IncludeTools -or $scopeNeedsTools) {
        $pathspecs.Add("tools")
        if ($IncludeTools) {
            $pathspecs.Add("tests")
            $pathspecs.Add("package.json")
        }
    }

    $pathspecArgs = ($pathspecs | ForEach-Object { "`"$_`"" }) -join " "

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = "git"
    $psi.Arguments = "-c core.quotepath=false -C `"$ProjectRoot`" ls-files -z --cached --others --exclude-standard -- $pathspecArgs"
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.StandardOutputEncoding = [System.Text.Encoding]::UTF8
    $psi.StandardErrorEncoding = [System.Text.Encoding]::UTF8
    $proc = [System.Diagnostics.Process]::Start($psi)
    $outTask = $proc.StandardOutput.ReadToEndAsync()
    $errTask = $proc.StandardError.ReadToEndAsync()
    $proc.WaitForExit()
    $stdout = $outTask.Result
    $stderr = $errTask.Result

    if ($proc.ExitCode -ne 0) {
        throw "git ls-files failed with exit code $($proc.ExitCode): $stderr"
    }

    $files = $stdout -split "`0" | Where-Object { $_ } | ForEach-Object {
        ($_ -replace "\\", "/").TrimStart("/")
    } | Where-Object {
        -not ($_ -like "*node_modules/*" -or $_ -like "*target/*" -or $_ -like "*dist-*")
    } | Sort-Object

    return @($files)
}

function Get-LocalMetadataFingerprint {
    $activeScope = Get-EffectiveScope
    $tracked = Get-TrackedRepoFiles -ActiveScope $activeScope

    $sb = New-Object System.Text.StringBuilder
    [void]$sb.AppendLine("scope:" + ($activeScope -join "|"))
    if (Test-Path -LiteralPath $ScopeFile -PathType Leaf) {
        $si = Get-Item -LiteralPath $ScopeFile
        [void]$sb.AppendLine("scopefile:$($si.LastWriteTimeUtc.Ticks):$($si.Length)")
    }
    foreach ($rel in $tracked) {
        $winRel = $rel -replace "/", "\"
        $fullPath = Join-Path $ProjectRoot $winRel
        if (Test-Path -LiteralPath $fullPath -PathType Leaf) {
            $fi = Get-Item -LiteralPath $fullPath
            [void]$sb.AppendLine("$rel|$($fi.LastWriteTimeUtc.Ticks)|$($fi.Length)")
        }
    }
    return (Get-StringSha256 -Text $sb.ToString())
}

function Build-BridgeRulesMarkdown {
    param([string[]]$ActiveScope)

    $scopeSummary = if ($ActiveScope.Count -gt 0) {
        "Cible (.bridge-scope.txt / -Scope) : " + ($ActiveScope -join ", ")
    } else {
        "Complet Rust Desktop (native/track-content-desktop/)"
    }

    $extraAllowed = if ($IncludeTools) {
        ", tools/, tests/, docs/"
    } else {
        ""
    }

    $cargoRule = if ($AllowCargoToml) {
        "Cargo.toml autorise (-AllowCargoToml actif)."
    } else {
        "Ne pas modifier Cargo.toml (ignore sans -AllowCargoToml)."
    }

    $lines = @(
        "# Bridge Rules - Track Content Desktop (Rust)",
        "",
        "## Synchronisation bidirectionnelle automatique",
        "- **Local -> Cloud :** toute modification locale (edition, ajout, suppression, git pull, rollback, .bridge-scope.txt) est detectee automatiquement avec anti-rafale (${DebounceSeconds}s) et republiee dans ``05_context/`` uniquement si le SHA-256 du contenu change.",
        "- **Cloud -> Local :** tout ``.zip`` depose dans ``03_bundles/`` est verifie (integrite ZIP + SHA-256 + detection de conflit), sauvegarde dans ``.bridge-backups/``, applique en local, controle par Cargo/pnpm, puis rapporte dans ``04_reports/bridge-report.md``.",
        "- **Protection anti-conflit :** si un fichier cible par un bundle a ete modifie localement apres le dernier snapshot envoye sur Drive, le bundle n'ecrase rien, le snapshot est immediatement rafraichi dans ``05_context/`` et un rapport ``CONFLIT DETECTE`` est ecrit dans ``04_reports/bridge-report.md``.",
        "",
        "## Stack active",
        "- Application desktop native Rust sous ``native/track-content-desktop/`` (Rust edition 2024, rust-version 1.90, eframe/egui 0.33.3, wry, rusqlite).",
        "- Le code React/web historique (app/, components/, db/, worker/) est abandonne : ne jamais y toucher ni proposer de code React/Next.js.",
        "- Compilation, tests et execution ont lieu uniquement en local via ``scripts/bridge-watch.ps1``.",
        "",
        "## Contexte fourni dans 05_context/",
        "- ``codebase-index.md`` : arbre complet des fichiers suivis du perimetre actif avec leur taille.",
        "- ``codebase-snapshot.md`` : code source du perimetre actif (mode courant : $scopeSummary) avec son ``Snapshot SHA-256`` en en-tete.",
        "- ``bridge-rules.md`` : ce fichier de contrat minimal.",
        "- Aucun autre dossier du depot (memory/, project/, AGENTS.md) n'est synchronise sur Drive : ne jamais inventer une spec ou un fichier absent ou marque ``(skipped)``.",
        "",
        "## Contrat de livraison (03_bundles/)",
        "- Deposer uniquement un ``.zip`` SemVer (ex. ``tc_v0.1.0_scope.zip``) contenant les chemins relatifs exacts depuis la racine du depot.",
        "- Inclure a la racine du zip ``release-manifest.json`` : ``{""summary"": ""..."", ""delete"": [""chemin/relatif""], ""baseSnapshotSha256"": ""(optionnel)""}``.",
        "- Perimetre accepte : ``native/track-content-desktop/{src,tests,resources,schemas,docs,packaging,browser-runtime,renderer-runtime,build.rs}``$extraAllowed.",
        "- $cargoRule",
        "",
        "## Qualite et modularite",
        "- Checks locaux automatiques : ``cargo check --all-targets``, ``cargo clippy --all-targets -- -D warnings``, ``cargo test --bin track-content-desktop``.",
        "- Modularite : placer chaque nouvelle responsabilite dans un sous-module coherent; ne pas grossir les fichiers centraux deja lourds (``app.rs``, ``editing_studio_composition_ui.rs``, ``composition_editor.rs``, ``timeline_edit.rs``, ``storage.rs``, ``sites.rs``).",
        "- Scripts ``.ps1`` en ASCII pur uniquement."
    )
    return ($lines -join "`n") + "`n"
}

function Export-CodebaseSnapshot {
    param(
        [string]$DestPath,
        [switch]$QuietWhenUpToDate
    )

    $activeScope = Get-EffectiveScope
    $hasScope = ($activeScope.Count -gt 0)

    $includeExts = @(".rs", ".toml", ".js", ".mjs", ".ts", ".css", ".sql")
    if ($IncludeTestsInSnapshot) {
        $includeExts += @(".json", ".md")
    }

    $includePrefixes = @(
        "native/track-content-desktop/src/",
        "native/track-content-desktop/browser-runtime/src/",
        "native/track-content-desktop/renderer-runtime/"
    )
    if ($IncludeTestsInSnapshot) {
        $includePrefixes += @(
            "native/track-content-desktop/tests/",
            "native/track-content-desktop/schemas/",
            "native/track-content-desktop/packaging/"
        )
    }
    if ($IncludeTools) {
        $includePrefixes += @("tools/")
        if ($IncludeTestsInSnapshot) {
            $includePrefixes += @("tests/")
        }
    }

    $exactFiles = @(
        "native/track-content-desktop/Cargo.toml",
        "native/track-content-desktop/browser-runtime/Cargo.toml"
    )
    if ($IncludeTools) {
        $exactFiles += @("package.json")
    }

    $excludeNames = @(
        "Cargo.lock", "pnpm-lock.yaml", "package-lock.json",
        "tsconfig.tsbuildinfo", "bridge-report.md",
        "codebase-snapshot.md", "codebase-index.md", "bridge-rules.md",
        "repomix-output.xml", "repomix-output.md"
    )

    $allTracked = Get-TrackedRepoFiles -ActiveScope $activeScope

    $candidates = $allTracked | Where-Object {
        $rel = $_
        $leaf = ($rel -split "/")[-1]
        $lowerLeaf = $leaf.ToLowerInvariant()

        if ($excludeNames -contains $leaf) { return $false }
        if ($lowerLeaf -like "*.bundle.js" -or $lowerLeaf -like "*.min.js" -or $lowerLeaf -like "*.min.css" -or $lowerLeaf -like "*.map") {
            return $false
        }

        if ($exactFiles -contains $rel) { return $true }

        if ($hasScope) {
            $matched = $false
            foreach ($entry in $activeScope) {
                if (Test-MatchesScopeEntry -RelPath $rel -Entry $entry) {
                    $matched = $true
                    break
                }
            }
            if (-not $matched) { return $false }
            if (Test-IsExactScopeMatch -RelPath $rel -ScopeEntries $activeScope) {
                return $true
            }
        } else {
            if (-not $IncludeTestsInSnapshot) {
                if ($leaf -like "*.test.*" -or $leaf -like "*_test.*") { return $false }
            }
        }

        $dotIdx = $leaf.LastIndexOf(".")
        if ($dotIdx -lt 0) { return $false }
        $ext = $leaf.Substring($dotIdx).ToLowerInvariant()
        if ($includeExts -notcontains $ext) { return $false }

        if ($hasScope) { return $true }

        foreach ($pfx in $includePrefixes) {
            if ($rel.StartsWith($pfx, [System.StringComparison]::OrdinalIgnoreCase)) {
                return $true
            }
        }
        return ($rel -eq "native/track-content-desktop/build.rs")
    }

    $candidatesArr = @($candidates)
    $rulesText = Build-BridgeRulesMarkdown -ActiveScope $activeScope

    $bodySb = New-Object System.Text.StringBuilder
    $indexSb = New-Object System.Text.StringBuilder
    $fileHashMap = @{}

    [void]$indexSb.AppendLine("# Codebase Index - Track Content Desktop (Rust)")
    [void]$indexSb.AppendLine("- Total tracked source/config/test files: $($allTracked.Count)")
    [void]$indexSb.AppendLine("- Snapshot files included: $($candidatesArr.Count)")
    if ($hasScope) {
        [void]$indexSb.AppendLine("- Active scope: $($activeScope -join ', ')")
    } else {
        [void]$indexSb.AppendLine("- Active scope: full Rust Desktop (create .bridge-scope.txt or pass -Scope to narrow)")
    }
    [void]$indexSb.AppendLine("")

    foreach ($rel in $allTracked) {
        $winRel = $rel -replace "/", "\"
        $fullPath = Join-Path $ProjectRoot $winRel
        if (Test-Path -LiteralPath $fullPath -PathType Leaf) {
            $len = (Get-Item -LiteralPath $fullPath).Length
            [void]$indexSb.AppendLine("- ``$rel`` ($len B)")
            try {
                $fileHashMap[$rel] = Get-FileSha256 -FilePath $fullPath
            } catch {}
        }
    }

    foreach ($rel in $candidatesArr) {
        $winRel = $rel -replace "/", "\"
        $fullPath = Join-Path $ProjectRoot $winRel
        if (-not (Test-Path -LiteralPath $fullPath -PathType Leaf)) { continue }
        $info = Get-Item -LiteralPath $fullPath
        $isExactRequested = $hasScope -and (Test-IsExactScopeMatch -RelPath $rel -ScopeEntries $activeScope)
        if ((-not $isExactRequested) -and $info.Length -gt $MaxFileBytes) {
            [void]$bodySb.AppendLine("## ``$rel`` (skipped: $($info.Length) bytes > $MaxFileBytes)")
            [void]$bodySb.AppendLine("")
            continue
        }
        $dotIdx = $rel.LastIndexOf(".")
        $ext = if ($dotIdx -ge 0) { $rel.Substring($dotIdx).ToLowerInvariant() } else { "" }
        $lang = switch ($ext) {
            ".rs"   { "rust" }
            ".toml" { "toml" }
            ".sql"  { "sql" }
            ".json" { "json" }
            ".ts"   { "ts" }
            ".tsx"  { "tsx" }
            ".mts"  { "ts" }
            ".mjs"  { "js" }
            ".js"   { "js" }
            ".css"  { "css" }
            ".md"   { "markdown" }
            default { "text" }
        }
        [void]$bodySb.AppendLine("## ``$rel``")
        [void]$bodySb.AppendLine("")
        [void]$bodySb.AppendLine('```' + $lang)
        try {
            $content = Get-Content -LiteralPath $fullPath -Raw -Encoding UTF8
            [void]$bodySb.AppendLine($content)
        } catch {
            [void]$bodySb.AppendLine("// [unreadable file]")
        }
        [void]$bodySb.AppendLine('```')
        [void]$bodySb.AppendLine("")
    }

    $bodyText = $bodySb.ToString()
    $indexText = $indexSb.ToString()
    $newHash = Get-StringSha256 -Text ($rulesText + "`n" + $indexText + "`n" + $bodyText)
    $prevHash = ""
    if (Test-Path -LiteralPath $SnapshotHashFile -PathType Leaf) {
        $prevHash = (Get-Content -LiteralPath $SnapshotHashFile -Raw -Encoding UTF8).Trim()
    }

    $contextFolder = Split-Path -Parent $DestPath
    $indexPath = Join-Path $contextFolder "codebase-index.md"
    $rulesPath = Join-Path $contextFolder "bridge-rules.md"
    if ($newHash -eq $prevHash -and (Test-Path -LiteralPath $DestPath -PathType Leaf) -and (Test-Path -LiteralPath $indexPath -PathType Leaf) -and (Test-Path -LiteralPath $rulesPath -PathType Leaf)) {
        if (-not (Test-Path -LiteralPath $FileHashesFile -PathType Leaf)) {
            Save-SnapshotFileHashes -SnapshotSha256 $newHash -FileHashMap $fileHashMap
        }
        if (-not $QuietWhenUpToDate) {
            Write-Host "[BRIDGE] Snapshot Drive deja a jour (0 octet transfere)." -ForegroundColor DarkGray
        }
        return $false
    }

    $headerSb = New-Object System.Text.StringBuilder
    $modeLabel = if ($hasScope) { "Scoped" } else { "Rust Desktop" }
    [void]$headerSb.AppendLine("# Codebase Snapshot - Track Content ($modeLabel)")
    [void]$headerSb.AppendLine("- Generated: $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))")
    [void]$headerSb.AppendLine("- Snapshot SHA-256: ``$newHash``")
    [void]$headerSb.AppendLine("- Files included: $($candidatesArr.Count) (voir codebase-index.md pour l'arbre complet et bridge-rules.md pour les regles)")
    if ($hasScope) {
        [void]$headerSb.AppendLine("- Active scope: $($activeScope -join ', ')")
    }
    [void]$headerSb.AppendLine("")

    $finalSnapshot = $headerSb.ToString() + $bodyText
    Write-Utf8NoBom -Path $DestPath -Content $finalSnapshot
    Write-Utf8NoBom -Path $indexPath -Content $indexText
    Write-Utf8NoBom -Path $rulesPath -Content $rulesText
    Write-Utf8NoBom -Path $SnapshotHashFile -Content $newHash
    Save-SnapshotFileHashes -SnapshotSha256 $newHash -FileHashMap $fileHashMap

    $sizeMb = [Math]::Round($Utf8NoBom.GetByteCount($finalSnapshot) / 1MB, 2)
    Write-Host "[BRIDGE] Snapshot mis a jour sur Drive ($($candidatesArr.Count) fichiers, $sizeMb Mo, mode: $modeLabel)." -ForegroundColor Cyan
    return $true
}

function Invoke-BridgeCleanup {
    param($State, [int]$MaxBundles = 5, [int]$MaxFailed = 5, [int]$MaxBackups = 10)
    $removedBundles = 0
    $removedBackups = 0

    if (Test-Path -LiteralPath $BundlesDir) {
        $okNames = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)
        $otherNames = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)
        foreach ($entry in @($State.applied)) {
            if (-not $entry.bundle) { continue }
            $bName = [string]$entry.bundle
            if ($entry.status -eq "SUCCES") {
                [void]$okNames.Add($bName)
            } else {
                [void]$otherNames.Add($bName)
            }
        }
        $allZips = @(Get-ChildItem -LiteralPath $BundlesDir -Filter "*.zip" -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc -Descending)

        if ($MaxBundles -ge 0) {
            $eligibleOk = @($allZips | Where-Object { $okNames.Contains($_.Name) })
            if ($eligibleOk.Count -gt $MaxBundles) {
                foreach ($z in ($eligibleOk | Select-Object -Skip $MaxBundles)) {
                    Remove-Item -LiteralPath $z.FullName -Force -ErrorAction SilentlyContinue
                    $removedBundles++
                }
            }
        }

        if ($MaxFailed -ge 0) {
            $eligibleOther = @($allZips | Where-Object { (-not $okNames.Contains($_.Name)) -and $otherNames.Contains($_.Name) })
            if ($eligibleOther.Count -gt $MaxFailed) {
                foreach ($z in ($eligibleOther | Select-Object -Skip $MaxFailed)) {
                    Remove-Item -LiteralPath $z.FullName -Force -ErrorAction SilentlyContinue
                    $removedBundles++
                }
            }
        }
    }

    if ($MaxBackups -ge 0 -and (Test-Path -LiteralPath $BackupsRoot)) {
        $dirs = @(Get-ChildItem -LiteralPath $BackupsRoot -Directory -ErrorAction SilentlyContinue |
            Sort-Object Name -Descending)
        if ($dirs.Count -gt $MaxBackups) {
            foreach ($d in ($dirs | Select-Object -Skip $MaxBackups)) {
                Remove-Item -LiteralPath $d.FullName -Recurse -Force -ErrorAction SilentlyContinue
                $removedBackups++
            }
        }
    }

    return [PSCustomObject]@{
        RemovedBundles = $removedBundles
        RemovedBackups = $removedBackups
    }
}

function Apply-Bundle {
    param([System.IO.FileInfo]$ZipFile, [string]$BundleSha256, $State)

    $bundleName = $ZipFile.Name
    Write-Host "`n[BRIDGE] Nouveau bundle detecte : $bundleName" -ForegroundColor Cyan
    if (-not (Wait-FileReady -FilePath $ZipFile.FullName)) {
        Write-Host "[BRIDGE] Fichier verrouille, nouvelle tentative au prochain cycle." -ForegroundColor Yellow
        return $false
    }

    if (-not (Test-ZipArchiveValid -FilePath $ZipFile.FullName)) {
        Write-Host "[BRIDGE] Archive ZIP invalide ou incomplete : $bundleName (nouvelle tentative au prochain cycle)." -ForegroundColor Yellow
        return $false
    }

    $stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $safeName = [System.IO.Path]::GetFileNameWithoutExtension($bundleName)
    $tempDir = Join-Path $env:TEMP ("tc-bridge-" + [System.Guid]::NewGuid().ToString("N"))
    $backupDir = Join-Path $BackupsRoot "${stamp}_${safeName}"

    $appliedFiles = New-Object System.Collections.Generic.List[string]
    $addedFiles   = New-Object System.Collections.Generic.List[string]
    $deletedFiles = New-Object System.Collections.Generic.List[string]
    $ignoredFiles = New-Object System.Collections.Generic.List[string]
    $conflictFiles = New-Object System.Collections.Generic.List[string]
    $manifestSummary = ""
    $manifestBaseSha = ""

    try {
        New-Item -ItemType Directory -Path $tempDir -Force | Out-Null
        Expand-Archive -LiteralPath $ZipFile.FullName -DestinationPath $tempDir -Force

        $manifestPath = Join-Path $tempDir "release-manifest.json"
        $deleteList = @()
        if (Test-Path -LiteralPath $manifestPath) {
            try {
                $manifest = Get-Content -LiteralPath $manifestPath -Raw -Encoding UTF8 | ConvertFrom-Json
                if ($manifest.summary) { $manifestSummary = [string]$manifest.summary }
                if ($manifest.delete)  { $deleteList = @($manifest.delete) }
                if ($manifest.baseSnapshotSha256) { $manifestBaseSha = [string]$manifest.baseSnapshotSha256 }
            } catch {
                Write-Host "[BRIDGE] Avertissement : release-manifest.json illisible." -ForegroundColor Yellow
            }
        }

        # 0. Pre-analyse anti-conflit avant toute ecriture locale
        $snapHashes = Load-SnapshotFileHashes
        $candidateRelPaths = New-Object System.Collections.Generic.List[string]
        $seenTargets = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)

        foreach ($delRel in $deleteList) {
            if (Test-SafeRelPath -RelPath $delRel) {
                $normUnix = ($delRel -replace "\\", "/").TrimStart("/")
                if ($seenTargets.Add($normUnix)) { $candidateRelPaths.Add($normUnix) }
            }
        }
        Get-ChildItem -LiteralPath $tempDir -Recurse -File | ForEach-Object {
            $relWin = $_.FullName.Substring($tempDir.Length).TrimStart("\")
            if ($relWin -eq "release-manifest.json" -or $relWin -like "RELEASE_NOTES*.md") { return }
            if (Test-SafeRelPath -RelPath $relWin) {
                $normUnix = ($relWin -replace "\\", "/").TrimStart("/")
                if ($seenTargets.Add($normUnix)) { $candidateRelPaths.Add($normUnix) }
            }
        }

        if (-not $ForceApply) {
            foreach ($relUnix in $candidateRelPaths) {
                $localPath = Join-Path $ProjectRoot ($relUnix -replace "/", "\")
                if (Test-Path -LiteralPath $localPath -PathType Leaf) {
                    $key = $relUnix.ToLowerInvariant()
                    $currentLocalSha = Get-FileSha256 -FilePath $localPath
                    if ($snapHashes.Files.ContainsKey($key)) {
                        if ($snapHashes.Files[$key] -ine $currentLocalSha) {
                            $conflictFiles.Add("$relUnix (modifie localement apres le dernier snapshot Drive)")
                        }
                    } else {
                        # Fichier existant localement mais absent du dernier snapshot connu
                        if ($snapHashes.Files.Count -gt 0) {
                            $conflictFiles.Add("$relUnix (cree localement apres le dernier snapshot Drive)")
                        }
                    }
                }
            }
            if ($manifestBaseSha -and $snapHashes.SnapshotSha256 -and ($manifestBaseSha -ine $snapHashes.SnapshotSha256) -and ($conflictFiles.Count -eq 0)) {
                # Verifier si au moins un fichier cible a bouge ou si le manifest exige un snapshot precis
                $conflictFiles.Add("baseSnapshotSha256 obsolete ($manifestBaseSha != $($snapHashes.SnapshotSha256))")
            }
        }

        if ($conflictFiles.Count -gt 0) {
            Write-Host "[BRIDGE] CONFLIT DETECTE : $($conflictFiles.Count) fichier(s) modifie(s) localement depuis le dernier snapshot." -ForegroundColor Red
            foreach ($c in $conflictFiles) {
                Write-Host "  [CONFLIT] $c" -ForegroundColor Red
            }
            Write-Host "[BRIDGE] Aucun fichier local ecrase. Rafraichissement immediat du snapshot Drive..." -ForegroundColor Yellow
            [void](Export-CodebaseSnapshot -DestPath (Join-Path $ContextDir "codebase-snapshot.md"))

            $newList = New-Object System.Collections.Generic.List[object]
            foreach ($item in $State.applied) { $newList.Add($item) }
            $newList.Add([PSCustomObject]@{
                bundle    = $bundleName
                sha256    = $BundleSha256
                appliedAt = (Get-Date).ToString("o")
                status    = "CONFLIT DETECTE"
                backup    = ""
            })
            $State.applied = $newList.ToArray()
            Save-State -State $State

            $cleanup = Invoke-BridgeCleanup -State $State -MaxBundles $KeepBundles -MaxFailed $KeepFailedBundles -MaxBackups $KeepBackups

            $report = @(
                "# Bridge Report - Track Content Desktop",
                "",
                "- **Date :** $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))",
                "- **Bundle :** ``$bundleName`` (sha256: ``$($BundleSha256.Substring(0, 12))``)",
                "- **Statut global :** **CONFLIT DETECTE (bundle non applique)**",
                "- **Action automatique :** Aucun fichier local n'a ete ecrase. ``05_context/codebase-snapshot.md`` vient d'etre rafraichi avec l'etat local actuel.",
                "- **Suite attendue :** Regenerer un nouveau bundle base sur le snapshot a jour dans ``05_context/`` (ou relancer localement avec ``-ForceApply`` pour ecraser volontairement).",
                "- **Maintenance :** $($cleanup.RemovedBundles) bundle(s) / $($cleanup.RemovedBackups) backup(s) purges"
            )
            if ($manifestSummary) { $report += "- **Resume :** $manifestSummary" }
            $report += @("", "## Conflits detectes ($($conflictFiles.Count))", "")
            foreach ($c in $conflictFiles) { $report += "- ``$c``" }

            $reportText = ($report -join "`n") + "`n"
            Write-Utf8NoBom -Path (Join-Path $ProjectRoot "bridge-report.md") -Content $reportText
            Write-Utf8NoBom -Path (Join-Path $ReportsDir "bridge-report.md") -Content $reportText
            return $true
        }

        New-Item -ItemType Directory -Path $backupDir -Force | Out-Null

        # 1. Suppressions
        foreach ($delRel in $deleteList) {
            if (-not (Test-SafeRelPath -RelPath $delRel)) {
                $ignoredFiles.Add("DELETE:$delRel")
                continue
            }
            $normDel = ($delRel -replace "/", "\").TrimStart("\")
            $targetDel = Join-Path $ProjectRoot $normDel
            if (Test-Path -LiteralPath $targetDel -PathType Leaf) {
                $bakPath = Join-Path $backupDir $normDel
                New-Item -ItemType Directory -Path (Split-Path -Parent $bakPath) -Force | Out-Null
                Copy-Item -LiteralPath $targetDel -Destination $bakPath -Force
                Remove-Item -LiteralPath $targetDel -Force
                $deletedFiles.Add($normDel)
                Write-Host "  [DELETE] $normDel" -ForegroundColor DarkYellow
            }
        }

        # 2. Copie des fichiers
        Get-ChildItem -LiteralPath $tempDir -Recurse -File | ForEach-Object {
            $relPath = $_.FullName.Substring($tempDir.Length).TrimStart("\")
            if ($relPath -eq "release-manifest.json" -or $relPath -like "RELEASE_NOTES*.md") { return }
            if (-not (Test-SafeRelPath -RelPath $relPath)) {
                $ignoredFiles.Add($relPath)
                Write-Host "  [IGNORE] $relPath" -ForegroundColor Yellow
                return
            }
            $destPath = Join-Path $ProjectRoot $relPath
            if (Test-Path -LiteralPath $destPath -PathType Leaf) {
                $bakPath = Join-Path $backupDir $relPath
                New-Item -ItemType Directory -Path (Split-Path -Parent $bakPath) -Force | Out-Null
                Copy-Item -LiteralPath $destPath -Destination $bakPath -Force
            } else {
                $addedFiles.Add($relPath)
            }
            New-Item -ItemType Directory -Path (Split-Path -Parent $destPath) -Force | Out-Null
            Copy-Item -LiteralPath $_.FullName -Destination $destPath -Force
            $appliedFiles.Add($relPath)
            Write-Host "  [APPLY]  $relPath" -ForegroundColor Green
        }

        $meta = [PSCustomObject]@{
            bundle     = $bundleName
            sha256     = $BundleSha256
            timestamp  = (Get-Date).ToString("o")
            addedFiles = $addedFiles.ToArray()
        }
        Write-Utf8NoBom -Path (Join-Path $backupDir ".bridge-meta.json") -Content ($meta | ConvertTo-Json -Depth 4)

        # 3. Verifications ciblees (Cargo si Rust touche, pnpm si tools/tests touches ou -WithWebChecks)
        $checkStatus  = "SKIPPED"; $checkOut  = ""
        $clippyStatus = "SKIPPED"; $clippyOut = ""
        $testStatus   = "SKIPPED"; $testOut   = ""
        $tscStatus    = "SKIPPED"; $tscOut    = ""
        $lintStatus   = "SKIPPED"; $lintOut   = ""

        $allChanged = @($appliedFiles) + @($deletedFiles)
        $touchedRust = $false
        $touchedTools = $false
        foreach ($f in $allChanged) {
            if (Test-IsRustPath -RelPath $f) { $touchedRust = $true }
            if (Test-IsToolsOrWebPath -RelPath $f) { $touchedTools = $true }
        }
        $runCargo = (-not $SkipChecks) -and ($touchedRust -or (-not $touchedTools -and $allChanged.Count -gt 0))
        $runWeb   = (-not $SkipChecks) -and ($WithWebChecks -or $touchedTools)

        if ($runCargo) {
            Write-Host "[BRIDGE] cargo check --all-targets --jobs $Jobs..." -ForegroundColor Gray
            $chk = Run-ExternalCommand -FileName "cargo" -Arguments @("check", "--manifest-path", $ManifestPath, "--all-targets", "--jobs", "$Jobs")
            $checkStatus = if ($chk.ExitCode -eq 0) { "OK" } else { "ERROR (code $($chk.ExitCode))" }
            $checkOut = $chk.Output

            if ($chk.ExitCode -eq 0) {
                Write-Host "[BRIDGE] cargo clippy --all-targets --jobs $Jobs..." -ForegroundColor Gray
                $clp = Run-ExternalCommand -FileName "cargo" -Arguments @("clippy", "--manifest-path", $ManifestPath, "--all-targets", "--jobs", "$Jobs", "--", "-D", "warnings")
                $clippyStatus = if ($clp.ExitCode -eq 0) { "OK" } else { "ERROR (code $($clp.ExitCode))" }
                $clippyOut = $clp.Output

                if (-not $SkipTests) {
                    Write-Host "[BRIDGE] cargo test --bin track-content-desktop --jobs $Jobs..." -ForegroundColor Gray
                    $tst = Run-ExternalCommand -FileName "cargo" -Arguments @("test", "--manifest-path", $ManifestPath, "--bin", "track-content-desktop", "--jobs", "$Jobs", "--", "--test-threads=$Jobs")
                    $testStatus = if ($tst.ExitCode -eq 0) { "OK" } else { "ERROR (code $($tst.ExitCode))" }
                    $testOut = $tst.Output
                }
            }
        }

        if ($runWeb) {
            Write-Host "[BRIDGE] pnpm run typecheck..." -ForegroundColor Gray
            $tsc = Run-ExternalCommand -FileName "cmd.exe" -Arguments @("/c", "pnpm", "run", "typecheck")
            $tscStatus = if ($tsc.ExitCode -eq 0) { "OK" } else { "ERROR (code $($tsc.ExitCode))" }
            $tscOut = $tsc.Output

            Write-Host "[BRIDGE] pnpm run lint..." -ForegroundColor Gray
            $lnt = Run-ExternalCommand -FileName "cmd.exe" -Arguments @("/c", "pnpm", "run", "lint")
            $lintStatus = if ($lnt.ExitCode -eq 0) { "OK" } else { "ERROR (code $($lnt.ExitCode))" }
            $lintOut = $lnt.Output
        }

        # 4. Snapshot du code vers Drive
        Write-Host "[BRIDGE] Mise a jour codebase-snapshot.md sur Drive..." -ForegroundColor Gray
        [void](Export-CodebaseSnapshot -DestPath (Join-Path $ContextDir "codebase-snapshot.md"))

        # 5. Mise a jour etat + rotation
        $cargoOk = (-not $runCargo) -or (($checkStatus -eq "OK") -and ($clippyStatus -eq "OK") -and ($SkipTests -or $testStatus -eq "OK"))
        $webOk = (-not $runWeb) -or ($tscStatus -eq "OK" -and $lintStatus -eq "OK")
        $overall = if ($allChanged.Count -eq 0) {
            "AUCUN FICHIER APPLIQUE"
        } elseif ($SkipChecks) {
            "APPLIQUE (sans checks)"
        } elseif ($cargoOk -and $webOk) {
            "SUCCES"
        } else {
            "ERREURS DETECTEES"
        }

        $newList = New-Object System.Collections.Generic.List[object]
        foreach ($item in $State.applied) { $newList.Add($item) }
        $newList.Add([PSCustomObject]@{
            bundle    = $bundleName
            sha256    = $BundleSha256
            appliedAt = (Get-Date).ToString("o")
            status    = $overall
            backup    = "${stamp}_${safeName}"
        })
        $State.applied = $newList.ToArray()
        Save-State -State $State

        $cleanup = Invoke-BridgeCleanup -State $State -MaxBundles $KeepBundles -MaxFailed $KeepFailedBundles -MaxBackups $KeepBackups

        # 6. Rapport bridge-report.md
        $report = @(
            "# Bridge Report - Track Content Desktop",
            "",
            "- **Date :** $((Get-Date).ToString('yyyy-MM-dd HH:mm:ss'))",
            "- **Bundle :** ``$bundleName`` (sha256: ``$($BundleSha256.Substring(0, 12))``)",
            "- **Statut global :** **$overall**",
            "- **cargo check (--jobs $Jobs) :** $checkStatus",
            "- **cargo clippy (--jobs $Jobs) :** $clippyStatus",
            "- **cargo test (--jobs $Jobs) :** $testStatus",
            "- **pnpm typecheck :** $tscStatus",
            "- **pnpm lint :** $lintStatus",
            "- **Backup local :** ``.bridge-backups/${stamp}_${safeName}``",
            "- **Maintenance :** $($cleanup.RemovedBundles) bundle(s) / $($cleanup.RemovedBackups) backup(s) purges"
        )
        if ($manifestSummary) { $report += "- **Resume :** $manifestSummary" }
        $report += @("", "## Fichiers appliques ($($appliedFiles.Count))", "")
        foreach ($f in $appliedFiles) { $report += "- ``$f``" }
        if ($deletedFiles.Count -gt 0) {
            $report += @("", "## Fichiers supprimes ($($deletedFiles.Count))", "")
            foreach ($f in $deletedFiles) { $report += "- ``$f``" }
        }
        if ($ignoredFiles.Count -gt 0) {
            $report += @("", "## Fichiers ignores ($($ignoredFiles.Count))", "")
            foreach ($f in $ignoredFiles) { $report += "- ``$f``" }
        }
        if ($checkStatus -ne "OK" -and $checkOut)   { $report += @("", "## Sortie cargo check", "", '```text', $checkOut, '```') }
        if ($clippyStatus -ne "OK" -and $clippyOut) { $report += @("", "## Sortie cargo clippy", "", '```text', $clippyOut, '```') }
        if ($testStatus -ne "OK" -and $testOut)     { $report += @("", "## Sortie cargo test", "", '```text', $testOut, '```') }
        if ($tscStatus -ne "OK" -and $tscOut)       { $report += @("", "## Sortie pnpm typecheck", "", '```text', $tscOut, '```') }
        if ($lintStatus -ne "OK" -and $lintOut)     { $report += @("", "## Sortie pnpm lint", "", '```text', $lintOut, '```') }

        $reportText = ($report -join "`n") + "`n"
        Write-Utf8NoBom -Path (Join-Path $ProjectRoot "bridge-report.md") -Content $reportText
        Write-Utf8NoBom -Path (Join-Path $ReportsDir "bridge-report.md") -Content $reportText

        Write-Host "[BRIDGE] Termine ($overall)." -ForegroundColor $(if ($overall -eq "SUCCES") { "Green" } else { "Yellow" })
        return $true
    }
    finally {
        if (Test-Path -LiteralPath $tempDir) {
            Remove-Item -LiteralPath $tempDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

if (-not (Test-Path -LiteralPath "G:\My Drive")) {
    throw "Google Drive introuvable sur G:\My Drive. Verifie Google Drive for Desktop."
}

foreach ($d in @($BridgeDriveRoot, $BundlesDir, $ReportsDir, $ContextDir)) {
    if (-not (Test-Path -LiteralPath $d)) {
        New-Item -ItemType Directory -Path $d -Force | Out-Null
    }
}

if ($CleanOnly) {
    $res = Invoke-BridgeCleanup -State (Load-State) -MaxBundles $KeepBundles -MaxFailed $KeepFailedBundles -MaxBackups $KeepBackups
    Write-Host "[BRIDGE] Nettoyage termine : $($res.RemovedBundles) bundle(s) / $($res.RemovedBackups) backup(s)." -ForegroundColor Green
    exit 0
}

if (-not (Acquire-BridgeLock)) {
    exit 2
}

try {
    $hasPriorBaseline = Test-Path -LiteralPath $FileHashesFile -PathType Leaf
    if (-not $hasPriorBaseline) {
        # Premier demarrage sans baseline locale : publier immediatement le contexte initial
        [void](Export-CodebaseSnapshot -DestPath (Join-Path $ContextDir "codebase-snapshot.md"))
    }

    $scopeDisplay = Get-EffectiveScope
    $scopeText = if ($scopeDisplay.Count -gt 0) { $scopeDisplay -join ", " } else { "Rust Desktop complet" }
    $autoSyncLabel = if ($DisableLocalAutoSync) { "DESACTIVE" } else { "ACTIF (poll ${LocalPollSeconds}s, debounce ${DebounceSeconds}s)" }
    Write-Host "==============================================================" -ForegroundColor Cyan
    Write-Host " Track Content Auto-Bridge (Bidirectionnel Intelligent)" -ForegroundColor Cyan
    Write-Host " Projet     : $ProjectRoot" -ForegroundColor Gray
    Write-Host " Scope      : $scopeText" -ForegroundColor Gray
    Write-Host " Local->Drv : $autoSyncLabel" -ForegroundColor Gray
    Write-Host " Drv->Local : $BundlesDir (keep $KeepBundles ok / $KeepFailedBundles err)" -ForegroundColor Gray
    Write-Host " Reports    : $ReportsDir" -ForegroundColor Gray
    Write-Host " Context    : $ContextDir" -ForegroundColor Gray
    Write-Host "==============================================================" -ForegroundColor Cyan

    $didStartupExport = (-not $hasPriorBaseline)
    $lastSyncedFingerprint = ""
    $lastObservedFingerprint = ""
    $pendingChangeSince = $null
    $lastLocalPollAt = Get-Date
    $driveWasOffline = $false

    do {
        try {
            if (-not (Test-Path -LiteralPath $BridgeDriveRoot)) {
                if (-not $driveWasOffline) {
                    Write-Host "[BRIDGE][WARN] Google Drive temporairement indisponible ($BridgeDriveRoot). En attente de reconnexion..." -ForegroundColor Yellow
                    $driveWasOffline = $true
                }
                if ($Once) { break }
                Start-Sleep -Seconds $PollSeconds
                continue
            }

            if ($driveWasOffline) {
                Write-Host "[BRIDGE] Google Drive reconnecte. Reprise de la synchronisation." -ForegroundColor Green
                $driveWasOffline = $false
                foreach ($d in @($BundlesDir, $ReportsDir, $ContextDir)) {
                    if (-not (Test-Path -LiteralPath $d)) { New-Item -ItemType Directory -Path $d -Force | Out-Null }
                }
            }

            # 1. Sens Cloud -> Local (traiter d'abord les bundles entrants contre la baseline precedente pour detecter tout conflit hors-ligne)
            $state = Load-State
            $zips = @(Get-ChildItem -LiteralPath $BundlesDir -Filter "*.zip" -File -ErrorAction SilentlyContinue | Sort-Object LastWriteTimeUtc, Name)
            $bundleHandled = $false
            foreach ($zip in $zips) {
                $zipSha = ""
                try {
                    $zipSha = Get-FileSha256 -FilePath $zip.FullName
                } catch {
                    # Fichier probablement encore en cours d'ecriture par Drive
                    continue
                }
                if (-not (Test-BundleAlreadyProcessed -State $state -BundleName $zip.Name -BundleSha256 $zipSha)) {
                    $applied = Apply-Bundle -ZipFile $zip -BundleSha256 $zipSha -State $state
                    if ($applied) {
                        $bundleHandled = $true
                    }
                }
            }

            if (-not $didStartupExport) {
                # Apres avoir verifie les bundles en attente, publier l'etat local courant sur Drive si modifie
                [void](Export-CodebaseSnapshot -DestPath (Join-Path $ContextDir "codebase-snapshot.md"))
                $didStartupExport = $true
            }

            if ($bundleHandled -or -not $lastSyncedFingerprint) {
                # Aligner l'empreinte locale apres demarrage ou application de bundle pour eviter un double export
                $lastSyncedFingerprint = Get-LocalMetadataFingerprint
                $lastObservedFingerprint = $lastSyncedFingerprint
                $pendingChangeSince = $null
                $lastLocalPollAt = Get-Date
            }

            if ($Once) { break }

            # 2. Sens Local -> Cloud (detection rapide + anti-rafale / debounce + SHA-256)
            if (-not $DisableLocalAutoSync) {
                $now = Get-Date
                if ((($now - $lastLocalPollAt).TotalSeconds -ge $LocalPollSeconds) -or ($null -ne $pendingChangeSince)) {
                    $lastLocalPollAt = $now
                    $currentFp = Get-LocalMetadataFingerprint
                    if ($currentFp -ne $lastSyncedFingerprint) {
                        if ($currentFp -ne $lastObservedFingerprint) {
                            # Encore en train de bouger : reinitialiser le timer anti-rafale
                            $lastObservedFingerprint = $currentFp
                            $pendingChangeSince = $now
                        } elseif ($null -eq $pendingChangeSince) {
                            $pendingChangeSince = $now
                        } elseif (($now - $pendingChangeSince).TotalSeconds -ge $DebounceSeconds) {
                            Write-Host "[BRIDGE] Modifications locales stabilisees, mise a jour du contexte Drive..." -ForegroundColor Cyan
                            [void](Export-CodebaseSnapshot -DestPath (Join-Path $ContextDir "codebase-snapshot.md") -QuietWhenUpToDate)
                            $lastSyncedFingerprint = $currentFp
                            $lastObservedFingerprint = $currentFp
                            $pendingChangeSince = $null
                        }
                    } else {
                        # Revenu a l'etat deja synchronise (ex: edition annulee avant fin du debounce)
                        $lastObservedFingerprint = $currentFp
                        $pendingChangeSince = $null
                    }
                }
            }
        } catch {
            Write-Host "[BRIDGE][WARN] Erreur cycle : $($_.Exception.Message)" -ForegroundColor Yellow
            if ($Once) { throw }
        }

        Start-Sleep -Seconds $PollSeconds
    } while ($true)
}
finally {
    Release-BridgeLock
}
