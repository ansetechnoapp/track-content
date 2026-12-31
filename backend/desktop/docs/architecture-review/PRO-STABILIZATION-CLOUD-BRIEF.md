# Brief d'Architecture Cloud -> Agent Local — Audit Qualite, Stabilisation & Passage au Niveau Entreprise Tier-1

- **Date :** 2026-12-30
- **Origine :** Architecte Cloud (via Auto-Bridge v3)
- **Base depot verifiee :** `main` @ `814d9415` · 1 957 fichiers suivis · `dirtyCount: 0` · Porte de maintenance `6/6 PASS` (`2026-12-30 18:59:15`, `612.9s`)
- **Mode demande a l'agent local :** **LECTURE SEULE STRICTE** (0 modification de code source, 0 `cargo`/`pnpm` build ou test, 0 `git commit`, 0 secret/jeton affiche — **seul fichier a creer :** `backend/desktop/docs/architecture-review/PRO-STABILIZATION-LOCAL-OPINION.md`).

---

## 0. Objectif de cette consultation

L'utilisateur souhaite entamer un **cycle de stabilisation (Feature Freeze)** pour faire passer l'ensemble de Track Content Desktop (`backend/desktop/`, `frontend/desktop-ui/`, `browser-runtime/`) a un **niveau professionnel equivalent aux grandes entreprises tech et NLE** (Microsoft, Google, Adobe, DaVinci Resolve, CapCut).

Avant de rediger la moindre specification de lot (`STAB-1` .. `STAB-4`) ou de modifier un seul fichier de code, l'utilisateur demande **ton avis independant, critique et ancre dans le code reel** et les contraintes concretes du poste Windows (`i5-8365U`, 8 threads, 32 Gio RAM).

**Regle de franchise :** tu as le droit et le devoir de **contredire l'Architecte Cloud**, de revoir la note a la hausse ou a la baisse, de reordonner les lots et de rejeter tout chantier qui creerait du churn ou de l'over-engineering sans gain reel de stabilite. Appuie chaque constat sur des preuves verifiees (`fichier:ligne`, balises `[lu]` vs `[deduit]`).

---

## 1. Synthese de l'audit Cloud (sur `main @ 814d9415`)

### 1.1 Note provisoire Cloud : **70 / 100** (bareme Big Tech / NLE Pro ; ~85 / 100 sur bareme startup)
- **Forces deja au niveau entreprise (a preserver) :**
  - Discipline contractuelle SSOT : ~125+ schemas JSON v1 (`schemas/*.v1.schema.json`), registre unifie (`src/agent_registry/`), tests de parite (`src/ui_bridge/parity_contract_tests.rs`, `crates/tc-agent-cli/src/parity_tests.rs`), garde AST `syn` (`tests/no_unprotected_commands.rs`).
  - Isolation multi-processus du navigateur CEF (`browser-runtime/` + IPC authentifie + ACL sandbox + `orphan_watchdog.rs`).
  - Moteur d'export natif unifie (`src/editing_studio/native_export/`) avec verification E2E de parite visuelle (SSIM >= 0.995, BT.709).
  - Co-edition deterministe par baux SQLite (`src/workspace_leases/`).
  - Hygiene TypeScript tres propre (`tsconfig.json` `strict: true`, **0 `as any`**, **0 `@ts-ignore`**, **0 `@ts-expect-error`** dans `frontend/desktop-ui/src/`).
  - Confinement des blocs `unsafe` Rust aux seules frontieres OS/Win32 (`ui_v2/{cef_compositor,host_cef_slot,screenshot,window_drag}.rs`, `desktop_main.rs`, `project_root.rs`, `worker.rs`, `storage/mod.rs`) — **0 `unsafe` dans la logique metier Studio/NLE**.
  - Defensivite propre dans `src/ui_bridge/` (`unwrap_or`, `unwrap_or_else(PoisonError::into_inner)`, pas de `.unwrap()` nus hors tests dans ce dossier).
  - Versions Cargo strictement epinglees (`=x.y.z`), profil `release` propre (`lto = "thin"`, `codegen-units = 1`, `strip = true`).

### 1.2 Les 6 ecarts / goulots releves cote Cloud
1. **19 lints Clippy desactives globalement** dans `backend/desktop/Cargo.toml` sous `[workspace.lints.clippy]`, dont **5 detecteurs de bugs potentiels** :
   - `if_same_then_else`, `drop_non_drop`, `neg_cmp_op_on_partial_ord`, `assertions_on_constants`, `unnecessary_unwrap` (+ 14 lints de style/complexite : `field_reassign_with_default`, `type_complexity`, `manual_clamp`, `while_let_loop`, `cloned_ref_to_slice_refs`, `wrong_self_convention`, `nonminimal_bool`, `only_used_in_recursion`, `question_mark`, `needless_range_loop`, `redundant_locals`, `format_in_format_args`, `enum_variant_names`, `too_many_arguments`).
2. **27 occurrences de `dead_code` masque** dans `backend/desktop/src/`, dont `#![allow(dead_code)]` en ligne 1 de `src/dynamic_text_cli_support.rs` et 26 `#[allow(dead_code)]` cibles (`worker.rs`, `ui_bridge/studio_data.rs`, `storage/{mod,project_revisions}.rs`, `sites/flow_browser.rs`, `editing_studio/{composition,script_visuals,svg_path,text_motion_templates,timeline_edit,timeline_recap_render,tts_catalog,video_capture}.rs`, `workspace/composition_editor/editor_ops_part2.rs`).
3. **Boucle de validation trop lente (`612.9s` = 10 min 13 s dans `docs/maintenance-gate-report.md`) :**
   - `cargo test` dure `493.7s` avec `-- --test-threads=1` impose globalement dans `packaging/Invoke-MaintenanceGate.ps1`.
   - Double execution apparente d'une suite de **469 tests** (`42.04s` + `41.92s`), probablement liee aux inclusions `#[path = "../../../src/..."]` dans `crates/tc-{core,studio,agent-cli}/src/lib.rs`.
   - `pnpm check` + `pnpm build` durent `109.7s` a `122.8s` cumules sans ventilation separee (et `vite.config.ts` lance une seconde passe `build()` pour `tc-scene-engine.js` dans `closeBundle()`).
4. **Absence d'outillage qualite & tests cote Frontend et CI :**
   - `frontend/desktop-ui/package.json` ne contient aucun test runner (`Vitest`) ni linter/formateur (`Biome`/`ESLint`).
   - Pas de `backend/desktop/rustfmt.toml`, pas de `.github/workflows/`.
5. **Observabilite, erreurs typees, performance & `cliInspect` :**
   - Aucune crate de logging structure (`tracing`) ni d'erreurs typees (`thiserror`) dans `Cargo.toml` ; `ui_bridge` repose sur `TcpListener` + threads OS + `reqwest` bloquant.
   - `perf-baseline.json` du `2026-12-30 14:29` indique **`cliInspect: "CLI inspect timed out after 5 seconds."`**, **1 583.5 Mo RAM** au total avec app + WebView2 (505 Mo) + CEF (1 012 Mo), et `releaseExeKb: null` (pas de binaire release a jour).
6. **Monolithes & derive documentaire :**
   - **16 fichiers Rust entre 100 Ko et 178 Ko** (`dossiers.rs` 177.9 Ko, `text_audio.rs` 170.1 Ko, `composition.rs` 150.4 Ko, `storage/mod.rs` 140.7 Ko, `timeline_edit.rs` 135.6 Ko, `motion_craft.rs` 129.9 Ko, `design.rs` 128.3 Ko, `timeline_edit/tests.rs` 123.8 Ko, `studio_motion_ops.rs` 120.6 Ko, `composition_editor/tests.rs` 116.8 Ko, `agent_cli/editing_studio/script_visuals.rs` 113.3 Ko, `agent_runtime/contract.rs` 109.8 Ko, `template_macro.rs` 109.8 Ko, `clip_clipboard.rs` 109.4 Ko, `studio_timeline_ops.rs` 105.2 Ko, `sites/media_helpers.rs` 101.9 Ko), plus `browser-runtime/src/host.rs` (93.4 Ko).
   - `docs/ARCHITECTURE.md` et `docs/INDEX.md` sont desynchronises (citent encore `native/track-content-desktop/`, `38 schemas`, `25 modules ui_bridge`, `hyperframes_studio.rs`), et des centaines de docs de lots clotures cohabitent dans `docs/`.

---

## 2. Ebauche Cloud du Programme de Stabilisation (a critiquer / amender)

- **Lot STAB-1 (Verite Statique, Hygiene & Docs SSOT) :** reactiver les 5 lints Clippy anti-bugs dans `Cargo.toml` + corriger les occurrences, purger les 27 `dead_code`, ajouter `rustfmt.toml`, evaluer/installer Biome + Vitest dans `frontend/desktop-ui/` avec premiers tests unitaires (`scene-engine/`, helpers timeline), resynchroniser `docs/ARCHITECTURE.md` et `docs/INDEX.md`.
- **Lot STAB-2 (Vitesse de Boucle & Architecture Workspace/Monolithes) :** eliminer la double execution des 469 tests, paralléliser les tests purs, ventiler `pnpm check` vs `pnpm build` (cible < 25 s), resoudre le timeout `cliInspect` (> 5 s), decouper les monolithes prioritaires et clarifier les frontieres `crates/tc-*`.
- **Lot STAB-3 (Observabilite, Erreurs Typees & Invariants NLE) :** introduire `tracing` (logs JSON rotatifs bornes + `trace_id`), `thiserror` aux frontieres, panic hook + diagnostic bundle 1-clic, `proptest` sur les invariants `timeline_edit` et extension Vitest sur les stores Svelte critiques.
- **Lot STAB-4 (Industrialisation Release & Securite) :** CI `.github/workflows/`, `cargo-deny`/`cargo-audit`/`pnpm audit`, chiffrement client des sauvegardes SQLite avant upload B2, build `--release` verifie + budget RAM strict.

---

## 3. Les 8 Questions Critiques pour ton Contre-Audit Local

Inspecte directement les fichiers reels du depot (sans rien modifier ni executer de build/test lourd) et reponds franchement a chaque point :

1. **Critique de la note (70 / 100) et angles morts du Cloud :**
   - Quelle note sur 100 donnes-tu toi-meme sur un bareme Big Tech / NLE Pro, et pourquoi ?
   - Quels **vrais risques de stabilite, bugs silencieux, panics (`.unwrap()`/`.expect()` hors `ui_bridge` et hors tests), fuites memoire/handles, contentions SQLite ou fragilites runtime** le Cloud a-t-il manques dans `editing_studio/`, `native_playback/`, `storage/`, `worker.rs`, `browser-runtime/`, `agent-control/*.mjs` ou les stores Svelte ?

2. **Les 19 lints Clippy & 27 `dead_code` :**
   - Inspecte les zones touchees par les 5 lints anti-bugs (`if_same_then_else`, `drop_non_drop`, `neg_cmp_op_on_partial_ord`, `assertions_on_constants`, `unnecessary_unwrap`) et les 14 autres lints desactives. Lesquels sont prioritaires et lesquels ont une raison legitime de rester permis (ou cibles par fichier) ?
   - Parmi les 27 `dead_code` (notamment `storage/mod.rs:1433,1788` — APIs `revision-guarded` — et `dynamic_text_cli_support.rs`), qu'est-ce qui doit etre **supprime** vs **cable pour de vrai** (ex. persistence gardee par revision) ?

3. **Causes reelles de la lenteur de la Gate (`612.9s`) et du timeout `cliInspect` (> 5 s) :**
   - Explique preuves code a l'appui :
     1. Pourquoi deux suites de **469 tests** s'executent-elles (`42.04s` + `41.92s`) ? Quelles sont exactement les 6 suites de `cargo test --workspace --bins --tests` ?
     2. Quels tests imposent aujourd'hui `-- --test-threads=1` (variables d'env globales, SQLite partagee, ports/fichiers fixes, singletons `OnceLock`) et est-il realiste de paralleliser la majorite des tests ?
     3. D'ou viennent les **110-123 s** de `pnpm check` + `pnpm build` (part `svelte-check` vs `vite build` vs `buildSceneEngine()`, impact de `tsconfig.json`, `vite.config.ts` ou de la machine) ?
     4. Pourquoi `cliInspect` a-t-il timeout apres 5 s dans `Capture-PerfBaseline.ps1` (cout de lancement du binaire debug 97 Mo, endpoint `/api/inspect`, attente WebView2, verrou) ?

4. **Realite du Cargo Workspace (`#[path = "../../../src/..."]`) et des 16 monolithes Rust :**
   - Lis `crates/tc-{core,studio,agent-cli}/Cargo.toml` et `src/lib.rs`, `browser-runtime/Cargo.toml` et `src/ui_bridge/parity_contract_tests.rs`.
   - Le pattern `#[path = "../../../src/..."]` cree-t-il des recompilations multiples, des conflits de types/singletons ou des doublons de tests ?
   - Faut-il vraiment deplacer physiquement les fichiers dans `crates/` (et casser/adapter `parity_contract_tests.rs::expected_paths` et les docs) maintenant, OU d'abord nettoyer/decouper certains monolithes precis ? Quels fichiers > 100 Ko sont reellement dangereux a maintenir vs des fichiers de donnees/tests inoffensifs ?

5. **Outillage Frontend (`Biome` + `Vitest`) et `rustfmt` :**
   - L'ajout de **Biome** et **Vitest** dans `frontend/desktop-ui/` est-il pertinent sur ce poste Windows (cout disque/pnpm, compatibilite Svelte 5 runes `*.svelte.ts`, zero pollution du bundle `dist/`) ? Y a-t-il un piege connu avec `svelte 5` + `Biome` (ex. support partiel des fichiers `.svelte`) ?
   - Quels 5 a 8 modules frontend ont le **plus fort ROI** en tests unitaires ?
   - L'activation de `rustfmt --check` sur 1 957 fichiers risque-t-elle un diff massif inutile ou faut-il le cadrer intelligemment ?

6. **Observabilite (`tracing`), Erreurs (`thiserror`) & Concurrence (`ui_bridge` / `tokio`) :**
   - Quel niveau d'observabilite est reellement utile et soutenable sans alourdir le binaire ni la compile (`tracing` + JSONL rotatif borne vs facade legere existante) ?
   - Faut-il introduire `thiserror` partout ou uniquement sur les couches critiques (`storage`, `editing_studio`, `ui_bridge`, `dispatch_supervisor`) ?
   - Avis tranche sur `ui_bridge` (`TcpListener` + threads OS + `reqwest` blocking) : **rester en std threads** (en corrigeant d'eventuels blocages precis) ou migrer vers `tokio` ?

7. **Hygiene Docs, Packaging, Securite & CI/CD :**
   - Comment nettoyer `docs/` (centaines de specs/rapports de lots + `interface-ui-ux-reference.md` a 805 Ko) sans casser aucun test ni la memoire des agents ?
   - Que recommandes-tu concretement sur : CI `.github/workflows/` (le repo est-il sur GitHub ? runner Windows gratuit viable avec 1 957 fichiers et CEF ?), `cargo-audit`/`cargo-deny`, binaire `--release`, chiffrement des sauvegardes B2 et reduction du budget RAM (1.58 Go) ?

8. **Arbitrage final : Ordre des lots, Decoupage optimal & 3 Anti-Priorites :**
   - Donne un **tableau decisionnel tranche** (`Go` / `Ajuster` / `Reporter` / `Rejeter`) sur chaque proposition des Lots `STAB-1` .. `STAB-4`, en integrant la regle utilisateur stricte **Phase A 100 % Code-Only -> Phase B 1 passe unique de verification**.
   - Propose ton **ordre ideal des 3 a 4 lots** (taille S/M/L, gain reel de stabilite, risque de regression) et nomme les **3 pieges d'over-engineering a NE PAS commettre** pendant cette stabilisation.

---

## 4. Contrat de Rapport de Retour (pour lecture via Auto-Bridge v3)

Ecris ton rapport complet dans :
`backend/desktop/docs/architecture-review/PRO-STABILIZATION-LOCAL-OPINION.md`

Contraintes :
- **Lecture seule stricte :** 0 modification de fichier existant, 0 build/test `cargo` ou `pnpm`, 0 `git commit`, 0 affichage de secret/jeton.
- **Taille cible :** 12 Ko a 28 Ko (dense, factuel, directement exploitable pour verrouiller le `MASTER-PLAN.md` et `LOT-STAB1-SPEC.md`).
- **Tracabilite obligatoire :** chaque affirmation technique cite `fichier:ligne` (ou `stat`/taille mesuree) et distingue `[lu]` vs `[deduit]`.
- **Structure attendue :**
  1. `## 0. Verdict global franc & contre-notation sur 100`
  2. `## 1. Angles morts & vrais risques de stabilite trouves dans le code`
  3. `## 2. Audit Clippy (19 lints) & Dead Code (27 occurrences)`
  4. `## 3. Diagnostic Gate 612.9s, doublon 469 tests, lenteur UI & timeout cliInspect`
  5. `## 4. Verdict Cargo Workspace (#[path]) & Monolithes (> 100 Ko)`
  6. `## 5. Outillage Frontend (Biome/Vitest), rustfmt, Observabilite (tracing/thiserror) & ui_bridge`
  7. `## 6. Docs, Securite, Release, RAM & CI/CD`
  8. `## 7. Tableau decisionnel (STAB-1..STAB-4), Plan recommande & 3 Anti-priorites`
