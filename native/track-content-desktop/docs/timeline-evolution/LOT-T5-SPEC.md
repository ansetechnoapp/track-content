# Spécification d'implémentation — Lot T5 : Sélection Fiable & Remarquable, Barre de Chronologies Unifiée & Timeline Visuels Complète

> **Destinataire :** Agent d'implémentation local.
> **Objectif :** Résoudre intégralement 4 problèmes constatés en test réel après le Lot T4 :
> 1. **Régression critique de sélection après T4 :** impossible de sélectionner correctement un clip dans `StudioTimelineStrip.svelte` (capture pointeur prématurée sur `tracksScrollEl` qui empêche `onclick` de `.tl-clip` de se déclencher) + conflits de sélection passage/clip dans `TextAudioTimeline.svelte` et `AudioTimeline.svelte`.
> 2. **Sélection trop discrète :** rendre l'élément sélectionné **immédiatement remarquable au premier coup d'œil** (double anneau contrasté, halo lumineux, poignées In/Out latérales visibles, piste parente soulignée) sur **toutes** les timelines (Montage, Timeline, Texte, Audio, Visuels, Rythme) en thèmes clair et sombre.
> 3. **Perte de repère de chronologie dans Texte, Audio et Visuels :** afficher une **barre de chronologies unifiée et toujours visible** (dès 1 chronologie, avec onglet actif nettement mis en évidence, commutation en 1 clic, `+` nouvelle chronologie et menu contextuel Renommer / Dupliquer / Épingler / Supprimer) sur **toutes** les timelines.
> 4. **Timeline `Vues du Studio -> Visuels` incomplète :** remplacer l'actuelle liste statique de 2 rangées de pilules non graduées dans `StudioVisualsView.svelte` par une **vraie timeline multipiste graduée dans le temps** en parité avec `editing_studio_script_visuals_ui/{timeline.rs, timeline_headers.rs, timeline_toolbar.rs}` : séparateur redimensionnable, barre de chronologies, barre d'outils unifiée, règle temporelle interactive, 3 pistes de Préparation repliables (`Script / Passages` déplaçable/rognable, `Voix · Waveform` HD, `Visuels · Recherche` avec vignettes + glisser-déposer depuis la Galerie + déplacement/rognage/scission/menu clic droit) + pistes réelles de la chronologie active + sélecteur dynamique de piste de transfert (suppression du `'track-v1'` codé en dur).

---

## 0. Inventaire exact des fichiers à créer / modifier

### Nouveaux fichiers à créer (UI v2)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/StudioChronologiesStrip.svelte` *(barre de chronologies autonome réutilisable avec onglet actif visible dès 1 chronologie, bouton `+`, menu contextuel et modale de renommage)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/visualsTimelineHelpers.ts` *(helpers purs : URL média candidat, échelle & ticks adaptatifs, snap magnétique, piste de transfert par défaut, piste voix de référence, formatage timecode)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` *(timeline complète graduée dans le temps pour la vue Visuels : chronologies, toolbar unifiée, règle, 3 pistes Préparation + pistes Montage actif, drag/trim/drop/context-menu)*

### Fichiers existants à modifier (UI v2 uniquement — aucun changement Rust requis)
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/timelineDrag.ts` *(ajouter `pointerId`, `ctrlKey`, `shiftKey`, `wasAlreadySelected` à `ClipDragState`)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(corriger la capture pointeur différée à `becameMoved`, sélection fiable sur `pointerdown` / `pointerup` sans perte de clic)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` *(classe `has-selected-clip` sur `.tl-lane`, coordination propre avec `suppressNextClipClick`)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/TimelineChronologiesBar.svelte` *(afficher dès `studio.compositions.length >= 1`, bouton `+`, onglet actif très lisible)*
5. `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css` *(style de sélection remarquable haute visibilité + poignées In/Out visibles sur clip sélectionné + style `.tl-chrono-tab.active` renforcé + bouton `.tl-chrono-add`)*
6. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` *(intégrer `<StudioChronologiesStrip />`, résoudre le conflit de sélection passage ↔ clip, rendre la sélection clip/passage très remarquable, ajouter un clic sur zone vide pour désélectionner/chercher)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte` *(corriger le mojibake `ðŸ“‹ Copier la consigne` en `Copier la consigne`)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte` *(intégrer `<StudioChronologiesStrip />`, sélection fiable + désélection sur zone vide + surbrillance de sélection haute visibilité avec poignées latérales + forme d'onde `<path>` fluide)*
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte` *(corriger le mojibake `ðŸ“‹ Copier la consigne` en `Copier la consigne`)*
10. `native/track-content-desktop/resources/ui-v2/src/lib/visualsStore.svelte.ts` *(état complet de la timeline Visuels : zoom, hauteur redimensionnable, snap, `preparationExpanded`, `targetTrackId`, verrous/visibilité Préparation, `splitSelectedPlacement`, `deleteSelectedPlacement`, synchronisation `studio.bootstrap()` après transfert)*
11. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` *(monter `<VisualsTimeline />` avec poignée `.row-resizer`, cartes galerie draggables `application/x-tc-visual-candidate`, sélection haute visibilité sur les cartes/passages, supprimer le `'track-v1'` codé en dur)*

### Contraintes strictes
* **AUCUN** fichier dans `resources/ui-v2/src/` ne doit dépasser **45 Ko** (`VisualsTimeline.svelte` **<= 34 Ko**, `StudioVisualsView.svelte` **<= 24 Ko**, `StudioTimelineStrip.svelte` **<= 40 Ko**, `AudioTimeline.svelte` **<= 42 Ko**, `TextAudioTimeline.svelte` **<= 28 Ko**).
* Ne casser aucun contrat RPC ni aucun comportement validé du Lot T4 (glisser-déposer CapCut, auto-scroll, insertion de piste, auto-empilement).
* Fichier de rapport obligatoire à la fin : `native/track-content-desktop/docs/timeline-evolution/LOT-T5-REPORT.md`.

---

## 1. Pilier 1 — Correction définitive de la sélection sur toutes les timelines

### 1.1 Cause racine de la régression T4 (`StudioTimelineStrip.svelte` + `timelineDrag.ts`)
Dans le Lot T4, `startClipPointer` appelait `tracksScrollEl?.setPointerCapture(event.pointerId)` dès `onpointerdown`. Sous Chromium/WebView2, capturer le pointeur sur un ancêtre (`tracksScrollEl`) redirige `pointerup` et `click` sur cet ancêtre : l'événement `onclick` de `.tl-clip` ne se déclenchait plus jamais, rendant impossible la sélection par clic !

#### Modifications dans `timelineDrag.ts`
Ajouter 4 champs dans `interface ClipDragState` :
```ts
pointerId: number;
ctrlKey: boolean;
shiftKey: boolean;
wasAlreadySelected: boolean;
```

#### Modifications dans `StudioTimelineStrip.svelte`
1. Dans `startClipPointer(event, clip, mode)` :
   * **SUPPRIMER** immédiatement l'appel `tracksScrollEl?.setPointerCapture(event.pointerId)` et `activeDragPointerId = event.pointerId` d'ici !
   * Avant de créer `clipDrag`, mémoriser :
     ```ts
     const wasAlreadySelected = studio.selectedClipIds.includes(clip.clipId);
     const isAdditive = event.ctrlKey || event.shiftKey;
     if (!isAdditive && !studio.linkPendingClipId && !wasAlreadySelected) {
       studio.selectClip(clip.clipId, false);
     }
     ```
   * Renseigner dans `clipDrag = { ... }` :
     ```ts
     pointerId: event.pointerId,
     ctrlKey: event.ctrlKey,
     shiftKey: event.shiftKey,
     wasAlreadySelected,
     ```
2. Dans `handleWindowPointerMove(event)` :
   * Juste après `const { next, becameMoved } = updateClipDragOnMove(...)`, capturer le pointeur **uniquement au démarrage réel du glisser** :
     ```ts
     if (becameMoved) {
       try {
         tracksScrollEl?.setPointerCapture(next.pointerId);
         activeDragPointerId = next.pointerId;
       } catch {
         // ignore if pointer already released
       }
       ensureAutoScroll();
     }
     ```
3. Dans `handleWindowPointerUp()` :
   * Lorsque `if (!d.moved)` (clic sans glisser) :
     ```ts
     if (!d.moved) {
       if (d.mode === 'move') {
         suppressNextClipClick = true;
         window.setTimeout(() => (suppressNextClipClick = false), 140);
         if (studio.linkPendingClipId && studio.linkPendingClipId !== d.clipId) {
           const pending = studio.linkPendingClipId;
           studio.linkPendingClipId = null;
           studio.setSelection([pending, d.clipId]);
           void studio.toggleLinkSelection(d.clipId);
         } else if (d.ctrlKey || d.shiftKey) {
           studio.selectClip(d.clipId, true);
         } else if (d.wasAlreadySelected && studio.selectedClipIds.length > 1) {
           studio.selectClip(d.clipId, false);
         } else if (!studio.selectedClipIds.includes(d.clipId)) {
           studio.selectClip(d.clipId, false);
         }
       }
       return;
     }
     ```
   * *(Note : en mode `split` ou `shareSelectionEnabled` ou piste verrouillée, `startClipPointer` retourne tôt, donc `onclick` de `.tl-clip` continue de gérer la coupe au clic, le partage et la sélection sur piste verrouillée !)*

#### Vérification dans `TimelineTracksArea.svelte`
* Sur `.tl-lane`, ajouter la classe :
  ```svelte
  class:has-selected-clip={clips.some((c) => studio.selectedClipIds.includes(c.clipId))}
  ```
* Sur `.tl-clip`, conserver `onclick` intact : si `suppressNextClipClick` est `true`, le remettre à `false` et retourner immédiatement afin de ne pas inverser une sélection `Ctrl+clic` déjà appliquée par `handleWindowPointerUp`.

### 1.2 Conflits de sélection dans `TextAudioTimeline.svelte`
1. Créer deux helpers explicites dans `TextAudioTimeline.svelte` :
   ```ts
   function selectTimelineClip(clipId: string): void {
     textAudio.selectedPassageId = null;
     studio.selectClip(clipId, false);
   }

   function selectTimelinePassage(passage: ScriptPassage): void {
     studio.selectClip(null);
     textAudio.selectPassage(passage.passage_id);
     textAudio.seek(passage.start_us);
   }
   ```
2. Utiliser `selectTimelineClip(item.clipId)` dans `startClipDrag` et dans le `onclick` de `.tt-clip`.
3. Utiliser `selectTimelinePassage(passage)` dans le `onclick` de `.tt-passage` (et `studio.selectClip(null)` dans `openPassageMenu`).
4. Sur `.tt-row-lane`, ajouter un `onpointerdown` qui, si le clic n'est pas sur un `.tt-clip` (`!(event.target as HTMLElement).closest('.tt-clip')`), déplace la tête de lecture (`studio.seek(...)`) et désélectionne (`studio.selectClip(null); textAudio.selectedPassageId = null;`).
5. Mettre en valeur la pilule `.tt-pill` quand un élément est sélectionné : `class:has-selection={Boolean(selectedPassage || selectedClip)}`.

### 1.3 Sélection & clic vide dans `AudioTimeline.svelte`
1. Dans `startDrag` : sélectionner immédiatement via `audio.selectClip(clip.clip_id)` et ignorer les micro-mouvements (`Math.abs(ev.clientX - drag.startX) <= 3`) afin qu'un clic léger ne déclenche pas une mutation réseau involontaire.
2. Dans `onmousedown` de `.tl-content` : lorsqu'on clique en dehors d'un `.clip` et d'un `.cue-block` (`!(event.target as HTMLElement).closest('.clip, .cue-block')`), déplacer la tête de lecture (`seekFromEvent(event)`) et désélectionner (`audio.selectClip(null)`).

---

## 2. Pilier 2 — Surbrillance de sélection immédiatement remarquable (toutes timelines, clair & sombre)

### 2.1 `native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css`
Remplacer la règle `.tl-clip.selected` actuelle par un langage visuel haute visibilité façon CapCut / DaVinci :
```css
.tl-lane.has-selected-clip {
  background: color-mix(in srgb, var(--accent) 6%, transparent);
}
.tl-clip.selected {
  box-shadow:
    inset 0 0 0 2px #ffffff,
    0 0 0 2.5px var(--accent),
    0 4px 14px color-mix(in srgb, var(--accent) 45%, transparent);
  filter: brightness(1.14) saturate(1.08);
  z-index: 9;
}
.tl-clip.selected .tl-clip-head {
  height: 4px;
  background: #ffffff;
}
.tl-clip.selected .tl-clip-handle-start::after,
.tl-clip.selected .tl-clip-handle-end::after {
  content: '';
  position: absolute;
  top: 2px;
  bottom: 2px;
  width: 3px;
  border-radius: 2px;
  background: #ffffff;
  box-shadow: 0 0 0 1px var(--accent);
}
.tl-clip.selected .tl-clip-handle-start::after {
  left: 1px;
}
.tl-clip.selected .tl-clip-handle-end::after {
  right: 1px;
}
```
Renforcer aussi `.tl-chrono-tab.active` et ajouter `.tl-chrono-add` et `.tl-chrono-badge` dans `studio-timeline.css` :
```css
.tl-chronologies {
  display: flex;
  align-items: center;
  gap: 3px;
  padding: 4px 8px 0;
  background: var(--bg-sidebar);
  border-bottom: 1px solid var(--separator);
  overflow-x: auto;
  flex-shrink: 0;
}
.tl-chrono-tab {
  height: 27px;
  padding: 0 10px;
  border: none;
  border-bottom: 2px solid transparent;
  border-radius: 6px 6px 0 0;
  background: transparent;
  color: var(--text-muted);
  font-size: 11.5px;
  font-weight: 500;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  cursor: pointer;
  white-space: nowrap;
  max-width: 240px;
}
.tl-chrono-tab:hover {
  background: var(--bg-surface-hover);
  color: var(--text-primary);
}
.tl-chrono-tab.active {
  background: var(--bg-panel);
  color: var(--text-primary);
  font-weight: 700;
  border-bottom-color: var(--accent);
  box-shadow: inset 0 2px 0 0 var(--accent);
}
.tl-chrono-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent);
  flex-shrink: 0;
}
.tl-chrono-add {
  height: 24px;
  width: 24px;
  margin-left: 2px;
  margin-bottom: 2px;
  border: none;
  border-radius: 5px;
  background: transparent;
  color: var(--text-secondary);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
  flex-shrink: 0;
}
.tl-chrono-add:hover {
  background: var(--bg-surface-hover);
  color: var(--accent);
}
.tl-chrono-summary {
  margin-left: auto;
  padding: 0 6px 2px;
  font-size: 10.5px;
  color: var(--text-muted);
  white-space: nowrap;
  flex-shrink: 0;
}
```

### 2.2 Styles de sélection remarquable dans `TextAudioTimeline.svelte`
Remplacer `.tt-passage.selected` et `.tt-clip.selected` par :
```css
.tt-pill.has-selection {
  border-color: var(--accent);
  background: var(--accent-soft);
  color: var(--accent);
  font-weight: 700;
}
.tt-passage.selected {
  border: 2px solid var(--accent);
  background: color-mix(in srgb, var(--accent) 22%, var(--bg-panel));
  box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 35%, transparent), 0 2px 8px rgba(0, 0, 0, 0.16);
  font-weight: 700;
  z-index: 6;
}
.tt-clip.selected {
  border-color: transparent;
  box-shadow:
    inset 0 0 0 2px #ffffff,
    0 0 0 2.5px var(--accent),
    0 3px 12px color-mix(in srgb, var(--accent) 42%, transparent);
  filter: brightness(1.08);
  font-weight: 700;
  z-index: 7;
}
.tt-clip.selected .tt-trim.left::after,
.tt-clip.selected .tt-trim.right::after {
  content: '';
  position: absolute;
  top: 3px;
  bottom: 3px;
  width: 3px;
  border-radius: 2px;
  background: var(--accent);
}
.tt-clip.selected .tt-trim.left::after { left: 1px; }
.tt-clip.selected .tt-trim.right::after { right: 1px; }
```

### 2.3 Styles de sélection remarquable dans `AudioTimeline.svelte`
Remplacer `.clip.selected` par :
```css
.clip.selected {
  border-color: var(--accent);
  box-shadow:
    inset 0 0 0 2px #ffffff,
    0 0 0 2.5px var(--accent),
    0 4px 14px color-mix(in srgb, var(--accent) 42%, transparent);
  filter: brightness(1.08);
  z-index: 8;
}
.clip.selected .clip-title {
  background: color-mix(in srgb, var(--accent) 24%, var(--bg-panel));
  font-weight: 700;
}
.clip.selected .handle.left,
.clip.selected .handle.right {
  background: color-mix(in srgb, var(--accent) 65%, transparent);
}
```
*(Profiter de la passe dans `AudioTimeline.svelte` pour passer la forme d'onde SVG en un seul `<path d={buildWaveformPath(peaks, 40)} />` importé depuis `../timeline/timelineMediaVisuals` au lieu des 220 `<rect>`, avec style `.clip.kind-* .wave-svg path`.)*

---

## 3. Pilier 3 — Barre de chronologies unifiée & toujours visible (Texte, Audio, Visuels, Montage)

### 3.1 Mettre à jour `TimelineChronologiesBar.svelte`
1. Changer la condition `{#if studio.compositions.length >= 2}` en `{#if studio.compositions.length >= 1}` afin que la chronologie active soit **toujours** affichée clairement.
2. Sur l'onglet actif, afficher `<span class="tl-chrono-dot" aria-hidden="true"></span>` avant le nom.
3. Ajouter à la fin de `.tl-chronologies` un bouton rapide `+` :
   ```svelte
   <button
     type="button"
     class="tl-chrono-add"
     title="Créer une nouvelle chronologie"
     aria-label="Créer une nouvelle chronologie"
     onclick={() => void studio.createComposition()}
   >
     <Icon name="plus" size={12} />
   </button>
   ```
4. Supporter une prop optionnelle `summary?: string` affichée à droite (`{#if summary}<span class="tl-chrono-summary">{summary}</span>{/if}`).

### 3.2 Créer `StudioChronologiesStrip.svelte`
Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/timeline/StudioChronologiesStrip.svelte` :
* Composant léger (~3 Ko) qui encapsule `<TimelineChronologiesBar comp={studio.activeComp} bind:ctxMenu {summary} />`, plus :
  * un menu contextuel `.tl-ctx-menu` dédié uniquement à `ctxMenu?.kind === 'chrono'` (`Renommer…`, `Dupliquer la chronologie`, `Définir comme chronologie principale` si `index > 0`, `Supprimer la chronologie` si `studio.compositions.length > 1`) ;
  * la petite modale de renommage (`renameModal`) lorsqu'on choisit `Renommer…`.
  * Fermeture du menu au clic extérieur (`<svelte:window onclick={() => (ctxMenu = null)} />` et `Escape`).
* Ainsi, chaque vue spécialisée peut afficher la barre complète des chronologies en **une seule ligne** :
  * En tête de `TextAudioTimeline.svelte` :
    `<StudioChronologiesStrip summary={composition ? \`${composition.name} · ${passages.length} passage(s)\` : undefined} />`
  * En tête de `AudioTimeline.svelte` :
    `<StudioChronologiesStrip summary={studio.activeComp ? \`${studio.activeComp.name} · ${clips.length} clip(s) audio\` : undefined} />`
  * En tête de `VisualsTimeline.svelte` :
    `<StudioChronologiesStrip summary={chronologySummary} />`

---

## 4. Pilier 4 — Refonte complète de la timeline `Vues du Studio -> Visuels`

### 4.1 Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/visualsTimelineHelpers.ts`
Fonctions pures exportées :
1. `candidateMediaPath(candidate: ScriptVisualCandidate | null): string` et `candidatePreviewUrl(candidate: ScriptVisualCandidate | null, mediaUrlFn: (p: string) => string): string`.
2. `formatVisualsTimecode(us: number): string` (`MM:SS.mmm`) et `formatVisualsShortSec(us: number | null | undefined): string` (`12.4s`).
3. `computeVisualsTimelineEndUs(passages, placements, compDurationUs): number` : max des fins de passages, placements non réservés et `compDurationUs`, + 4 s de marge, minimum `15_000_000` (15 s).
4. `computeVisualsTicks(totalSec: number, pxPerSec: number): Array<{ sec: number; major: boolean; label: string }>` : pas adaptatif (`0.5, 1, 2, 5, 10, 15, 30, 60, 120`) tel que `step * pxPerSec >= 72`, avec 4 sous-graduations mineures si pas trop dense (`<= 1600` ticks).
5. `snapVisualsUs(rawUs: number, opts: { enabled: boolean; pxPerSec: number; fps: number; playheadUs: number; passages: ScriptVisualPassage[]; placements: ScriptVisualPlacement[]; ignorePlacementId?: string; ignorePassageId?: string }): { us: number; guideUs: number | null }` : aligne sur frame (`1_000_000 / fps`), puis aimante dans un rayon de `8 px` sur `0`, `playheadUs`, bords de passages et bords d'autres placements non réservés.
6. `resolveDefaultTransferTrackId(comp: ExtendedComposition | null): string` : retourne la première piste non verrouillée ne contenant pas uniquement de l'audio (priorité aux pistes vidéo/image ou vides), sinon `comp?.tracks[0]?.track_id ?? ''`. **Ne jamais retourner `'track-v1'` en dur.**
7. `findVoiceTrackAndClips(comp: ExtendedComposition | null): { track: CompositionTrack | null; clips: Array<{ clipId: string; startUs: number; durationUs: number; path: string | null; label: string }> }` : retrouve la piste voix (`Voiceover` prioritaire, sinon première piste audio) et ses clips avec chemin d'asset pour dessiner la forme d'onde HD.
8. `readStoredVisualsTimelineHeight(): number` (défaut `260`, borné `190..620`, clé `tc_ui_v2_visuals_tl_height`) et `persistVisualsTimelineHeight(px: number): void`.

### 4.2 Enrichir `native/track-content-desktop/resources/ui-v2/src/lib/visualsStore.svelte.ts`
Ajouter dans `VisualsStore` :
* État réactif timeline :
  ```ts
  timelinePxPerSec = $state(48);
  timelineHeightOverride = $state<number | null>(readStoredVisualsTimelineHeight());
  snapEnabled = $state(true);
  preparationExpanded = $state(true);
  targetTrackId = $state<string>('');
  scriptTrackLocked = $state(false);
  scriptTrackVisible = $state(true);
  researchTrackLocked = $state(false);
  researchTrackVisible = $state(true);
  ```
* Dans `refresh()` :
  * Après avoir reçu `response`, synchroniser `this.targetTrackId` si vide ou absent de `studio.activeComp?.tracks` en appelant `resolveDefaultTransferTrackId(studio.activeComp)`.
  * S'assurer que si `selectedPassageId` / `selectedPlacementId` ne pointe plus sur un ID présent dans `response.document`, le réinitialiser proprement (et ne sélectionner un placement par défaut que s'il existe).
* Méthodes utilitaires :
  * `setTimelineHeight(px: number | null)` (persiste dans `localStorage`).
  * `setTimelineZoom(nextPxPerSec: number)` (clamp `2..360`).
  * `selectPassage(passageId: string | null)` : met `selectedPassageId`, vide `studio.selectClip(null)`.
  * `selectPlacement(placementId: string | null)` : met `selectedPlacementId`, synchronise `selectedCandidateId` avec `placement.candidate_id`, vide `studio.selectClip(null)`.
  * `async splitSelectedPlacement(playheadUs: number): Promise<void>` : si un placement est sélectionné et que `playheadUs > p.start_us + 50_000 && playheadUs < p.end_us - 50_000`, envoie en un seul `apply([...])` :
    1. `{ op: 'set_placement_bounds', placement_id: p.placement_id, start_us: p.start_us, end_us: playheadUs, source_in_us: p.source_in_us }`
    2. `{ op: 'create_free_placement', candidate_id: p.candidate_id, start_us: playheadUs, end_us: p.end_us }` *(ou `create_placement_from_passage` si `p.passage_ids.length > 0`)*.
  * `async deleteSelectedPlacement(): Promise<void>` : envoie `apply([{ op: 'delete_placement', placement_id }])` et remet `selectedPlacementId = null`.
* **Synchronisation critique après transfert :** dans `transfer(placementId, trackId)` et `batchTransfer(trackId)`, appeler `await studio.bootstrap();` **avant ou en parallèle de** `await this.refresh();` afin que les pistes réelles du montage et le lecteur central affichent immédiatement les visuels transférés !

### 4.3 Créer `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte`
Concevoir ce composant comme une **vraie timeline de montage de niveau studio** (strictement **<= 34 Ko**), alignée sur la référence `egui` :

1. **En-tête chronologies :**
   ```svelte
   <StudioChronologiesStrip summary={chronologySummary} />
   ```
   où `chronologySummary` vaut `Montage · ${comp.name} · ${visualClipsCount} clip(s) visuel(s) · ${comp.tracks.length} piste(s)`.

2. **Barre d'outils unifiée (`.vt-toolbar`) :**
   * **Groupe gauche :**
     * `Pointeur` (actif quand `studio.toolMode === 'pointer'`)
     * `Annuler` (`studio.undo()`) / `Rétablir` (`studio.redo()`)
     * `Couper` (coupe le clip montage sélectionné via `studio.splitAtPlayhead()`, sinon le placement visuel sélectionné via `visuals.splitSelectedPlacement(studio.playheadUs)`)
     * `Supprimer` (supprime le clip montage sélectionné via `studio.deleteSelectedClip(false)`, sinon le placement visuel via `visuals.deleteSelectedPlacement()`)
     * `Repère` (`studio.addMarkerAtPlayhead()`)
     * `Aimant` (bascule `visuals.snapEnabled`)
     * `Préparation ▾ / ▸` (bascule `visuals.preparationExpanded`)
   * **Groupe transfert :**
     * Sélecteur `<select aria-label="Piste cible de transfert">` lié à `visuals.targetTrackId` listant toutes les pistes de `studio.activeComp?.tracks ?? []` (avec indication `(verrouillée)` si `track.locked`).
     * Bouton `Tout transférer ({placements.length})` (appelle `visuals.batchTransfer(visuals.targetTrackId)`).
   * **Groupe droite (Zoom & Timecode) :**
     * Timecode mono `{formatVisualsTimecode(studio.playheadUs)} / {formatVisualsTimecode(timelineEndUs)}`
     * `Zoom −`, `<input type="range" min="2" max="240" step="1" ... />`, pourcentage (`Math.round((pxPerSec / 72) * 100)%`), `Zoom +`, `Ajuster` (calcule `fitVisualsPxPerSec` pour cadrer toute la durée).

3. **Règle temporelle fixe (`.vt-ruler-row`) :**
   * Coin gauche (`184 px`) : `Pistes ({visibleRowsCount})`.
   * Viewport règle synchronisé en `scrollLeft` avec `.vt-scroll` : ticks majeurs/mineurs, marqueurs cliquables de `comp.timeline_markers`, badge de survol noir, poignée triangulaire du playhead, clic/glisser pour déplacer `studio.playheadUs`.

4. **Corps défilant synchronisé (`.vt-scroll`, `Ctrl/Maj + Molette` zoom ancré sur le pointeur via `attachNonPassiveWheel`, `Alt + Molette` scroll horizontal) :**
   * Colonne gauche collante (`position: sticky; left: 0; width: 184px; z-index: 15`) + couloirs proportionnels au temps à droite (`width: ${laneWidthPx}px`).
   * **Section Préparation** (si `visuals.preparationExpanded`, sinon 1 ligne compacte `▸ Préparation · {passages.length} passages · {placements.length} placements · Déplier`) :
     1. **Piste `Script / Passages` (`38 px`) :**
        * En-tête : boutons icône Verrouiller (`lock`/`unlock`), Œil (`eye`/`eyeOff`), nom `Script / Passages`, badge compteur.
        * Couloir : blocs positionnés à `left = (start_us / 1e6) * pxPerSec`, `width = max(24, ((end_us - start_us) / 1e6) * pxPerSec)`.
        * Distinction visuelle : illustré (bordure verte discrète + point vert) vs non illustré (hachures diagonales ambre légères).
        * Sélection remarquable (`.vt-block.selected`) au clic + `studio.seek(passage.start_us)`.
        * Si non verrouillée : glisser le corps déplace le passage, glisser les poignées gauche/droite (7 px) rogne `start_us` / `end_us`, avec aperçu fluide + ligne de snap jaune + commit `visuals.apply([{ op: 'set_passage_timing', ... }])` au `pointerup`.
        * **Dépôt direct depuis la Galerie :** glisser un candidat sur un passage affiche un contour accent et dépose directement le candidat sur ce passage (`create_placement_from_passage`) !
     2. **Piste `Voix · Waveform` (`38 px`) :**
        * En-tête : Verrouiller & Muet synchronisés avec la piste voix de `studio.activeComp` (`studio.toggleTrackField`), nom `Voix · Waveform`.
        * Couloir : affiche les clips audio voix de la chronologie active à leur vraie position temporelle avec la forme d'onde HD SVG `<path d={buildWaveformPath(peaks, 30)} />` (via `requestAudioWaveform` de `../timeline/timelineMediaVisuals`).
     3. **Piste `Visuels · Recherche` (`42 px`) :**
        * En-tête : Verrouiller, Œil, nom `Visuels · Recherche`, compteur `{placements.length}`.
        * Couloir : zone de dépôt HTML5 active pour `application/x-tc-visual-candidate` (affiche un fantôme `.vt-drop-ghost` à l'emplacement temporel survolé ; au drop, si la position tombe dans un passage, appelle `create_placement_from_passage`, sinon `create_free_placement` à `dropUs` !).
        * Blocs de placements positionnés à `(start_us, end_us)` avec :
          * **vignette réelle** (`background-image` ou `<img>` mini sur le bord gauche),
          * nom du candidat,
          * pastille d'état (`PROPOSÉ` ambre, `VALIDÉ` vert, `RÉSERVÉ` gris),
          * sélection **remarquable** (double anneau + poignées In/Out blanches visibles),
          * glisser corps = déplacer (`set_placement_bounds`) avec snap magnétique et pilule flottante `Δ +0.xxx s` ; glisser bords 7 px = rogner (`set_placement_bounds` + `source_in_us`),
          * **menu contextuel clic droit** : `Valider ce placement`, `Mettre en réserve`, `Scinder au curseur`, `Transférer vers « {targetTrackName} »`, `Supprimer ce placement`.
   * **Section Pistes du montage actif (sous les pistes de préparation, sur la MÊME échelle temporelle !) :**
     * Pour chaque piste visible de `comp.tracks` (`36 px` de haut) :
       * En-tête : nom de la piste, badge `CIBLE` discret si `track.track_id === visuals.targetTrackId`, clic sur l'en-tête sélectionne cette piste comme `visuals.targetTrackId`, boutons icône Verrouiller / Œil / Muet (`studio.toggleTrackField`).
       * Couloir : affiche tous les clips réels de `studio.allClips` sur cette piste (`video`, `image`, `text`, `audio`, `graphic`, `quiz`) avec leur couleur de famille (`.tl-clip`), vignette image/vidéo ou waveform audio, sélection remarquable (`.selected` synchronisée avec `studio.selectedClipIds`, vidant `visuals.selectedPlacementId`), déplacement horizontal simple / rognage fin via `studio.moveOrTrimClip`, et accepte le **glisser-déposer direct** d'un candidat média local depuis la Galerie via `studio.insertMediaAsset({ sourcePath, kind, startUs: dropUs, trackId: track.track_id })` !
   * **Ligne verticale du playhead** (`.vt-playhead`) et **ligne verticale de snap** (`.vt-snap-guide`) traversant toutes les pistes.

### 4.4 Mise à jour de `StudioVisualsView.svelte`
1. Remplacer la grille fixe `grid-template-rows: 42px minmax(0,1fr) 190px` par une colonne flex :
   * En-tête `.visuals-header` (`42px`),
   * Corps central `.visuals-columns` (`flex: 1 1 auto; min-height: 0;`),
   * Poignée redimensionnable `.row-resizer` (double-clic réinitialise la hauteur),
   * Conteneur `.visuals-timeline-wrap` (`height: ${timelineHeight}px; flex: 0 0 auto;`) contenant `<VisualsTimeline />`.
2. Rendre chaque `.candidate-card` draggable :
   ```svelte
   draggable="true"
   ondragstart={(e) => {
     if (!e.dataTransfer) return;
     e.dataTransfer.effectAllowed = 'copy';
     e.dataTransfer.setData(
       'application/x-tc-visual-candidate',
       JSON.stringify({
         candidateId: candidate.candidate_id,
         label: candidate.label,
         kind: candidate.kind,
         localPath: candidateMediaPath(candidate),
       }),
     );
   }}
   ```
   et ajouter `draggable="false"` sur les `<img>` et `<video>` internes à `.candidate-card`.
3. Remplacer le `'track-v1'` codé en dur dans l'inspecteur droit (`Transférer vers le montage`) par `visuals.targetTrackId || resolveDefaultTransferTrackId(studio.activeComp)`.
4. Renforcer la surbrillance de `.candidate-card.selected` et `.passage-row.selected` (bordure `2px solid var(--accent)`, halo `0 0 0 3px color-mix(in srgb, var(--accent) 26%, transparent)`).
5. Ajouter dans l'inspecteur droit un bouton `Supprimer ce placement` à côté de `Valider ce placement` et `Transférer vers le montage` lorsqu'un placement est sélectionné.

---

## 5. Vérifications obligatoires à exécuter par l'agent local

Exécuter dans l'ordre et consigner tous les résultats exacts (codes retour, tailles des fichiers) dans `native/track-content-desktop/docs/timeline-evolution/LOT-T5-REPORT.md` :

1. **Vérification Svelte / TypeScript :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   Attendu : **0 erreur**.
2. **Build complet UI v2 (`dist/index.html` synchronisé) :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
   Attendu : **code 0**, `resources/ui-v2/dist/index.html` mis à jour.
3. **Vérification Rust (`include_str!` du nouveau `dist/index.html`) :**
   ```powershell
   cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
   ```
   Attendu : **0 erreur, 0 warning**.
4. **Contrôle du budget de modularité :**
   Reporter dans `LOT-T5-REPORT.md` la taille en octets de tous les fichiers créés ou modifiés (chaque fichier UI v2 strictement **< 45 Ko**).
