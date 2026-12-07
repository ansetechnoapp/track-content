# Compte-rendu d'implémentation — Lot T7 : Correctifs Post-Audit T6 & Uniformisation Géométrique Complète des Timelines

## 1. Inventaire des fichiers créés / modifiés & Budget `< 45 Ko` (`46 080` octets)

| Fichier | Action | Taille (octets) | Statut `< 45 Ko` |
|---|---|---:|---|
| `src/components/studio/timeline/UnifiedTimelineRuler.svelte` | Créé | 4 528 | ✅ OK |
| `src/lib/tooltip.ts` | Modifié | 5 335 | ✅ OK |
| `src/components/studio/timeline/timelineHelpers.ts` | Modifié | 10 188 | ✅ OK |
| `src/components/studio/timeline/UnifiedTimelineToolbar.svelte` | Modifié | 11 462 | ✅ OK |
| `src/components/studio/timeline/TimelineToolbar.svelte` | Modifié | 1 725 | ✅ OK |
| `src/components/studio/text/TextAudioTimeline.svelte` | Modifié | 24 489 | ✅ OK |
| `src/components/studio/audio/AudioTimeline.svelte` | Modifié | 39 145 | ✅ OK |
| `src/components/studio/visuals/VisualsTimeline.svelte` | Modifié | 37 461 | ✅ OK |
| `src/components/studio/text/StudioTextAudioView.svelte` | Modifié | 12 362 | ✅ OK |
| `src/components/studio/audio/StudioAudioView.svelte` | Modifié | 12 270 | ✅ OK |
| `src/components/studio/visuals/StudioVisualsView.svelte` | Modifié | 19 846 | ✅ OK |
| `src/styles/studio-timeline.css` | Modifié | 24 008 | ✅ OK |

> `StudioTimelineStrip.svelte` et `studio.svelte.ts` n'ont pas été modifiés, conformément à la contrainte.

---

## 2. Checklist des 6 correctifs Post-Audit T6 (`LOT-T6-AUDIT.md`)

- [x] **1. `tooltip.ts` (`positionTooltip`)** : réinitialisation `el.style.left = '0px'; el.style.top = '0px';` avant la mesure `getBoundingClientRect()`.
- [x] **2. `tooltip.ts` (`onPointerEnter`)** : relecture dynamique de `current` au déclenchement du `setTimeout(160 ms)`.
- [x] **3. `UnifiedTimelineToolbar.svelte` (`defaultMicToggle`)** : toast de confirmation `app.notify('info', 'Micro voix off activé / basculé.')` en cas de succès.
- [x] **4. `studio-timeline.css` (îlot vide)** : gardes `.tl-tool-island:empty, .tl-tool-sep:has(+ .tl-tool-island:empty) { display: none; }`.
- [x] **5. `TimelineToolbar.svelte` (`rhythmIsland`)** : snippet `rhythmIsland` au niveau supérieur passé conditionnellement via `contextualIsland={rhythmView ? rhythmIsland : undefined}`, avec `disabled={!comp}` et `studio.toggleShareSelection()`.
- [x] **6. Mode Lame (`TextAudioTimeline.svelte` & `VisualsTimeline.svelte`)** : `if (studio.toolMode === 'split') return;` dans `startClipDrag` / `startPassageDrag`, sélection + seek + split sur `.tt-passage` en mode Lame, et snap (`e.ctrlKey ? rawUs : snap(rawUs)`) dans `VisualsTimeline.svelte`.

---

## 3. Checklist d'uniformisation géométrique (Sections 2 à 4)

- [x] **`timelineHelpers.ts`** : export de `computeTimelineHeadWidth(containerWidth)` (`>= 1180 ? 220 : 172`).
- [x] **`UnifiedTimelineRuler.svelte`** : règle unique `26 px`, graduations `MM:SS.mmm` + 4 sous-graduations, marqueurs nommés `⚑`, badge survol, scrub fluide `setPointerCapture`, poignée pentagonale.
- [x] **`TextAudioTimeline.svelte`** : coque `.studio-timeline.is-fill`, `ResizeObserver` sur `rootEl` pour `--tl-head-w`, suppression du plafond `8000 px`, `<UnifiedTimelineRuler>` épinglé hors scroll vertical, en-têtes collants `.tl-headers` avec icônes `[verrou][œil][son]` à droite, clips `.tl-clip` + `.tl-clip-head` + `.tl-clip-body`, `.tl-playhead` (`z-index: 12`), grille `.tl-gridline`.
- [x] **`AudioTimeline.svelte`** : coque `.studio-timeline.is-fill`, `ResizeObserver` sur `rootEl` pour `--tl-head-w`, `<UnifiedTimelineRuler>` épinglé hors scroll vertical, scroll vertical 100 % synchronisé via `.tl-tracks-scroll` + `.tl-tracks-canvas`, `.tl-playhead` `var(--accent)` (suppression de `#e04f4f`), `use:tooltip` sur les mini-boutons d'en-têtes, masquage de `.handle` / `.fade-handle` en mode Lame, suppression de l'import `formatClock` et des anciens styles locaux.
- [x] **`VisualsTimeline.svelte`** : coque `.studio-timeline.is-fill`, `ResizeObserver` sur `rootEl` pour `--tl-head-w`, `<UnifiedTimelineRuler>` avec `snapUs`, en-têtes `.vt-head` fond `var(--bg-sidebar)` avec icônes `[verrou][œil][son]` alignées à droite, `.tl-playhead` (`z-index: 12`) sous `.vt-head` (`z-index: 15`), clips montage `.vt-block.tl-clip` avec `.tl-clip-head`, `.tl-clip-thumbs` (images) et `.tl-clip-body`, grille `.tl-gridline`.
- [x] **Conteneurs parents & CSS global** : `.ta-timeline` (`StudioTextAudioView.svelte`), `.aa-timeline` (`StudioAudioView.svelte`) et `.visuals-timeline-wrap` (`StudioVisualsView.svelte`) harmonisés (`overflow: visible`, sans bordure/fond redondant).
- [x] **Vérification des constantes divergentes** : `Select-String` confirme 0 occurrence de `ROW_HEAD_WIDTH`, `HEADER_WIDTH`, `HEAD_WIDTH`, `#e04f4f`, `Math.min(8000` dans les 3 timelines ateliers.

---

## 4. Sorties exactes des vérifications

### `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
- **Code de retour :** `0`
- **Résultat :** `svelte-check found 0 errors and 80 warnings in 33 files`

### `pnpm --dir native/track-content-desktop/resources/ui-v2 build`
- **Code de retour :** `0`
- **Durée de build :** `37.20s`
- **Sortie :** `dist/index.html` autonome généré (`dist/index.html 0.45 kB`, `dist/assets/index-CxXGgNPD.css 253.46 kB`, `dist/assets/index-6fgFZd9i.js 1,127.78 kB`, `[ui-v2] index.html autonome (1 script(s) inliné(s))`).

---

## 5. Revalidation post-audit T7

### Correctifs chirurgicaux appliqués (`LOT-T7-AUDIT.md`)
- [x] **Correctif 1 (`studio-timeline.css`)** : ajout de `border: none;` sur `.tl-clip`, ajout des classes partagées `.tl-track-name`, `.tl-track-actions`, `.tl-track-actions .icon-btn`, et extension de `.split-mode` aux `.tl-clip` et `.tt-passage`.
- [x] **Correctif 2 (`TextAudioTimeline.svelte`)** : `min-height: 30px;` sur `.tt-passages-head` et `min-height: 28px;` sur `.tt-new-track-head`, ajout de la classe `tl-clip-handle` sur les poignées de rognage, ajout de `target.scrollLeft` dans `onDrop`, suppression de `formatClock` et `startSeek`.
- [x] **Correctif 3 (`AudioTimeline.svelte`)** : déclaration de `fps`, `totalSecs`, `lanesViewportWidth` avant `contentWidth`, alignement de `contentWidth` sur `lanesViewportWidth` et `totalSecs`, utilisation de `lanesViewportWidth` dans `fitZoom()`, passage de `{fps}` à `<UnifiedTimelineToolbar>`.
- [x] **Correctif 4 (`VisualsTimeline.svelte`)** : alignement de `laneWidthPx` sur `totalSecs`, `snapGuideUs = null;` après coupe Lame dans `startPlacementDrag` et `startClipDrag`, déplacement de `padding: 0 6px;` vers `.vt-block:not(.tl-clip)`, et zébrage `.vt-lane.is-even` aligné sur `color-mix(in srgb, var(--text-primary) 2.5%, transparent)`.

### Tailles des fichiers modifiés (`< 45 Ko` / `46 080` octets)
| Fichier | Taille (octets) | Statut |
|---|---:|---|
| `src/styles/studio-timeline.css` | 24 384 | ✅ OK |
| `src/components/studio/text/TextAudioTimeline.svelte` | 24 093 | ✅ OK |
| `src/components/studio/audio/AudioTimeline.svelte` | 38 107 | ✅ OK |
| `src/components/studio/visuals/VisualsTimeline.svelte` | 37 492 | ✅ OK |

### Vérifications finales
- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **code 0** (`svelte-check found 0 errors and 80 warnings in 33 files`).
- `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **code 0**, `40.31s`, `dist/index.html` régénéré (`dist/index.html 0.45 kB`, `dist/assets/index-j7ynym4l.css 253.78 kB`, `dist/assets/index-BEehU3Mo.js 1,127.79 kB`).
