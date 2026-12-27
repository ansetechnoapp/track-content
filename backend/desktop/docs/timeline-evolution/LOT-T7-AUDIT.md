# Audit Architecte & Correctifs Chirurgicaux — Lot T7 (Uniformisation Géométrique des Timelines)

- **Date :** 2026-12-07
- **Implémentation locale auditée :** 12 fichiers UI v2 + `LOT-T7-REPORT.md` (`pnpm check` : code 0 / 0 erreur, `pnpm build` : code 0 / 37.20s, tous les fichiers < 45 Ko, 0 constante divergente).
- **Verdict :** Les 6 correctifs post-audit T6, `UnifiedTimelineRuler.svelte`, `computeTimelineHeadWidth` (`172 / 220 px`), le scroll synchronisé d'Audio et l'harmonisation des îlots parents sont bien en place. L'audit ligne par ligne a toutefois relevé **4 groupes de défauts visuels/layout** à corriger avant validation finale (dont un décalage vertical de 6 px dans `TextAudioTimeline.svelte`, des classes d'en-têtes `.tl-track-name`/`.tl-track-actions` non définies dans `studio-timeline.css` et un débordement horizontal fantôme de `headWidth` px dans `AudioTimeline.svelte`).

---

## Correctifs chirurgicaux à appliquer dans l'ordre

### Correctif 1 — Classes d'en-têtes partagées, bordure `.tl-clip` & curseur Lame (`native/track-content-desktop/resources/ui-v2/src/styles/studio-timeline.css`)

1. Sur `.tl-clip`, ajouter `border: none;` afin que les `<button class="tl-clip">` de `TextAudioTimeline.svelte` n'héritent pas d'une bordure native navigateur.
2. Ajouter les classes partagées utilisées par les en-têtes de `TextAudioTimeline.svelte` et `VisualsTimeline.svelte` (section Lot T7 en fin de fichier) :
   ```css
   .tl-track-name {
     flex: 1 1 auto;
     min-width: 0;
     overflow: hidden;
     text-overflow: ellipsis;
     white-space: nowrap;
   }
   .tl-track-actions {
     display: flex;
     align-items: center;
     gap: 1px;
     flex-shrink: 0;
   }
   .tl-track-actions .icon-btn {
     width: 20px;
     height: 20px;
     padding: 0;
   }
   ```
3. Étendre la règle `.split-mode` en fin de fichier pour couvrir aussi les clips `.tl-clip` et passages `.tt-passage` dans `TextAudioTimeline.svelte` :
   ```css
   .split-mode,
   .split-mode .clip,
   .split-mode .tt-clip,
   .split-mode .tl-clip,
   .split-mode .tt-passage,
   .split-mode .vt-block {
     cursor: crosshair !important;
   }
   ```

---

### Correctif 2 — Décalage vertical 6 px, poignées de rognage, drop scrollé & nettoyage (`native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte`)

1. **Alignement vertical en-têtes / pistes (Critique) :** `.tl-track-head` impose `min-height: 36px;`, ce qui force `.tt-passages-head` (`30px`) et `.tt-new-track-head` (`28px`) à `36px` et décale toutes les pistes de `6px`. Corriger dans `<style>` :
   ```css
   .tt-passages-head {
     height: 30px;
     min-height: 30px;
     font-weight: 600;
   }
   .tt-new-track-head {
     height: 28px;
     min-height: 28px;
     border-bottom: 1px dashed var(--separator);
   }
   ```
2. **Poignées de rognage sur les clips :** ajouter la classe de base `tl-clip-handle` manquante sur les deux `<span>` dans `.tl-clip` :
   ```svelte
   {#if studio.toolMode !== 'split'}
     <span class="tl-clip-handle tl-clip-handle-start" aria-hidden="true"></span>
     <span class="tl-clip-handle tl-clip-handle-end" aria-hidden="true"></span>
   {/if}
   ```
3. **Précision du drop lors d'un défilement horizontal :** dans `onDrop`, ajouter `target.scrollLeft` :
   ```ts
   const offset = Math.max(0, laneOffset(target, event.clientX) + target.scrollLeft - headWidth);
   ```
4. **Nettoyage code mort :** retirer `formatClock` de l'import `../../../lib/textAudio.svelte` et supprimer la fonction inutilisée `startSeek`.

---

### Correctif 3 — Débordement horizontal fantôme & alignement `totalSecs` (`native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte`)

1. Déclarer `fps`, `totalSecs` et `lanesViewportWidth` **avant** `contentWidth` et aligner `contentWidth` sur `totalSecs` et la largeur utile hors en-tête (`viewportWidth - headWidth`) :
   ```ts
   const fps = $derived(
     studio.activeComp && studio.activeComp.fps_den > 0
       ? studio.activeComp.fps_num / studio.activeComp.fps_den
       : 30,
   );
   const px = $derived(audio.zoomPxPerSecond);
   const durationSec = $derived(audio.durationUs / 1_000_000);
   const totalSecs = $derived(Math.max(24, Math.ceil(durationSec) + 8));
   const lanesViewportWidth = $derived(Math.max(240, viewportWidth - headWidth));
   const contentWidth = $derived(Math.max(lanesViewportWidth, Math.ceil(totalSecs * px)));
   ```
2. Dans `fitZoom()`, utiliser `lanesViewportWidth` au lieu de `viewportWidth` :
   ```ts
   function fitZoom(): void {
     const vpWidth = Math.max(240, lanesViewportWidth - 24);
     const totalSec = Math.max(5, audio.durationUs / 1_000_000);
     audio.setZoom(vpWidth / (totalSec * 40));
     if (scrollEl) {
       scrollEl.scrollLeft = 0;
       syncRulerScroll();
     }
   }
   ```
3. Passer `{fps}` directement à `<UnifiedTimelineToolbar>` (supprimer la ternaire dupliquée).

---

### Correctif 4 — Largeur règle/pistes, double padding clips, guide snap Lame & zébrage (`native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte`)

1. Aligner `laneWidthPx` sur `totalSecs` afin que la règle ne dépasse jamais la largeur du corps :
   ```ts
   const totalSecs = $derived(Math.max(24, Math.ceil(timelineEndUs / 1_000_000)));
   const laneWidthPx = $derived(Math.max(820, Math.ceil(totalSecs * pxPerSec)));
   ```
2. Dans `startPlacementDrag` et `startClipDrag`, réinitialiser `snapGuideUs = null;` juste après `const clickedUs = e.ctrlKey ? rawUs : snap(rawUs);` afin que le guide jaune ne reste pas figé après une coupe Lame.
3. Dans `<style>` :
   * Déplacer `padding: 0 6px;` hors de `.vt-block` vers `.vt-block:not(.tl-clip)` (évite un double padding horizontal sur `.tl-clip-body`).
   * Remplacer `.vt-lane.is-even { background: color-mix(in srgb, var(--bg-surface) 38%, transparent); }` par `.vt-lane.is-even { background: color-mix(in srgb, var(--text-primary) 2.5%, transparent); }` pour un contraste de zébrage strictement identique à Montage et Texte.

---

## Vérifications finales obligatoires

Exécuter dans l'ordre et ajouter une section **`## 5. Revalidation post-audit T7`** dans `native/track-content-desktop/docs/timeline-evolution/LOT-T7-REPORT.md` :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (0 erreur)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**, `resources/ui-v2/dist/index.html` régénéré.
3. Vérifier que tous les fichiers modifiés restent **< 46 080 octets (< 45 Ko)**.
