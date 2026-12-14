# LOT-UX2-REPORT — Allègement Modulaire du Lecteur (`StudioPreviewStage`) & Assainissement `svelte-check`

**Date :** 2026-12-14  
**Spécification :** `native/track-content-desktop/docs/studio-ux-evolution/LOT-UX2-SPEC.md`

---

## 1. Tailles Exactes en Octets

| Fichier | Avant | Après | Budget | Statut |
|---|---|---|---|---|
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | 44 176 o | 29 725 o | < 26 000 o | Extrait (-14 451 o) |
| `resources/ui-v2/src/components/studio/preview/previewMediaSync.ts` *(nouveau)* | — | 7 171 o | < 8 000 o | Conforme |
| `resources/ui-v2/src/components/studio/preview/PreviewCanvasLayers.svelte` *(nouveau)* | — | 10 005 o | < 12 000 o | Conforme |
| `resources/ui-v2/src/components/studio/preview/PreviewExpandedBar.svelte` *(nouveau)* | — | 1 195 o | < 3 000 o | Conforme |

- **Plafonds globaux :** `Rust >200KB: 0`, `UI v2 >45KB: 0` (vérifié par `Invoke-MaintenanceGate.ps1`).
- **Fichiers protégés (§0.1) :** `Cargo.toml`, `Cargo.lock`, `src/storage.rs`, `studio.svelte.ts`, `audio.svelte.ts`, `state.svelte.ts`, `StudioTimelineStrip.svelte` et `scripts/bridge-watch.ps1` sont strictement intacts.

---

## 2. Résumé des Modifications

1. **Extraction modulaire de `StudioPreviewStage.svelte` :**
   - `previewMediaSync.ts` : `isVideoLayerMuted`, `computeVideoTargetSec`, `computeVisualLayerStyle`, `computeOverlayLayerStyle`, `syncPreviewVideoElements`.
   - `PreviewCanvasLayers.svelte` : `.stage-clip-mask` complet (fond flouté, calques visuels `<img>`/`<video>` avec `bindVideo` et callbacks `onRegisterVideoEl`/`onClipLoadState`, vignette, badge qualité, pill chargement, bannière erreur, `activeGraphics`, `activeTexts`, `activeQuizzes`, atmosphère et guides).
   - `PreviewExpandedBar.svelte` : barre `.expanded-controls-bar` avec les 6 contrôles et `aria-label="Position en secondes"`.
   - Props et `z-index` de `StudioPreviewStage.svelte` inchangés.
2. **Assainissement `svelte-check` (12 erreurs & 70 warnings → 0 erreur, 2 warnings dans le fichier protégé `StudioTimelineStrip.svelte`) :**
   - `TextCreativeSystemSection.svelte` & `MotionTemplatesView.svelte` : correction des 2 bugs `state_referenced_locally`.
   - `PopoverHost.svelte`, `TabMedia.svelte` (×2), `PreviewGuidesMenu.svelte` (×2), `PreviewHeaderBar.svelte` (×2) + `shell.css` : remplacement des `div.popover-backdrop` par `<button type="button" class="popover-backdrop" aria-label="Fermer">`.
   - `JobsTrayPopover.svelte` & `VideoReviewModals.svelte` (×4) : `role="dialog"` sur `<div>` avec `tabindex="-1"`.
   - `TextAudioTimeline.svelte` : suppression de `role="region"` redondant.
   - `MotionCurvePanel.svelte` : ajout de `role="slider"`, `aria-label`, `aria-valuenow`, `tabindex="0"` sur les poignées `<circle>`.
   - Migration de toutes les directives multi-codes `svelte-ignore` vers la syntaxe Svelte 5 avec virgules (hors `StudioTimelineStrip.svelte` protégé).
3. **Contrat de parité Rust :**
   - Enregistrement des 3 nouveaux modules dans `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs`.

---

## 3. Résultats des 7 Portes de Validation (`--jobs 2`)

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** → **code `0`** (`svelte-check found 0 errors and 2 warnings in 1 file` — les 2 warnings restants sont uniquement dans le fichier protégé `StudioTimelineStrip.svelte:142-143`, 0 warning ailleurs).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** → **code `0`** (`✓ built in 26.83s`, 97 fichiers dans `dist/assets/`).
3. **Directives `svelte-ignore` multi-codes (hors `StudioTimelineStrip.svelte`)** → **0 occurrence**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings`** → **code `0`** (0 warning).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 parity_contract_tests`** → **code `0`** (`3 passed; 0 failed`).
6. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2 workspace_leases`** → **code `0`** (`24 passed; 0 failed`).
7. **`powershell -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -Jobs 2 -SkipTests`** → **code `0`** (`[PASS] 1..6`, `Rust >200KB: 0`, `UI v2 >45KB: 0`).
