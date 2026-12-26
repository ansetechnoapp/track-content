# Plan Directeur — Pool Vidéo IA 0 € Monétisable, Planification A-roll/B-roll & Google Colab GPU Externe (Lots L1 → L3)

- **Date :** 2026-12-26
- **Statut :** **CODE LIVRÉ (Lots L1, L2 & L3)** — en attente du raccordement chirurgical des 8 hooks dans les fichiers existants + exécution des tests locaux + audit final Cloud.
- **Accord Architecture Cloud + Local :** 100 % aligné sur `docs/architecture-review/AI-VIDEO-POOL-AND-PLAN-LOCAL-OPINION.md`.

## Architecture Verrouillée (Zéro Dette · 100 % SSOT · Monétisation YPP)

1. **Lot L1 — Socle SSOT, Hub Vidéo `GeneratedVideo`, Provenance SHA-256 & Verrous Monétisation**
   - `src/editing_studio/ai_video_pool/{mod,provenance_store,quota,planner,tests}.rs` : modèle `MediaProvenanceV1`, tables SQLite idempotentes `media_provenance_by_sha256` et `script_visual_ai_video_specs` (**0 migration** sur `CURRENT_SCHEMA_VERSION = 18`), garde anti-blanchiment sur upscale (`merge_upscale_provenance`).
   - `src/editing_studio/copyright_audit.rs` : 7 verrous monétisation (`NON_COMMERCIAL_AI_PROVIDER`, `VISIBLE_AI_WATERMARK_OR_ENDCARD`, `AI_VIDEO_AUDIO_NOT_MUTED`, `EXCESSIVE_AI_VIDEO_SHARE` > 20 %, `EXCESSIVE_AI_VIDEO_SHARE_HARD` > 25 %, `UNVERIFIED_AI_VIDEO_PROVENANCE`, `SYNTHETIC_VIDEO_DISCLOSURE`), distinction `adsense_*` vs brouillon privé.
   - `src/project_media_paths.rs` + `src/sites/flow_browser/media_import.rs` : catégorie `ProjectMediaCategory::GeneratedVideo` (`02_generations/ai_videos`) + persistance hub vidéo.
   - `src/editing_studio/retention_audit.rs` + `src/agent_cli/editing_studio/pipeline.rs` : correction faille critique `ok: true` codé en dur dans `retention_audit.rs` + appel copyright blocker dans `delivery-gate`.
   - `src/active_planner/verifier/quality.rs` : résolution canonique `project/<folderId>/production/visuals/shot-list.v1.json`, mesure `shot_list_zero_cost_discipline` en **% de durée réelle** et hydratation provenance SQLite.

2. **Lot L2 — Pool Multi-Fournisseurs 0 €, Quotas WAT, CEF Guidé & UI minimale**
   - `resources/editing-studio/ai-video-providers.v1.json` + 2 schémas v1 (`ai-video-providers.v1.schema.json`, `media-provenance.v1.schema.json`).
   - `AiVideoQuotaStore` : reset 24 h glissant (Flow/HF), reset fixe `00h00 UTC = 01h00 WAT` (TAAFT), pause pointe Google Flow **`15h00–18h00 WAT`**, refus modèle `minimax-h3`, liste noire explicite (`movoa`, `flyne`, `dreamina`, `pixverse`, `qwen_chat`, `raphael`, `viggle`, `bing_video`, `meta_vibes`, `gizai`, `pavo_app`).
   - CLI `editing-studio ai-video pool-status|plan-batch|export-shot-list|record-usage|set-beat-spec|provenance-set|provenance-get|ingest-receipts` (`src/agent_cli/editing_studio/ai_video.rs` + `src/agent_registry/catalog_cli_ai_video.rs`).
   - `src/sites/flow_browser/provider_provenance.rs` + `agent-control/flow-video-plan.mjs` + `agent-control/ai-video-collect.mjs` + `tests/ai-video-pool.test.mjs`.
   - Skill Global #11 `ai_video_hero_and_broll_pool.{json,md}`, veille `Wan-Video/Wan2.2` & `Lightricks/LTX-Video` dans `tech_watch.rs`, badge minimal `<VisualsAiVideoBadge />` (< 5 Ko) dans `StudioVisualsView.svelte`.

3. **Lot L3 — Contrat Externe Google Drive Colab GPU / Upscaler (Hors Binaire)**
   - `DriveScopeConfig.include_ai_videos` (`src/google_drive/types.rs` + `scope.rs` : `"02_generations/ai_videos"`).
   - `ingest_external_drive_receipts` (`editing-studio ai-video ingest-receipts <project-id>`) : contrôle SHA-256 strict + propagation anti-blanchiment depuis `inputSha256`.
   - Script notebook Python pur `docs/ai-video-pool/colab_ai_video_worker_template.py` (Apache-2.0/MIT uniquement, 0 tunnel ComfyUI, 0 script anti-idle).
