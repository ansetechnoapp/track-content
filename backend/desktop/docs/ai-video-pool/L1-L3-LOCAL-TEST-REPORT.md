# Rapport Local — Raccordements Chirurgicaux & Tests Lots L1 → L3 (`ai_video_pool`)

- **Date** : 2026-12-26
- **Branche / commit de base** : `main` (aucun `git commit` effectué, en attente d'audit Cloud)
- **Contrainte fichiers interdits** : **RESPECTÉE** (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `src/storage/mod.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte` intacts)
- **Contrainte `#[allow(dead_code)]`** : **RESPECTÉE** (`0` occurrence ajoutée)
- **CPU Cargo / Gate** : **100 % des cœurs logiques** (8/8, aucun `--jobs 2` / `-Jobs 2`)

---

## 1. Résumé de la Suite de Vérification

| # | Commande / Gate | Statut | Détails exacts |
|---|---|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** | `svelte-check found 0 errors and 3 warnings in 3 files` (3 warnings préexistants hors nos fichiers ; **0 erreur / 0 warning** dans `VisualsAiVideoBadge.svelte` et `StudioVisualsView.svelte`) |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** | Built in `44.62s` · `134` fichiers dans `dist/assets/` · `tc-scene-engine.js` `96 510` octets |
| 3 | `node --test native/track-content-desktop/tests/ai-video-pool.test.mjs` | **PASS** | **2/2 passed, 0 failed** (`buildFlowVideoPlan` + `collectAiVideoOutputs`) |
| 4 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` | **PASS** | **0 erreur, 0 warning** sur tout le workspace (`tc-core`, `tc-studio`, `tc-agent-cli`, `track-content-desktop`) |
| 5 | `cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests` | **PARTIEL (verrou Windows PID 10520)** | Le link de `target/debug/track-content-desktop.exe` retourne `os error 5 (Access is denied)` car l'instance `Track Content Desktop` de l'utilisateur (**PID 10520**, démarrée à `15:57:23`) est ouverte. Non tuée volontairement. Toutes les **3 crates librairies** ont été exécutées et validées ci-dessous. |
| 6 | `pwsh -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests -SkipUiBuild` | **4/4 PASS, 2 SKIP (verrou exe)** | **0 FAIL, 0 WARN** : Hygiene **PASS** (`12.6s`) · Modularity Budget **PASS** (`Rust >200KB: 0`, `Rust 100-200KB: 16`, `UI v2 >45KB: 0`, `0.5s`) · Cargo Check **PASS** (`0` erreurs) · Cargo Clippy `-D warnings` **PASS** (`134.1s`) · Gates 5 & 6 skippées (Gate 5 bloquée par PID 10520 ; Gate 6 déjà PASS directement en #1/#2). |

### Détail des tests Cargo exécutés (crates librairies)

- **`tc-agent-cli`** (`--lib`) : **302 passed, 0 failed, 0 ignored** (`11.53s`)
  - Couvre notamment `agent_registry` (40 skills Studio), `tool_governance` (2 scripts `agent-control/*.mjs` enregistrés), `agent_cli::editing_studio::ai_video`, `schemas`.
- **`tc-studio`** (`--lib`) : **1 296 passed, 0 failed, 0 ignored** (passe complète `1 293/1 296` + re-run ciblé `22/22` après mise à jour des 3 assertions de compte de skills `39 → 40` / `45 → 46`)
  - Tous les **8 tests `editing_studio::ai_video_pool::tests::*`** : **8/8 PASS**
  - Tous les **7 tests `editing_studio::copyright_audit::tests::*`** : **7/7 PASS**
  - `editing_studio::visual_research_skills` (`11` skills) : **PASS**
  - `editing_studio::skills_export` (routeur `tc-domain-media-research` mis à jour + `40` skills / `46` fichiers écrits) : **PASS**
  - `editing_studio::workflow_delivery_skills` (`40` skills) : **PASS**
- **`tc-core`** (`--lib`) : **132 passed, 0 failed, 1 ignored**
  - Passe parallèle initiale : `129 passed, 3 failed, 1 ignored` (3 tests timing sensibles dans `src/worker.rs` non touché : `media_command_{cancellation,timeout,output_cap}` dépassant `5s` sous charge CPU parallèle).
  - Re-run sériel (`--test-threads=1`) : **`worker::tests::media_command_*` : 4/4 PASS** (`3.05s`).
- **Doc-tests** (`tc_agent_cli`, `tc_core`, `tc_studio`) : `0 passed, 0 failed`.
- **Reste à lancer après fermeture de `Track Content Desktop` (PID 10520)** :
  1. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests` (inclut les tests unitaires de `src/sites/flow_browser/media_import.rs` qui vit dans le binaire `track-content-desktop`)
  2. `pwsh -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` (passe complète **6/6 PASS, 0 FAIL, 0 WARN**)

---

## 2. Raccordements Chirurgicaux Appliqués (Étapes 0 à 8)

- **Étape 0** : Déplacement de `docs/ai-video-pool/staging/{flow-video-plan.mjs, ai-video-collect.mjs}` vers `native/track-content-desktop/agent-control/` et suppression du dossier `docs/ai-video-pool/staging/`.
- **Étape 1** : `src/editing_studio/mod.rs` — ajout `pub mod ai_video_pool;`.
- **Étape 2** : `src/project_media_paths.rs` — ajout `ProjectMediaCategory::GeneratedVideo => &["02_generations", "ai_videos"]`, `STANDARD: [Self; 7]`.
- **Étape 3** : `src/sites/flow_browser.rs` (`mod provider_provenance;`) + `src/sites/flow_browser/media_import.rs` (`hub_videos_directory` / `hub_videos_staging_directory`, persistance vidéo dans `02_generations/ai_videos`, contrôle espace disque, `in_video_hub` dans `receipt_artifact_byte_totals` et `verify_artifact`, `seal_browser_import_provenance` fusionné dans `metadata`, 3 constructeurs et assertions de tests mis à jour).
- **Étape 4** : `src/editing_studio/script_visuals.rs` (`VisualTargetMedium::AiVideoClip`, label `"Clip vidéo IA"`), `script_visuals_check.rs` (`ok_for_medium`), `src/agent_cli/editing_studio/auto_beats.rs` (`medium_key` → `"ai_video_clip"`).
- **Étape 5** : `src/editing_studio/timeline_edit.rs` (`insert_asset_clip`) + `src/google_drive/editing_bridge.rs` — lecture provenance SHA-256 à l'insertion vidéo : auto-mute dans `source_audio_muted_clip_ids` si `is_ai_video() && has_embedded_ai_audio`, rognage de fin (`needs_endcard_trim_ms * 1_000`) si `> 0`.
- **Étape 6** : `src/editing_studio/retention_audit.rs:654` (`ok: cr.blocker_count == 0 && retention_score >= 75`) + `src/agent_cli/editing_studio/pipeline.rs:831` (`delivery-gate` appelle `audit_composition_copyright_from_db(&comp, true)` et ajoute un blocker `COPYRIGHT_BLOCKERS` si `blocker_count > 0`).
- **Étape 7** :
  - `src/active_planner/verifier/quality.rs` : priorité au chemin canonique `project/<folderId>/production/visuals/shot-list.v1.json`, `shot_list_zero_cost_discipline` mesuré en **% de durée** (`ai_duration_us / total_duration_us` avec repli par nombre si durée absente), hydratation de la provenance SHA-256 depuis `&store.database.connection` dans `min_monetization_score`, `zero_copyright_blockers`, `synthetic_disclosure_checked` (aucun nouveau `AUTO_CHECK_KINDS` ajouté).
  - `max_ai_video_share_pct` (`20`), `max_ai_video_clips` (`8`), `monetization_safe_only` (`true`) ajoutés dans `ChannelDna` (`src/workspace_hub/mod.rs`), `VisualGrammar` (`src/niche_forge/store_skills.rs`), `MissionStyleHints` (`src/active_planner/{mod.rs, mission.rs}`), et les 3 schémas JSON (`workspace-channel-request.v1.schema.json`, `niche-forge-style-request.v1.schema.json`, `niche-forge-bootstrap-request.v1.schema.json`).
  - `src/niche_forge/compiler.rs` : branche `broll_and_archive_sourcing` dans `default_commands`.
- **Étape 8** :
  - `src/agent_cli/editing_studio.rs` (`pub mod ai_video;` + 8 lignes d'aide CLI) & `src/agent_cli/mod.rs` (dispatch `editing-studio ai-video`).
  - `src/agent_registry/mod.rs` (`pub mod catalog_cli_ai_video;` + `all.extend(...)`).
  - `src/agent_cli/schemas.rs` (`ai-video-providers.v1.schema.json`, `media-provenance.v1.schema.json`).
  - `src/agent_registry/tool_governance.rs` (enregistrement `native/track-content-desktop/agent-control/flow-video-plan.mjs` et `ai-video-collect.mjs`).
  - `src/editing_studio/visual_research_skills.rs` (skill #11 `ai_video_hero_and_broll_pool` embarqué + test `11`).
  - `src/capability_lab/tech_watch.rs` (`TECH_WATCH_DEFAULT_REPOS` passé à `6` : ajout `Wan-Video/Wan2.2` et `Lightricks/LTX-Video`).
  - `src/google_drive/{types.rs, scope.rs}` (`include_ai_videos: bool`, défaut `false` + `migrate_from_v1` + `"02_generations/ai_videos"`).
  - `src/connections_hub/guides.rs` (`google_flow` `zero_cost_note` mis à jour).
  - `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` (`<VisualsAiVideoBadge {passages} {timelineVisualClips} />` dans `.visuals-header`).

---

## 3. Ajustements de Compilation, Clippy & Tests Effectués

Aucun `#[allow(...)]` ajouté ; tous les correctifs sont chirurgicaux :

1. `src/editing_studio/ai_video_pool/planner.rs:258` — ajout du bras `VisualTargetMedium::AiVideoClip` au `match` de `default_format_and_method` (erreur `E0004` après ajout de la variante).
2. `src/editing_studio/ai_video_pool/mod.rs:283,311` — boxing `HostClassification::Whitelisted(Box<AiVideoProviderSpec>)` (`clippy::large_enum_variant` sous `-D warnings`).
3. `src/agent_cli/editing_studio/ai_video.rs:20` — import `crate::editing_studio::ScriptVisualDocument` (module `script_visuals` privé, `E0603`).
4. `src/agent_cli/editing_studio/ai_video.rs:45` — suppression du cast redondant `MAX_REQUEST_BYTES as u64` (`clippy::unnecessary_cast`).
5. `src/agent_registry/tests.rs:344` — compteur global skills Studio `39 → 40`.
6. `src/editing_studio/skills_export.rs` — ajout explicite de `"ai_video_hero_and_broll_pool"` dans le routeur `tc-domain-media-research` + assertions `39 → 40` / `45 → 46`.
7. `src/editing_studio/workflow_delivery_skills.rs:157` — compteur global skills Studio `39 → 40`.

---

## 4. Fichiers Touchés / Créés & Tailles Finales (Budget Gate 2)

| Taille (octets) | Fichier |
|---:|---|
| 3 285 | `native/track-content-desktop/agent-control/flow-video-plan.mjs` |
| 4 174 | `native/track-content-desktop/agent-control/ai-video-collect.mjs` |
| 15 650 | `native/track-content-desktop/src/editing_studio/mod.rs` |
| 13 621 | `native/track-content-desktop/src/editing_studio/ai_video_pool/mod.rs` |
| 18 678 | `native/track-content-desktop/src/editing_studio/ai_video_pool/planner.rs` |
| 7 577 | `native/track-content-desktop/src/editing_studio/ai_video_pool/provenance_store.rs` |
| 9 623 | `native/track-content-desktop/src/editing_studio/ai_video_pool/quota.rs` |
| 16 773 | `native/track-content-desktop/src/editing_studio/ai_video_pool/tests.rs` |
| 28 480 | `native/track-content-desktop/src/editing_studio/copyright_audit.rs` |
| 30 237 | `native/track-content-desktop/src/project_media_paths.rs` |
| 140 545 | `native/track-content-desktop/src/sites/flow_browser.rs` |
| 1 489 | `native/track-content-desktop/src/sites/flow_browser/provider_provenance.rs` |
| 88 619 | `native/track-content-desktop/src/sites/flow_browser/media_import.rs` |
| 49 323 | `native/track-content-desktop/src/editing_studio/script_visuals.rs` |
| 50 042 | `native/track-content-desktop/src/editing_studio/script_visuals_check.rs` |
| 25 435 | `native/track-content-desktop/src/agent_cli/editing_studio/auto_beats.rs` |
| 138 572 | `native/track-content-desktop/src/editing_studio/timeline_edit.rs` |
| 72 510 | `native/track-content-desktop/src/google_drive/editing_bridge.rs` |
| 42 084 | `native/track-content-desktop/src/editing_studio/retention_audit.rs` |
| 41 058 | `native/track-content-desktop/src/agent_cli/editing_studio/pipeline.rs` |
| 43 670 | `native/track-content-desktop/src/active_planner/verifier/quality.rs` |
| 14 696 | `native/track-content-desktop/src/active_planner/mod.rs` |
| 13 133 | `native/track-content-desktop/src/active_planner/mission.rs` |
| 6 202 | `native/track-content-desktop/src/workspace_hub/mod.rs` |
| 39 143 | `native/track-content-desktop/src/niche_forge/store_skills.rs` |
| 23 863 | `native/track-content-desktop/src/niche_forge/compiler.rs` |
| 3 779 | `native/track-content-desktop/schemas/workspace-channel-request.v1.schema.json` |
| 8 116 | `native/track-content-desktop/schemas/niche-forge-style-request.v1.schema.json` |
| 19 843 | `native/track-content-desktop/schemas/niche-forge-bootstrap-request.v1.schema.json` |
| 7 353 | `native/track-content-desktop/schemas/ai-video-providers.v1.schema.json` |
| 2 208 | `native/track-content-desktop/schemas/media-provenance.v1.schema.json` |
| 68 146 | `native/track-content-desktop/src/agent_cli/editing_studio.rs` |
| 9 747 | `native/track-content-desktop/src/agent_cli/editing_studio/ai_video.rs` |
| 76 916 | `native/track-content-desktop/src/agent_cli/mod.rs` |
| 49 711 | `native/track-content-desktop/src/agent_cli/schemas.rs` |
| 16 778 | `native/track-content-desktop/src/agent_registry/mod.rs` |
| 6 881 | `native/track-content-desktop/src/agent_registry/catalog_cli_ai_video.rs` |
| 18 180 | `native/track-content-desktop/src/agent_registry/tool_governance.rs` |
| 28 696 | `native/track-content-desktop/src/agent_registry/tests.rs` |
| 8 803 | `native/track-content-desktop/src/editing_studio/visual_research_skills.rs` |
| 21 277 | `native/track-content-desktop/src/editing_studio/skills_export.rs` |
| 6 445 | `native/track-content-desktop/src/editing_studio/workflow_delivery_skills.rs` |
| 16 244 | `native/track-content-desktop/src/capability_lab/tech_watch.rs` |
| 11 016 | `native/track-content-desktop/src/google_drive/types.rs` |
| 26 127 | `native/track-content-desktop/src/google_drive/scope.rs` |
| 25 344 | `native/track-content-desktop/src/connections_hub/guides.rs` |
| 13 953 | `native/track-content-desktop/resources/editing-studio/ai-video-providers.v1.json` |
| 1 363 | `native/track-content-desktop/resources/editing-studio/visual-skills/ai_video_hero_and_broll_pool.json` |
| 3 098 | `native/track-content-desktop/resources/editing-studio/visual-skills/ai_video_hero_and_broll_pool.md` |
| 29 971 | `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` |
| 3 796 | `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsAiVideoBadge.svelte` |
| 2 572 | `native/track-content-desktop/tests/ai-video-pool.test.mjs` |
| 3 596 | `native/track-content-desktop/docs/ai-video-pool/colab_ai_video_worker_template.py` |

Tous les fichiers Rust restent largement sous `200 KB` et tous les fichiers UI v2 restent largement sous `45 KB` (Gate 2 **PASS**). Note : `resources/ui-v2/dist/assets/*` et `resources/motion-runtimes/tc-scene-engine.js` ont été régénérés par `pnpm build` (comme attendu).

---

## 5. Revalidation post-audit Cloud

- **Date** : 2026-12-26 23:12:14
- **Contexte** : Application des 3 correctifs d'audit Cloud + correctif 1 ligne de fixture autorisé dans `src/sites/flow_browser/media_import.rs:1977` après arrêt de `Track Content Desktop` (PID `10520`).
- **Contraintes vérifiées** :
  - **Fichiers protégés touchés** : `0` (`Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `src/storage/mod.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte` intacts).
  - **`#[allow(dead_code)]` ajoutés** : `0`.
  - **Commits Git effectués** : `0`.
  - **CPU Cargo / Gate** : `8/8` cœurs logiques (aucun `--jobs 2` / `-Jobs 2`).

### Correctifs appliqués avant la passe finale

1. `src/editing_studio/ai_video_pool/planner.rs:70-77` — `is_ai_video_passage` inclut désormais `passage.target_medium == VisualTargetMedium::AiVideoClip`.
2. `src/editing_studio/ai_video_pool/tests.rs:445-476` — ajout du test unitaire `target_medium_ai_video_clip_is_detected_without_explicit_spec` (passe dans `tc-studio`).
3. `src/editing_studio/timeline_edit.rs:2653-2665` — `insert_asset_clip` retourne `Err(...)` si `max_end <= source_in_us` après retrait de `needs_endcard_trim_ms`.
4. `src/active_planner/verifier/quality.rs:90-125` — `load_shot_list_json` lit `request.artifacts` en priorité 1, puis `project/<folderId>/production/visuals/shot-list.v1.json` en priorité 2, puis `docs/shot-list.v1.json`.
5. `src/sites/flow_browser/media_import.rs:1977` — fixture `rejected_non_media_does_not_consume_batch_bytes_before_the_next_valid_media` mise à jour (`1 → 2`) car la fixture crée désormais les deux sous-dossiers `hub-images` et `hub-videos` dans `&directory`.

### Résultats exacts — Clippy & `cargo test --workspace --bins --tests`

- **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings`** : **PASS** (`0` erreur, `0` warning ; `2.55s` hors re-link, `21.5s` dans le Gate).
- **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests`** : **PASS — 2 548 passés, 0 échoué, 5 ignorés** (zéro flake `worker::tests::media_command_*`, même en parallèle) :

| Cible | Passés | Échoués | Ignorés | Durée (run direct) | Durée (Gate 5) |
|---|---:|---:|---:|---:|---:|
| `tc-agent-cli` (`--lib`) | **302** | 0 | 0 | `7.27s` | `16.69s` |
| `tc-core` (`--lib`) | **132** | 0 | 1 | `12.86s` | `34.17s` |
| `tc-studio` (`--lib`) | **1 297** | 0 | 0 | `74.12s` | `303.98s` |
| `track-content-desktop` (`--bin`) | **405** | 0 | 2 | `14.98s` | `39.27s` |
| `track-content-desktop-agent-update` (`--bin`) | **405** | 0 | 2 | `14.76s` | `37.97s` |
| `tests/no_unprotected_commands.rs` | **7** | 0 | 0 | `24.16s` | `22.84s` |
| **Total** | **2 548** | **0** | **5** | — | **`458.4s`** |

### Résultat exact — `Invoke-MaintenanceGate.ps1` (sans `-SkipTests` ni `-SkipUiBuild`)

- **Statut global** : **PASS — 6/6 PASS (FAIL: 0, WARN: 0)** en `588s`
- **Rapport** : `native/track-content-desktop/docs/maintenance-gate-report.md` (miroir : `G:\My Drive\Allproject\_track_content_desktop_bridge\04_reports\maintenance-gate-report.md`)

| Gate | Statut | Durée | Résumé |
|---|---|---:|---|
| 1. Workspace Hygiene | **PASS** | `3.0s` | No residual artifacts or non-ASCII `.ps1` issues. |
| 2. Modularity Budget | **PASS** | `0.3s` | `Rust >200KB: 0` \| `Rust 100-200KB: 16` \| `UI v2 >45KB: 0` |
| 3. Cargo Check | **PASS** | `0.0s` | `0` compile errors (`--workspace --bins --tests`), proven by clippy pass. |
| 4. Cargo Clippy (`-D warnings`) | **PASS** | `21.5s` | `0` Clippy warnings/errors (`--workspace --bins --tests`). |
| 5. Cargo Test | **PASS** | `458.4s` | `2 548 passed; 0 failed; 5 ignored` sur les 6 cibles ci-dessus. |
| 6. UI v2 (`pnpm check & build`) | **PASS** | `104.7s` | `0` erreur `svelte-check`, `dist` built (entry: `86.7 KB`, largest: `179.9 KB`, total: `2 835.5 KB`, `134` assets). |
