# Compte-rendu d'implémentation — Lot T6 : Barre d'outils Timeline unifiée 100 % Icônes + Infobulles & Corrections fonctionnelles

## 1. Inventaire des fichiers créés / modifiés & Budget `< 45 Ko` (`46 080` octets)

| Fichier | Action | Taille (octets) | Statut `< 45 Ko` |
|---|---|---:|---|
| `src/lib/tooltip.ts` | Créé | 5 296 | ✅ OK |
| `src/components/studio/timeline/UnifiedTimelineToolbar.svelte` | Créé | 11 397 | ✅ OK |
| `src/components/Icon.svelte` | Modifié | 14 162 | ✅ OK |
| `src/styles/studio-timeline.css` | Modifié | 23 794 | ✅ OK |
| `src/components/studio/timeline/TimelineToolbar.svelte` | Modifié | 1 818 | ✅ OK |
| `src/components/studio/timeline/TimelineChronologiesBar.svelte` | Modifié | 2 746 | ✅ OK |
| `src/components/studio/timeline/TimelineWorkAreaBar.svelte` | Modifié | 7 930 | ✅ OK |
| `src/components/studio/text/TextAudioTimeline.svelte` | Modifié | 23 681 | ✅ OK |
| `src/components/studio/audio/AudioTimeline.svelte` | Modifié | 37 840 | ✅ OK |
| `src/components/studio/visuals/VisualsTimeline.svelte` | Modifié | 38 038 | ✅ OK |
| `src/components/studio/StudioComparisonView.svelte` | Modifié | 5 472 | ✅ OK |

> `StudioTimelineStrip.svelte` et `studio.svelte.ts` n'ont pas été modifiés, conformément à la contrainte.

---

## 2. Checklist point par point (Sections 1 à 5)

- **Section 1 (`Icon.svelte`)** :
  - [x] 10 tracés statiques ajoutés dans `PATHS` (`razor`, `splitPlayhead`, `mainTrackMagnet`, `previewAxis`, `ducking`, `monoAudio`, `rowDensity`, `transferTrack`, `film`, `flask`).
  - [x] Aucune icône existante modifiée ou supprimée.
- **Section 2 (`tooltip.ts`)** :
  - [x] Singleton `.tc-tooltip` (`role="tooltip"`) monté dans `document.body` (`position: fixed; z-index: 9999; pointer-events: none;`).
  - [x] Construction DOM sécurisée via `document.createElement` + `textContent` (aucun `innerHTML`).
  - [x] Suppression de `title` natif et mise à jour de `aria-label`.
  - [x] Délai `160 ms` sur `pointerenter`, `0 ms` sur `focusin` (`:focus-visible`), masquage immédiat sur `pointerleave` / `focusout` / `pointerdown` / `click` / `scroll` / `blur` / `Escape`, rafraîchissement en direct sur `update()`.
  - [x] Positionnement intelligent au-dessus / en dessous avec clamping horizontal `[8, window.innerWidth - tipRect.width - 8]`.
- **Section 3 (`UnifiedTimelineToolbar.svelte`)** :
  - [x] Props exactes conformes à la spécification.
  - [x] Structure 3 zones 100 % icônes + infobulles `use:tooltip` (Zone 1 gauche fixe, Zone 2 îlot contextuel optionnel, Zone 3 droite fixe avec timecode compact et slider logarithmique `0..1000`).
  - [x] Suppression du bouton `+ Chronologie` de la toolbar.
- **Section 4 (Adoption & Corrections)** :
  - [x] `TimelineToolbar.svelte` : signature `$props()` conservée, délégation complète à `<UnifiedTimelineToolbar>`, îlot `shareSelection` conditionnel à `rhythmView`.
  - [x] `TimelineChronologiesBar.svelte` : infobulles `use:tooltip` sur `.tl-chrono-add` et sur le déclencheur `≡` de l'onglet actif.
  - [x] `TextAudioTimeline.svelte` : remplacement de `.tt-toolbar` par `<UnifiedTimelineToolbar>`, suppression de `propagateDelete` bogué, vrai `fitZoom()`, îlot contextuel conditionnel, branchement de l'outil Lame (`studio.toolMode === 'split'`) sur `.tt-clip` et `.tt-passage`, classe `.split-mode` sur `.tt-scroll`, nettoyage CSS.
  - [x] `AudioTimeline.svelte` : remplacement de `.tl-toolbar` par `<UnifiedTimelineToolbar>`, suppression de `switchToChronology()`, correction de `Couper` (`studio.splitAtPlayhead()`), vrai `fitZoom()`, îlot contextuel 100 % icônes (`ducking`, `monoAudio`, `rowDensity`, `.tl-meter-pill`), unification aimant (`studio.autoSnap`), branchement outil Lame sur `.clip`, classe `.split-mode` sur `.tl-scroll`, nettoyage CSS.
  - [x] `VisualsTimeline.svelte` : remplacement de `.vt-toolbar` par `<UnifiedTimelineToolbar>`, îlot contextuel (`layers`, `.tl-context-select`, `transferTrack` + compteur), unification aimant (`studio.autoSnap`), branchement outil Lame sur `startPlacementDrag` et `startClipDrag`, classe `.split-mode` sur `.vt-scroll`, nettoyage CSS.
  - [x] `TimelineWorkAreaBar.svelte` & `StudioComparisonView.svelte` : remplacement des emojis/mojibake par des `<Icon>` propres + `use:tooltip` sur le bouton de fermeture de zone. Vérifié par `Select-String` (`ðŸ` : 0 occurrence).
- **Section 5 (`studio-timeline.css`)** :
  - [x] Styles unifiés ajoutés en fin de fichier (`.tl-toolbar`, `.tl-tool-btn.icon-only`, `.tl-tool-btn.recording`, `.tl-tool-btn.accent-pill`, `.tl-tool-count`, `.tl-tool-island`, `.tl-tool-right`, `.tl-tc`, `.tl-zoom-slider`, `.tl-context-pill`, `.tl-context-select`, `.tl-meter-pill`, `.tc-tooltip`, `.split-mode`).

---

## 3. Sorties exactes des vérifications

### `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
- **Code de retour :** `0`
- **Résultat :** `svelte-check found 0 errors and 79 warnings in 33 files`

### `pnpm --dir native/track-content-desktop/resources/ui-v2 build`
- **Code de retour :** `0`
- **Durée de build :** `33.39s`
- **Sortie :** `dist/index.html` autonome généré (`dist/index.html 0.45 kB`, `dist/assets/index-DBICxq5p.css 258.15 kB`, `dist/assets/index-CKLXN-9P.js 1,121.16 kB`, `[ui-v2] index.html autonome (1 script(s) inliné(s))`).
