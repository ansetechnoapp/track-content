# Audit local (lecture seule) — Exporter ZIP (Storyboard) & Partage rapide 240p/360p (Lecteur vidéo)

- **Date :** 2026-12-31
- **Mode :** Lecture seule stricte sur les sources (zéro modification de fichier source, zéro commit).
- **Périmètre exact :** les 15 fichiers sources modifiés dans le worktree (`git diff --name-only -- ':!frontend/desktop-ui/dist'`, hors artefacts buildés `dist/`).
- **Vérifications exécutées :** lecture directe du code, `git diff`, exécution en lecture seule de `node backend/desktop/agent-control/rpc-catalog.mjs`, contrôle des tailles de fichiers face à `parity_contract_tests.rs`, vérification des tokens dans `tokens.css`.
- **Non exécuté :** `cargo test`, `pnpm build`, test interactif dans l’application live (pour respecter la lecture seule stricte).

---

## Résumé exécutif

| Sévérité | Nb | Principaux risques |
| --- | ---: | --- |
| **BLOQUANT** | 3 | Double overlay + upscaling 480→960 (+ double letterboxing 9:16/1:1) dans l’export ZIP ; catalogue RPC `ui-rpc-methods.v1.json` périmé (`rpc-catalog.mjs` échoue en `EXIT=1`) ; Quick Share `live` ignore les LiveScenes `mp4_dirty`/manquantes et les modifications timeline non sauvegardées (`studio.dirty`). |
| **HAUT** | 4 | Absence de bail `workspace_leases` / exclusion mutuelle avec `render_controller` ; latence séquentielle et risque de timeout (180 s UI / 30 s CLI) sur 169 plans ; fuite possible de `ffmpeg.exe` orphelin en mode `render` (hors Job Object) ; construction non durcie de `composition_root` (`sanitize_file_name` vs `safe_component`). |
| **MOYEN** | 5 | Clipping (`overflow: hidden`) et `z-index: 40` < tiroir plein écran `105` sur `.vr-quick-share-menu` ; conflit clavier `Escape` en plein écran/annotation ; divergence audio-seul (`text_clips` / `image_sequencers` + `Version` sans `has_video`) ; lecture intégrale du ZIP en RAM + fuite `.zip.tmp` ; état global `quick_share_state` opaque entre projets. |
| **MINEUR** | 6 | `…` Unicode dans les noms de fichiers ZIP ; parité CLI/RPC imparfaite ; collision rare sur suffixe `_2` ; marge de 631 octets sur `videoReviewStore.svelte.ts` ; UX/portée `actId` et fermeture du menu ; portabilité hors Windows / `.with_extension("zip.tmp")`. |

### État des 5 points de doute ciblés

| Point | Verdict | Constat synthétique |
| --- | --- | --- |
| **(a)** Double overlay + upscaling 480→960 | **Confirmé (BLOQUANT — B1)** | `build_board_state` pré-rend `480×270` avec overlays puis définit `preview_image_path` ; `export_storyboard_images_zip` lit ce PNG en priorité avant `media_path`, l’agrandit ×2 en `Triangle` et redessine les overlays une 2e fois (et provoque un double letterboxing en `9:16` / `1:1`). |
| **(b)** LiveScenes `mp4_dirty`, timeline `dirty`, collision `.cache/spans` / `render_controller` | **Partiellement confirmé (B3, H1, H4)** | `mp4_dirty` et `studio.dirty` sont bien ignorés (**B3**). `render_controller` n’est ni vérifié ni verrouillé (**H1**). `active.json` est protégé par `native_export/mod.rs:384` et les clés de segments incluent `output_size`, donc pas de corruption directe entre 360p et 1080p, mais contention disque/CPU/CEF et divergence de `sanitize_file_name` (**H4**). |
| **(c)** `workspace_leases/guard.rs` et parité `ui-rpc-methods.v1.json` | **Confirmé (BLOQUANT — B2, H1)** | Les nouvelles méthodes ne sont ni dans `READ_METHODS` ni dans `map_ui_rpc_to_write_scope` (**H1**). `node backend/desktop/agent-control/rpc-catalog.mjs` échoue avec `EXIT=1` (**B2**). |
| **(d)** Clipping / `z-index` de `.vr-quick-share-menu` | **Confirmé (MOYEN — M1)** | `.vr-stage-panel` a `overflow: hidden` (`studio-video-review.css:15`), le menu (`right: 0; width: 236px; z-index: 40`) peut être rogné en bas/à gauche et passe derrière `.vr-fullscreen-drawer` (`z-index: 105`). |
| **(e)** Latence / timeout sur 169 plans | **Confirmé (HAUT — H2)** | Double passe synchrone séquentielle (169 plans en 480p avant même le filtre `actId`, puis 169 en 960p), jusqu’à 5 spawns `ffmpeg.exe` par plan vidéo (845 max), aucun thread/progression/annulation, et le timeout client `WS_CALL_TIMEOUT_MS = 180_000` court déjà pendant le `rfd::FileDialog`. |

---

## Périmètre des 15 fichiers audités

1. `backend/desktop/schemas/ui-rpc-methods.v1.json`
2. `backend/desktop/src/agent_cli/editing_studio/storyboard.rs`
3. `backend/desktop/src/agent_registry/catalog_cli_storyboard.rs`
4. `backend/desktop/src/editing_studio/storyboard/sheet.rs`
5. `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs`
6. `backend/desktop/src/ui_bridge/studio_storyboard.rs`
7. `backend/desktop/src/ui_bridge/studio_video_review.rs`
8. `frontend/desktop-ui/src/components/studio/video-review/VideoReviewStage.svelte`
9. `frontend/desktop-ui/src/components/studio/visuals/VisualsStoryboardView.svelte`
10. `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts`
11. `frontend/desktop-ui/src/lib/storyboardTypes.ts`
12. `frontend/desktop-ui/src/lib/videoReviewActions.ts`
13. `frontend/desktop-ui/src/lib/videoReviewRpc.ts`
14. `frontend/desktop-ui/src/lib/videoReviewStore.svelte.ts`
15. `frontend/desktop-ui/src/lib/videoReviewTypes.ts`

Fichiers connexes inspectés pour vérifier les interactions : `workspace_leases/guard.rs`, `ui_bridge/render_controller.rs`, `ui_bridge/parity_contract_tests.rs`, `ui_bridge/ws.rs`, `editing_studio/native_export/{mod.rs,span_cache.rs,span_job.rs,process.rs}`, `editing_studio/workspace/composition_render.rs`, `editing_studio/workspace/composition_render/limits.rs`, `editing_studio/composition.rs`, `editing_studio/review_live.rs`, `editing_studio/store.rs`, `editing_studio/storyboard/mod.rs`, `agent_cli/desktop_rpc.rs`, `backend/desktop/agent-control/rpc-catalog.mjs`, `frontend/desktop-ui/src/styles/{studio-video-review.css,tokens.css}`, `frontend/desktop-ui/src/lib/{ipc.ts,videoReviewLive.ts}`, `frontend/desktop-ui/src/components/studio/video-review/StudioVideoReviewView.svelte`.

---

## Constats détaillés

### BLOQUANT

#### B1 — Double overlay, upscaling 480×270→960×540 et double letterboxing (`9:16` / `1:1`) dans l’export ZIP Storyboard
- **Sources :**
  - `backend/desktop/src/ui_bridge/studio_storyboard.rs:308-320`
  - `backend/desktop/src/ui_bridge/studio_storyboard.rs:738`
  - `backend/desktop/src/agent_cli/editing_studio/storyboard.rs:496`
  - `backend/desktop/src/editing_studio/storyboard/sheet.rs:138-146`, `164-180`, `250-251`, `639-654`, `680-718`, `754-775`, `842`
- **Faits constatés :**
  1. `build_board_state` génère des aperçus composites `480×270` (`16:9` codé en dur, indépendant de `aspect_ratio`) via `ensure_plan_composite_preview(&cache_dir, plan, 480, 270)` pour tout plan `is_video || missing_preview`, puis affecte `plan.preview_image_path = Some(preview)` (`studio_storyboard.rs:315-318`). Ces PNG contiennent déjà les overlays visuels (`draw_video_overlay_preview`, bandeau `on_screen_text`, ruban `CARTE DE TRAVAIL`).
  2. Les deux points d’entrée d’export ZIP (`studio_storyboard.rs:738` pour UI/RPC et `agent_cli/editing_studio/storyboard.rs:496` pour CLI) appellent `build_board_state` **avant** `export_storyboard_images_zip` (`sheet.rs:251`), qui redemande un rendu à `tile_w = 960` (`width = 960`).
  3. Dans `render_plan_tile_image` (`sheet.rs:639-654`), `plan.preview_image_path` est poussé **en premier** dans `candidates`, avant `plan.media_path` et `vo.video_path`.
  4. Le moteur ouvre donc le PNG pré-baked `480×270` au lieu du média source HD, l’agrandit ×2 via `FilterType::Triangle` (`sheet.rs:842`), positionne `has_base_image = true` (`sheet.rs:680`), puis redessine par-dessus une **seconde fois** `draw_video_overlay_preview` (lignes `686-687`), la barre `on_screen_text` (lignes `688-705`, y compris sur une carte d’intention native qui contient déjà son encadré texte lignes `754-775`) et le ruban `CARTE DE TRAVAIL` (lignes `708-718`).
  5. En `9:16` ou `1:1`, la tuile `480×270` (`16:9`) est replacée dans un canevas `960×1707` ou `960×960` (`sheet.rs:164-180`), produisant un **double letterboxing**.
  6. Ce rendu dégradé est écrit en cache sous `plan_{sequence}_{key12}.png` (`sheet.rs:138-146`), car `plan.fingerprint` n’inclut pas la mutation ultérieure de `preview_image_path`.
- **Correction recommandée :** séparer la résolution du média brut (source photo/vidéo ou carte d’intention sans overlay) de la passe d’incrustation finale, ne pas réinjecter `preview_image_path` pré-composité dans `export_storyboard_images_zip` / `render_storyboard_sheets`, et calculer la taille des vignettes en respectant `aspect_ratio_of(comp)`.

#### B2 — Catalogue RPC `schemas/ui-rpc-methods.v1.json` non synchronisé (`rpc-catalog.mjs` échoue)
- **Sources :**
  - `backend/desktop/schemas/ui-rpc-methods.v1.json:525`, `582`
  - `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs:289-292`
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:989-1007`
  - `backend/desktop/agent-control/rpc-catalog.mjs:39-46`, `67-69`
- **Preuve vérifiée :** l’exécution de `node backend/desktop/agent-control/rpc-catalog.mjs` retourne `EXIT=1` (`Catalogue des actions périmé : lancer « pnpm run desktop:rpc-catalog ».`).
- **Diff exact détecté :**
  - `studio.storyboard.export_zip` :
    - Actuel (`schemas/ui-rpc-methods.v1.json:525`) : `["actId","outputPath","width"]`
    - Attendu par `rpc-catalog.mjs` : `["actId","outputPath","output_path","width"]` (à cause de `params.get("output_path")` dans `studio_dispatch.rs:291`).
  - `studio.video_review.quick_share.start` :
    - Actuel (`schemas/ui-rpc-methods.v1.json:582`) : `["compositionId","outputPath","resolution","sourceMode","versionId"]`
    - Attendu par `rpc-catalog.mjs` : `["compositionId","outputPath","sourceMode","versionId"]` (`resolution` est extrait dans `normalize_quick_share_resolution(params)`, qui ne commence pas par `handle_` ni `rpc_`, donc ignorée par `rpc-catalog.mjs:68`).
- **Impact :** échec immédiat de la vérification de contrat RPC ; de plus, lancer `pnpm run desktop:rpc-catalog` tel quel **retirerait silencieusement** le paramètre `resolution` du catalogue `desktop rpc`.
- **Correction recommandée :** lire `resolution` directement dans `handle_quick_share_start` (ou étendre `rpc-catalog.mjs`), harmoniser `outputPath`/`output_path` sur le pattern de `studio_storyboard.rs`, puis régénérer `ui-rpc-methods.v1.json`.

#### B3 — Quick Share en mode `live` ignore les LiveScenes `mp4_dirty`/manquantes et les modifications timeline non sauvegardées (`studio.dirty`)
- **Sources :**
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1218-1255`, `1379`
  - `backend/desktop/src/ui_bridge/render_controller.rs:120-165`, `621-642` (comportement de référence)
  - `frontend/desktop-ui/src/lib/videoReviewActions.ts:623-632`
- **Faits constatés :**
  1. Contrairement à `render_controller.rs`, `handle_quick_share_start` appelle `execute_native_unified_render` sans exécuter `find_dirty_live_scene_clip_ids` ni `ensure_dirty_live_scenes_baked_with_progress`. Une LiveScene modifiée (`mp4_dirty = true`) exporte d’anciennes images en cache ; une LiveScene sans `.mp4` cuit fait échouer le rendu.
  2. Le frontend (`videoReviewActions.ts:623-632`) déclenche `studio.video_review.quick_share.start` sans vérifier `studio.dirty` ni sauvegarder la composition en cours. Le backend relit `store.list_compositions(project_id)` depuis SQLite (`studio_video_review.rs:1218`) : les éditions non enregistrées sont silencieusement absentes de la vidéo exportée.
- **Correction recommandée :** sauvegarder automatiquement (ou refuser explicitement avec invite d’enregistrement) lorsque `studio.dirty` est vrai, et exécuter la passe de cuisson LiveScene (ou bloquer explicitement si des LiveScenes sont `mp4_dirty`/manquantes) avant `execute_native_unified_render`.

---

### HAUT

#### H1 — Absence d’enregistrement `workspace_leases/guard.rs` et aucune exclusion mutuelle avec `render_controller`
- **Sources :**
  - `backend/desktop/src/workspace_leases/guard.rs:64-70`, `95-159`
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1169-1176`, `1294-1317`
  - `backend/desktop/src/ui_bridge/render_controller.rs:516-535` (référence)
  - `backend/desktop/src/editing_studio/native_export/mod.rs:384`
  - `backend/desktop/src/editing_studio/native_export/span_job.rs:300`
- **Faits constatés :**
  - `studio.storyboard.export_zip` n’apparaît ni dans `READ_METHODS` (`guard.rs:64-70`) ni dans `map_ui_rpc_to_write_scope` (`guard.rs:95-159`).
  - `studio.video_review.quick_share.{start,cancel,status}` retournent tous `None` dans `map_ui_rpc_to_write_scope` : un `quick_share.start` contourne `LeaseScopeKind::Render` (à l’inverse de `studio.composition.export` et `studio.work_area.subrender` aux lignes `101-103`).
  - `handle_quick_share_start` ne vérifie pas `context.render_controller.is_running()` et ne prend aucun `ScopedZoneLease`. Un Quick Share peut tourner en parallèle d’un export complet ou d’un sous-rendu sur le même `composition_root`, hors visibilité de `JobsTray` / `workspace.leases` et sans bloquer une purge `Code & Artefacts`.
  - **Point rassurant vérifié :** dans `.cache/spans/`, `active.json` n’est **pas** écrasé par Quick Share car `native_export/mod.rs:384` exige `range_us.is_none() && output_size.is_none()`, et les clés de segments incluent `output_size` (`span_job.rs:300`) — pas de corruption directe entre `360p` et `1080p`, uniquement contention CPU/GPU/CEF/disque.
- **Correction recommandée :** ajouter `studio.storyboard.export_zip` et `studio.video_review.quick_share.{status,cancel}` dans `READ_METHODS` (ou scope dédié si écriture cache), mapper `studio.video_review.quick_share.start` sur `LeaseScopeKind::Render`, vérifier `render_controller.is_running()` et acquérir un `ScopedZoneLease` pendant le thread de rendu.

#### H2 — Risque élevé de latence et de timeout (180 s UI / 30 s CLI) sur un storyboard de 169 plans
- **Sources :**
  - `backend/desktop/src/ui_bridge/studio_storyboard.rs:308-320`, `738-743`
  - `backend/desktop/src/agent_cli/editing_studio/storyboard.rs:496-502`
  - `backend/desktop/src/editing_studio/storyboard/sheet.rs:250-251`, `791-834`
  - `backend/desktop/src/ui_bridge/handlers/studio_dispatch.rs:297-313`
  - `frontend/desktop-ui/src/lib/ipc.ts:25`
  - `backend/desktop/src/agent_cli/desktop_rpc.rs:14`
- **Faits constatés :**
  1. `build_board_state` pré-rend séquentiellement tous les plans en `480×270` **avant** même le filtrage `--act` / `actId` (`studio_storyboard.rs:739-743`, `agent_cli/editing_studio/storyboard.rs:498-502`).
  2. `export_storyboard_images_zip` exécute ensuite une deuxième passe synchrone et séquentielle sur les 169 plans à `960 px` sans thread de fond, sans événement de progression et sans annulation.
  3. Pour les plans vidéo non mis en cache, `decode_video_still` (`sheet.rs:791-834`) enchaîne jusqu’à **5 processus `ffmpeg.exe` séquentiels** (`time_sec`, `0.35*dur`, `0.65*dur`, `1.2`, `0.0`), soit jusqu’à `169 × 5 = 845` spawns.
  4. Le timeout WebSocket client `WS_CALL_TIMEOUT_MS = 180_000` (`ipc.ts:25`) démarre **pendant** que la boîte de dialogue OS `rfd::FileDialog::new().save_file()` est ouverte (`studio_dispatch.rs:297`). Sur 169 plans à froid + choix du dossier, la promesse UI peut expirer alors que le backend continue d’écrire le ZIP silencieusement.
  5. Le timeout par défaut du CLI `desktop rpc` est `DEFAULT_TIMEOUT_MS = 30_000` (`desktop_rpc.rs:14`), très insuffisant sans `--timeout-ms`.
  - **Point rassurant vérifié :** `ws.rs:116-123` exécute chaque frame RPC sur un thread `ui-v2-ws-rpc` dédié ; les pings/pongs WebSocket ne sont donc pas bloqués.
- **Correction recommandée :** sortir le `save_file()` en RPC rapide dédiée (`pick_output`), déplacer la génération ZIP sur un worker en tâche de fond avec événements de progression et annulation (sur le modèle de `quick_share`), filtrer `actId` avant tout rendu de vignettes, et éviter les doublons de génération `480` puis `960`.

#### H3 — Fuite possible de processus `ffmpeg.exe` orphelin en mode `render` (`transcode_quick_share_mp4`)
- **Sources :**
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1012-1065`
  - `backend/desktop/src/editing_studio/native_export/process.rs:1-5` (référence)
- **Faits constatés :**
  - `transcode_quick_share_mp4` lance `ffmpeg.exe` avec `background_command(&ffmpeg).spawn()` **sans** `ExportProcesses` ni Windows Job Object (`JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`). En cas de crash ou de fermeture brutale de Desktop, `ffmpeg.exe` reste actif en tâche de fond.
  - Si `command.spawn()` échoue (`studio_video_review.rs:1037-1039`), le fichier `stderr_path` créé à la ligne `1018` (`*.ffmpeg.log`) n’est pas supprimé.
- **Correction recommandée :** réutiliser `ExportProcesses` (ou un Job Object équivalent) et nettoyer `stderr_path` via un garde RAII sur tous les chemins d’erreur.

#### H4 — `composition_root` construit via `sanitize_file_name` au lieu de `safe_component` / `safe_path_component`
- **Sources :**
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:936-948`, `1246-1250`
  - `backend/desktop/src/editing_studio/workspace/composition_render.rs:388-392`
  - `backend/desktop/src/editing_studio/workspace/composition_render/limits.rs:15-26`
  - `backend/desktop/src/editing_studio/composition.rs:2930-2941`
- **Faits constatés :** `sanitize_file_name` ne remplace que les caractères de contrôle et `<>:"/\|?*`. Il laisse passer `".."` (qui peut remonter d’un niveau dans `desktop/editing-studio/..`) et diverge de la validation stricte `[A-Za-z0-9_-]{1,120}` utilisée par `composition_render` et `composition_bake` (risque de chemin `.cache/spans` différent ou hors profil si un identifiant sort de ce jeu de caractères).
- **Correction recommandée :** réutiliser `safe_path_component` pour `project_id` et `comp.composition_id` avant de joindre `composition_root`.

---

### MOYEN

#### M1 — Clipping (`overflow: hidden`) et `z-index` insuffisant de `.vr-quick-share-menu`
- **Sources :**
  - `frontend/desktop-ui/src/styles/studio-video-review.css:15`, `21`, `541`
  - `frontend/desktop-ui/src/components/studio/video-review/VideoReviewStage.svelte:804-817`
- **Faits constatés :**
  - `.vr-stage-panel` applique `overflow: hidden` (`studio-video-review.css:15`). Le menu déroulant `.vr-quick-share-menu` (`position: absolute; top: calc(100% + 6px); right: 0; width: 236px; z-index: 40;`) peut être tronqué en bas lorsque le panneau est de faible hauteur, et rogné à gauche lorsque `.vr-stage-head` wrappe en plusieurs lignes sur une largeur réduite (`min-width: 250px`).
  - En plein écran (`.vr-stage-panel.is-fullscreen { z-index: 95; }`), `.vr-fullscreen-drawer` (`studio-video-review.css:541`) possède `z-index: 105` : le menu (`z-index: 40`) passe **derrière** le tiroir de commentaires.
- **Note vérifiée :** les tokens CSS utilisés (`--bg-elevated`, `--separator`, `--error`, `--danger`) sont tous présents dans `frontend/desktop-ui/src/styles/tokens.css:24,35,52,54,104,115,131,133`.
- **Correction recommandée :** rendre le menu via un portail/popover hors `overflow: hidden` (ou positionnement dynamique borné au viewport) avec `z-index` supérieur à `105`.

#### M2 — Conflit de raccourci clavier `Escape` en plein écran / mode annotation
- **Sources :**
  - `frontend/desktop-ui/src/components/studio/video-review/VideoReviewStage.svelte:59-63`
  - `frontend/desktop-ui/src/components/studio/video-review/StudioVideoReviewView.svelte:105-113`
- **Faits constatés :** `onStageWindowKeydown` ferme `quickShareMenuOpen` sur `Escape` sans `event.stopPropagation()` ni `event.preventDefault()`. Le listener `window` parent dans `StudioVideoReviewView.svelte` reçoit le même événement `Escape` et ferme simultanément `stageFullscreen` ou désactive `annotationTool`.
- **Correction recommandée :** appeler `event.preventDefault(); event.stopPropagation();` lorsque `quickShareMenuOpen` est consommé (et enregistrer le handler en capture ou coordonner l’état dans le store).

#### M3 — Incohérence du cas audio-seul (`text_clips` / `image_sequencers` et `Version` sans `has_video`)
- **Sources :**
  - `frontend/desktop-ui/src/lib/videoReviewLive.ts:24-43`
  - `backend/desktop/src/editing_studio/review_live.rs:362-367`
  - `frontend/desktop-ui/src/components/studio/video-review/VideoReviewStage.svelte:29-32`
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1196`, `1229-1235`
  - `backend/desktop/src/editing_studio/store.rs:22-42`
- **Faits constatés :**
  1. `isCompositionAudioOnly` (TS et Rust) et `hasAnyTimelineContent` (TS) ne testent ni `text_clips` ni `image_sequencers`. Un montage typographique ou composé d’`image_sequencers` est classé audio-seul (ou vide), ce qui **désactive** le bouton `Partage rapide` côté UI alors que le backend (`studio_video_review.rs:1229-1235`) les accepte.
  2. En mode `render`, `Version` (`store.rs:22-42`) ne comporte pas de métadonnée `has_video`. Si un rendu n’a pas de flux vidéo ou porte `width = 0` / `height = 0`, `canQuickShare` reste actif et `preview_size(version.width.max(2), version.height.max(2), resolution)` (`studio_video_review.rs:1196`) déforme la sortie en carré `360×360` ou échoue sur `-vf scale=...`.
- **Correction recommandée :** aligner `isCompositionAudioOnly` / `hasAnyTimelineContent` sur le test visuel du backend, et sonder (`ffprobe`) ou vérifier `width > 0 && height > 0` et la présence d’un flux vidéo avant de transcoder en mode `render`.

#### M4 — Lecture complète du ZIP en mémoire pour SHA-256 et fuite de `.zip.tmp` sur erreur
- **Sources :**
  - `backend/desktop/src/editing_studio/storyboard/sheet.rs:237-335`
- **Faits constatés :**
  1. `let zip_bytes = fs::read(output_zip_path)` (`sheet.rs:330`) charge toute l’archive en RAM juste pour calculer le SHA-256 (pic mémoire inutile sur 169 PNG `960×540`).
  2. Entre les lignes `238` et `316`, toute erreur (lecture PNG, écriture entrée, `finish`, `flush`) quitte la fonction sans supprimer `tmp_path` (`*.zip.tmp`) ; le nettoyage n’est présent que dans la branche d’erreur de `fs::rename` (`sheet.rs:325`).
  3. Deux exports concurrents visant le même chemin partagent le même nom temporaire fixe `output_zip_path.with_extension("zip.tmp")`.
- **Correction recommandée :** utiliser un nom temporaire unique par exécution avec nettoyage RAII (`Drop`), et calculer le SHA-256 en flux (`BufReader` + `io::copy`).

#### M5 — État global `quick_share_state` partagé entre projets (blocage opaque, annulation croisée, bannière résiduelle)
- **Sources :**
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1169-1176`, `1528`, `1554-1561`
  - `frontend/desktop-ui/src/lib/videoReviewActions.ts:658-675`
- **Faits constatés :**
  1. Si un partage rapide tourne sur le projet A et l’utilisateur ouvre le projet B, `handle_quick_share_status` (`1554-1561`) renvoie un état inactif (`QuickShareState::default()`). En revanche, `handle_quick_share_start` (`1169-1176`) refuse avec `quick_share_busy`, sans que le projet B ne voie la tâche ni un bouton Annuler.
  2. `handle_quick_share_cancel` (`1528`) ignore `_project_id` : un appel depuis le projet B annule la tâche du projet A.
  3. `syncQuickShareStatusAction` (`videoReviewActions.ts:658-675`) ne remet pas `quickShareLastPath` / `quickShareLastSizeBytes` à `null` quand le nouveau projet n’a pas d’export récent, laissant la bannière du projet A affichée.
- **Correction recommandée :** inclure l’information d’occupation globale (avec `activeProjectId`) dans le statut, contrôler `project_id` dans `cancel`, et réinitialiser `quickShareLastPath`/`quickShareLastSizeBytes` dans `syncQuickShareStatusAction` quand `snap` est vide.

---

### MINEUR

#### m1 — Ellipsis Unicode `…` (`U+2026`) dans les noms de fichiers `.zip` et d’entrées internes
- **Sources :** `backend/desktop/src/editing_studio/storyboard/sheet.rs:104-112`, `265` ; `backend/desktop/src/editing_studio/storyboard/mod.rs:470-478`.
- **Constat :** `truncate_chars` ajoute `'…'` lorsque la longueur dépasse la limite (`28`/`24`/`20`/`36` caractères), produisant par exemple `images/001_Mon_titre….png`, potentiellement problématique pour certains scripts CLI ou outils ZIP.

#### m2 — Écarts mineurs de validation et de contrat CLI vs RPC
- **Sources :**
  - `backend/desktop/src/agent_cli/editing_studio/storyboard.rs:493-495` : `--width abc` retombe silencieusement à `960` au lieu de retourner une erreur.
  - `backend/desktop/src/agent_cli/editing_studio/storyboard.rs:504-511` : `--out` n’ajoute pas `.zip` si absent (contrairement à `studio_storyboard.rs:760-771`).
  - `backend/desktop/src/agent_cli/editing_studio/storyboard.rs:498-519` : aucun code structuré `storyboard_empty` côté CLI.
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1166` : tout `sourceMode` autre que `"render"` (ex. faute de frappe) bascule silencieusement en `"live"` sans erreur `invalid_params`.

#### m3 — Dédoublonnage non bouclé des noms d’entrées ZIP
- **Source :** `backend/desktop/src/editing_studio/storyboard/sheet.rs:266-269`.
- **Constat :** en cas de collision de nom dans `used_names`, un suffixe `_{idx + 1}` est ajouté une seule fois sans boucle de vérification (risque très faible tant que `plan.sequence` est unique).

#### m4 — Marge restante très faible sur le budget modulaire de `videoReviewStore.svelte.ts`
- **Sources :** `backend/desktop/src/ui_bridge/parity_contract_tests.rs:642` ; `frontend/desktop-ui/src/lib/videoReviewStore.svelte.ts`.
- **Mesure :** `28 041` octets pour un plafond strict de `28 672` octets (28 KiB), soit seulement **631 octets** de marge. Le contrat passe actuellement, mais risque de casser au prochain ajout.

#### m5 — Ergonomie / état du menu Partage rapide, portée `actId` et throttle de progression
- **Sources :**
  - `frontend/desktop-ui/src/lib/storyboardStore.svelte.ts:421` : `actId` est transmis uniquement en distance `act` ; en distance `plan`, cliquer « Exporter ZIP » exporte tout le film (à confirmer ; `exportContactSheets` ligne `395` envoie `this.activeActId || undefined`).
  - `frontend/desktop-ui/src/components/studio/video-review/VideoReviewStage.svelte:204-245` : `quickShareMenuOpen` n’est pas refermé lors d’un changement de `sourceMode`, de projet ou si `canQuickShare` passe à `false` ; absence de navigation clavier flèches/focus dans le `role="menu"`.
  - `backend/desktop/src/ui_bridge/studio_video_review.rs:1380-1399` : la progression finale `96 %` peut être filtrée par le throttle de `250 ms` juste avant `quick_share_finished`.

#### m6 — Comportement `with_extension("zip.tmp")` et restriction Windows
- **Source :** `backend/desktop/src/editing_studio/storyboard/sheet.rs:237`, `348-358`.
- **Constat :** en CLI si `--out` ne finit pas par `.zip` (ex. `foo.tar`), `with_extension("zip.tmp")` crée `foo.zip.tmp` avant renommage vers `foo.tar`. Hors Windows, `write_storyboard_zip_archive` renvoie un refus statique (attendu si cible exclusivement Windows).

---

## Éléments recherchés mais absents / non reproduits

- **`latest-errors.md` :** fichier **introuvable** dans le dépôt (recherche récursive profondeur 4 et `git ls-files "*error*"` ; seuls des rapports datés sous `memory/2026-10-*` existent).
- **Blocage de la boucle WebSocket par `rfd::FileDialog` / `export_zip` :** non reproduit (`ui_bridge/ws.rs:116-123` exécute chaque requête RPC sur un thread `ui-v2-ws-rpc`).
- **Écrasement de `.cache/spans/active.json` par Quick Share :** protégé par `native_export/mod.rs:384` (`range_us.is_none() && output_size.is_none()`).
- **Tokens CSS manquants dans `VideoReviewStage.svelte` :** non reproduit (`--bg-elevated`, `--separator`, `--error`, `--danger` existent dans `tokens.css`).
