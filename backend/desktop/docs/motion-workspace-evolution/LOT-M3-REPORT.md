# Rapport d'implémentation — Lot M3 : Masques interactifs sur canevas, Motion Path spatial & Mode Isolation

- **Date :** 2026-12-07
- **Statut :** **VALIDÉ** (toutes les validations Section 6 à code retour `0`, 0 fichier hors budget)

## 1. Résumé des réalisations

1. **Micro-finitions M2 & Hygiène de taille :**
   - Extraction des 4 règles `<style>` de `StudioPreviewStage.svelte` vers `src/styles/studio-preview.css`.
   - Ajout de `.motion-drag-dims`, `.motion-mask-overlay`, `.motion-mask-handle`, `.motion-path-overlay`, `.motion-path-key`, `.motion-crumb-btn` et `.motion-isolation-pill` dans `src/styles/studio-motion-workspace.css`.
2. **Store d'Isolation, Masque live & Trajectoire (`src/lib/motionWorkspace.svelte.ts`) :**
   - Ajout de `liveMaskOverride`, `showMotionPath`, `isolationContext`, `effectiveSoloTrackSet`, `collectTrackIdsForClips`, `enterTemplateIsolation`, `enterGroupIsolation`, `exitIsolation` et `findIsolationTargetForClip`.
   - Réinitialisation de `liveMaskOverride` et `isolationContext` dans `syncCompositionContext`.
3. **Masques interactifs sur le canevas :**
   - `motionMaskHelpers.ts` : `computeClipStageBoundsPct`, `maskToCanvasRect`, `canvasPointToMaskPct`, `buildMaskFromCanvasDrag`, `resizeMaskByHandle`.
   - `MotionMaskOverlay.svelte` : dessin par cliquer-glisser (ou clic simple 60% × 60%), déplacement, 8 poignées de redimensionnement (`Maj` proportionnel), poignée de rayon d'angle (`rounded_rect`), aperçu 60 fps via `liveMaskOverride`, barre flottante (Forme, Inverser, Adoucir, Supprimer) et `stopPropagation()` sur clic/double-clic.
4. **Trajectoire spatiale (`MotionPathOverlay.svelte` + `motionPathHelpers.ts`) :**
   - Collecte des clés `PositionX`/`PositionY`, échantillonnage de courbe et points de cadence, mise en évidence de la frame courante, clic pour sauter à la frame clé, drag direct avec pilule `F{frame} · X · Y` et commit atomique via `batchUpdateKeyframes`.
5. **Intégration Stage, Ruban, Inspecteur, Timeline & Contrats :**
   - `StudioPreviewStage.svelte` : props `liveMaskOverride` et `showMotionPath`, résolution `effectiveMask` dans `layerTransformStyle` et `overlayKeyframeStyle`, montage de `<MotionPathOverlay>` et `<MotionMaskOverlay>`.
   - `MotionCanvasRibbon.svelte` : fil d'Ariane cliquable en mode Isolation, bouton contextuel `Isoler`, toggle `Trajectoire`.
   - `MotionRightInspector.svelte` : bouton `Isoler` sur chaque carte de `Groupes Parents (Null)`.
   - `StudioTimelineStrip.svelte` & `TimelineTrackHeaders.svelte` : filtrage `hiddenTrackIds` en mode Isolation et bouton `Isoler` sur les pistes maîtres de gabarit.
   - `StudioMotionWorkspace.svelte` : passage de `effectiveSoloTrackSet`, `liveMaskOverride`, `showMotionPath`, sortie d'isolation sur `Escape`, nettoyage de `handleCanvasToolPointerDown`.
   - `parity_contract_tests.rs` : ajout des 4 nouveaux fichiers UI v2 M3.

## 2. Validations séquentielles (Section 6)

| Commande | Résultat | Code retour |
|---|---|---|
| `pnpm --dir native/track-content-desktop/resources/ui-v2 check` | `0 errors` (78 warnings préexistants) | `0` |
| `pnpm --dir native/track-content-desktop/resources/ui-v2 build` | `dist/index.html` régénéré | `0` |
| `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` | OK | `0` |
| `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` | `0 warning` | `0` |
| `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` | `15 passed, 0 failed` | `0` |
| `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` | `3 passed, 0 failed` | `0` |

## 3. Tailles exactes des fichiers (Budgets < 46 080 o / < 204 800 o)

- **Fichiers UI v2 > 46 080 octets :** `0`
- **Fichiers `.rs` > 204 800 octets :** `0`
- `StudioPreviewStage.svelte` : `42 995` octets
- `StudioTimelineStrip.svelte` : `41 252` octets
- `MotionMaskOverlay.svelte` : `11 587` octets
- `motionMaskHelpers.ts` : `4 457` octets
- `MotionPathOverlay.svelte` : `4 830` octets
- `motionPathHelpers.ts` : `5 275` octets


## 4. Revalidation post-audit M3

- **Date :** 2026-12-07
- **Correctifs appliqués :**
  1. **Correctif 1 (`motionPathHelpers.ts`, `MotionPathOverlay.svelte`) :** calcul du FPS réel depuis `fps_num / fps_den`, résolution de `startUs` pour les `transform_groups` (`min(member.start_us)`), préservation de l'interpolation et des poignées Bézier via `resolveExistingInterpolation` + `normalizeKeyframeInterpolation`, suppression de l'import inutilisé `Composition`, et blocage de la propagation `onclick` / `ondblclick` sur `.motion-path-key`.
  2. **Correctif 2 (`MotionMaskOverlay.svelte`, `motionMaskHelpers.ts`) :** garde `.closest('.motion-pen-bar')` dans `handleOverlayPointerDown`, nettoyage de `liveMaskOverride` dans `onDestroy`, suivi `moved` dans `startMoveMask` / `startResizeMask` / `startCornerRadiusDrag` pour éviter les RPC parasites au simple clic, moyenne des deltas dans `startCornerRadiusDrag`, pilule `.motion-drag-dims` en drag de masque, directive `a11y_click_events_have_key_events`, et bornage des bords opposés fixes (`origLeft` / `origRight` / `origTop` / `origBottom`) dans `resizeMaskByHandle`.
  3. **Correctif 3 (`motionWorkspace.svelte.ts`) :** `studio.selectClip(inst.master_clip_id)` dans `enterTemplateIsolation` et sortie d'isolation dans `deleteTransformGroup` si le groupe supprimé est isolé.
  4. **Correctif 4 (`StudioMotionWorkspace.svelte`) :** suppression du bloc dupliqué dans `handleKeyDown` et placement de la sortie d'isolation sur `Escape` après la garde unifiée `target` (`INPUT`, `TEXTAREA`, `SELECT`, `isContentEditable`).
- **Validations séquentielles (Section 5) :**
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : code `0` (`0 errors`)
  - `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : code `0` (`dist/index.html` régénéré)
  - `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` : code `0`
  - `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` : code `0` (`0 warning`)
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` : code `0` (`15 passed; 0 failed`)
  - `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` : code `0` (`3 passed; 0 failed`)
  - **Budgets de taille :** `0` fichier UI v2 > `46 080` octets ; `0` fichier `.rs` > `204 800` octets.
