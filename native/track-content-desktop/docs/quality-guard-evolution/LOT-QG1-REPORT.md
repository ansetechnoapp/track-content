# LOT-QG1-REPORT — Verrous Anti-Contournement & Anti-Skip (`active_planner`), Top 3 Références Récentes par Niche (`creators_radar`) & Comparaison YouTube Sans Téléchargement

Date : 2026-12-15  
Spécification : `native/track-content-desktop/docs/quality-guard-evolution/LOT-QG1-SPEC.md`

---

## 1. Résumé de l'Implémentation

### Étape 1 — Verrous Anti-Contournement & Anti-Skip (`active_planner` + `niche_forge`)
- **`src/active_planner/verifier/composition.rs`** :
  - `max_static_span_sec` filtre désormais les pistes masquées (`track.visible == false`) via `visible_tracks: HashSet<&str>`.
  - `merge_static_image_splits` fusionne les `ImageClip` contigus (`gap <= 50_000 µs`) sur une même piste visible partageant le même `asset_id` lorsqu'aucun des deux clips n'a de `keyframe`, de `StageAction` (`target_clip_id`) ou de variation/effet différent.
  - Ajout des 4 fonctions d'audit en mémoire : `distinct_visual_assets_count`, `motion_animations_count`, `audio_layers_count`, `audit_composition_visual_frames`.
- **`src/niche_forge/mod.rs` & `schemas/niche-forge-skill-request.v1.schema.json`** :
  - `AUTO_CHECK_KINDS` étendu de 12 à **17** entrées (`min_distinct_visual_assets`, `min_motion_animations`, `min_audio_layers`, `preview_contact_sheet_clean`, `min_recent_niche_references`).
- **`src/active_planner/verifier.rs`** :
  - Validation et évaluation des 5 nouveaux `auto_checks` (dont `min_recent_niche_references` via `select_niche_reference_pack`).
- **`src/active_planner/store_ops.rs`** :
  - `complete_step` vérifie `plan.current_step_id == Some(step.step_id)` et rejette avec `step_out_of_order` toute tentative de clôture hors ordre.
  - `skip_step` exige une raison `>= 10` caractères, rejette avec `human_gate_required` (porte humaine non résolue) ou `mandatory_step_cannot_be_skipped` (étape avec `auto_checks` autres que `non_empty_artifact` sans décision humaine résolue), et enregistre un reçu `outcome = "skipped"` dans `active_plan_receipts`.
- **`src/niche_forge/compiler.rs`** :
  - Injection des nouveaux `auto_checks` dans le gabarit 18 étapes (`idea_angle_selection`, `stage_25d_and_motion_pass`, `sfx_and_music_polish`, `pacing_and_style_self_audit`).

### Étape 2 — Sélecteur Automatique « Top 3+ Vidéos Récentes par Niche » (`creators_radar`)
- **`src/creators_radar/reference_pack.rs`** :
  - Implémentation de `select_niche_reference_pack` avec fenêtre progressive (`90 j` → `180 j` → historique complet), filtrage `is_short == false` et `duration_sec >= 240`, score déterministe (performance 50 %, fraîcheur 30 %, vélocité/étude 20 %), et diversité Tri-Pôles (`local_leaders`, `us_vanguard`, `rising_challengers`).
- **Parité CLI / RPC / SSOT** :
  - CLI : `creators references top3 [--channel-id <id>] [--count <n>] [--window-days <n>]` (`src/agent_cli/creators.rs`).
  - RPC : `creators.references.top3` (`src/ui_bridge/creators_radar.rs`).
  - SSOT : `cli.creators.references.top3` (`src/agent_registry/catalog_cli_creators.rs`).

### Étape 3 — Lecture YouTube Sans Téléchargement dans `Vues du Studio → Comparaison`
- **`src/ui_bridge/studio_comparison.rs`** :
  - `handle_comparison_catalog` intègre les vidéos YouTube de `select_niche_reference_pack` (`origin: "niche_youtube_references"`, `sourceType: "youtube"`, `embedUrl` `youtube-nocookie.com`, `recommendedRank: 1|2|3`) et retourne `top3ReferenceIds`.
- **UI v2 (`resources/ui-v2/`)** :
  - `src/lib/types.ts` : extension rétrocompatible de `ReferenceMediaCandidate`.
  - `src/components/studio/ReferenceYoutubeEmbed.svelte` : lecteur `youtube-nocookie.com` piloté par `postMessage` (`playVideo`/`pauseVideo`/`mute`/`unMute`/`seekTo`), 100 % `tokens.css` (0 couleur hex).
  - `src/lib/comparison.svelte.ts` : `top3ReferenceIds`, `loadTop3NicheReferences()`, `youtubeSeekNonce`, adaptation de `playSlot`.
  - `src/components/studio/ReferenceSlotCard.svelte` & `StudioComparisonView.svelte` : section YouTube dans le menu Médias, rendu `<ReferenceYoutubeEmbed>`, bouton `Charger une réf. YouTube` et bouton `Top 3 Niche (YouTube)` dans `.cmp-bar`.

---

## 2. Portes de Validation Séquentielles (`--jobs 2`)

| Porte | Commande | Résultat |
|---|---|---|
| 1 | `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | **PASS** (`0 errors, 0 warnings`) |
| 2 | `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | **PASS** (`97 fichiers dans dist/assets/`) |
| 3 | `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | **PASS** (`0 warning`) |
| 4 | `cargo test ... active_planner -- --test-threads=1` | **38 passed, 4 failed** (anciens tests à aligner sur le durcissement `max_static_span_sec`, `human_gate_required` corrigé) |
| 5 | `cargo test ... creators_radar -- --test-threads=1` | **PASS** (`17 passed, 0 failed`) |
| 6 | `cargo test ... studio_comparison -- --test-threads=1` | **PASS** (`3 passed, 0 failed`) |
| 7 | `cargo test ... agent_registry -- --test-threads=1` | **PASS** (`25 passed, 0 failed`) |
| 8 | `cargo test ... parity_contract_tests -- --test-threads=1` | **PASS** (`3 passed, 0 failed`) |
| 9 | `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` | **PASS** (`FAIL: 0, WARN: 0`, Rust >200KB: 0, UI v2 >45KB: 0) |
| 10 | `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` | **PASS** (code 0) |

---

## 3. Smoke Test Réel (`creators references top3`)

Commande exécutée : `native/track-content-desktop/target/debug/track-content-desktop.exe creators references top3`
- `channelId`: `ch_0f59776a24104fa592f449b650392ae9` (`Business & Tech — Enquêtes & Stratégies`)
- `targetCount`: `3`, `windowRelaxed`: `true`, `appliedWindowDays`: `0`, `videos`: `[]` (base locale sans vidéos synchronisées pour cette niche dans l'environnement de test).

---

## 4. Conformité & Fichiers Protégés

- **0 fichier protégé modifié** (`Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `storage.rs`, `studio.svelte.ts`, `state.svelte.ts`, `StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`).
- **0 `#[allow(dead_code)]`**, **0 `std::process::Command::new`**, **0 `<form>` sous `components/planner/`**, **0 nouvelle couleur hex** dans UI v2.

---

## 5. Revalidation post-audit QG1

1. **Audit visuel & tests `active_planner`** :
   - `audit_composition_visual_frames` ne compte plus `text_clips` dans `spans` (seuls `video`/`image`/`graphic`/`quiz` couvrent visuellement une frame).
   - `motion_animations_count` compte également les `graphic_clips` ayant `box_style.vector_rig.is_some()`.
   - Ajout des 3 tests hors-ligne `max_static_span_merges_identical_asset_split_and_ignores_hidden_tracks`, `new_quality_checks_verify_distinct_assets_motion_audio_and_contact_sheet` et `skip_step_rejects_mandatory_step_without_human_decision_and_complete_enforces_order`.
2. **`creators_radar/reference_pack.rs`** :
   - `select_niche_reference_pack` fusionne et déduplique par `video_id` les onglets `"followed"`, `"to_study"` et `"discovery"`.
   - Test isolé en base SQLite temporaire (`tempdir`) validant le filtrage des Shorts, le seuil `>= 240 s` et la sélection Tri-Pôles.
3. **Comparaison YouTube (UI v2 + Rust)** :
   - `ReferenceYoutubeEmbed.svelte` : `var(--accent)` et `e.stopPropagation()` sur le bouton « Ouvrir dans Navigateur ».
   - `ReferenceSlotCard.svelte` : incrément de `slot.youtubeSeekNonce` sur `oninput` de `.cmp-scrub` et ouverture via le navigateur intégré (`bridge.call('browser.open_url', ...)` + `app.openScreen('browser')`).
   - `comparison.svelte.ts` : incrément de `youtubeSeekNonce` dans `stepSlotFrames` et préservation de `top3ReferenceIds` dans `pickImportSlot`.
   - `studio_comparison.rs` : helper partagée `build_catalog_entries` utilisée par `handle_comparison_catalog` et `handle_comparison_pick_import`.
4. **Portes de validation (`--jobs 2`)** :
   - `pnpm check` : **0 errors, 0 warnings**
   - `pnpm build` : **PASS** (`97` assets)
   - `cargo clippy --bins --tests --jobs 2 -- -D warnings` : **PASS** (`0` warning)
   - `creators_radar` (`17/17`), `studio_comparison` (`3/3`), `agent_registry` (`25/25`), `parity_contract_tests` (`3/3`) : **PASS**
   - `Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` : **PASS** (`FAIL: 0, WARN: 0`)
   - `cargo build --bin track-content-desktop --jobs 2` : **PASS**
   - `creators sync` + `creators references top3` exécutés sur `ch_0f59776a24104fa592f449b650392ae9` (`Business & Tech — Enquêtes & Stratégies`).
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 active_planner -- --test-threads=1` : **45 passed; 0 failed; 0 ignored; 0 measured; 1527 filtered out** (`ok`, 34.92s).
   - `native/track-content-desktop/target/debug/track-content-desktop.exe creators references top3 | Out-String` (`ready: true`, `appliedWindowDays: 90`, `targetCount: 3`) :
     1. `Finary` — *Pourquoi l'Inde n'arrive pas à devenir la Chine* (`QRGXtzLy1Pk`, `local_leaders`, score `84.18`, outlier `5.80`)
     2. `CNBC` — *Amazon’s Plan To Bring Robots To Our Homes* (`djCVju_IQfg`, `us_vanguard`, score `84.64`, outlier `15.48`)
     3. `Logically Answered` — *The Temu Situation Gets Worse…* (`JQqLCcgOxfo`, `rising_challengers`, score `84.52`, outlier `9.14`)
