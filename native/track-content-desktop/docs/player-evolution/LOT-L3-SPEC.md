# Spécification d'implémentation — Lot L3 : Évolution complète du Lecteur vidéo de revue

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Faire évoluer le lecteur de la Vue 10 « Lecteur vidéo » (`VideoReviewStage.svelte` + `StudioVideoReviewView.svelte` + `videoReviewStore.svelte.ts`) au même niveau pro et fluide que le lecteur central de montage : scrubber interactif avec marqueurs de commentaires colorés, ratio dynamique réel, plein écran, vitesse & navette `J/K/L/M`, boucle globale ou autour d'un commentaire, comparaison Avant/Après (`Rideau` / `Côte à côte`) entre deux versions, annotations visuelles sur image (épingle ou cadre), et harmonisation visuelle `Icon.svelte` + îlots UI v2 (thèmes sombre & clair).
> **Périmètre :** 100 % frontend UI v2 (`native/track-content-desktop/resources/ui-v2/src/` + rebuild `dist/index.html`). Aucun fichier Rust à modifier dans ce lot (tous les contrats RPC `studio.video_review.*` et chemins `storage_path` existent déjà).

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/videoReviewHelpers.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewScrubber.svelte`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewAnnotationLayer.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewCompareViewport.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio-video-review.css`

### Fichiers existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/components/Icon.svelte` *(2 nouvelles icônes)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/videoReviewTypes.ts`
3. `native/track-content-desktop/resources/ui-v2/src/lib/videoReviewStore.svelte.ts`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewStage.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/StudioVideoReviewView.svelte`
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/video-review/VideoReviewCommentsPanel.svelte`
7. `native/track-content-desktop/resources/ui-v2/src/styles/studio.css` *(import `studio-video-review.css`)*

### Contraintes strictes
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko** (`videoReviewStore.svelte.ts` ≤ 38 Ko, `VideoReviewStage.svelte` ≤ 18 Ko).
* **Parité 1:1 `egui` préservée :** conserver intégralement les sélecteurs Rendu / Version, le bouton `Rendus (N)` ouvrant le tiroir Bibliothèque, les filtres de commentaires, la création de commentaire avec preuve FFmpeg (`C`), les brouillons auto-sauvegardés, l'édition, l'historique, la revue de correction, la demande groupée, `Partager cet instant`, `Cadre`/`100 %`, la saisie timecode + `Aller` et les modales existantes.
* **Aucune icône Unicode brute** (`▶`, `Ⅱ`, `|◀`, `▶|`, `‹`, `›`) dans `VideoReviewStage.svelte` : tout passe par `Icon.svelte`.

### Fichier de retour obligatoire à créer à la fin
* `native/track-content-desktop/docs/player-evolution/LOT-L3-REPORT.md`

---

## 1. Icônes vectorielles (`src/components/Icon.svelte`)

Ajouter dans `PATHS` de `Icon.svelte` les 2 entrées suivantes (ne modifier aucune icône existante) :

```ts
splitWipe: '<line x1="12" y1="3" x2="12" y2="21"/><polyline points="8 8 4 12 8 16"/><polyline points="16 8 20 12 16 16"/>',
annotationBox: '<rect x="4" y="5" width="16" height="14" rx="2" stroke-dasharray="3 2"/>',
```

*(Note : `play`, `pause`, `skipStart`, `skipEnd`, `stepBack`, `stepForward`, `volume`, `volumeOff`, `repeat`, `fullscreen`, `exitFullscreen`, `layout`, `pin`, `share`, `trash`, `close`, `chevronDown`, `camera` existent déjà.)*

---

## 2. Types (`src/lib/videoReviewTypes.ts`)

Ajouter les types exportés suivants à la fin de `videoReviewTypes.ts` (sans modifier aucun type existant) :

```ts
/** Mode d'affichage du lecteur de revue. */
export type ReviewCompareMode = 'single' | 'wipe' | 'side_by_side';

/** Mode de boucle du lecteur de revue. */
export type ReviewLoopMode = 'off' | 'all' | 'comment';

/** Outil d'annotation visuelle actif sur le lecteur. */
export type ReviewAnnotationTool = 'none' | 'pin' | 'box';

/** Annotation visuelle ancrée en pourcentage (0..100) du cadre vidéo. */
export type ReviewFrameAnnotation =
  | {
      kind: 'pin';
      xPct: number;
      yPct: number;
      color: string;
    }
  | {
      kind: 'box';
      xPct: number;
      yPct: number;
      wPct: number;
      hPct: number;
      color: string;
    };
```

---

## 3. Helpers purs (`src/components/studio/video-review/videoReviewHelpers.ts`)

Créer ce module avec les exports exacts suivants :

1. **`export const REVIEW_SPEED_PRESETS = [0.25, 0.5, 1, 1.5, 2] as const;`**
2. **`export const REVIEW_ANNOTATION_COLORS = ['#22b8cf', '#f0ca5c', '#ff6b6b', '#66d98a'] as const;`**
3. **`export function formatAspectRatioLabel(width: number, height: number): string`**
   * Si `width <= 0 || height <= 0`, retourne `'—'`.
   * Calcule le PGCD entier (`gcd`) de `width` et `height`.
   * Si `Math.abs(width / height - 16 / 9) < 0.02` → `'16:9'`.
   * Si `Math.abs(width / height - 9 / 16) < 0.02` → `'9:16'`.
   * Si `Math.abs(width / height - 1) < 0.02` → `'1:1'`.
   * Si `Math.abs(width / height - 4 / 5) < 0.02` → `'4:5'`.
   * Si `Math.abs(width / height - 4 / 3) < 0.02` → `'4:3'`.
   * Sinon si `width / g <= 32 && height / g <= 32` → `${width / g}:${height / g}` ; sinon `${width}×${height}`.
4. **`export function formatVersionMetaSummary(version: RenderVersion | null): string`**
   * Si `!version`, retourne `'Aperçu du rendu sélectionné'`.
   * Calcule `ratio = formatAspectRatioLabel(version.width, version.height)` et `fps = version.fps_den > 0 ? Math.round((version.fps_num / version.fps_den) * 100) / 100 : 30`.
   * Retourne `${ratio} · ${version.width}×${version.height} · ${fps} i/s`.
5. **`export function commentMarkerColor(status: CommentStatus): string`**
   * `'needs_correction'` → `'var(--warning)'`
   * `'sent'` | `'in_progress'` → `'#60a5fa'`
   * `'to_verify'` → `'var(--accent)'`
   * `'resolved'` → `'var(--success)'`
   * `'blocked'` → `'var(--error)'`
   * `'withdrawn'` → `'var(--text-muted)'`
6. **`export function computeCommentLoopWindow(anchorSeconds: number, durationSeconds: number, halfSpanSeconds = 1.5): { startSec: number; endSec: number }`**
   * `const safeDur = Math.max(0.2, durationSeconds);`
   * `const center = Math.max(0, Math.min(safeDur, anchorSeconds));`
   * `const startSec = Math.max(0, center - halfSpanSeconds);`
   * `const endSec = Math.min(safeDur, Math.max(startSec + 0.4, center + halfSpanSeconds));`
   * Retourne `{ startSec, endSec }`.
7. **Persistance `localStorage` des annotations visuelles (`'tc_ui_v2_vr_annotations_v1'`) :**
   * `export function readStoredAnnotations(): Record<string, ReviewFrameAnnotation>` (parse JSON sécurisé, retourne `{}` en cas d'erreur).
   * `export function writeStoredAnnotations(map: Record<string, ReviewFrameAnnotation>): void`.
8. **`export function pickDefaultCompareVersionId(versions: RenderVersion[], activeVersion: RenderVersion | null): string`**
   * Si `!activeVersion || versions.length < 2`, retourne `''`.
   * Si `activeVersion.previous_version_id` existe dans `versions` et `!== activeVersion.version_id`, le retourne.
   * Sinon retourne le premier élément de `versions` dont `version_id !== activeVersion.version_id`.

---

## 4. Store `src/lib/videoReviewStore.svelte.ts`

Étendre `VideoReviewStore` sans casser aucune propriété ni méthode existante :

### 4.1 Nouveaux états réactifs
```ts
playbackRate = $state<number>(1);
loopMode = $state<ReviewLoopMode>('off');
compareMode = $state<ReviewCompareMode>('single');
compareVersionId = $state<string>('');
wipePercent = $state<number>(50);
stageFullscreen = $state<boolean>(false);

annotationTool = $state<ReviewAnnotationTool>('none');
annotationColor = $state<string>('#22b8cf');
draftAnnotation = $state<ReviewFrameAnnotation | null>(null);
annotationsByComment = $state<Record<string, ReviewFrameAnnotation>>(readStoredAnnotations());
```
Plus un champ privé pour la navette arrière (`J`) :
```ts
private reverseRaf: number | null = null;
private reverseRate = 1;
```

### 4.2 Nouveaux getters dérivés
* `get durationSeconds(): number` → `(this.currentVersion?.duration_us ?? 0) / 1_000_000`.
* `get canCompare(): boolean` → `this.versions.length >= 2`.
* `get compareVersion(): RenderVersion | null` → trouve `this.compareVersionId` dans `this.versions` (en excluant `this.versionId`), sinon fallback via `pickDefaultCompareVersionId(this.versions, this.currentVersion)`.
* `get activeLoopWindow(): { startSec: number; endSec: number } | null` :
  * Si `this.loopMode !== 'comment'`, retourne `null`.
  * Prend comme ancre le `timestamp_us / 1_000_000` du commentaire sélectionné (`this.selectedCommentId`), sinon `this.draftAnchor?.timestampUs / 1_000_000`, sinon `this.currentTimeSeconds`.
  * Retourne `computeCommentLoopWindow(anchorSec, this.durationSeconds, 1.5)`.
* `annotationForComment(commentId: string): ReviewFrameAnnotation | null` → `this.annotationsByComment[commentId] ?? null`.
* `get visibleFrameAnnotations(): Array<{ commentId: string; frameIndex: number; label: string; status: CommentStatus; annotation: ReviewFrameAnnotation }>` :
  * Retourne les annotations des `visibleComments` qui sont soit `comment.comment_id === this.selectedCommentId` (et dans ±15 images ou sur la même image), soit sur la frame courante (`Math.abs(comment.frame_index - this.currentFrameIndex) <= 1`).

### 4.3 Nouvelles méthodes de transport, comparaison & annotations
* `setPlaybackRate(rate: number): void` — clamp `0.25..2`, met à jour `this.playbackRate`.
* `cyclePlaybackRate(): void` — cycle `1 → 1.5 → 2 → 0.25 → 0.5 → 1`.
* `cycleLoopMode(): void` — cycle `'off' → 'all' → 'comment' → 'off'`.
* `setCompareMode(mode: ReviewCompareMode): void` — si `mode !== 'single' && !this.canCompare`, reste `'single'` ; sinon applique `mode` et assure `this.compareVersionId` initialisé via `pickDefaultCompareVersionId`.
* `setCompareVersion(versionId: string): void` — met à jour `this.compareVersionId`.
* `setWipePercent(pct: number): void` — clamp `5..95`.
* `setStageFullscreen(value: boolean): void` — met à jour `this.stageFullscreen`.
* `toggleStageFullscreen(): void` — inverse `this.stageFullscreen`.
* `openCorrectionCompare(): void` — si `this.correctionReview` est actif, sélectionne `this.compareVersionId = this.correctionReview.sourceVersionId` et `this.setCompareMode('wipe')`.
* **Navette `J / K / L` :**
  * `stopReverse(): void` — annule `this.reverseRaf`, remet `this.reverseRate = 1`.
  * `shuttleForward(): void` (`L`) — `this.stopReverse()` ; si `!this.isPlaying`, met `this.playbackRate = 1` et `this.setPlaying(true)` ; sinon monte `1 → 1.5 → 2`.
  * `shuttleStop(): void` (`K`) — `this.stopReverse()`, `this.setPlaying(false)`, `this.playbackRate = 1`.
  * `shuttleReverse(): void` (`J`) — si `this.isPlaying`, `this.setPlaying(false)` ; si `this.reverseRaf !== null`, passe `this.reverseRate = 2` et return ; sinon démarre une boucle `requestAnimationFrame` décrémentant `currentTimeSeconds` (et incrémentant `seekToken`) jusqu'à `0`.
  * Appeler `this.stopReverse()` dans `setPlaying(true)`, `seekFrame`, `seekSeconds`, `seekTimestamp`, `resetPlayhead`, et dans le cleanup de `init()`.
* **Annotations visuelles :**
  * `setAnnotationTool(tool: ReviewAnnotationTool): void` — si `tool !== 'none'` et `!this.composing` et `this.currentVersion`, bascule `this.annotationTool = tool` (et si l'utilisateur trace une annotation, ouvre automatiquement le compositeur via `this.beginComment()` si `!this.composing` !).
  * `setDraftAnnotation(annotation: ReviewFrameAnnotation | null): void` — met `this.draftAnnotation = annotation` ; si `annotation !== null && !this.composing && this.currentVersion && this.timestampsUs.length > 0`, appelle `this.beginComment()`.
  * `clearDraftAnnotation(): void` — `this.draftAnnotation = null; this.annotationTool = 'none';`.
* **Liaison annotation à la sauvegarde (`saveComment`) :**
  * Dans `saveComment()`, lire `const result = await bridge.call<{ comment?: ReviewComment; comments: ReviewComment[] }>('studio.video_review.save_comment', ...)`.
  * Si `this.draftAnnotation && result.comment?.comment_id` :
    * Enregistrer `this.annotationsByComment = { ...this.annotationsByComment, [result.comment.comment_id]: this.draftAnnotation };`
    * Appeler `writeStoredAnnotations(this.annotationsByComment)`.
  * Réinitialiser `this.draftAnnotation = null; this.annotationTool = 'none';` dans `saveComment()` et `cancelComposer()`.
* **Dans `applyState(state)` :**
  * Si `this.versions.length < 2`, forcer `this.compareMode = 'single'` et `this.compareVersionId = ''`.
  * Sinon si `!this.compareVersionId || this.compareVersionId === this.versionId || !this.versions.some((v) => v.version_id === this.compareVersionId)`, initialiser `this.compareVersionId = pickDefaultCompareVersionId(this.versions, this.currentVersion)`.

---

## 5. Composant `VideoReviewScrubber.svelte`

Affiché dans `VideoReviewStage.svelte` juste entre le viewport vidéo et la barre de contrôles.

* **Piste interactive (`.vr-scrubber`, hauteur 28 px, piste 5 px arrondie) :**
  * `onpointerdown` + `setPointerCapture` + `onpointermove` + `onpointerup` + `onpointercancel` → appelle `videoReview.seekSeconds(ratio * durationSec)`.
  * Si `videoReview.activeLoopWindow` est défini, afficher une bande de surbrillance `.vr-scrubber-loop` de `startSec / durationSec * 100%` à `endSec / durationSec * 100%`.
  * Barre de progression remplie `.vr-scrubber-fill` + curseur rond `.vr-scrubber-thumb`.
  * Infobulle au survol (`.vr-scrubber-tip mono`) affichant `{formatTimestamp(hoverSec)} · img {videoReview.frameForTime(hoverSec) + 1}`.
* **Marqueurs de commentaires cliquables :**
  * Pour chaque `comment` de `videoReview.visibleComments` :
    * Position `left: (comment.timestamp_us / 1_000_000 / Math.max(0.001, durationSec)) * 100%`.
    * Bouton `<button type="button" class="vr-scrubber-marker">` coloré par `commentMarkerColor(comment.status)`, agrandi si `videoReview.selectedCommentId === comment.comment_id`.
    * `onpointerdown={(e) => e.stopPropagation()}`, `onclick={(e) => { e.stopPropagation(); videoReview.selectCommentAtPlayhead(comment); }}`.
    * Au survol (`onmouseenter` / `onmouseleave`), afficher une petite carte flottante `.vr-marker-popover` au-dessus du marqueur : timecode mono, pastille de statut, et extrait du commentaire (max 84 caractères) + badge `Annotation` si `videoReview.annotationForComment(comment.comment_id)`.

---

## 6. Composant `VideoReviewAnnotationLayer.svelte`

Rendu en superposition à l'intérieur du conteneur vidéo principal (`.vr-media-box`) :

* **Mode dessin actif (`videoReview.annotationTool !== 'none'` et `videoReview.compareMode === 'single'`) :**
  * La couche capte les événements (`class:is-drawing={drawingActive}`, `cursor: crosshair`).
  * `onclick={(e) => e.stopPropagation()}` pour ne JAMAIS déclencher Play/Pause quand on pose une annotation !
  * **Outil `'pin'` :** sur `onpointerdown` (bouton gauche), calcule `(xPct, yPct)` relatifs au `getBoundingClientRect()` du média, appelle `videoReview.setDraftAnnotation({ kind: 'pin', xPct, yPct, color: videoReview.annotationColor })` et remet `videoReview.setAnnotationTool('none')`.
  * **Outil `'box'` :** sur `onpointerdown` + `setPointerCapture` + `onpointermove` + `onpointerup`, dessine un rectangle live `(xPct, yPct, wPct, hPct)` (min 2 % × 2 %), puis appelle `videoReview.setDraftAnnotation(...)` au relâchement et remet `videoReview.setAnnotationTool('none')`.
* **Rendu des annotations visibles (`pointer-events: none` sur les badges, sauf clic sur épingle enregistrée qui sélectionne le commentaire) :**
  * Affiche `videoReview.draftAnnotation` (en pointillé animé / badge `Brouillon`) s'il existe.
  * Affiche chaque entrée de `videoReview.visibleFrameAnnotations` :
    * Si `kind === 'pin'` : pastille ronde numérotée / icône épingle avec anneau lumineux à `(xPct%, yPct%)`.
    * Si `kind === 'box'` : rectangle arrondi à `(xPct%, yPct%, wPct%, hPct%)` avec bordure `2px solid ${color}` et fond `color-mix(in srgb, ${color} 14%, transparent)`.

---

## 7. Composant `VideoReviewCompareViewport.svelte`

Remplace le bloc `.vr-viewport` de `VideoReviewStage.svelte` pour gérer proprement les 3 modes (`single`, `wipe`, `side_by_side`) :

* **Synchronisation vidéo principale (`videoEl`) :**
  * Conserve exactement la synchronisation `seekToken`, `isPlaying`, `volume`, `muted`, `onLoadedMetadata`, `onTimeUpdate`, `onSeeked`, `onPlay`, `onPause`, `onError`.
  * Applique `videoEl.playbackRate = videoReview.playbackRate` dans un `$effect` dédié.
  * Gère la boucle dans `onTimeUpdate` et `onEnded` :
    * Si `videoReview.loopMode === 'comment'` et `videoReview.activeLoopWindow` : si `videoEl.currentTime >= win.endSec`, recale `videoEl.currentTime = win.startSec`.
    * Si `videoReview.loopMode === 'all'` et `onEnded` : recale `videoEl.currentTime = 0` et relance `videoEl.play()`.
* **Synchronisation vidéo comparée (`compareVideoEl`, modes `wipe` et `side_by_side`) :**
  * Toujours `muted`, même `playbackRate`.
  * Recalée sur `videoReview.currentTimeSeconds` si dérive `> 0.10s && !compareVideoEl.seeking && compareVideoEl.readyState >= 1`, et suit `isPlaying` (`play()` / `pause()`).
* **Mode `wipe` (Rideau Avant / Après) :**
  * Superpose `compareVideoEl` (`Avant · v{A}`, clip-path `inset(0 ${100 - videoReview.wipePercent}% 0 0)`) et `videoEl` (`Après · v{B}`, clip-path `inset(0 0 0 ${videoReview.wipePercent}%)`).
  * Affiche la ligne verticale et la poignée centrale `.vr-wipe-handle` (`left: ${videoReview.wipePercent}%`, `<Icon name="splitWipe" size={13} />`), glissable via `onpointerdown` + `setPointerCapture` (`e.stopPropagation()`, `onclick={(e) => e.stopPropagation()}`).
  * Badges discrets en haut à gauche (`Avant · v{A}`) et en haut à droite (`Après · v{B}`).
* **Mode `side_by_side` (Côte à côte) :**
  * Grille 2 colonnes égales : Gauche = `Avant · v{A}` (muet), Droite = `Après · v{B}` (son actif), avec badges version en haut.
* **Interactions viewport :**
  * Clic simple sur la vidéo → `videoReview.togglePlay()` (ignoré si `annotationTool !== 'none'` ou si on vient de glisser le rideau Wipe).
  * Double-clic sur la vidéo → `videoReview.toggleStageFullscreen()` (ignoré si `annotationTool !== 'none'`).
* **Superposition `<VideoReviewAnnotationLayer />` :**
  * Monté par-dessus le média en mode `'single'`.

---

## 8. `VideoReviewStage.svelte`, `StudioVideoReviewView.svelte` & `VideoReviewCommentsPanel.svelte`

### 8.1 `VideoReviewStage.svelte`
* **En-tête `.vr-stage-head` :**
  * Titre `Aperçu` + sous-titre dynamique `{formatVersionMetaSummary(videoReview.currentVersion)}` (remplace le `16:9` codé en dur !) ou indicateur `Indexation des images…`.
  * Sélecteurs `Rendu actif`, `Version active`, et bouton `Rendus ({videoReview.renders.length})` conservés à l'identique.
  * Si `videoReview.canCompare` : segment compact `Simple` / `Rideau` (`splitWipe`) / `Côte à côte` (`layout`) + `<select aria-label="Version comparée">` visible dès que `compareMode !== 'single'`.
* **Barre d'annotations rapide (intégrée proprement dans `.vr-controls`) :**
  * Boutons compacts avec icônes `Icon.svelte` :
    * `Épingle` (`<Icon name="pin" size={12} />`, `class:active={videoReview.annotationTool === 'pin'}`)
    * `Cadre` (`<Icon name="annotationBox" size={12} />`, `class:active={videoReview.annotationTool === 'box'}`)
    * 4 pastilles couleur cliquables (`REVIEW_ANNOTATION_COLORS`) visibles quand `annotationTool !== 'none' || draftAnnotation !== null`
    * Bouton `Effacer` (`trash`) si `draftAnnotation !== null`.
* **Barre de transport harmonisée avec `Icon.svelte` :**
  * **Ligne 1 :** `Début` (`skipStart`), `Image précédente` (`stepBack`), `Lecture / Pause` (`play`/`pause`, `class:active={videoReview.isPlaying}`), `Image suivante` (`stepForward`), `Fin` (`skipEnd`), `−1 s`, `+1 s`, séparateur, **Boucle** (`repeat` + micro-badge `Com` si `loopMode === 'comment'`), **Vitesse** (`{videoReview.playbackRate}×`), timecode `{videoReview.currentFrameLabel}` + `/ {formatTimestamp(videoReview.durationSeconds)}`.
  * **Ligne 2 :** Volume (`volume` / `volumeOff` + slider), `Cadre` / `100 %`, outils d'annotation (`Épingle` / `Cadre`), saisie timecode (`00:12.433`) + `Aller`, `Partager cet instant` (`share`), `Annuler le commentaire` (si `composing`), et bouton **Plein écran** (`fullscreen` / `exitFullscreen`, `title="Plein écran (F)"`).
* **Plein écran robuste :**
  * Appliquer `class:is-fullscreen={videoReview.stageFullscreen}` sur `<section class="vr-stage-panel">` (overlay fixe couvrant la zone sous la barre de titre, `z-index: 95`, avec un bouton fermer / quitter le plein écran et sortie via `Escape` ou `F`).

### 8.2 `StudioVideoReviewView.svelte`
* Étendre `onKeydown` (en conservant 100 % des raccourcis existants `Space`, `Home`, `End`, `ArrowLeft`/`Right`, `C`) :
  * `Escape` → si `videoReview.stageFullscreen`, quitte le plein écran ; sinon si `videoReview.annotationTool !== 'none'`, annule l'outil (`setAnnotationTool('none')`).
  * `f` / `F` → `videoReview.toggleStageFullscreen()`.
  * `m` / `M` → `videoReview.toggleMuted()`.
  * `j` / `J` → `videoReview.shuttleReverse()`.
  * `k` / `K` → `videoReview.shuttleStop()`.
  * `l` / `L` → `videoReview.shuttleForward()`.
* Harmoniser le splitter `.vr-splitter` (supprimer `border-left: 1px solid var(--border)` au profit de la gouttière propre UI v2).

### 8.3 `VideoReviewCommentsPanel.svelte`
* Dans chaque `.vr-comment-card` : si `videoReview.annotationForComment(comment.comment_id)` existe, afficher un discret badge `Épingle` ou `Zone` à côté du lien timecode.
* Dans `.vr-composer` : si `videoReview.draftAnnotation` existe, afficher une ligne discrète `Annotation visuelle prête (Épingle / Cadre)` + bouton `Retirer`.
* Dans `.vr-correction-card` : si `videoReview.canCompare`, ajouter un bouton `Comparer Avant / Après` qui appelle `videoReview.openCorrectionCompare()`.
* Remplacer `border: 1px solid var(--border)` sur `.vr-review-panel` par `box-shadow: var(--shadow-island); border-radius: var(--radius-panel); border: none;` (harmonisation îlot UI v2).

---

## 9. Styles (`src/styles/studio-video-review.css` & `src/styles/studio.css`)

* Ajouter `@import './studio-video-review.css';` dans `src/styles/studio.css`.
* Définir dans `studio-video-review.css` tous les styles des nouveaux composants (`.vr-stage-panel`, `.vr-stage-panel.is-fullscreen`, `.vr-scrubber`, `.vr-scrubber-track`, `.vr-scrubber-loop`, `.vr-scrubber-fill`, `.vr-scrubber-thumb`, `.vr-scrubber-marker`, `.vr-scrubber-tip`, `.vr-marker-popover`, `.vr-compare-grid`, `.vr-wipe-wrap`, `.vr-wipe-line`, `.vr-wipe-handle`, `.vr-compare-badge`, `.vr-anno-layer`, `.vr-anno-pin`, `.vr-anno-box`, `.vr-color-dot`, `.vr-controls`, `.vr-icon-btn`, `.vr-pill-btn`, `.vr-seg-group`) en utilisant exclusivement les jetons `tokens.css` (compatible `[data-theme="dark"]` ET `[data-theme="light"]`, zéro bordure `1px` structurelle sur les îlots).

---

## 10. Critères d'acceptation & Commandes de vérification obligatoires

Exécuter dans cet ordre exact :
```powershell
pnpm --dir native/track-content-desktop/resources/ui-v2 check
pnpm --dir native/track-content-desktop/resources/ui-v2 build
```

Critères bloquants :
- [ ] `pnpm check` retourne **0 erreur** (et 0 nouveau warning Svelte a11y dans les fichiers créés/modifiés).
- [ ] `pnpm build` réussit et met à jour `native/track-content-desktop/resources/ui-v2/dist/index.html`.
- [ ] Aucun fichier UI v2 créé/modifié ne dépasse **45 Ko**.
- [ ] Aucun glyphe Unicode brut (`▶`, `Ⅱ`, `|◀`, `▶|`, `‹`, `›`) ne subsiste dans `VideoReviewStage.svelte`.
- [ ] Le sous-titre affiche le vrai ratio/résolution/cadence (plus de `16:9` codé en dur).
- [ ] Toutes les fonctions existantes de la Vue 10 (`studio.video_review.*`, preuves FFmpeg, brouillons, lots, historique, corrections, import/export, partage d'instant) restent 100 % intactes.

---

## 11. Rapport de retour automatique à écrire (`LOT-L3-REPORT.md`)

À la toute fin, créer `native/track-content-desktop/docs/player-evolution/LOT-L3-REPORT.md` avec ce format exact :

```markdown
# Rapport d'implémentation — Lot L3

- **Statut global :** SUCCES | PARTIEL | ECHEC
- **Date :** YYYY-MM-DD HH:MM

## Fichiers créés
- `chemin` (taille en octets)

## Fichiers modifiés
- `chemin` (taille en octets)

## Checklist des exigences
- [x] 1. Icon.svelte (2 nouvelles icônes L3 : splitWipe, annotationBox)
- [x] 2. videoReviewTypes.ts + videoReviewHelpers.ts (ratio dynamique, couleurs statuts, loop window, persistance annotations)
- [x] 3. videoReviewStore.svelte.ts (vitesse, boucle off/all/comment, comparaison single/wipe/side_by_side, plein écran, navette J/K/L, annotations liées à saveComment)
- [x] 4. VideoReviewScrubber.svelte (scrub fluide, bande boucle commentaire, marqueurs colorés par statut avec aperçu au survol)
- [x] 5. VideoReviewAnnotationLayer.svelte (outil Épingle & Cadre sur image, rendu brouillon + commentaires visibles)
- [x] 6. VideoReviewCompareViewport.svelte (Simple, Rideau Wipe glissable, Côte à côte synchronisé, clic Play/Pause, double-clic Plein écran)
- [x] 7. VideoReviewStage.svelte + StudioVideoReviewView.svelte + VideoReviewCommentsPanel.svelte (icônes Icon.svelte, ratio réel, raccourcis J/K/L/M/F/Escape, badges annotations, bouton Comparer correction)
- [x] 8. studio-video-review.css + studio.css (îlots UI v2, thèmes dark/light)

## Vérifications exécutées
### `pnpm check`
(copier le résumé exact / code retour)

### `pnpm build`
(copier le résumé exact / code retour)

## Notes / Écarts éventuels pour l'Architecte
- (lister tout compromis, doute ou comportement particulier)
```
