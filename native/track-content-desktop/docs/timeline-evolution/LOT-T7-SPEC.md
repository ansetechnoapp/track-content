# Spécification d'implémentation — Lot T7 : Correctifs Post-Audit T6 & Uniformisation Géométrique Complète des Timelines

> **Destinataire :** Agent d'implémentation local.
> **Objectif :**
> 1. Appliquer les **6 correctifs chirurgicaux** issus de `LOT-T6-AUDIT.md` (zéro dette sur la barre d'outils 100 % icônes + infobulles).
> 2. Éliminer définitivement tout inconfort de non-uniformité entre les vues **Montage / Comparaison / Frame / Rythme**, **Texte**, **Audio** et **Visuels** en imposant le châssis géométrique et visuel unique de référence (`src/app/editing_studio_timeline_chassis.rs`, Option A) :
>    - Même îlot arrondi `.studio-timeline` (`border-radius: var(--radius-panel)`, `box-shadow: var(--shadow-island)`).
>    - Même largeur d'en-tête gauche `--tl-head-w` (`220 px` si largeur ≥ `1180 px`, sinon `172 px`) → l'axe **`t = 0` ne saute plus jamais** quand on change d'onglet.
>    - Même règle temporelle **`UnifiedTimelineRuler.svelte`** (`26 px`, `MM:SS.mmm`, 4 sous-graduations, marqueurs nommés `⚑`, badge survol, scrub fluide au glisser, poignée pentagonale `12×14 px`) **toujours épinglée hors du scroll vertical**.
>    - Même tête de lecture **`var(--accent)`** de **`2 px`** (`z-index: 12`, sous les en-têtes collants `z-index: 15`, donc jamais dessinée par-dessus les noms de pistes).
>    - En-têtes de pistes unifiés (fond `var(--bg-sidebar)`, scroll vertical 100 % synchronisé dans Audio, icônes `[verrou][œil][son]` alignées à **droite** du nom partout, infobulles `use:tooltip`).
>    - Même rendu riche des clips du montage réel (bandeau supérieur `.tl-clip-head` + `.tl-clip-body` + vignettes image dans Visuels + grille verticale `.tl-gridline`) et suppression du plafond bogué `8000 px` dans Texte.
> **Périmètre :** UI v2 uniquement (`native/track-content-desktop/resources/ui-v2/src/` + rebuild `dist/index.html`). Aucun fichier Rust n'est modifié dans ce lot.

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveau fichier à créer
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/UnifiedTimelineRuler.svelte`

### Fichiers existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/tooltip.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineHelpers.ts`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/UnifiedTimelineToolbar.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineToolbar.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte`
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte`
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte`
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte`
10. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte`
11. `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css`

### Fichier de retour obligatoire à créer à la fin
* `native/track-content-desktop/docs/timeline-evolution/LOT-T7-REPORT.md`

### Contraintes strictes
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko (`46 080` octets)**.
* Ne pas modifier `StudioTimelineStrip.svelte` ni `studio.svelte.ts`.

---

## 1. Correctifs chirurgicaux Post-Audit T6 (`LOT-T6-AUDIT.md`)

### 1.1 `src/lib/tooltip.ts`
1. Dans `positionTooltip(el, host)`, réinitialiser la position avant la mesure de taille afin d'empêcher tout retour à la ligne parasite lorsque l'infobulle précédente était près du bord droit :
   ```ts
   el.style.left = '0px';
   el.style.top = '0px';
   const rect = host.getBoundingClientRect();
   const tipRect = el.getBoundingClientRect();
   ```
2. Dans `onPointerEnter()`, ne pas capturer une référence figée `const data = current;` avant le `setTimeout` ; relire `current` au déclenchement :
   ```ts
   showTimer = setTimeout(() => {
     showTimer = null;
     if (current) showForHost(node, current);
   }, 160);
   ```

### 1.2 `UnifiedTimelineToolbar.svelte` & `TimelineToolbar.svelte`
1. Dans `UnifiedTimelineToolbar.svelte` :
   * Dans `defaultMicToggle()`, afficher le toast de confirmation en cas de succès :
     ```ts
     async function defaultMicToggle(): Promise<void> {
       try {
         await bridge.call('studio.voiceover.toggle_mic', {});
         app.notify('info', 'Micro voix off activé / basculé.');
       } catch (e) {
         app.notify('error', String(e));
       }
     }
     ```
   * En complément du passage conditionnel côté appelants, ajouter les gardes CSS dans `studio-timeline.css` pour qu'aucun séparateur orphelin ne puisse jamais s'afficher :
     ```css
     .tl-tool-island:empty,
     .tl-tool-sep:has(+ .tl-tool-island:empty) {
       display: none;
     }
     ```
2. Dans `TimelineToolbar.svelte` :
   * Définir `{#snippet rhythmIsland()}` au niveau supérieur et passer `contextualIsland={rhythmView ? rhythmIsland : undefined}` à `<UnifiedTimelineToolbar>` (zéro DOM vide en Montage/Comparaison/Frame).
   * Dans ce bouton `rhythmIsland`, rétablir `disabled={!comp}` et appeler `studio.toggleShareSelection()` (au lieu d'inverser manuellement le booléen).

---

## 2. Helper & Composant Règle Unique (`timelineHelpers.ts` + `UnifiedTimelineRuler.svelte`)

### 2.1 `src/components/studio/timeline/timelineHelpers.ts`
Ajouter et exporter la fonction canonique de largeur d'en-tête gauche (parité exacte `editing_studio_timeline_chassis.rs::unified_header_width` et `StudioTimelineStrip.svelte`) :
```ts
/** Largeur d'en-tête gauche unifiée (parité editing_studio_timeline_chassis.rs). */
export function computeTimelineHeadWidth(containerWidth: number): number {
  return containerWidth >= 1180 ? 220 : 172;
}
```

### 2.2 Nouveau composant `src/components/studio/timeline/UnifiedTimelineRuler.svelte` (< 6 Ko)
Créer un composant réutilisable qui reproduit **au pixel près** le rendu CSS de `TimelineRuler.svelte` (en utilisant exclusivement les classes globales `.tl-ruler-row`, `.tl-ruler-corner`, `.tl-ruler-viewport`, `.tl-ruler`, `.tl-tick`, `.tl-tick.major`, `.tl-marker`, `.tl-marker.revision`, `.tl-ruler-badge`, `.tl-playhead-cap` de `studio-timeline.css`).

**Props exactes :**
```ts
import {
  buildRulerTicks,
  computeMajorStepSec,
  formatRulerLabel,
} from './timelineHelpers';
import { tooltip } from '../../../lib/tooltip';

export interface TimelineMarkerItem {
  marker_id: string;
  time_us: number;
  label: string;
}

let {
  cornerLabel,
  laneWidthPx,
  pxPerSec,
  fps,
  totalSecs,
  playheadUs,
  markers = [],
  rulerViewportEl = $bindable<HTMLElement | null>(null),
  dragActive = false,
  onSeek,
  onDeleteMarker,
  snapUs,
}: {
  cornerLabel: string;
  laneWidthPx: number;
  pxPerSec: number;
  fps: number;
  totalSecs: number;
  playheadUs: number;
  markers?: TimelineMarkerItem[];
  rulerViewportEl?: HTMLElement | null;
  dragActive?: boolean;
  onSeek: (us: number) => void;
  onDeleteMarker?: (markerId: string) => void;
  snapUs?: (rawUs: number, bypassSnap: boolean) => number;
} = $props();
```

**Comportement obligatoire :**
1. Graduations `MM:SS.mmm` + 4 sous-graduations :
   ```ts
   const frameStepSec = $derived(fps > 0 ? 1 / fps : 1 / 30);
   const majorStepSec = $derived(computeMajorStepSec(frameStepSec, Math.max(1, pxPerSec)));
   const minorStepSec = $derived(majorStepSec / 5);
   const rulerTicks = $derived(buildRulerTicks(Math.max(1, totalSecs), majorStepSec, minorStepSec));
   ```
2. **Scrub fluide avec `setPointerCapture` :**
   * `let scrubbing = $state(false);`
   * `let hoverUs = $state<number | null>(null);`
   * `clientXToUs(clientX, el)`: `Math.max(0, Math.round((Math.max(0, clientX - el.getBoundingClientRect().left) / Math.max(0.1, pxPerSec)) * 1_000_000))`
   * `onpointerdown` sur `.tl-ruler` : si `e.button !== 0` ou cible dans `.tl-marker`, ignorer ; sinon `scrubbing = true`, capturer le pointeur (`try { el.setPointerCapture(e.pointerId); } catch {}`), calculer `rawUs`, appliquer `snapUs ? snapUs(rawUs, e.ctrlKey) : rawUs`, appeler `onSeek(us)`.
   * `onpointermove` sur `.tl-ruler` : mettre à jour `hoverUs = rawUs` ; si `scrubbing`, appeler `onSeek(snapUs ? snapUs(rawUs, e.ctrlKey) : rawUs)`.
   * `onpointerup` / `onpointercancel` : `scrubbing = false` et relâcher la capture.
   * `onpointerleave` : `hoverUs = null`.
3. **Marqueurs nommés :**
   * Pour chaque `marker` de `markers`, rendre `<button type="button" class="tl-marker" class:revision={marker.label.includes('Révision · IN') || marker.label.includes('Révision · OUT')} style="left:{(marker.time_us / 1_000_000) * pxPerSec}px;" use:tooltip={{ label: marker.label, detail: onDeleteMarker ? 'Clic : aller au repère · Clic droit : supprimer' : 'Clic : aller au repère' }} onclick={(e) => { e.stopPropagation(); onSeek(marker.time_us); }} oncontextmenu={(e) => { if (!onDeleteMarker) return; e.preventDefault(); e.stopPropagation(); onDeleteMarker(marker.marker_id); }}>⚑ {marker.label}</button>`.
4. **Badge survol & Poignée tête de lecture :**
   * Si `hoverUs !== null && !dragActive` : `<span class="tl-ruler-badge" style="left:{(hoverUs / 1_000_000) * pxPerSec}px;">{formatRulerLabel(hoverUs / 1_000_000)}</span>`.
   * `<div class="tl-playhead-cap" style="left:{(playheadUs / 1_000_000) * pxPerSec}px;"></div>`.

---

## 3. Uniformisation des 3 timelines ateliers

### 3.1 `TextAudioTimeline.svelte` (Atelier Texte)
1. **Coque îlot & `--tl-head-w` unifiée :**
   * Remplacer `<div class="tt-root" ...>` par `<section class="studio-timeline is-fill tt-root" bind:this={rootEl} style="--tl-head-w:{headWidth}px;" ...>`.
   * Observer `rootEl` avec `ResizeObserver` pour mettre à jour `headWidth = computeTimelineHeadWidth(width)` (supprimer la constante `ROW_HEAD_WIDTH = 128`).
2. **Suppression du plafond `8000 px` + échelle cohérente :**
   * `const totalSecs = $derived(Math.max(24, Math.ceil(durationUs / 1_000_000) + 8));`
   * `const laneWidthPx = $derived(Math.max(760, Math.ceil(totalSecs * pxPerSecond)));`
   * `const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, pxPerSecond)));`
   * `const gridTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec).filter((t) => t.sec > 0));`
3. **Règle fixe hors scroll vertical :**
   * Placer `<UnifiedTimelineRuler cornerLabel={`Pistes (${rows.length + 1})`} {laneWidthPx} pxPerSec={pxPerSecond} {fps} {totalSecs} playheadUs={studio.playheadUs} markers={composition?.timeline_markers ?? []} bind:rulerViewportEl onSeek={(us) => studio.seek(us)} onDeleteMarker={(id) => void studio.deleteMarker(id)} />` **juste après** `<UnifiedTimelineToolbar>` et **au-dessus** du conteneur scrollable `.tl-tracks-scroll`.
   * Synchroniser `rulerViewportEl.scrollLeft = laneEl.scrollLeft` sur `onscroll`, après wheel zoom/scroll et après `fitZoom()`.
   * Mettre à jour `fitZoom()` : utiliser `headWidth` (au lieu de `128`), remettre `laneEl.scrollLeft = 0` et `syncRulerScroll()`.
4. **En-têtes collants à gauche + Contrôles à droite + Clips harmonisés :**
   * Structure du scroll : `<div class="tl-tracks-scroll tt-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={laneEl} onscroll={syncRulerScroll}>` contenant `<div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {laneWidthPx}px);">` avec deux colonnes flex :
     * **Colonne gauche `.tl-headers`** (`width: var(--tl-head-w, 172px); background: var(--bg-sidebar);`) :
       * En-tête `Passages ({passages.length})` (`height: 30px`)
       * Pour chaque `row` de `rows` (`height: 36px`, classe `.tl-track-head`) : nom tronqué à gauche (`flex: 1; min-width: 0;`) + si `row.trackId` correspond à une piste de `composition.tracks`, icônes `[verrou][œil][son]` à **droite** (filtrées par `trackControlsVisibility(composition, track)` et branchées sur `studio.toggleTrackField(track.track_id, ...)`, avec `use:tooltip`).
       * En-tête pied discret `+ Nouvelle piste texte` (`height: 28px`, aligné avec `.tt-new-track`).
     * **Colonne droite `.tl-lanes-wrap`** (`width: {laneWidthPx}px;`) :
       * Lignes verticales majeures `.tl-gridline` pour chaque `t` de `gridTicks`.
       * Piste Passages (`height: 30px`, classe `.tt-passages-lane`).
       * Pour chaque `row` (`tIdx`), une piste `.tl-lane` (`class:is-even={tIdx % 2 === 1}`, `class:locked={Boolean(track?.locked)}`, `class:track-hidden={track ? !track.visible : false}`).
       * Chaque clip utilise `.tl-clip {item.kind}` (`class:selected={studio.selectedClipId === item.clipId}`, `height` héritée de `.tl-clip` `top:3px; bottom:3px;`) avec `<span class="tl-clip-head" aria-hidden="true"></span>`, `<span class="tl-clip-body"><span>{item.label}</span></span>` et poignées `.tl-clip-handle-start` / `.tl-clip-handle-end` (masquées en mode Lame).
       * Zone `.tt-new-track` (`height: 28px`).
       * Tête de lecture unique `<div class="tl-playhead" style="left:{(studio.playheadUs / 1_000_000) * pxPerSecond}px;"></div>` (`z-index: 12`, sous `.tl-headers` `z-index: 15`).
5. **Correctifs Post-Audit T6 dans `TextAudioTimeline.svelte` :**
   * Passer `contextualIsland={selectedPassage || selectedClip ? selectionIsland : undefined}` (zéro séparateur orphelin).
   * Dans `startClipDrag`, ajouter en ligne 1 : `if (studio.toolMode === 'split') return;`.
   * Dans `onclick` de `.tt-passage`, en mode Lame (`studio.toolMode === 'split'`) :
     ```ts
     const parentRect = (event.currentTarget.parentElement as HTMLElement)?.getBoundingClientRect();
     const x = parentRect ? Math.max(0, event.clientX - parentRect.left) : 0;
     const clickedUs = Math.round((x / pxPerSecond) * 1_000_000);
     studio.selectClip(null);
     textAudio.selectPassage(passage.passage_id);
     studio.seek(clickedUs);
     void textAudio.splitSelectedPassage();
     return;
     ```
   * Supprimer les anciens styles `.tt-ruler*`, `.tt-tick`, `.tt-pill*`, `.tt-row*`, `.tt-clip*`, `.tt-playhead` devenus inutiles.

### 3.2 `AudioTimeline.svelte` (Atelier Audio)
1. **Coque îlot & `--tl-head-w` unifiée :**
   * Remplacer `<div class="tl-shell">` par `<section class="studio-timeline is-fill tl-shell" bind:this={rootEl} style="--tl-head-w:{headWidth}px;">`.
   * Observer `rootEl` avec `ResizeObserver` pour mettre à jour `headWidth = computeTimelineHeadWidth(width)` et `viewportWidth` (via `scrollEl` moins `headWidth`). Supprimer `const HEADER_WIDTH = 196;`.
2. **Règle fixe `MM:SS.mmm` hors scroll vertical :**
   * `const totalSecs = $derived(Math.max(24, Math.ceil(durationSec) + 8));`
   * `const contentWidth = $derived(Math.max(viewportWidth, Math.ceil(totalSecs * px)));`
   * `const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, px)));`
   * `const gridTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec).filter((t) => t.sec > 0));`
   * Placer `<UnifiedTimelineRuler cornerLabel="Pistes (5)" laneWidthPx={contentWidth} pxPerSec={px} {fps} {totalSecs} playheadUs={studio.playheadUs} markers={studio.activeComp?.timeline_markers ?? []} bind:rulerViewportEl dragActive={Boolean(drag)} onSeek={(us) => audio.seek(us)} onDeleteMarker={(id) => void studio.deleteMarker(id)} />` **au-dessus** du conteneur scrollable `.tl-tracks-scroll`.
   * Synchroniser `rulerViewportEl.scrollLeft = scrollEl.scrollLeft` sur `onscroll`, après wheel zoom/scroll et après `fitZoom()`.
3. **Scroll vertical 100 % synchronisé des en-têtes & largeur `--tl-head-w` :**
   * Supprimer l'ancien wrapper `.tl-main` à 2 colonnes disjointes et `.tl-header-spacer`.
   * Utiliser la structure unifiée :
     `<div class="tl-tracks-scroll audio-scroll" class:split-mode={studio.toolMode === 'split'} bind:this={scrollEl} onscroll={syncRulerScroll}>`
       `<div class="tl-tracks-canvas" style="width:calc(var(--tl-head-w, 172px) + {contentWidth}px);">`
         * `<div class="tl-headers audio-headers">` (`position: sticky; left: 0; z-index: 15; width: var(--tl-head-w, 172px); background: var(--bg-sidebar);`) contenant `V1 · Frames` (`28 px`), `Passages (repère)` (`32 px`), `Voix`, `Musique`, `Effets sonores` (`rowHeight` px chacun).
         * `<div class="tl-lanes-wrap tl-content" bind:this={contentEl} style="width:{contentWidth}px; --row-h:{rowHeight}px;" ...>` contenant :
           - `.tl-gridline` pour chaque `t` de `gridTicks`.
           - `.row.ref-row` (`28 px`), `.row.cues-row` (`32 px`), et les 3 `.row.track-row` (`rowHeight` px).
           - Tête de lecture unifiée `<div class="tl-playhead" style="left:{playheadX}px;"></div>` (`var(--accent)`, `2 px`, `z-index: 12` — **suppression définitive du rouge `#e04f4f`**).
   * Appliquer `use:tooltip` (au lieu de `title`) sur les mini-boutons d'en-têtes (`+ Voix`, `M`, `S`, `L`, `S'efface sous Voix`).
4. **Correctifs Post-Audit T6 dans `AudioTimeline.svelte` :**
   * Supprimer l'import inutilisé `formatClock`.
   * Attacher la molette sur `scrollEl` (via `$effect(() => attachNonPassiveWheel(scrollEl, onWheel))`) et calculer `offsetX = Math.max(0, Math.min(scrollEl.clientWidth - headWidth, event.clientX - (rect.left + headWidth)))` lors du zoom molette, puis appeler `syncRulerScroll()`.
   * Masquer `.handle` et `.fade-handle` lorsque `studio.toolMode === 'split'` (`{#if studio.toolMode !== 'split'}`) afin que la lame puisse couper proprement près des bords d'un clip.
   * Supprimer toutes les anciennes règles CSS `.tl-main`, `.tl-headers` (locale qui écrasait la globale !), `.tl-header-spacer`, `.tl-scroll`, `.ruler`, `.tick`, `.tick-label`, `.playhead`, `.playhead-head`. **Attention :** vérifier qu'aucune règle scopée `.tl-headers` ne surcharge `width: var(--tl-head-w, 172px)` ou `background: var(--bg-sidebar)`.

### 3.3 `VisualsTimeline.svelte` (Atelier Visuels)
1. **Coque îlot & `--tl-head-w` unifiée :**
   * Remplacer `<div class="vt-root">` par `<section class="studio-timeline is-fill vt-root" bind:this={rootEl} style="--tl-head-w:{headWidth}px;">`.
   * Observer `rootEl` avec `ResizeObserver` pour `headWidth = computeTimelineHeadWidth(width)`. Supprimer `const HEAD_WIDTH = 184;`.
2. **Règle unifiée `UnifiedTimelineRuler.svelte` :**
   * `const totalSecs = $derived(Math.max(24, Math.ceil(timelineEndUs / 1_000_000)));`
   * `const majorStepSec = $derived(computeMajorStepSec(1 / Math.max(1, fps), Math.max(1, pxPerSec)));`
   * `const gridTicks = $derived(buildRulerTicks(totalSecs, majorStepSec, majorStepSec).filter((t) => t.sec > 0));`
   * Remplacer tout le bloc `.vt-ruler-row` par `<UnifiedTimelineRuler cornerLabel={`Pistes (${visibleRowsCount})`} {laneWidthPx} {pxPerSec} {fps} {totalSecs} playheadUs={studio.playheadUs} markers={comp?.timeline_markers ?? []} bind:rulerViewportEl dragActive={Boolean(dragging)} onSeek={(us) => studio.seek(us)} onDeleteMarker={(id) => void studio.deleteMarker(id)} snapUs={(raw, bypass) => (bypass ? raw : snap(raw))} />`.
   * Supprimer `rulerHover`, `scrubbing` (gérés par `UnifiedTimelineRuler`) et l'import inutilisé `computeVisualsTicks` / `formatVisualsTimecode`.
3. **En-têtes alignés à droite + Fond `var(--bg-sidebar)` + Tête de lecture sous les en-têtes :**
   * Utiliser `.tl-tracks-scroll` sur le conteneur scrollable (`class="tl-tracks-scroll vt-scroll"`).
   * `.vt-head` utilise `width: var(--tl-head-w, 172px); flex: 0 0 var(--tl-head-w, 172px); background: var(--bg-sidebar); z-index: 15;`.
   * **Ordre uniforme des contrôles d'en-tête** (sur les 3 pistes Préparation ET sur toutes les pistes réelles du montage) :
     1. `<span class="vt-name">{nom}</span>` à **gauche** (`flex: 1 1 auto`)
     2. Badge compact (`vt-count` ou `CIBLE`) si applicable
     3. Groupe d'icônes `[verrou][œil][son]` aligné à **droite** (`display: flex; gap: 1px; flex-shrink: 0;`), utilisant `.icon-btn` (`20×20 px`) + `use:tooltip` (même ergonomie que `TimelineTrackHeaders.svelte`).
   * Placer `.tl-playhead` (`z-index: 12`, **strictement < `.vt-head` `z-index: 15`**) à `left: calc(var(--tl-head-w, 172px) + {usToPx(studio.playheadUs)}px)` et `.tl-snap-guide` (`z-index: 13`) de même, afin que la tête de lecture ne passe **jamais par-dessus les noms de pistes** lors d'un défilement horizontal.
   * Rendre les `.tl-gridline` majeures dans `.vt-body` à `left: calc(var(--tl-head-w, 172px) + {t.sec * pxPerSec}px)`.
4. **Rendu clips montage harmonisé :**
   * Sur les pistes réelles du montage actif dans `VisualsTimeline.svelte` :
     * Ajouter `class:is-even={tIdx % 2 === 1}` sur `.vt-lane`.
     * Dans chaque clip `.vt-block.tl-clip.{c.kind}`, ajouter `<span class="tl-clip-head" aria-hidden="true"></span>`, la miniature image `.tl-clip-thumbs` si `c.kind === 'image'` et son `asset.path` existe, puis `<span class="tl-clip-body"><span class="vt-lbl">{c.label}</span></span>`.
5. **Correctifs Post-Audit T6 dans `VisualsTimeline.svelte` :**
   * Supprimer la ligne redondante `{@const targetTrackName = ...}` dans le snippet `contextualIsland`.
   * Dans `startPassageDrag` : ajouter `if (studio.toolMode === 'split') return;`.
   * Dans `startPlacementDrag` et `startClipDrag` en mode Lame : calculer `clickedUs = e.ctrlKey ? rawUs : snap(rawUs)`.
   * Dans `fitZoom()` : utiliser `headWidth`, puis réinitialiser `if (scrollEl) { scrollEl.scrollLeft = 0; syncRulerScroll(); }`.
   * Dans `attachWheel` : utiliser `headWidth` (au lieu de `184`).
   * Supprimer toutes les anciennes classes CSS mortes `.vt-ruler-*`, `.vt-tick*`, `.vt-marker`, `.vt-hover-badge`, `.vt-playhead-*`, `.vt-snap-line`.

---

## 4. Homogénéisation des conteneurs îlots & CSS global

### 4.1 `studio-timeline.css`
1. Mettre à jour `.tl-playhead` pour garantir qu'il reste au-dessus des clips (`z-index: 9`) mais strictement sous les en-têtes collants (`z-index: 15`) :
   * `.tl-playhead { ... z-index: 12; }`
2. Ajouter :
   ```css
   .studio-timeline.is-fill {
     height: 100%;
   }
   .tl-tool-island:empty,
   .tl-tool-sep:has(+ .tl-tool-island:empty) {
     display: none;
   }
   ```

### 4.2 Conteneurs parents (`StudioTextAudioView.svelte`, `StudioAudioView.svelte`, `StudioVisualsView.svelte`)
* **`StudioTextAudioView.svelte` (`.ta-timeline`) :** `border-radius: var(--radius-panel); overflow: visible;` (laisser `.studio-timeline` gérer son `overflow: hidden`, son `border-radius` et son `box-shadow: var(--shadow-island)`).
* **`StudioAudioView.svelte` (`.aa-timeline`) :** `border-radius: var(--radius-panel); overflow: visible;`.
* **`StudioVisualsView.svelte` (`.visuals-timeline-wrap`) :** supprimer `border: 1px solid var(--border); border-radius: 8px; background: var(--bg-panel);` et laisser `min-height: 190px; overflow: visible; display: flex; flex-direction: column;` (supprimer aussi `border-top: 1px solid var(--separator);` de `.vt-root` dans `VisualsTimeline.svelte`).

---

## 5. Vérifications obligatoires & Rapport de sortie

Exécuter impérativement dans cet ordre :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → doit sortir avec le code **0** (`0 errors`).
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → doit sortir avec le code **0** et mettre à jour `native/track-content-desktop/resources/ui-v2/dist/index.html`.
3. Vérifier la taille exacte en octets de tous les fichiers créés/modifiés dans `resources/ui-v2/src/` : tous doivent être strictement **< 46 080 octets (< 45 Ko)**.
4. Vérifier que les constantes divergentes (`ROW_HEAD_WIDTH = 128`, `HEADER_WIDTH = 196`, `HEAD_WIDTH = 184`, `#e04f4f`, `Math.min(8000`) ont bien disparu des 3 timelines ateliers.
5. Écrire le rapport structuré `native/track-content-desktop/docs/timeline-evolution/LOT-T7-REPORT.md` contenant :
   * Tableau des fichiers créés/modifiés + taille en octets + statut budget `< 45 Ko`
   * Checklist complète des 6 correctifs T6-AUDIT + des sections 2 à 4 du Lot T7
   * Sorties exactes (`code retour`, erreurs/warnings, durée de build) de `pnpm check` et `pnpm build`.
