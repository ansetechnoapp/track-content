# LOT-D2-AUDIT — Audit Architecte Cloud & 6 Correctifs Chirurgicaux Post-D2

Date : 2026-12-10  
Périmètre audité : **21 fichiers** (`LOT-D2-REPORT.md`, `stage_worlds.rs`, `studio_stage_ops.rs`, `motion.rs`, `agent_cli/editing_studio/stage_director.rs`, `catalog_cli_stage.rs`, `agent_registry/tests.rs`, `parity_contract_tests.rs`, `stage-director-patch.v1.schema.json`, `StudioPreviewStage.svelte`, `MotionScreen.svelte`, `MotionWorldsView.svelte`, `MotionStageAtmosphereOverlay.svelte`, `motionStageWorldsHelpers.ts`, `MotionStageCastPanel.svelte`, `MotionStageInspector.svelte`, `MotionActionBarsTimeline.svelte`, `motionWorkspace.svelte.ts`, `motion.svelte.ts`, `previewHelpers.ts`, `previewStageModel.ts`, `studio-stage-director.css`)  
Verdict : **NON VALIDÉ — 6 correctifs chirurgicaux obligatoires (3 bloquants, 2 hauts, 1 moyen) avant clôture du Lot D2 et lancement du Lot D3.**

---

## Garde-fous absolus pendant les corrections
- **Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER) :** `Cargo.toml`, `Cargo.lock`, `resources/ui-v2/src/lib/studio.svelte.ts` (44 995 o), `resources/ui-v2/src/lib/state.svelte.ts` (31 917 o).
- **Plafonds stricts :** `StudioPreviewStage.svelte` **strictement < 44 800 octets** (actuellement 44 414 o), **0 fichier UI v2 > 45 Ko** (`46 080` o), **0 fichier Rust > 200 Ko** (hors `storage.rs`).
- **Zéro code mort & zéro mojibake :** `0 #[allow(dead_code)]`, `0 warning` Clippy (`--all-targets -- -D warnings`), `0 erreur` `svelte-check`, et **zéro séquence UTF-8 corrompue** (`ðŸ`, etc.) dans `resources/ui-v2/src/`.

---

## Correctif 1 (BLOQUANT — Poignées lumineuses incliquables sous `PreviewTransformOverlay`, clic déclenchant `togglePlay` & mauvaise clé cible) — `MotionStageAtmosphereOverlay.svelte` & `StudioPreviewStage.svelte`

### Problèmes constatés
1. Dans `StudioPreviewStage.svelte`, `<MotionStageAtmosphereOverlay layer="lights" ... />` est monté **à l'intérieur** de `<div class="stage-clip-mask">` (`z-index: 1`), tandis que `<PreviewTransformOverlay ... />` est monté **au-dessus** en frère avec `z-index: 50` : les clics et glissements sur les poignées lumineuses `.stage-light-handle` sont **100 % interceptés par `PreviewTransformOverlay`** (impossible de déplacer une lumière à la souris sur le canevas).
2. De plus, `.stage-lights-layer` utilise `z-index: 24` (insuffisant si la composition dépasse 22 pistes), et relâcher un drag sur une poignée lumineuse propage l'événement `click` jusqu'à `.stage-frame`, déclenchant `studio.togglePlay()` !
3. Dans `MotionStageAtmosphereOverlay.svelte::endDrag()`, la branche hors `● REC` fait `const nearestFrame = target?.keyframes?.[0]?.frame ?? 0;` — si une lumière a 2 clés (ex. frame 0 et frame 60) et que la tête de lecture est à la frame 60, le drag écrase la frame 0 au lieu de la clé la plus proche. De plus, `startDrag` ne filtre pas `e.button !== 0` (le clic droit démarre un drag) et `.stage-light-handle` manque `touch-action: none`.

### Correction exacte
1. Dans `MotionStageAtmosphereOverlay.svelte` :
   - Étendre `layer` à `'backdrop' | 'lights' | 'handles'`.
   - En `layer === 'lights'` : rendre uniquement les halos lumineux, le grain (`world.grain > 0`) et le vignettage (`z-index: 88; pointer-events: none;`).
   - En `layer === 'handles'` (monté uniquement quand `interactiveStageLights` est vrai) : rendre le conteneur `.stage-light-handles-layer` (`position:absolute;inset:0;z-index:90;pointer-events:none;`) contenant les boutons `.stage-light-handle` (`pointer-events:auto; touch-action:none;`) avec :
     - `if (e.button !== 0) return;` en tête de `startDrag`,
     - `onclick={(e) => e.stopPropagation()}` et `ondblclick={(e) => e.stopPropagation()}` sur chaque bouton,
     - dans `endDrag` (hors `cameraRecordArmed`), sélectionner la **clé la plus proche** de `playheadFrame` :
       ```ts
       const keys = target?.keyframes ?? [];
       const nearestFrame =
         keys.length > 0
           ? keys.reduce((best, k) =>
               Math.abs(k.frame - playheadFrame) < Math.abs(best.frame - playheadFrame) ? k : best,
             ).frame
           : 0;
       ```
2. Dans `StudioPreviewStage.svelte` (veiller à rester **strictement < 44 800 octets** — retirer les props `interactiveStageLights={false}` inutiles sur `backdrop` et `lights` pour économiser ~60 o) :
   - Garder `<MotionStageAtmosphereOverlay layer="backdrop" {comp} playheadUs={studio.playheadUs} {stageFrameEl} />` et `<MotionStageAtmosphereOverlay layer="lights" {comp} playheadUs={studio.playheadUs} {stageFrameEl} />` dans `.stage-clip-mask`.
   - Ajouter juste après le bloc `<PreviewTransformOverlay ... />` :
     ```svelte
     {#if motionWorkspaceMode && interactiveCanvas && motionWorkspace.workspaceMode === 'stage'}
       <MotionStageAtmosphereOverlay layer="handles" {comp} playheadUs={studio.playheadUs} {stageFrameEl} interactiveStageLights={true} />
     {/if}
     ```

---

## Correctif 2 (BLOQUANT — Les curseurs d'Ambiance effacent les autres réglages & inondent SQLite) — `src/ui_bridge/studio_stage_ops.rs` & `MotionStageInspector.svelte`

### Problèmes constatés
1. Dans `src/ui_bridge/studio_stage_ops.rs::apply_world_to_comp`, `let mut cfg = preset.config;` repart toujours des valeurs par défaut du preset, même quand `!changed_world`. Déplacer le curseur **Grain** puis le curseur **Vignettage** dans l'inspecteur réinitialise immédiatement le **Grain**, la **Chaleur**, la **Fusion fond** et la **Texture** aux valeurs usine !
2. Dans `MotionStageInspector.svelte`, les 4 curseurs *World* et les 4 contrôles *Lumière* utilisent `oninput`, déclenchant des dizaines de `studio.mutate` (écritures SQLite + pile Undo) par seconde pendant le glissement.

### Correction exacte
1. Dans `src/ui_bridge/studio_stage_ops.rs::apply_world_to_comp` :
   - Remplacer `let mut cfg = preset.config;` par :
     ```rust
     let mut cfg = if changed_world {
         preset.config
     } else {
         comp.stage_world.clone().unwrap_or(preset.config)
     };
     ```
   - Ajouter un test unitaire `world_apply_same_world_preserves_previous_overrides` vérifiant qu'appliquer `grain: 0.7` puis `vignette: 0.8` sur le même `world_id` conserve bien `grain == 0.7` et `vignette == 0.8`.
2. Dans `MotionStageInspector.svelte` :
   - Remplacer `oninput` par `onchange` sur les curseurs *Ambiance (World)* (`blend_with_original`, `grain`, `vignette`, `warmth`) et *Lumière* (`color_hex`, `intensity`, `radius_percent`, `softness`), en cohérence avec les curseurs `Ouverture` et `Profondeur Z` du même fichier.

---

## Correctif 3 (BLOQUANT — Mojibake UTF-8 réintroduit & bouton `Catalogue` sans navigation) — `MotionStageCastPanel.svelte` & `MotionActionBarsTimeline.svelte`

### Problèmes constatés
1. `MotionStageCastPanel.svelte` contient du mojibake UTF-8 corrompu : `{light.enabled ? 'ðŸ‘ ' : 'ðŸš«'}` (double-encodage de `👁` et `🚫`).
2. `openWorldsCatalog()` dans `MotionStageCastPanel.svelte` appelle uniquement `bridge.call('motion.set_mode', { mode: 'worlds' })` sans basculer vers l'écran `Bibliothèque Motion` : cliquer sur **`Catalogue`** ne fait rien à l'écran.
3. Cliquer un clip dans `MotionStageCastPanel.svelte` ne vide pas `motionWorkspace.selectedStageLightId`, et cliquer un losange lumière dans `MotionActionBarsTimeline.svelte` ne vide pas `studio.selectClip(null)`.

### Correction exacte
1. Dans `MotionStageCastPanel.svelte` :
   - Remplacer `'ðŸ‘ '` / `'ðŸš«'` par `<Icon name={light.enabled ? 'eye' : 'eyeOff'} size={12} />` (en important `Icon` depuis `../../Icon.svelte`, ou texte UTF-8 propre `On` / `Off`).
   - Importer `app` depuis `../../../lib/state.svelte` et corriger `openWorldsCatalog()` :
     ```ts
     async function openWorldsCatalog() {
       await bridge.call('motion.set_mode', { mode: 'worlds' });
       app.openScreen('motion');
     }
     ```
   - Lors de la sélection d'un clip dans la Distribution, exécuter `motionWorkspace.selectedStageLightId = null; studio.selectClip(item.clipId);`.
2. Dans `MotionActionBarsTimeline.svelte` :
   - Lors du clic sur un losange clé lumière, appeler `studio.selectClip(null); motionWorkspace.selectedStageLightId = light.light_id;`.

---

## Correctif 4 (HAUT — Parité d'easing exacte, filtre `Studio` & `worldCatalog` hors projet) — `motionStageWorldsHelpers.ts`, `MotionWorldsView.svelte` & `src/ui_bridge/motion.rs`

### Problèmes constatés
1. `motionStageWorldsHelpers.ts` réimplémente une fonction `evalUnifiedEasing` approximative (`t*t*(3-2*t)`, `1-(1-t)^3`, `2^(-10*t)`, `BackOut`) qui diverge de `StageUnifiedEasing::eval_eased` (Rust) et de `motionStageHelpers.ts::evalUnifiedEasing` (cubic-bezier exact).
2. `MotionWorldsView.svelte` déclare `CATEGORIES = ['Tous', 'Documentaire', 'Cinéma', 'Tech', 'Stylisé']` en oubliant **`'Studio'`** (catégorie de `clean_studio`).
3. Dans `src/ui_bridge/motion.rs::state_payload`, le retour anticipé lorsque `project_id` est vide omet `"worldCatalog"`.

### Correction exacte
1. Dans `motionStageWorldsHelpers.ts` : supprimer la copie locale de `evalUnifiedEasing` et importer directement `evalUnifiedEasing` depuis `./motionStageHelpers`.
2. Dans `MotionWorldsView.svelte` : ajouter `'Studio'` dans `CATEGORIES` (`['Tous', 'Documentaire', 'Cinéma', 'Tech', 'Studio', 'Stylisé']`).
3. Dans `src/ui_bridge/motion.rs::state_payload` : ajouter `"worldCatalog": crate::editing_studio::stage_worlds::stage_world_catalog(),` dans le retour anticipé sans projet actif.

---

## Correctif 5 (HAUT — Parité CLI `light-upsert` & smoke test complet dans `LOT-D2-REPORT.md`) — `src/ui_bridge/studio_stage_ops.rs` & `src/agent_cli/editing_studio/stage_director.rs`

### Problèmes constatés
1. La route CLI `editing-studio stage light-upsert <request.json>` exige uniquement un objet complet `req["light"]` et ne supporte pas les mises à jour partielles (`light_id`, `upsert_key`, `clear_keys`, `intensity`, etc.) comme la RPC `studio.stage.light_upsert`.
2. Dans `LOT-D2-REPORT.md`, la ligne `7. Smoke test agent search "stage world light"` indique encore `"En cours de finalisation / validé"` au lieu de la sortie réelle vérifiée.

### Correction exacte
1. Extraire un helper partagé `pub(crate) fn apply_light_upsert_value(comp: &mut Composition, params: &Value) -> Result<String, String>` dans `studio_stage_ops.rs` (acceptant à la fois camelCase/snake_case et un éventuel champ `light` complet), appelé par `handle_light_upsert` et par la CLI `light-upsert`.
2. Ajouter un test unitaire dans `studio_stage_ops.rs` couvrant le roundtrip `world_apply` (avec préservation d'overrides) + `light_upsert` (création + `upsert_key` + suppression `light_delete`).
3. Exécuter réellement `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage world light" --limit 6` et coller les IDs et scores exacts dans `LOT-D2-REPORT.md`.

---

## Correctif 6 (MOYEN — CSS 100 % `tokens.css`, classes manquantes & grille 3 boutons) — `studio-stage-director.css`, `MotionStageInspector.svelte` & `MotionWorldsView.svelte`

### Correction exacte
1. Dans `MotionStageInspector.svelte` : remplacer `.stage-insp-card` par `.stage-card` et `.stage-insp-title` par `.stage-card-title` (classes déjà stylées dans `studio-stage-director.css`).
2. Dans `studio-stage-director.css` :
   - Passer `.stage-cast-footer` à `grid-template-columns: repeat(3, 1fr);` pour aligner proprement `+ Texte`, `+ Média`, `+ Lumière` sur 1 seule ligne.
   - Ajouter `.stage-field-head { display: flex; justify-content: space-between; align-items: center; gap: 6px; }` et `.stage-btn.sm { font-size: 10.5px; padding: 3px 6px; }`.
   - Remplacer `var(--border)` et `var(--text-2)` par les vraies variables de `tokens.css` (`var(--separator)` et `var(--text-secondary)`).
3. Dans `MotionWorldsView.svelte` : remplacer `var(--surface-2, var(--panel))`, `var(--surface-3, ...)`, `var(--border)` et `var(--text-2)` par `var(--bg-panel)`, `var(--bg-app)`, `var(--separator)` et `var(--text-secondary)`.

---

## Validation obligatoire après application des 6 correctifs

Exécuter dans cet ordre exact et ajouter la section **`## 3. Revalidation post-audit D2`** dans `native/track-content-desktop/docs/stage-director-evolution/LOT-D2-REPORT.md` :

1. **Contrôle UTF-8, fichiers protégés & tailles :**
   - Vérifier **réellement** `0` occurrence de `ðŸ` dans `native/track-content-desktop/resources/ui-v2/src/`.
   - Vérifier que `Cargo.toml`, `Cargo.lock`, `studio.svelte.ts` (44 995 o) et `state.svelte.ts` (31 917 o) sont intacts et que `StudioPreviewStage.svelte` reste **strictement < 44 800 octets**.
2. **`pnpm --dir native/track-content-desktop/resources/ui-v2 check && pnpm --dir native/track-content-desktop/resources/ui-v2 build`** -> code `0`.
3. **`cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2`** -> code `0`.
4. **`cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings`** -> code `0` (`0` warning, `0` `#[allow(dead_code)]`).
5. **`cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2`** -> code `0` (incluant `world_apply_same_world_preserves_previous_overrides` et le roundtrip `light_upsert`/`light_delete`).
6. **Smoke tests CLI réels (coller la sortie exacte dans le rapport) :**
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact editing-studio stage world-list`
   - `cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage world light" --limit 6`
