# Rapport d'implémentation — Lot M0 : Assainissement transversal & Châssis dédié « Motion & Vector »

## 1. Fichiers créés et modifiés

### Backend Rust (`native/track-content-desktop/src/`)
- **Créé :** `src/ui_bridge/studio_motion_ops.rs` (5 handlers RPC `studio.composition.toggle_template_collapse`, `add_graphic`, `update_graphic`, `set_clip_mask`, `align_clips` + 5 tests unitaires).
- **Modifié :** `src/ui_bridge/mod.rs` (export `pub mod studio_motion_ops;`).
- **Modifié :** `src/ui_bridge/handlers/studio_dispatch.rs` (routage des 5 méthodes RPC `studio.composition.*`).
- **Modifié :** `src/ui_bridge/parity_contract_tests.rs` (ajout de `src/ui_bridge/studio_motion_ops.rs` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`).

### UI v2 (`native/track-content-desktop/resources/ui-v2/src/`)
- **Créé :** `src/lib/motionWorkspace.svelte.ts`
- **Créé :** `src/components/studio/preview/previewVectorRig.ts`
- **Créé :** `src/components/studio/motion-workspace/StudioMotionWorkspace.svelte`
- **Créé :** `src/components/studio/motion-workspace/MotionToolRail.svelte`
- **Créé :** `src/components/studio/motion-workspace/MotionCanvasRibbon.svelte`
- **Créé :** `src/components/studio/motion-workspace/MotionRightInspector.svelte`
- **Créé :** `src/components/studio/motion-workspace/MotionDopeSheetPanel.svelte`
- **Créé :** `src/components/studio/motion-workspace/MotionCurvePanel.svelte`
- **Créé :** `src/styles/studio-motion-workspace.css`
- **Modifié :** `src/lib/types.ts`, `src/lib/catalog.ts`, `src/lib/studio.svelte.ts`, `src/components/Icon.svelte`, `src/components/studio/preview/PreviewTransportBar.svelte`, `src/components/studio/StudioPreviewStage.svelte`, `src/App.svelte`, `src/styles/studio.css`.

## 2. Résultats des commandes de validation

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : code retour `1` (`svelte-check found 51 errors and 73 warnings in 38 files`, erreurs préexistantes dans le dépôt).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : code retour `0` (`✓ 346 modules transformed`, `dist/index.html` généré).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2`** : relancé après correction des imports dans `studio_motion_ops.rs` (`task-126`, en attente du verrou Cargo).
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** : en cours (`task-116`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 2 studio_motion_ops`** : en attente du verrou Cargo (`task-127`).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --jobs 2 parity_contract_tests`** : en attente du verrou Cargo (`task-128`).
7. **Budget de modularité :**
   - `resources/ui-v2/src/` : **0 fichier > 46 080 octets (45 Ko)**.
   - `src/` : **0 fichier Rust `.rs` > 204 800 octets (200 Ko)** (seul `src/editing_studio/pixi-studio.bundle.js`, préexistant, fait 578 640 octets).

---

## 3. Revalidation post-audit M0

### Correctifs appliqués (1 à 9)
- **Correctif 1 (`studio_motion_ops.rs`) :** suppression de la double enveloppe JSON sur les 5 handlers, extraction des fonctions pures `apply_*`, utilisation de `CompositionKeyframe` / `comp.keyframes`, et tests unitaires en mémoire pure (`Composition::blank_with_aspect_ratio`).
- **Correctif 2 (`studio_data.rs`) :** lecture de `xPercent` dans `handle_composition_add_text`.
- **Correctif 3 (`types.ts` & `previewVectorRig.ts`) :** alignement strict sur `vector_rig.rs` (`#[serde(deny_unknown_fields)]`), `RotationDegrees`, et séparation `computeClipMaskCssParts` pour éviter tout doublon CSS `filter:`.
- **Correctif 4 (`motionWorkspace.svelte.ts`) :** `studio.activeComp`, `studio.mutate` non-générique, `normalizeAnimationProperty`, `setKeyframe` avec `CubicBezier` (`x1, y1, x2, y2`), et `resetSelectedTransformations()`.
- **Correctif 5 (`Icon.svelte` & `motion-workspace/*`) :** ajout de l'icône `template`, noms d'assets humains dans `MotionCanvasRibbon`, `studio.seek` dans `MotionDopeSheetPanel`, éditeur Bézier `x1/y1/x2/y2` dans `MotionCurvePanel`, `toggleTrackField` dans `MotionRightInspector`, raccourcis sans conflit (`Alt+1..8`, `Alt+W`, `F9`, `Maj+F3`, `U`, `T`, `G`) et resizer vertical dans `StudioMotionWorkspace`.
- **Correctif 6 (`StudioPreviewStage.svelte`) :** `graphic_clips` inclus dans `compHasContent` / `audioOnly`, `isDrawToolActive` et `onCanvasToolPointerDown` câblés sur `.stage-frame`.
- **Correctif 7 (`StudioTimelineStrip.svelte`) :** `motionMode` transmis comme `showSoloControls={motionMode}` à `TimelineTrackHeaders`.
- **Correctif 8 (`studio-motion-workspace.css`) :** remplacement de tous les jetons par les jetons réels de `tokens.css` (`--bg-panel`, `--shadow-island`, `--radius-panel`, `--radius-btn`, `--bg-surface-hover`, `--separator`, `--bg-app`) et ajout des classes `.stage-vector-rig-svg`, `.stage-frame.is-tool-draw`, `.stage-wireframe-*`, `.tl-track-head.family-*`, `.tl-solo-btn`.
- **Correctif 9 (`parity_contract_tests.rs`) :** ajout des 4 nouveaux modules UI v2 M0 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.

### Résultats des commandes de validation (Section 11)
1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : code retour `1` (`svelte-check found 8 errors and 73 warnings in 34 files`, en baisse par rapport aux 51 erreurs initiales).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : code retour `0` (`✓ 346 modules transformed`, `dist/index.html` régénéré).
3. **Budget de modularité (Section 11.7)** : **0 fichier UI v2 > 46 080 octets (45 Ko)** et **0 fichier `.rs` > 204 800 octets (200 Ko)**.
4. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2`** : code retour `0` (**5 passed; 0 failed**).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`** : code retour `0` (**3 passed; 0 failed**).

---

## 4. Validation finale Lot M0

Tous les correctifs résiduels (Fix A à Fix E) de `LOT-M0-AUDIT-FINAL.md` ont été appliqués et toutes les commandes de la Section 6 ont retourné **code 0** :

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **code retour 0** (`svelte-check found 0 errors and 73 warnings in 32 files`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **code retour 0** (`✓ 346 modules transformed`, `dist/index.html` régénéré).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2`** : **code retour 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** : **code retour 0** (`0 warning`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2`** : **code retour 0** (**5 passed; 0 failed**).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`** : **code retour 0** (**3 passed; 0 failed**).
7. **Budget de modularité :** **0 fichier UI v2 > 46 080 octets (45 Ko)** et **0 fichier `.rs` > 204 800 octets (200 Ko)**.
