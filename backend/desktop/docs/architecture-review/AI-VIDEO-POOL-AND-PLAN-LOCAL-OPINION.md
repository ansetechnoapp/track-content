# Avis Local — Pool Vidéo IA 0 € Monétisable, Planification A-roll/B-roll & Google Colab MCP

- **Date :** 2026-12-26 | **Mode :** lecture seule stricte (zéro diff code, build ou commit — Auto-Bridge v3)
- **Base :** `main @ f254d2a7` | **Inspecté :** `script_visuals*.rs`, `visual_formats.rs`, `copyright_audit.rs`, `retention_audit.rs`, `composition.rs`, `timeline_edit.rs`, `creative_quota.rs`, `asset_vault/`, `niche_forge/`, `active_planner/`, `channel_plan/`, `workspace_hub/`, `connections_hub/`, `tech_watch.rs`, `sites/{bookmarks.rs, flow_browser/}`, `storage/{mod.rs, browser_media.rs}`, `project_media_paths.rs`, `google_drive/`, `agent_cli/editing_studio/`, `agent_registry/`, `agent-control/flow-*.mjs`, `tools/script-visuals-orchestrator.mjs`.

## 0. Verdict global franc (Accord / Désaccord avec le Cloud + État sanitaire f254d2a7)

**État sanitaire `f254d2a7` :** `bridge-status.json` reflétait le zip Cloud brut `tc_v1.200.0_multiplatform_cockpit_lots_c1_to_c2b.zip` *avant* correction locale de 41 défauts et 8 finitions (`[C] ALL-C-LOTS-LOCAL-REPORT.md:1-45`). Sur `main @ f254d2a7`, **`cargo test --workspace --bins --tests` est 100 % vert (`2 537 passed, 0 failed` + `59/59` `browser-runtime`)**, `Invoke-MaintenanceGate.ps1` est à **6/6 PASS (FAIL 0, WARN 0)** et `desktop:e2e` à **38/38** (`[C] maintenance-gate-report.md:3-18`).

**Verdict :** accord sur 4 fondations (cap hybride `<= 20 %` durée IA / `4–8 clips`, zéro 10 scrapers dans `flow_browser.rs`, registre JSON + `CreativeQuotaStore`, Colab MCP non primaire), **désaccord franc sur 8 points prouvés par le code** :

| Sujet | Verdict | Écart factuel / Preuve |
| :--- | :--- | :--- |
| SSOT `shot-list.v1.json` vs `script_visuals.rs` | **Désaccord (co-édition)** | `shot-list.v1.json` est isolé dans `verifier/quality.rs:74-244` (fallback global `docs/shot-list.v1.json:84`, ratio en `% scènes`). `ScriptVisualDocument` = unique SSOT. |
| Ingestion vidéo CEF dans `medias/` | **Fausse hypothèse (§2.4)** | `media_import.rs:694-719` ne range dans le hub **que** `kind == "image"`; les vidéos restent dans `artifacts/sites/`. `ProjectMediaCategory` (`project_media_paths.rs:14-42`) ignore `GeneratedVideo`. |
| API Gradio Rust + token HF Coffre | **Désaccord franc** | `hf-token:default` (`asset_vault/keyring.rs:37-41`, `guides.rs:280`) est *Read-only* sur le Coffre privé. Gradio 5 SSE casse aux updates en brûlant le quota 5 min/j. |
| LoreMotion en CDP automatisé | **À rejeter en CDP auto** | Pré-roll pub obligatoire (Adblock off) : automatiser ces iframes expose à la fraude pub CGU/ban IP. Passer en **CEF Guidé**. |
| Mute auto (`source_audio_muted_clip_ids`) | **Partiel déjà actif** | Actif dans `script_visuals_transfer.rs:642`, absent de `insert_asset_clip` (`timeline_edit.rs:2599-2653`) et `google_drive/editing_bridge.rs:763`. |
| Garde `delivery-gate` | **Faille critique** | `retention_audit.rs:654` code `ok: true` en dur : `if !retention.ok` (`pipeline.rs:831`) ne bloque jamais; `audit_composition_copyright` n'y est pas appelé. |
| Nouveaux `AUTO_CHECK_KINDS` | **À éviter** | `quality.rs:720` impose la parité des 24 entrées (`niche_forge/mod.rs:28-53`) sur 6 schémas JSON. |
| Colab MCP dans Desktop | **Hors binaire** | `colab-cli-mcp` incompatible Windows; `uvx` hors règle `02`. Contrat fichier Drive externe uniquement. |

*(Gouvernance : `memory/agents/05-memoire-et-notes.md:13`, phrase non datée d'oct. 2026 sur les droits vidéo, est à clarifier pour distinguer « zéro sermon chat » des verrous techniques `copyright_audit.rs` demandés.)*

## 1. Architecture SSOT du Plan de Montage (A-roll/B-roll IA entre shot-list, script_visuals et active_planner)

### 1.1 Fracture actuelle
- **`active_planner` (étape 09) :** `compiler.rs:162-176` route vers `visual-formats`. Le contrôle lit `docs/shot-list.v1.json` (`visual-shot-list.v1.schema.json:1-112`, `visual_formats.rs:50-65`) via `load_shot_list_json` (`quality.rs:74-89`) avec fallback relatif global (`quality.rs:84`). `shot_list_zero_cost_discipline` (`quality.rs:209-244`) compte un `% de scènes` au lieu du `% de durée`.
- **`editing_studio` (pipeline réel) :** `radio-cut -> auto-beats -> execute-route -> script-visuals check -> transfer-all` (`pipeline.rs:32-41`, `auto_beats.rs:47-102,341-548`, `script-visuals-orchestrator.mjs:30-43`). Il persiste `ScriptVisualDocument`, vérifie `script_visuals_check.rs:584-637` et transfère vers `Composition` (`composition.rs:7`, SSOT temporel `07-logiciel-de-bureau.md:57`).

### 1.2 Architecture 100 % SSOT recommandée
**`ScriptVisualDocument` = unique SSOT ; `shot-list.v1.json` = projection exportée en lecture seule.**
- Ajouter `editing-studio script-visuals export-shot-list <project-id> [--composition-id <id>]` → `project/<folderId>/production/visuals/shot-list.v1.json`. Corriger `load_shot_list_json` (`quality.rs:74-89`) pour résoudre en priorité le dossier canonique de `plan.project_id`.
- Sans incrémenter `SCRIPT_VISUALS_SCHEMA_VERSION = 1` :
  - Ajouter `AiVideoClip` (`"ai_video_clip"`) à `VisualTargetMedium` (`script_visuals.rs:96`), combiné à `VisualBeatRole::ARoll` (`2–3/épisode`) ou `BrollAction` (`2–5/épisode`, `:81`).
  - Ajouter sur `ScriptVisualPassage` (`:162`, `#[serde(default, skip_serializing_if = "Option::is_none")]`) : `format_id: Option<String>` et `ai_video_spec: Option<AiVideoBeatSpec>` (`mode: FirstFrameI2v | StartEndI2v | TextToVideo`, `preferred_provider`, `start_frame_candidate_id`, `end_frame_candidate_id`, `motion_prompt <= 1 000 car.`).
  - **Zéro `status` stocké :** état (`Planned` → `AnchorReady` après Previs/Mute Test à 0 cr → `Imported` → `Transferred` via `ScriptVisualTransferReceipt`) calculé déterministiquement.
- **Budget `MISSION_BUDGET_BYTES = 6_000` (`active_planner/mod.rs:54`, `mission.rs:287`) :** `MissionPacket` (`:327`) exclut les beats; ajouter `max_ai_video_share_pct` et `max_ai_video_clips` dans `MissionStyleHints` (`:206`) coûte ~45 octets.

### 1.3 Plan à 19 étapes & Budget par Niche
- Ajouter `max_ai_video_share_pct: u8` (`20`, max `25`), `max_ai_video_clips: u8` (`8`), `monetization_safe_only: bool` (`true`) avec `#[serde(default)]` dans `VisualGrammar` (`store_skills.rs:252`) et `ChannelDna` (`workspace_hub/mod.rs:55`) — attention à `deny_unknown_fields` : aligner les 3 schémas (`niche-forge-style-request`, `niche-forge-bootstrap-request`, `workspace-channel-request`).
- **Étapes (0 clip IA reste 100 % valide) :**
  - `09 visual_shot_list` : `auto-beats` respecte les plafonds et exporte `shot-list.v1.json`; `shot_list_zero_cost_discipline` (`quality.rs:209`) mesure le **% de durée** + nombre de clips.
  - `10 broll_and_archive_sourcing` : cas dédié dans `default_commands` (`compiler.rs:162`) avec `execute-route`, `ai-video pool-status`, `ai-video plan-batch`, `script-visuals check`; `AnchorReady` requis avant tir I2V.
  - `11 visual_coverage_check` : étendre `ok_for_medium` (`script_visuals_check.rs:598`) sur `AiVideoClip` (accepte vidéo IA commerciale ou repli `FlowImage` / `MotionGraphic` si quota épuisé).
  - `12 timeline_rough_cut` : `script-visuals transfer-all --confirm`.
  - `15` & `19` : **0 nouveau `AUTO_CHECK_KINDS`** — réutilisent `zero_copyright_blockers`, `min_monetization_score >= 80`, `synthetic_disclosure_checked` (`compiler.rs:314-354`).

## 2. Provenance Média, Quotas 0 € & Verrous Monétisation (SQLite + copyright_audit + mute auto)

### 2.1 Réparer le hub vidéo CEF
`ProjectMediaCategory` (`project_media_paths.rs:14-42`) manque `GeneratedVideo` (`&["02_generations", "ai_videos"]`, sanctuarisé contre purge selon `02-budget-automatisation.md`). `media_import.rs:694-719` (`in_image_hub` `:516-518,1368-1369`) laisse les vidéos hors hub. Lot 1 ajoute `GeneratedVideo` et généralise `persist_media_in_hub` aux vidéos.

### 2.2 Provenance globale SHA-256 (multi-projets & `Asset Vault`)
Ni `browser_media_artifacts` (`browser_media.rs:251-285`, limité à `sites-browser` + 1 projet), ni un sidecar dans `medias/` (interdit par `02` et perdu dans `asset-vault/cache/`) ne suffisent.
- **Struct `MediaProvenanceV1`** (`#[serde(default, rename_all = "camelCase")]`) : `provider_id`, `model_id`, `origin_kind` (`RealFootage|NativeMotion|AiImage|AiVideo`), `commercial_status` (`VerifiedCommercial|NonCommercial|Unverified`), `license_spdx`, `ai_role`, `generation_method`, `has_embedded_ai_audio`, `needs_endcard_trim_ms`, `watermark_status` (`Clean|InvisibleC2paSynthid|VisibleEndcard|VisibleBurned`), `source_url`, `anchor_frame_sha256`.
- **Table SQLite** `media_provenance_by_sha256(sha256 PRIMARY KEY, provenance_json, first_project_id, created_at_ms, updated_at_ms)` via `CREATE TABLE IF NOT EXISTS` (pattern `visual_formats.rs:172`, **0 migration sur `CURRENT_SCHEMA_VERSION = 18`**, `storage/mod.rs:13`). `sha256` survit entre projets et dans `VaultAssetEntry` (`asset_vault/manifest.rs:88`).
- **Miroir pur** `provenance: Option<MediaProvenanceV1>` hydraté sur `CompositionAsset` (`composition.rs:244`) et `ScriptVisualCandidate` (`script_visuals.rs:199`) : `audit_composition_copyright` (`copyright_audit.rs:29`) reste pur/synchrone (fallback mots-clés `:114` si absent).

### 2.3 Verrous `copyright_audit.rs` & Fix `delivery-gate`
Dans `channel_plan/mod.rs:89-93`, `adsense_only`, `adsense_plus_affiliate` et `adsense_plus_sponsor` activent **tous** YPP/AdSense. La sévérité dépend de `monetized_publication: bool` (`true` pour `adsense_*`, `false` en brouillon interne) :

| Code | Condition | `adsense_*` | Brouillon | Pénalité |
| :--- | :--- | :---: | :---: | :---: |
| `NON_COMMERCIAL_AI_PROVIDER` | Liste noire, `minimax-h3` US/UE, Pavo | `blocker` | `warning` | `-100` |
| `VISIBLE_AI_WATERMARK_OR_ENDCARD` | `VisibleBurned`, ou endcard ZSky non rognée | `blocker` | `warning` | `-60` |
| `AI_VIDEO_AUDIO_NOT_MUTED` | `VideoClip` `AiVideo` absent de `source_audio_muted_clip_ids` | `blocker` | `warning` | `-40` |
| `EXCESSIVE_AI_VIDEO_SHARE` | Durée `AiVideo` visible `> 20 %`..`25 %` | `warning` | `info` | `-18` |
| `EXCESSIVE_AI_VIDEO_SHARE_HARD` | Durée `AiVideo` visible **`> 25 %`** | `blocker` | `warning` | `-50` |
| `UNVERIFIED_AI_VIDEO_PROVENANCE` | `commercial_status == Unverified` | `warning` | `info` | `-20` |
| `SYNTHETIC_VIDEO_DISCLOSURE` | Tout asset IA → `synthetic_disclosure_recommended = true` | `info` (porte 19) | `info` | `0` |

**Fix critique :** `retention_audit.rs:654` code `ok: true` en dur; `cmd_delivery_gate` (`pipeline.rs:831`) doit appeler `audit_composition_copyright(&comp)` (`blocker_count > 0`) et tester `retention.retention_score < 75`.

### 2.4 Mute auto & trim endcard
`script_visuals_transfer.rs:642` mute déjà tout clip vidéo transféré (`operations_part2.rs:1750-1776` préserve au `Split`). Brancher mute + trim `needs_endcard_trim_ms` aux **2 seuls trous** : `Composition::insert_asset_clip` (`timeline_edit.rs:2599-2653`) et `import_proposal_with_store` (`google_drive/editing_bridge.rs:763`).

## 3. Architecture du Pool Multi-Fournisseurs (API Rust vs CEF vs Guidé + verdict HF ZeroGPU)

### 3.1 3 couches rectifiées
- **Couche 1 (Registre + Quotas WAT) :** `resources/editing-studio/ai-video-providers.v1.json` + `AiVideoQuotaStore` (`creative_quota.rs:132`, `<desktop_data>/editing-studio/ai-video-quotas.json`). Gère reset 24 h (Flow/HF), reset fixe **`01h00 WAT = 00h00 UTC`** (TAAFT), pause **`15h–18h WAT`** (Flow), `denied_models: ["minimax-h3"]` (LoreMotion), purges (`6 h` Vheer, `48 h` LoreMotion), `default_trim_tail_ms: 1200` (ZSky), et `hosts` blacklistés (`movoa`, `flyne`, `dreamina`, `pixverse`, `qwen`, `raphael`, `viggle`, `bing`, `meta`, `gizai`, `app.pavo-ai.work`).
- **Couche 2 (Voies d'exécution) :**
  - **Voie A (`cef_flow`) :** **Google Flow uniquement** (P1, 5 clips/j Veo 3.1 Lite 720p 8 s 16:9).
  - **Voie B (`cef_guided`) :** **LoreMotion (P2), HF Spaces (P3 V1), Firefly (P4), Vheer, TAAFT, ZSky, Upsampler.** Pas de bot CDP sur la pub pré-roll LoreMotion. L'app ouvre la session CEF et copie prompt + `first_frame`; dès téléchargement, `native_downloads.rs:43,580` + `provider_provenance.rs` identifient l'hôte (`DownloadReceipt.page`), rangent dans `02_generations/ai_videos/` et scellent `MediaProvenanceV1` (y compris liste noire → bloqué à l'export). **Agnes AI** différé tant que la séparation avec Pavo n'est pas auditée.
  - **Voie C (`encapsulated_worker`, Lot 2b optionnel) :** HF ZeroGPU.

### 3.2 Verdict Hugging Face Spaces ZeroGPU
**Refus de `reqwest` Rust direct avec `hf-token:default`** (`asset_vault/keyring.rs:37-41`, `guides.rs:280`) : ce jeton est *Read-only* sur le Coffre privé et ne doit jamais partir vers un Space tiers (créer un slot `hf-inference-token:default` en Lot 2b). Le protocole Gradio 5 (`/gradio_api/upload` → `/call/<fn>` → SSE) repose sur des tableaux positionnels `data: [...]` fragiles et brûle le quota 5 min/j même sur échec. Selon la frontière des 3 runtimes (`02-budget-automatisation.md`), V1 passe par CEF Guidé; Lot 2b optionnel l'encapsule dans `tools/hf-zerogpu-gradio-worker.mjs` (`tool_governance.rs`) avec préflight **`GET /gradio_api/info` (0 crédit GPU)** fail-closed.

### 3.3 Réutilisation `agent-control/` & `flow_browser/`
Zéro ajout dans `flow_browser.rs` (`140 472 o`) ni `media_helpers.rs` (`101 331 o`). `flow-page.mjs:5-6,35` lit déjà `VIDEO_MODE`, `veo` et les coûts. Créer `agent-control/flow-video-plan.mjs` (`< 6 Ko`, miroir de `flow-batch-plan.mjs`), `agent-control/ai-video-collect.mjs` (`< 8 Ko`, `flow-collect.mjs:7` refusant `.mp4`/`.webm`), et `src/sites/flow_browser/provider_provenance.rs` (`< 6 Ko`).

## 4. Verdict tranché sur Google Colab MCP (Windows, CGU, contrat Drive, place exacte)

### 4.1 Place exacte : **hors binaire Rust, côté agent externe (Lot 3 optionnel)**
1. **Windows & règles dépôt :** `colab-cli-mcp` ignore Windows; `googlecolab/colab-mcp` exige `uvx` (hors règle `02`) et un onglet actif (navigateurs externes interdits aux agents par `07-logiciel-de-bureau.md:107`; onglets suspendus dans CEF par `tab_suspender.rs`).
2. **Coût temps T4 gratuit :** `15–35 min/clip` avec cold start (vs `1–2 min` Flow/LoreMotion/HF) et risque OOM (12,7 Go RAM).
3. **CGU :** zéro tunnel ComfyUI ni anti-idle; usage limité à un notebook Python pur (batch upscale 480p → 1080p TAAFT/Vheer ou fallback Wan 2.2 TI2V-5B / LTX Apache 2.0).

### 4.2 Contrat Google Drive & garde anti-blanchiment
Réutiliser `google_drive/scope.rs:4-6,34-43` (API v3 + `DesktopFolderBackend`) en ajoutant `"02_generations/ai_videos"` derrière `include_ai_videos: bool`. Le notebook dépose une paire atomique dans `TrackContent/<folderId - Titre>/` :
- `medias/02_generations/ai_videos/<beat_slug>_<sha256_8>.mp4`
- `docs/production/ai-video-jobs/colab-<job_id>.provenance.json` (`schemaVersion: 1`, `providerId: "colab_gpu_notebook"`, `modelId`, `licenseSpdx: "Apache-2.0"|"MIT"`, `commercialStatus: "verified_commercial"`, `generationMethod`, `passageId`, `inputSha256`, `outputSha256`, `hasEmbeddedAiAudio: false`).

`editing-studio ai-video ingest-receipts` vérifie `sha256(mp4) == outputSha256` et, sur `upscale`, **propage le `commercial_status` le plus restrictif d'`inputSha256`** (empêche de blanchir un clip blacklisté via un upscale Apache 2.0).

## 5. Structure des Modules, UI v2 minimale & Surface Agent-First (agent_registry + Skills)

### 5.1 Modularité & sanctuaires (plafonds Gate 2 : `200 Ko` Rust / `45 Ko` UI v2)
- **Interdit de grossir :** `composition.rs` (`151,3 Ko`), `storage/mod.rs` (`144,1 Ko`), `flow_browser.rs` (`140,5 Ko`), `timeline_edit.rs` (`137,2 Ko`), `agent_cli/editing_studio/script_visuals.rs` (`114,8 Ko`), `media_helpers.rs` (`101,3 Ko`), `StudioFrameReviewView.svelte` (`44,9 Ko`), `shell.css` (`38,6 Ko`), `StudioVisualsView.svelte` (`29,8 Ko`).
- **Nouveaux modules (`< 20 Ko`) :** `resources/editing-studio/ai-video-providers.v1.json`, `src/editing_studio/ai_video_pool/{mod.rs, quota.rs, provenance_store.rs, planner.rs}`, `src/sites/flow_browser/provider_provenance.rs`, `src/agent_cli/editing_studio/ai_video.rs`, `src/agent_registry/catalog_cli_ai_video.rs`, `agent-control/{flow-video-plan.mjs, ai-video-collect.mjs}`.

### 5.2 UI v2 minimale (zéro nouvel écran)
- `SettingsConnectionsTab.svelte` (`8,6 Ko`) + `guides.rs:124` : note Flow (`50 cr/j · pause 15h–18h WAT`); slot `hf_inference` en Lot 2b seulement.
- `VisualsAiVideoBadge.svelte` (`< 6 Ko` dans `StudioVisualsView`) : jauge `Vidéo IA : X % / 20 %`, puce méthode/fournisseur, état `Monétisation OK · Audio muté`.
- `NavigatorRail.svelte` (`19,3 Ko`) + `bookmarks.rs` : `ESSENTIALS` inchangés; synchro optionnelle d'un dossier favoris `Vidéo IA 0 € (Monétisable)`.
- `HomeTechWatchTab.svelte` (`8,3 Ko`) + `tech_watch.rs:21-40` : suivre `Wan-Video/Wan2.2` et `Lightricks/LTX-Video`.

### 5.3 Surface Agent-First
- Ne toucher ni `--compact agent context` ni `MISSION_BUDGET_BYTES`.
- Commande L1 `editing-studio ai-video pool-status [--project-id <id>]` (`< 900 o`, `< 10 ms`, 0 réseau, style `analytics pulse`).
- 2 schémas v1 (`ai-video-providers.v1`, `media-provenance.v1`) dans `agent_cli/schemas.rs`.
- 1 skill `ai_video_hero_and_broll_pool` (`visual_research_skills.rs` → `editing-studio skills sync-agent-standard`) + déclaration de tout worker dans `tool_governance.rs`.

## 6. Tableau Décisionnel & Feuille de Route Recommandée (Lots ordonnés + Anti-priorités)

| Brique | Décision | Lot | Taille | Dépendances / Fichiers |
| :--- | :--- | :---: | :---: | :--- |
| Hub `GeneratedVideo` + fix `media_import.rs` | **Feu vert** | L1 | S | `project_media_paths.rs:14-42`, `media_import.rs:516,694,1368` |
| Provenance `media_provenance_by_sha256` + miroir | **Feu vert** | L1 | M | `ai_video_pool/provenance_store.rs`, `composition.rs:244` |
| SSOT `AiVideoClip` + export `shot-list` + fix `quality.rs` | **Feu vert** | L1 | M | `script_visuals.rs:96,162`, `quality.rs:74,209`, `store_skills.rs:252` |
| Verrous `copyright_audit` + mute/trim + fix `delivery-gate` | **Feu vert** | L1 | M | `copyright_audit.rs`, `timeline_edit.rs:2599`, `editing_bridge.rs:763`, `pipeline.rs:831` |
| Registre JSON + `AiVideoQuotaStore` WAT + `pool-status` | **Feu vert** | L2 | M | `ai_video_pool/{mod.rs, quota.rs, planner.rs}`, `ai_video.rs` |
| Flow vidéo (`flow-video-plan`/`ai-video-collect`) + CEF Guidé | **Feu vert** | L2 | M | `provider_provenance.rs`, `native_downloads.rs`, `VisualsAiVideoBadge.svelte` |
| Favoris `Vidéo IA 0 €` + veille `Wan2.2`/`LTX` + skill | **Feu vert** | L2 | S | `bookmarks.rs`, `tech_watch.rs:21`, `visual_research_skills.rs` |
| Worker Node HF ZeroGPU (`/gradio_api/info`) + slot Keyring | **Optionnel** | L2b | S | `tools/hf-zerogpu-gradio-worker.mjs`, `tool_governance.rs` |
| Contrat Drive Colab GPU / Upscaler anti-blanchiment | **Externe** | L3 | S | `google_drive/scope.rs:34`, `ai-video ingest-receipts`, notebook pur Python |
| 10 scrapers DOM / LoreMotion pré-roll CDP | **À rejeter** | — | — | Dette + risque fraude pub CGU |
| Gradio SSE en Rust `reqwest` avec `hf-token:default` | **À rejeter** | — | — | Fuite privilège Keyring + quota 5 min/j brûlé |
| Co-édition `shot-list` / nouveaux `AUTO_CHECK_KINDS` | **À rejeter** | — | — | Double vérité + parité 6 schémas QRM1 (`quality.rs:720`) |
| `colab-mcp`, `uvx` ou tunnel ComfyUI dans Desktop | **À rejeter** | — | — | Windows/CGU/règles `02` et `07` |

**Feuille de route :** **L1 (`M`, P0)** socle SSOT, hub vidéo, provenance SHA-256, verrous `copyright_audit` et fix `delivery-gate` (rentable dès Flow seul) → **L2 (`M`, P1)** registre 0 €, quotas WAT/pause 15h–18h, Flow vidéo + CEF Guidé universel + UI v2 minimale → **L2b (`S`, P2 opt.)** worker Node HF ZeroGPU uniquement si la voie guidée pèse → **L3 (`S`, P3 opt.)** contrat Google Drive Colab / upscaler externe.

**3 pièges d'over-engineering à rejeter :** (1) automatiser l'instable (scrapers DOM, pubs LoreMotion CDP, Gradio SSE en Rust); (2) dupliquer la vérité (`shot-list` éditable ou nouveaux `AUTO_CHECK_KINDS`); (3) embarquer `colab-mcp`, `uvx` ou un tunnel GPU dans le binaire Desktop.
