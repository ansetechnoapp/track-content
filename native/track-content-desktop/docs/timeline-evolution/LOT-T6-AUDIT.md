# Audit Architecte — Lot T6 (Barre d'outils Timeline unifiée 100 % Icônes + Infobulles)

- **Date :** 2026-12-07
- **Implémentation locale auditée :** 11 fichiers UI v2 + `LOT-T6-REPORT.md` (`pnpm check` : code 0 / 0 erreur, `pnpm build` : code 0 / 33.39s, tous les fichiers < 45 Ko, 0 mojibake `ðŸ`).
- **Verdict :** Base T6 très propre et conforme sur l'architecture 3 zones, les 10 icônes, le slider logarithmique et la suppression des boutons texte. L'audit ligne par ligne a toutefois relevé **6 défauts résiduels** (dont **1 bug fonctionnel bloquant** sur la scission de passage en mode Lame dans `TextAudioTimeline.svelte` et **1 défaut visuel** de séparateur orphelin sur Montage/Comparaison/Frame/Texte).

> **Optimisation de flux :** Ces 6 correctifs chirurgicaux touchent presque exactement les mêmes fichiers que le **Lot T7**. Ils sont donc intégrés en **Section 1 de `LOT-T7-SPEC.md`** pour être appliqués en une seule passe avec l'uniformisation géométrique complète.

---

## Inventaire des 6 défauts détectés à l'audit T6

1. **Bug fonctionnel (Critique) — Scission de passage en mode Lame cassée (`TextAudioTimeline.svelte`) :**
   - En mode Lame (`studio.toolMode === 'split'`), le clic sur `.tt-passage` appelle `studio.seek(clickedUs)` puis `selectTimelinePassage(passage)`, qui exécute immédiatement `textAudio.seek(passage.start_us)` et écrase `studio.playheadUs` avant `splitSelectedPassage()`. La scission échoue donc systématiquement (`playheadUs === start_us`).
   - Par ailleurs, `startClipDrag` sur `.tt-clip` ne retourne pas tôt quand `studio.toolMode === 'split'`, déclenchant un drag parasite avant le `onclick` de coupe.
   - Une règle CSS morte `.tt-pill.has-selection` subsiste dans `<style>`.

2. **Bug visuel (Majeur) — Séparateur `.tl-tool-sep` orphelin quand l'îlot contextuel est vide (`TimelineToolbar.svelte`, `TextAudioTimeline.svelte`, `UnifiedTimelineToolbar.svelte`) :**
   - `TimelineToolbar.svelte` et `TextAudioTimeline.svelte` passent toujours un `{#snippet contextualIsland()}` même quand `rhythmView` est faux ou qu'aucun élément n'est sélectionné. `{#if contextualIsland}` dans `UnifiedTimelineToolbar.svelte` est donc toujours vrai et affiche un trait vertical orphelin.
   - De plus, dans `TimelineToolbar.svelte`, le bouton `rhythmView` inverse `studio.shareSelectionEnabled` directement au lieu d'appeler `studio.toggleShareSelection()` (qui réinitialise aussi `linkPendingClipId`) et omet `disabled={!comp}`.

3. **Bug de placement infobulle près du bord droit (`tooltip.ts`) :**
   - `positionTooltip` mesure `el.getBoundingClientRect()` sans réinitialiser `el.style.left = '0px'; el.style.top = '0px';` au préalable. Si l'infobulle précédente était collée près du bord droit (ex. bouton `Ajuster`), la nouvelle infobulle se retrouve contrainte à la largeur résiduelle et se replie sur plusieurs lignes lors de sa mesure, faussant `width` et `height`.
   - Dans `onPointerEnter`, `const data = current` capturait une référence figée avant le `setTimeout(160)` au lieu de relire `current` au déclenchement.

4. **Retour utilisateur absent sur bascule micro par défaut (`UnifiedTimelineToolbar.svelte`) :**
   - `defaultMicToggle()` n'émet plus le toast `app.notify('info', 'Micro voix off activé / basculé.')` en cas de succès.

5. **Poignées de rognage/fondu actives en mode Lame & import mort (`AudioTimeline.svelte`) :**
   - En mode Lame (`studio.toolMode === 'split'`), cliquer près des bords d'un clip audio intercepte le clic dans `.handle.left` / `.handle.right` / `.fade-handle` (`startDrag`) au lieu de laisser couper le clip.
   - L'import `formatClock` n'est plus utilisé dans `AudioTimeline.svelte`.

6. **Polissage mode Lame, shadowing et reset scroll (`VisualsTimeline.svelte`) :**
   - `{@const targetTrackName = ...}` dans le snippet `contextualIsland` masque inutilement le `$derived` `targetTrackName` déjà déclaré en haut du script.
   - En mode Lame, les clics sur placements/clips ne passent pas par `snap()`, `startPassageDrag` démarre un drag au lieu d'ignorer, et `fitZoom()` ne remet pas `scrollEl.scrollLeft = 0` + `syncRulerScroll()`.
