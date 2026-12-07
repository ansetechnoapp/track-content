# Rapport d'implémentation — Lot M2 : Socle Illustrator complet

## 1. Résumé des réalisations

### Backend Rust (Section 1)
- `src/ui_bridge/studio_motion_ops.rs` : ajout des 2 RPC atomiques `studio.composition.import_svg_graphic` (`parse_svg_markup_to_vector_rig` + `apply_import_svg_graphic`) et `studio.composition.combine_graphics` (`apply_combine_graphics` avec modes `merge` et `subtract` en tracé composé `evenodd`), sans aucune nouvelle dépendance Cargo, et 4 nouveaux tests unitaires en mémoire pure (14 tests au total).
- `src/ui_bridge/handlers/studio_dispatch.rs` : routage de `import_svg_graphic` et `combine_graphics`.
- `src/ui_bridge/parity_contract_tests.rs` : ajout des 3 nouveaux modules UI v2 M2 dans `modularized_ui_bridge_and_ui_v2_submodules_remain_present`.

### Frontend UI v2 (Sections 2 à 5)
- `previewVectorRig.ts` : support `fill-rule="evenodd"` et `view_box` imbriqué sur `VectorRigElement::Path`.
- **Créé :** `motionVectorHelpers.ts` (parseur/sérialiseur `d`, `convertElementToEditablePath`, `simplifyEditablePathRdp`, `buildNormalizedPathClipFromCanvasPoints`, `buildDragShapeSpec`).
- **Créé :** `MotionVectorCanvasOverlay.svelte` (dessin forme par cliquer-glisser `U`, Plume Bézier multi-points `Alt+5`, édition directe des nœuds/poignées `Alt+2` avec aperçu 60 fps via `liveVectorRigOverride`).
- **Créé :** `MotionVectorAppearanceCard.svelte` (gestion multi-éléments, couleurs/contours/épaisseur, Trim Paths animables 1-clic, simplification RDP, conversion en tracé éditable).
- `motionWorkspace.svelte.ts`, `MotionRightInspector.svelte` (pont 1-clic SVG/VTracer), `MotionCanvasRibbon.svelte` (`Nœuds`, `Fusionner`, `Soustraire`), `StudioPreviewStage.svelte`, `StudioMotionWorkspace.svelte`, `studio-motion-workspace.css`.

---

## 2. Résultats des validations séquentielles (Section 6)

Toutes les commandes ont retourné **code 0** :

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **code retour 0** (`svelte-check found 0 errors and 75 warnings in 33 files`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **code retour 0** (`✓ 350 modules transformed`, `dist/index.html` régénéré).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2`** : **code retour 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** : **code retour 0** (`0 warning`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2`** : **code retour 0** (**14 passed; 0 failed**).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2`** : **code retour 0** (**3 passed; 0 failed**).
7. **Budget de modularité :** **0 fichier UI v2 > 46 080 octets (45 Ko)** et **0 fichier `.rs` > 204 800 octets (200 Ko)**.


## 3. Revalidation post-audit M2

- **Date :** 2026-12-07
- **Correctifs appliqués :**
  1. `StudioPreviewStage.svelte` + `previewVectorRig.ts` : ajout de `isVectorOverlayActive` (et `isDrawToolActive`) aux gardes `onclick`/`ondblclick` de `.stage-frame` ; `preserveAspectRatio="none"` sur le `<svg>` imbriqué dans `case 'path'`.
  2. `studio_motion_ops.rs` : résolution/validation `resolve_existing_media_path` + `is_allowed_media_path` dans `handle_composition_import_svg_graphic`, filtrage `flatten_svg_path` (`<= MAX_PATH_SUBPATHS`) + `black`/`white`/`currentcolor` + `<svg` insensible à la casse dans `parse_svg_markup_to_vector_rig`, projection `project_path_d_to_100` pour `Path`/`Line` dans `apply_combine_graphics` (`merge` et `subtract`) avec fallback `Rect` si `vector_rig: None`, et ajout du test `combine_graphics_projects_lines_and_paths_preserving_relative_positions`.
  3. `motionVectorHelpers.ts` + `MotionVectorCanvasOverlay.svelte` : support `S/s`/`T/t` dans `parseEditableSvgPath`, contrainte `aspectRatio` + tous les presets (`rect`, `rounded_rect`, `circle`, `line`, `arrow`, `viewfinder`, `path_wave`) dans `buildDragShapeSpec`, coins arrondis `rx` dans `convertElementToEditablePath`, `safeElIdx` clampé, `keepTool: false`, `stopPropagation` sur `onclick`/`ondblclick`, aperçu live + pilule `L × H %`, poignées tangentes `penNodes`, tracé guide pointillé + double-clic `toggleNodeSmooth` sur les nœuds.
  4. `MotionVectorAppearanceCard.svelte` : suppression d'élément (`×`), `<input type="color">` + chips sémantiques (`accent`, `surface`, `text`, `none`) pour `fill`/`stroke`, champs `rx`, `line_cap`, `alpha`, `trim_start`/`trim_end` statiques et `Easing` pour les plages `Range`.
  5. `StudioMotionWorkspace.svelte` : suppression des branches mortes `shape` et `pen` dans `handleCanvasToolPointerDown`.
- **Validations séquentielles (Section 6) :**
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **0 erreur** (code 0).
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **OK** (code 0, `dist/index.html` régénéré).
  - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` : **OK** (code 0).
  - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` : **0 warning** (code 0).
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` : **15 passed, 0 failed** (code 0).
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` : **3 passed, 0 failed** (code 0).
  - **Budgets de taille :** `0` fichier UI v2 > 46 080 octets (`StudioPreviewStage.svelte` = 42 672 octets), `0` fichier `.rs` > 204 800 octets.
