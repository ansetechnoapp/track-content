# LOT-UX1-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-UX1

Date : 2026-12-14  
Périmètre audité : **23 fichiers** (`LOT-UX1-REPORT.md`, `maintenance-gate-report.md`, `StudioSkillModals.svelte`, `TabSkills.svelte`, `StudioMontageView.svelte`, `StudioMotionWorkspace.svelte`, `TabMedia.svelte`, `StudioInspector.svelte`, `StudioAudioView.svelte`, `StudioVisualsView.svelte`, `VisualsTimeline.svelte`, `visualsTimelineHelpers.ts`, `StudioTextAudioView.svelte`, `TextScriptTab.svelte`, `TextAudioInspector.svelte`, `TextAudioTimeline.svelte`, `textAudio.svelte.ts`, `StudioCodeArtefactsView.svelte`, `CodeArtefactsListPanel.svelte`, `CodeArtefactsInspectorPanel.svelte`, `CodeArtefactsPurgeModal.svelte`, `codeArtefactsStore.svelte.ts`, `studio-code-artefacts.css`, `NavigatorWorkspace.svelte`, `HyperframesStudioWorkspace.svelte`, `types.ts`)  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (2 critiques, 2 hauts, 1 moyen) avant clôture du Lot UX1.**

---

## 0. Garde-fous Absolus Pendant les Corrections

- **9 fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `resources/ui-v2/src/lib/studio.svelte.ts`, `resources/ui-v2/src/lib/audio.svelte.ts`, `resources/ui-v2/src/lib/state.svelte.ts`, `resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`, `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`, `scripts/bridge-watch.ps1`.
- **Sécurité & hygiène :** `0 #[allow(dead_code)]`, `0 std::process::Command::new`, `0` mojibake (`rg "ðŸ"` vide sous `resources/ui-v2/src/components/studio/`), `0` couleur hexadécimale UI en dur dans les composants touchés.
- **Plafonds stricts :** `0` fichier Rust > `204 800` o, `0` fichier UI v2 > `46 080` o (`VisualsTimeline.svelte` < 42 Ko, `StudioVisualsView.svelte` < 24 Ko, `StudioMotionWorkspace.svelte` < 12 Ko, `TabSkills.svelte` < 21 Ko, `TextScriptTab.svelte` < 11 Ko).

---

## Correctif 1 (CRITIQUE — Filtrage des Pistes Audio Inopérant) — `visualsTimelineHelpers.ts` & `VisualsTimeline.svelte`

### Problème constaté
Dans `VisualsTimeline.svelte`, `isTransferableTrack(track)` teste `(track as { kind?: string }).kind !== 'audio' && !track.locked` (idem dans le libellé `<option>`). Or `CompositionTrack` (`resources/ui-v2/src/lib/types.ts:585`) ne possède **aucune propriété `kind`** (uniquement `track_id`, `name`, `visible`, `muted`, `locked`). Conséquence : `.kind` vaut toujours `undefined` et **aucune piste audio n'est jamais désactivée ni marquée `(audio)`**.

### Correction exacte
1. Dans `resources/ui-v2/src/components/studio/visuals/visualsTimelineHelpers.ts`, ajouter et exporter :
   ```ts
   export function isAudioOnlyTrack(
     comp: ExtendedComposition | null,
     track: CompositionTrack,
   ): boolean {
     if (!comp) return /audio|voix|voice|musique|sfx/i.test(track.name);
     const hasVisual =
       comp.video_clips.some((c) => c.track_id === track.track_id) ||
       comp.image_clips.some((c) => c.track_id === track.track_id);
     if (hasVisual) return false;
     const hasAudio = comp.audio_clips.some((c) => c.track_id === track.track_id);
     return hasAudio || /audio|voix|voice|musique|sfx/i.test(track.name);
   }
   ```
2. Dans `resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` :
   - Importer `isAudioOnlyTrack` depuis `'./visualsTimelineHelpers'`.
   - Remplacer `isTransferableTrack(track)` par :
     ```ts
     function isTransferableTrack(track: (typeof tracks)[number]): boolean {
       return !track.locked && !isAudioOnlyTrack(comp, track);
     }
     ```
   - Dans le `<select>` de piste cible, supprimer tout cast `(track as { kind?: string })` et afficher :
     `{track.name}{isAudioOnlyTrack(comp, track) ? ' (audio)' : ''}{track.locked ? ' (verrouillée)' : ''}`.

---

## Correctif 2 (CRITIQUE — Occlusion CEF `$effect` Incomplète) — `NavigatorWorkspace.svelte` & `HyperframesStudioWorkspace.svelte`

### Problème constaté
`codeArtefacts.pendingDeletePaths.length > 0` est bien présent dans `externalOverlayActive` (`NavigatorWorkspace.svelte:65`) et `overlayOccluding` (`HyperframesStudioWorkspace.svelte:44`), mais **omis dans les deux blocs `$effect(() => { ... requestAnimationFrame(syncViewport); })`**. Ouvrir `CodeArtefactsPurgeModal` pendant qu'une surface CEF est active ne relance donc pas `syncViewport()`.

### Correction exacte
1. Dans `resources/ui-v2/src/components/browser/NavigatorWorkspace.svelte` (bloc `$effect` lignes ~154–174) : ajouter `codeArtefacts.pendingDeletePaths.length;` avant `requestAnimationFrame(syncViewport);`.
2. Dans `resources/ui-v2/src/components/hyperframes/HyperframesStudioWorkspace.svelte` (bloc `$effect` lignes ~69–88) : ajouter `codeArtefacts.pendingDeletePaths.length;` avant `requestAnimationFrame(syncViewport);`.

---

## Correctif 3 (HAUT — Mojibake UTF-8, Libellés `visual_research` & Modales Motion) — `TabSkills.svelte`, `TextScriptTab.svelte` & `StudioMotionWorkspace.svelte`

### Problèmes constatés
1. `TabSkills.svelte` conserve **6 séquences mojibake** (`ðŸŒ ` ligne 141, `ðŸ“‹` lignes 208/209/256, `ðŸ“–` ligne 285, `ðŸ—‘` ligne 315) et `TextScriptTab.svelte` en conserve **3** (`ðŸ—‘`, `ðŸ–¼`, `ðŸ”Š` dans `.passage-actions`).
2. Dans `TabSkills.svelte`, `.sk-eyebrow`, `.sk-subtitle` et `.empty-box` ne gèrent pas `section === 'visual_research'` (ni `section === 'audio'` sur `.sk-subtitle`/`.empty-box`), si bien que l'onglet *Skills* de la vue **Visuels** affiche **`SKILLS MONTAGE VIDÉO`**.
3. `StudioMotionWorkspace.svelte` peut ouvrir `<TabSkills />` dans son tiroir gauche (`motionWorkspace.leftDrawerTab === 'Skills'`), mais ne monte pas `<StudioSkillModals section="video_montage" />` : cliquer sur *Ouvrir en grand*, *+ Ajouter* ou *Modifier* dans Motion n'affiche aucune modale.

### Correction exacte
1. Dans `resources/ui-v2/src/components/studio/TabSkills.svelte` :
   - Remplacer toutes les séquences mojibake par des caractères UTF-8 propres (`🌐`, `📋`, `📖`, `🗑`).
   - Ajouter des libellés complets pour les 4 sections (`video_montage`, `text_motion`, `audio`, `visual_research`) sur `.sk-eyebrow` (`SKILLS RECHERCHE VISUELLE`), `.sk-subtitle` et l'état vide `.empty-box` (`Aucun skill dans cette catégorie.`).
2. Dans `resources/ui-v2/src/components/studio/text/TextScriptTab.svelte` :
   - Remplacer les 3 séquences mojibake de `.passage-actions` par des icônes UTF-8 propres (`🗑 Supprimer`, `🖼 Illustrer`, `🔊 Caler un son`).
3. Dans `resources/ui-v2/src/components/studio/motion-workspace/StudioMotionWorkspace.svelte` :
   - Importer `StudioSkillModals` depuis `'../StudioSkillModals.svelte'` et monter `<StudioSkillModals section="video_montage" />` en bas du composant.

---

## Correctif 4 (HAUT — Voile Galerie Visuels, Splitters `PointerEvent` & Nettoyage CSS) — `StudioVisualsView.svelte`, `StudioMotionWorkspace.svelte`, `StudioAudioView.svelte`, `StudioTextAudioView.svelte` & `TextScriptTab.svelte`

### Problèmes constatés
1. Dans `StudioVisualsView.svelte`, `<section class="studio-island gallery">` ne monte pas `<ZoneLockShield scope="visuals" />` : sous bail `visuals`, l'onglet `script_passages` et la préparation timeline sont voilés, mais la galerie reste cliquable.
2. `StudioVisualsView.svelte::startTimelineResize` et `StudioMotionWorkspace.svelte::startVerticalResize` n'utilisent ni `setPointerCapture` ni `pointercancel`/`blur`.
3. Les règles CSS mortes `.skill-md { ... }` subsistent dans `StudioAudioView.svelte` et `StudioTextAudioView.svelte`.
4. `TextScriptTab.svelte` utilise `--bg-panel-raised` (absent de `tokens.css`), `rgba(245, 197, 66, ...)` sur `.passage-card.live`, et des fallbacks `rgba(255, 255, 255, ...)` sur `--border-subtle`.

### Correction exacte
1. Dans `StudioVisualsView.svelte` :
   - Monter `<ZoneLockShield projectId={app.activeProject.projectId} scope="visuals" resourceId={app.activeProject.projectId || '*'} zoneLabel="Galerie Visuels" />` à l'intérieur de `<section class="studio-island gallery">`.
   - Durcir `startTimelineResize` avec `setPointerCapture` (`try/catch`) + cleanup sur `pointerup`, `pointercancel` et `blur`.
2. Dans `StudioMotionWorkspace.svelte` :
   - Durcir `startVerticalResize` avec `if (e.button !== 0) return;`, `setPointerCapture` (`try/catch`) + cleanup sur `pointerup`, `pointercancel` et `blur`.
3. Dans `StudioAudioView.svelte` et `StudioTextAudioView.svelte` :
   - Supprimer les blocs CSS morts `.skill-md { ... }`.
4. Dans `TextScriptTab.svelte` :
   - Remplacer `var(--bg-panel-raised, rgba(255, 255, 255, 0.02))` par `var(--bg-surface)`.
   - Remplacer `rgba(245, 197, 66, 0.14)` et `rgba(245, 197, 66, 0.55)` sur `.passage-card.live` par `var(--warning-soft)` et `color-mix(in srgb, var(--warning) 55%, transparent)`.
   - Remplacer `var(--border-subtle, rgba(255, 255, 255, ...))` par `var(--border-subtle)`.

---

## Correctif 5 (MOYEN — Flush Script Sûr sur Changement de Projet & Finitions Nettoyage) — `textAudio.svelte.ts`, `CodeArtefactsListPanel.svelte` & `CodeArtefactsPurgeModal.svelte`

### Problèmes constatés
1. Dans `textAudio.svelte.ts::init()`, `app.onProjectChanged` appelle `void this.flushScriptDraft()` sans l'attendre puis pose immédiatement `this.state = null;` : `commitScript()` sort alors sur `if (!this.textAudio) return;` avant d'envoyer le RPC, perdant les frappes des 700 dernières ms.
2. Dans `CodeArtefactsListPanel.svelte::scope()`, le titre de section affiche encore la clé anglaise brute (`s.category.replaceAll('_', ' ').toUpperCase()` → `PURGEABLE TEMP`, `BUILD CODE`).
3. Dans `CodeArtefactsPurgeModal.svelte`, le clic sur `.ca-modal-scrim` appelle `s.cancelPurge()` sans vérifier `!s.purging`.

### Correction exacte
1. Dans `resources/ui-v2/src/lib/textAudio.svelte.ts` :
   - Dans `flushScriptDraft()`, capturer de manière **synchrone** avant toute réinitialisation `{ projectId: app.activeProject.projectId, compositionId: this.state?.compositionId, sync: this.textAudio?.script_timeline_sync ?? false, savedScript: this.textAudio?.script ?? '', draft: this.scriptDraft }`, annuler `this.scriptApplyTimer`, remettre `this.scriptSyncPending = false`, et si `projectId && compositionId && draft !== savedScript`, envoyer directement `bridge.call('studio.text_audio.apply', { projectId, compositionId, operations: [{ action: sync ? 'reconcile_script_live' : 'set_script', text: draft }] })` (sans écraser l'état du nouveau projet si `app.activeProject.projectId !== projectId` au retour du RPC).
   - Dans `app.onProjectChanged`, appeler `void this.flushScriptDraft();` avant `this.state = null;` (le snapshot ayant déjà été capturé de façon synchrone avant la réinitialisation).
2. Dans `resources/ui-v2/src/components/studio/code-artefacts/CodeArtefactsListPanel.svelte` :
   - Dans `scope()`, utiliser `(ARTIFACT_CATEGORIES.find((c) => c.id === s.category)?.label ?? s.category).toUpperCase()`.
3. Dans `resources/ui-v2/src/components/studio/code-artefacts/CodeArtefactsPurgeModal.svelte` :
   - Remplacer `onclick={() => s.cancelPurge()}` sur `.ca-modal-scrim` par `onclick={() => { if (!s.purging) s.cancelPurge(); }}` (et même garde sur `onkeydown` du scrim).

---

## Validation Obligatoire Post-Audit (Séquentielle `--jobs 2`)

Exécuter les 6 portes ci-dessous + le contrôle `rg "ðŸ"` (doit retourner 0 ligne sous `resources/ui-v2/src/components/studio/`) et ajouter **`## 5. Revalidation Post-Audit UX1`** (avec compteurs et tailles exactes en octets) dans `native/track-content-desktop/docs/studio-ux-evolution/LOT-UX1-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 erreur**
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0** (`dist/` reconstruit)
3. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **0 warning**
4. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **24/24 PASS**
6. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et les **9 fichiers protégés (§0)** strictement intacts.
