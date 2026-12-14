# LOT-UX1-SPEC — Ergonomie Transversale, Co-Édition Humaine Active & Zéro Cul-de-Sac (Montage · Visuels · Texte · Nettoyage)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-14  
**Plan parent :** `native/track-content-desktop/docs/studio-ux-evolution/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/studio-ux-evolution/LOT-UX1-REPORT.md`

---

## 0. Inventaire Exact, Fichiers Protégés & Budgets de Modularité

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(42,3 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` *(44,2 Ko — réservé au Lot UX2)*
- `scripts/bridge-watch.ps1`

### 0.2 Garde-fous Techniques Obligatoires
1. **Budget de modularité strict :**
   - **0 fichier Rust > 200 Ko** (`204 800` octets).
   - **0 fichier UI v2 > 45 Ko** (`46 080` octets).
   - Plafonds ciblés pour ce lot :
     - `resources/ui-v2/src/components/studio/StudioSkillModals.svelte` *(nouveau)* **< 7 Ko**
     - `resources/ui-v2/src/components/studio/StudioMontageView.svelte` **< 19 Ko** *(diminue grâce à l'extraction des modales)*
     - `resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte` **< 12 Ko** *(diminue)*
     - `resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte` **< 12 Ko** *(diminue)*
     - `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte` **< 23 Ko**
     - `resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` **< 40 Ko**
     - `resources/ui-v2/src/components/studio/TabMedia.svelte` **< 26 Ko**
     - `resources/ui-v2/src/components/studio/StudioInspector.svelte` **< 16 Ko**
     - `resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` **< 27 Ko**
     - `resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte` **< 8 Ko**
     - `resources/ui-v2/src/lib/textAudio.svelte.ts` **< 18 Ko**
     - `resources/ui-v2/src/lib/codeArtefactsStore.svelte.ts` **< 16 Ko**
2. **Thèmes Clair & Sombre :** **100 % variables `tokens.css`** dans `StudioSkillModals.svelte`, `VisualsTimeline.svelte`, `TextAudioTimeline.svelte`, `StudioInspector.svelte`, `TabMedia.svelte` et `studio-code-artefacts.css` (0 couleur hexadécimale UI en dur).
3. **Qualité statique :** `0` erreur `pnpm check`, `dist/` reconstruit via `pnpm build`, `0` warning `cargo clippy --bins --tests -- -D warnings`, `0 #[allow(dead_code)]`, `0 std::process::Command::new`.
4. **Occlusion CEF obligatoire :** `codeArtefacts.pendingDeletePaths.length > 0` doit être ajouté à l'occlusion CEF (`NavigatorWorkspace.svelte` et `HyperframesStudioWorkspace.svelte`, conditions + `$effect`).

### 0.3 Inventaire Exact des Fichiers Créés & Modifiés

**Nouveau fichier (1) :**
1. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioSkillModals.svelte`

**Fichier Rust mis à jour (1 ligne dans 1 fichier) :**
1. `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` *(ajouter `"resources/ui-v2/src/components/studio/StudioSkillModals.svelte"` dans `expected_paths`)*

**Fichiers UI v2 mis à jour chirurgicalement (20) :**
1. `resources/ui-v2/src/components/studio/TabSkills.svelte`
2. `resources/ui-v2/src/components/studio/StudioMontageView.svelte`
3. `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte`
4. `resources/ui-v2/src/components/studio/TabMedia.svelte`
5. `resources/ui-v2/src/components/studio/StudioInspector.svelte`
6. `resources/ui-v2/src/components/studio/audio/StudioAudioView.svelte`
7. `resources/ui-v2/src/components/studio/visuals/StudioVisualsView.svelte`
8. `resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte`
9. `resources/ui-v2/src/components/studio/text/StudioTextAudioView.svelte`
10. `resources/ui-v2/src/components/studio/text/TextScriptTab.svelte`
11. `resources/ui-v2/src/components/studio/text/TextAudioInspector.svelte`
12. `resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte`
13. `resources/ui-v2/src/lib/textAudio.svelte.ts`
14. `resources/ui-v2/src/components/studio/code-artefacts/StudioCodeArtefactsView.svelte`
15. `resources/ui-v2/src/components/studio/code-artefacts/CodeArtefactsListPanel.svelte`
16. `resources/ui-v2/src/components/studio/code-artefacts/CodeArtefactsInspectorPanel.svelte`
17. `resources/ui-v2/src/components/studio/code-artefacts/CodeArtefactsPurgeModal.svelte`
18. `resources/ui-v2/src/lib/codeArtefactsStore.svelte.ts`
19. `resources/ui-v2/src/styles/studio-code-artefacts.css`
20. `resources/ui-v2/src/App.svelte`, `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte`, `resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` *(fermeture `Escape` + occlusion CEF de la modale de purge)*

---

## 1. Étape 1 — Unification Modales Skills & Priorité Humaine Active (`touchHumanActivity`)

### 1.1 Nouveau Composant `StudioSkillModals.svelte` (< 7 Ko)
Créer `resources/ui-v2/src/components/studio/StudioSkillModals.svelte` :
- Props :
  ```ts
  type SkillSectionId = 'video_montage' | 'text_motion' | 'audio' | 'visual_research';
  let { section }: { section: SkillSectionId } = $props();
  ```
- Rendu (100 % `tokens.css`, icône `<Icon name="close" size={14} />`, zéro glyphe brut `✕`) :
  - Si `studio.skillGuideModal` : modale Guide Markdown avec `category_fr`, `name_fr`, `<pre class="skill-md mono">`, bouton **Copier la consigne agent** (`void studio.copySkillPrompt(studio.skillGuideModal.id, section)`) et bouton **Fermer** (`studio.skillGuideModal = null`).
  - Si `studio.skillEditModal` : modale Création / Édition avec titre dynamique selon `studio.skillEditModal.section ?? section` (`Nouveau skill Montage Vidéo` / `Texte & Motion` / `Audio & Voix` / `Recherche Visuelle`), 5 champs existants (`name_fr`, `category_fr`, `summary_fr`, `prompt_template_fr`, `markdown_guide`), boutons **Annuler** et **Enregistrer** (`void studio.saveSkill(item, mode === 'edit', studio.skillEditModal.section ?? section)`).
- Remplacer les blocs modaux dupliqués dans `StudioMontageView.svelte`, `StudioAudioView.svelte` et `StudioTextAudioView.svelte` par `<StudioSkillModals section="..." />`.

### 1.2 Extension de `TabSkills.svelte`
- Élargir la prop `section` à `'video_montage' | 'text_motion' | 'audio' | 'visual_research'` (`studio.skillsPayload(section)` et le backend Rust gèrent déjà `'visual_research'`).
- Dans `openCreate()`, choisir `category_fr` par défaut selon `section` (`'Montage'`, `'Texte & Motion'`, `'Audio & Voix'`, `'Visuels'`).
- Corriger le mojibake `ð` dans `formatCategoryDisplay` (`cat.toLowerCase().includes('sites') ? '🌐 ' + cat : cat`, en UTF-8 propre).

### 1.3 Câblage Réel de la Priorité Humaine (`workspaceLeases.touchHumanActivity`)
Sans modifier `StudioTimelineStrip.svelte` ni `studio.svelte.ts` :
1. **`StudioMontageView.svelte` & `StudioMotionWorkspace.svelte` :**
   - Importer `workspaceLeases`.
   - Ajouter un `$effect` :
     ```ts
     $effect(() => {
       if (!studio.timelineDragActive || !activeProjectId) return;
       const compId = studio.activeCompId || '*';
       workspaceLeases.touchHumanActivity(activeProjectId, 'timeline_all', compId);
       const timer = window.setInterval(() => {
         workspaceLeases.touchHumanActivity(activeProjectId, 'timeline_all', compId);
       }, 2000);
       return () => window.clearInterval(timer);
     });
     ```
2. **`StudioInspector.svelte` :** appeler `workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*')` dans `updateClip()` et `updateExtended()`.
3. **`TextAudioTimeline.svelte` :** appeler `workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*')` au début de `startClipDrag` et dans `onMove` (le store throttle déjà à 2 000 ms).
4. **`textAudio.svelte.ts` :** appeler `workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'script', app.activeProject.projectId || '*')` dans `setScriptDraft()`.
5. **`VisualsTimeline.svelte` :**
   - Dans `startPassageDrag`, `startPlacementDrag` et pendant `handleWindowMove` si `dragging.kind !== 'clip'` : appeler `workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'visuals', app.activeProject.projectId || '*')`.
   - Dans `startClipDrag` et pendant `handleWindowMove` si `dragging.kind === 'clip'` : appeler `workspaceLeases.touchHumanActivity(app.activeProject.projectId, 'timeline_all', studio.activeCompId || '*')`.

---

## 2. Étape 2 — Vue Visuels (`StudioVisualsView.svelte` & `VisualsTimeline.svelte`)

1. **Bandeau d'erreur non destructif (`StudioVisualsView.svelte`) :**
   - Remplacer la branche `{:else if visuals.error}` qui détruisait toute la vue par :
     - Si `visuals.error && visuals.state` : afficher un bandeau inline refermable (`class="visuals-error-banner"`, `role="alert"`, fond `var(--error-soft)`, texte `var(--error)`) au-dessus des colonnes avec le message, un bouton **Réessayer** (`void visuals.refresh()`) et un bouton **Fermer** (`visuals.error = null`).
     - Si `visuals.error && !visuals.state` : afficher `.empty-state.error` accompagné d'un bouton **Réessayer**.
2. **Vrai onglet Skills (`StudioVisualsView.svelte`) :**
   - Importer `TabSkills` et `StudioSkillModals`.
   - Dans la branche `{:else}` (onglet `visuals.section === 'skills'`), remplacer le texte statique par `<TabSkills section="visual_research" />` dans `.sections-full`.
   - Monter `<StudioSkillModals section="visual_research" />` en bas de `StudioVisualsView.svelte`.
3. **Raccourcis clavier complets (`StudioVisualsView.svelte`) :**
   - Ajouter `onkeydown={onKeydown}` sur `.visuals-root` (en ignorant `INPUT`, `TEXTAREA`, `SELECT`, `isContentEditable`) :
     - `Ctrl/Cmd + Z` → `studio.undo()` (ou `studio.redo()` avec `Shift`)
     - `Ctrl/Cmd + Y` → `studio.redo()`
     - `Space` → `event.preventDefault(); studio.togglePlay();`
     - `s` (sans `Ctrl/Cmd/Alt`) → si `studio.selectedClipId` appelle `studio.splitAtPlayhead()`, sinon si `visuals.selectedPlacementId` appelle `visuals.splitSelectedPlacement(studio.playheadUs)`
     - `Delete` / `Backspace` → si `studio.selectedClipId` appelle `studio.deleteSelectedClip(false)`, sinon si `visuals.selectedPlacementId` appelle `visuals.deleteSelectedPlacement()`.
4. **Pistes cibles sécurisées (`VisualsTimeline.svelte`) :**
   - Définir `const isTransferableTrack = (track: typeof tracks[number]) => track.kind !== 'audio' && !track.locked;`.
   - Dans le `<select>` de piste cible : désactiver (`disabled={!isTransferableTrack(track)}`) les pistes audio et verrouillées, avec libellé explicite (`(audio)` / `(verrouillée)`).
   - Au clic sur `.vt-head` d'une piste : ne changer `visuals.targetTrackId` que si `isTransferableTrack(track)` est vrai (sinon afficher un `app.notify('info', 'Sélectionne une piste vidéo ou image déverrouillée comme cible.')`).
5. **Voile `visuals` sur la préparation (`VisualsTimeline.svelte`) :**
   - Envelopper les 3 pistes de préparation (`Script / Passages`, `Voix · Waveform`, `Visuels · Recherche`, quand `visuals.preparationExpanded`) dans un `<div class="vt-prep-group" style="position:relative;">` contenant `<ZoneLockShield projectId={app.activeProject.projectId} scope="visuals" resourceId={app.activeProject.projectId || '*'} zoneLabel="Préparation Visuels" />`.
6. **100 % `tokens.css` dans `VisualsTimeline.svelte` :**
   - Remplacer toutes les couleurs hexadécimales en dur (`#ffffff`, `#fff`, `#22c55e`, `#14b8a6`, `#147568`, `#d97706`, `#16a34a`, `#111`) et `rgba(...)` fixes par des variables `tokens.css` (`var(--accent-fg)`, `var(--success)`, `var(--success-soft)`, `var(--warning)`, `var(--warning-soft)`, `var(--accent)`, `var(--accent-soft)`, `var(--bg-panel)`, `var(--text-primary)` via `color-mix(in srgb, ...)`).

---

## 3. Étape 3 — Vue Texte (`textAudio.svelte.ts`, `StudioTextAudioView.svelte`, `TextScriptTab.svelte`, `TextAudioInspector.svelte`, `TextAudioTimeline.svelte`) & Splitters Audio

1. **Synchronisation temps réel + flush sécurisé du script (`textAudio.svelte.ts`) :**
   - Dans `init()` : s'abonner à `bridge.onEvent` sur `'studio.composition.updated'`. Si le `projectId` correspond au projet actif, que `app.isStudio && app.studioView === 'text_audio_workshop'`, et que `!this.busy && !this.scriptSyncPending && !studio.timelineDragActive`, appeler `void this.refresh()`.
   - Ajouter `scriptSyncPending = $state(false);` :
     - Passé à `true` dès `setScriptDraft()`, remis à `false` dans le `finally` de `commitScript()`.
   - Ajouter `async flushScriptDraft(): Promise<void>` : si `this.scriptApplyTimer !== null`, annule le timer et exécute immédiatement `await this.commitScript()`.
   - Appeler `void this.flushScriptDraft()` avant de réinitialiser l'état sur changement de projet (`app.onProjectChanged`) et dans `onDestroy` de `StudioTextAudioView.svelte`.
2. **Indicateur discret de synchro script (`TextScriptTab.svelte`) :**
   - Dans `.script-header`, afficher un indicateur compact : `{textAudio.scriptSyncPending ? 'Enregistrement…' : 'Synchronisé'}` (classe `.script-save-pill` stylée `tokens.css`), et supprimer les fallbacks hexadécimaux `#6aa8ff` / `#e6b34a`.
3. **Ouverture auto *Compréhension* & libellé exact (`TextAudioInspector.svelte`) :**
   - Ajouter un `$effect` mémorisant `lastPassageId` : dès que `textAudio.selectedPassageId` change vers un passage non nul, passer `open.comprehension = true;`.
   - Clarifier le libellé d'accent lorsque `!selectedTokenId` : `(sélectionne un mot-clé dans le passage)` au lieu de `(sélectionne un mot dans la timeline)`.
   - Retirer le fallback `#e6b34a` sur `.insp-diag-sev`.
4. **Bouton Micro utile & couleurs `tokens.css` (`TextAudioTimeline.svelte`) :**
   - Remplacer `toggleMic()` (qui affichait un toast factice *« lot Audio (Vue 5) »*) par une bascule directe :
     ```ts
     function toggleMic(): void {
       app.openStudioView('audio_workshop');
       app.notify('info', 'Atelier Audio ouvert pour l’enregistrement voix-off.');
     }
     ```
   - Remplacer les `rgba(217, 160, 48, ...)` / `rgba(245, 197, 66, ...)` sur `.tt-passage` par `var(--warning)` / `var(--warning-soft)` / `color-mix(in srgb, var(--warning) ...)`.
5. **Splitters `PointerEvent` robustes (`StudioTextAudioView.svelte` & `StudioAudioView.svelte`) :**
   - Migrer `startResize` et `startTimelineResize` de `MouseEvent` (`mousedown`/`mousemove`/`mouseup`) vers `PointerEvent` (`onpointerdown`, `pointermove`, `pointerup`, `pointercancel`, `blur`, + `setPointerCapture` dans un `try/catch`), aligné 1:1 sur `StudioMontageView.svelte`.

---

## 4. Étape 4 — Vue Nettoyage / Code & Artefacts (`StudioCodeArtefactsView.svelte`, `CodeArtefacts*.svelte`, `codeArtefactsStore.svelte.ts`, `studio-code-artefacts.css`, `App.svelte` & CEF)

1. **Boutons destructifs en ROUGE (`studio-code-artefacts.css`, `CodeArtefactsInspectorPanel.svelte`, `CodeArtefactsPurgeModal.svelte`) :**
   - Ajouter dans `studio-code-artefacts.css` :
     ```css
     .ca-action.danger {
       border-color: color-mix(in srgb, var(--error) 45%, transparent);
       background: var(--error-soft);
       color: var(--error);
     }
     .ca-action.danger:hover:not(:disabled) {
       background: color-mix(in srgb, var(--error) 24%, transparent);
     }
     ```
   - Appliquer `class="ca-action danger ca-delete"` aux boutons *« Supprimer définitivement »* et *« Purger … sortie(s) temporaire(s) liée(s) »* dans `CodeArtefactsInspectorPanel.svelte`, ainsi que `class="ca-action danger"` au bouton *« Confirmer la suppression »* dans `CodeArtefactsPurgeModal.svelte`.
2. **Puces de filtres traduites en français (`CodeArtefactsListPanel.svelte`) :**
   - Importer `ARTIFACT_CATEGORIES` et `ARTIFACT_KINDS` depuis `../../../lib/codeArtefactsTypes`.
   - Afficher `Statut : {ARTIFACT_CATEGORIES.find((c) => c.id === s.category)?.label ?? s.category} ×` et `Type : {ARTIFACT_KINDS.find((k) => k.id === s.kindFilter)?.label ?? s.kindFilter} ×`.
3. **Fermeture `Escape` & Occlusion CEF de `CodeArtefactsPurgeModal.svelte` :**
   - Dans `CodeArtefactsPurgeModal.svelte` : ne plus avaler `Escape` sur `<section onkeydown={...}>` ; ajouter `<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && s.pendingDeletePaths.length > 0 && !s.purging) { e.preventDefault(); s.cancelPurge(); } }} />`.
   - Dans `App.svelte` (gestionnaire `Escape`) : ajouter `else if (codeArtefacts.pendingDeletePaths.length > 0 && !codeArtefacts.purging) { codeArtefacts.cancelPurge(); }` avant `app.popover`. *(Importer `codeArtefacts` ou garder le raccourci window du composant prioritaire sans alourdir le bundle d'entrée — privilégier le `<svelte:window>` dans `CodeArtefactsPurgeModal.svelte` + occlusion CEF dans `NavigatorWorkspace.svelte` et `HyperframesStudioWorkspace.svelte` uniquement si `codeArtefacts` est déjà léger, sinon importer `codeArtefacts` proprement dans `NavigatorWorkspace` et `HyperframesStudioWorkspace` : vérifier `dist/` entry size < 320 Ko).*
   - **Occlusion CEF :** dans `NavigatorWorkspace.svelte` (`externalOverlayActive` + `$effect`) et `HyperframesStudioWorkspace.svelte` (`overlayOccluding` + `$effect`), ajouter `codeArtefacts.pendingDeletePaths.length > 0`.
4. **Timeline redimensionnable + `<ZoneLockShield scope="timeline_all" />` (`StudioCodeArtefactsView.svelte`) :**
   - Remplacer `let timelineHeight = 250;` par un `$state` persisté en `localStorage` (`tc_ui_v2_code_artefacts_timeline_height`, borné `160..460`) avec un `<div class="row-resizer">` (`PointerEvent` `pointermove`/`pointerup`/`pointercancel`/`blur`, double-clic réinitialise à `250`).
   - Ajouter `position: relative` sur `.ca-timeline` et monter `<ZoneLockShield projectId={app.activeProject.projectId} scope="timeline_all" resourceId={studio.activeCompId || '*'} zoneLabel="Timeline" />`.
5. **Hygiène & rapport de purge partielle (`CodeArtefactsInspectorPanel.svelte` & `codeArtefactsStore.svelte.ts`) :**
   - Supprimer la variable morte `localRole` dans `CodeArtefactsInspectorPanel.svelte`.
   - Remplacer `navigator.clipboard.writeText(text)` par `app.copyText(text, message)` (qui gère les erreurs WebView2 proprement).
   - Dans `codeArtefactsStore.svelte.ts::confirmPurge()`, quand une erreur interrompt la boucle sur `paths`, indiquer le nombre d'éléments restants non traités (`remaining = paths.length - deleted - 1`) dans `this.error`.

---

## 5. Étape 5 — Vue Montage (`TabMedia.svelte` & `StudioInspector.svelte`)

1. **`TabMedia.svelte` :**
   - Supprimer l'entrée contextuelle morte *« Vectoriser (SVG) »* qui ne déclenchait qu'un toast générique.
   - Sur les boutons `Pixabay` / `Pexels` et `Vidéos` / `Photos` : si la valeur change, réinitialiser `studio.sourcingItems = []; studio.sourcingStatusMsg = '';`.
   - Dans le bloc `!providerKeySaved(studio.sourcingProvider)` : ajouter un bouton **Configurer la clé API** (`onclick={() => app.openScreen('settings')}`).
   - Sur chaque carte `asset.missing` (vue grille et vue liste) : afficher un bouton **Relocaliser** (`onclick={(e) => { e.stopPropagation(); void studio.pickImportMedia(); }}`).
   - Remplacer `rgba(20, 168, 184, 0.08)` par `var(--accent-soft)`.
2. **`StudioInspector.svelte` :**
   - Ajouter `let confirmMultiDelete = $state(false);` réinitialisé automatiquement dans un `$effect` dès que `selectedIds.length` change.
   - Quand `isMultiSelect` est vrai, le clic sur le bouton de suppression (en-tête et panneau) passe au 1er clic en état **Confirmer ({selectedIds.length})**, et n'exécute `studio.deleteSelectedClip(false)` qu'au 2e clic (en sélection simple 1 clip, le comportement reste direct en 1 clic comme avant).
   - Remplacer `rgba(245, 158, 11, 0.12)` dans `.insp-warn` par `var(--warning-soft)`.

---

## 6. Étape 6 — Contrat Parité & Portes de Validation Obligatoires (`--jobs 2`)

1. Ajouter `"resources/ui-v2/src/components/studio/StudioSkillModals.svelte"` dans `expected_paths` de `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`.
2. Exécuter séquentiellement toutes les portes ci-dessous et consigner les compteurs, codes retour et tailles exactes en octets de tous les fichiers créés/modifiés dans `native/track-content-desktop/docs/studio-ux-evolution/LOT-UX1-REPORT.md` :
   1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
   2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
   3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
   4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
   5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **24/24 PASS**
   6. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et vérification que les **9 fichiers protégés (§0.1)** sont strictement intacts.
