# LOT-S2-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Post-S2

Date : 2026-12-09  
Périmètre audité : **21 fichiers** (rapport `LOT-S2-REPORT.md` + 1 fichier Rust + 19 fichiers UI v2)  
Verdict : **ARCHITECTURE S2 PROPRE ET 6/6 PORTES AU VERT, MAIS 5 CORRECTIFS CHIRURGICAUX REQUIS AVANT VALIDATION S2** (1 fuite de listener + perte de style inline au drag dans `TextAudioTimeline.svelte`, 2 oublis d'*Optimistic Drag Lock* + commit involontaire sur `pointercancel`/`blur` dans `VisualsTimeline.svelte` & `AudioTimeline.svelte`, 1 oubli de vérification `compositionRevision` dans `codeArtefactsStore.svelte.ts`, 1 désynchronisation de bornes zoom dans `StudioTimelineStrip.svelte`, et passage de `state.svelte.ts` sous l'objectif ≤ 32 Ko).

---

## Correctif 1 (BLOQUANT Drag / Listener Leak) — `TextAudioTimeline.svelte`

**Problèmes détectés dans `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` (`startClipDrag`) :**
1. Le listener `pointerup` est enregistré avec une fonction anonyme `() => { onUp(); finishClipDrag(); }`, mais `finishClipDrag` tente de retirer `finishClipDrag` et `onUp` tente de retirer `onUp`. Si `pointercancel` ou `blur` survient pendant un drag, la fonction anonyme reste attachée à `window` et déclenche une mutation involontaire au clic suivant.
2. Sur un `pointerup` normal, `finishClipDrag()` exécute `element.style.left = ''; element.style.width = '';`, ce qui efface le `style="left:...; width:...;"` géré par Svelte et fait sauter visuellement le clip à `left: 0` jusqu'au retour de l'RPC.

**Correction exacte :**
Remplacer les blocs `onUp` / `finishClipDrag` / `window.addEventListener(...)` dans `startClipDrag` par une paire de gestionnaires nommés `onPointerUp` / `onCancel` :
```ts
const cleanup = () => {
  window.removeEventListener('pointermove', onMove);
  window.removeEventListener('pointerup', onPointerUp);
  window.removeEventListener('pointercancel', onCancel);
  window.removeEventListener('blur', onCancel);
  studio.setTimelineDragActive(false);
  element.style.cursor = '';
};
const onCancel = () => {
  cleanup();
  element.style.left = `${(originalStart / 1_000_000) * pxPerSecond}px`;
  element.style.width = `${Math.max(16, (originalDuration / 1_000_000) * pxPerSecond)}px`;
};
const onPointerUp = () => {
  cleanup();
  if (nextStart === originalStart && nextDuration === originalDuration) return;
  void studio.moveOrTrimClip(item.clipId, {
    startUs: Math.round(nextStart),
    durationUs: Math.round(nextDuration),
  });
};
window.addEventListener('pointermove', onMove);
window.addEventListener('pointerup', onPointerUp);
window.addEventListener('pointercancel', onCancel);
window.addEventListener('blur', onCancel);
```

---

## Correctif 2 (BLOQUANT *Optimistic Drag Lock* & Annulation `pointercancel`/`blur`) — `VisualsTimeline.svelte` & `AudioTimeline.svelte`

**Problèmes détectés :**
1. Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` :
   - `startPlacementDrag` et `startClipDrag` n'appellent pas `studio.setTimelineDragActive(true)` (seul `startPassageDrag` le fait).
   - `<svelte:window onpointercancel={handleWindowUp} onblur={handleWindowUp} />` committe le drag en cours au lieu de l'annuler.
2. Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte` :
   - `startEnvelopeDrag` appelle `studio.setTimelineDragActive(true)` deux fois.
   - `startDrag` et `startEnvelopeDrag` branchent `finishDrag` / `finishEnvDrag` sur `pointercancel` et `blur`, ce qui committe un drag interrompu au lieu de l'annuler.

**Correction exacte :**
1. Dans `VisualsTimeline.svelte` :
   - Ajouter `studio.setTimelineDragActive(true);` dans `startPlacementDrag` (après la branche `split`) et dans `startClipDrag` (après la branche `split`).
   - Ajouter `function handleWindowCancel(): void { snapGuideUs = null; dragging = null; studio.setTimelineDragActive(false); }` et brancher `onpointercancel={handleWindowCancel}` et `onblur={handleWindowCancel}` sur `<svelte:window>`.
2. Dans `AudioTimeline.svelte` :
   - Supprimer le doublon `studio.setTimelineDragActive(true);` dans `startEnvelopeDrag`.
   - Dans `startDrag` et `startEnvelopeDrag`, séparer `onPointerUp` (détache les 4 listeners, `setTimelineDragActive(false)` et committe) et `onCancel` (détache les 4 listeners, `setTimelineDragActive(false)` et remet `drag = null` / `envelopeDrag = null` sans appeler `audio.updateClip`), puis brancher `onCancel` sur `pointercancel` et `blur`.

---

## Correctif 3 (HAUT — Invalidation cache par `compositionRevision`) — `codeArtefactsStore.svelte.ts`, `visualsStore.svelte.ts` & `frameReviewStore.svelte.ts`

**Problèmes détectés :**
1. Dans `native/track-content-desktop/resources/ui-v2/src/lib/codeArtefactsStore.svelte.ts` :
   - `activateProject()` vérifie `Date.now() - cached.scannedAt >= CACHE_FRESH_MS` (aux deux branches `sameProject` et `if (cached)`) mais **oublie** de vérifier `cached.compositionRevision !== currentRev`.
   - Dans le `setTimeout` de `prefetchProject()`, le second test `if (latest && Date.now() - latest.scannedAt < CACHE_FRESH_MS) return;` oublie aussi `latest.compositionRevision === (studio.activeComp?.revision ?? -1)`.
2. Dans `visualsStore.svelte.ts` et `frameReviewStore.svelte.ts` :
   - Lorsqu'un événement `studio.composition.updated` arrive avec un `msg.projectId`, invalider systématiquement les entrées de `this.cache` correspondant à `msg.projectId` (même si le projet n'est pas le projet actif au moment de l'événement), et ne déclencher le rechargement immédiat que si `(!msg.projectId || msg.projectId === app.activeProject.projectId)` et la vue correspondante est ouverte. Utiliser le séparateur exact `\`${msg.projectId}::\`` dans `visualsStore.svelte.ts`.

**Correction exacte :**
1. Dans `codeArtefactsStore.svelte.ts` :
   - Ajouter `const currentRev = studio.activeComp?.revision ?? -1;` dans `activateProject()` et revalider si `!cached || cached.compositionRevision !== currentRev || Date.now() - cached.scannedAt >= CACHE_FRESH_MS`.
   - Dans le `setTimeout` de `prefetchProject()`, vérifier `if (latest && latest.compositionRevision === (studio.activeComp?.revision ?? -1) && Date.now() - latest.scannedAt < CACHE_FRESH_MS) return;`.
2. Dans `visualsStore.svelte.ts` et `frameReviewStore.svelte.ts` : sortir la boucle d'invalidation de `this.cache` hors du test `msg.projectId === app.activeProject.projectId`, et utiliser `k.startsWith(\`${msg.projectId}::\`)`.

---

## Correctif 4 (MOYEN — Cohérence des bornes zoom SSOT) — `StudioTimelineStrip.svelte`

**Problème détecté :**
`StudioTimelineStrip.svelte` conserve `MIN_PX_PER_SEC = 1` et `MAX_PX_PER_SEC = 1200` alors que `timelineViewport` borne `[2, 600]`. Zoomer au-delà de `600` désynchronise la variable locale `pxPerSec` (800) de `timelineViewport.pxPerSec` (600).

**Correction exacte :**
Dans `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` :
- Importer `TIMELINE_MIN_PX_PER_SEC` et `TIMELINE_MAX_PX_PER_SEC` depuis `../../lib/studio/timelineViewport.svelte`.
- Remplacer `const MIN_PX_PER_SEC = 1; const MAX_PX_PER_SEC = 1200;` par :
  ```ts
  const MIN_PX_PER_SEC = TIMELINE_MIN_PX_PER_SEC;
  const MAX_PX_PER_SEC = TIMELINE_MAX_PX_PER_SEC;
  ```
- Dans le 2e `$effect` :
  ```ts
  $effect(() => {
    if (pxPerSec !== lastSyncedPxPerSec) {
      const clamped = timelineViewport.setPxPerSec(pxPerSec);
      lastSyncedPxPerSec = clamped;
      if (pxPerSec !== clamped) pxPerSec = clamped;
    }
  });
  ```

---

## Correctif 5 (MOYEN — Budget `state.svelte.ts` ≤ 32 Ko & jeton CSS `MotionScreen.svelte`)

1. Dans `native/track-content-desktop/resources/ui-v2/src/lib/state/shellActions.ts` & `state.svelte.ts` :
   - Déplacer `toggleStudioViewAction`, `resetStudioViewsAction`, `loadDossierListAction`, `loadDossierAction`, `setAppearanceAction`, `setDensityAction`, `setBrowserRestoreTabsAction` et `resetLayoutAction` dans `shellActions.ts` (API publique `app.*` 100 % inchangée), afin de ramener `state.svelte.ts` **strictement ≤ 32 000 octets** (cible ~29–30 Ko).
2. Dans `native/track-content-desktop/resources/ui-v2/src/components/motion/MotionScreen.svelte` :
   - Remplacer `color:var(--status-error,#ffaaa5); background:color-mix(in srgb,var(--status-error,#ff7068) 10%,var(--bg-panel));` sur `.motion-error` par `color:var(--error); background:color-mix(in srgb,var(--error) 12%,var(--bg-panel));`.

---

## Portes de revalidation obligatoires (séquentielles — TOUTES à code retour 0)

Consigner tous les résultats dans une section `## 4. Revalidation post-audit S2` de `native/track-content-desktop/docs/agent-first-evolution/LOT-S2-REPORT.md` :
1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` -> **code 0 (0 erreur)**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` -> **code 0 (`dist/index.html` régénéré)**
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` -> **code 0**
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` -> **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` -> **code 0 (0 failed)**
6. Contrôle modularité : **`state.svelte.ts` ≤ 32 000 octets**, **0 fichier UI v2 > 46 080 octets**, **0 fichier `.rs` > 204 800 octets**.
