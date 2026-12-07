# Audit Architecte & Correctifs Chirurgicaux — Lot M4

- **Date :** 2026-12-07
- **Verdict d'audit :** **CORRECTIONS CHIRURGICALES REQUISES (4 défauts concrets détectés à la relecture ligne par ligne)**
- **Destinataire :** Agent d'implémentation local.

L'implémentation du Lot M4 compile proprement (`pnpm check` = 0 erreur, `pnpm build` OK, `cargo clippy -- -D warnings` = 0 warning, `studio_motion_ops` 20/20, `parity_contract_tests` 3/3, `motion_studio` 1/1, 0 fichier hors budget avec `StudioPreviewStage.svelte` = 43 394 o et `studio_motion_ops.rs` = 120 636 o), mais l'audit ligne par ligne a mis en évidence **4 défauts concrets** (dont **2 bugs critiques backend** : incrément de `revision` SQLite lors d'une lecture `export_motion_scene_json` provoquant un conflit de révision à la mutation suivante, et mise à jour `snake_case` / création sans `clip_id` cassées dans `apply_motion_scene_json`, plus **3 classes CSS manquantes** sur l'onglet `Studio+`).

Appliquer **strictement dans l'ordre** les 4 correctifs ci-dessous, puis exécuter séquentiellement les validations de la Section 5 et ajouter `## 4. Revalidation post-audit M4` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M4-REPORT.md`.

---

## Correctif 1 (CRITIQUE — Lecture seule sans incrément de révision SQLite) : `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs`

### Problème constaté
1. `handle_composition_export_motion_scene_json` appelle `mutate_composition(...)` pour exécuter `build_motion_scene_json(comp)`. Or `mutate_composition` incrémente `comp.revision` et réécrit SQLite à chaque appel, alors que le frontend ne reçoit pas la nouvelle révision (`bridge.call` en lecture seule). Résultat : **un clic sur « Exporter JSON scène » désynchronise `comp.revision` et déclenche un conflit de révision lors de l'édition suivante**.
2. `handle_composition_bake_audio_reactive` appelle `mutate_composition` **deux fois** (une 1re fois juste pour lire `asset.path` / `asset.duration_us` avant `peak_profile::load_or_build`, ce qui incrémente et écrit SQLite même si `load_or_build` échoue ensuite).
3. Les 4 nouveaux handlers M4 utilisent `"INVALID_PARAMS"` / `"PEAK_PROFILE_ERROR"` en majuscules au lieu de `required_str(...)` et des codes minuscules homogènes (`"invalid_params"`, `"peak_profile_error"`).

### Correction exacte
1. Ajouter un helper de lecture seule dans `studio_motion_ops.rs` s'appuyant sur `StudioStore::open()` (sans aucune écriture ni incrément de révision) :
   ```rust
   fn read_composition_readonly(
       project_id: &str,
       composition_id: &str,
   ) -> Result<Composition, (&'static str, String)> {
       let store = crate::editing_studio::StudioStore::open()
           .map_err(|e| ("storage_error", e))?;
       let list = store
           .list_compositions(project_id)
           .map_err(|e| ("storage_error", e))?;
       list.into_iter()
           .find(|c| c.composition_id == composition_id)
           .ok_or_else(|| (
               "not_found",
               format!("Composition introuvable : {composition_id}"),
           ))
   }
   ```
   *(Adapter le nom de méthode `load_composition` / `list_compositions` si `StudioStore` expose un accesseur direct plus court dans `src/editing_studio/store.rs`.)*
2. Dans `handle_composition_export_motion_scene_json` : remplacer `mutate_composition(...)` par `let comp = read_composition_readonly(project_id, cid)?; Ok(json!({ "scene": build_motion_scene_json(&comp) }))`.
3. Dans `handle_composition_bake_audio_reactive` : remplacer le 1er `mutate_composition(...)` par `let comp_ro = read_composition_readonly(project_id, cid)?;` pour résoudre `(asset_path, asset_duration_us)` avant d'appeler `peak_profile::load_or_build(...)`, puis n'exécuter qu'**un seul** `mutate_composition(...)` pour le bake.
4. Utiliser `required_str(params, "compositionId")?` (ainsi que `"targetClipId"`, `"audioClipId"`) et les codes d'erreur minuscules `"invalid_params"` / `"peak_profile_error"` sur les 4 handlers M4.

---

## Correctif 2 (CRITIQUE — Co-édition JSON `motion-scene-patch.v1` : `snake_case` en mise à jour, `clip_id` auto & validation stricte) : `native/track-content-desktop/src/ui_bridge/studio_motion_ops.rs`

### Problèmes constatés
1. **Mise à jour silencieusement ignorée sur `snake_case` :** `build_motion_scene_json` exporte `color_hex`, `x_percent`, `y_percent`, `box_style`, mais `apply_update_graphic` ne lit que `colorHex`, `xPercent`, `yPercent`, `boxStyle`, `vectorRig`, `placeholderLabel`. Conséquence : exporter le JSON, modifier `color_hex`, `x_percent`, `y_percent` ou `box_style` d'un calque graphique existant puis cliquer « Appliquer patch JSON » **ignore silencieusement toutes ces modifications** (seul `label` est pris en compte) !
2. **Création sans `clip_id` cassée :** lorsque `clip_id` est omis dans `graphics[]` (autorisé par `motion-scene-patch.v1.schema.json`), `apply_motion_scene_json` passe `clip_id: ""`, ce qui fait échouer `comp.validate()`.
3. **Validation silencieusement contournée :** `g.get("box_style").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default()` avale silencieusement un `box_style` / `vector_rig` invalide et n'appelle ni `validate_vector_rig` ni `parse_color`.
4. **Identifiants & garde `is_finite` :** `apply_bake_audio_reactive` et `apply_camera_25d` construisent `keyframe_id` par concaténation de chaînes au lieu d'UUID, et `apply_bake_audio_reactive` ne rejette pas un `amplitude` / `base_value` non fini (`NaN`/`inf`).

### Correction exacte
1. **Dans `apply_update_graphic` :** accepter les alias `snake_case` en plus de `camelCase` :
   - `colorHex` `.or_else(|| params.get("color_hex"))`
   - `xPercent` `.or_else(|| params.get("x_percent"))`
   - `yPercent` `.or_else(|| params.get("y_percent"))`
   - `placeholderLabel` `.or_else(|| params.get("placeholder_label"))`
   - `boxStyle` `.or_else(|| params.get("box_style"))`
   - `vectorRig` `.or_else(|| params.get("vector_rig"))`
2. **Dans `apply_motion_scene_json` (création de `GraphicClip`) :**
   - Générer un ID quand absent :
     `clip_id: clip_id_opt.map(ToString::to_string).unwrap_or_else(|| format!("gfx-{}", uuid::Uuid::new_v4().simple()))`
   - Valider `color_hex` avec `parse_color(&color_hex)` (retourner `Err` si invalide).
   - Désérialiser `box_style` proprement avec `?` (si présent et non null) et valider `if let Some(ref rig) = box_style.vector_rig { validate_vector_rig(rig)?; }`.
3. **Dans `apply_bake_audio_reactive` et `apply_camera_25d` :**
   - Utiliser `uuid::Uuid::new_v4().to_string()` pour chaque nouveau `keyframe_id`.
   - Dans `apply_bake_audio_reactive`, vérifier `if !opts.amplitude.is_finite() || opts.base_value.is_some_and(|v| !v.is_finite()) { return Err("Paramètre numérique audio-réactif invalide.".to_owned()); }`.
4. **Ajouter 1 test unitaire dans `studio_motion_ops.rs` (total : 21 tests) :**
   - `apply_motion_scene_json_updates_existing_graphic_in_snake_case_and_creates_without_clip_id` :
     1. Crée un calque graphique `gfx-edit` (`color_hex: "#22b8cf"`, `x_percent: 50.0`).
     2. Applique un patch `motion-scene-patch.v1` contenant : (a) une mise à jour sur `gfx-edit` en `snake_case` (`color_hex: "#ff5500"`, `x_percent: 25.0`, `box_style: { "width_percent": 40.0 }`) et (b) un second calque **sans `clip_id`**.
     3. Vérifie que `gfx-edit` a bien `color_hex == "#ff5500"`, `x_percent == 25.0`, `width_percent == Some(40.0)`, et que le 2e calque a été créé avec un `clip_id` non vide (`gfx-...`).

---

## Correctif 3 (MAJEUR — Classes CSS manquantes `Studio+` & barre d'onglets sans retour à la ligne) : `native/track-content-desktop/resources/ui-v2/src/styles/studio-motion-workspace.css`

### Problèmes constatés
1. `MotionSuperpowersCard.svelte` applique `.motion-input`, `.motion-primary-btn` et `.motion-muted` qui n'existent pas dans `studio-motion-workspace.css` (rendu HTML natif blanc/gris sur fond sombre).
2. Avec 3 onglets (`Design & Propriétés`, `Pile Calques (Z)`, `Studio+`) dans un inspecteur de `310 px`, `.motion-tab-btn` (`padding: 4px 10px; font-size: 12px`) provoque un retour à la ligne.

### Correction exacte dans `studio-motion-workspace.css`
1. Ajuster `.motion-tab-btn` :
   ```css
   .motion-tab-btn {
     flex: 1 1 auto;
     border: none;
     border-radius: var(--radius-btn, 6px);
     padding: 4px 7px;
     font-size: 11px;
     white-space: nowrap;
     text-align: center;
     background: transparent;
     color: var(--text-secondary);
     cursor: pointer;
   }
   ```
2. Ajouter les règles manquantes pour `Studio+` :
   ```css
   .motion-muted {
     color: var(--text-muted);
   }

   .motion-input {
     width: 100%;
     box-sizing: border-box;
     padding: 4px 6px;
     border-radius: var(--radius-btn, 6px);
     border: 1px solid var(--separator);
     background: var(--bg-panel);
     color: var(--text-primary);
     font-size: 11.5px;
   }

   .motion-primary-btn {
     border: none;
     border-radius: var(--radius-btn, 6px);
     padding: 5px 10px;
     font-size: 11.5px;
     font-weight: 600;
     background: var(--accent, #22b8cf);
     color: #0b0f14;
     cursor: pointer;
   }

   .motion-primary-btn:hover:not(:disabled) {
     filter: brightness(1.08);
   }

   .motion-primary-btn:disabled {
     opacity: 0.45;
     cursor: not-allowed;
   }
   ```

---

## Correctif 4 (ERGONOMIE & SCHÉMA — Libellés audio lisibles, resync `selectedAudioClipId`, toasts & alias interpolation) : `MotionSuperpowersCard.svelte` + `schemas/motion-scene-patch.v1.schema.json`

1. **Dans `MotionSuperpowersCard.svelte` :**
   - Importer `{ app } from '../../../lib/state.svelte';`.
   - Ajouter un helper `audioClipLabel(ac: (typeof audioClips)[number]): string` qui retourne le nom de l'asset (`comp?.assets.find((a) => a.asset_id === ac.asset_id)?.name`) sinon `ac.narration_text?.trim()` sinon `ac.clip_id`, et l'afficher dans `<option value={ac.clip_id}>{audioClipLabel(ac)}</option>`.
   - Corriger le `$effect` sur `audioClips` pour gérer le changement de composition / suppression de clip :
     ```ts
     $effect(() => {
       if (audioClips.length === 0) {
         selectedAudioClipId = '';
       } else if (!audioClips.some((c) => c.clip_id === selectedAudioClipId)) {
         selectedAudioClipId = audioClips[0].clip_id;
       }
     });
     ```
   - Appeler `app.notify('success', ...)` / `app.notify('error', ...)` dans `runBakeAudioReactive`, `commitCamera25d`, `handleExportJson` et `handleApplyJson`.
2. **Dans `native/track-content-desktop/schemas/motion-scene-patch.v1.schema.json` :**
   - Étendre `interpolation.enum` à `["Linear", "Hold", "CubicBezier", "linear", "hold", "cubic_bezier"]` pour refléter exactement `apply_batch_update_keyframes`.

---

## Section 5 — Validations séquentielles obligatoires (TOUTES à code retour 0)

Exécuter **séquentiellement** (une par une) et ajouter `## 4. Revalidation post-audit M4` dans `native/track-content-desktop/docs/motion-workspace-evolution/LOT-M4-REPORT.md` :

1. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **BLOQUANT : code 0 (`0 errors`)**.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **BLOQUANT : code 0**, `dist/index.html` régénéré.
3. `cargo check --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2` → **BLOQUANT : code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests --jobs 2 -- -D warnings` → **BLOQUANT : code 0 (0 warning)**.
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop studio_motion_ops --jobs 2` → **BLOQUANT : 21 passed, 0 failed**.
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests --jobs 2` → **BLOQUANT : 3 passed, 0 failed**.
7. `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop motion_studio --jobs 2` → **BLOQUANT : code 0 (0 failed)**.
8. Vérifier les tailles exactes en octets : **0 fichier UI v2 > 46 080 octets** et **0 fichier `.rs` > 204 800 octets**.
