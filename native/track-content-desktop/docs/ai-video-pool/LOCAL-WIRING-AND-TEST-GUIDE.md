# Guide de Raccordement Chirurgical & Exécution des Tests — Lots L1 → L3

Ce bundle (`tc_v1.202.0_ai_video_pool_l1_to_l3.zip`, appliqué en mode `code-only`) a déjà déposé **100 % des nouveaux modules L1 + L2 + L3** ainsi que `copyright_audit.rs` mis à jour.

Pour éviter tout risque d'écrasement sur les gros fichiers existants, l'agent local n'a qu'à appliquer **ces 9 raccordements chirurgicaux exacts** (quelques lignes par fichier), puis exécuter toute la suite de tests et écrire `native/track-content-desktop/docs/ai-video-pool/L1-L3-LOCAL-TEST-REPORT.md`.

## 1. Raccordements Chirurgicaux (9 points exacts)

0. **Déplacer les 2 scripts `agent-control/` déjà livrés hors périmètre watcher :** déplacer `docs/ai-video-pool/staging/flow-video-plan.mjs` et `docs/ai-video-pool/staging/ai-video-collect.mjs` vers `native/track-content-desktop/agent-control/` puis supprimer le dossier temporaire `docs/ai-video-pool/staging/`.
1. **`src/editing_studio/mod.rs`** : ajouter `pub mod ai_video_pool;` (ordre alphabétique en tête des modules).
2. **`src/project_media_paths.rs`** : ajouter `GeneratedVideo` à `ProjectMediaCategory` (`Self::GeneratedVideo => &["02_generations", "ai_videos"]`) et passer `STANDARD` à `[Self; 7]`.
3. **`src/sites/flow_browser.rs` + `src/sites/flow_browser/media_import.rs`** :
   - Dans `flow_browser.rs` : ajouter `#[path = "flow_browser/provider_provenance.rs"] mod provider_provenance;`.
   - Dans `media_import.rs` : préparer `hub_videos_directory` + `hub_videos_staging_directory` (`ProjectMediaCategory::GeneratedVideo`), persister les vidéos (`kind == "video"`) dans `hub_videos_directory` (comme `persist_image_in_hub`), autoriser `in_video_hub` dans `verify_resume_files` (l.516) et `verify_artifact` (l.1368), et appeler `super::provider_provenance::seal_browser_import_provenance(&self.project.project_id, &self.page, kind, &hash, None)` pour fusionner le résumé dans `metadata`.
4. **`src/editing_studio/script_visuals.rs` + `script_visuals_check.rs` + `src/agent_cli/editing_studio/auto_beats.rs`** :
   - Ajouter `AiVideoClip` à `VisualTargetMedium` (`label`: `"Clip vidéo IA"`), gérer `VisualTargetMedium::AiVideoClip` dans `ok_for_medium` (`script_visuals_check.rs:599`, accepte vidéo ou repli `FlowImage`/`MotionGraphic`) et `medium_key` (`auto_beats.rs:119` -> `"ai_video_clip"`).
5. **`src/editing_studio/timeline_edit.rs` (`insert_asset_clip`, l.2640) + `src/google_drive/editing_bridge.rs` (l.763)** :
   - À l'insertion d'un `VideoClip`, consulter `ai_video_pool::provenance_store::get_provenance` (via `Database::open().ok()`): si `prov.is_ai_video() && prov.has_embedded_ai_audio`, insérer `clip_id` dans `source_audio_muted_clip_ids`; si `prov.needs_endcard_trim_ms > 0`, rogner la durée maximale à `asset.duration_us - needs_endcard_trim_ms * 1000`.
6. **`src/editing_studio/retention_audit.rs` (l.654) + `src/agent_cli/editing_studio/pipeline.rs` (`cmd_delivery_gate`, l.831)** :
   - Dans `retention_audit.rs:654`, remplacer `ok: true` par `ok: cr.blocker_count == 0 && retention_score >= 75`.
   - Dans `pipeline.rs:831`, appeler aussi `audit_composition_copyright_from_db(&comp, true)` et pousser un blocker si `cr.blocker_count > 0`.
7. **`src/active_planner/verifier/quality.rs` + `src/active_planner/{mod.rs, mission.rs}` + `src/workspace_hub/mod.rs` + `src/niche_forge/{compiler.rs, store_skills.rs}` + 3 schémas niche/channel** :
   - Dans `quality.rs`: résoudre `project/<folderId>/production/visuals/shot-list.v1.json` en priorité dans `load_shot_list_json`, mesurer `shot_list_zero_cost_discipline` en **% de durée** (`ai_duration_us / total_duration_us`), et hydrater `load_provenance_map_for_hashes(&store.database.connection, ...)` dans `min_monetization_score` / `zero_copyright_blockers` / `synthetic_disclosure_checked`.
   - Ajouter `max_ai_video_share_pct` (20), `max_ai_video_clips` (8), `monetization_safe_only` (true) dans `ChannelDna`, `VisualGrammar` (`store_skills.rs:252`), `MissionStyleHints` (`mod.rs`/`mission.rs`), et les 3 schémas (`workspace-channel-request`, `niche-forge-style-request`, `niche-forge-bootstrap-request`).
   - Dans `niche_forge/compiler.rs`: ajouter la branche `broll_and_archive_sourcing` dans `default_commands` (`editing-studio ai-video pool-status`, `editing-studio skills show visual_research ai_video_hero_and_broll_pool`).
8. **CLI, Registre, Schémas, Gouvernance, Skill #11, Veille, Drive L3 & UI v2** :
   - `src/agent_cli/editing_studio.rs` : `pub mod ai_video;` + aide commande.
   - `src/agent_cli/mod.rs` : `[command, group, rest @ ..] if command == "editing-studio" && group == "ai-video" => editing_studio::ai_video::handle(rest),`.
   - `src/agent_registry/mod.rs` : `pub mod catalog_cli_ai_video;` + `all.extend(catalog_cli_ai_video::cli_ai_video_commands());`.
   - `src/agent_cli/schemas.rs` : ajouter `schema!("ai-video-providers.v1.schema.json"),` et `schema!("media-provenance.v1.schema.json"),` dans `SCHEMAS`.
   - `src/agent_registry/tool_governance.rs` : enregistrer `agent-control/flow-video-plan.mjs` et `agent-control/ai-video-collect.mjs` pour garder `orphans_remaining == 0`.
   - `src/editing_studio/visual_research_skills.rs` : embarquer `ai_video_hero_and_broll_pool.{json,md}` et passer le test `assert_eq!(skills.len(), 11)`.
   - `src/capability_lab/tech_watch.rs` : ajouter `Wan-Video/Wan2.2` et `Lightricks/LTX-Video` dans `TECH_WATCH_DEFAULT_REPOS` (adapter le test de compte si présent).
   - `src/google_drive/{types.rs, scope.rs}` : ajouter `include_ai_videos: bool` (défaut `false`) + `"02_generations/ai_videos"`.
   - `src/connections_hub/guides.rs` (l.124) : mettre à jour `zero_cost_note` de `google_flow` (`0 € · Sans carte (5 clips Veo 3.1 Lite/j + 20 img/j · pause 15h-18h WAT)`).
   - `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` : importer et afficher `<VisualsAiVideoBadge {passages} {timelineVisualClips} />` dans `.visuals-header`.

## 2. Suite de Vérification Obligatoire à Exécuter Localement

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build`
3. `node --test native/track-content-desktop/tests/ai-video-pool.test.mjs`
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings`
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests`
6. `pwsh -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1` (viser **6/6 PASS, FAIL 0, WARN 0**)

Écrire ensuite un rapport clair dans `native/track-content-desktop/docs/ai-video-pool/L1-L3-LOCAL-TEST-REPORT.md` (statuts exacts, nombre de tests passés/échoués, fichiers touchés, tailles finales) afin que l'Architecte Cloud réalise l'audit final.
