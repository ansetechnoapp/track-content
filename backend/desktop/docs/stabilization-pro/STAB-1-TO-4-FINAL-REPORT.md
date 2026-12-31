# Rapport Final — Stabilisation Professionnelle `STAB-1` → `STAB-4`

- **Date :** 2026-12-31
- **Base :** `main` @ `814d9415` (+ 38 fichiers `code-only` Auto-Bridge + 6 ajustements protégés Phase A + correctifs Phase B)
- **Machine :** Windows · `i5-8365U` (4C/8T) · `32 486.91 MiB` RAM · `8` cœurs logiques (`100 % CPU`, zéro `--jobs 2`)
- **Statut global :** **VALIDÉ** (`Invoke-MaintenanceGate.ps1` **6/6 PASS**, Vitest **4/4**, Biome **0 erreur**, `browser-runtime` Clippy **0 warning**, build `--release` débridé **PASS**) — **1 réserve suivie documentée** (`cliInspect` headless `2 722–5 088 ms` vs cible `< 2 000 ms`, voir §3).
- **Contraintes respectées :** 0 `cargo fmt` global, `scripts/bridge-watch.ps1` intact (diff vide), 0 commit Git, 0 dépense, 0 secret exposé.

---

## 1. Phase A Résiduelle — 6 Ajustements Protégés Appliqués

| # | Fichier(s) | Modifications appliquées |
| :-: | :--- | :--- |
| 1.1 | `backend/desktop/Cargo.toml`, `backend/desktop/crates/tc-studio/Cargo.toml` | Retrait des 5 `= "allow"` anti-bugs (`if_same_then_else`, `drop_non_drop`, `neg_cmp_op_on_partial_ord`, `assertions_on_constants`, `unnecessary_unwrap`) ; ajout de `chacha20poly1305 = "=0.10.1"` (workspace + `tc-studio`). |
| 1.2 | `backend/desktop/src/editing_studio/asset_vault/b2_backup.rs`, `mod.rs` | Format AEAD `TCB2ENC1 (8) \|\| nonce OsRng (12) \|\| ciphertext + Poly1305 tag (16)` ; `encrypt_backup_bytes` / `decrypt_backup_bytes` ; `backup_sqlite_from_conn_with_key` (supprime le `.sqlite` en clair avant hash `sha256`/`sha1`, extension `.sqlite.tcenc`, `Content-Type: application/octet-stream` à l'upload) ; câblé dans `vault_backup_sqlite` sur `keyring::resolve_b2_backup_key()` + `decode_b2_backup_key` (champ JSON `"encrypted"`). Sans clé configurée : comportement existant 100 % rétrocompatible. **2 nouveaux tests unitaires verts** (roundtrip + rejet octet altéré / mauvaise clé / magic / troncature + snapshot SQLite chiffré). |
| 1.3 | `backend/desktop/browser-runtime/Cargo.toml` | Dépendances épinglées aux versions exactes de `browser-runtime/Cargo.lock` (`serde = "=1.0.229"`, `serde_json = "=1.0.151"`, `uuid = { version = "=1.26.1", features = ["v4"] }`) + ajout `[lints.clippy]` aligné sur le workspace principal (sans les 5 anti-bugs). |
| 1.4 | `backend/desktop/rustfmt.toml` | Création minimale diff-only (`edition = "2024"`, `max_width = 100`, `newline_style = "Unix"`). Aucun `cargo fmt` global exécuté. |
| 1.5 | `frontend/desktop-ui/package.json`, `pnpm-lock.yaml`, `biome.json` | Installation `pnpm add -D --ignore-workspace vitest @biomejs/biome` (`vitest ^5.1.2`, `@biomejs/biome ^2.6.12`) + scripts `"test": "vitest run"` et `"lint:ts": "biome check"`. Migration de `biome.json` vers le schéma **v2.6.12** (`files.includes` avec négations `!`, `linter.rules.preset: "recommended"`, `noExplicitAny: "error"`, `formatter.enabled: false` et `assist.enabled: false` pour éviter tout reformatage de masse). |
| 1.6 | `.github/workflows/ci.yml` | `rust-checks` : `cargo test --workspace --tests` (supprime le doublon `track-content-desktop-agent-update`), ajout des étapes `pnpm test` et `pnpm run lint:ts` ; nouveau job Linux `security-audit` (`ubuntu-latest`, coeff. `1×`, `continue-on-error: true` — mode avertissement pour ne pas bloquer le push sur les `33 high + 1 critical` transitives racine `eslint`/`svgo` — avec `pnpm audit --audit-level=high` racine + `pnpm audit --audit-level=high --ignore-workspace` isolé sur `frontend/desktop-ui/pnpm-lock.yaml`, et `taiki-e/install-action@cargo-audit` sur `backend/desktop/Cargo.lock` et `browser-runtime/Cargo.lock`). |

---

## 2. Résultats Phase B — Porte de Maintenance (6/6 PASS), Clippy & Frontend

### 2.1 `Invoke-MaintenanceGate.ps1` (exit `0`, 8/8 cœurs logiques)

| Gate | Statut | Durée | Détail mesuré |
| :--- | :---: | ---: | :--- |
| 1. Workspace Hygiene | **PASS** | `6.6s` | Aucun artefact résiduel, tous les `.ps1` en ASCII pur. |
| 2. Modularity Budget | **PASS** | `0.8s` | `Rust >200KB: 0` \| `Rust 100-200KB: 14` (hors `50` fichiers de test purs) \| `UI v2 >45KB: 0`. |
| 3. Cargo Check | **PASS** | `0.0s` | `0` erreur (`--workspace --bins --tests`), prouvé par Clippy. |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | `61.5s` | `0` warning / `0` erreur (`--workspace --bins --tests`) **avec les 5 lints anti-bugs réactivés**. |
| 5. Cargo Test (`--workspace --tests`) | **PASS** | `1 169.7s`* | **5 suites** (doublon `469`/`471` `agent-update` supprimé !) : `319` (`42.49s`) \| `150` + `1 ignored` (`67.84s`) \| `1 397` (`379.55s`) \| `471` + `2 ignored` (`58.52s`) \| `7` (`29.44s`) — **Total : `2 344 passed; 0 failed; 3 ignored`**. |
| 6. UI v2 (`pnpm check` & `build`) | **PASS** | `128.0s` | `0` erreur `svelte-check` (**`check: 76.5s`, `build: 51.3s`**), `entry: 92.7 KB` (limite `205 KB`), `largest: 183.2 KB`, `total: 3 148 KB`, `150` assets. |

*\*Note d'exécution :* `1 169.7s` en Gate 5 inclut la recompilation/relink complet des binaires de test après modification de `tc-core` et ajout de `chacha20poly1305` (temps d'exécution pur des 5 suites : `577.84s`, contre `410.34s` pour 6 suites avec doublon sur machine moins chargée ; **le 2e binaire `track-content-desktop-agent-update` de 88,3 Mio et ses 471 tests en doublon sont définitivement supprimés**). En fin de run (`exit 0`), `WriteAllText` a rencontré une `IOException` transitoire Windows (`user-mapped section open`) sur `docs/maintenance-gate-report.md` ; le rapport a été réécrit mot pour mot depuis la sortie de la tâche et recopié vers `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`.

### 2.2 `browser-runtime` Clippy (`-D warnings`)
- `cargo clippy --manifest-path backend/desktop/browser-runtime/Cargo.toml -- -D warnings` → **EXIT `0`** (`37.77s`, `0` warning/erreur).

### 2.3 Frontend (`Vitest` & `Biome`)
- **`pnpm --dir frontend/desktop-ui check`** : `0` erreur, `0` warning (`72.9s` à la passe initiale ; `76.5s` dans Gate 6).
- **`pnpm --dir frontend/desktop-ui test`** (`vitest v5.1.2`, après fix `layerStyles.ts`) : **4/4 fichiers, 11/11 tests PASS** en **`1.53s`** (`dragEntity.test.ts` 3, `stageEval.test.ts` 3, `motionPatterns.test.ts` 3, `imageSequencer.test.ts` 2).
- **`pnpm --dir frontend/desktop-ui run lint:ts`** (`biome v2.6.12`, `--reporter=summary`) : **EXIT `0`**, `190` fichiers vérifiés en **`632ms`** — **`0` erreur** (`137` warnings hérités non bloquants, `21` infos). Les **4 erreurs bloquantes** détectées (`lint/suspicious/useIterableCallbackReturn` dans `src/lib/scene-engine/layerStyles.ts:190,198,199,200`) ont été corrigées par mise en bloc `{ ... }`.
- **`pnpm --dir frontend/desktop-ui build`** : **PASS** (`48.1s` initial, `51.3s` dans Gate 6) ; `backend/desktop/resources/motion-runtimes/tc-scene-engine.js` régénéré (`97 366` octets, diff `1 insertion / 1 deletion`).

### 2.4 Occurrences exactes corrigées (7 lints anti-bugs + 1 erreur compilation Cloud)

| Crate | Fichier : ligne | Règle | Correction |
| :--- | :--- | :--- | :--- |
| `tc-studio` | `src/editing_studio/composition.rs:1654` | `clippy::drop_non_drop` | Suppression de `drop(add_legacy_track);` (NLL libère l'emprunt). |
| `tc-studio` | `src/editing_studio/native_playback/metering.rs:185` | `clippy::neg_cmp_op_on_partial_ord` | `!(energy > 0.0)` → `energy.is_nan() || energy <= 0.0` (sémantique NaN identique). |
| `tc-studio` | `src/editing_studio/native_playback/metering.rs:792` | `clippy::neg_cmp_op_on_partial_ord` | `!(denominator > 1e-12)` → `denominator.is_nan() || denominator <= 1e-12`. |
| `tc-studio` | `src/editing_studio/storyboard/mod.rs:996` | `clippy::if_same_then_else` | Fusion des deux branches identiques avec `\|\|`. |
| `tc-studio` | `src/connections_hub/tests.rs:411` | `clippy::assertions_on_constants` | `const { assert!(PKCE_LOOPBACK_TIMEOUT_SECS < 180); };` (contrôle à la compilation). |
| `tc-agent-cli` | `src/agent_registry/suggest.rs:230` | `clippy::drop_non_drop` | Suppression de `drop(add_score);`. |
| `track-content-desktop` | `src/ui_bridge/studio_timeline_ops.rs:199` | `clippy::if_same_then_else` | Fusion des deux branches identiques `moving_into_fresh_track \|\| (...)`. |
| `track-content-desktop` | `src/ui_bridge/mod.rs:606` | Compilation (non-ASCII dans `br#"..."#`) | Conversion en `r#"..."#.as_bytes()` (`0` autre occurrence dans `src/`). |

*(Vérifié : `assertions_on_constants`, `unnecessary_unwrap`, `if_same_then_else`, `drop_non_drop`, `neg_cmp_op_on_partial_ord` sont tous actifs sous `-D warnings` avec **0 occurrence restante**.)*

---

## 3. Baseline Performance, `cliInspect` & Build `--release` Débridé

### 3.1 `Capture-PerfBaseline.ps1 -Samples 3 -IncludeCliInspect`
- Note CLI : le switch réel du script est `-IncludeCliInspect` (pas `-Inspect`).
- **EXIT `0`**, **aucune erreur `-Extension`**, écrit dans `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\perf-baseline.json` (`2026-12-31T05:27:37+01:00`, `10.72s`).
- **`debugExeKb` :** `97 721.5` (`95.43 MiB`)
- **`releaseExeKb` :** **`71 679.5` (`70.00 MiB`)** (était `null`)
- **`sqliteDbKb` :** `28 420` (`27.75 MiB`)
- **`uiDist` :** `entry 92.7 KB`, `largest 183.18 KB`, `total 3 148.04 KB`, `150` assets
- **`rustSourceTop12` :** calculé sans erreur (`dossiers.rs` `177.87 KB`, `text_audio.rs` `170.07 KB`, `composition.rs` `150.39 KB`, ...).
- **`appRunning` :** `false` (prérequis runbook respecté), donc `cliInspect: null` dans le JSON.

### 3.2 Mesure directe headless `desktop inspect --depth summary` (binaire `release`, stdout redirigé)
- Run initial (`task-254`) : `exit=0`, **`5 087.9 ms`**, `38 710` octets JSON valide (`protocol: track-content-desktop-inspect.v1`, `running: false`, `stderrBytes: 0`).
- Runs à chaud suivants : **`3 262.6 ms`**, puis **`2 722.2 ms`** (`exit=0`, `38 710` octets, `domains=window,studio,timeline,audio,review,browser,drive,scripts,dossiers,settings`, `25 available_actions`, `25 blocked_actions`).
- Sans redirection stdout (pipe PowerShell sur `windows_subsystem = "windows"`) : `1 845.3 ms` (release) / `3 339.2 ms` (debug).
- **Réserve honnête à suivre :** la latence headless redirigée à chaud (`2 722–3 263 ms`, pic froid `5 088 ms`) passe sous le timeout de `5 s` une fois chaude mais **reste au-dessus de la cible `< 2 000 ms`**, car `--depth summary` évalue encore les **10 domaines** et sérialise `38.7 Ko` JSON. Action future ciblée : restreindre les domaines par défaut en `summary` ou mettre en cache `load_skill_catalogs()` / `google_drive::detect_environment()`.

### 3.3 Build `--release` débridé (`STAB-4`)
- Commande : `cargo build --manifest-path backend/desktop/Cargo.toml --release --bin track-content-desktop` avec `CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16`, `CARGO_PROFILE_RELEASE_LTO=off`, `CARGO_PROFILE_RELEASE_INCREMENTAL=true`, `CARGO_INCREMENTAL=1`.
- **EXIT `0`** en **`1 149.8s`** (`19m 08s` Cargo).
- Binaire : `backend/desktop/target/release/track-content-desktop.exe` (**`70.00 MiB`** / `71 679.5 KB`, `strip = true`).

---

## 4. État Git & Contrôles Finaux

- **Branche :** `main...github/main` (0 commit créé).
- **`scripts/bridge-watch.ps1` :** `git diff` vide (intact).
- **`backend/desktop/resources/motion-runtimes/tc-scene-engine.js` :** `1 insertion / 1 deletion` (suite au fix `layerStyles.ts`).
- **Arborescence `frontend/desktop-ui/dist/` :** synchronisée avec le dernier `pnpm build` (150 assets, `entry: 92.7 KB`).
- **Anti-priorités respectées :** 0 migration `tokio`, 0 déplacement physique `src/` → `crates/tc-*`, 0 `cargo fmt` global.
