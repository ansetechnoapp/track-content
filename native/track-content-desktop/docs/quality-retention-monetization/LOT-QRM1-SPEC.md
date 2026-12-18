# LOT-QRM1-SPEC — Verrouillage Anti-Slop, Rétention Dynamique (Hook 0–30 s) & Monétisation YPP dans `active_planner`

Date : 2026-12-17  
Plan directeur : `native/track-content-desktop/docs/quality-retention-monetization/MASTER-PLAN.md`  
Périmètre : **Backend Rust + Schémas JSON v1 + CLI + RPC + SSOT + Tests hors-ligne** *(aucune modification UI v2 dans ce lot)*  
Rapport obligatoire en fin de mission : `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM1-REPORT.md`

---

## 0. Garde-Fous Absolus & Pré-Vérifications

1. **11 fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :**
   - `native/track-content-desktop/Cargo.toml` et `Cargo.lock`
   - `native/track-content-desktop/resources/ui-v2/package.json` et `pnpm-lock.yaml`
   - `native/track-content-desktop/src/storage.rs`
   - `native/track-content-desktop/src/editing_studio/text_audio.rs`
   - `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
   - `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
   - `scripts/bridge-watch.ps1`
   - *Note :* ne modifier aucun fichier sous `resources/ui-v2/` dans QRM1.
2. **Hygiène Rust obligatoire :** `0 #[allow(dead_code)]`, `0 std::process::Command::new`, `0` warning Clippy (`--bins --tests -- -D warnings`), tests 100 % hors-ligne.
3. **Budget modularité :**
   - `src/editing_studio/retention_audit.rs` : `8 178` o actuellement → rester **`< 18 000` o**.
   - `src/editing_studio/copyright_audit.rs` : `10 673` o actuellement → rester **`< 14 000` o**.
   - `src/active_planner/verifier.rs` : `30 901` o actuellement → déléguer les 4 nouveaux checks dans un nouveau sous-module **`src/active_planner/verifier/quality.rs`** (**`< 14 000` o**), garder `verifier.rs` **`< 35 000` o**.
   - `src/niche_forge/compiler.rs` : `20 547` o actuellement → rester **`< 24 000` o**.
   - `src/niche_forge/mod.rs` : `11 734` o actuellement → rester **`< 14 000` o**.
4. **Ne pas affaiblir QG1 :** ne rien retirer de `src/active_planner/verifier/composition.rs` ni de `src/active_planner/store_ops.rs`.

---

## 1. Étape 1 — Durcir `retention_audit.rs` (Seuil Niche Dynamique, Anti-Split & Hook 0–30 s)

Fichier : `native/track-content-desktop/src/editing_studio/retention_audit.rs` *(ne pas importer `active_planner` — garder le DAG acyclique)*.

1. **Nouvelle configuration publique `RetentionAuditConfig` :**
   ```rust
   pub const DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC: f64 = 4.5;
   pub const DEFAULT_RETENTION_HOOK_WINDOW_SEC: f64 = 30.0;

   #[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
   #[serde(rename_all = "camelCase")]
   pub struct RetentionAuditConfig {
       pub max_static_span_sec: f64,
       pub hook_window_sec: f64,
   }

   impl Default for RetentionAuditConfig {
       fn default() -> Self {
           Self {
               max_static_span_sec: DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC,
               hook_window_sec: DEFAULT_RETENTION_HOOK_WINDOW_SEC,
           }
       }
   }
   ```
   *(Aligné sur `PacingRules::default().max_static_span_sec = 4.5` de `src/niche_forge/store_skills.rs`.)*
2. **Enrichir `RetentionDashboardReport` (rétrocompatible UI v2) :**
   - Ajouter `pub max_static_span_sec: f64` et `pub hook_window_sec: f64` (sérialisés en `maxStaticSpanSec`, `hookWindowSec`).
3. **Créer `pub fn audit_composition_retention_with_config(comp: &Composition, config: &RetentionAuditConfig) -> RetentionDashboardReport` :**
   - Borner `let max_static_span_sec = config.max_static_span_sec.clamp(1.0, 30.0);` (si non fini, utiliser `4.5`).
   - Borner `let hook_window_sec = config.hook_window_sec.clamp(5.0, 90.0);` (si non fini, utiliser `30.0`).
   - `let max_static_us = (max_static_span_sec * 1_000_000.0) as i64;`
   - `let hook_window_us = (hook_window_sec * 1_000_000.0) as i64;`
   - **Pistes visibles et clips actifs uniquement :** construire `visible_tracks: HashSet<&str>` (`t.visible`) et ignorer `comp.disabled_clip_ids`.
   - **Hook 0–`hook_window_sec` (défaut 0–30 s) sans triche hors-fenêtre :**
     - Collecter les `clip_id` visuels (vidéo/image/texte/graphique) actifs sur piste visible démarrant `< hook_window_us`.
     - `has_visual_hook` = au moins un clip vidéo ou image actif sur piste visible démarrant `< hook_window_us`.
     - `has_audio_hook` = au moins un clip audio actif démarrant `< hook_window_us`.
     - `hook_events` = nombre de `text_clips` actifs sur piste visible `< hook_window_us` + `keyframes` dont le `clip_id` appartient à un clip visuel démarrant `< hook_window_us` + `stage_actions` dont le `target_clip_id` appartient à un clip visuel démarrant `< hook_window_us` + transitions liées à un clip visuel démarrant `< hook_window_us` (inspecter le type réel de `comp.clip_transitions` dans `composition.rs` pour filtrer par son champ `clip_id` / `from_clip_id` / `to_clip_id` ; s'il n'a aucun `clip_id` exploitable, compter en plafonnant au nombre de transitions sans dépasser 1 événement par clip du hook).
     - Si `hook_events < 2`, émettre `WEAK_HOOK` (`duration_us: hook_window_us`, message incluant la fenêtre réelle `format!("Hook 0-{hook_window_sec:.0} s pauvre en événements visuels/sonores.")`).
   - **Anti-split sur les images fixes (suppression de la faille « 2 × 3 s ») :**
     - Ajouter une fonction pure privée `collect_effective_static_image_spans(comp, &visible_tracks) -> Vec<(String, i64, i64)>` qui trie les `image_clips` actifs sur pistes visibles par `(track_id, start_us)` et fusionne deux clips contigus (`next.track_id == prev.track_id`, `gap <= 50_000` µs, même `asset_id`) dès qu'aucun des deux n'a de `keyframe` ni de `stage_action` ni d'effet (`clip_effects` non vide) et que leurs `clip_visual_variations` sont identiques.
     - Pour chaque `video_clip` actif sur piste visible : si `v.duration_us > max_static_us && !has_kf && !has_fx && !has_stage_action` → `static_count += 1` + hotspot `STATIC_HOLD_TOO_LONG` citant le seuil dynamique `{max_static_span_sec:.1} s`.
     - Pour chaque `(first_clip_id, start_us, span_us)` issu d'images fusionnées : si `span_us > max_static_us` (un segment fusionné est déjà garanti sans kf/action/fx ; pour un clip isolé non fusionné, vérifier aussi `!has_kf && !has_fx && !has_stage_action`) → `static_count += 1` + hotspot `STATIC_HOLD_TOO_LONG` citant le seuil dynamique `{max_static_span_sec:.1} s`.
   - **Conserver intact :** `audio_score`, `captions_score`, `audit_composition_copyright(comp)`, calcul `retention_score = (hook + pacing + audio + captions) / 4`, et `verdict` (`cr.blocker_count > 0` prioritaire).
   - **Wrapper rétrocompatible :**
     ```rust
     pub fn audit_composition_retention(comp: &Composition) -> RetentionDashboardReport {
         audit_composition_retention_with_config(comp, &RetentionAuditConfig::default())
     }
     ```
4. **Tests unitaires à ajouter dans `retention_audit.rs` :**
   - Conserver `small_agent_end_to_end_studio_loop_benchmark` intact et vert.
   - Ajouter `retention_audit_uses_niche_threshold_and_merges_static_image_splits` :
     - 2 `ImageClip` contigus du même `asset_id` de `2.5 s` chacun (= `5.0 s` fusionnés) sans animation → PASS à `max_static_span_sec = 6.0`, FAIL (`STATIC_HOLD_TOO_LONG`) à `max_static_span_sec = 4.0`.
   - Ajouter `retention_audit_hook_window_ignores_late_keyframes_after_30s` :
     - Des keyframes posés uniquement à `t = 45 s` (clip démarrant à `45_000_000` µs) ne gonflent plus `hook_score` sur la fenêtre `0–30 s`.

---

## 2. Étape 2 — Affiner la Détection Voix IA dans `copyright_audit.rs`

Fichier : `native/track-content-desktop/src/editing_studio/copyright_audit.rs` (`10 673` o).

- Juste après le bloc `if clip.voiceover_generation.is_some() { ... }`, ajouter une détection `else if clip.kind == AudioClipKind::Voiceover` sur `asset_meta` pour les marqueurs `["elevenlabs", "gemini_tts", "edge_tts", "kokoro", "tts_"]` :
  - Mettre `synthetic_disclosure_recommended = true` et pousser un `CopyrightFinding { code: "SYNTHETIC_VOICEOVER", severity: "info", ... }` (zéro pénalité, zéro bloquant — pure traçabilité de déclaration YouTube Studio).
- Vérifier que les **4 tests existants** restent verts (`clean_composition_scores_100_pass`, `unverified_music_and_long_video_trigger_warnings`, `missing_audio_blocks_monetization`, `missing_link_cc0_is_not_blocked_and_veo_video_flags_ai`) et ajouter une assertion `SYNTHETIC_VOICEOVER` sur un voiceover `gemini_tts_intro.wav` sans `voiceover_generation`.

---

## 3. Étape 3 — Résolution Niche, CLI, RPC & Schéma `studio-retention-audit-request.v1`

1. **`native/track-content-desktop/src/editing_studio/retention_audit.rs` :** ajouter un helper pur (sans dépendance circulaire vers `niche_forge`) `pub fn load_channel_retention_config_from_db(project_id: &str) -> RetentionAuditConfig` qui :
   - Ouvre `Database::open()` (sur erreur, retourne `RetentionAuditConfig::default()`).
   - Cherche si une ligne `active_plans` existe pour `project_id` afin de récupérer `(account_id, channel_id)`, puis lit `pacing_rules_json` dans `niche_style_profiles` pour en extraire `maxStaticSpanSec` (repli `4.5`). *(Tolérer l'absence de table en base neuve.)*
2. **`native/track-content-desktop/src/agent_cli/editing_studio/supervision.rs` :**
   - Dans `run_retention("audit", args)`, lire les flags optionnels `--max-static-span-sec <f64>` et `--hook-window-sec <f64>`.
   - Si absents, initialiser depuis `load_channel_retention_config_from_db(&comp.project_id)`.
   - Appeler `audit_composition_retention_with_config(&comp, &cfg)`.
3. **`native/track-content-desktop/src/ui_bridge/studio_x7_ops.rs` :**
   - Dans `"studio.retention.audit"`, lire `maxStaticSpanSec` / `max_static_span_sec` et `hookWindowSec` / `hook_window_sec` depuis `params`, sinon `load_channel_retention_config_from_db(&comp.project_id)`.
   - Appeler `audit_composition_retention_with_config(&comp, &cfg)`.
4. **`native/track-content-desktop/schemas/studio-retention-audit-request.v1.schema.json` :**
   - Ajouter dans `"properties"` (en gardant `"additionalProperties": false`) :
     - `"maxStaticSpanSec": { "type": "number", "minimum": 1.0, "maximum": 30.0 }`
     - `"hookWindowSec": { "type": "number", "minimum": 5.0, "maximum": 90.0 }`
5. **`native/track-content-desktop/src/agent_registry/catalog_cli_studio_ext.rs` :**
   - Mettre à jour la chaîne `usage` / description de `cli.editing_studio.retention.audit` avec `[--max-static-span-sec <n>] [--hook-window-sec <n>]`.

---

## 4. Étape 4 — Étendre `AUTO_CHECK_KINDS` (17 → 21) & Synchroniser les 6 Schémas JSON v1

1. **`native/track-content-desktop/src/niche_forge/mod.rs` (ligne 25) :**
   Passer `pub const AUTO_CHECK_KINDS: [&str; 21]` en ajoutant à la fin :
   - `"min_retention_score"`
   - `"min_monetization_score"`
   - `"zero_copyright_blockers"`
   - `"synthetic_disclosure_checked"`
2. **Synchroniser à l'identique les 6 schémas JSON v1 (corrige aussi la dette QG1 des 5 schémas restés à 12 !) :**
   Liste complète des 21 valeurs :
   `["non_empty_artifact", "file_exists", "max_static_span_sec", "target_lufs_range", "has_world_applied", "zero_clip_overlap", "min_clip_count", "min_audio_clip_count", "composition_exists", "min_word_count", "human_decision_resolved", "custom_receipt_flag", "min_distinct_visual_assets", "min_motion_animations", "min_audio_layers", "preview_contact_sheet_clean", "min_recent_niche_references", "min_retention_score", "min_monetization_score", "zero_copyright_blockers", "synthetic_disclosure_checked"]`
   Fichiers à mettre à jour :
   - `native/track-content-desktop/schemas/niche-forge-skill-request.v1.schema.json`
   - `native/track-content-desktop/schemas/niche-forge-template-request.v1.schema.json`
   - `native/track-content-desktop/schemas/active-planner-project-skill-request.v1.schema.json`
   - `native/track-content-desktop/schemas/active-planner-update-step-request.v1.schema.json`
   - `native/track-content-desktop/schemas/active-planner-insert-step-request.v1.schema.json`
   - `native/track-content-desktop/schemas/channel-plan-item-request.v1.schema.json`
   *(Vérifier par recherche `rg` qu'aucun autre schéma sous `schemas/` ne contient `"max_static_span_sec"`.)*

---

## 5. Étape 5 — Brancher `retention_audit` & `copyright_audit` dans `active_planner/verifier/`

1. **Créer `native/track-content-desktop/src/active_planner/verifier/quality.rs` (`< 14 000` o) :**
   - `pub(super) fn resolve_niche_retention_config(store: &ActivePlannerStore, plan: &ActivePlanRecord) -> RetentionAuditConfig` :
     - Interroge directement `store.database.connection` :
       `SELECT pacing_rules_json FROM niche_style_profiles WHERE account_id=?1 AND channel_id=?2`
       (tolérer erreur / absent → `RetentionAuditConfig::default()`).
     - Extrait `maxStaticSpanSec` (repli `4.5`, clamp `1.0..=30.0`) et fixe `hook_window_sec = 30.0`.
   - `pub(super) fn evaluate_quality_check(store, plan, request, composition, check) -> Option<PlanCheckResult>` :
     - **`"min_retention_score"` :**
       - Si `composition` est `None` → FAIL (`"Aucune composition active pour auditer la rétention."`).
       - `let cfg = resolve_niche_retention_config(store, plan);`
       - `let report = audit_composition_retention_with_config(comp, &cfg);`
       - `let measured = f64::from(report.retention_score);`
       - `let expected = check.value.as_f64().unwrap_or(75.0);`
       - Comparer via `compare(measured, &check.operator, expected)`.
       - `measured` JSON : `{ retentionScore, threshold, maxStaticSpanSec, hookWindowSec, hookScore, pacingScore, audioScore, captionsScore, monetizationScore, hotspotCount }`.
     - **`"min_monetization_score"` :**
       - Si `composition` est `None` → FAIL.
       - `let cr = audit_composition_copyright(comp);`
       - `let measured = f64::from(cr.monetization_score);`
       - `let expected = check.value.as_f64().unwrap_or(80.0);`
       - `measured` JSON : `{ monetizationScore, threshold, verdict, blockerCount, warningCount }`.
     - **`"zero_copyright_blockers"` :**
       - Si `composition` est `None` → FAIL.
       - `let cr = audit_composition_copyright(comp);`
       - `let passed = cr.blocker_count == 0;`
       - `measured` JSON : `{ blockerCount, warningCount, verdict }`.
     - **`"synthetic_disclosure_checked"` :**
       - Si `composition` est `None` → FAIL.
       - `let cr = audit_composition_copyright(comp);`
       - Si `!cr.synthetic_disclosure_recommended` → PASS (`{ syntheticDisclosureRecommended: false, required: false, checked: false }`).
       - Sinon, lire le booléen dans `request.flags` ou `request.metrics` sous `"syntheticDisclosureChecked"` ou `"synthetic_disclosure_checked"`. PASS uniquement si égal à `Value::Bool(true)`.
       - Message d'échec actionnable : `"Contenu synthétique IA détecté : vérifiez la déclaration contenu modifié/synthétique dans YouTube Studio puis passez flags.syntheticDisclosureChecked: true."`.
     - `_ => None`.
2. **Modifier `native/track-content-desktop/src/active_planner/verifier.rs` :**
   - Déclarer `mod quality;` sous `pub(super) mod composition;`.
   - Dans `validate_checks()` :
     - `"min_retention_score" | "min_monetization_score"` : `value` fini dans `0.0..=100.0` et opérateur parmi `"eq" | "lte" | "gte"`.
     - `"zero_copyright_blockers" | "synthetic_disclosure_checked"` : `check.operator == "exists" || matches!(&check.value, Value::Bool(true))`.
   - Dans `evaluate()` : ajouter `"min_retention_score" | "min_monetization_score" | "zero_copyright_blockers" | "synthetic_disclosure_checked"` au `matches!` qui charge `load_composition(store, plan, request)?`.
   - Dans `evaluate_check()` : avant `other =>`, déléguer `if let Some(res) = quality::evaluate_quality_check(store, plan, request, composition, check) { return res; }`.
   - Dans `src/niche_forge/store_skills.rs` (`validate_checks`) : vérifié, accepte déjà automatiquement tout élément présent dans `AUTO_CHECK_KINDS`.

---

## 6. Étape 6 — Injecter les Portes YPP & Rétention dans `niche_forge/compiler.rs`

Fichier : `native/track-content-desktop/src/niche_forge/compiler.rs` (`style_checks()`, autour des lignes 220–295).

Ajouter dans le `match step_key` :
- **`"pacing_and_style_self_audit"`** *(conserver les 3 checks existants + ajouter 2 = 5 checks)* :
  - `check("min_retention_score", "gte", json!(75), "Score de rétention ≥ 75/100")`
  - `check("zero_copyright_blockers", "eq", json!(true), "Zéro bloqueur droit d'auteur")`
- **`"final_export_and_archive"`** *(nouvelle branche dans `style_checks` → 3 checks + `human_decision_resolved` ajouté automatiquement = 4 checks)* :
  - `check("min_monetization_score", "gte", json!(80), "Score monétisation YPP ≥ 80/100")`
  - `check("zero_copyright_blockers", "eq", json!(true), "Zéro bloqueur droit d'auteur")`
  - `check("synthetic_disclosure_checked", "eq", json!(true), "Déclaration contenu synthétique IA vérifiée")`

*(Vérifier que `active-planner next` reste largement `<= 6 000` octets sur chacune des 18 étapes.)*

---

## 7. Étape 7 — Tests Hors-Ligne Obligatoires & Fixture E2E

1. **`native/track-content-desktop/src/channel_plan/e2e_multi_episode_tests.rs` :**
   - Dans `save_clean_composition()`, donner à `aud-2` (`kind: "music"`) un asset dédié `"asset-mus-cc0"` (`path: "media/music_cc0.wav"`, `name: "Ambient Bed CC0"`) afin que le chemin nominal teste une vraie musique libre de droits (score monétisation `100`, `0` bloqueur).
   - Vérifier que `multi_episode_unified_loop_forge_to_episode2_inherits_promotions` passe intégralement avec les nouveaux checks des étapes 15 et 18 (notamment `synthetic_disclosure_checked` qui auto-passe sans marqueur IA).
2. **`native/track-content-desktop/src/active_planner/verifier/quality.rs` (`#[cfg(test)]`) ou `active_planner/tests.rs` :**
   Ajouter **4 tests unitaires hors-ligne** (dans un `#[cfg(test)] mod tests` propre avec base SQLite temporaire isolée et `tmp_dir` nettoyé) :
   - `quality_checks_block_unverified_music_and_missing_audio_blocker` (étape 18 refusée si `MISSING_AUDIO_SOURCE` ou musique non vérifiée abaissant `monetization_score < 80`).
   - `quality_checks_enforce_synthetic_disclosure_flag_when_ai_media_present` (asset `veo_hook.mp4` ou voiceover `gemini_tts_voice.wav` : échoue sans flag, réussit avec `flags.syntheticDisclosureChecked: true`).
   - `quality_checks_resolve_niche_max_static_span_from_style_profile` (2 images contiguës de `2.5 s` fusionnées : échoue si `niche_style_profiles.pacing_rules_json` fixe `maxStaticSpanSec: 4.0`, passe si `6.0`).
   - `qrm1_schema_enum_parity_across_all_six_request_schemas` (lit les 6 fichiers JSON sous `schemas/` et asserte que chacun contient **exactement** les **21** `AUTO_CHECK_KINDS` — garantit zéro dérive future).
3. **Vérifier les tests existants de `niche_forge` :** si un test asserte un nombre figé d'`auto_checks` sur `pacing_and_style_self_audit` ou `final_export_and_archive`, mettre à jour l'assertion attendue (`5` et `4`) **sans retirer aucun contrôle**.

---

## 8. Étape 8 — Portes de Validation Séquentielles (8 cœurs logiques) & Rapport

Exécuter **séquentiellement** (une commande à la fois, attendre code retour `0` avant la suivante) :

1. **Intégrité fichiers protégés, hygiène & tailles :** `git diff --name-only` confirmant `0` modification sur les 11 fichiers protégés et sur `resources/ui-v2/**` ; `0 #[allow(dead_code)]` ; `0 Command::new` ; tailles exactes en octets via `Get-Item` pour chaque fichier créé/modifié.
2. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings`** → `0` warning, `0` erreur.
3. **Suites ciblées (`-- --test-threads=1`) :**
   - `retention_audit`
   - `copyright_audit`
   - `niche_forge`
   - `active_planner`
   - `channel_plan` (inclut `e2e_multi_episode_tests`)
   - `agent_registry` (inclut `zero_isolated_tools_contract`)
   - `schemas`
   - `parity_contract_tests`
   - `no_unprotected_commands`
4. **`powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1`** (complet **6/6** sans `-SkipTests` → `PASS`, `FAIL: 0`, `WARN: 0`).
5. **`cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`** *(si Desktop est ouvert et verrouille l'exe sous Windows, le noter explicitement dans le rapport au lieu de tuer le processus utilisateur sans accord)*.
6. **2 smoke tests CLI réels (sur projet existant sans le modifier) :**
   - `editing-studio retention audit --max-static-span-sec 4.0 --hook-window-sec 30` (vérifier `maxStaticSpanSec: 4.0` et `hookWindowSec: 30.0` dans le JSON).
   - `agent search "retention audit"` (vérifier le `usage` SSOT mis à jour).
7. **Rédiger `native/track-content-desktop/docs/quality-retention-monetization/LOT-QRM1-REPORT.md`** contenant :
   - Tableau des fichiers créés/modifiés + tailles exactes en octets.
   - Preuve d'intégrité des 11 fichiers protégés et `0` fichier `resources/ui-v2/` modifié.
   - Résultats exacts de Clippy, des 9 suites ciblées, d'`Invoke-MaintenanceGate.ps1` 6/6 et des 2 smoke tests CLI.
   - Vérification explicite `active-planner next <= 6 000` octets (taille relevée).
