# LOT-0-SPEC — Pré-Vol Terrain, Unification `Ctrl+Z` `LiveScene`, 7 Correctifs Contrôle Live, Crash CEF OSR (Code 2) & Hygiène Git

- **Plan parent :** `docs/human-editing-and-agent-nav/MASTER-PLAN.md`
- **Mode d'exécution :** **100 % Code-Only** (ne lancer aucun `pnpm` ni `cargo` à la fin de ce lot ; enchaîner directement sur `LOT-1-SPEC.md`).

---

## 1. Unification `Ctrl+Z` / `Ctrl+Y` / `Espace` entre l'iframe `LiveScene` et `studio.undoStack`

### 1.1 Relais clavier dans `resources/motion-runtimes/live-scene-runtime.js`
Dans le listener `window.addEventListener('keydown', (e) => { ... })` (autour de la ligne `780`) :
- Déplacer le contrôle `document.activeElement` (ignorer si `contenteditable === 'true'`, `INPUT` ou `TEXTAREA`) **tout en haut du listener, AVANT `if (!interactive || !selectedId) return;`**.
- Intercepter immédiatement ces 3 raccourcis hôtes (dès que `interactive` est vrai, **même si `selectedId === null`**) :
  - `(e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === 'z'` → `e.preventDefault(); postParent({ type: 'ls-host-shortcut', action: 'undo' }); return;`
  - `(e.ctrlKey || e.metaKey) && (e.key.toLowerCase() === 'y' || (e.shiftKey && e.key.toLowerCase() === 'z'))` → `e.preventDefault(); postParent({ type: 'ls-host-shortcut', action: 'redo' }); return;`
  - `e.code === 'Space' && !e.ctrlKey && !e.metaKey && !e.altKey` → `e.preventDefault(); postParent({ type: 'ls-host-shortcut', action: 'toggle_play' }); return;`
- Conserver intact le reste du listener (`Escape`, `Arrow*`, `Delete`/`Backspace` quand `selectedId` est défini).

### 1.2 Réception dans `resources/ui-v2/src/components/studio/preview/PreviewMotionCraftLiveLayer.svelte`
Dans `handleWindowMessage(evt: MessageEvent)` :
- Si `data.type === 'ls-host-shortcut'` :
  - `action === 'undo'` → `void studio.undo(); return;`
  - `action === 'redo'` → `void studio.redo(); return;`
  - `action === 'toggle_play'` → `studio.togglePlay(); return;`

### 1.3 Suppression du *split-brain* Undo dans `studio.svelte.ts`, `motionCraftLive.svelte.ts` et `StudioMotionWorkspace.svelte`
1. Dans `resources/ui-v2/src/lib/studio.svelte.ts` :
   - Exposer une méthode publique `recordExternalUndoSnapshot(): void` qui appelle `this.pushUndoSnapshot()` (avec `structuredClone($state.snapshot(current))`, qui embarque `motion_craft_recipes` depuis LS4-B).
2. Dans `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` (note : si tu es à la limite des 45 Ko, fais dès maintenant l'extraction pure `motionCraftModel.ts` prévue en Lot 1 §1.1 avant d'ajouter des lignes ici) :
   - Ajouter un champ `private pendingGestureUndoPushed = false;`.
   - Ajouter `private ensureGestureUndoSnapshot(): void { if (this.pendingGestureUndoPushed) return; studio.recordExternalUndoSnapshot(); this.pendingGestureUndoPushed = true; }`.
   - Appeler `this.ensureGestureUndoSnapshot()` au début de chaque mutation d'édition (`patchElementOverride`, `applyRuntimeMessage` sur `ls-override-patch` / `ls-text-patch`, `addElement`, `removeOrHideElement`, `resetElementOverride`, `setParamsFromInspector`).
   - Dans `saveRecipeNow()` (l. 755+), remettre `this.pendingGestureUndoPushed = false` dans un bloc `finally`, et **après** `studio.replaceComposition(res.composition, { activate: false })`, garder `this.updateCacheForCurrent(false)` synchronisé sur la nouvelle révision.
   - Faire déléguer `motionCraftLive.undo()` → `void studio.undo()` et `motionCraftLive.redo()` → `void studio.redo()` (et retirer la pile privée divergente `undoStack`/`redoStack` qui était vidée à chaque changement de clip).
   - Lorsque `loadClip(..., recheck = true)` est déclenché après un `studio.undo()` / `studio.redo()` (`Composition.revision` incrémentée) : comparer séparément la signature `(component, durationSec, params)` et `sceneOverrides` :
     - Si seuls `sceneOverrides` ont changé (et que l'iframe affiche déjà ce `clipId`), mettre à jour `this.sceneOverrides` et envoyer `postMessage({ type: 'ls-set-overrides', overrides: this.sceneOverrides })` + `ls-seek` **sans recharger `liveHtml`** (annulation 60 fps instantanée).
     - Si `component`, `durationSec` ou `params` ont changé, rafraîchir `this.liveHtml = res.html`.
3. Dans `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` (l. 124–135) :
   - S'assurer que les boutons et raccourcis Undo/Redo de l'atelier `◈ Scène` invoquent `void studio.undo()` / `void studio.redo()` et lisent `studio.canUndo` / `studio.canRedo`.

---

## 2. Les 7 Correctifs Chirurgicaux (`agentControlHandler.ts`, `TimelineCanvasSurface.svelte`, `StudioAgentDiffBar.svelte`, `WorkPanelDossier.svelte`)

1. **Multi-sélection complète (`agentControlHandler.ts:100-109`) :**
   - Dans `handleStudioTimeline`, lorsque `Array.isArray(cmd.selected_clip_ids)` :
     - Si `ids.length === 0` → `studio.selectClip(null)`.
     - Sinon → vérifier chaque ID, puis appeler `studio.setSelection(ids)` (ou créer `studio.setSelection(ids: string[])` dans `studio.svelte.ts` si absent : met à jour `selectedClipIds = [...ids]` et `selectedClipId = ids[0] ?? null`) et déclencher `revealClipInTimeline(ids[0])` (câblé au Lot 1).
2. **FPS dynamique (`agentControlHandler.ts:180-182`) :**
   - Dans `handleStudioTimelineAction` pour `step_frames`, remplacer `(frames * 1_000_000) / 30` par `studio.stepFrame(frames)` (qui utilise `fps_num / fps_den` réel de `studio.activeComp`).
3. **Fin du faux ACK sur `studio_script_visuals_control` (`agentControlHandler.ts:286`) :**
   - Basculer la vue Studio vers `'script_visuals'` si besoin et déléguer réellement les actions supportées (`select_shot`, `select_scene`, `seek`, `refresh`) au store `visualsStore.svelte.ts` ; rejeter proprement toute sous-action inconnue (`throw new Error(...)` → `ack(requestId, false, ...)`), jamais un `{ status: 'applied' }` muet.
4. **Casse `'Skills'` + ouverture réelle du guide (`agentControlHandler.ts:232-240`) :**
   - Dans `handleStudioSkillsControl` pour `open_guide` : affecter `studio.leftTab = 'Skills'` (majuscule conforme à `StudioMontageView.svelte:513`), charger la section/catalogue skills si vide, résoudre le skill par `skill_id` et affecter `studio.skillGuideModal = resolvedSkill` (ou lever une erreur explicite si `skill_id` introuvable).
5. **Mapping canonique des panneaux FR dans `handleStudioPanels` (`agentControlHandler.ts:204-206`) :**
   - Ajouter une table explicite traduisant les clés Rust `snake_case` (`media`, `audio`, `text`, `captions`, `transitions`, `effects`, `filters`, `adjustment`, `templates`, `sequences`, `skills`, `library`) vers les libellés canoniques attendus par `StudioMontageView.svelte` (`'Médias'`, `'Son'`, `'Texte'`, `'Légendes'`, `'Transitions'`, `'Effets'`, `'Filtres'`, `'Ajustement'`, `'Modèles'`, `'Séquences'`, `'Skills'`, `'Bibliothèque'`), tout en tolérant déjà les libellés français exacts.
6. **Sélection réelle de document dans `open_dossier` / `select_document` (`agentControlHandler.ts:40-57`) :**
   - Ajouter un état réactif `activeDossierDocument = $state<string | null>(null)` dans `state.svelte.ts` (ou sur le contrôleur dossier de `WorkPanelDossier.svelte`), le mettre à jour depuis `open_dossier` (quand `activeDoc` non vide) et `select_document`, et faire réagir `WorkPanelDossier.svelte` pour sélectionner/afficher le document ciblé.
7. **`handlePointerCancel` + `StudioAgentDiffBar` :**
   - Dans `resources/ui-v2/src/components/studio/timeline/TimelineCanvasSurface.svelte:167` : ajouter la prop optionnelle `onDragCancel?: () => void` ; dans `handlePointerCancel`, si `activeDragTarget` était actif, invoquer `onDragCancel?.()` avant de réinitialiser `activeDragTarget = null`.
   - Dans tous les appelants de `TimelineCanvasSurface` (`TimelineTracksArea.svelte`, `AudioTimeline.svelte`, `TextAudioTimeline.svelte`, `VisualsTimeline.svelte`), brancher `onDragCancel` pour remettre `studio.setTimelineDragActive(false)` (afin qu'un `pointercancel` ne gèle plus jamais la réception des pushs CLI).
   - Dans `resources/ui-v2/src/components/studio/StudioAgentDiffBar.svelte:36` : remplacer l'assignation directe `studio.selectedClipId = entry.clipId` par `studio.selectClip(entry.clipId)` (et appeler `revealClipInTimeline(entry.clipId)` dès le Lot 1).

---

## 3. Diagnostic & Correctif du Crash CEF OSR (Code de Sortie 2) à l'Export Final

### Contexte vérifié (`LOT-LS4C-REPORT.md §3.2`)
Lors de l'essai réel sur profil neuf, après la cuisson LiveScene, le passage au rendu PixiJS échoue avec :
> « Le processus CEF local s'est arrêté de façon inattendue (code de sortie 2) »

### Mission chirurgicale
1. Inspecter la chaîne exacte de lancement du rendu composition PixiJS/CEF OSR dans :
   - `src/editing_studio/workspace/composition_render.rs`
   - `src/offscreen_renderer_contract.rs`
   - `browser-runtime/src/offscreen_renderer.rs` et `browser-runtime/src/host.rs`
   - `src/sites/flow_browser/profile_recovery.rs` / `src/worktree_runtime.rs`
2. Identifier la cause racine exacte du code de sortie `2` sur profil neuf (ex. répertoire cache/profil OSR inexistant, flag CLI CEF invalide ou verrou de profil concurrent, chemin `cef_runtime` non résolu sur profil isolé, argument manquant ou ACL sandbox) et appliquer le correctif minimal propre (0 `std::process::Command::new` brut).
3. Ajouter un test unitaire ciblé couvrant la préparation du contrat/profil OSR pour empêcher toute régression, et prévoir la vérification d'un vrai export MP4 bout-en-bout en Phase B (`FINAL-VERIFICATION-CHECKLIST.md`).

---

## 4. Hygiène Git & Poste (à préparer dès le Lot 0, vérifié en Phase B)

1. Ajouter dans `.gitignore` (racine du dépôt) les règles empêchant le commit accidentel de gros dumps QA temporaires :
   - `medias/*/qa/composition_backup_*.json`
   - `medias/*/qa/*_backup_*.json`
2. Prévoir en Phase B le désindexage Git propre (`git rm --cached`) des 3 dumps `medias/00000020/qa/*.json` committés par erreur dans `d72540a0` (sans les supprimer du disque) et la suppression du dossier temporaire `%TEMP%\tc-ui-v2-capture-f4HEB2` du 22 décembre.
