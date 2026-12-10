# LOT-S2-REPORT — SSOT Timelines, Invalidation par Révision, Modularité `state.svelte.ts` & Parcours Production / Motion

Date : 2026-12-09  
Statut : **VALIDÉ (6/6 portes à code retour 0)**

---

## 1. Inventaire des fichiers & tailles exactes

### Nouveaux fichiers UI v2 créés
- `native/track-content-desktop/resources/ui-v2/src/lib/state/shellPushHandlers.ts` : **6 739 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/state/shellActions.ts` : **6 471 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/studio/timelineViewport.svelte.ts` : **1 486 octets**

### Fichier Rust modifié
- `native/track-content-desktop/src/ui_bridge/parity_contract_tests.rs` : **6 668 octets**

### Fichiers UI v2 modifiés
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts` : **34 042 octets** *(abaissé depuis 43 159 o ; note : reste sous le plafond 46 080 o, légèrement au-dessus de 32 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte` : **42 109 octets** *(≤ 43 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/audio/AudioTimeline.svelte` : **39 872 octets** *(≤ 41 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/text/TextAudioTimeline.svelte` : **25 195 octets** *(≤ 27 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/components/studio/visuals/VisualsTimeline.svelte` : **38 045 octets** *(≤ 40 Ko)*
- `native/track-content-desktop/resources/ui-v2/src/lib/visualsStore.svelte.ts` : **12 791 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/frameReviewStore.svelte.ts` : **11 830 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/codeArtefactsStore.svelte.ts` : **16 968 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/scripts.svelte.ts` : **19 061 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionScreen.svelte` : **6 140 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionPlanStep.svelte` : **11 357 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/production/ProductionReviewStep.svelte` : **6 049 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/catalog.ts` : **20 259 octets**
- `native/track-content-desktop/resources/ui-v2/src/lib/activityBar.ts` : **3 297 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/Sidebar.svelte` : **21 511 octets**
- `native/track-content-desktop/resources/ui-v2/src/components/motion/MotionScreen.svelte` : **5 589 octets**

### Fichiers intouchés (garde-fous respectés)
- `native/track-content-desktop/Cargo.toml` : non modifié.
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts` : **44 995 octets** (non modifié).
- `StudioPreviewStage.svelte` & `studio_motion_ops.rs` : non modifiés.

---

## 2. Portes de validation (Étape 6)

1. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check`** : **code 0** (`svelte-check found 0 errors and 75 warnings in 34 files`).
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 build`** : **code 0** (`dist/index.html` régénéré, `✓ 365 modules transformed`).
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** : **code 0**.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** : **code 0** (0 warning, 0 `#[allow(dead_code)]` ajouté).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** : **code 0** (`1282 passed; 0 failed; 3 ignored`).
6. **Contrôle modularité strict** :
   - 0 fichier UI v2 > 46 080 octets (`ui_oversize: []`).
   - 0 fichier `.rs` > 204 800 octets (`rs_oversize: []`).

---

## 3. Points d'attention pour le Lot U1
- `state.svelte.ts` est descendu à **34 042 octets** (gain de ~9,1 Ko) ; si le Lot U1 y ajoute de nouveaux états, extraire également les helpers Dossier/Search dans `state/` pour repasser sous 32 Ko.
- `studio.svelte.ts` reste à **44 995 octets** (plafond 46 080 o) : toute évolution future devra passer par un sous-module `lib/studio/`.

---

## 4. Revalidation post-audit S2

Les 5 correctifs chirurgicaux de `LOT-S2-AUDIT.md` ont été appliqués et revalidés séquentiellement :

1. **Correctif 1 (Drag / Listener Leak `TextAudioTimeline.svelte`) :** Remplacement des listeners anonymes par `cleanup` / `onPointerUp` / `onCancel` nommés, et restauration des styles `left` / `width` uniquement sur annulation (`onCancel`).
2. **Correctif 2 (*Optimistic Drag Lock* & annulation `pointercancel`/`blur`) :**
   - `VisualsTimeline.svelte` : ajout de `studio.setTimelineDragActive(true)` dans `startPlacementDrag` et `startClipDrag`, et branchement de `handleWindowCancel` sur `onpointercancel` / `onblur`.
   - `AudioTimeline.svelte` : suppression du doublon `setTimelineDragActive(true)` dans `startEnvelopeDrag`, et séparation `onPointerUp` (commit) vs `onCancel` (annulation sans `updateClip`).
3. **Correctif 3 (Invalidation cache par `compositionRevision`) :**
   - `codeArtefactsStore.svelte.ts` : vérification `compositionRevision === currentRev` dans `activateProject()` et le `setTimeout` de `prefetchProject()`.
   - `visualsStore.svelte.ts` & `frameReviewStore.svelte.ts` : invalidation systématique des entrées `this.cache` correspondant à `msg.projectId` (`${msg.projectId}::`), indépendamment du projet actif.
4. **Correctif 4 (Bornes zoom SSOT `StudioTimelineStrip.svelte`) :** Alignement `MIN_PX_PER_SEC = TIMELINE_MIN_PX_PER_SEC` (`2`) et `MAX_PX_PER_SEC = TIMELINE_MAX_PX_PER_SEC` (`600`), avec clamp bidirectionnel dans le `$effect`.
5. **Correctif 5 (Budget `state.svelte.ts` ≤ 32 Ko & jeton CSS `MotionScreen.svelte`) :**
   - Extraction de `loadDossierListAction`, `loadDossierAction`, `toggleStudioViewAction`, `resetStudioViewsAction`, `setAppearanceAction`, `setDensityAction`, `setBrowserRestoreTabsAction`, `resetLayoutAction` dans `shellActions.ts`.
   - `MotionScreen.svelte` : remplacement de `--status-error` par `--error` sur `.motion-error`.

### Résultats des portes de revalidation
- `pnpm --dir native/track-content-desktop/resources/ui-v2 check` : **code 0** (`0 errors`)
- `pnpm --dir native/track-content-desktop/resources/ui-v2 build` : **code 0** (`dist/index.html` régénéré)
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2` : **code 0**
- `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings` : **code 0** (0 warning, 0 `#[allow(dead_code)]` ajouté)
- `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2` : **code 0** (`1282 passed; 0 failed; 3 ignored`)
- **Modularité :** `state.svelte.ts` = **31 573 octets** (≤ 32 000 o), `shellActions.ts` = **14 525 octets**, `shellPushHandlers.ts` = **6 739 octets**, 0 fichier UI v2 > 46 080 octets, 0 fichier `.rs` > 204 800 octets.
