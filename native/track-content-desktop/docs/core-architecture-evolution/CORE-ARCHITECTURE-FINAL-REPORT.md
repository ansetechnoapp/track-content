VERDICT: CLOS_VERTE
PHASE_1_SOCLE: PASS
PHASE_2_PERF3: PASS
HORODATAGE: 2026-12-21 01:01:00

## 1. Porte Qualité Unifiée (Invoke-MaintenanceGate.ps1)
- Date du rapport : 2026-12-21 00:39:46 (lu dans `docs/maintenance-gate-report.md`)
- Statut global : PASS (FAIL: 0, WARN: 0)
- Durée totale : 612,3 s
- Vérifications préalables : `$CargoTargets = @("--workspace", "--bins", "--tests")` présent ; **0 octet non-ASCII** dans `Invoke-MaintenanceGate.ps1` ; jobs = 8 (100 % des cœurs logiques, défaut du script).

| Porte | Statut | Durée | Résumé |
|---|---|---|---|
| 1. Workspace Hygiene | PASS | 3,2 s | Aucun artefact résiduel ; .ps1 ASCII |
| 2. Modularity Budget | PASS | 0,3 s | Rust > 200 KB : 0 ; Rust 100–200 KB : 15 ; UI v2 > 45 KB : 0 |
| 3. Cargo Check | PASS | 0,0 s | 0 erreur de compilation (preuve par le passage clippy) |
| 4. Cargo Clippy (-D warnings) | PASS | 91,8 s | 0 warning/erreur (`--workspace --bins --tests`) |
| 5. Cargo Test | PASS | 427,6 s | 0 échec (voir section 2) |
| 6. UI v2 (pnpm check & build) | PASS | 89,4 s | 0 erreur svelte-check ; entrée 76,3 KB (limite 205 KB) |

La première exécution de la porte était en FAIL sur Gate 5 (5 tests en échec : `zero_isolated_tools_contract`, `worker_script_exists_in_repo`, `fable_css_wave_card_…`, `automatic_preview_defaults_…`, `preview_range_accepts_180_seconds_…`) ; corrigés à la racine (voir section 5), puis porte relancée en PASS.

## 2. Compteurs de Tests & Builds
- `browser-runtime` (`protocol_version: 10`) : non re-exécuté dans cette passe (aucune modification de `browser-runtime/`). `runtime/cef/154.0.34/runtime.json` : `protocol_version: 10`, `completedAt: 2026-12-20T05:48:43.551Z` ; hashes de `track-content-browser.dll`, `track-content-browser.exe` et `libcef.dll` vérifiés identiques au manifeste.
- `cargo clippy --workspace --bins --tests -- -D warnings` : code `0` (durée `91,8` s).
- `cargo test --workspace --bins --tests` (via la porte) : total **2098 passed**, **0 failed**, **5 ignored** — détail par binaire : 265 / 121 (1 ignored) / 1029 / 338 (2 ignored) / 338 (2 ignored) / 7.
- `pnpm check` : `0` erreur ; `pnpm build` : chunk d'entrée **76,3 KB** (limite 205 KB, `largest: 155,8 KB`), **124** assets, total `2376,2 KB`.
- Binaires :
  - `target/debug/track-content-desktop.exe` : `80 597 504` o (≈ 78 708 KB), mtime `2026-12-21 00:44:58`.
  - `target/release/track-content-desktop.exe` : `59 032 576` o (≈ 57 648 KB), mtime `2026-12-21 00:56:46`. Compilé avec `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_INCREMENTAL=true` (règle `CLAUDE.md`, hors packaging final).

## 3. Sorties Exactes des 4 Smoke Tests CLI (release, hors-ligne)
Exécution via `Start-Process` (binaire en sous-système GUI : stdout redirigé vers fichiers). Les 4 sorties ont le code retour `0`.

1. `--compact browser cdp` : code `0`, 2 039 o. Surfaces : `canvas_renderer`, `editing_studio` (`connection_status: browser_not_started`), `chrome_sites` (`connection_status: runtime_protocol_mismatch`, voir section 4). **0 surface `hyperframes_studio`.**
2. `--compact benchmark tech-watch list` : code `0`, sortie `{"items":[]}`.
3. `--compact agent search "veille tech" --limit 5` : code `0`, 6 683 o ; `total_matches: 24` ; facettes `surface: {cli: 24}`.
4. `--compact editing-studio media proxies status` : code `0`, 365 o ; `enabled: false`, `items: []`, `totalVideoCount: 0`, `failedCount: 0`.

## 4. Comparatif Perf Baseline (Avant vs Après)
- `perf-baseline.json` horodaté : `2026-12-21T01:00:09+01:00` (écrit directement dans `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json`, aucune copie nécessaire).
- Paramètres : `sampleCount: 3`, `intervalSeconds: 2`, `appRunning: false`, `sampleErrors: []`.
- `cliInspect` : **`null`** — l'inspection CLI conditionnelle n'a pas été produite car l'application n'était pas en cours d'exécution.
- Chunk d'entrée UI v2 : `334.6 KB` (référence du runbook) → **`76.3 KB`** mesuré (limite 205 KB).
- Runtime CEF : `runtime.json` sur disque = `protocol_version 10` (DLL conforme au manifeste). **Écart observé :** `browser cdp` rapporte `protocol_version 9` et `runtime_protocol_mismatch` pour `chrome_sites`, car ce statut relit un `session.json` persistant du profil utilisateur (`~/.track-content/TrackContent/Desktop/cef-browser/profile/session.json`) écrit par une session antérieure. Cet état de profil n'a pas été modifié ; il ne provient ni du binaire ni du runtime.
- Legacy supprimé : `renderer-runtime/` et `packaging/hyperframes-runtime/` absents du disque (vérifié). Le gain `-790 KB` PixiJS n'a pas été re-mesuré dans cette passe.

## 5. Correctifs Appliqués Pendant la Clôture
Fichiers modifiés par cette passe (les autres modifications non commitées du dépôt proviennent du split en crates déjà présent) :

- `crates/tc-core/src/lib.rs` (2 068 o) : `workspace_root()` renvoie désormais un chemin normalisé lexicalement (fonction `normalize_lexically` ajoutée). Cause racine : `CARGO_MANIFEST_DIR/../..` non normalisé faisait échouer tout `.parent()` lexical.
- `crates/tc-core/src/agent_runtime_contract.rs` (755 o) : constantes de preview restaurées à leurs valeurs commitées dans `src/agent_runtime/contract.rs` (HEAD) : `STUDIO_PREVIEW_AUTO_DURATION_US = 180_000_000`, `STUDIO_PREVIEW_AUTO_THRESHOLD_US = 600_000_000`, `STUDIO_PREVIEW_MAX_RANGE_US = 180_000_000` (valeurs 30 s / 60 s / 120 s du fichier non suivi étaient une régression).
- `src/worktree_runtime.rs` (18 566 o) : `manifest_root()` renvoie la racine du dépôt (`workspace_root().parent().parent()`), comme avant le split ; corrige la recherche de `templates-hub/` et `.git`.
- `src/editing_studio/subject_mask.rs` (15 514 o) : `repo_root_candidates()` ajoute la racine du dépôt (contient `tools/`), corrige `worker_script_exists_in_repo`.
- `src/agent_registry/tests.rs` (28 559 o) : modifié puis restauré à l'identique — aucun changement net.

## 6. Contrôle Garde-fous
- `src/storage/mod.rs` : `146 804` o ; **0 ligne de diff vs HEAD** (contenu inchangé). Le runbook indiquait `146 818` o : écart de 14 o constaté, contenu identique à HEAD.
- Voice Studio AV1/AV2 : intact (aucun fichier touché par cette passe).
- `#[allow(dead_code)]` ajoutés : `0`.
- `std::process::Command::new` bruts ajoutés : `0`.
- Fichiers Rust > 200 KB : `0` ; Fichiers UI v2 > 45 KB : `0`.
- `browser-runtime/` : non modifié par cette passe.

## 7. Blocages Exacts (uniquement si VERDICT = BLOQUE_SUR_ERREUR)
Non applicable — `VERDICT: CLOS_VERTE`. Point de vigilance non bloquant : l'identité `protocol_version 9` lue depuis `session.json` (section 4).
