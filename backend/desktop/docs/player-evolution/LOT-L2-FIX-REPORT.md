# Compte-rendu d'implémentation — Lot L2-FIX : Stabilisation Canevas Interactif, Keyframes & Mutations

**Date :** 2026-12-07  
**Statut :** Terminé — toutes les vérifications sont passées.

---

## 1. Inventaire des fichiers créés / modifiés et tailles UI v2 (< 45 Ko / 46 080 octets)

| Fichier | Rôle | Taille (octets) | Budget (< 46 080 o) |
|---|---|---|---|
| `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewLiveState.svelte.ts` | Nouveau micro-store réactif `previewLive.draft` | 200 | OK |
| `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioTypes.ts` | Typage `KeyframeInterpolationValue` + `KeyframeEntry.interpolation` | 2 925 | OK |
| `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioHelpers.ts` | `normalizeAnimationProperty`, `normalizeKeyframeInterpolation`, `evaluateCubicBezierProgress`, `evaluateAnimatedProperty` | 14 687 | OK |
| `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` | File séquentielle `enqueueMutation` sur `mutate`/`undo`/`redo`/`retrySave` | 46 002 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewTransformHelpers.ts` | `computeHandleResize` ancré coin/bord opposé + `centered`, `hasPositionKeyframes` normalisé, `zIndex` | 10 408 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewStageModel.ts` | Propagation `zIndex` réel via `trackZIndex` et tri croissant | 11 374 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/previewHelpers.ts` | Helper `buildTextTreatmentCss` | 21 070 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/preview/PreviewTransformOverlay.svelte` | Resize ancré, `z-index` dynamique des hit-boxes, `.is-compact-box`, tooltip mis à jour | 17 265 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | Token `transformCommitSeq`, sync `previewLive.draft`, ordre `translate → rotate → scale`, rendu `buildTextTreatmentCss` | 37 478 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorMediaTab.svelte` | Commit atomique `setKeyframes` pour Échelle %, lecture `previewLive.draft`, champ `Rotation (°)`, `Variations & Transform` vidéo uniquement | 13 102 | OK |
| `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorAnimationTab.svelte` | Lecture via `normalizeAnimationProperty` et `normalizeKeyframeInterpolation` | 8 545 | OK |
| `native/track-content-desktop/resources/ui-v2/src/styles/studio-preview-l2.css` | Poignées `10px` + `::after` `inset: -6px`, masquage poignées latérales sur `.is-compact-box` | 5 753 | OK |
| `native/track-content-desktop/src/ui_bridge/studio_timeline_ops.rs` | Tolérance `snake_case`/`PascalCase`, batch `setKeyframes` direct, `apply_reset_transformations`, 2 tests unitaires | — | Rust |

---

## 2. Checklist des 4 piliers

- [x] **Pilier 1 — Contrat de sérialisation Keyframes Rust ↔ UI v2**
  - `KeyframeInterpolationValue` ajouté dans `studioTypes.ts`.
  - `normalizeAnimationProperty`, `normalizeKeyframeInterpolation` et `evaluateCubicBezierProgress` (dichotomie 24 itérations) implémentés dans `studioHelpers.ts`.
  - `evaluateAnimatedProperty`, `InspectorAnimationTab.svelte` et `hasPositionKeyframes` mis à jour.
- [x] **Pilier 2 — File de mutations sérialisée, zéro conflit de révision & optimisation backend Rust**
  - `studio_timeline_ops.rs` : `parse_animation_property` tolère `PascalCase` et `snake_case` ; `apply_set_keyframe_object` insère/met à jour directement dans `composition.keyframes` ; `apply_reset_transformations` gère vidéo, image, quiz, graphique et vide toutes les keyframes du clip ; 2 tests unitaires ajoutés.
  - `studio.svelte.ts` : `enqueueMutation` sérialise `mutate`, `undo`, `redo`, `retrySave` (avec `pushUndoSnapshot()` à l'intérieur de la file).
  - `previewLiveState.svelte.ts` créé et connecté entre `StudioPreviewStage.svelte` (avec `transformCommitSeq`) et `InspectorMediaTab.svelte` (avec `setKeyframes` atomique et champ `Rotation (°)`).
- [x] **Pilier 3 — Physique de redimensionnement naturelle & ergonomie des poignées**
  - `computeHandleResize` ancré sur le coin/bord opposé avec mode centré `Alt` et ratio libre `Shift`.
  - `PreviewTransformOverlay.svelte` conserve `posX`/`posY` ou `xPercent`/`yPercent` et applique `.is-compact-box`.
  - `studio-preview-l2.css` : poignées `10px` avec zone de saisie `::after` étendue (`inset: -6px`) et masquage des poignées latérales sur `.is-compact-box`.
- [x] **Pilier 4 — Cohérence d'empilement (`z-index`), hit-testing exact, ordre transform & rendu `TextTreatment`**
  - `buildStageCanvasBoxes` reçoit `trackZIndex`, renseigne `zIndex` sur chaque boîte et trie par `zIndex` croissant.
  - `PreviewTransformOverlay.svelte` applique `z-index: {20 + box.zIndex}` sur `.stage-hit-box` et `z-index: {Math.max(40, 26 + boxes.length)}` sur `.stage-transform-box`.
  - `StudioPreviewStage.svelte` harmonise `translate → rotate → scale` dans `layerTransformStyle` et `overlayKeyframeStyle`, et applique `buildTextTreatmentCss` sur `.stage-text-overlay`.

---

## 3. Résultats des vérifications

### `pnpm --dir native/track-content-desktop/resources/ui-v2 check`
- **Code retour :** `0`
- **Résultat :** `svelte-check found 0 errors and 79 warnings in 33 files`

### `pnpm --dir native/track-content-desktop/resources/ui-v2 build`
- **Code retour :** `0`
- **Résultat :** `✓ 333 modules transformed.`, `✓ built in 18.27s`, `[ui-v2] index.html autonome (1 script(s) inliné(s))`

### `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`
- **Code retour :** `0`
- **Résultat :** `Finished dev profile [unoptimized + debuginfo] target(s) in 1m 14s`

### `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`
- **Code retour :** `0`
- **Résultat :** `Finished dev profile [unoptimized + debuginfo] target(s) in 2m 39s`

### `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops -- --nocapture`
- **Code retour :** `0`
- **Résultat :** `test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 1785 filtered out; finished in 0.01s`


---

## 4. Revalidation post-audit L2-FIX

Application dans l'ordre des 6 correctifs chirurgicaux de `LOT-L2-FIX-AUDIT.md` :
- **Fix 1 (`StudioPreviewStage.svelte`) :** `draftEpoch` incrémenté sur `onDraftChange` et changement de composition ; `finally` de `handleCommitTransform` ne réinitialise le brouillon que si `commitEpoch === draftEpoch`.
- **Fix 2 (`studio_timeline_ops.rs` + `StudioPreviewStage.svelte`) :** `handle_composition_update_clip_extended` gère `xPercent`/`yPercent` sur `text_clips`, et `handleCommitTransform` envoie un seul appel atomique `studio.updateClipExtended(draft.clipId, patch)`.
- **Fix 3 (`studio-preview-l2.css` + `PreviewTransformOverlay.svelte`) :** `z-index: 1` sur `.stage-clip-mask`, `z-index: 70` sur `.stage-inline-text-editor`, `maxBoxZ` sur `.stage-transform-box` (`Math.max(50, 25 + maxBoxZ)`) et sur `<textarea class="stage-inline-text-editor">` (`Math.max(70, 30 + maxBoxZ)`).
- **Fix 4 (`studioActions.ts` + `studio.svelte.ts`) :** extraction de `copyClipContextJsonAction` et `copyWorkAreaPromptAction` vers `studioActions.ts`.
- **Fix 5 (`studio_timeline_ops.rs`) :** `apply_reset_transformations` restaure la durée vidéo via `TimelineEdit::SetPlaybackRate { playback_rate: 1.0 }`.
- **Fix 6 (`StudioPreviewStage.svelte`, `previewHelpers.ts`, `InspectorAnimationTab.svelte`, `previewTransformHelpers.ts`) :** gestion `.plain` / `text-shadow` avec `txTreatment?.background`, assainissement `font_family` + gardes `outline.width_px > 0` et `frame.width_px > 0`, conservation `...interpCurve(exactKeyAtPlayhead)` sur le champ `Valeur`, clamp garanti dans `round3`.

### Tailles UI v2 post-audit (< 45 Ko / 46 080 octets)
- `studio.svelte.ts` : **44 983 octets** (< 45 000 octets)
- `studioActions.ts` : **28 854 octets**
- `StudioPreviewStage.svelte` : **37 444 octets**
- `PreviewTransformOverlay.svelte` : **17 395 octets**
- `previewHelpers.ts` : **21 226 octets**
- `previewTransformHelpers.ts` : **10 440 octets**
- `InspectorAnimationTab.svelte` : **8 593 octets**
- `studio-preview-l2.css` : **5 767 octets**

### Résultats des commandes post-audit
- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **code 0** (`svelte-check found 0 errors and 79 warnings in 33 files`)
- `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **code 0** (`✓ 333 modules transformed.`, `✓ built in 18.92s`, `dist/index.html` régénéré)
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` : **code 0** (`1m 10s`)
- `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` : **code 0** (`2m 55s`)
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_timeline_ops -- --nocapture` : **code 0** (`15 passed; 0 failed`)
