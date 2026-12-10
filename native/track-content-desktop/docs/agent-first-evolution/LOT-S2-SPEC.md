# LOT-S2-SPEC — SSOT Timelines, Invalidation par Révision, Modularité `state.svelte.ts` & Parcours Production / Motion

Date : 2026-12-09  
Dépendances : **Lot S1 validé** (6/6 portes code 0, 1 282 tests PASS, 0 warning Clippy `--all-targets`)  
Note importante : Les 4 correctifs d'audit M4 sont **déjà appliqués et validés** (`LOT-M4-REPORT.md` §4, 21/21 tests `studio_motion_ops`) — ne PAS retoucher `studio_motion_ops.rs` ni `MotionSuperpowersCard.svelte`.

Objectif du Lot S2 :
1. **Modulariser `state.svelte.ts`** (actuellement 43 159 o, proche du plafond 46 080 o) en extrayant deux helpers dédiés (`state/shellPushHandlers.ts` et `state/shellActions.ts`) sans changer aucune API publique `app.*`.
2. **Unifier le viewport des 4 timelines (SSOT)** via un store dédié `lib/studio/timelineViewport.svelte.ts` (`pxPerSec` + `scrollLeft` partagés entre Montage/Motion, Audio, Texte et Visuels) + généraliser l'***Optimistic Drag Lock*** (`studio.setTimelineDragActive`), le nettoyage `pointercancel`/`blur` et le dépôt OS sur `AudioTimeline.svelte`.
3. **Passer les 3 vues annexes à l'invalidation temps réel par `composition.revision`** (`visualsStore.svelte.ts`, `frameReviewStore.svelte.ts`, `codeArtefactsStore.svelte.ts`) afin que toute mutation UI v2 ou CLI (`studio.composition.updated`) rafraîchisse sans jamais afficher de cache périmé.
4. **Fermer le parcours `Production → Scripts agents → Studio`** (passerelles d'action dans `ProductionPlanStep.svelte` / `ProductionReviewStep.svelte`, navigation synchronisée dans `scripts.svelte.ts`, correction `openProjectsSidebar()`, et jetons `tokens.css` propres).
5. **Clarifier la taxonomie visuelle** : **4 phases** dans la Sidebar Studio (`Préparer`, `Monter & Animer`, `Contrôler`, `Nettoyer`) et distinction explicite **Bibliothèque Motion** (`motion`) vs **Motion & Vector** (`editing_studio` → `timeline`).

---

## 0. Inventaire exact des fichiers

### Nouveaux fichiers UI v2 à créer (tous < 12 Ko)
1. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` *(gestionnaire extrait des événements push WebSocket pour `AppState`)*
2. `native/track-content-desktop/resources/ui-v2/src/lib/state/shellActions.ts` *(actions async RPC Projets / Médias / Réglages / Drive / Création extraites de `AppState`)*
3. `native/track-content-desktop/resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts` *(SSOT `pxPerSec` + `scrollLeft` partagé entre les 4 timelines du Studio)*

### Fichier Rust existant à modifier (1 seul fichier)
1. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(enregistrer les 3 nouveaux fichiers UI v2 S2 dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present`)*

### Fichiers UI v2 existants à modifier
1. `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` *(déléguer vers `shellPushHandlers.ts` et `shellActions.ts` → cible **≤ 32 Ko**)*
2. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(brancher `timelineViewport.pxPerSec` et `scrollLeft` ; **rester strictement ≤ 43 Ko**)*
3. `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte` *(brancher `timelineViewport` + `studio.setTimelineDragActive` + cleanup `pointercancel`/`blur` + dépôt OS audio `studio.importDroppedFiles` ; **rester strictement ≤ 41 Ko**)*
4. `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` *(brancher `timelineViewport` + `studio.setTimelineDragActive` + cleanup `pointercancel`/`blur` ; **rester strictement ≤ 27 Ko**)*
5. `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` *(brancher `timelineViewport` + `studio.setTimelineDragActive` ; **rester strictement ≤ 40 Ko**)*
6. `native/track-content-desktop/resources/ui-v2/src/lib/visualsStore.svelte.ts` *(invalidation temps réel par `composition.revision` + écoute `studio.composition.updated`)*
7. `native/track-content-desktop/resources/ui-v2/src/lib/frameReviewStore.svelte.ts` *(invalidation temps réel par `composition.revision` + écoute `studio.composition.updated`)*
8. `native/track-content-desktop/resources/ui-v2/src/lib/codeArtefactsStore.svelte.ts` *(invalidation temps réel par `composition.revision` + écoute `studio.composition.updated`)*
9. `native/track-content-desktop/resources/ui-v2/src/lib/scripts.svelte.ts` *(remplacer `app.screen = 'agent_scripts'` par `app.openScreen('agent_scripts')` + helper `openForActiveProject(scriptId?)`)*
10. `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionScreen.svelte` *(corriger `openProjectsSelector()` → `app.openProjectsSidebar()`, mettre à jour le sous-titre et aligner les jetons CSS sur `tokens.css`)*
11. `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionPlanStep.svelte` *(ajouter boutons passerelles « Ouvrir Scripts agents » et « Ouvrir dans le Studio », aligner jetons CSS sur `tokens.css`)*
12. `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionReviewStep.svelte` *(ajouter boutons passerelles « Poursuivre dans Scripts agents » et « Ouvrir dans le Studio », aligner jetons CSS sur `tokens.css`)*
13. `native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` *(ajouter `STUDIO_VIEW_PHASES`, renommer le libellé affiché de `timeline` en `'Motion & Vector'` et `SCREEN_META.motion.label` en `'Bibliothèque Motion'` — en conservant **tous les IDs internes intacts**)*
14. `native/track-content-desktop/resources/ui-v2/src/lib/activityBar.ts` *(mettre à jour le texte `workspaces.detail` vers `Bibliothèque Motion`)*
15. `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` *(grouper les 10 vues du Studio par les 4 phases de `STUDIO_VIEW_PHASES` dans le tiroir `studio` ; libellé `Bibliothèque Motion` dans `ENGINE_SCREENS`)*
16. `native/track-content-desktop/resources/ui-v2/src/components/motion/MotionScreen.svelte` *(eyebrow `'Bibliothèque réutilisable'`, titre `'Bibliothèque Motion'`, bouton header « Ouvrir Motion & Vector (Studio) », et `chooseProject()` → `app.openProjectsSidebar()`)*

### Garde-fous stricts
* **Ne PAS modifier `Cargo.toml`** (0 nouvelle dépendance).
* **Ne PAS modifier `resources/ui-v2/src/lib/studio.svelte.ts`** (44 995 o, déjà au plafond).
* **Ne PAS modifier `StudioPreviewStage.svelte`** (43 394 o).
* **Zéro `#[allow(dead_code)]` ajouté.**
* **0 fichier UI v2 > 45 Ko** (`46 080` octets) et **0 fichier `.rs` > 200 Ko** (`204 800` octets).
* **Zéro couleur codée en dur** dans les blocs CSS modifiés : utiliser les jetons de `src/styles/tokens.css` (`--bg-panel`, `--bg-surface`, `--bg-surface-hover`, `--bg-app`, `--separator`, `--text-primary`, `--text-secondary`, `--text-muted`, `--accent`, `--error`, `--warning`, `--success`).
* **Respecter les frontières d'approbation humaine :** ne jamais contourner `scripts.plan`, `write_confirmed` ni `production.decide_review`.

---

## Étape 1 — Modularisation préventive de `state.svelte.ts` (< 32 Ko)

`state.svelte.ts` mesure actuellement **43 159 octets**. Extraire deux modules purs sans modifier aucune signature publique de `AppState` / `app` :

1. **Créer `src/lib/state/shellPushHandlers.ts` (< 6 Ko) :**
   - Exporter une interface minimale `ShellPushTarget` décrivant les champs/méthodes de `AppState` utilisés dans `handlePushEvent`.
   - Exporter `applyShellPushEvent(target: ShellPushTarget, event: string, payload: unknown): void` contenant l'intégralité de la logique actuelle de `handlePushEvent` (y compris la normalisation `activeScreen ?? screen`, `activeStudioView ?? studioView`, et `item?.payload ?? item` sur `agent.messages.updated`).
2. **Créer `src/lib/state/shellActions.ts` (< 8 Ko) :**
   - Exporter les actions RPC de `AppState` prenant `target: ShellActionTarget` :
     - `activateProjectAction`, `setProjectArchivedAction`, `pickAndOpenMediaInWorkPanelAction`, `openMediaInWorkPanelAction`, `openProjectFolderAction`
     - `driveProbeAction`, `driveSyncAction`, `driveOpenAction`, `saveDriveConfigAction`
     - `previewCreateAction`, `confirmCreateAction`
3. **Alléger `src/lib/state.svelte.ts` :**
   - Déléguer `handlePushEvent` vers `applyShellPushEvent(this, event, payload)` et les méthodes RPC ci-dessus vers `shellActions.ts`.
   - Vérifier que `state.svelte.ts` redescend sous **32 000 octets** et que **tous les appelants existants (`app.*`) compilent sans changement**.

---

## Étape 2 — SSOT Timelines (`timelineViewport.svelte.ts`) + *Optimistic Drag Lock* & Drop OS Audio

### 2.1 Créer `src/lib/studio/timelineViewport.svelte.ts` (< 5 Ko)
```ts
const STORAGE_PX_KEY = 'tc_ui_v2_timeline_px_per_sec';
export const TIMELINE_MIN_PX_PER_SEC = 2;
export const TIMELINE_MAX_PX_PER_SEC = 600;
export const TIMELINE_DEFAULT_PX_PER_SEC = 48;

function readStoredPxPerSec(): number {
  try {
    const raw = Number(localStorage.getItem(STORAGE_PX_KEY));
    if (Number.isFinite(raw) && raw >= TIMELINE_MIN_PX_PER_SEC && raw <= TIMELINE_MAX_PX_PER_SEC) {
      return raw;
    }
  } catch {
    // ignore storage errors
  }
  return TIMELINE_DEFAULT_PX_PER_SEC;
}

class TimelineViewportStore {
  pxPerSec = $state<number>(readStoredPxPerSec());
  scrollLeft = $state<number>(0);

  setPxPerSec(next: number): number {
    if (!Number.isFinite(next)) return this.pxPerSec;
    const clamped = Math.max(TIMELINE_MIN_PX_PER_SEC, Math.min(TIMELINE_MAX_PX_PER_SEC, next));
    this.pxPerSec = clamped;
    try {
      localStorage.setItem(STORAGE_PX_KEY, String(Math.round(clamped * 100) / 100));
    } catch {
      // ignore storage errors
    }
    return clamped;
  }

  setScrollLeft(px: number): void {
    if (!Number.isFinite(px)) return;
    this.scrollLeft = Math.max(0, Math.round(px));
  }

  fitDuration(durationUs: number, viewportWidthPx: number): number {
    const vp = Math.max(240, viewportWidthPx - 24);
    const totalSec = Math.max(5, durationUs / 1_000_000 + 2);
    const next = this.setPxPerSec(vp / totalSec);
    this.scrollLeft = 0;
    return next;
  }
}

export const timelineViewport = new TimelineViewportStore();
```

### 2.2 Raccorder les 4 timelines à `timelineViewport`
Conserver un comportement naturel sur chaque vue tout en partageant la même échelle temporelle `pxPerSec` et le même `scrollLeft` :
1. **`StudioTimelineStrip.svelte` :**
   - Synchroniser `pxPerSec` avec `timelineViewport.pxPerSec` :
     - Remplacer l'état local `let pxPerSec = $state(48)` par une propriété liée ou un pont réactif (`let pxPerSec = $state(timelineViewport.pxPerSec)` synchronisé dans les deux sens : quand `timelineViewport.pxPerSec` change ailleurs, mettre à jour `pxPerSec`; quand `pxPerSec` change via `<TimelineToolbar bind:pxPerSec>` ou zoom, appeler `timelineViewport.setPxPerSec(pxPerSec)`).
     - Dans `syncHorizontalScroll()` : appeler `timelineViewport.setScrollLeft(tracksScrollEl.scrollLeft)`.
     - Dans un `$effect` au montage de `tracksScrollEl` : restaurer `tracksScrollEl.scrollLeft = timelineViewport.scrollLeft; syncHorizontalScroll();` une seule fois au montage (sans créer de boucle de scroll).
2. **`AudioTimeline.svelte` :**
   - Lire `const px = $derived(timelineViewport.pxPerSec);` (remplace `audio.zoomPxPerSecond`).
   - Sur `UnifiedTimelineToolbar` : `zoomValue={px}`, `zoomMin={TIMELINE_MIN_PX_PER_SEC}`, `zoomMax={TIMELINE_MAX_PX_PER_SEC}`, `zoomLabel={`${Math.round((px / 48) * 100)} %`}`, `onZoomOut={() => timelineViewport.setPxPerSec(px / 1.35)}`, `onZoomIn={() => timelineViewport.setPxPerSec(px * 1.35)}`, `onZoomChange={(next) => timelineViewport.setPxPerSec(next)}`, `onFit={fitZoom}`.
   - Dans `fitZoom()` : `timelineViewport.fitDuration(audio.durationUs, lanesViewportWidth)` puis `scrollEl.scrollLeft = 0; syncRulerScroll();`.
   - Dans `onWheel` : utiliser `timelineViewport.setPxPerSec(px * factor)` dans `flushSync`.
   - Dans `syncRulerScroll()` : appeler `timelineViewport.setScrollLeft(scrollEl.scrollLeft)` et restaurer `timelineViewport.scrollLeft` au montage de `scrollEl`.
   - **Optimistic Drag Lock + Cleanup `pointercancel`/`blur` :**
     - Dans `startDrag` et `startEnvelopeDrag` : appeler `studio.setTimelineDragActive(true)` au début, et `studio.setTimelineDragActive(false)` dans le cleanup `finishDrag` branché sur `pointerup`, `pointercancel` et `window` `blur` (toujours détacher les 4 listeners).
   - **Dépôt de fichiers audio OS :**
     - Sur `.audio-scroll`, ajouter `ondragover` (accepter si `e.dataTransfer?.types.includes('Files')`) et `ondrop` : si `e.dataTransfer?.files?.length > 0`, calculer `dropUs` depuis `contentEl` et appeler `void studio.importDroppedFiles(e.dataTransfer.files, { startUs: dropUs, insertOnTimeline: true })`.
3. **`TextAudioTimeline.svelte` :**
   - Lire `const pxPerSecond = $derived(timelineViewport.pxPerSec);` (au lieu de `100 * textAudio.timelineZoom`).
   - Adapter `UnifiedTimelineToolbar` (`zoomValue={pxPerSecond}`, `zoomMin={TIMELINE_MIN_PX_PER_SEC}`, `zoomMax={TIMELINE_MAX_PX_PER_SEC}`, `zoomLabel={`${Math.round((pxPerSecond / 48) * 100)} %`}`, `onZoomOut`, `onZoomIn`, `onZoomChange`, `onFit` vers `timelineViewport`).
   - Dans `onWheel`, `fitZoom`, `syncRulerScroll` : utiliser `timelineViewport` et restaurer `scrollLeft` au montage de `laneEl`.
   - **Optimistic Drag Lock + Cleanup `pointercancel`/`blur` :**
     - Dans `startClipDrag` : appeler `studio.setTimelineDragActive(true)` au démarrage et `studio.setTimelineDragActive(false)` dans un cleanup unique branché sur `pointerup`, `pointercancel` et `blur` (en réinitialisant aussi `element.style.cursor = ''`, `element.style.left = ''`, `element.style.width = ''` si annulé).
4. **`VisualsTimeline.svelte` :**
   - Lire `const pxPerSec = $derived(timelineViewport.pxPerSec);` (au lieu de `visuals.timelinePxPerSec`).
   - Adapter `UnifiedTimelineToolbar`, `fitZoom`, `attachWheel`, `syncRulerScroll` pour lire/écrire `timelineViewport` et restaurer `scrollLeft` au montage de `scrollEl`.
   - **Optimistic Drag Lock :**
     - Appeler `studio.setTimelineDragActive(true)` dans `startPassageDrag`, `startPlacementDrag` et `startClipDrag`, et `studio.setTimelineDragActive(false)` dans `handleWindowUp()` (qui gère déjà `pointerup`, `pointercancel`, `blur`).

---

## Étape 3 — Invalidation temps réel par `composition.revision` (Visuels, Frame sélectionnée, Code & Artefacts)

Appliquer le même contrat déterministe aux 3 stores afin d'éliminer les données périmées pendant les 15–30 s de `CACHE_FRESH_MS` :

1. **`src/lib/visualsStore.svelte.ts` :**
   - Stocker `{ payload: VisualsStatePayload; fetchedAt: number; compositionRevision: number }` dans `this.cache`.
   - Ajouter un helper `private currentCompositionRevision(): number { return studio.activeComp?.revision ?? -1; }`.
   - Dans `ensureLoaded(...)` : considérer le cache valide uniquement si `cached.compositionRevision === currentRev && Date.now() - cached.fetchedAt < CACHE_FRESH_MS`.
   - Ajouter une souscription unique (dans le constructeur ou méthode `initRealtimeSync()` appelée dès `ensureLoaded` avec garde `private eventSubscribed = false`) à `bridge.onEvent`:
     - Sur `'studio.composition.updated'` : si `!msg.projectId || msg.projectId === app.activeProject.projectId`, invalider l'entrée correspondante dans `this.cache` (ou marquer `compositionRevision = -1`), et si `app.isStudio && app.studioView === 'script_visuals' && !this.busy && !studio.timelineDragActive`, déclencher `void this.ensureLoaded(app.activeProject.projectId, studio.activeCompId, true)`.
2. **`src/lib/frameReviewStore.svelte.ts` :**
   - Stocker `compositionRevision: number` dans `FrameReviewCacheEntry`.
   - Dans `ensureLoaded(...)` : invalider automatiquement si `cached.compositionRevision !== (studio.activeComp?.revision ?? -1)`.
   - Souscrire une fois (`private eventSubscribed = false`) à `'studio.composition.updated'` via `bridge.onEvent` : supprimer l'entrée de cache du projet/composition modifié, et si `app.isStudio && app.studioView === 'frame_review' && !this.extracting && !studio.timelineDragActive`, déclencher `void this.refreshTimeline()`.
3. **`src/lib/codeArtefactsStore.svelte.ts` :**
   - Stocker `compositionRevision: number` dans `this.cacheByProject`.
   - Dans `prefetchProject` et `activateProject` : vérifier aussi `cached.compositionRevision === (studio.activeComp?.revision ?? -1)`.
   - Souscrire une fois (`private eventSubscribed = false`) à `'studio.composition.updated'` via `bridge.onEvent` : supprimer la clé projet de `this.cacheByProject` (invalidation instantanée), et si `app.isStudio && app.studioView === 'code_artefacts' && !this.purging && !this.classifying && !studio.timelineDragActive`, lancer `void this.scan(false)`.

---

## Étape 4 — Parcours `Production → Scripts agents → Studio` & Cohérence `tokens.css`

1. **`src/lib/scripts.svelte.ts` :**
   - Dans `openForAction(...)` et `openForRun(...)` : remplacer `app.screen = 'agent_scripts';` par `app.openScreen('agent_scripts');` afin que `Tabstrip`, `ActivityBar`, `Sidebar` et `navigation.set_screen` restent synchronisés.
   - Ajouter la méthode publique :
     ```ts
     openForActiveProject(scriptId?: string): void {
       this.scope = 'active_project';
       if (scriptId && this.catalog.some((s) => s.id === scriptId)) {
         this.selectScript(scriptId, true);
       }
       app.openScreen('agent_scripts');
       void this.ensureLoaded().then(() => {
         if (scriptId && this.catalog.some((s) => s.id === scriptId)) {
           this.selectScript(scriptId, true);
         }
         void this.refreshRuns();
       });
     }
     ```
2. **`src/components/production/ProductionScreen.svelte` :**
   - Remplacer `openProjectsSelector()` par `app.openProjectsSidebar();` (ouvre bien le tiroir `projects` dans la sidebar).
   - Remplacer le sous-titre bloquant par :
     *« Prépare la recette et le plan pour le projet actif, lance les contrôles locaux, valide la revue humaine puis poursuis dans Scripts agents ou le Studio. »*
   - Dans `<style>`, remplacer toutes les variables hors `tokens.css` :
     - `var(--bg-elevated)` -> `var(--bg-surface)`
     - `var(--border)` -> `var(--separator)`
     - `var(--text)` -> `var(--text-primary)`
     - couleurs en dur `#f85149` / `#ff7b72` / `#3fb950` / `#56d364` -> `var(--error)` / `var(--success)` avec `color-mix`.
3. **`src/components/production/ProductionPlanStep.svelte` :**
   - Importer `app` (`../../lib/state.svelte`) et `scriptsStore` (`../../lib/scripts.svelte`).
   - Dans `.prod-actions-bar`, ajouter deux boutons passerelles clairs :
     - **« Ouvrir Scripts agents »** : `onclick={() => scriptsStore.openForActiveProject()}`
     - **« Ouvrir dans le Studio »** : `disabled={!matchesActive}` + `onclick={() => app.openStudioView('montage_video')}`
   - Dans `<style>`, remplacer `var(--bg-elevated)` -> `var(--bg-surface)`, `var(--border)` -> `var(--separator)`, `var(--text)` -> `var(--text-primary)`, `var(--bg)` -> `var(--bg-app)`, `#f85149` -> `var(--error)`, `#d29922`/`#e3b341` -> `var(--warning)`.
4. **`src/components/production/ProductionReviewStep.svelte` :**
   - Importer `app` (`../../lib/state.svelte`) et `scriptsStore` (`../../lib/scripts.svelte`).
   - Dans la barre de pied (à côté de `← Retour au plan`), ajouter les deux boutons passerelles :
     - **« Poursuivre dans Scripts agents »** : `onclick={() => scriptsStore.openForActiveProject()}`
     - **« Ouvrir dans le Studio »** : `disabled={!matchesActive}` + `onclick={() => app.openStudioView('montage_video')}`
   - Aligner les variables CSS de `<style>` sur `tokens.css` (`--bg-surface`, `--separator`, `--text-primary`, `--warning`).

---

## Étape 5 — 4 Phases Studio dans la Sidebar & Clarification *Bibliothèque Motion* vs *Motion & Vector*

1. **`src/lib/catalog.ts` :**
   - Dans `STUDIO_VIEWS` : renommer **uniquement le `label`** de `{ id: 'timeline', ... }` en **`'Motion & Vector'`** (garder `id: 'timeline'` intact pour 100 % compatibilité RPC/CLI/tests !).
   - Exporter le regroupement officiel des 4 phases :
     ```ts
     export interface StudioViewPhase {
       id: 'prepare' | 'edit' | 'review' | 'clean';
       label: string;
       viewIds: readonly string[];
     }

     export const STUDIO_VIEW_PHASES: readonly StudioViewPhase[] = [
       { id: 'prepare', label: 'Préparer', viewIds: ['text_audio_workshop', 'audio_workshop', 'script_visuals', 'rhythm'] },
       { id: 'edit', label: 'Monter & Animer', viewIds: ['montage_video', 'timeline'] },
       { id: 'review', label: 'Contrôler', viewIds: ['reference_comparison', 'frame_review', 'video_review'] },
       { id: 'clean', label: 'Nettoyer', viewIds: ['code_artefacts'] },
     ];
     ```
   - Dans `SCREEN_META` : renommer `motion.label` de `'Motion natif'` en **`'Bibliothèque Motion'`** (garder la clé `motion` intacte).
2. **`src/lib/activityBar.ts` :**
   - Mettre à jour `workspaces.detail` : `'Navigateur intégré, HyperFrames Studio et Bibliothèque Motion'`.
3. **`src/components/Sidebar.svelte` :**
   - Importer `STUDIO_VIEW_PHASES` depuis `../lib/catalog`.
   - Dans le tiroir `app.activityDrawer === 'studio'` : regrouper `app.visibleStudioViews` par `STUDIO_VIEW_PHASES` (n'afficher un sous-titre de phase `.sb-phase-label` que si au moins 1 vue de cette phase est visible). Ajouter une règle CSS compacte `.sb-phase-label` (`font-size: 9.5px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; color: var(--text-muted); padding: 6px 8px 2px;`).
   - Dans `ENGINE_SCREENS` : renommer le label de `motion` en `'Bibliothèque Motion'`.
4. **`src/components/motion/MotionScreen.svelte` :**
   - Remplacer `chooseProject()` par `app.openProjectsSidebar();`.
   - Dans `<header class="motion-heading">` :
     - Remplacer `Atelier natif` / `<h1>Motion</h1>` par `Bibliothèque réutilisable` / `<h1>Bibliothèque Motion</h1>`.
     - Ajouter un bouton compact dans le header (à côté de `.mode-switch`) :
       `<button type="button" class="btn sm primary" onclick={() => app.openStudioView('timeline')}>Ouvrir Motion &amp; Vector (Studio)</button>`
   - Remplacer `var(--bg-elevated)` par `var(--bg-surface)` dans `<style>`.

---

## Étape 6 — Contrat de modularité (`parity_contract_tests.rs`) & Portes de validation bloquantes

1. Dans `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` :
   - Ajouter les 3 nouveaux fichiers UI v2 dans `expected_paths` de `modularized_ui_bridge_and_ui_v2_submodules_remain_present` :
     - `"resources/ui-v2/src/lib/state/shellPushHandlers.ts"`
     - `"resources/ui-v2/src/lib/state/shellActions.ts"`
     - `"resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts"`
2. **Exécuter séquentiellement les 6 portes obligatoires (TOUTES à code retour 0) :**
   1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code 0 (`0 errors`)**
   2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/index.html` régénéré)
   3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` → **code 0**
   4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` → **code 0 (0 warning, 0 `#[allow(dead_code)]` ajouté)**
   5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` → **code 0 (0 failed)**
   6. **Contrôle modularité strict :**
      - **0 fichier UI v2 > 46 080 octets** (vérifier particulièrement `state.svelte.ts` ≤ 32 Ko, `StudioTimelineStrip.svelte` ≤ 43 Ko, `AudioTimeline.svelte` ≤ 41 Ko, `VisualsTimeline.svelte` ≤ 40 Ko, `studio.svelte.ts` intouché à 44 995 o)
      - **0 fichier `.rs` > 204 800 octets**
3. **Rapport obligatoire :** créer `native/track-content-desktop/docs/agent-first-evolution/LOT-S2-REPORT.md` listant tous les fichiers créés/modifiés avec leurs tailles exactes en octets, les résultats des 6 portes ci-dessus, et les points d'attention pour le **Lot U1** (dernier lot du plan directeur).
