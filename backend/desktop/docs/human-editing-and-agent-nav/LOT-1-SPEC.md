# LOT-1-SPEC — Synchro Bidirectionnelle Aperçu ↔ Timeline, Zéro Friction Souris / Z-Order, `LiveScene` Hybride, Baux CLI & Capture Single-Frame CDP

- **Plan parent :** `docs/human-editing-and-agent-nav/MASTER-PLAN.md`
- **Dépendance :** `LOT-0-SPEC.md` implémenté.
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; enchaîner directement sur `LOT-2-SPEC.md`).

---

## 1. Extraction `motionCraftModel.ts` + `mp4_dirty` + Lecture Hybride `<video>` / Double-Buffer 2 Iframes

### 1.1 Extraction pure (`motionCraftLive.svelte.ts` 44 970 o → ~38 600 o)
1. Créer `resources/ui-v2/src/lib/studio/motionCraftModel.ts` (pur TypeScript, 0 rune `$state`) contenant les lignes `1–247` de `motionCraftLive.svelte.ts` :
   - interfaces (`LiveElementOverride`, `LiveSceneOverrides`, `LiveSceneLayerInfo`, `LiveSceneIndexItem` enrichi avec `mp4Dirty: boolean`, etc.) ;
   - constantes (`MOTION_CRAFT_COMPONENTS`, etc.) ;
   - helpers purs (`isMotionCraftHaystack`, `normalizeOverrides`, `defaultParamsForComponent`, `setNestedValue`).
2. Ré-exporter ces symboles depuis `motionCraftLive.svelte.ts` pour garantir 0 rupture d'import dans l'ensemble d'UI v2.

### 1.2 Flag `mp4_dirty: bool` O(1) en Rust
1. Dans `src/editing_studio/motion_craft_recipes.rs` :
   - Ajouter sur `MotionCraftClipRecipe` :
     ```rust
     #[serde(default)]
     pub mp4_dirty: bool,
     ```
2. Dans `src/editing_studio/motion_craft.rs` :
   - Mettre `updated.mp4_dirty = true;` dans `embed_saved_recipe` (l. 2112+, sauvegarde rapide sans cuisson).
   - Mettre `mp4_dirty: false` dans `recipe_from_render` et `recipe.mp4_dirty = false;` dans `BakedLiveScene::apply_to` (après cuisson MP4 réussie).
   - Dans `list_composition_live_scenes` (l. 2168), exposer `"mp4Dirty": rec.mp4_dirty` dans chaque entrée de `scenes`.

### 1.3 Lecture hybride `<video>` + double-buffer 2 iframes
1. **Règle `Video-when-Clean-Playing` (`StudioPreviewStage.svelte`):**
   - Quand `studio.playing === true` **et** `!liveSceneIsDirty(clipId)`, laisser la balise `<video>` native déjà synchronisée par `PreviewCanvasLayers` jouer le MP4 cuit à 60 fps (`PreviewMotionCraftLiveLayer` reste `opacity: 0; pointer-events: none` sans envoyer `ls-seek` continu) → **0 ms de flash au cut**.
   - Dès que `!studio.playing` (pause / scrub / édition souris) **ou** `mp4Dirty === true`, l'iframe active prend instantanément le relais visuel.
2. **Double-buffer ping-pong strictement borné à 2 slots (`PreviewMotionCraftLiveLayer.svelte`):**
   - Maintenir exactement 2 slots `{ clipId: string | null; html: string | null; ready: boolean }`.
   - Le slot actif porte le clip courant ; le slot de veille pré-monte (`visibility: hidden; pointer-events: none`) le HTML déjà mis en cache dans `motionCraftLive` du prochain clip `LiveScene` dans les 5 secondes suivantes, calé une seule fois à `timeSec = 0` sur son `onload` (zéro timer ni `ls-seek` continu sur le slot de veille).
   - Au franchissement d'un cut vers le clip pré-chauffé, basculer `activeSlot = 1 - activeSlot` en `< 2 ms` et envoyer `ls-seek` au timecode courant.

---

## 2. Sélection 1-Clic `LiveScene`, Respect du Z-Order des Calques Natifs Supérieurs & Picking Multi-Calques (`Alt+Clic` + Menu Clic Droit)

### 2.1 Z-order exact entre `PreviewMotionCraftLiveLayer` et `PreviewTransformOverlay`
Dans `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` et `PreviewMotionCraftLiveLayer.svelte` :
1. Calculer le rang Z réel du clip `LiveScene` actif (`liveSceneZ = trackZIndex(activeLiveSceneUnderPlayhead.trackId)` — même échelle que `box.zIndex` dans `PreviewTransformOverlay.svelte:475`, soit `z-index: 20 + z`).
2. Passer `zIndex={20 + liveSceneZ}` à `PreviewMotionCraftLiveLayer` (au lieu d'un `z-index: 42` figé qui recouvrait tout).
3. **Ne JAMAIS démonter `<PreviewTransformOverlay>` quand `activeLiveMotionCraft?.interactive` est vrai** (supprimer la condition `&& !activeLiveMotionCraft?.interactive` à `StudioPreviewStage.svelte:883`) :
   - Ajouter la prop `occludedBelowZ?: number | null` sur `PreviewTransformOverlay.svelte`.
   - Quand `occludedBelowZ !== null`, ne rendre les `.stage-hit-box` cliquables que pour les calques natifs situés **au-dessus** (`box.zIndex > occludedBelowZ`), tout en conservant l'affichage normal des poignées de `selectedBox` si un calque natif est sélectionné.
4. **Sélection 1-clic `LiveScene` :**
   - À l'arrêt (`!studio.playing && !trackLocked`), rendre la `LiveScene` directement `interactive` dès qu'aucun calque natif situé au-dessus ne bloque ce clic.
   - Dans `motionCraftLive.applyRuntimeMessage`, lorsque l'iframe envoie `{ type: 'ls-select', elementId }` avec `elementId !== null` : sélectionner automatiquement le clip hôte (`if (studio.selectedClipId !== this.clipId) studio.selectClip(this.clipId)`) et déclencher `studioSelectionSync.selectFromPreview(...)` + `revealClipInTimeline(this.clipId)`.
   - Dans `resources/motion-runtimes/live-scene-runtime.js` : quand un clic tombe sur une zone vide de l'iframe (`!target.closest('[data-tc-id]')`), émettre `{ type: 'ls-background-click', stageX, stageY }` (coordonnées normalisées `0..1` sur le stage) afin que `StudioPreviewStage` puisse sélectionner un calque natif inférieur sous ce point, ou désélectionner proprement (`studio.selectClip(null)`).

### 2.2 Picking Z-order sans conflit avec le Pan (`Alt+Clic` vs `Alt+Glisser`)
1. Dans `StudioPreviewStage.svelte` (l. 133+) :
   - Sur `pointerdown` avec `e.button === 0 && e.altKey && !effectivePanTool`, enregistrer un état `pendingAltPick = { startX, startY, clientX, clientY, moved: false }` **sans** activer `isPanning` immédiatement.
   - Sur `pointermove`, dès que `Math.hypot(dx, dy) > 3`, basculer en `isPanning = true` (comportement Pan inchangé).
   - Sur `pointerup`, si `!moved` (`<= 3 px`), exécuter `cyclePickAtClientPoint(clientX, clientY)` :
     - Construit la pile ordonnée (du premier plan vers l'arrière-plan) de toutes les cibles contenant `(xComp, yComp)` : boîtes natives supérieures, sous-éléments `motionCraftLive.layers` visibles à `localTimeSec` (via leur `rect`), puis boîtes natives inférieures.
     - Sélectionne l'élément suivant dans la pile modulo `stack.length`, appelle `revealClipInTimeline(...)` et affiche un discret badge HUD temporaire `Calque i/N : <label>`.
2. Ajouter sur clic droit dans l'aperçu (hors édition texte) un menu contextuel **« Calques sous le curseur (N) »** (100 % `tokens.css`) listant chaque cible empilée avec icône de type et nom de piste ; un clic sélectionne immédiatement la cible et la révèle sur la timeline.

---

## 3. Store Canonique `studioSelectionSync.svelte.ts` — Survol Bidirectionnel 60 fps & `revealClipInTimeline`

### 3.1 Nouveau module `resources/ui-v2/src/lib/studio/studioSelectionSync.svelte.ts` (~3 Ko)
```ts
export type SelectionOrigin = 'preview' | 'timeline' | 'inspector' | 'agent_feed' | 'diff_bar' | 'agent_live';

export interface SelectionTarget {
  compositionId: string;
  trackId: string | null;
  clipId: string;
  subElementId: string | null;
  origin: SelectionOrigin;
}

export interface HoveredTarget {
  clipId: string;
  subElementId: string | null;
  origin: 'preview' | 'timeline';
}

export interface RevealHaloState {
  clipId: string;
  startedAtMs: number;
  untilMs: number;
}
```
- `setHovered(next: HoveredTarget | null)` : retourne immédiatement sans muter `$state` si `clipId`, `subElementId` et `origin` sont inchangés (**zéro RPC, zéro surcharge réactive**).
- `revealClipInTimeline(clipId: string, opts?: { pulseMs?: number; focusPlayhead?: boolean })` :
  1. Enregistrement du conteneur scrollable `.tl-tracks-scroll` (via `timelineViewport.registerScrollContainer` depuis `StudioTimelineStrip.svelte` et les vues unifiées).
  2. Si la piste du clip est dans un groupe template replié ou masquée par `hideShyTracks`, déplier ce groupe / révéler la piste.
  3. **Axe Y :** calcule `topPx = visIdx * trackHeightPx`, `botPx = topPx + trackHeightPx` ; ajuste `scrollTop` **uniquement si hors champ**.
  4. **Axe X :** calcule `leftPx`, `rightPx` via `timelineViewport.pxPerSec` ; ajuste `scrollLeft` vers `Math.max(0, leftPx - viewW * 0.25)` **uniquement si hors champ**, puis appelle `syncHScroll()`.
  5. Déclenche `revealHalo = { clipId, startedAtMs: performance.now(), untilMs: performance.now() + (opts?.pulseMs ?? 900) }`.

### 3.2 Survol bidirectionnel sans recalcul de `canvasTracks`
1. Dans `TimelineTracksArea.svelte:191` : utiliser le premier paramètre `target` déjà fourni par `onPointerHover={(target, ev) => { ... }}` pour appeler `studioSelectionSync.setHovered(target?.clipId ? { clipId: target.clipId, subElementId: null, origin: 'timeline' } : null)` (et `setHovered(null)` sur `onpointerleave`).
2. Passer `hoveredClipId={studioSelectionSync.hovered?.clipId ?? null}` et `revealHalo={studioSelectionSync.revealHalo}` en **props directes** à `TimelineCanvasSurface.svelte` → `renderTimelineCanvas` (`timelineCanvasRenderer.ts`), **sans jamais lire `hovered` dans `projectMontageToCanvasTracks`** :
   - `drawClip` dessine un contour net `1.5px` (`var(--accent)` résolu depuis le thème canvas) quand `clip.id === hoveredClipId`.
   - Quand `revealHalo && clip.id === revealHalo.clipId && now < revealHalo.untilMs`, anime une lueur amortie via une boucle `rAF` locale bornée à `900 ms`.
3. Dans `PreviewTransformOverlay.svelte` : ajouter `onpointerenter` / `onpointerleave` sur `.stage-hit-box` (émettant `origin: 'preview'`) et appliquer `.is-hovered-from-timeline` (`1.5px dashed var(--accent)`) quand `studioSelectionSync.hovered?.origin === 'timeline' && studioSelectionSync.hovered.clipId === box.clipId`.
4. Dans `LiveSceneTimelinePanel.svelte` ↔ `live-scene-runtime.js` : échanger `{ type: 'ls-hover', elementId }` uniquement sur transition d'élément (jamais en continu).

### 3.3 Sens inverse Timeline → Aperçu (sans casser le workflow NLE)
1. **Simple clic sur un clip de la timeline hors tête de lecture :** ne pas déplacer brutalement `playheadUs`. Afficher en bas de `StudioPreviewStage.svelte` une pilule discrète non bloquante (100 % `tokens.css`) : `Clip sélectionné hors curseur (MM:SS.cc) · [Aller au clip (F)]`.
2. **Raccourci `F` (`timelineShortcuts.ts`)** ou clic sur la pilule : exécute `studio.seek(selectedClip.startUs)`.
3. **Double-clic `LiveScene` sur la timeline (`liveSceneDoubleClick.ts`) :** si `studio.playheadUs` est hors `[clip.startUs, clip.startUs + clip.durationUs)`, exécuter automatiquement `studio.seek(clip.startUs)` avant d'ouvrir `◈ Scène`.

---

## 4. Transport WebSocket Rapide, Garde Monotone `revision`, Baux CLI Complets (`write_guard.rs`) & Fil d'Activité Cliquable

1. **Requête SQLite unitaire dans `src/editing_studio/composition_store.rs` & `src/ui_bridge/mod.rs:607` :**
   - Ajouter `StudioStore::get_composition(&self, project_id: &str, composition_id: &str) -> Result<Option<Composition>, String>` (un seul `SELECT` ciblé par clé au lieu de charger les 15 chronologies via `list_compositions`).
   - Utiliser `store.get_composition(project_id, composition_id)` dans `/api/internal/notify` (`src/ui_bridge/mod.rs:607`) et dans `get_motion_craft_clip_recipe` / `list_composition_live_scenes` quand `composition_id` est fourni.
2. **Garde monotone stricte par `revision` (`studio.svelte.ts:575`) :**
   - En tête de `replaceComposition(next, opts)` :
     ```ts
     if (prev && prev.composition_id === next.composition_id && next.revision < prev.revision) {
       return;
     }
     ```
   - Dans `StudioTimelineStrip.svelte:206-210` : n'appeler `studio.setTimelineDragActive(false)` que dans un `finally` **après** le retour de `await commitClipDragAction(...)`, afin qu'aucun `deferredComposition` ne s'intercale avant le commit humain.
3. **Couverture 100 % des baux CLI (`src/editing_studio/write_guard.rs`) :**
   - Extraire `TimelineWriteGuard` / `begin_timeline_write` de `src/agent_cli/editing_studio/timeline.rs:25-93` vers un module partagé `src/editing_studio/write_guard.rs` (actif hors tests ou configurable) et l'appliquer aux **11 modules d'écriture manquants** :
     - `src/editing_studio/motion_craft.rs` (`insert_rendered_clip_into_timeline`, `update_motion_craft_clip_on_timeline`) et `motion_craft_unpack.rs` ;
     - les 10 modules de `src/agent_cli/editing_studio/` : `audio_captions.rs`, `audio_ops.rs`, `motion_studio.rs`, `quiz.rs`, `recap.rs`, `stage_director.rs`, `subject_reframe.rs`, `supervision.rs`, `template.rs`, `visual_fx.rs`.
   - Enrichir `notify_composition_changed_with_focus` avec un champ optionnel `affectedClipIds?: Vec<String>` diffusé sur `studio.composition.updated`.
4. **Fil d'actions projet cliquable sans nouvel encombrement :**
   - Dans `studioLiveSync.svelte.ts`, maintenir un anneau `activityHistory = $state<StudioAgentActivity[]>([])` (max 20 entrées par projet, contenant `id`, `atMs`, `compositionId`, `summary`, `agentLabel`, `focusTimecodeUs`, `affectedClipIds`).
   - Dans `PreviewHeaderBar.svelte`, ajouter une pastille compacte `⚡ Activité (N)` juste à côté du bouton `Suivre l'agent`, ouvrant un popover léger (320 px, 100 % `tokens.css`) où chaque clic active la chronologie cible si nécessaire, exécute `studio.seek(focusTimecodeUs)`, `studio.selectClip(clipId)` et `revealClipInTimeline(clipId)`.
   - Réutiliser cette même liste cliquable dans la section `Activité récente` de `WorkPanel.svelte`.

---

## 5. Vérité Pixel 100 % sur Clips `LiveScene` *Dirty* (`preview_capture.rs` & Snapshot UI)

1. **Mode rapide single-frame CDP dans `resources/motion-runtimes/studio-motion-craft-render.mjs` :**
   - Ajouter le support des flags `--single-frame-sec <sec> --out-png <path.png>` (ou `--single-frames-json <json>` pour capturer plusieurs timecodes d'une même scène en une seule ouverture Edge `--guest`) : charge la scène HTML compilée, applique `sceneOverrides`, appelle `window.__tcSeek(sec)` et capture via CDP `Page.captureScreenshot` (~0,6 s/frame, zéro encodage FFmpeg).
2. **Intégration dans `src/editing_studio/preview_capture.rs` :**
   - Lorsqu'une vignette demandée tombe sur un clip `LiveScene` *dirty* (présent dans `find_dirty_live_scene_clip_ids`), appeler le mode single-frame CDP pour obtenir les **vrais pixels incluant `sceneOverrides`** au lieu de décoder l'ancien MP4 sur disque.
   - Enrichir le JSON de sortie avec `live_rasterized_clip_ids: Vec<String>` (distinct de `unbaked_live_scene_clip_ids`).
3. **Correction du bouton photo aperçu UI (`StudioPreviewStage.svelte:641`) :**
   - Si une `LiveScene` active à la tête de lecture a `mp4Dirty === true`, `handleSnapshot` / capture aperçu appelle le RPC `desktop.screenshot` (`zone: "preview"`) au lieu de `captureStageFramePng` (qui dessinait le `<video>` obsolète).
