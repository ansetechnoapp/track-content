# LOT-UX2-SPEC — Allègement Modulaire du Lecteur (`StudioPreviewStage` < 26 Ko) & Assainissement `svelte-check` (0 Error · 0 Warning)

**Destinataire :** Agent d'implémentation local.  
**Date :** 2026-12-14  
**Plan parent :** `native/track-content-desktop/docs/studio-ux-evolution/MASTER-PLAN.md`  
**Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/studio-ux-evolution/LOT-UX2-REPORT.md`

---

## 0. Inventaire, Fichiers Protégés & Objectifs Mesurables

### 0.1 Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER — 0 OCTET AJOUTÉ)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/audio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` *(42 298 o — déjà propre sur `svelte-ignore`, ne pas toucher)*
- `scripts/bridge-watch.ps1`

### 0.2 Objectifs Mesurables & Budgets Stricts
1. **Modularité lecteur central :**
   - `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` : **44 176 o → < 26 000 o** *(gain >= 18 Ko)*.
   - `resources/ui-v2/src/components/studio/preview/previewMediaSync.ts` *(nouveau)* : **< 8 000 o**.
   - `resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte` *(nouveau)* : **< 12 000 o**.
   - `resources/ui-v2/src/components/studio/preview/PreviewExpandedBar.svelte` *(nouveau)* : **< 3 000 o**.
   - Plafonds globaux : **0 fichier Rust > 204 800 o**, **0 fichier UI v2 > 46 080 o**.
2. **Assainissement statique total :**
   - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`svelte-check found 0 errors and 0 warnings`** *(passage de 70 warnings à 0 warning)*.
   - `rg "svelte-ignore [a-z0-9_]+ [a-z0-9_]+" native/track-content-desktop/resources/ui-v2/src` → **0 occurrence** *(toutes les directives multi-codes au format Svelte 5 avec virgules, ou supprimées grâce au balisage sémantique réel)*.
3. **Intégrité fonctionnelle & sécurité :**
   - **0 changement d'API (props/événements)** sur `StudioPreviewStage.svelte` : les 7 vues consommatrices (`StudioMontageView`, `StudioAudioView`, `StudioTextAudioView`, `StudioVisualsView`, `StudioMotionWorkspace`, `StudioComparisonView`, `ExpandedPreviewModal`) ne doivent subir aucune rupture.
   - `0 #[allow(dead_code)]`, `0 std::process::Command::new`, `0` mojibake, `0` nouvelle dépendance.

---

## 1. Étape 1 — Extraction Modulaire de `StudioPreviewStage.svelte` (44,2 Ko → < 26 Ko)

Extraire 3 modules propres sous `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/` sans modifier ni les noms de classes CSS (`.stage-clip-mask`, `.stage-layer-blur-bg`, `.stage-layer-media`, `.stage-graphic-overlay`, `.stage-text-overlay`, `.stage-quiz-card`, `.expanded-controls-bar`) ni les attributs `data-clip-id` utilisés par `buildStageCanvasBoxes` et `captureStageFramePng`.

### 1.1 Nouveau Module Pur `preview/previewMediaSync.ts` (< 8 Ko)
Déplacer hors de `StudioPreviewStage.svelte` :
1. **`isVideoLayerMuted(...)`** : reçoit `comp`, `layer`, `montageSoloMuted`, `mutedTrackIds`, `mutedSourceIds` et retourne `boolean`.
2. **`computeVideoTargetSec(playheadUs, startUs, sourceInUs, clipRate)`** : formule canonique `Math.max(0, ((playheadUs - startUs) * clipRate + sourceInUs) / 1_000_000)` (réutilisée à la fois par `syncPreviewVideoElements` et les callbacks `onloadedmetadata` dans `PreviewCanvasLayers.svelte`).
3. **`computeVisualLayerStyle(...)`** (ancien `layerTransformStyle`) et **`computeOverlayLayerStyle(...)`** (ancien `overlayKeyframeStyle`) : reçoivent un objet de paramètres explicite (`comp`, `playheadUs`, `stageScale`, `liveTransformDraft`, `liveCamera25d`, `liveMaskOverride`, `evaluateProperty`, `trackZIndex`, plus `layer` ou `{ clipId, startUs, trackId }`) et retournent exactement la même chaîne CSS (`applyStageVisualEvaluation` / `applyStageOverlayEvaluation`, fusion `mergedFilter`, `mixBlendMode`, `maskParts.css`).
4. **`syncPreviewVideoElements(...)`** : porte intégralement la boucle de resynchronisation des calques `<video>` (`videoRefs`) et de `blurVideoEl` :
   - Pause immédiate si `isSuspendedByExpanded`.
   - Calcul `masterVol = Math.max(0, Math.min(1, masterVolume * (monitorDim ? 0.2512 : 1.0)))`.
   - Mise à jour `playbackRate` (`[0.25, 4.0]`), `muted`, `volume`, recalage `currentTime` selon `threshold = isPlaying ? 0.12 : 0.03` quand `!el.seeking && el.readyState >= 1`, et `play()`/`pause()`.

### 1.2 Nouveau Composant `preview/PreviewCanvasLayers.svelte` (< 12 Ko)
Déplacer l'intégralité du bloc `<div class="stage-clip-mask"> ... </div>` de `StudioPreviewStage.svelte` dans `PreviewCanvasLayers.svelte` :
- **Props typées :**
  - `comp: ExtendedComposition`, `playheadUs: number`, `playing: boolean`, `isSuspendedByExpanded: boolean`, `stageScale: number`, `stageFrameEl: HTMLElement | null`
  - `activeVisualLayers: StageVisualLayer[]`, `primaryVisual: StageVisualLayer | null`, `activeGraphics`, `activeTexts`, `activeQuizzes`, `textTreatmentMap: Map<string, TextTreatmentEntry>`
  - `activeBgMode: string`, `maxVignette: number`, `previewQuality: 'full' | 'half' | 'quarter'`
  - `anyLoading: boolean`, `firstError: string`
  - `liveTransformDraft: LiveTransformDraft | null`, `editingTextClipId: string | null`, `liveVectorRigOverride`, `overlayPrefs: PreviewOverlayPrefs`, `snapGuides: SnapGuideLine[]`
  - Callbacks/liaisons :
    - `blurVideoEl = $bindable<HTMLVideoElement | null>(null)`
    - `onRegisterVideoEl: (clipId: string, node: HTMLVideoElement | null) => void`
    - `onClipLoadState: (clipId: string, loading: boolean, error?: string | null) => void`
    - `layerTransformStyle: (layer: StageVisualLayer) => string`
    - `overlayKeyframeStyle: (clipId: string, startUs: number, trackId: string) => string`
    - `isVideoLayerMuted: (layer: StageVisualLayer) => boolean`
- **Action Svelte interne `bindVideo(node, clipId)` :** appelle `onRegisterVideoEl(clipId, node)` au montage et `onRegisterVideoEl(clipId, null)` dans `destroy()`.
- **Contenu exact préservé :**
  1. `<MotionStageAtmosphereOverlay layer="backdrop" ... />`
  2. Fond flouté (`activeBgMode === 'blur'` image ou `<video bind:this={blurVideoEl}>` avec `onloadedmetadata` utilisant `computeVideoTargetSec`)
  3. Calques `activeVisualLayers` (`<img>` + `<video>` avec `onloadstart`/`onwaiting`/`oncanplay`/`onloadedmetadata`/`onload`/`onerror` remontant `onClipLoadState` sans muter de prop directement)
  4. Vignette, badge qualité `1/2`/`1/4`, pill `Chargement…`, bandeau `stage-error-banner` (`role="alert"`)
  5. `activeGraphics` (avec `renderVectorRigToSvgMarkup`), `activeTexts` (avec `visibility:hidden` pendant `editingTextClipId`), `activeQuizzes`
  6. `<MotionStageAtmosphereOverlay layer="lights" ... />` et `<PreviewGuidesOverlay ... />`.

### 1.3 Nouveau Composant `preview/PreviewExpandedBar.svelte` (< 3 Ko)
Extraire le bloc `{#if expandedMode} <div class="expanded-controls-bar"> ... </div> {/if}` dans `PreviewExpandedBar.svelte` (`props`: `{ fps: number; hasComp: boolean }`) :
- Conserve les 6 contrôles exacts (Retour au montage, `−1 image`, `+1 image`, `<input type="number">` avec `aria-label="Position en secondes"`, Couper au curseur, Annuler).

### 1.4 Allègement de `StudioPreviewStage.svelte` (< 26 Ko)
- Conserver strictement la même signature `$props()` et tous les effets (`ResizeObserver`, `AudioEngine`, `syncPreviewVideoElements`, `registerPreviewCapture`, zoom/pan, `handleCommitTransform`, `handleCommitInlineText`, `onStageDrop`).
- Monter `<PreviewExpandedBar>` (si `expandedMode`), `<PreviewHeaderBar>`, `<PreviewCanvasLayers>` à la place de `.stage-clip-mask`, puis garder en frères directs dans `.stage-frame` : `.stage-wireframe-layer`, les 3 `<AsyncView>` Motion (`MotionVectorCanvasOverlay`, `MotionPathOverlay`, `MotionMaskOverlay`), `<PreviewTransformOverlay>`, `<MotionStageAtmosphereOverlay layer="handles">`, `<ExpandedPreviewScrubber>` et `<PreviewTransportBar>`.
- Conserver `studio.setTimelineDragActive` / `z-index` / `captureFramePngBase64` 100 % inchangés.

---

## 2. Étape 2 — Assainissement Exhaustif `svelte-check` (70 Warnings → 0 Warning)

Interdiction d'ajouter des `svelte-ignore` abusifs pour cacher de vrais bugs : corriger la cause racine par catégorie, puis vérifier par `pnpm check` jusqu'à **0 erreur et 0 warning**.

### 2.1 Correction des 2 Vrais Bugs de Réactivité (`state_referenced_locally`)
1. **`resources/ui-v2/src/components/studio/text/TextCreativeSystemSection.svelte` :**
   - Remplacer :
     ```ts
     let costProfile = $state(creative.cost_profile ?? 'balanced');
     let intention = $state(creative.intention ?? '');
     let constraints = $state((creative.constraints ?? []).join(', '));
     ```
     par des valeurs initiales neutres (`'balanced'`, `''`, `''`) : le `$effect` déjà présent lignes 27–31 synchronise immédiatement les 3 états dès le premier rendu et à chaque changement de `creative`.
2. **`resources/ui-v2/src/components/motion/MotionTemplatesView.svelte` :**
   - Remplacer :
     ```ts
     let draft = $state<MotionDraft | null>(cloneDraft(data.templateDraft));
     ...
     let latestIncomingSignature = JSON.stringify(data.templateDraft ?? null);
     ```
     par :
     ```ts
     let draft = $state<MotionDraft | null>(null);
     ...
     let latestIncomingSignature = '';
     ```
     (le `$effect` lignes 48–62 compare `signature !== latestIncomingSignature` et hydrate `draft = cloneDraft(incoming)` dès le 1er tick car `JSON.stringify(null)` vaut `'null' !== ''`).

### 2.2 Accessibilité Réelle des Backdrops, Modales & Régions ARIA
1. **Backdrops de popovers (`popover-backdrop`) — 7 occurrences dans 4 fichiers :**
   - Dans `PopoverHost.svelte`, `TabMedia.svelte` (×2), `PreviewGuidesMenu.svelte` (×2) et `PreviewHeaderBar.svelte` (×2) :
     - Remplacer `<div class="popover-backdrop" onclick={...}></div>` (et son `<!-- svelte-ignore ... -->`) par :
       ```svelte
       <button type="button" class="popover-backdrop" aria-label="Fermer" onclick={...}></button>
       ```
     - Vérifier dans `resources/ui-v2/src/styles/shell.css` (ou là où `.popover-backdrop` est défini) que `.popover-backdrop` impose `border: 0; padding: 0; margin: 0; background: transparent; appearance: none;` afin que `<button class="popover-backdrop">` ait exactement le même rendu invisible que `<div>`.
2. **Modales `role="dialog"` sans `tabindex="-1"` ou sur élément `<section>` :**
   - `VideoReviewModals.svelte` (4 dialogues) : ajouter `tabindex="-1"` sur chaque `<div class="vr-modal" role="dialog" ...>` et corriger les `svelte-ignore` sur leurs backdrops/modales.
   - `StudioFrameReviewView.svelte` (ligne ~541) : ajouter `tabindex="-1" aria-label="Aperçu plein écran"` sur `.fullscreen-scrim` (`role="dialog"`).
   - `VoiceLabModal.svelte` (ligne ~94) : ajouter `tabindex="-1"` sur `.vl-backdrop` (`role="dialog"`).
   - `CodeArtefactsPurgeModal.svelte` (ligne ~21) : changer `<section class="ca-modal" role="dialog" ...>` en `<div class="ca-modal" role="dialog" aria-modal="true" aria-labelledby="ca-modal-title" tabindex="-1" onclick={(e) => e.stopPropagation()}>` (supprime le besoin de `a11y_no_noninteractive_element_to_interactive_role`).
   - `JobsTrayPopover.svelte` (ligne ~119) : si `svelte-check` signale `<section class="jobs-tray" role="dialog">`, basculer `<section>` en `<div class="jobs-tray" role="dialog" aria-label="Centre de tâches et agents" tabindex="-1" ...>`.
3. **Rôles redondants :**
   - `TextAudioTimeline.svelte` (ligne ~325) : supprimer `role="region"` sur `<section class="studio-timeline ...">` (redondant avec `<section aria-label="...">`).

### 2.3 Migration des `svelte-ignore` Multi-Codes vers la Syntaxe Svelte 5 (Virgule) & Zéro Warning Résiduel
1. Sur tous les fichiers retournés par `rg "svelte-ignore [a-z0-9_]+ [a-z0-9_]+" native/track-content-desktop/resources/ui-v2/src` (hors `StudioTimelineStrip.svelte` protégé) :
   - Remplacer les séparateurs espaces entre codes par une virgule + espace (`<!-- svelte-ignore code1, code2 -->`), en retirant tout code devenu inutile.
2. Lancer `pnpm --dir native/track-content-desktop/resources/ui-v2 check` :
   - Pour **chaque** warning éventuellement encore affiché (ex. `ReferenceSlotCard.svelte`, `MotionVectorCanvasOverlay.svelte`, `AudioMixerConsole.svelte`, `AudioSourcesTab.svelte`, `AudioTimeline.svelte`, `TimelineContextMenu.svelte`, `TimelineModals.svelte`, `TimelineRuler.svelte`, `TimelineShareBar.svelte`, `TimelineWorkAreaBar.svelte`, `StudioChronologiesStrip.svelte`, `ExpandedPreviewModal.svelte`, `LibraryDrawer.svelte`, `ProjectCreateModal.svelte`, `StudioSkillModals.svelte`, `TabSkills.svelte`, `VisualsTimeline.svelte`, `VideoReviewAnnotationLayer.svelte`, `VideoReviewCompareViewport.svelte`, `StudioMontageView.svelte`, `StudioTextAudioView.svelte`, `StudioAudioView.svelte`, `MotionMaskOverlay.svelte`, `MotionPathOverlay.svelte`, `PreviewTransformOverlay.svelte`, etc.) : appliquer la correction sémantique ou Svelte 5 propre jusqu'à obtenir exactement :
     **`svelte-check found 0 errors and 0 warnings`**.

---

## 3. Étape 3 — Contrat Parité Rust & Portes de Validation Obligatoires (`--jobs 2`)

1. Dans `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`, ajouter les 3 nouveaux modules dans `expected_paths` :
   - `"resources/ui-v2/src/components/studio/preview/previewMediaSync.ts"`
   - `"resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte"`
   - `"resources/ui-v2/src/components/studio/preview/PreviewExpandedBar.svelte"`
2. Exécuter séquentiellement toutes les portes ci-dessous (ne jamais paralléliser Cargo) et consigner les sorties exactes + tailles exactes en octets dans `native/track-content-desktop/docs/studio-ux-evolution/LOT-UX2-REPORT.md` :
   1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **code `0` (`0 errors and 0 warnings`)**
   2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code `0` (`dist/` reconstruit)**
   3. `rg "svelte-ignore [a-z0-9_]+ [a-z0-9_]+" native/track-content-desktop/resources/ui-v2/src` → **0 occurrence**
   4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **code `0` (0 warning)**
   5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests` → **3/3 PASS**
   6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases` → **24/24 PASS**
   7. `powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests` → **PASS (`FAIL: 0, WARN: 0`)**, `StudioPreviewStage.svelte < 26 000` o, `0` fichier Rust > 200 Ko, `0` fichier UI v2 > 45 Ko, et vérification que les **8 fichiers protégés (§0.1)** sont strictement intacts.
