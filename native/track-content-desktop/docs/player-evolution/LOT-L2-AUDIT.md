# Audit Architecte — Lot L2 (Canevas interactif & Aides visuelles pro)

- **Date :** 2026-12-06
- **Backend Rust (`studio_timeline_ops.rs`) :** **100 % validé** (`setKeyframes` atomique, `cargo check` / `cargo clippy -- -D warnings` / `cargo test studio_timeline_ops` 9/9 OK).
- **Frontend UI v2 :** 8 défauts d'ergonomie, géométrie et modularité détectés à l'audit ligne par ligne et corrigés directement dans `tc_v1.22.0_l2_audit_fixes.zip`.

## Défauts détectés et corrigés
1. **Ancrage CSS cassé dans `PreviewGuidesMenu.svelte` :** les deux menus (Zoom et Guides) utilisaient `.stage-combo` comme conteneur au lieu de `.stage-pop-anchor` (`position: relative;`) et la classe inexistante `.stage-chip-btn`, provoquant un double fond et un mauvais ancrage des popovers. Corrigé sur `.stage-pop-anchor` + `.stage-combo` + `.stage-menu-row`.
2. **Lecture déclenchée à chaque sélection/drag sur le canevas :** `.stage-hit-box`, `.stage-handle` et `.stage-rotate-handle` bloquaient `onpointerdown` mais pas `onclick`, laissant le clic remonter vers `.stage-frame` (`studio.togglePlay()`). Corrigé par `onclick={(e) => e.stopPropagation()}` + garde `panToolActive || suppressNextFrameClick || editingTextClipId`.
3. **Poignée de rotation et HUD coupés sur les clips plein cadre :** `.stage-frame { overflow: hidden; }` rognait `.stage-rotate-handle` (`top: -26px`), `.stage-transform-hud` (`top: -24px`) et la moitié des 8 poignées d'angle. Résolu en isolant le découpage média dans `.stage-clip-mask` (`overflow: hidden`) tandis que `.stage-frame.is-interactive` passe en `overflow: visible`.
4. **Inflation géométrique lors de la rotation d'un texte/graphique :** `canvasBoxes` mesurait `getBoundingClientRect()` (boîte englobante AABB déjà tournée), faisant gonfler `baseWidth`/`baseHeight` dès qu'un calque pivotait. Remplacé par `dom.offsetWidth / stageScale` et `dom.offsetHeight / stageScale` (dimensions pré-transform strictement invariantes).
5. **Clic autour du cadre inopérant pour désélectionner :** `.stage-zoom-surface` (`width/height: 100%`) interceptait les clics hors cadre, empêchant `e.target === e.currentTarget` de se déclencher sur `.stage-viewport`. Condition étendue à `.stage-zoom-surface`.
6. **Clips Quiz absents de la sélection directe :** `activeQuizzes` n'étaient ni marqués `data-clip-id` ni inclus dans `canvasBoxes`. Intégrés avec transformation temps réel identique aux textes/graphiques.
7. **Édition texte inline & fuites de listeners :** ajout d'un verrou `inlineFinalized` empêchant `onblur` de valider un texte annulé par `Escape`, alignement dynamique de la taille/graisse/rotation du `<textarea>` sur le clip, et ajout des listeners `pointercancel` + `blur` sur tous les drags.
8. **Budget modularité & warnings Svelte :** `StudioPreviewStage.svelte` ramené de **42,6 Ko** (au-dessus de la cible 36 Ko) à **35,8 Ko** via l'extraction de `previewStageModel.ts`, et poignées converties en `<button type="button">` pour supprimer les nouveaux warnings a11y.
