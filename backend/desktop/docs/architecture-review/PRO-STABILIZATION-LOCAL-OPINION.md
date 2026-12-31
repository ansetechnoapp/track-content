# Contre-Analyse Locale — Audit Qualité & Stabilisation Tier-1

- **Date :** 2026-12-30 · **Poste :** Windows (`i5-8365U` 4C/8T, 32 Gio RAM, 149,5 Gio libres sur `C:`)
- **Base :** `main` @ `814d941513d09ea0fbc70b769b81ff99ba06d8a4` (`[lu] git rev-parse HEAD`)
- **Fichiers suivis :** **4 675** dépôt entier (`1 592` `backend/desktop/`, `575` `frontend/desktop-ui/`) — et non `1 957` (`[lu] git ls-files`).
- **Mode :** **LECTURE SEULE STRICTE** — 0 fichier existant modifié, 0 `cargo`/`pnpm` exécuté, 0 commit, 0 secret affiché.
- **Balises :** `[lu]` = lu dans le fichier/disque/Git ; `[déduit]` = inférence sans build/test.

---

## 0. Verdict global franc & contre-notation sur 100

**Ma note : `66 / 100`** (barème Big Tech / NLE Pro ; ~`83 / 100` barème startup/solo), soit **-4 pts sous les `70 / 100` du Cloud**.

**4 affirmations Cloud réfutées (`[lu]`) :**
1. *« Pas de `.github/workflows/` »* → **FAUX.** `.github/workflows/ci.yml` (132 L, 4 786 B) existe sur `github/main` (`changes`, `hygiene`, `node-checks` et `rust-checks` sur `windows-latest`, FFmpeg, Pillow, `rust-cache@v2`).
2. *« Versions Cargo strictement épinglées (`=x.y.z`) »* → **PARTIELLEMENT FAUX.** Vrai dans `backend/desktop/Cargo.toml:16-42`, **faux** dans `backend/desktop/browser-runtime/Cargo.toml:16-17,21` (`serde = "1"`, `serde_json = "1"`, `uuid = "1"`), workspace isolé **sans `[lints]`**.
3. *« Pas de `.unwrap()` nus hors tests dans `src/ui_bridge/` »* → **FAUX.** `src/ui_bridge/studio_rhythm.rs:234` fait `*composition = editor.active.unwrap();`.
4. *« `unsafe` confiné aux 8 fichiers listés »* → **INCOMPLET.** Toujours OS/Win32 (0 `unsafe` métier pur), mais aussi dans `src/agent_cli/editing_studio/script_visuals.rs:1953`, `src/dispatch_supervisor/disk_guard.rs:96`, `src/sites/flow_browser/{embed,media_import,windows}.rs` et 9 fichiers `browser-runtime/src/`.

**Manques majeurs du Cloud (`[lu]`) :** rétrogradation `busy_timeout` SQLite (10 s → 2 s / 250 ms) dans 12 stores ; doublon `469` tests causé par `track-content-desktop-agent-update` (pas `#[path]`) ; **0 `std::panic::set_hook`** et 63 `eprintln!` perdus sous `windows_subsystem = "windows"` ; spawn illimité de threads dans `ui_bridge/mod.rs:556-579` ; ~10 ouvertures SQLite dans `inspect_headless.rs` + bug `-Extension` dans `Capture-PerfBaseline.ps1:276`.

**Forces entreprise confirmées (`[lu]`) :** `0 as any`, `0 @ts-ignore`, `0 @ts-expect-error` (419 fichiers UI : `238 .svelte`, `152 .ts` dont `51 .svelte.ts`, `29 .css`, max `41,29 KiB`) ; `134` schémas JSON v1 ; garde AST `tests/no_unprotected_commands.rs` ; `agent-control/core.mjs` fail-closed (`PROJECT_CONTEXT_POLICY`, lecture dynamique `PROTOCOL_VERSION` L76) ; isolation CEF + `orphan_watchdog.rs`.

---

## 1. Angles morts & vrais risques de stabilité trouvés dans le code

### 1.1 Contention SQLite silencieuse — critique (`[lu]`)
`crates/tc-core/src/sqlite_pragmas.rs:3-4` documente la rétrogradation `busy_timeout (10 s -> 2 s)`, mais **seuls 4 stores** l'appellent (`active_planner/store.rs:218`, `agent_runtime/store.rs:79`, `autopilot/store.rs:68`, `dispatch_supervisor/store.rs:82`).
- **10 stores** ouvrent `Database::open()` (`10 s`, `storage/mod.rs:279`) puis **écrasent le timeout sur `track-content.db`** :
  - `src/sites/bookmarks.rs:189` → **`250 ms`** (échec `SQLITE_BUSY` probable sous écriture CLI).
  - `assisted_generation/store.rs:176`, `capability_lab/store.rs:65`, `channel_analytics/store.rs:128`, `channel_plan/store.rs:130`, `creators_radar/store.rs:133`, `editing_studio/storyboard/store.rs:69`, `niche_forge/store.rs:133`, `vision_missions/store.rs:195`, `workspace_hub/store.rs:150` → **`2 s`**.
- **2 bases séparées** à `2 s` : `local_chat/store.rs:231` et **`workspace_leases/store.rs:88,92`** (`PRAGMA busy_timeout = 2000`, autorité des baux de co-édition).

### 1.2 Panics réels en production (`[lu]`)
Sur `3 292` `.unwrap()` / `955` `.expect(` bruts hors `*test*.rs`, l'essentiel est dans `#[cfg(test)]` ou des faux positifs (`capcut_chronologies.rs` est un module de test sans attribut interne ; `agent_cli/{niche_forge,active_planner}.rs` appellent `parsed.expect(0)?` qui renvoie `Result`). Risques réels vérifiés :
- `src/editing_studio/store.rs:720-721` : `item["comment_id"].as_str().unwrap()`, `item["revision"].as_u64().unwrap()`.
- `src/editing_studio/store.rs:955` : `result.verification_frame_index.unwrap()` (invariant implicite à 12 L d'écart).
- `src/ui_bridge/studio_rhythm.rs:234` : `*composition = editor.active.unwrap();`.
- `src/editing_studio/peak_profile.rs:108-109,115,282` : `try_into().unwrap()` (`chunks_exact(4)` l'élimine).
- `src/editing_studio/voice_studio/oralizer.rs:48,80,114,145` et `browser-runtime/src/orphan_watchdog.rs:218,221,232,235` : `.expect(...)` sur invariants internes.
- `src/editing_studio/native_playback/` : 39 `.unwrap()/.expect(` bruts (tests inclus) ; bon point : `engine.rs:29-30` borne `MAX_PREVIEW_VIDEO_DECODERS = 8` et `MAX_AUDIO_SEGMENT_BYTES = 10 Mio`.

### 1.3 Concurrence, observabilité aveugle & bugs scripts (`[lu]`)
- **Threads non bornés :** `src/ui_bridge/mod.rs:556-579` fait `thread::Builder::new().name("ui-v2-bridge-conn").spawn(...)` par connexion TCP sans sémaphore (`read_timeout = 5 s`, `write_timeout = 15 s` L596-597, upload `60 s` L977). Avec `46` `reqwest::blocking` dans `24` fichiers, une rafale saturée peut exploser les threads OS (`[déduit]`).
- **Crash silencieux GUI :** `src/main.rs:2` (`windows_subsystem = "windows"`), **0** `std::panic::set_hook`, `63` `eprintln!` muets sans console.
- **Branche CLI dupliquée :** `src/desktop_main.rs:180-189` duplique `[command, action, path, flag]` et `[command, action, flag, path]` vers `sites::submit_and_execute_file(path)?`.
- **Bug `Capture-PerfBaseline.ps1:276` :** appelle `Get-TopFiles ... -Extension ".rs"`, paramètre absent de sa signature (L31-37). (Divergence à vérifier : `perf-baseline.json` contient pourtant `rustSourceTop12`, `[déduit]` script modifié ou exécuté autrement.)

### 1.4 Frontend Svelte 5, `{@html}` & `agent-control` (`[lu]`)
- **Listeners sans `removeEventListener` appairé :** `dragEntity.ts` (3/0), `ipc.ts` (1/0), `codeMotionFrame.ts` (1/0), `studioLiveSync.svelte.ts` (2/0 — singleton module, bénin), `tooltip.ts` (3/0). `setInterval`/`clearInterval` équilibrés (`17/18`).
- **6 `{@html}` / `.innerHTML` :** `Icon.svelte:144` (interne), `MotionStageAtmosphereOverlay.svelte:100` (`backdrop.html`), `codeMotionFrame.ts:24,29` (iframe CSP stricte mais `script-src 'unsafe-inline'`), `stageDom.ts:38,55` (Shadow DOM `widget.html`). Origine de `backdrop.html`/`widget.html` à auditer (`[déduit]`).
- `215` `$effect(` (115 fichiers), `41` `JSON.parse` (19 fichiers), `2` `catch {}` vides UI, **`0`** dans `agent-control/*.mjs`.

---

## 2. Audit Clippy (19 lints) & Dead Code (**33**, pas 27)

### 2.1 Les 19 lints de `backend/desktop/Cargo.toml:45-64` (`[lu]`)
Le code contient déjà **76 `#[allow(clippy::...)]` locaux** : `55 too_many_arguments`, `13 type_complexity`, `6 large_enum_variant`, `1 result_large_err`, `1 zombie_processes` (`browser_job.rs:265`, légitime sur la sonde `__browser_job_probe`).

| Groupe | Lints | Action | Preuve / raison |
| :--- | :--- | :--- | :--- |
| **Anti-bugs (STAB-2)** | `if_same_then_else`, `drop_non_drop`, `neg_cmp_op_on_partial_ord`, `assertions_on_constants`, `unnecessary_unwrap` | **Réactiver globalement** | Aucune excuse globale. Spot-check : `0 assert!(true/false)`, `0` `if/else` simples identiques ; corriger `desktop_main.rs:180-189` et vérifier `dossiers.rs:4103` (`!(a < b)` dans les 386 matches bruts mêlant macros/formatages). Volume exact à mesurer en Phase B (`[déduit]`). |
| **Hygiène sûre (STAB-2/3)** | `manual_clamp`, `redundant_locals`, `format_in_format_args`, `cloned_ref_to_slice_refs`, `while_let_loop`, `question_mark`, `nonminimal_bool`, `only_used_in_recursion` | **Réactiver par lots** | Diff mécanique faible, coût réel inconnu sans exécuter `clippy` (`[déduit]`). |
| **Style / churn** | `too_many_arguments` (55 locaux), `type_complexity` (13), `field_reassign_with_default`, `wrong_self_convention`, `needless_range_loop`, `enum_variant_names` | **Garder permis** | Gain stabilité nul, churn massif sur constructeurs SQLite/Win32/RPC (`[déduit]`). |

*Oubli `[lu]` :* `browser-runtime/Cargo.toml` n'a pas de `[lints]` ; `0 todo!()` / `0 unimplemented!()` dans `src/`.

### 2.2 Les **33** `allow(dead_code)` (`27` `src/` + `6` `browser-runtime/src/`, `[lu]`)
- **`browser-runtime/src/protocol.rs` (5 : L6, 24, 29, 72, 173)** → **CONSERVER.** Contrat partagé compilé dans Desktop et CEF.
- **APIs `revision-guarded` (3)** → **CÂBLER / TESTER, NE PAS SUPPRIMER** : `storage/mod.rs:1433` (`save_operation_record_at_revision`), `:1788` (`save_operation_and_artifacts_at_revision`, *« current callers use unguarded batch writes »*), `storage/project_revisions.rs:73` (`save_project_revision_and_operation_for_tool`). Vraie dette d'intégrité concurrente.
- **`src/dynamic_text_cli_support.rs:1`** (`#![allow(dead_code)]`, 1 033 L) → **Retirer le `#![allow]` global** et purger les seuls symboles morts (`[déduit]`).
- **24 autres ciblés** (`worker.rs:624,637,643`, `editing_studio/` 13, `editor_ops_part2.rs` 5, `sites/flow_browser.rs:573`, `ui_bridge/studio_data.rs:1254`, `native_window_guard.rs:229`) → **Supprimer ou passer en `#[cfg(test)]`** (ex. `MediaInspectionError::{kind,with_context,with_suffix}`, `[déduit]`).

---

## 3. Diagnostic Gate `612.9s`, doublon `469` tests, UI & timeout `cliInspect`

### 3.1 Les 6 suites & vraie cause du doublon `469`
**Le Cloud se trompe sur la cause.** Ce n'est pas `#[path]` dans `crates/tc-*`, c'est **`track-content-desktop-agent-update`** (`src/agent_update.rs:4` = `include!("desktop_main.rs");`), recompilé et exécuté malgré `Cargo.toml:84` (`test = false`) et le commentaire erroné d'`Invoke-MaintenanceGate.ps1:14-16` :

| Binaire `target/debug/deps/` (`[lu]`) | Taille | Horodatage | Résultat `maintenance-gate-report.md:14` | Attribution |
| :--- | ---: | :--- | :--- | :--- |
| `tc_core-43a2f019f59c4502.exe` | 15,4 Mio | 18:32:01 | `145 passed; 1 ignored` (29,81 s) | `[déduit]` `#[ignore]` `migration/mod.rs:345` |
| `tc_studio-2a9e20a6c57ca96f.exe` | 75,7 Mio | 18:39:05 | `1393 passed; 0 ignored` (251,97 s) | `[déduit]` plus grosse crate |
| `tc_agent_cli-8313ee7040158478.exe` | 53,4 Mio | 18:39:39 | `318 passed; 0 ignored` (18,85 s) | `[déduit]` par élimination |
| `track_content_desktop-79848d1c93f2fa71.exe` | 88,3 Mio | 18:40:35 | **`469 passed; 2 ignored` (42,04 s)** | `[lu]` 2 `#[ignore]` dans `src/sites/` |
| **`track_content_desktop_agent_update-302a71c6e5c72740.exe`** | **88,3 Mio** | **18:50:31** | **`469 passed; 2 ignored` (41,92 s)** | **`[lu]` DOUBLON EXACT (`src/agent_update.rs:4`)** |
| `no_unprotected_commands-48bf1756c375c08c.exe` | 2,4 Mio | 18:38:03 | `7 passed; 0 ignored` (25,75 s) | `[lu]` seul `.rs` dans `tests/` |

- Gate démarrée à `18:49:02` (`18:59:15 - 612,9 s`) → `agent_update` lié à `18:50:31`. Somme des tests = `410,34 s`, donc **`83,4 s` de Gate 5 (`493,7 s`)** = compile/link.
- **Même bug dans `.github/workflows/ci.yml:116,129`** (`--bins`). Remplacer `--bins` par `--bin track-content-desktop` économise **~42 s + link 88,3 Mio** (`[déduit]` ~60–75 s/passe). *(Secondaire : `crates/tc-agent-cli/src/ui_bridge.rs:146-158` duplique aussi 6 `#[path]` de `src/ui_bridge/`.)*

### 3.2 Parallélisation des tests (`--test-threads=1`)
Mesures `[lu]` : `env::set_var/remove_var` **8 hits (1 fichier)**, `set_current_dir` **0**, `static mut` **0**, `TRACK_CONTENT_DESKTOP_DATA_DIR` **32 hits (15 fichiers)**, `OnceLock` **105 hits (32 fichiers)**, `TcpListener::bind` **9 hits (7 fichiers)**.
**Verdict (`[déduit]`) :** **réalisable**, surtout sur `tc-studio` (`251,97 s` = **61 %** du temps de test). Ne pas retirer `--test-threads=1` à l'aveugle : isoler les 15 fichiers `DATA_DIR`/env (ou `cargo-nextest` en isolation par processus).

### 3.3 Lenteur Frontend (`109,7 s` – `122,8 s`) (`[lu]`)
- `Invoke-MaintenanceGate.ps1:249-251` ne sépare pas `pnpm check` et `pnpm build`.
- `svelte-check` est mono-thread sur `238 .svelte + 152 .ts` (`i5-8365U` mobile ; `tsconfig.json:11-12` a déjà `incremental: true`).
- **`vite.config.ts:47-81` (`buildSceneEngine()`)** lance une **seconde passe `vite build`** dans `closeBundle()` et écrit **`backend/desktop/resources/motion-runtimes/tc-scene-engine.js`**, qui est **suivi par Git** (`[lu] git ls-files`).
- Cible `< 25 s` irréaliste sur `i5-8365U` ; viser **< 45–60 s** après ventilation + exécution conditionnelle de `buildSceneEngine()` (`[déduit]`).

### 3.4 Timeout `cliInspect` (> 5 s) (`[lu]`)
1. `Capture-PerfBaseline.ps1:203` lance le binaire **debug de 94,0 Mio** (`releaseExeKb: null`, `[lu]` absent sur disque).
2. `try_inspect_live_bridge()` (`agent_cli/desktop.rs:137-138`) coupe à `read_timeout = 1 500 ms`.
3. Repli sur `build_headless_inspect()` (`inspect_headless.rs:629-709`), qui active **tous les 10 domaines même en `--depth summary`** (L37-43) et ouvre SQLite **~10 fois** sur `26,6 Mio` (`Store::open()`, `Database::open()` L631/353/439/477/117, `StudioStore::open()` L243/291/415/514, `DesignStore::open()` L400).
4. Chaque `Database::open()` exécute `create_dir_all`, vérifs legacy, `busy_timeout`, `user_version`, **6 PRAGMAs dont `mmap_size = 128 Mio`**, et `initialize_schema` (`storage/mod.rs:260-289`, `maintenance.rs:64-73`).

**Correctif prioritaire :** mutualiser **1 seule connexion `Database`** dans `inspect` + filtrer `--depth summary` avant d'incriminer le binaire debug (`[déduit]`).

---

## 4. Verdict Cargo Workspace (`#[path]`) & Monolithes (> 100 KiB)

- **`#[path]` dans `crates/` (`[lu]`) :** `tc-core` (17), `tc-studio` (25 + 1), `tc-agent-cli` (8 `lib.rs` + 5 `agent_runtime.rs` + 1 `workspace_leases.rs` + **6 `ui_bridge.rs`** + **1 `ui_v2.rs`**). Pas de conflit sur `tc-core`/`tc-studio` (`desktop_main.rs:1-17` les réexporte), mais **vraie duplication** des 7 fichiers UI et de la logique `tc-agent-cli/src/ui_bridge.rs:3-143` (risque de doubles `OnceLock`/types, `[déduit]`).
- **Déplacement physique vers `crates/` : `REJETER` maintenant.** `src/ui_bridge/parity_contract_tests.rs` contient **`559` références de chemins** (`[lu]`) : churn massif garanti pendant un Feature Freeze.
- **Triage des 16 monolithes > 100 KiB + `browser-runtime/src/host.rs` (`[lu]`) :**
  - **Priorité haute (logique chaude) :** `composition.rs` (150,4 KiB / 4 039 L), `storage/mod.rs` (140,7 KiB / 3 177 L), `timeline_edit.rs` (135,6 KiB / 3 623 L), `sites/media_helpers.rs` (101,9 KiB / 2 477 L — **0 `#[cfg(test)]`**), `browser-runtime/src/host.rs` (91,2 KiB / 93 381 B / 2 405 L).
  - **Opportuniste seulement (si touchés par bug) :** `dossiers.rs` (177,9 KiB), `text_audio.rs` (170,1), `motion_craft.rs` (129,9), `design.rs` (128,3), `studio_motion_ops.rs` (120,6), `agent_cli/editing_studio/script_visuals.rs` (113,3), `contract.rs` (109,8), `template_macro.rs` (109,8), `studio_timeline_ops.rs` (105,2).
  - **Ne PAS toucher (purs tests) :** `timeline_edit/tests.rs` (123,8 KiB), `composition_editor/tests.rs` (116,8 KiB), `composition_editor/clip_clipboard.rs` (109,4 KiB, `#[cfg(test)]` L1). Les exclure de la métrique Gate 2.

---

## 5. Outillage Frontend, `rustfmt`, Observabilité & `ui_bridge`

- **`Vitest` : `GO`.** Compatible `vite: ^6.2.0` / `pnpm-lock.yaml` indépendant, 0 pollution `dist/`. **8 cibles à plus fort ROI (`[lu]`) :** `scene-engine/{stageEval,motionPatterns,quizAndPatterns,layerStyles,stageWorld,imageSequencer,vectorRig}.ts` (purs TS partagés preview/export) + `src/lib/ipc.ts` (timeout/reconnexion/enveloppe) et `src/lib/studio/studioActions.ts`.
- **`Biome` : `AJUSTER`.** Limiter à `.ts`/`.css`/`.json` au départ : support Svelte 5 runes (`$state`/`$derived`/`$props`) partiel (`[déduit]`).
- **`rustfmt` : `AJUSTER` en diff-only.** `.github/workflows/ci.yml:102-104` confirme que le dépôt n'est pas formaté ; un `cargo fmt` global détruirait `git blame` et les worktrees.
- **`tracing` : `GO` (minimaliste).** `0` hit actuel + `0` panic hook + `63` `eprintln!` muets. Ajouter `tracing` JSONL rotatif borné (`trace_id` RPC + `dispatch_supervisor`) + `std::panic::set_hook` local. **Sans OpenTelemetry.**
- **`thiserror` : `AJUSTER` (frontières seules).** `storage`, `dispatch_supervisor`, `ui_bridge` (remplacer les préfixes texte `AGENT_TASK_ALREADY_CLAIMED:` de `desktop_main.rs:62-73`). **Pas** de réécriture globale des `Result<_, String>` internes.
- **`ui_bridge` / `tokio` : RESTER EN `std::thread`, `REJETER` `tokio`.** `0` `tokio`, `46` `reqwest::blocking`, `rusqlite` sync, `tao`/`wry` thread-pinned. Ajouter un **sémaphore/pool borné** (ex. 32–64 connexions, `503` si saturé) autour de `ui_bridge/mod.rs:556-579`.

---

## 6. Docs, Sécurité, Release, RAM & CI/CD

- **`docs/` (`[lu]`) :** `502` fichiers (`473 .md`, `9,41 Mio`) ; `interface-ui-ux-reference.md` = `786,5 KiB`. Seuls **`13` hits `docs/*.md`** dans tout le code/tests Rust (dont chemins projet `google_drive/` et `quiz-studio-commands.md`). Corriger : `INDEX.md:3` (`native/track-content-desktop/`), `ARCHITECTURE.md:33,61,85` (`38`→**`134`** schémas, `25`→**`61`** `ui_bridge/*.rs`, `28`→**`62`** `agent_cli/**/*.rs`, `hyperframes` retiré selon `inspect_headless.rs:669`). Archiver les docs clos dans `docs/archive/<YYYY-MM>/` en vérifiant `memory/index.md` ; laisser `interface-ui-ux-reference.md` intact tant qu'il ne bloque rien.
- **CI (`.github/workflows/ci.yml`, `[lu]`) :** déjà active sur `github/main` ; `node-checks` + `rust-checks` sont sur **`windows-latest`** (coeff. **2×** minutes si dépôt privé — surveiller la règle `0 €`, `[déduit]`). Corriger `--bins` → `--bin track-content-desktop` (L116/129) ; placer `cargo-audit`/`cargo-deny`/`pnpm audit` sur `ubuntu-latest` (1×).
- **Sécurité B2 (`[lu]`) :** `b2_backup.rs:1-417` n'effectue **aucun chiffrement client** (`0 aes`, `0 chacha`, `CONTENT_TYPE: "application/x-sqlite3"` L328 pour `26,6 Mio` bruts), malgré un bon socle (TLS, allowlist hôte Backblaze, `error.without_url()`, `cap_exceeded`, `integrity_check`). Ajouter chiffrement authentifié (`chacha20poly1305`/`age`, clé dans `keyring`).
- **Release & RAM (`[lu] perf-baseline.json:7-57,190`) :** `releaseExeKb: null` (à générer en mode débridé `memory/agents/02`). RAM = **`1 583,54 Mio` working set (`886,81 Mio` private)** sur **`32 486,91 Mio`** (**4,9 % / 2,7 %**, `12 160,68 Mio` libres ; `rustHost` = `66,14 Mio`, `webview2` = `505,22 Mio`, `cefBrowser` = `1 012,17 Mio`). Pas une urgence : simple alerte douce 2,0 Gio CEF idle.

---

## 7. Tableau décisionnel (`STAB-1..STAB-4`), Plan recommandé & 3 Anti-priorités

*Chaque lot applique **Phase A 100 % Code-Only → Phase B 1 passe unique de vérification** (100 % CPU, zéro `--jobs 2`).*

| Proposition Cloud | Décision | Motif factuel (`[lu]`) |
| :--- | :---: | :--- |
| Réactiver 5 lints Clippy anti-bugs | **GO** | Cibles réelles (`desktop_main.rs:180-189`, `dossiers.rs:4103`). Ajouter `[lints]` + pins `=x.y.z` dans `browser-runtime/Cargo.toml`. |
| Purger 27 `dead_code` | **AJUSTER** | **33** au total : garder les **5** de `protocol.rs`, câbler/couvrir les **3** `revision-guarded` (`storage/mod.rs:1433,1788`, `project_revisions.rs:73`), retirer `#![allow]` de `dynamic_text_cli_support.rs:1`. |
| `rustfmt.toml` | **AJUSTER** | Config minimale, **diff-only** (`ci.yml:102-104`). |
| `Vitest` (`frontend/desktop-ui/`) | **GO** | Fort ROI immédiat sur `scene-engine/` (15 fichiers purs) + `ipc.ts`. |
| `Biome` (`frontend/desktop-ui/`) | **AJUSTER** | `.ts`/`.css`/`.json` seuls au départ (Svelte 5 runes partiel `[déduit]`). |
| Resync `ARCHITECTURE.md` / `INDEX.md` | **GO** | `native/`, `38→134`, `25→61`, `28→62`, `hyperframes` retiré + `docs/archive/`. |
| Doublon 469 tests | **GO** | `--bins` → `--bin track-content-desktop` (`Invoke-MaintenanceGate.ps1:80,229` + `ci.yml:116,129`). |
| Paralléliser tests purs | **AJUSTER** | 1 seul fichier `set_var` ; cibler `tc-studio` (`251,97 s` / 61 %), isoler `DATA_DIR` / `TcpListener`. |
| Ventiler `pnpm check`/`build` (< 25 s) | **AJUSTER** | Ventilation **GO** + conditionner `buildSceneEngine()` ; cible **< 45–60 s** (pas `< 25 s`). |
| Timeout `cliInspect` (> 5 s) | **GO** | 1 connexion `Database` au lieu de ~10 (`inspect_headless.rs`) + `--depth summary` + fix `Capture-PerfBaseline.ps1:276`. |
| Découper les 16 monolithes | **AJUSTER** | 4–5 fichiers chauds seuls ; exclure les 3 fichiers de tests de la Gate 2. |
| Déplacer vers `crates/tc-*` | **REJETER** | `559` chemins en dur dans `parity_contract_tests.rs`. |
| `tracing` JSONL rotatif borné | **GO** | Critique avec `std::panic::set_hook` (0 hook, 63 `eprintln!` muets). Sans OTel. |
| `thiserror` | **AJUSTER** | Frontières (`storage`, `dispatch_supervisor`, `ui_bridge`) uniquement. |
| Migrer `ui_bridge` vers `tokio` | **REJETER** | `0 tokio`, `46 reqwest::blocking`, `rusqlite` sync. Sémaphore threads `std`. |
| `proptest` `timeline_edit` | **REPORTER** | Après fixes réels (`busy_timeout`, `unwrap`, `inspect`, panic hook). |
| CI `.github/workflows/` | **AJUSTER** | Existe déjà ; vérifier quota 2× `windows-latest`, fixer `--bin`, job audit Linux. |
| `cargo-deny`/`audit`/`pnpm audit` | **GO** | Job Linux légère (1× minute). |
| Chiffrement client B2 | **GO** | `b2_backup.rs:328` envoie `track-content.db` en clair. |
| Build `--release` + budget RAM strict | **AJUSTER** | `--release` débridé **GO** ; RAM stricte **REPORTER** (4,9 % de 32 Gio). |

### Ordre idéal (4 lots)

| Lot | Taille | Contenu (Phase A code → Phase B 1 gate) | Gain | Risque |
| :--- | :---: | :--- | :---: | :---: |
| **STAB-1 — Fiabilité & boucle rapide** | **M** | Unifier `sqlite_pragmas` sur les **12 stores** (`bookmarks.rs` 250 ms → 10 s, `workspace_leases` 2 s → 10 s) ; fixer `studio_rhythm.rs:234`, `editing_studio/store.rs:720-721,955`, `desktop_main.rs:180-189` ; `std::panic::set_hook` ; `--bin track-content-desktop` (Gate + `ci.yml`) ; sémaphore `ui_bridge/mod.rs:556` ; 1 connexion `inspect_headless.rs` + fix `Capture-PerfBaseline.ps1:276` ; ventilation `pnpm check`/`build`. | Très élevé | Faible |
| **STAB-2 — Vérité statique, UI & docs** | **M** | 5 lints Clippy anti-bugs ; pins `=x.y.z` + `[lints]` dans `browser-runtime/Cargo.toml` ; audit `dead_code` (hors `protocol.rs`, câbler/tester `revision-guarded`, retirer `#![allow]` `dynamic_text_cli_support.rs`) ; `Vitest` sur `scene-engine/` + `ipc.ts` ; exclure tests de Gate 2 ; resync `ARCHITECTURE.md`/`INDEX.md` + `docs/archive/`. | Élevé | Faible–modéré |
| **STAB-3 — Observabilité, invariants & monolithes** | **L** | `tracing` JSONL rotatif borné (`trace_id` RPC) ; `thiserror` frontières ; parallélisation `tc-studio` (`251,97 s`) + `proptest` `timeline_edit` ; découpe chirurgicale `timeline_edit.rs` / `storage/mod.rs` / `media_helpers.rs` ; câblage complet `revision-guarded`. | Élevé | Modéré |
| **STAB-4 — Sécurité, CI & Release** | **S/M** | Chiffrement client B2 (`b2_backup.rs`) ; audits vulnérabilités Linux + contrôle quota CI `0 €` ; `rustfmt.toml` diff-only ; audit listeners `dragEntity.ts`/`tooltip.ts`/`codeMotionFrame.ts` ; `--release` débridé vérifié + alerte RAM douce 2,0 Gio CEF idle. | Moyen–élevé | Faible |

### 3 Anti-priorités à NE PAS commettre
1. **Migrer `ui_bridge` vers `tokio` :** 0 `tokio`, 46 `reqwest::blocking`, `rusqlite` sync, serveur loopback `127.0.0.1` — énorme coût pour zéro gain qu'un sémaphore `std::thread` ne couvre déjà.
2. **Déplacer physiquement `src/` vers `crates/tc-*` ou découper les 16 fichiers > 100 KiB en bloc :** `559` chemins dans `parity_contract_tests.rs` et 3 fichiers de purs tests — churn pur qui retarde les vrais correctifs (`busy_timeout`, panics, `cliInspect`).
3. **Reformatage `rustfmt` global + `too_many_arguments` strict + chasse à 1,58 Gio RAM :** casse `git blame` (refusé par `ci.yml:102-104`), 55 overrides locaux légitimes, et 1,58 Gio = **4,9 %** de 32 Gio alors que le goulot réel est CPU/latence.
