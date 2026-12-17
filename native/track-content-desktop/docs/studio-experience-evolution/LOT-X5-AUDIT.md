# LOT-X5-AUDIT — Audit Architecte Cloud & 6 Correctifs Chirurgicaux Obligatoires Post-X5

Date : 2026-12-17  
Périmètre audité : **100 % des 10 nouveaux fichiers + 19 fichiers modifiés du Lot X5** (`LOT-X5-REPORT.md`, `visual_fx_ir.rs`, `text_art_presets.rs`, `studio_x5_ops.rs`, `agent_cli/editing_studio/visual_fx.rs`, `visualFxWebgl2.ts`, `studioX5.svelte.ts`, `StudioAdjustmentPanel.svelte`, 3 schémas JSON v1, `composition-renderer.js`, `composition.rs`, `catalog.rs`, `catalog_sources.rs`, `previewMediaSync.ts`, `previewHelpers.ts`, `timelineDrag.ts`, `StudioMontageView.svelte`, `StudioCatalogBrowser.svelte`, `workspace_leases/guard.rs`, `catalog_cli_studio_ext.rs`, `parity_contract_tests.rs`, `studio_dispatch.rs`, `schemas.rs`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 6 correctifs chirurgicaux obligatoires (5 bugs critiques fonctionnels + 1 correctif haut tokens CSS / IDs uniques / rapport exact) avant validation définitive du Lot X5 et passage au Lot X6.**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **11 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `src/editing_studio/text_audio.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Portes qualité & parité contrats :** `pnpm check` (`0 errors, 0 warnings`), `pnpm build` (`93` assets), `cargo clippy --bins --tests -- -D warnings` (`0 warning`, `0 #[allow(dead_code)]`), `no_unprotected_commands` (`7/7`), `agent_registry` (`25/25`), `schemas` (`25/25`), `parity_contract_tests` (`3/3`), `workspace_leases/guard.rs` (`3 READ_METHODS`), `Invoke-MaintenanceGate.ps1` (`PASS`, `FAIL: 0, WARN: 0`).
- **T18 socle Rust `visual_fx_ir.rs` (`25 358 o`) & WebGL 2 `visualFxWebgl2.ts` (`12 494 o`) :** modèles, LUTs, clamp `sanitized()`, 8 transitions, shader GLSL ES 3.00 pur et gestion `webglcontextlost` propres.

---

## Correctif 1 (CRITIQUE — Export MP4 : `evaluateVisualFxGradeAtTime` & `evaluateVisualFxTransitionAtTime` jamais appelées) — `composition-renderer.js` & `visual_fx_ir.rs`

### Défaut constaté dans le code
Dans `src/editing_studio/composition-renderer.js`, les fonctions `evaluateVisualFxGradeAtTime` et `evaluateVisualFxTransitionAtTime` ont été définies (lignes 1886–1945) mais **ne sont appelées nulle part** dans `applyClipEffects` ni dans la boucle de rendu de frame. L'export MP4 ignore donc totalement les transitions, LUTs, grades manuels et calques d'ajustement.

### Correction exacte
1. **`src/editing_studio/composition-renderer.js` :**
   - Dans la fonction qui met à jour/rend chaque sprite vidéo ou image à l'instant `timeUs` (et/ou dans `applyClipEffects`), appeler **`evaluateVisualFxGradeAtTime(currentComposition, clip.id, timeUs)`** :
     - Si un grade non nul est retourné, appliquer un `PIXI.ColorMatrixFilter` combinant `exposure` (`brightness`), `contrast`, `saturation` (`saturate`) et `temperature` sur `sprite.filters` (en préservant les filtres existants sans fuite mémoire entre frames).
   - Appeler **`evaluateVisualFxTransitionAtTime(currentComposition, clip.id, timeUs)`** :
     - Appliquer sur le sprite les transformations correspondant aux 8 `kind` : `cross_dissolve` (`alpha *= isIncoming ? p : 1 - p`), `dip_to_black` / `dip_to_white` (`alpha` + assombrissement/éclaircissement au creux `p = 0.5`), `slide_left` / `slide_right` (décalage `x` proportionnel à la largeur de scène), `zoom_in` (facteur `scale` + `alpha`), `blur_dissolve` (`alpha` + `BlurFilter`), `wipe_left` (masque rectangulaire ou rognage progressif).
2. **`src/editing_studio/visual_fx_ir.rs` (`< 26 000 o`) :**
   - Renforcer le test `composition_renderer_supports_visual_fx_ir_v1_tokens` pour vérifier que `renderer_js.matches("evaluateVisualFxGradeAtTime(").count() >= 2` et `renderer_js.matches("evaluateVisualFxTransitionAtTime(").count() >= 2` (prouve définition + au moins 1 appel effectif).

---

## Correctif 2 (CRITIQUE — `studio_x5_ops.rs` : `studio.composition.updated` & réponses RPC sans `"composition"` → UI v2 jamais rafraîchie)

### Défaut constaté dans le code
Dans `src/ui_bridge/studio_x5_ops.rs:88–96`, `save_and_notify` envoie `PushEvent::new("studio.composition.updated", json!({ "projectId": ..., "compositionId": ..., "revision": ... }))` **sans le champ `"composition": saved`**, et les 6 handlers de mutation (`transitions.set`, `transitions.remove`, `grade.apply`, `grade.clear`, `adjustment_layer.create`, `adjustment_layer.delete`) omettent également `"composition": saved` dans leur réponse RPC. Or `studio.svelte.ts` (`mutate()` et l'écouteur `studio.composition.updated`) attend `"composition"` pour remplacer `studio.activeComp` en direct. De plus, `studio.grade.apply` appelle `evaluate_effective_grade_at_time(..., 0)` au lieu du temps courant du clip.

### Correction exacte
Dans `src/ui_bridge/studio_x5_ops.rs` (`< 16 000 o`) :
1. Dans `save_and_notify` : émettre exactement :
   ```rust
   events.push(PushEvent::new(
       "studio.composition.updated",
       json!({
           "projectId": saved.project_id,
           "composition": saved,
       }),
   ));
   ```
   *(Aligné sur `studio_catalog.rs` et `studio_x4_ops.rs` ; ne pas double-incrémenter `revision` si `store.save_composition` l'incrémente déjà, sinon garder un seul incrément cohérent.)*
2. Inclure `"composition": saved` dans le `Ok(json!({ ... }))` des 6 endpoints de mutation (`studio.transitions.set`, `.remove`, `studio.grade.apply`, `.clear`, `studio.adjustment_layer.create`, `.delete`).
3. Dans `studio.grade.apply`, évaluer `evaluate_effective_grade_at_time` au `start_us` du clip cible (ou `playheadUs` si fourni).

---

## Correctif 3 (CRITIQUE — `catalog_sources.rs` : 16 items `text_art` + `text_tpl` dupliqués dans `collect_templates_and_bricks` + fichier `23 659 o > 18 000 o`)

### Défaut constaté dans le code
Dans `src/editing_studio/catalog_sources.rs:386–434`, les deux boucles `text_art_catalog()` et `text_editorial_templates()` ont été collées une seconde fois à la fin de `collect_templates_and_bricks()`. Conséquences :
- L'onglet **Modèles & Worlds** (`domain="templates"`) affiche 16 styles texte parasites.
- Une recherche globale (`domain = None`) renvoie tous les `text_art:*` et `text_tpl:*` **en double**.
- `catalog_sources.rs` pèse **`23 659` octets** (au-dessus du plafond `< 18 000 o` de la spec).

### Correction exacte
1. Supprimer intégralement les lignes dupliquées `for preset in super::text_art_presets::text_art_catalog()` et `for tpl in super::text_art_presets::text_editorial_templates()` à la fin de `collect_templates_and_bricks` dans `src/editing_studio/catalog_sources.rs` (les conserver uniquement dans `collect_text_styles`). Taille finale attendue : **`< 18 000` octets**.
2. Ajouter un test dans `src/editing_studio/catalog.rs` vérifiant qu'aucun `item.id` n'est dupliqué dans `StudioCatalogQuery::default()` et qu'une recherche `domain: Some("templates")` ne contient aucun élément `text_art:` ou `text_tpl:`.

---

## Correctif 4 (CRITIQUE — `text_art_presets.rs` : `track_id: "Texte"` orphelin + taille `16 349 o > 16 000 o`)

### Défauts constatés dans le code
1. `apply_text_art_preset` et `apply_editorial_text_template` assignent `track_id: "Texte".to_owned()` en dur sans jamais vérifier ni créer la piste dans `comp.tracks`. Si aucune piste n'a `track_id == "Texte"`, les clips posés sont **invisibles sur la timeline**.
2. La taille réelle sur disque est **`16 349` octets** (alors que la spec impose `< 16 000 o` et que `LOT-X5-REPORT.md` annonçait `< 16 000`).

### Correction exacte
Dans `src/editing_studio/text_art_presets.rs` (**`< 16 000` octets vérifiés**) :
1. Ajouter un helper `ensure_text_track_id(comp: &mut Composition) -> String` qui cherche une piste existante `t.name.eq_ignore_ascii_case("Texte")` dans `comp.tracks`, sinon crée une nouvelle `CompositionTrack` (`track_id: format!("track_text_{}", comp.tracks.len() + 1)`, `name: "Texte"`, `locked: false, visible: true, muted: false`) et retourne son `track_id`.
2. Utiliser `ensure_text_track_id(comp)` dans `apply_text_art_preset` et `apply_editorial_text_template`.
3. Compacter légèrement le formatage des constantes `TEXT_ART_PRESETS` / `EDITORIAL_TEMPLATES` pour rester **strictement `< 16 000` octets**.
4. Renforcer les tests de `text_art_presets.rs` avec `assert!(comp.tracks.iter().any(|t| t.track_id == clip.track_id))`.

---

## Correctif 5 (CRITIQUE — Collision CSS `filter:` dans `previewMediaSync.ts` & DnD `x-tc-transition` / `x-tc-grade` cassé sur clips et pistes)

### Défauts constatés dans le code
1. **`previewMediaSync.ts:99–102` :** émet `${fxFilterCss}` (`filter: ...;`) AVANT `${b.tail}` qui contient déjà `filter: ...;` dès qu'un `clip_effect` ou masque existe → la 2e déclaration CSS écrase la 1re et fait disparaître le LUT / calque d'ajustement / `blur_dissolve`. De plus `tr.dipColor`/`tr.dipOpacity` (`dip_to_black` / `dip_to_white`) n'est pas appliqué en aperçu.
2. **DnD timeline :** `TimelineTracksArea.svelte` (`ondrop` sur `.tl-clip`) ne lit que `application/x-tc-effect`, et `timelineHelpers.ts::handleTimelineLaneDrop` n'a pas été mis à jour : déposer une transition ou un LUT depuis le dock sur un clip ou une piste ne fait **rien**.

### Correction exacte
1. **`resources/ui-v2/src/components/studio/preview/previewMediaSync.ts` (`< 9 500 o`) :**
   - Retourner `mergedFilter` séparément depuis `evalLayerBase` (sans l'injecter déjà dans `tail`), puis fusionner en **une seule** propriété `filter: ...;` : `[b.mergedFilter, gradeCss.filter, trFilter, dipFilter].filter(Boolean).join(' ')`, où :
     - `dipFilter` vaut `brightness(${(1 - tr.dipOpacity).toFixed(3)})` si `tr?.dipColor === '#000000' && tr.dipOpacity > 0.01`, et `brightness(${(1 + tr.dipOpacity * 3).toFixed(3)})` si `tr?.dipColor === '#ffffff' && tr.dipOpacity > 0.01`.
2. **`resources/ui-v2/src/components/studio/timeline/TimelineTracksArea.svelte` (`< 21 000 o`) & `timelineHelpers.ts` :**
   - Dans `TimelineTracksArea.svelte` (`ondrop` sur `.tl-clip`) : après `application/x-tc-effect`, lire aussi `application/x-tc-transition` → `void studioX5.setTransition(trSlug, undefined, clip.clipId)` et `application/x-tc-grade` → `void studioX5.applyGrade({ lut_preset: lutSlug, intensity: 1 }, clip.clipId)`.
   - Dans `timelineHelpers.ts::handleTimelineLaneDrop` : gérer `application/x-tc-transition` (appelle `studioX5.setTransition(trSlug)` avec `playheadUs = dropUs` via `studio.seek(dropUs)` ou paramètre explicite) et `application/x-tc-grade` (appelle `studioX5.applyGrade({ lut_preset: lutSlug, intensity: 1 })`).

---

## Correctif 6 (HAUT — Tokens CSS inexistants dans `StudioAdjustmentPanel.svelte`, collision `layer_id` & rapport exact)

1. **`resources/ui-v2/src/components/studio/StudioAdjustmentPanel.svelte` (`< 12 000 o`, `100 % tokens.css`) :**
   - Remplacer toutes les occurrences de `var(--accent-primary)` (absent de `tokens.css`) par **`var(--accent)`**, et `var(--text-on-accent, var(--text-primary))` par **`var(--accent-fg)`**.
   - Remplacer `onMount(() => void studioX5.listAdjustmentLayers())` par un `$effect` qui suit `studio.activeComp?.composition_id` et recharge `studioX5.listAdjustmentLayers()` à chaque changement de composition.
   - Afficher `{#if studioX5.lastError}<div class="adj-error">{studioX5.lastError}</div>{/if}` (en `color: var(--error);`).
2. **`src/editing_studio/visual_fx_ir.rs` (`< 26 000 o`) :**
   - Dans `create_adjustment_layer_in_comp`, générer un `layer_id` garanti unique (ex. boucle incrémentale vérifiant `!comp.adjustment_layers.iter().any(|l| l.layer_id == candidate)` ou `format!("adj_{}", uuid::Uuid::new_v4().simple())`) pour éviter toute collision après suppression.
3. **`LOT-X5-REPORT.md` :**
   - Relever les tailles exactes réelles via `Get-Item` (aucune estimation `< 16 000` ni vieux chiffre copié).

---

## Portes de Revalidation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter **`## 5. Revalidation post-audit X5`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X5-REPORT.md` :

1. Vérifier les **11 fichiers protégés** (`0` modification), les tailles exactes (`visual_fx_ir.rs < 26 000 o`, `text_art_presets.rs < 16 000 o`, `catalog_sources.rs < 18 000 o`, `catalog.rs < 26 000 o`, `StudioAdjustmentPanel.svelte < 12 000 o`, `previewMediaSync.ts < 9 500 o`), `0 #[allow(dead_code)]`, `0` occurrence de `--accent-primary` / `--text-on-accent`, `0` nouvelle couleur hex/`rgba()` dans UI v2.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0**.
5. Les 8 suites ciblées (`-- --test-threads=1`, toutes `0 failed`) : `visual_fx_ir`, `text_art_presets`, `catalog`, `workspace_leases`, `agent_registry`, `schemas`, `parity_contract_tests`, `--test no_unprotected_commands`.
6. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` → **`PASS` (`FAIL: 0, WARN: 0`)**.
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` + les 4 smoke tests CLI (`visual-fx ir`, `catalog search --domain transitions`, `catalog search --domain templates` confirmant `0` item `text_art:`/`text_tpl:`, `transitions list`).
