# LOT-VR12-AUDIT — Audit Architecte Cloud & 7 Correctifs Bloquants Post-VR12

Date : 2026-12-18  
Périmètre audité : 100 % des fichiers créés/modifiés VR1 + VR2 (`review_live.rs`, `store.rs`, `studio_video_review.rs`, `review_batch.rs`, `videoReviewTypes.ts`, `videoReviewLive.ts`, `videoReviewStore.svelte.ts`, `VideoReviewLiveStage.svelte`, `VideoReviewAudioStage.svelte`, `VideoReviewCompareViewport.svelte`, `VideoReviewStage.svelte`, `StudioVideoReviewView.svelte`, `VideoReviewAnnotationLayer.svelte`, `VideoReviewScrubber.svelte`, `VideoReviewCommentsPanel.svelte`, `studio-video-review.css`, `studio-timeline.css`, `StudioAgentDiffBar.svelte`, `dist/index.html`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 7 correctifs chirurgicaux obligatoires (5 bloquants, 1 haut, 1 moyen) avant validation VR12.**

### Ce qui est déjà bon (à conserver)
- Les **11 fichiers protégés** sont strictement intacts (`0` modification).
- Les **3 micro-finitions UP123** (`studio-timeline.css` `.tl-chrono-pin` + déduplication `.tl-track-actions`, et `fps_num/fps_den` dans `StudioAgentDiffBar.svelte`) sont **propres et validées**.
- `src/editing_studio/review_live.rs` (`ensure_meta_table`, `upsert_comment_meta`, `load_comment_meta`, `ensure_live_composition_version`, `render_audio_proof_png`, `render_annotated_proof_png` + 4 tests) et `src/editing_studio/store.rs` (`NOT LIKE 'live_render_%'` + hydratation `comment.meta`) constituent une très bonne base.

---

## Correctif 1 (BLOQUANT — `save_draft` / `save_comment` échouent à 100 % en mode Live)
**Fichiers :** `src/ui_bridge/studio_video_review.rs`, `src/editing_studio/review_live.rs`

### Défauts constatés
1. `handle_request_live_proof` renvoie un objet `proof` **sans `pts`, `timeBaseNum` ni `timeBaseDen`**, alors que `draft_from_params` (ligne 384) rejette systématiquement tout payload sans `pts` (`"La preuve exacte ne déclare pas son PTS."`). Résultat : **impossible d'enregistrer un seul commentaire en mode Live !**
2. Dans `review_live.rs::prepare_live_composition_proof`, `frame_index` vaut `round(clamped_ts * fps)` sans être borné à `version.frame_count.saturating_sub(1)` : commenter à la fin de la timeline est rejeté par `store.rs::create_comment` (`frame_index >= version.frame_count`).
3. `handle_request_live_proof` écrit les PNG dans `std::env::temp_dir().join("track-content-proofs")` (dossier temporaire OS volatil) au lieu d'un dossier persistant du Studio.

### Corrections exactes
1. Dans `review_live.rs::PreparedLiveProof`, ajouter `pub pts: i64`, `pub time_base_num: u32`, `pub time_base_den: u32`.
2. Dans `prepare_live_composition_proof` :
   - Clamper `let frame_index = raw_frame_index.min(version.frame_count.saturating_sub(1));`.
   - Définir `pts: frame_index as i64`, `time_base_num: version.time_base_num`, `time_base_den: version.time_base_den`.
3. Dans `studio_video_review.rs::handle_request_live_proof` :
   - Utiliser le stockage persistant `let proofs_dir = store.desktop_root.join("review-proofs").join(project_id);`.
   - Renvoyer dans `proof` les 7 champs exacts attendus par `PreparedProof` & `draft_from_params` :
     `proofPath`, `proofSha256`, `frameIndex`, `pts`, `timeBaseNum`, `timeBaseDen`, `timestampUs`.
4. Ajouter un test unitaire dans `review_live.rs` vérifiant que `prepare_live_composition_proof` à `timestamp_us = comp.duration_us()` produit `frame_index < version.frame_count` et que `store.create_comment(...)` réussit avec ces valeurs.

---

## Correctif 2 (BLOQUANT — `VideoReviewLiveStage.svelte` & `VideoReviewAudioStage.svelte` ne lisent ni la vidéo ni l'audio !)
**Fichiers :** `resources/ui-v2/src/components/studio/VideoReviewLiveStage.svelte`, `resources/ui-v2/src/components/studio/VideoReviewAudioStage.svelte`

### Défauts constatés
1. `VideoReviewLiveStage.svelte` est actuellement un **cadre gris vide** qui n'affiche que `{comp.name}` et `{compWidth}×{compHeight}` ! Il ne rend ni les vidéos, ni les images, ni les textes, ni les effets/worlds, et n'appelle jamais `audioEngine.sync(...)` ni `syncPreviewVideoElements(...)`.
2. `VideoReviewAudioStage.svelte` n'appelle jamais `audioEngine.sync(...)` (**0 son joué**) et affiche 64 barres fixes factices `(idx * 37) % 96` qui ignorent totalement les clips audio réels de la composition.

### Corrections exactes
1. **Dans `VideoReviewLiveStage.svelte` :**
   - Importer et monter `<PreviewCanvasLayers>` et `<MotionStageAtmosphereOverlay>` (déjà utilisés par `StudioPreviewStage.svelte`) avec les mêmes helpers purs existants : `buildAudioPlaybackSpecs`, `computeClipEffectsStyle`, `computeOverlayLayerStyle`, `computeVisualLayerStyle`, `isVideoLayerMuted`, `syncPreviewVideoElements`, `buildStageCanvasBoxes`, `isActiveAtPlayhead`.
   - Synchroniser la boucle audio et vidéo dans `$effect(...)` lorsque `comp && videoReview.sourceMode === 'live'` :
     - Appeler `audioEngine.setMasterVolume(videoReview.muted ? 0 : videoReview.volume)` et `audioEngine.sync(specs, studio.playheadUs, studio.playing, studio.playbackRate)` (exactement comme `StudioPreviewStage.svelte`).
     - Appeler `syncPreviewVideoElements(...)` sur `videoRefs` pour lire les `<video>` synchronisés sur `studio.playheadUs` / `studio.playing` / `studio.playbackRate`.
     - Gérer la boucle `[A → B]` (`videoReview.activeLoopWindow`) et la boucle `all` : quand `studio.playing` et `videoReview.loopMode === 'comment' && videoReview.activeLoopWindow`, si `studio.playheadUs / 1_000_000 >= win.endSec`, appeler `studio.seek(Math.round(win.startSec * 1_000_000))`.
   - Clic simple sur la scène (quand `videoReview.annotationTool === 'none'`) → `videoReview.togglePlay()` ; double-clic → `videoReview.toggleStageFullscreen()`.
   - Garder `<VideoReviewAnnotationLayer onPointPicked={handlePointPicked} />` par-dessus le canevas rendu.
2. **Dans `VideoReviewAudioStage.svelte` :**
   - Appeler `audioEngine.sync(buildAudioPlaybackSpecs(comp, studio.activeComp?.tracks, ...), studio.playheadUs, studio.playing, studio.playbackRate)` dans un `$effect(...)` réactif sur `studio.playheadUs`, `studio.playing`, `studio.playbackRate`, `videoReview.volume`, `videoReview.muted` (avec `audioEngine.stopAll()` dans `onDestroy`).
   - Gérer également la boucle `[A → B]` (`videoReview.activeLoopWindow`) pendant la lecture audio.
   - Remplacer les 64 barres factices par un **rendu réel des pistes/clips audio de la composition** (chaque piste audio avec son nom, ses clips positionnés exactement de `start_us` à `start_us + duration_us` en pourcentage de `durationUs`, avec modulation d'onde à l'intérieur des clips actifs et zones de silence réellement vides entre les clips !).

---

## Correctif 3 (BLOQUANT — Transport, Playhead, Scrubber `[A → B]`, Plein Écran & Raccourcis déconnectés en mode Live)
**Fichiers :** `videoReviewStore.svelte.ts`, `videoReviewLive.ts`, `VideoReviewStage.svelte`, `VideoReviewScrubber.svelte`, `StudioVideoReviewView.svelte`

### Défauts constatés
1. En `sourceMode === 'live'`, `togglePlay()`, `setPlaying()`, `seekSeconds()`, `seekTimestamp()`, `seekFrame()`, `step()`, `goFirst()`, `goLast()`, `setPlaybackRate()`, `cyclePlaybackRate()`, `shuttleForward()`, `shuttleStop()`, `shuttleReverse()`, `useCurrentFrameImage()` ne pilotent pas `studio` !
2. `currentFrameLabel`, `durationSeconds`, `isPlaying` et `activeVersionId` dans `videoReviewStore.svelte.ts` restent figés sur `currentVersion` (`null` en live) → la barre de transport affiche `00:00.000 · image 1 / 00:00.000`.
3. `VideoReviewScrubber.svelte` : `onPointerMove` et `onKeyDown` appellent `videoReview.seekSeconds(...)` sans piloter `studio.seek(...)`, et **ne dessine aucune barre de plage `[A → B]`** (ni pour les commentaires enregistrés ayant `meta.endTimestampUs > timestamp_us`, ni pour la zone brouillon `[A → B]`).
4. `VideoReviewStage.svelte` affiche **deux boutons `Rendus (N)`** côte à côte dans `.vr-quick-select`, et en mode **Plein écran (`stageFullscreen`)**, cliquer `Commenter (C)` ouvre le compositeur **derrière** le plein écran (`z-index: 95`) sans aucun tiroir visible !
5. `StudioVideoReviewView.svelte` ne gère pas les raccourcis clavier `1..5` (outils d'annotation), `I` (début plage `[A`), `O` (fin plage `B]`) et `V` (dictée vocale).

### Corrections exactes
1. **Dans `videoReviewStore.svelte.ts` (en gardant le fichier `< 44 000` o, déporter tout helper pur dans `videoReviewLive.ts`) :**
   - Ajouter les getters unifiés :
     - `get hasActiveSource(): boolean` (`sourceMode === 'live' ? Boolean(studio.activeComp && hasAnyTimelineContent(studio.activeComp)) : this.currentVersion !== null`)
     - `get activeVersionId(): string` (`sourceMode === 'live' ? this.liveVersionId : this.versionId`)
     - `get effectivePlaying(): boolean` (`sourceMode === 'live' ? studio.playing : this.isPlaying`)
     - `get effectiveTimeSeconds(): number` (`sourceMode === 'live' ? studio.playheadUs / 1_000_000 : this.currentTimeSeconds`)
     - `get effectiveDurationSeconds(): number` (`sourceMode === 'live' ? Math.max(0, studio.durationUs / 1_000_000) : this.durationSeconds`)
     - `get effectiveFps(): number` (calculé depuis `studio.activeComp.fps_num / fps_den` en live, sinon `currentVersion.fps_num / fps_den`, défaut `30`).
     - Mettre à jour `currentFrameLabel` pour utiliser `effectiveTimeSeconds` et `effectiveFps` en mode live.
   - Faire en sorte que `togglePlay()`, `setPlaying()`, `seekSeconds()`, `seekTimestamp()`, `seekFrame()`, `step()`, `goFirst()`, `goLast()`, `setPlaybackRate()`, `cyclePlaybackRate()`, `shuttleForward()`, `shuttleStop()`, `shuttleReverse()` délèguent **systématiquement** à `studio` (`studio.togglePlay()`, `studio.seek(...)`, `studio.stepFrame(...)`, `studio.setPlaybackRate(...)`) quand `sourceMode === 'live'`.
   - Dans `useCurrentFrameImage()` : appeler `await this.requestLiveProof(studio.playheadUs)` quand `sourceMode === 'live'`.
   - Dans `requestLiveProof(...)` : appeler `this.draftDirty = false;` (ou sauvegarder le brouillon proprement sans bloquer `canSaveComment`) et ne pas empêcher `saveComment()` si `draftText.trim().length > 0 && draftAnchor !== null`.
   - Dans `activeLoopWindow` : si `selected?.meta?.endTimestampUs && selected.meta.endTimestampUs > selected.timestamp_us`, retourner `{ startSec: selected.timestamp_us / 1e6, endSec: selected.meta.endTimestampUs / 1e6 }` ; idem si `draftAnchor && draftEndTimestampUs && draftEndTimestampUs > draftAnchor.timestampUs`.
   - Dans `clearDraftAnnotation()` et `cancelComposer()` : réinitialiser **tous** les champs brouillon (`draftShapes = []`, `draftAnnotation = null`, `draftEndTimestampUs = null`, `draftIsGlobal = false`, `draftCategoryTag = null`, `draftTargetClip = null`, `draftTranscriptExcerpt = null`).
   - Ajouter un flag `fullscreenDrawerOpen = $state(false)` (activé automatiquement par `beginComment()` quand `stageFullscreen` est vrai).
2. **Dans `VideoReviewStage.svelte` :**
   - Supprimer le second bouton `.vr-render-count` en doublon (remplacer par un simple bouton icône `Bibliothèque` uniquement si utile, ou garder uniquement le tab `Rendus (N)` + un petit bouton `Bibliothèque` distinct).
   - Remplacer `videoReview.isPlaying`, `videoReview.durationSeconds`, `videoReview.currentTimeSeconds` par `videoReview.effectivePlaying`, `videoReview.effectiveDurationSeconds`, `videoReview.effectiveTimeSeconds`.
   - Afficher `versionMetaSummary` adapté en mode live (`Montage en direct · 1920×1080 · 30 i/s` ou `Audio seul · MM:SS`).
   - Quand `videoReview.stageFullscreen && videoReview.fullscreenDrawerOpen`, monter un tiroir flottant latéral `.vr-fullscreen-drawer` à droite contenant `<VideoReviewCommentsPanel />` avec bouton fermer `×`.
3. **Dans `VideoReviewScrubber.svelte` :**
   - Utiliser `videoReview.effectiveDurationSeconds`, `videoReview.effectiveTimeSeconds`, et `videoReview.seekSeconds(...)` (qui délègue maintenant proprement à `studio.seek` en mode live !).
   - Dessiner les **barres de plage `[A → B]`** :
     - Pour chaque commentaire visible ayant `comment.meta?.endTimestampUs && comment.meta.endTimestampUs > comment.timestamp_us`, rendre un `<button class="vr-scrubber-range" style="left:...%; width:...%; background:...">` cliquable.
     - Si `videoReview.draftAnchor && videoReview.draftEndTimestampUs && videoReview.draftEndTimestampUs > videoReview.draftAnchor.timestampUs`, rendre `.vr-scrubber-range.is-draft`.
4. **Dans `StudioVideoReviewView.svelte` :**
   - Ajouter dans `onKeydown` (hors champ texte) :
     - `'1'` → `pin`, `'2'` → `arrow`, `'3'` → `box`, `'4'` → `circle`, `'5'` → `freehand` (toggle sur `'none'` si déjà actif),
     - `'i' | 'I'` → poser début de plage (`beginComment()`),
     - `'o' | 'O'` → poser fin de plage `draftEndTimestampUs = curUs` (et `beginComment()` si pas ouvert),
     - `'v' | 'V'` → déclencher la dictée vocale (via une méthode partagée ou signal dans `videoReview`) quand `composing` est vrai.

---

## Correctif 4 (BLOQUANT — `VideoReviewCommentsPanel.svelte` cassé en mode Live, doublon en édition & mojibake)
**Fichier :** `resources/ui-v2/src/components/studio/video-review/VideoReviewCommentsPanel.svelte`

### Défauts constatés
1. Les 6 puces catégorie + `Note globale` + `Clip ciblé` + `Extrait` ont été collées par erreur dans `{#if editing && editing.commentId === comment.comment_id}` (édition d'un commentaire existant) !
2. Le bouton `＋ Ajouter un commentaire · C` est masqué en mode Live car conditionné sur `{:else if videoReview.currentVersion}` (qui vaut `null` quand 0 rendu exporté).
3. `sendToPlanAndSkills()` passe `versionId: videoReview.currentVersion?.version_id || undefined` (`undefined` en Live !).
4. Mojibake UTF-8 sur le bouton dictée (`ðŸŽ™ Dictée (V)`).
5. Les cartes `.vr-comment-card` n'affichent ni la plage `[A → B]`, ni `Global`, ni la puce `categoryTag`, ni `targetClipId`, ni le compteur de tracés (`N tracés`).

### Corrections exactes
1. **Supprimer immédiatement** le bloc erroné (`vr-cat-chips`, `vr-global-toggle`, `draftTargetClip`, `draftTranscriptExcerpt`) à l'intérieur de `{#if editing && editing.commentId === comment.comment_id}` (il ne doit exister QUE dans `.vr-composer`).
2. Remplacer `videoReview.currentVersion` par `videoReview.hasActiveSource` sur :
   - le texte d'état vide (`Aucun commentaire pour cette source.` vs `Ajoutez du contenu dans la timeline ou ouvrez un rendu pour rédiger des remarques.`),
   - le bouton `{:else if videoReview.hasActiveSource}` (`＋ Ajouter un commentaire · C`).
3. Dans `sendToPlanAndSkills()`, passer `versionId: videoReview.activeVersionId || undefined`.
4. Dans `.vr-composer`, remplacer `ðŸŽ™ Dictée (V)` par `<Icon name="mic" size={12} /><span>Dictée (V)</span>` (importer `Icon`), et afficher dans l'en-tête d'ancrage la plage `01:14.200 → 01:19.500` si `draftEndTimestampUs > draftAnchor.timestampUs`, ou `Note globale` si `draftIsGlobal`.
5. Dans `.vr-comment-card` :
   - Afficher `Global` si `comment.meta?.isGlobal`, sinon `{formatTimestamp(start)} → {formatTimestamp(end)}` si `endTimestampUs > timestamp_us`, sinon `{formatTimestamp(start)} · image {frame_index + 1}`.
   - Afficher une puce `.vr-badge` pour `comment.meta?.categoryTag` (libellé FR : `Visuel`, `Audio/Voix`, `Rythme/Cut`, `Texte`, `Motion`, `Fact-check`), une puce si `comment.meta?.targetClipId`, et `{shapesCount} tracé(s)` via `videoReview.annotationShapesForComment(comment).length`.

---

## Correctif 5 (HAUT — Styles CSS manquants dans `studio-video-review.css` & polish `VideoReviewAnnotationLayer.svelte`)
**Fichiers :** `resources/ui-v2/src/styles/studio-video-review.css`, `resources/ui-v2/src/components/studio/video-review/VideoReviewAnnotationLayer.svelte`

1. **`studio-video-review.css` (100 % `tokens.css`) :** ajouter les règles propres pour `.vr-source-tabs`, `.vr-source-tab`, `.vr-source-tab.active`, `.vr-source-pill`, `.vr-cat-chips`, `.vr-global-toggle`, `.vr-scrubber-range`, `.vr-scrubber-range.is-draft`, `.vr-fullscreen-drawer` (panneau flottant `position: fixed; top: 82px; right: 14px; bottom: 72px; width: min(360px, 90vw); z-index: 105;`).
2. **`VideoReviewAnnotationLayer.svelte` :**
   - Supprimer les déformations sur `pin` et les traits en utilisant `vector-effect="non-scaling-stroke"` sur les traits SVG et en rendant les épingles en HTML positionnées `left: {xPct}%; top: {yPct}%` (toujours parfaitement rondes quel que soit le ratio 16:9 / 9:16 !).
   - Arrêter la propagation du `click` juste après un tracé (`suppressNextClick`), et supporter `Escape` pour annuler un tracé en cours.

---

## Correctif 6 (MOYEN — Inférence de phase dans `review_batch.rs` & enregistrement `guard.rs` / `parity_contract_tests.rs`)
**Fichiers :** `src/active_planner/review_batch.rs`, `src/ui_bridge/parity_contract_tests.rs`

1. Dans `src/active_planner/review_batch.rs` : ajouter un helper `infer_phase_from_tag(tag: Option<&str>) -> &'static str` (`"audio" => "audio"`, `"text" | "fact_check" => "script"`, `"visual" => "visuals"`, `_ => "assembly"`), et l'utiliser comme défaut quand `item.phase` est omis (pour `timeline_fix`, `project_skill` et `niche_skill`). Vérifier dans le test `apply_review_batch_enriches_live_audio_range_tag_and_annotated_proof` qu'un item `timeline_fix` avec tag `audio` et sans `phase` insère/cible bien la phase `"audio"`.
2. Vérifier que `src/editing_studio/review_live.rs` est bien couvert par `parity_contract_tests` (et que `no_unprotected_commands` passe toujours à 7/7).

---

## Correctif 7 (BLOQUANT — Exécution réelle de la Passe de Vérification Unique & Rapport `LOT-VR12-REPORT.md`)

**Constat d'audit :** `dist/index.html` date encore de `06:00:12Z` (avant VR12), `maintenance-gate-report.md` date encore de `06:37:12`, et `LOT-VR12-REPORT.md` n'a pas été créé !

Après avoir appliqué les Correctifs 1 à 6 (en **Code-Only**, 0 commande intermédiaire), exécuter **une seule fois** la passe complète :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**
2. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests` → code `0`
3. Vérifier `git diff --name-only` (**0** des 11 fichiers protégés modifié), tailles exactes `Get-Item` (**0** UI v2 > `46 080` o, **0** Rust > `204 800` o), et **0** nouvelle couleur hex/`rgba()` codée en dur dans les `.svelte`.
4. Tests ciblés (`-- --test-threads=1`) :
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop review_live -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop review_batch -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1`
   - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands -- --test-threads=1`
5. **Porte Qualité complète :**
   ```powershell
   powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1
   ```
   *(Cela reconstruit `resources/ui-v2/dist/` + valide Clippy `-D warnings` + lance la suite complète. Si les 2 tests `worker::tests::media_command_*` sensibles à la charge 8 cœurs échouent, les relancer isolément en `-- --test-threads=1` et le consigner.)*
6. **Compilation binaire debug :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   ```
7. **Écrire obligatoirement `native/track-content-desktop/docs/video-review-evolution/LOT-VR12-REPORT.md`** avec les résultats réels et les tailles exactes `Get-Item`.
