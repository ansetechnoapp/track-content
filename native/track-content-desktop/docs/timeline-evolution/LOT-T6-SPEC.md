# Spécification d'implémentation — Lot T6 : Barre d'outils Timeline unifiée 100 % Icônes + Infobulles & Corrections fonctionnelles

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Remplacer les 4 barres d'outils hétérogènes des timelines (`Montage / Comparaison / Frame / Rythme`, `Texte`, `Audio`, `Visuels`) par **une seule barre d'outils 3 zones 100 % icônes + infobulles instantanées** (`UnifiedTimelineToolbar.svelte`, fidèle à `src/app/editing_studio_timeline_chassis.rs`), unifier les comportements d'édition (outil Lame, Aimant `studio.autoSnap`, Couper, Suppression propagée, Zoom logarithmique et Ajuster), et corriger les artefacts mojibake UTF-8 résiduels.
> **Périmètre :** UI v2 uniquement (`native/track-content-desktop/resources/ui-v2/src/` + rebuild `dist/index.html`). Aucun fichier Rust n'est modifié dans ce lot.

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer
1. `native/track-content-desktop/resources/ui-v2/src/lib/tooltip.ts`
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/UnifiedTimelineToolbar.svelte`

### Fichiers existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/components/Icon.svelte`
2. `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css`
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineToolbar.svelte`
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineChronologiesBar.svelte`
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineWorkAreaBar.svelte`
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte`
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte`
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioComparisonView.svelte`

### Fichier de retour obligatoire à créer à la fin
* `native/track-content-desktop/docs/timeline-evolution/LOT-T6-REPORT.md`

### Contrainte stricte de modularité
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko (`46 080` octets)**.
* Ne pas modifier `StudioTimelineStrip.svelte` ni `studio.svelte.ts` (déjà proches du plafond).

---

## 1. Nouvelles icônes vectorielles (`src/components/Icon.svelte`)

Ajouter exactement ces **10 tracés statiques** dans `PATHS` (cohérents `viewBox="0 0 24 24"`, `stroke-width="1.75"`, `fill="none"`) :

```ts
razor: '<path d="M14.5 3.5l6 6-11 11H3.5v-6l11-11z"/><line x1="11.5" y1="6.5" x2="17.5" y2="12.5"/>',
splitPlayhead: '<line x1="12" y1="2" x2="12" y2="22"/><path d="M8 7H4a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h4"/><path d="M16 7h4a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1h-4"/>',
mainTrackMagnet: '<line x1="3" y1="5" x2="3" y2="19"/><path d="M8 14v-2a5 5 0 1 1 10 0v2"/><path d="M8 14v4h3.5v-4"/><path d="M14.5 14v4H18v-4"/>',
previewAxis: '<line x1="12" y1="3" x2="12" y2="21"/><polygon points="9 3 15 3 12 7"/><polyline points="6 10 3 12 6 14"/><polyline points="18 10 21 12 18 14"/>',
ducking: '<line x1="3" y1="7" x2="21" y2="7"/><path d="M3 13h4l2 5h6l2-5h4"/>',
monoAudio: '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="2.5" fill="currentColor" stroke="none"/>',
rowDensity: '<line x1="4" y1="5" x2="20" y2="5"/><line x1="4" y1="19" x2="20" y2="19"/><polyline points="9 10 12 7 15 10"/><polyline points="9 14 12 17 15 14"/><line x1="12" y1="7" x2="12" y2="17"/>',
transferTrack: '<path d="M5 12h11"/><polyline points="12 7 17 12 12 17"/><line x1="20" y1="5" x2="20" y2="19"/>',
film: '<rect x="3" y="4" width="18" height="16" rx="2"/><line x1="7" y1="4" x2="7" y2="20"/><line x1="17" y1="4" x2="17" y2="20"/><line x1="3" y1="12" x2="21" y2="12"/>',
flask: '<path d="M9 3h6"/><path d="M10 3v6l-5 9a2 2 0 0 0 1.7 3h10.6a2 2 0 0 0 1.7-3l-5-9V3"/><line x1="8" y1="15" x2="16" y2="15"/>',
```

Ne supprimer ni modifier aucune icône existante.

---

## 2. Action Svelte d'infobulle instantanée (`src/lib/tooltip.ts`)

Créer `native/track-content-desktop/resources/ui-v2/src/lib/tooltip.ts` (< 4 Ko) :

### 2.1 Contrat TypeScript
```ts
export interface TooltipInput {
  label: string;
  shortcut?: string;
  detail?: string;
}

export type TooltipParam = string | TooltipInput | null | undefined;

export function tooltip(
  node: HTMLElement,
  initial: TooltipParam,
): { update(next: TooltipParam): void; destroy(): void };
```

### 2.2 Comportement obligatoire
1. **Un seul nœud DOM singleton** `.tc-tooltip` (`role="tooltip"`) monté dans `document.body` (`position: fixed; z-index: 9999; pointer-events: none;`) afin qu'aucun `overflow: hidden` / `overflow-x: auto` d'une barre d'outils ne puisse jamais rogner l'infobulle.
2. **Sécurité DOM :** construire le contenu exclusivement avec `document.createElement` + `textContent` (jamais `innerHTML`). Structure interne :
   * `.tc-tooltip-head` contenant `<span class="tc-tooltip-label">` + (si `shortcut` présent) `<kbd class="tc-tooltip-kbd">`
   * (si `detail` présent) `<div class="tc-tooltip-detail">`
3. **Zéro double infobulle + accessibilité :**
   * Si `node.hasAttribute('title')`, le retirer (`node.removeAttribute('title')`).
   * Mettre à jour `aria-label` sur `node` à `shortcut ? `${label} (${shortcut})` : label` (sauf si `param` est nul/vide).
4. **Temporisation réactive :**
   * `pointerenter` : afficher après **`160 ms`** (annulé si `pointerleave`, `pointerdown`, `click`, `scroll` global en phase capture, `blur` fenêtre ou touche `Escape`).
   * `focusin` : si `node.matches(':focus-visible')`, afficher immédiatement (`0 ms`).
   * `pointerleave` / `focusout` / `pointerdown` / `click` : masquer immédiatement.
   * Si `update(next)` est appelé alors que `node` est l'hôte actif de l'infobulle visible, rafraîchir le contenu et repositionner en direct (ex. passage de `Désactivé` à `Activé` pendant le survol).
5. **Positionnement intelligent dans la fenêtre :**
   * Centrer horizontalement par rapport à `node.getBoundingClientRect()`, placer **au-dessus** (`rect.top - tipRect.height - 7`).
   * Si `top < 8`, basculer **en dessous** (`rect.bottom + 7`).
   * Clamper `left` dans `[8, Math.max(8, window.innerWidth - tipRect.width - 8)]`.
   * Basculer `.is-visible` pour une transition douce d'opacité/translation (`100 ms`).
6. **Nettoyage :** `destroy()` retire tous les écouteurs et masque l'infobulle si `node` était l'hôte actif.

---

## 3. Barre d'outils unifiée 3 zones (`src/components/studio/timeline/UnifiedTimelineToolbar.svelte`)

Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/UnifiedTimelineToolbar.svelte` (< 12 Ko).

### 3.1 Props exactes
```ts
import type { Snippet } from 'svelte';
import type { ExtendedComposition } from '../../../lib/studio.svelte';

let {
  comp,
  fps,
  durationUs = studio.durationUs,
  canUndo = studio.undoStack.length > 0,
  canRedo = studio.redoStack.length > 0,
  canSplit = Boolean(comp),
  splitLabel = 'Couper au curseur',
  splitDetail = 'Ctrl+Maj+B pour couper toutes les pistes',
  canDeleteSide = studio.canDeleteSide,
  canDelete = Boolean(studio.selectedClipId),
  deleteLabel = 'Supprimer la sélection',
  canRippleDelete = Boolean(studio.selectedClipId),
  canAddMarker = Boolean(comp),
  canLink = Boolean(studio.selectedClipId || studio.linkPendingClipId),
  linkActive = studio.linkedSelected || Boolean(studio.linkPendingClipId),
  micAvailable = true,
  micActive = false,
  micDetail = 'Enregistrer une voix off depuis le curseur',
  showPreviewAxis = true,
  zoomValue,
  zoomMin,
  zoomMax,
  zoomLabel = '',
  onSplit,
  onDeleteLeft = () => void studio.deleteSide('left'),
  onDeleteRight = () => void studio.deleteSide('right'),
  onDelete,
  onRippleDelete = () => void studio.deleteSelectedClip(true),
  onAddMarker = () => void studio.addMarkerAtPlayhead(),
  onLink,
  onMic,
  onZoomOut,
  onZoomIn,
  onZoomChange,
  onZoomCommit,
  onFit,
  contextualIsland,
}: {
  comp: ExtendedComposition | null;
  fps: number;
  durationUs?: number;
  canUndo?: boolean;
  canRedo?: boolean;
  canSplit?: boolean;
  splitLabel?: string;
  splitDetail?: string;
  canDeleteSide?: boolean;
  canDelete?: boolean;
  deleteLabel?: string;
  canRippleDelete?: boolean;
  canAddMarker?: boolean;
  canLink?: boolean;
  linkActive?: boolean;
  micAvailable?: boolean;
  micActive?: boolean;
  micDetail?: string;
  showPreviewAxis?: boolean;
  zoomValue: number;
  zoomMin: number;
  zoomMax: number;
  zoomLabel?: string;
  onSplit: () => void;
  onDeleteLeft?: () => void;
  onDeleteRight?: () => void;
  onDelete: () => void;
  onRippleDelete?: () => void;
  onAddMarker?: () => void;
  onLink?: () => void;
  onMic?: () => void;
  onZoomOut: () => void;
  onZoomIn: () => void;
  onZoomChange: (next: number) => void;
  onZoomCommit?: () => void;
  onFit: () => void;
  contextualIsland?: Snippet;
} = $props();
```

### 3.2 Structure exacte des 3 zones (100 % icônes + infobulles `use:tooltip`)

**Règles visuelles strictes :**
* Conteneur racine : `<div class="tl-toolbar" role="toolbar" aria-label="Outils de la timeline">`
* Chaque bouton d'outil standard utilise `type="button" class="tl-tool-btn icon-only"` (aucun texte à l'intérieur, taille `24×24 px`, sans bordure `1px`).
* **Suppression définitive du bouton `+ Chronologie`** de la toolbar (la création de chronologie est déjà assurée juste au-dessus par le `+` de `TimelineChronologiesBar.svelte`).

**Zone 1 — Bloc gauche fixe (`.tl-tool-group`) :**
1. **Sélection** — `<Icon name="pointer" size={13} />` — `class:active={studio.toolMode === 'pointer' && !studio.linkPendingClipId}` — `use:tooltip={{ label: 'Outil Sélection', shortcut: 'A', detail: studio.linkPendingClipId ? 'Annule la liaison en attente' : 'Sélectionner et déplacer les clips' }}` — clic : `studio.toolMode = 'pointer'; studio.linkPendingClipId = null;`.
2. **Outil Lame** — `<Icon name="razor" size={13} />` — `class:active={studio.toolMode === 'split'}` — `disabled={!comp}` — `use:tooltip={{ label: 'Outil Lame', shortcut: 'B', detail: 'Cliquer sur un clip pour couper à cet endroit' }}` — clic : `studio.toolMode = studio.toolMode === 'split' ? 'pointer' : 'split'; studio.linkPendingClipId = null;`.
3. `<div class="tl-tool-sep"></div>`
4. **Annuler** — `<Icon name="undo" size={13} />` — `disabled={!canUndo}` — `use:tooltip={{ label: 'Annuler', shortcut: 'Ctrl+Z' }}` — clic : `void studio.undo()`.
5. **Rétablir** — `<Icon name="redo" size={13} />` — `disabled={!canRedo}` — `use:tooltip={{ label: 'Rétablir', shortcut: 'Ctrl+Y' }}` — clic : `void studio.redo()`.
6. `<div class="tl-tool-sep"></div>`
7. **Couper au curseur** — `<Icon name="splitPlayhead" size={13} />` — `disabled={!canSplit}` — `use:tooltip={{ label: splitLabel, shortcut: 'Ctrl+B', detail: splitDetail }}` — clic : `onSplit()`.
8. **Supprimer à gauche** — `<Icon name="deleteLeft" size={13} />` — `disabled={!canDeleteSide}` — `use:tooltip={{ label: 'Supprimer à gauche du curseur', shortcut: 'Q' }}` — clic : `onDeleteLeft()`.
9. **Supprimer à droite** — `<Icon name="deleteRight" size={13} />` — `disabled={!canDeleteSide}` — `use:tooltip={{ label: 'Supprimer à droite du curseur', shortcut: 'W' }}` — clic : `onDeleteRight()`.
10. **Supprimer** — `<Icon name="trash" size={13} />` — `class="tl-tool-btn icon-only danger"` — `disabled={!canDelete}` — `use:tooltip={{ label: deleteLabel, shortcut: 'Suppr' }}` — clic : `onDelete()`.
11. **Supprimer et raccorder** — `<Icon name="ripple" size={13} />` — `class="tl-tool-btn icon-only danger"` — `disabled={!canRippleDelete}` — `use:tooltip={{ label: 'Supprimer et raccorder', shortcut: 'Maj+Suppr', detail: 'Décale les clips suivants pour fermer l’espace' }}` — clic : `onRippleDelete()`.
12. **Ajouter un repère** — `<Icon name="flag" size={13} />` — `disabled={!canAddMarker}` — `use:tooltip={{ label: 'Ajouter un repère au curseur', shortcut: 'M' }}` — clic : `onAddMarker()`.

**Zone 2 — Îlot contextuel métier (optionnel) :**
```svelte
{#if contextualIsland}
  <div class="tl-tool-sep"></div>
  <div class="tl-tool-island">
    {@render contextualIsland()}
  </div>
{/if}
```

**Zone 3 — Bloc droit fixe (`.tl-tool-group.tl-tool-right`) :**
1. **Aimant piste principale** — `<Icon name="mainTrackMagnet" size={13} />` — `class:active={studio.mainTrackMagnet}` — `use:tooltip={{ label: 'Aimant piste principale', shortcut: 'P', detail: studio.mainTrackMagnet ? 'Activé · Conserve les plans contigus' : 'Désactivé · Laisse les espaces vides' }}` — clic : `studio.mainTrackMagnet = !studio.mainTrackMagnet`.
2. **Aimantation automatique** — `<Icon name="magnet" size={13} />` — `class:active={studio.autoSnap}` — `use:tooltip={{ label: 'Aimantation automatique', shortcut: 'N', detail: studio.autoSnap ? 'Activée · Maintenir Ctrl pour ignorer' : 'Désactivée · Déplacement libre' }}` — clic : `studio.autoSnap = !studio.autoSnap`.
3. *(si `showPreviewAxis`)* **Axe de prévisualisation** — `<Icon name="previewAxis" size={13} />` — `class:active={studio.previewAxisEnabled}` — `use:tooltip={{ label: 'Axe de prévisualisation au survol', shortcut: 'S', detail: studio.previewAxisEnabled ? 'Activé' : 'Désactivé' }}` — clic : `studio.previewAxisEnabled = !studio.previewAxisEnabled`.
4. **Lier / Délier** — `<Icon name={linkActive ? 'unlink' : 'link'} size={13} />` — `class:active={linkActive}` — `disabled={!canLink}` — `use:tooltip={{ label: studio.linkPendingClipId ? 'Annuler la liaison' : studio.linkedSelected ? 'Délier le clip sélectionné' : 'Lier deux clips', detail: studio.linkPendingClipId ? 'Cliquer un second clip ou annuler' : 'Déplacement synchronisé entre pistes' }}` — clic : si `onLink` fourni, appeler `onLink()`, sinon `void studio.toggleLinkSelection()`.
5. **Enregistrer une voix off** — `<Icon name="mic" size={13} />` — `class:recording={micActive}` — `disabled={!micAvailable}` — `use:tooltip={{ label: micActive ? 'Arrêter l’enregistrement micro' : 'Enregistrer une voix off', detail: micDetail }}` — clic : si `onMic` fourni, appeler `onMic()`, sinon appeler `bridge.call('studio.voiceover.toggle_mic', {})` avec toast `app.notify`. *(Aucun compteur numérique à côté de l'icône micro.)*
6. `<div class="tl-tool-sep"></div>`
7. **Timecode compact** — `<span class="tl-tc mono" use:tooltip={{ label: 'Position de la tête de lecture', detail: `${formatTimecode(studio.playheadUs, fps)} / ${formatTimecode(durationUs, fps)}` }}>{formatTimecode(studio.playheadUs, fps)}</span>`
8. **Dézoomer** — `<Icon name="zoomOut" size={13} />` — `disabled={!comp || zoomValue <= zoomMin + 1e-4}` — `use:tooltip={{ label: 'Dézoomer la timeline', detail: 'Ctrl ou Maj + molette' }}` — clic : `onZoomOut()`.
9. **Slider de zoom logarithmique (`0..1000`) :**
   * Conversion exacte :
     ```ts
     const safeMin = $derived(Math.max(0.001, zoomMin));
     const safeMax = $derived(Math.max(safeMin * 1.01, zoomMax));
     const logRatio = $derived(Math.log(safeMax / safeMin));
     const sliderPos = $derived.by(() => {
       const clamped = Math.max(safeMin, Math.min(safeMax, zoomValue));
       return Math.round((Math.log(clamped / safeMin) / logRatio) * 1000);
     });
     function sliderToZoom(pos: number): number {
       const t = Math.max(0, Math.min(1, pos / 1000));
       return safeMin * Math.exp(t * logRatio);
     }
     ```
   * `<input type="range" class="tl-zoom-slider" min="0" max="1000" step="1" disabled={!comp} value={sliderPos} use:tooltip={{ label: zoomLabel ? `Zoom timeline · ${zoomLabel}` : 'Zoom timeline', detail: 'Pincement, Ctrl ou Maj + molette · Alt + molette pour défiler' }} oninput={(e) => onZoomChange(sliderToZoom(Number(e.currentTarget.value)))} onchange={() => onZoomCommit?.()} />`
10. **Zoomer** — `<Icon name="zoomIn" size={13} />` — `disabled={!comp || zoomValue >= zoomMax - 1e-4}` — `use:tooltip={{ label: 'Zoomer la timeline', detail: 'Ctrl ou Maj + molette' }}` — clic : `onZoomIn()`.
11. **Ajuster à la fenêtre** — `<Icon name="fit" size={12} />` — `disabled={!comp}` — `use:tooltip={{ label: 'Ajuster tout le montage à la fenêtre', shortcut: 'Maj+Z' }}` — clic : `onFit()`.

---

## 4. Adoption dans les 4 timelines & Corrections fonctionnelles

### 4.1 `TimelineToolbar.svelte` (Montage, Timeline, Comparaison, Frame Review, Rythme)
* Conserver exactement la même signature `$props()` (`comp`, `fps`, `pxPerSec = $bindable()`, `rhythmView = false`, `onLinkButton`, `zoomAtPlayhead`, `recenterOnPlayhead`, `fitZoom`) pour ne pas toucher à `StudioTimelineStrip.svelte`.
* Déléguer entièrement le rendu à `<UnifiedTimelineToolbar>` :
  * `zoomValue={pxPerSec}`, `zoomMin={1}`, `zoomMax={1200}`, `zoomLabel={`${Math.round(pxPerSec)} px/s`}`
  * `onZoomChange={(next) => (pxPerSec = next)}`, `onZoomCommit={recenterOnPlayhead}`
  * `onZoomOut={() => zoomAtPlayhead(1 / 1.2)}`, `onZoomIn={() => zoomAtPlayhead(1.2)}`, `onFit={fitZoom}`
  * `onSplit={() => void studio.splitAtPlayhead()}`
  * `onDelete={() => void studio.deleteSelectedClip(false)}`
  * `onLink={() => void onLinkButton()}`
  * `contextualIsland`: uniquement lorsque `rhythmView` est vrai, afficher le bouton icône `shareSelection` (`class:active={studio.shareSelectionEnabled}`, `use:tooltip={{ label: 'Sélection de passages', detail: studio.shareSelectionEnabled ? 'Désactiver le mode · liste conservée' : 'Sélectionner des plages et clips à partager' }}`).

### 4.2 `TimelineChronologiesBar.svelte`
* Importer `tooltip` depuis `../../../lib/tooltip`.
* Appliquer `use:tooltip={{ label: 'Nouvelle chronologie', detail: 'Créer une chronologie vide 16:9' }}` sur `.tl-chrono-add` (retirer `title`).
* Appliquer `use:tooltip={{ label: 'Actions de cette chronologie', detail: 'Renommer, dupliquer, épingler ou supprimer' }}` sur le déclencheur `≡` de l'onglet actif.

### 4.3 `TextAudioTimeline.svelte` (Atelier Texte)
1. **Remplacer tout le bloc `.tt-toolbar`** par `<UnifiedTimelineToolbar>` :
   * `comp={composition}`, `fps={composition && composition.fps_den > 0 ? composition.fps_num / composition.fps_den : 30}`, `durationUs={durationUs}`
   * `canSplit={Boolean(selectedPassage || studio.selectedClipId || composition)}`
   * `splitLabel={selectedPassage ? 'Scinder le passage au curseur' : 'Couper au curseur'}`
   * `canDelete={Boolean(selectedPassage || studio.selectedClipId)}`
   * `canRippleDelete={Boolean(studio.selectedClipId)}`
   * `onSplit={split}`
   * `onDelete={remove}` (supprimer l'état bogué `propagateDelete` : `remove()` supprime le passage sélectionné ou appelle `studio.deleteSelectedClip(false)`, et `onRippleDelete` appelle `void studio.deleteSelectedClip(true)` immédiatement).
   * `micActive={micArmed}`, `onMic={toggleMic}`
   * `showPreviewAxis={false}` *(la piste Texte n'a pas encore d'axe de survol ; sera uniformisé au Lot T7)*
   * `zoomValue={zoom}`, `zoomMin={TEXT_AUDIO_LAYOUT.zoomMin}`, `zoomMax={TEXT_AUDIO_LAYOUT.zoomMax}`, `zoomLabel={`${zoom.toFixed(1)}×`}`
   * `onZoomOut={() => textAudio.setZoom(zoom / 1.4)}`, `onZoomIn={() => textAudio.setZoom(zoom * 1.4)}`, `onZoomChange={(next) => textAudio.setZoom(next)}`
   * **Vrai `fitZoom()`** :
     ```ts
     function fitZoom(): void {
       const viewportPx = Math.max(240, (laneEl?.clientWidth ?? 900) - ROW_HEAD_WIDTH - 24);
       const totalSec = Math.max(5, durationUs / 1_000_000);
       textAudio.setZoom(viewportPx / (totalSec * 100));
       if (laneEl) laneEl.scrollLeft = 0;
     }
     ```
   * `contextualIsland` : afficher `<span class="tl-context-pill" use:tooltip={{ label: pill }}>{pill}</span>` **uniquement** si `selectedPassage || selectedClip` est défini (zéro pill « Aucune sélection » parasite quand rien n'est sélectionné).
2. **Branchement de l'outil Lame (`studio.toolMode === 'split'`) :**
   * Dans `onclick` de `.tt-clip` : si `studio.toolMode === 'split'`, calculer le temps cliqué sur la piste parente et appeler `void studio.splitClipAtTime(item.clipId, clickedUs)` au lieu de seulement sélectionner.
   * Dans `onclick` de `.tt-passage` : si `studio.toolMode === 'split'`, placer le playhead au temps cliqué, sélectionner le passage et appeler `void textAudio.splitSelectedPassage()`.
   * Ajouter `class:split-mode={studio.toolMode === 'split'}` sur `.tt-scroll` (curseur `crosshair`).
3. **Nettoyage CSS :** supprimer les anciennes classes inutilisées `.tt-toolbar`, `.tt-pill`, `.tt-zoom`, `.tt-zoom-label` de `<style>`.

### 4.4 `AudioTimeline.svelte` (Atelier Audio)
1. **Remplacer tout le bloc `.tl-toolbar`** par `<UnifiedTimelineToolbar>` :
   * Supprimer la fonction `switchToChronology()` et le bouton trompeur `Chronologie`.
   * `comp={studio.activeComp}`, `fps={studio.activeComp && studio.activeComp.fps_den > 0 ? studio.activeComp.fps_num / studio.activeComp.fps_den : 30}`, `durationUs={audio.durationUs}`
   * **Correction bug `Couper` :** `onSplit={() => void studio.splitAtPlayhead()}` (coupe réellement au curseur au lieu de basculer un mode).
   * `onDelete={() => void studio.deleteSelectedClip(false)}`
   * `onRippleDelete={() => void studio.deleteSelectedClip(true)}`
   * `micAvailable={false}`, `micDetail="Capture micro non raccordée dans l’atelier Audio"`
   * `showPreviewAxis={false}`
   * `zoomValue={audio.timelineZoom}`, `zoomMin={0.25}`, `zoomMax={8}`, `zoomLabel={`${audio.timelineZoom.toFixed(2)}×`}`
   * `onZoomOut={() => audio.setZoom(audio.timelineZoom / 1.35)}`, `onZoomIn={() => audio.setZoom(audio.timelineZoom * 1.35)}`, `onZoomChange={(next) => audio.setZoom(next)}`
   * **Vrai `fitZoom()`** :
     ```ts
     function fitZoom(): void {
       const vpWidth = Math.max(240, viewportWidth - 24);
       const totalSec = Math.max(5, audio.durationUs / 1_000_000);
       audio.setZoom(vpWidth / (totalSec * 40));
       if (scrollEl) scrollEl.scrollLeft = 0;
     }
     ```
   * `contextualIsland` (100 % icônes + infobulles) :
     * Bouton icône `ducking` (`class="tl-tool-btn icon-only"`, `class:active={audio.ducking.music}`, `use:tooltip={{ label: 'S’efface sous Voix (Ducking)', detail: audio.ducking.music ? 'Activé sur la piste Musique' : 'Désactivé · Cliquer pour activer' }}`, clic : `void audio.duckTrack('music', !audio.ducking.music)`).
     * Bouton icône `monoAudio` (`class="tl-tool-btn icon-only"`, `class:active={audio.monitor.mono}`, `use:tooltip={{ label: 'Écoute mono', detail: audio.monitor.mono ? 'Activée' : 'Stéréo active' }}`, clic : `void audio.setMonitor({ mono: !audio.monitor.mono })`).
     * Bouton icône `rowDensity` (`class="tl-tool-btn icon-only"`, `use:tooltip={{ label: 'Densité des pistes audio', detail: `Hauteur actuelle : ${rowHeight} px · Cliquer pour alterner` }}`, clic : `audio.cycleRowHeight()`).
     * Voyant compact de mesure : `<span class="tl-meter-pill" class:live={Boolean(audio.meter?.available)} use:tooltip={{ label: audio.meter?.available ? 'Mesure audio live active' : 'Mesure audio en veille', detail: audio.state?.meter.notice ?? 'Lance la lecture pour mesurer le mix' }}><span class="tl-meter-dot"></span></span>`
2. **Unification Aimant :** dans `startDrag()`, remplacer `if (audio.snapEnabled)` par `if (studio.autoSnap)`.
3. **Branchement outil Lame (`studio.toolMode === 'split'`) :**
   * Dans `onpointerdown` de `.clip` : si `studio.toolMode === 'split'`, calculer `clickedUs` depuis `contentEl` et appeler `void studio.splitClipAtTime(clip.clip_id, clickedUs)` au lieu de démarrer un drag.
   * Ajouter `class:split-mode={studio.toolMode === 'split'}` sur `.tl-scroll`.
4. **Nettoyage CSS impératif :** supprimer de `<style>` dans `AudioTimeline.svelte` les anciennes règles `.tl-toolbar`, `.tool-group`, `.tool-spacer`, `.tool`, `.timecode`, `.meter-badge`, `.zoom` afin qu'aucune règle scopée ne masque la cascade globale de `studio-timeline.css`.

### 4.5 `VisualsTimeline.svelte` (Atelier Visuels)
1. **Remplacer tout le bloc `.vt-toolbar`** par `<UnifiedTimelineToolbar>` :
   * `comp={comp}`, `fps={fps}`, `durationUs={timelineEndUs}`
   * `canSplit={Boolean(studio.selectedClipId || visuals.selectedPlacementId)}`
   * `canDelete={Boolean(studio.selectedClipId || visuals.selectedPlacementId)}`
   * `canRippleDelete={Boolean(studio.selectedClipId)}`
   * `onSplit={() => { if (studio.selectedClipId) void studio.splitAtPlayhead(); else void visuals.splitSelectedPlacement(studio.playheadUs); }}`
   * `onDelete={() => { if (studio.selectedClipId) void studio.deleteSelectedClip(false); else void visuals.deleteSelectedPlacement(); }}`
   * `onRippleDelete={() => void studio.deleteSelectedClip(true)}`
   * `showPreviewAxis={false}`
   * `zoomValue={pxPerSec}`, `zoomMin={2}`, `zoomMax={240}`, `zoomLabel={`${Math.round((pxPerSec / 72) * 100)} %`}`
   * `onZoomOut={() => visuals.setTimelineZoom(pxPerSec / 1.25)}`, `onZoomIn={() => visuals.setTimelineZoom(pxPerSec * 1.25)}`, `onZoomChange={(next) => visuals.setTimelineZoom(next)}`
   * `onFit={fitZoom}`
   * `contextualIsland` :
     * Bouton icône `layers` (`class="tl-tool-btn icon-only"`, `class:active={visuals.preparationExpanded}`, `use:tooltip={{ label: visuals.preparationExpanded ? 'Replier les pistes de préparation' : 'Déplier les pistes de préparation', detail: `${passages.length} passages · ${placements.length} placements` }}`, clic : `visuals.preparationExpanded = !visuals.preparationExpanded`).
     * `<select class="tl-context-select" aria-label="Piste cible de transfert" use:tooltip={{ label: 'Piste cible de transfert', detail: `Cible actuelle : ${targetTrackName}` }} bind:value={visuals.targetTrackId}>...</select>`
     * Bouton icône `transferTrack` avec micro-compteur (`class="tl-tool-btn accent-pill"`, `disabled={visuals.busy || placements.length === 0 || !visuals.targetTrackId}`, `use:tooltip={{ label: `Tout transférer vers « ${targetTrackName} »`, detail: `${placements.length} placement(s) en attente` }}`, clic : `void visuals.batchTransfer(visuals.targetTrackId || resolveDefaultTransferTrackId(comp))`) contenant `<Icon name="transferTrack" size={13} /><span class="tl-tool-count mono">{placements.length}</span>`.
2. **Unification Aimant :** dans `snap()`, remplacer `enabled: visuals.snapEnabled` par `enabled: studio.autoSnap`.
3. **Branchement outil Lame (`studio.toolMode === 'split'`) :**
   * Dans `startPlacementDrag` : si `studio.toolMode === 'split'`, sélectionner le placement et appeler `void visuals.splitSelectedPlacement(clickedUs)` au lieu de drag.
   * Dans `startClipDrag` : si `studio.toolMode === 'split'`, calculer `clickedUs` et appeler `void studio.splitClipAtTime(clipId, clickedUs)` au lieu de drag.
   * Ajouter `class:split-mode={studio.toolMode === 'split'}` sur `.vt-scroll`.
4. **Nettoyage CSS :** supprimer `.vt-toolbar`, `.vt-group`, `.vt-right`, `.vt-select`, `.vt-tc`, `.vt-zoom-pct`, `.vt-zoom-range` de `<style>`.

### 4.6 Nettoyage mojibake UTF-8 (`TimelineWorkAreaBar.svelte` & `StudioComparisonView.svelte`)
* Dans `TimelineWorkAreaBar.svelte` :
  * Importer `Icon from '../../Icon.svelte'` et `tooltip from '../../../lib/tooltip'`.
  * Remplacer les emojis/mojibake cassés (`⚡`, `ð¨`, `ð¬`, `✂`, `ð§ª`, `ð`, `ð`, `×`) par des `<Icon>` propres (`sparkles`, `film`, `scissors`, `flask`, `flag`, `copy`, `close`) alignés en `display: inline-flex; align-items: center; gap: 6px;`.
  * Appliquer `use:tooltip={{ label: 'Effacer la zone de travail', shortcut: 'D' }}` sur le bouton de fermeture de zone.
* Dans `StudioComparisonView.svelte` :
  * Importer `Icon from '../Icon.svelte'`.
  * Remplacer `ð¸ Copier comparaison` par `<Icon name="camera" size={13} /> <span>Copier comparaison</span>` (avec `display: inline-flex; align-items: center; gap: 5px;` si nécessaire).

---

## 5. Styles unifiés (`src/styles/studio-timeline.css`)

Ajouter proprement à la fin de `studio-timeline.css` (compatible thèmes sombre & clair via `tokens.css`) :
* `.tl-toolbar` : `flex-wrap: nowrap; scrollbar-width: none;` (et `::-webkit-scrollbar { display: none; }`).
* `.tl-tool-btn.icon-only` : `width: 24px; min-width: 24px; height: 24px; padding: 0;`.
* `.tl-tool-btn.recording` : `background: var(--error-soft); color: var(--error);`.
* `.tl-tool-btn.accent-pill` : `height: 22px; padding: 0 7px; border-radius: 5px; background: var(--accent); color: var(--accent-fg); font-weight: 700; gap: 4px;` (et `:hover:not(:disabled) { background: var(--accent-hover); color: var(--accent-fg); }`).
* `.tl-tool-count` : `font-size: 10px; line-height: 1;`.
* `.tl-tool-island` : `display: flex; align-items: center; gap: 3px; min-width: 0; flex-shrink: 1;`.
* `.tl-tool-right` : `margin-left: auto;`.
* `.tl-tc` : `font-size: 11px; color: var(--text-secondary); min-width: 56px; text-align: right; padding: 0 3px; white-space: nowrap; cursor: default;`.
* `.tl-zoom-slider` : `width: 76px; accent-color: var(--accent); cursor: pointer;`.
* `.tl-context-pill` : `max-width: 190px; padding: 1px 8px; border-radius: 999px; background: var(--accent-soft); color: var(--accent); font-size: 10.5px; font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;`.
* `.tl-context-select` : `height: 22px; max-width: 148px; padding: 0 6px; border-radius: 5px; border: 1px solid var(--border); background: var(--bg-panel); color: var(--text-primary); font-size: 11px;`.
* `.tl-meter-pill` : `display: inline-flex; align-items: center; justify-content: center; width: 20px; height: 20px; border-radius: 5px;` + `.tl-meter-dot` (`width: 7px; height: 7px; border-radius: 50%; background: var(--text-muted); opacity: 0.55;`) + `.tl-meter-pill.live .tl-meter-dot` (`background: var(--success); opacity: 1; box-shadow: 0 0 6px var(--success);`).
* Infobulle globale `.tc-tooltip` :
  * `position: fixed; z-index: 9999; pointer-events: none; max-width: 280px; padding: 5px 8px; border-radius: 6px; background: var(--bg-panel); color: var(--text-primary); border: 1px solid var(--border-strong); box-shadow: var(--shadow-popup); opacity: 0; transform: translateY(3px); transition: opacity 90ms ease, transform 90ms ease;`
  * `.tc-tooltip.is-visible { opacity: 1; transform: translateY(0); }`
  * `.tc-tooltip-head { display: flex; align-items: center; gap: 6px; font-size: 11px; font-weight: 600; line-height: 1.25; }`
  * `.tc-tooltip-kbd { font-family: var(--font-mono); font-size: 9.5px; font-weight: 600; padding: 1px 4px; border-radius: 3px; background: var(--bg-surface); border: 1px solid var(--border); color: var(--text-secondary); }`
  * `.tc-tooltip-detail { margin-top: 2px; font-size: 10px; color: var(--text-muted); line-height: 1.3; }`
* Curseur lame global `.split-mode, .split-mode .clip, .split-mode .tt-clip, .split-mode .vt-block { cursor: crosshair !important; }`.

---

## 6. Vérifications obligatoires & Rapport de sortie

Exécuter impérativement dans cet ordre :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → doit sortir avec le code **0** (0 erreur TypeScript/Svelte).
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → doit sortir avec le code **0** et mettre à jour `native/track-content-desktop/resources/ui-v2/dist/index.html`.
3. Vérifier la taille exacte en octets de tous les fichiers créés/modifiés dans `resources/ui-v2/src/` : tous doivent être strictement **< 46 080 octets (< 45 Ko)**.
4. Vérifier par grep qu'il ne reste aucun mojibake (`ð`) dans `TimelineWorkAreaBar.svelte` ni `StudioComparisonView.svelte`.
5. Écrire le rapport structuré `native/track-content-desktop/docs/timeline-evolution/LOT-T6-REPORT.md` contenant :
   * Tableau des fichiers créés/modifiés + taille en octets + statut budget `< 45 Ko`
   * Checklist point par point des sections 1 à 5
   * Sorties exactes (`code retour`, compteurs d'erreurs/warnings, durée de build) des commandes `pnpm check` et `pnpm build`
   * Toute remarque ou point d'attention éventuel pour l'audit Architecte avant le passage au Lot T7.
