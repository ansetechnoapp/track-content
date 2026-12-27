# LOT-VR12-COMBINED-SPEC — Salle de Projection Live, Revue Audio Seul & Annotations Agent-First (VR1 + VR2)

Date : 2026-12-18  
Plan directeur : [MASTER-PLAN.md](MASTER-PLAN.md)  
Mode d'exécution : **2 Vagues Code-Only (0 `cargo` / 0 `pnpm` intermédiaire) → 1 Passe de Vérification Unique**

---

## 0. Garde-Fous Non Négociables

1. **Zéro modification sur les 11 fichiers protégés :**
   `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
2. **Budgets de modularité stricts :**
   - 0 fichier `.rs` > `204 800` o (200 Ko) — le nouveau `src/editing_studio/review_live.rs` doit rester `< 22 000` o.
   - 0 fichier UI v2 (`.svelte`, `.ts`, `.css`) > `46 080` o (45 Ko) — **ATTENTION** `videoReviewStore.svelte.ts` pèse déjà `37 106` o : déporter toute nouvelle logique pure/annotation/live dans `resources/ui-v2/src/lib/videoReviewLive.ts` (`< 12 000` o) afin que `videoReviewStore.svelte.ts` reste `< 42 500` o !
3. **Design System 100 % `tokens.css` :**
   - Zéro nouvelle couleur hex/rgba codée en dur dans les fichiers `.svelte` modifiés ou créés (les 4 couleurs de tracé d'annotation vectorielle restent centralisées dans `REVIEW_ANNOTATION_COLORS` de `videoReviewHelpers.ts`, utilisé aussi pour le rendu SVG brûlé).
4. **Rétrocompatibilité totale SQLite & Tests :**
   - `studio_comments` garde exactement ses 15 colonnes existantes (zéro `ALTER TABLE` cassant les tests existants). Toutes les métadonnées enrichies vivent dans `studio_comment_meta` (créée idempotemment via `CREATE TABLE IF NOT EXISTS`).
   - `StudioStore::list_renders()` exclut les rendus virtuels `live_render_%` afin que le compteur `Rendus (N)` et tous les tests existants de rendus restent 100 % intacts.
5. **Parité Agent-First :**
   - Les commentaires live/audio et leurs métadonnées (`endTimestampUs`, `isGlobal`, `categoryTag`, `targetClipId`, `targetTrackId`, `offsetInClipUs`, `transcriptExcerpt`, `annotation`, `annotatedProofPath`) sont sérialisés directement sur `Comment` (champ optionnel `meta`), donc visibles automatiquement dans `editing-studio comments` ET consommés par `active-planner apply-review-batch`.

---

## VAGUE 1 (Code-Only) — Lot VR1 : Socle Live/Audio SQLite, Preuves & Scènes Live/Audio

*Rappel : ne lancer aucune commande `cargo` ni `pnpm` durant la Vague 1.*

### VR1.1 — Nouveau module Rust `src/editing_studio/review_live.rs` (`< 22 000` o)
Déclarer `pub mod review_live;` dans `src/editing_studio/mod.rs` et implémenter :
1. **Types sérialisables (`#[serde(rename_all = "camelCase")]`) :**
   - `ReviewAnnotationShape` (enum taggé `#[serde(tag = "kind", rename_all = "snake_case")]`) :
     - `Pin { x_pct: f64, y_pct: f64, color: String }`
     - `Arrow { x1_pct: f64, y1_pct: f64, x2_pct: f64, y2_pct: f64, color: String }`
     - `Box { x_pct: f64, y_pct: f64, w_pct: f64, h_pct: f64, color: String }`
     - `Circle { x_pct: f64, y_pct: f64, rx_pct: f64, ry_pct: f64, color: String }`
     - `Freehand { points: Vec<[f64; 2]>, color: String }`
   - `ReviewAnnotationPayload { shapes: Vec<ReviewAnnotationShape> }` (accepter aussi en désérialisation l'ancien format mono-forme `pin`/`box` si nécessaire).
   - `CommentReviewMeta` :
     - `source_kind: String` (`"render" | "composition_video" | "composition_audio"`)
     - `composition_id: Option<String>`
     - `composition_revision: Option<u64>`
     - `end_timestamp_us: Option<i64>`
     - `is_global: bool`
     - `category_tag: Option<String>` (`"visual" | "audio" | "pacing" | "text" | "motion" | "fact_check"`)
     - `target_clip_id: Option<String>`
     - `target_track_id: Option<String>`
     - `offset_in_clip_us: Option<i64>`
     - `transcript_excerpt: Option<String>`
     - `annotation: Option<ReviewAnnotationPayload>`
     - `annotated_proof_path: Option<String>`
2. **Table SQLite compagnon `studio_comment_meta` (`ensure_meta_table(conn: &Connection)`) :**
   ```sql
   CREATE TABLE IF NOT EXISTS studio_comment_meta (
     comment_id TEXT PRIMARY KEY REFERENCES studio_comments(comment_id) ON DELETE CASCADE,
     source_kind TEXT NOT NULL DEFAULT 'render',
     composition_id TEXT,
     composition_revision INTEGER,
     end_timestamp_us INTEGER,
     is_global INTEGER NOT NULL DEFAULT 0,
     category_tag TEXT,
     target_clip_id TEXT,
     target_track_id TEXT,
     offset_in_clip_us INTEGER,
     transcript_excerpt TEXT,
     annotation_json TEXT,
     annotated_proof_path TEXT,
     updated_at_ms INTEGER NOT NULL
   );
   ```
   Fonctions : `upsert_comment_meta(conn, comment_id, &meta)` et `load_comment_meta(conn, comment_id) -> Result<Option<CommentReviewMeta>, String>` (si la table n'existe pas encore sur une ancienne base lecture seule, retourner `Ok(None)` sans erreur).
3. **Ancre virtuelle canonique `ensure_live_composition_version(store: &StudioStore, project_id: &str, composition_id: &str) -> Result<Version, String>` :**
   - Charge la `Composition` via `store.list_compositions(project_id)`.
   - Construit :
     - `render_id = format!("live_render_{}", comp.composition_id)`
     - `version_id = format!("live_comp_{}", comp.composition_id)`
     - `storage_path = format!("live://composition/{}", comp.composition_id)`
     - `duration_us = comp.duration_us().max(1_000_000)`
     - `fps_num = comp.fps_num.max(1)`, `fps_den = comp.fps_den.max(1)`
     - `fps = (fps_num as f64 / fps_den as f64).max(1.0)`
     - `frame_count = ((duration_us as f64 / 1_000_000.0) * fps).ceil().max(1.0) as u64`
     - `sha256` = empreinte déterministe 64 hex de `version_id` (`"0".repeat(64)` ou SHA-256 hex).
   - Effectue un `INSERT OR IGNORE` dans `studio_renders` (nom `format!("Montage en direct · {}", comp.name)`), puis un `INSERT ... ON CONFLICT(version_id) DO UPDATE SET duration_us=excluded.duration_us, width=excluded.width, height=excluded.height, frame_count=excluded.frame_count, fps_num=excluded.fps_num, fps_den=excluded.fps_den` dans `studio_versions` (avec `codec = "composition"`, `origin = "live_composition"`, `request_id = format!("req_{version_id}")`).
   - Retourne `store.version(&version_id)`.
4. **Preuve Live Visuelle (`prepare_live_composition_proof`) & Preuve Audio Seul (`render_audio_proof_png`) :**
   - Détermine si la composition est audio-seul à `timestamp_us` (ou globalement : `video_clips.is_empty() && image_clips.is_empty() && graphic_clips.is_empty() && quiz_clips.is_empty()`).
   - **Si des visuels existent :** appelle `preview_capture::capture_composition_preview_from_store(store, ...)` à `timecode_sec = timestamp_us as f64 / 1_000_000.0`, en écrivant dans `<proofs_dir>/live-frame-<frame_index:010>.png`, calcule `hash_file`, et renvoie `PreparedProof` + `sourceKind = "composition_video"`.
   - **Si Audio seul (0 clip visuel) :** génère un PNG net `960 × 320` via `resvg` (`render_audio_proof_png`) affichant :
     - Fond sombre sobre `#0d1017`, titre `Revue Audio · <nom chronologie>`, badge timecode (`01:14.200` ou plage `01:14.200 → 01:19.500`),
     - Pistes audio actives à cet instant + barres de forme d'onde synthétisées proprement,
     - Extrait de transcription/script s'il y en a un (`transcript_excerpt`).
     - Écrit dans `<proofs_dir>/live-audio-<timestamp_us>.png`, calcule `hash_file`, renvoie `PreparedProof` + `sourceKind = "composition_audio"`.
5. **Brûlage des annotations vectorielles sur la preuve (`render_annotated_proof_png`) :**
   - Prend `clean_proof_path: &Path` et `annotation: &ReviewAnnotationPayload`.
   - Charge l'image PNG propre (`image::open`), génère un overlay SVG exact aux mêmes dimensions `(w, h)` avec :
     - `Pin` : cercle rempli + anneau blanc + numéro `#i`,
     - `Arrow` : `<line>` + pointe `<polygon>` orientée selon `atan2(dy, dx)`,
     - `Box` : `<rect>` bordure `3px` + fond translucide `14%`,
     - `Circle` : `<ellipse>` bordure `3px` + fond translucide `14%`,
     - `Freehand` : `<polyline fill="none" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/>`.
   - Rastérise via `resvg::usvg` + `resvg::tiny_skia` (déjà utilisés dans `preview_capture.rs`), superpose via `image::imageops::overlay`, sauvegarde à côté sous `<stem>-annotated.png` et retourne son chemin.
6. **Tests unitaires purs dans `review_live.rs` (au moins 4 tests hors-ligne) :**
   - `ensure_live_composition_version_is_idempotent_and_hidden_from_exported_renders`
   - `audio_only_proof_generates_valid_png_with_64_hex_sha256`
   - `annotated_proof_burns_arrow_box_circle_and_freehand_onto_png`
   - `comment_meta_roundtrips_range_clip_target_tag_and_annotations`

### VR1.2 — Raccordement dans `src/editing_studio/store.rs`, `src/ui_bridge/studio_video_review.rs` et `src/active_planner/review_batch.rs`
1. **`src/editing_studio/store.rs` :**
   - Ajouter `#[serde(default, skip_serializing_if = "Option::is_none")] pub meta: Option<super::review_live::CommentReviewMeta>` sur `pub struct Comment`.
   - Dans `list_renders(...)`, ajouter `AND r.render_id NOT LIKE 'live_render_%'` afin que les rendus virtuels live n'apparaissent jamais dans la liste des rendus MP4 exportés.
   - Dans `comments(...)` et `comments_for_comment(...)`, hydrater `comment.meta = super::review_live::load_comment_meta(&self.database.connection, &comment.comment_id)?;`.
   - Dans `version_in_project` (`studio_video_review.rs`), autoriser une version si son `render_id` appartient à `project_id` dans `studio_renders` (y compris `live_render_%`, via requête SQL `SELECT project_id FROM studio_renders WHERE render_id=?1`), au lieu de filtrer uniquement via `list_renders`.
2. **`src/ui_bridge/studio_video_review.rs` :**
   - Ajouter 2 nouvelles méthodes RPC enregistrées dans `dispatch(...)` (et classées dans `workspace_leases/guard.rs` : `live_state` en lecture, `request_live_proof` en lecture/préparation) :
     - `"studio.video_review.live_state"` : appelle `ensure_live_composition_version` pour `compositionId` (ou la 1re composition du projet si omis), retourne `{ ok, version, comments, draft, isAudioOnly, compositionId, compositionName, compositionRevision, durationUs, fpsNum, fpsDen }`.
     - `"studio.video_review.request_live_proof"` : prend `{ projectId, compositionId, timestampUs, endTimestampUs?, transcriptExcerpt? }`, assure la version live, génère la preuve visuelle ou audio-seul via `review_live::prepare_live_composition_proof`, et renvoie `{ versionId, sourceKind, proof }`.
   - Étendre `"studio.video_review.save_comment"` : accepter un champ optionnel `meta` (`CommentReviewMeta`) dans `params`. Après `store.create_comment(&draft)`, si `meta` est fourni :
     - Si `meta.annotation` contient ≥ 1 forme et que `draft.proof_path` existe sur disque, appeler `review_live::render_annotated_proof_png(...)` et remplir `meta.annotated_proof_path`.
     - Appeler `review_live::upsert_comment_meta(&store.database.connection, &comment.comment_id, &meta)`.
     - Relire `comments` (hydratés avec `.meta`) et renvoyer `{ comment, comments }`.
   - Assurer que `handle_state` tolère aussi un `versionId` live si explicitement passé, sans casser le comportement par défaut des rendus exportés.
3. **`src/active_planner/review_batch.rs` :**
   - Lorsqu'un commentaire possède `comment.meta`, enrichir automatiquement le texte transmis au plan / skill / gap :
     - Format temporel : `[Global]` si `meta.is_global`, `[01:12 → 01:18]` si `meta.end_timestamp_us` est défini (`> timestamp_us`), sinon `[01:12]`.
     - Préfixer le tag catégorie s'il est présent (ex. `[audio]`, `[visual]`, `[pacing]`).
     - Inclure `clip=<target_clip_id>` et `preuve_annotée=<annotated_proof_path>` si présents.
     - Si `item.phase` est omis, inférer la phase par défaut depuis `meta.category_tag` : `"audio"` → `"audio"`, `"text" | "fact_check"` → `"script"`, `"visual"` → `"visuals"`, sinon `"assembly"`.
     - Pour `"software_gap"`, préférer `meta.annotated_proof_path` sur `comment.proof_path` pour `evidence_path`.
   - Ajouter 1 test unitaire dans `review_batch.rs` prouvant que `apply_review_batch` traite un commentaire issu de `live_comp_*` avec plage `[A → B]`, tag `audio` et `annotated_proof_path`.

### VR1.3 — Store Live & 2 Nouvelles Scènes Frontend (`videoReviewLive.ts`, `VideoReviewLiveStage.svelte`, `VideoReviewAudioStage.svelte`)
1. **`resources/ui-v2/src/lib/videoReviewTypes.ts` :**
   - Ajouter `ReviewSourceMode = 'live' | 'render'`.
   - Étendre `ReviewAnnotationTool = 'none' | 'pin' | 'arrow' | 'box' | 'circle' | 'freehand'`.
   - Étendre `ReviewAnnotationShape` (les 5 formes) + `ReviewAnnotationPayload { shapes: ReviewAnnotationShape[] }`.
   - Ajouter `ReviewCategoryTag = 'visual' | 'audio' | 'pacing' | 'text' | 'motion' | 'fact_check'`.
   - Ajouter `CommentReviewMeta` et le champ optionnel `meta?: CommentReviewMeta | null` sur `ReviewComment`.
2. **Nouveau helper `resources/ui-v2/src/lib/videoReviewLive.ts` (`< 12 000` o) :**
   - `isCompositionAudioOnly(comp)` : retourne `true` si la composition a ≥ 1 `audio_clip` actif et 0 clip visuel (`video_clips`, `image_clips`, `graphic_clips`, `quiz_clips`).
   - `hasAnyTimelineContent(comp)` : retourne `true` dès qu'il y a au moins 1 clip audio, vidéo, image, texte, graphique ou quiz.
   - `pickTopmostClipAtPoint(comp, playheadUs, xPct, yPct)` : identifie le clip visible le plus haut dans la pile Z à `playheadUs` (`clipId`, `trackId`, `trackName`, `label`, `offsetInClipUs`) — y compris un `TextClip` si le clic tombe proche de `(x_percent, y_percent)`.
   - `findActiveTranscriptSegment(comp, playheadUs)` : retourne le `TextClip` ou segment actif à `playheadUs` (pour pré-remplir `transcriptExcerpt` et la plage `[A → B]`).
   - `normalizeAnnotationPayload(...)` : normalise proprement les formes (compatibilité avec anciennes annotations `localStorage`).
3. **`resources/ui-v2/src/lib/videoReviewStore.svelte.ts` (rester `< 42 500` o) :**
   - Ajouter les états réactifs minimaux :
     - `sourceMode = $state<ReviewSourceMode>('live')`
     - `liveCompositionId = $state('')`
     - `liveVersionId = $state('')`
     - `liveIsAudioOnly = $state(false)`
     - `draftEndTimestampUs = $state<number | null>(null)` (plage `[A → B]`)
     - `draftIsGlobal = $state(false)`
     - `draftCategoryTag = $state<ReviewCategoryTag | null>(null)`
     - `draftTargetClip = $state<{ clipId: string; trackId: string; label: string; offsetInClipUs: number } | null>(null)`
     - `draftTranscriptExcerpt = $state<string | null>(null)`
     - `draftShapes = $state<ReviewAnnotationShape[]>([])` (multi-formes avec `undoLastShape()` et `clearDraftAnnotation()`)
   - **Auto-sélection intelligente au chargement (`refresh()`):**
     - Charge les rendus exportés (`studio.video_review.state`).
     - Si `studio.activeComp` existe et `hasAnyTimelineContent(studio.activeComp)` est vrai (et que l'utilisateur n'a pas explicitement sélectionné `'render'`), bascule automatiquement en `sourceMode = 'live'` et appelle `loadLiveReview(studio.activeComp.composition_id)` (via `studio.video_review.live_state`) → **0 écran noir !**
     - Synchronise la lecture live directement avec `studio.playheadUs`, `studio.playing`, `studio.playbackRate`, `studio.seek(...)` et `studio.togglePlay()` quand `sourceMode === 'live'`.
   - `beginComment()` en mode `'live'` : met `studio` en pause, fige `timestampUs = studio.playheadUs`, appelle `studio.video_review.request_live_proof`, renseigne `draftAnchor` et `draftTranscriptExcerpt` si présent.
   - `saveComment()` : envoie le champ `meta` complet (`sourceKind`, `compositionId`, `compositionRevision`, `endTimestampUs`, `isGlobal`, `categoryTag`, `targetClipId`, `targetTrackId`, `offsetInClipUs`, `transcriptExcerpt`, `annotation: draftShapes.length > 0 ? { shapes: draftShapes } : null`) à `studio.video_review.save_comment`.
   - `annotationShapesForComment(comment)` : lit **d'abord** `comment.meta?.annotation?.shapes` depuis SQLite, avec repli lecture seule sur les vieilles entrées `localStorage` pour ne perdre aucune ancienne annotation.
4. **Nouveau composant `VideoReviewLiveStage.svelte` (`< 14 000` o) :**
   - Affiche la `Composition` active en plein cadre dans `.vr-viewport` (réutilise `PreviewCanvasLayers.svelte`, `MotionStageAtmosphereOverlay.svelte`, `buildAudioPlaybackSpecs`, `audioEngine.sync` et `syncPreviewVideoElements`, avec nettoyage `audioEngine.stopAll()` dans `onDestroy`).
   - Superpose `<VideoReviewAnnotationLayer />` exactement sur `.vr-media-box` dimensionné au ratio exact de la composition (`width × height`).
   - Lors d'un clic d'annotation en `(xPct, yPct)`, appelle `pickTopmostClipAtPoint(comp, studio.playheadUs, xPct, yPct)` et alimente `videoReview.draftTargetClip`.
   - Respecte la boucle `[A → B]` (`activeLoopWindow`) et la vitesse `videoReview.playbackRate`.
5. **Nouveau composant `VideoReviewAudioStage.svelte` (`< 14 000` o) :**
   - Affiché automatiquement en mode `'live'` quand `isCompositionAudioOnly(studio.activeComp)` est vrai.
   - Pilote `audioEngine.sync(...)` sur `studio.playheadUs` / `studio.playing` / `studio.playbackRate` (nettoyage `audioEngine.stopAll()` dans `onDestroy`).
   - Rend une scène dédiée élégante (100 % `tokens.css`) :
     - **En-tête Audio :** pistes actives (Voix, Musique, SFX), durée totale, mini VU-mètre live (`audioEngine.getMasterLevel()`).
     - **Forme d'onde multipiste interactive (SVG/Canvas) :** barres propres par piste audio, tête de lecture cliquable/draggable, glisser avec `Shift` ou poignées pour définir directement une plage `[A → B]` (`draftEndTimestampUs`), et marqueurs de commentaires cliquables.
     - **Ruban Script / Transcription synchronisé** (si `comp.text_clips.length > 0`) : liste les phrases horodatées, met en surbrillance le segment en cours de lecture, et propose un bouton 1-clic **`Commenter ce passage`** qui définit immédiatement la plage `[start_us → start_us + duration_us]`, pré-remplit `transcriptExcerpt` et ouvre le compositeur !
6. **`VideoReviewCompareViewport.svelte` & `VideoReviewStage.svelte` :**
   - Dans l'en-tête `.vr-stage-head`, remplacer les menus vides par un **sélecteur de source segmenté clair** :
     - Bouton **`● Montage en direct`** (actif si une composition a du contenu, avec pastille `Audio seul` si `liveIsAudioOnly`, et nom de la chronologie).
     - Bouton **`Rendus ({videoReview.renders.length})`** (qui affiche les `<select>` Rendu / Version + `Simple / Rideau / Côte à côte` uniquement quand `sourceMode === 'render'`).
   - En mode `'live'`, `hasActiveSource` vaut `true` dès que `studio.activeComp` a du contenu → le scrubber, la barre de transport, la boucle, la vitesse, les outils d'annotation et le panneau Commentaires sont **100 % actifs immédiatement** !

---

## VAGUE 2 (Code-Only) — Lot VR2 : 5 Outils Vectoriels, Plages `[A → B]`, Tags, Plein Écran, Dictée & Micro-polish UP123

*Rappel : ne lancer aucune commande `cargo` ni `pnpm` durant la Vague 2.*

### VR2.1 — Boîte à outils d'annotation vectorielle 5 formes (`VideoReviewAnnotationLayer.svelte` & `VideoReviewStage.svelte`)
1. **`VideoReviewAnnotationLayer.svelte` :**
   - Remplacer les `<div>` simples par un `<svg class="vr-anno-svg" viewBox="0 0 100 100" preserveAspectRatio="none">` superposé proprement + repères interactifs :
     - Supporter le tracé interactif des **5 outils** : `pin` (clic), `arrow` (drag `x1,y1 → x2,y2` avec pointe proportionnelle), `box` (drag rectangle), `circle` (drag ellipse centrée ou bornée), `freehand` (drag continu avec décimation simple distance ≥ 0.6 % pour un JSON léger).
     - Permettre de **combiner plusieurs formes** dans un même commentaire (`draftShapes.push(...)` sans effacer les formes précédentes !).
     - Afficher aussi les annotations enregistrées (`comment.meta.annotation.shapes`) lorsque la tête de lecture est sur le timecode (ou dans la plage `[timestamp_us, end_timestamp_us]`) du commentaire.
     - En mode `'live'`, au premier point posé, appeler `onPointPicked?.(xPct, yPct)` pour auto-identifier le clip ciblé.
2. **`VideoReviewStage.svelte` :**
   - Enrichir la barre d'outils d'annotation (visible en mode `'live'` visuel et en mode `'render'` simple) avec les 5 boutons compacts + raccourcis clavier `1` (`Épingle`), `2` (`Flèche`), `3` (`Cadre`), `4` (`Cercle`), `5` (`Dessin`), plus **`Annuler trait`** (`undoLastShape`) et **`Effacer`**, et les 4 pastilles de couleur.
   - Ajouter les contrôles de **Plage `[A → B]`** directement dans la barre de transport :
     - Boutons **`[A`** (`I`) et **`B]`** (`O`) pour borner un passage de commentaire (et badge cliquable `A 01:12 → B 01:18 ×` pour effacer la plage).
     - Raccourcis clavier dans `StudioVideoReviewView.svelte` : `1..5` (outils d'annotation quand hors champ texte), `I` (poser début plage / commentaire), `O` (poser fin plage `[A → B]`), `V` (démarrer/arrêter dictée vocale quand le compositeur est ouvert).
   - **Commentaire en plein écran (`F`) :** lorsque `videoReview.stageFullscreen` est vrai, afficher un bouton discret **`Commenter (C)`** dans l'en-tête plein écran qui ouvre un **tiroir flottant compact** à droite du plein écran (contenant le compositeur de remarque actif) sans quitter le plein écran !

### VR2.2 — Scrubber avec Plages `[A → B]` (`VideoReviewScrubber.svelte`)
- En mode `'live'`, lire `durationSec` depuis `studio.durationUs / 1_000_000`, `currentTimeSeconds` depuis `studio.playheadUs / 1_000_000`, et piloter `studio.seek(...)` au clic/drag.
- Afficher sur la piste du scrubber :
  - Des **barres de plage horizontales** colorées pour tout commentaire ayant `meta.endTimestampUs > timestamp_us` (en plus des pastilles rondes pour les commentaires ponctuels).
  - La **zone brouillon `[A → B]`** en cours de composition (`draftAnchor.timestampUs` → `draftEndTimestampUs`).

### VR2.3 — Compositeur & Cartes enrichies (`VideoReviewCommentsPanel.svelte`)
1. **Compositeur (`vr-composer`) :**
   - Afficher les **6 puces de catégorie** (`Visuel`, `Audio/Voix`, `Rythme/Cut`, `Texte`, `Motion`, `Fact-check`).
   - Afficher le **mode d'ancrage temporel** : badge `01:14.200` (ou `01:14.200 → 01:19.500` si plage active) + case/bascule **`Note globale (sans timecode)`**.
   - Afficher la **cible auto-détectée** si présente (ex. `Clip ciblé : 1002.png · Piste Visuels ×`) et l'**extrait de script** si présent.
   - Afficher le **compteur de formes annotées** (`2 annotations prêtes` + `Annuler trait` / `Effacer`).
   - Ajouter le bouton **Dictée vocale (`V`)** utilisant `window.SpeechRecognition || window.webkitSpeechRecognition` (`lang = 'fr-FR'`, `interimResults = true`) : s'il est supporté par le moteur WebView2, transcrit en direct dans `draftText` ; sinon affiche un message discret non bloquant.
   - Permettre de cliquer `＋ Ajouter un commentaire · C` dès qu'une source (live OU rendu) est active.
2. **Cartes de commentaires (`vr-comment-card`) :**
   - Afficher la plage complète (`01:12.0 → 01:18.5`) ou `Global`, la puce de catégorie (`Audio/Voix`, `Visuel`…), la puce de clip ciblé si présente, et le nombre d'annotations (`2 tracés`).
   - Sur la miniature de preuve, préférer `comment.meta?.annotatedProofPath ?? comment.proof_path` afin que l'utilisateur voie directement sa capture annotée dans la carte !
   - En bas du panneau (`vr-batch`), permettre d'envoyer le lot vers **`Envoyer au Plan & Skills`** aussi bien en mode `'live'` qu'en mode `'render'` (en passant `versionId: videoReview.activeVersionId`).

### VR2.4 — Clôture des 3 micro-finitions UP123 (zéro dette laissée derrière)
1. **`resources/ui-v2/src/styles/studio-timeline.css` :**
   - Ajouter `.tl-chrono-pin { display: inline-flex; align-items: center; color: var(--text-muted); flex-shrink: 0; }` et `.tl-chrono-pin.active { color: var(--accent); }`.
   - Supprimer le second bloc `.tl-track-actions` dupliqué.
2. **`resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte` :**
   - Calculer `fps` proprement via `studio.activeComp?.fps_num && studio.activeComp?.fps_den ? studio.activeComp.fps_num / studio.activeComp.fps_den : 30`.

---

## 3. Passe de Vérification Unique (Exécutée UNE SEULE FOIS après les 2 Vagues Code-Only)

1. **Contrôle rapide types & compile (batch-fix si nécessaire) :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**
   - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` → code retour `0`
2. **Contrôle des garde-fous :**
   - `git diff --name-only` : **0** des 11 fichiers protégés modifiés.
   - `Get-Item` sur tous les fichiers créés/modifiés : **0** UI v2 `> 46 080` o (vérifier particulièrement `videoReviewStore.svelte.ts < 42 500` o), **0** `.rs > 204 800` o.
   - 0 nouvelle couleur hex/`rgba()` dans les composants `.svelte` modifiés/créés.
3. **Tests ciblés rapides (`-- --test-threads=1`) :**
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml review_live -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml review_batch -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml parity_contract_tests -- --test-threads=1`
4. **Porte Qualité Complète 6/6 (`Invoke-MaintenanceGate.ps1` sans `-SkipTests`) :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *(Note : si les 2 tests `worker::tests::media_command_*` sensibles à la charge CPU timeoutent sous 8 threads, le signaler factuellement et re-vérifier ces 2 tests isolément en `-- --test-threads=1`.)*
5. **Compilation finale du binaire debug :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   ```
6. **Rapport final obligatoire :**
   Écrire `native/track-content-desktop/docs/video-review-evolution/LOT-VR12-REPORT.md` avec le résumé des 2 vagues (`VR1`, `VR2`), les tailles exactes en octets (`Get-Item`), le contrôle des 11 fichiers protégés, et les résultats complets des portes de validation.
