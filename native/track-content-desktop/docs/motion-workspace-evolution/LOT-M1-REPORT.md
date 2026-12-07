# Rapport d'implémentation — Lot M1 : Socle After Effects complet

## 1. Résumé des réalisations

### Micro-finitions M0 (Section 1)
- `MotionRightInspector.svelte` : utilisation systématique de `structuredClone($state.snapshot(selectedGraphic.box_style!.vector_rig!))` avant toute mutation.
- `StudioPreviewStage.svelte` : filtrage de `audioSpecs` par `soloTrackIds` lorsque le mode Solo est actif.
- `previewStageModel.ts` : héritage `transform_groups` (`evaluateEffectiveClipTransform`) appliqué sur `addOverlayBox` et sur `graphicLayers` / `textLayers` dans `captureStageFramePng`.

### Backend Rust (Section 2)
- `src/ui_bridge/studio_timeline_ops.rs` : support des `transform_groups` (`group_id`) dans `handle_composition_update_clip_extended` (y compris `removeKeyframe`), et export `pub(crate) fn parse_animation_property`.
- `src/ui_bridge/studio_motion_ops.rs` : ajout des 3 handlers RPC atomiques (`upsert_transform_group`, `delete_transform_group`, `batch_update_keyframes`), de leurs fonctions pures `apply_*`, et de 5 nouveaux tests unitaires en mémoire pure (10 tests au total).
- `src/ui_bridge/handlers/studio_dispatch.rs` : routage des 3 nouvelles méthodes `studio.composition.*`.
- `src/ui_bridge/parity_contract_tests.rs` : ajout de `motionKeyframeHelpers.ts` dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.

### Frontend UI v2 (Sections 3 à 6)
- **Créé :** `src/components/studio/motion-workspace/motionKeyframeHelpers.ts` (fonctions pures : `MOTION_ANIM_PROPERTIES`, `keyframeSelectionKey`, `computeShiftedFrames`, `computeStretchedFrames`, `sampleCubicBezierSpeed`, `clampBezierHandle`).
- `src/lib/motionWorkspace.svelte.ts` : sélection multiple de clés, presse-papiers keyframes, pistes Shy (`shyTrackIds`, `hideShyTracks`), `selectedGroupId`, `graphMode`, `upsertTransformGroup`, `deleteTransformGroup`, `setClipParentGroup`, `batchUpdateKeyframes`, `copySelectedKeyframes`, `pasteKeyframesAtFrame`, `deleteSelectedKeyframes`, `applyEasyEaseToSelection`.
- `MotionDopeSheetPanel.svelte` : cible unifiée (clip ou Null Object), drag horizontal de clés, `Alt+glisser` (étirement proportionnel), lasso de sélection multiple, Copier/Coller/Suppr/Easy Ease (`F9`).
- `MotionCurvePanel.svelte` : sélecteur de segment, bascule `Courbe (Valeur)` / `Vitesse (Speed)`, poignées Bézier P1/P2 draggables à la souris avec aimantation grille (`Maj`).
- `MotionRightInspector.svelte`, `TimelineTrackHeaders.svelte`, `StudioTimelineStrip.svelte`, `StudioMotionWorkspace.svelte`, `studio-motion-workspace.css` : `+ Null`, `Groupes Parents (Null)`, sélecteur `Parent` & `Fusion` inline, bouton `Shy` (`H`) et masquage des pistes Shy.

---

## 2. Résultats des validations séquentielles (Section 7)

Toutes les commandes ont retourné **code 0** :

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **code retour 0** (`svelte-check found 0 errors and 75 warnings in 33 files`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **code retour 0** (`✓ 347 modules transformed`, `dist/index.html` régénéré).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2`** : **code retour 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** : **code retour 0** (`0 warning`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2`** : **code retour 0** (**10 passed; 0 failed**).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`** : **code retour 0** (**3 passed; 0 failed**).
7. **Budget de modularité :** **0 fichier UI v2 > 46 080 octets (45 Ko)** et **0 fichier `.rs` > 204 800 octets (200 Ko)**.

---

## 3. Revalidation post-audit M1

Les 5 correctifs chirurgicaux de `LOT-M1-AUDIT.md` ont été appliqués :
1. **Correctif 1 (`MotionRightInspector.svelte`) :** remplacement de `BLEND_MODES` en dur par `studio.data?.blendModes` (`mode` snake_case + `label`).
2. **Correctif 2 (`motionKeyframeHelpers.ts`, `motionWorkspace.svelte.ts`, `MotionCurvePanel.svelte`, `studio-motion-workspace.css`) :** ajout de `sampleCubicBezierSpeedProfile` avec `peakMultiplier`, `resolveTargetStartUs` pour les Null Objects, `explicitFrame` sur `applyEasingPresetAtPlayhead`, réinitialisation de `selectedSegmentFrame` au changement de cible/propriété, `viewBox="0 0 260 200"` avec marge Overshoot, et affichage `Pic : {peakMultiplier}×`.
3. **Correctif 3 (`StudioTimelineStrip.svelte`) :** fusion des pistes Shy directement dans `hiddenTrackIds`.
4. **Correctif 4 (`MotionDopeSheetPanel.svelte`, `StudioPreviewStage.svelte`) :** prise en compte de `rowsEl.scrollTop` dans le lasso et filtrage `soloTrackIds` dans `activeGraphics` pour `canvasBoxes` et le mode Fil de fer.
5. **Correctif 5 (`studio_motion_ops.rs`) :** vérification du verrouillage des pistes membres dans `apply_batch_update_keyframes` pour les groupes parents et acceptation des alias `hold` / `cubic_bezier`.

Toutes les validations séquentielles (Section 6) ont retourné **code 0** :
1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **code retour 0** (`svelte-check found 0 errors and 75 warnings in 33 files`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **code retour 0** (`✓ 347 modules transformed`, `dist/index.html` régénéré).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2`** : **code retour 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** : **code retour 0** (`0 warning`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2`** : **code retour 0** (**10 passed; 0 failed**).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`** : **code retour 0** (**3 passed; 0 failed**).
7. **Budget de modularité :** **0 fichier UI v2 > 46 080 octets (45 Ko)** et **0 fichier `.rs` > 204 800 octets (200 Ko)**.
