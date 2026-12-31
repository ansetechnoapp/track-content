# Contre-audit local (lecture seule) — Lot `tc_v1.280.0_audit_hardening`

- **Date :** 2026-12-31
- **Mode :** Lecture seule stricte sur les sources (0 modification de code, 0 commit).
- **Objet :** Vérification du lot de durcissement **Storyboard ZIP & Partage rapide 240p/360p** (20 fichiers modifiés hors `frontend/desktop-ui/dist/` + 1 fichier non suivi `backend/desktop/src/ui_bridge/studio_storyboard_export.rs`).
- **Verdict :** **`GO COMMIT`** *(avec réserves `MOYEN` / `MINEUR` documentées ci-dessous pour suivi post-commit — aucun bloquant, aucune régression sur les portes vérifiées, aucun conflit avec `LOT-HG1-SPEC.md` ni fichier protégé).*

> **Rappel important avant commit :** `backend/desktop/src/ui_bridge/studio_storyboard_export.rs` est actuellement **non suivi** (`untracked`) dans Git et doit impérativement être inclus (`git add`) avec le lot (sinon `studio_dispatch.rs:5-6` cassera la compilation).

---

## 1. Résultats des portes non exécutées par Auto-Bridge

| Porte / Contrôle | Commande / Source | Résultat | Détails |
| --- | --- | --- | --- |
| Parité catalogue RPC | `node backend/desktop/agent-control/rpc-catalog.mjs --check` | **PASS (`EXIT=0`)** | `schemas/ui-rpc-methods.v1.json` est parfaitement synchronisé avec le code Rust (corrige le `B2` de l’audit précédent : `resolution` lu dans `handle_quick_share_start`, 4 routes `export_zip.*` ajoutées). |
| Tests unitaires UI | `pnpm --dir frontend/desktop-ui test` | **PASS (`EXIT=0`)** | Vitest : **4/4 fichiers, 11/11 tests passés** (3,40 s). |
| Lint TypeScript / CSS | `pnpm --dir frontend/desktop-ui run lint:ts` | **PASS (`EXIT=0`)** | Biome (`190` fichiers) : **0 erreur**, `137` warnings / `21` infos globaux. Sur les 7 fichiers TS modifiés du lot : **0 erreur, 3 warnings `useOptionalChain`** (`storyboardStore.svelte.ts:70`, `videoReviewLive.ts:116`, `121`). *(Note : Biome ne lint pas les `.svelte`.)* |
| Budgets de taille UI v2 (`< 45 Ko`) | Mesure directe | **PASS** | Max : `VideoReviewStage.svelte` = `34 928 B` (34,11 KiB). `videoReviewStore.svelte.ts` = `27 766 B` (27,12 KiB) — **906 B de marge** sous le plafond strict `28 672 B` de `parity_contract_tests.rs:647` (amélioré vs `28 041 B`). |
| Budgets de taille Rust (`< 200 Ko`) | Mesure directe | **PASS** | Max : `studio_video_review.rs` = `72 362 B` (70,67 KiB) ; `sheet.rs` = `46 449 B` (45,36 KiB). |
| `studio_storyboard_export.rs` dans `parity_contract_tests.rs` | `parity_contract_tests.rs:597` | **ABSENT (MINEUR)** | Seul `"src/ui_bridge/studio_storyboard.rs"` est référencé à la ligne `597` ; `src/ui_bridge/studio_storyboard_export.rs` n’y figure pas encore. |

### Tailles exactes des fichiers du lot

- **Backend (tous `< 200 Ko`) :**
  - `schemas/ui-rpc-methods.v1.json` : `64 518 B` (63,01 KiB)
  - `src/agent_cli/editing_studio/storyboard.rs` : `33 803 B` (33,01 KiB)
  - `src/agent_registry/catalog_cli_storyboard.rs` : `14 292 B` (13,96 KiB)
  - `src/editing_studio/native_export/delivery.rs` : `13 182 B` (12,87 KiB)
  - `src/editing_studio/native_export/mod.rs` : `26 013 B` (25,40 KiB)
  - `src/editing_studio/review_live.rs` : `32 952 B` (32,18 KiB)
  - `src/editing_studio/storyboard/sheet.rs` : `46 449 B` (45,36 KiB)
  - `src/ui_bridge/handlers/studio_dispatch.rs` : `28 008 B` (27,35 KiB)
  - `src/ui_bridge/studio_storyboard.rs` : `38 991 B` (38,08 KiB)
  - `src/ui_bridge/studio_storyboard_export.rs` *(untracked)* : `14 008 B` (13,68 KiB)
  - `src/ui_bridge/studio_video_review.rs` : `72 362 B` (70,67 KiB)
  - `src/workspace_leases/guard.rs` : `8 282 B` (8,09 KiB)
- **Frontend (tous `< 45 Ko`) :**
  - `components/studio/video-review/VideoReviewStage.svelte` : `34 928 B` (34,11 KiB)
  - `components/studio/visuals/VisualsStoryboardView.svelte` : `20 600 B` (20,12 KiB)
  - `lib/storyboardStore.svelte.ts` : `20 189 B` (19,72 KiB)
  - `lib/storyboardTypes.ts` : `6 328 B` (6,18 KiB)
  - `lib/videoReviewActions.ts` : `25 313 B` (24,72 KiB)
  - `lib/videoReviewLive.ts` : `6 521 B` (6,37 KiB)
  - `lib/videoReviewRpc.ts` : `6 904 B` (6,74 KiB)
  - `lib/videoReviewStore.svelte.ts` : `27 766 B` (27,12 KiB) *(plafond test : `28 672 B`)*
  - `lib/videoReviewTypes.ts` : `7 315 B` (7,14 KiB)

---

## 2. Vérification des 4 points de vigilance & des corrections de l’audit initial

### Point 1 — `handle_export_zip_start` / `sheet.rs` (dossier parent inexistant & double overlay / double letterboxing)
- **Double overlay / upscaling 480→960 / double letterboxing : CORRIGÉ.**
  - `studio_storyboard.rs:295-301` : `build_board_state_without_previews` désactive l’hydratation `480×270` avant `export_zip` / `render_sheet` / `animatic_plan`.
  - `studio_storyboard.rs:334` et `sheet.rs:695` utilisent désormais `preview_dimensions_for_aspect(..., &aspect_ratio)` au lieu de `480×270` figé en `16:9`.
  - `sheet.rs:762-784` (`render_plan_tile_image`) priorise `plan.media_path`, puis `vo.video_path`, et n’utilise `plan.preview_image_path` que si `!is_cached_storyboard_preview(Path::new(p), cache_dir)`. Clé de cache bumpée à `:nonblack-v3` (`sheet.rs:178`).
  - Les anciens défauts de `sheet.rs` sont aussi corrigés : `TempFileGuard` RAII + nom temporaire unique (`sheet.rs:272-311`), SHA-256 en streaming `BufReader` 64 KiB (`sheet.rs:313-331`), slugs ASCII sans `…` (`sheet.rs:103-114`), dédoublonnage bouclé (`sheet.rs:378-383`).
- **Dossier parent inexistant sur `outputPath` explicite : PARTIEL (MINEUR — R4).**
  - `studio_storyboard_export.rs:178-220` ne valide ni ne crée le dossier parent **avant** de retourner `Ok({ ok: true, started: true })`.
  - La création `fs::create_dir_all(parent)` se fait bien dans le worker (`sheet.rs:246-251`), donc un chemin valide inexistant réussit. En revanche, un chemin invalide ou non inscriptible échoue seulement **de façon asynchrone** via `studio.storyboard.export_zip_finished` (contrairement à `handle_quick_share_start` qui crée le parent synchronement).

### Point 2 — `handle_quick_share_start` (snapshot avant `rfd::FileDialog` & bail `Render` sans `TimelineAll`)
- **Points corrigés :**
  - `studio_video_review.rs:1174-1180`, `1318-1340` : vérifie `render_controller.is_running()` **avant et après** le dialogue OS, et acquiert un `ScopedZoneLease` (`LeaseScopeKind::Render`) avec heartbeat 4 s et libération RAII.
  - `studio_video_review.rs:1249-1257` : `composition_root` utilise désormais `safe_path_component` (`[A-Za-z0-9_-]{1,120}`, aligné sur `composition_render/limits.rs:15-26`).
  - `native_export/delivery.rs:38-132` : `transcode_lightweight_mp4` tourne sous Job Object (`ExportProcesses`), sonde d’abord `ffprobe -select_streams v:0`, et ne crée plus de `.ffmpeg.log` sur disque.
  - `studio_video_review.rs:1110-1135` : `TempMp4Guard` RAII + nom temporaire unique par `run_id`.
- **Risques résiduels confirmés :**
  - **MOYEN — R1 (snapshot périmé avant `rfd::FileDialog`) :** `comp` (`studio_video_review.rs:1224`) et `version` (`studio_video_review.rs:1191`) sont lus **avant** `rfd::FileDialog::new().save_file()` (`1291`). Si l’utilisateur laisse le dialogue ouvert pendant une édition concurrente de la timeline ou suppression/remplacement de la version, le worker rend l’ancien snapshot et, en mode `live`, la cuisson LiveScene (`1422-1467`) diffuse/réécrit cet ancien état.
  - **MOYEN — R2 (cuisson LiveScene sous seul bail `Render`, sans `TimelineAll`) :** le worker appelle `ensure_dirty_live_scenes_baked_with_progress` (`studio_video_review.rs:1422-1467`) qui modifie la composition en base et émet `studio.composition.updated`, alors que seul `LeaseScopeKind::Render` est acquis (`1335-1340`). *(Même schéma architectural préexistant que `render_controller.rs:516-535` — pas une régression nouvelle du lot.)*

### Point 3 — Garde `studio.dirty`, menu Partage rapide (`z-index`, clavier, clamping) et 5 fichiers frontend
- **Garde `studio.dirty` : CORRIGÉ.** `videoReviewActions.ts:638-643` bloque le lancement en mode `live` si `studio.dirty || studio.saving` avec notification explicite.
- **Menu Partage rapide : CORRIGÉ.**
  - `VideoReviewStage.svelte:906-916` : `position: fixed; z-index: 120; width: 240px;` — aucun ancêtre dans `studio-video-review.css` ou `StudioVideoReviewView.svelte` ne définit `transform`, `filter`, `backdrop-filter` ni `contain`, donc le menu échappe bien à `.vr-stage-panel { overflow: hidden; }` (`studio-video-review.css:15`) et passe **au-dessus** de `.vr-fullscreen-drawer` (`z-index: 105`, `studio-video-review.css:541`).
  - Clamping viewport : `computeQuickShareMenuPosition()` (`VideoReviewStage.svelte:55-68`) borne `left` et `top` avec `pad = 8` et bascule vers le haut (`openUp`) si l’espace inférieur manque, et se recalcule sur `resize` / `scroll`.
  - Clavier : `Escape` en phase **capture** (`VideoReviewStage.svelte:127-139`) avec `event.stopImmediatePropagation()` + retour focus au bouton déclencheur ; navigation `ArrowDown` / `ArrowUp` / `Home` / `End` (`92-111`) et focus automatique du premier item à l’ouverture (`83-84`).
- **Audio-seul & cross-projet : CORRIGÉ.**
  - `review_live.rs:362-369` et `videoReviewLive.ts` incluent maintenant `text_clips` et `image_sequencers` ; `VideoReviewStage.svelte:34-40` vérifie aussi `width >= 2 && height >= 2` en mode `render`.
  - `busyOtherProject` est propagé dans `QuickShareState` et `StoryboardZipJobState`, et `syncQuickShareStatusAction` (`videoReviewActions.ts:690-709`) remet `lastPath`/`lastSizeBytes` à `null` lors d’un changement de projet.
- **Points résiduels frontend :**
  - **MOYEN — R3 (course sur export très court) :** `storyboardStore.svelte.ts:492` et `videoReviewActions.ts:660-663` passent `exportingZip = true` / `quickShare.running = true` après le retour RPC `start` ; si l’événement `*_finished` arrive avant la réponse RPC sur un export de 1–2 plans ou une mini-vidéo, l’état `running` reste bloqué à `true`.
  - **MINEUR — R7 :** `VideoReviewStage.svelte:144-155` contient une branche `if/else` redondante (`quickShareMenuOpen = false` des deux côtés) ; lignes `915` et `978-979` conservent `rgba(0, 0, 0, 0.22)` et le fallback `#e5534b` en dur.

### Point 4 — Absence de conflit avec `LOT-HG1-SPEC.md` (`studio_storyboard.rs`) et fichiers protégés
- **Conflit avec `LOT-HG1-SPEC.md` : AUCUN.**
  - `LOT-HG1-SPEC.md` est une spécification non suivie visant `studio.storyboard.approve_act` / `approve_all` (résolution de carte `storyboard:*`). Le diff de `studio_storyboard.rs` ne touche ni `approve_act` ni `approve_all` (l’unique correspondance `autopilot` dans le diff est une ligne de contexte inchangée).
- **Fichiers protégés (`Cargo.toml`, `package.json`, `scripts/bridge-watch.ps1`, `frontend/desktop-ui/src/lib/state.svelte.ts`) : 0 modifié** (`git status -s` vide).

---

## 3. Liste exacte des écarts / réserves (pour suivi post-commit)

| ID | Sévérité | Fichier : ligne | Constat |
| --- | --- | --- | --- |
| **R1** | MOYEN | `backend/desktop/src/ui_bridge/studio_video_review.rs:1191`, `1224`, `1291` | Chargement de `comp` / `version` avant `rfd::FileDialog::save_file()` : risque de snapshot périmé (et de réécriture d’ancien état par la cuisson LiveScene si édité pendant le dialogue). |
| **R2** | MOYEN | `backend/desktop/src/ui_bridge/studio_video_review.rs:1335-1350`, `1422-1467` | La cuisson LiveScene écrit la composition sous seul bail `Render` (sans `TimelineAll`). Même schéma préexistant que `render_controller.rs:516-535`. |
| **R3** | MOYEN | `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts:492` ; `videoReviewActions.ts:660-663` | Course sur export quasi-instantané : si `*_finished` arrive avant la résolution de `*.start`, l’UI peut rester bloquée en `running = true`. |
| **R4** | MINEUR | `backend/desktop/src/ui_bridge/studio_storyboard_export.rs:178-220` ; `sheet.rs:246-251` | Création/validation du dossier parent de `outputPath` faite seulement dans le thread worker (un chemin invalide renvoie `Ok({ started: true })` puis échoue en événement asynchrone). |
| **R5** | MINEUR | `backend/desktop/src/ui_bridge/parity_contract_tests.rs:597` | `src/ui_bridge/studio_storyboard_export.rs` (untracked) n’est pas encore listé dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`. |
| **R6** | MINEUR | `backend/desktop/src/workspace_leases/guard.rs:72-76`, `112-115` ; `videoReviewRpc.ts:257-259` ; `studio_video_review.rs:1216`, `1307-1315` | `studio.storyboard.export_zip.start` classé dans `READ_METHODS` alors qu’il écrit cache+ZIP ; `cancelQuickShareRpc()` n’envoie pas `projectId` ; en mode `render`, `guard.rs` vérifie `"*"` alors que le bail est acquis sur `version.version_id` ; `create_dir_all(parent)` exécuté avant la 2e vérification busy. |
| **R7** | MINEUR | `frontend/desktop-ui/src/components/studio/video-review/VideoReviewStage.svelte:144-155`, `915`, `978-979` | `if/else` redondant dans l’`$effect` de fermeture du menu ; shadow `rgba(0, 0, 0, 0.22)` et repli `#e5534b` codés en dur. |
| **R8** | MINEUR | `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts:70` ; `videoReviewLive.ts:116`, `121` | 3 warnings Biome `useOptionalChain` (non bloquants, `EXIT=0`). |

---

## 4. Non exécuté dans ce contre-audit

- `cargo clippy` / `cargo test` / `Invoke-MaintenanceGate.ps1` et test interactif UI live n’ont pas été relancés (périmètre demandé ciblé sur les portes non exécutées par Auto-Bridge, en lecture seule stricte).
