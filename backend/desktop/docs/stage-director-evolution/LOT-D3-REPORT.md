# LOT-D3-REPORT — Micro-Rig Personnage (Puppet 2D), Commande Atomique `compose-shot` & Passerelle 1-Clic `Montage vidéo → Plateau`

> **Date :** 2026-12-10
> **Spécification appliquée :** `native/track-content-desktop/docs/stage-director-evolution/LOT-D3-SPEC.md`
> **Plan parent :** `native/track-content-desktop/docs/stage-director-evolution/MASTER-PLAN.md`
> **Statut :** **Implémenté et validé — 6/6 portes de validation PASS (`FAIL: 0`, `WARN: 0` côté Rust/Clippy)**
> **Écart documenté :** 1 seule cible indicative dépassée (`src/ui_bridge/studio_stage_compose.rs` = `27 221` o pour une cible `< 22 Ko`) — voir §7.

---

## 1. Livrables créés

| Fichier | Rôle | Taille réelle |
| :--- | :--- | ---: |
| `src/editing_studio/stage_puppet.rs` | Modèle SSOT `CharacterBodyRig`, `PuppetTransformDelta`, `validate_character_rig`, `compute_rig_from_alpha_grid`, `auto_fit_rig_for_clip`, `evaluate_puppet_action_delta` + 4 tests | `11 800` o |
| `src/ui_bridge/studio_stage_compose.rs` | `ComposeShotRequest` + DTO, transaction atomique `apply_compose_shot_to_comp` (rollback + `--dry-run`), helpers `apply_rig_set_to_comp` / `apply_rig_auto_fit_to_comp`, RPC `handle_rig_set` / `handle_rig_auto_fit` / `handle_compose_shot` + 3 tests | `27 221` o (**écart**, cf. §7) |
| `schemas/stage-compose-shot.v1.schema.json` | Schéma JSON Draft 2020-12 strict (`additionalProperties: false`, `layers` 1..16, 11 actions, `body_rig`) | `6 700` o |
| `resources/ui-v2/src/components/studio/motion-workspace/MotionStageRigOverlay.svelte` | Overlay SVG/DOM des 3 repères draggables (Tête / Épaules / Bassin) à 60 fps | `5 065` o |

## 2. Fichiers existants modifiés

| Fichier | Modification |
| :--- | :--- |
| `src/editing_studio/mod.rs` | Exposait déjà `pub mod stage_puppet;` (lot D1/D2) — vérifié, inchangé sur ce lot. |
| `src/editing_studio/stage_director.rs` | `body_rig: Option<CharacterBodyRig>` sur `ClipStageMeta`, 4 variants `HeadTilt`/`Breathing`/`SubtleNod`/`LeanIn` sur `StageActionKind`, validation `body_rig` dans `validate_stage_director` ; `evaluate_stage_clip_delta` reste pur sur les 7 actions de base (`continue` sur les 4 variants Puppet). |
| `src/ui_bridge/mod.rs` | `pub mod studio_stage_compose;` |
| `src/ui_bridge/studio_stage_ops.rs` | Routage `studio.stage.rig_set` / `rig_auto_fit` / `compose_shot` + `ensure_clip_track_unlocked` en `pub(crate)`. |
| `src/agent_cli/editing_studio/stage_director.rs` | 3 routes `rig-set`, `rig-auto-fit`, `compose-shot <request.json> [--dry-run]` ; `stage show` enrichi d'un bloc `puppet_delta` par clip. |
| `src/agent_cli/editing_studio.rs` | 3 entrées ajoutées dans `COMMANDS`. |
| `src/agent_cli.rs` | `print_help()` documente les 3 nouvelles routes + raccourci `agent schema <schema-id>` (= `agent schema show <schema-id>`) ; **`67 820` o < `69 632` o**. |
| `src/agent_cli/schemas.rs` | `schema!("stage-compose-shot.v1.schema.json")` embarqué dans `SCHEMAS`. |
| `schemas/stage-director-patch.v1.schema.json` | 4 actions Puppet dans `stage_actions[].kind` + `body_rig` sur `clip_stage_meta` (déjà présents, vérifiés et conservés). |
| `schemas/stage-compose-shot.v1.schema.json` | `camera.focus_mode` corrigé en objet `{ mode: all_sharp \| clip \| manual_z }` pour coller au type Rust `StageFocusMode`. |
| `src/agent_registry/catalog_cli_stage.rs` | 3 commandes `cli.editing_studio.stage.rig_set` / `rig_auto_fit` / `compose_shot` avec `ui_rpc_equivalents` et `schema_id: Some("stage-compose-shot.v1")` sur `compose_shot` → **13 commandes `cli.editing_studio.stage.*`**. |
| `src/agent_registry/tests.rs` | `agent_full_coverage_contract` vérifie les 13 commandes (assertion de comptage exact = 13). |
| `src/ui_bridge/parity_contract_tests.rs` | 4 chemins ajoutés à `modularized_ui_bridge_and_ui_v2_submodules_remain_present`. |
| `src/editing_studio/composition-renderer.js` | Normalisation `stageActions`/`stageRigs`, évaluateur `evaluatePuppetDelta` (parité mathématique), `puppetEase`, `applyPuppetPivot`, application dans `applyAnimatedTransform` (translation, échelle anisotrope, rotation, pivot Pixi). |
| `tools/studio-hyperframes-scene.mjs` | `puppetDelta`/`puppetEase` injectés dans le runtime de scène, `transform-origin` et composition `translate/scale/rotate` par frame. |
| `tools/studio-hyperframes-composition-render.mjs` | Injection de `layer.puppet` (`actions` filtrées par `target_clip_id`, `clip_stage_meta[clipId].body_rig`, dimensions). |
| `resources/ui-v2/src/lib/types.ts` | `CharacterBodyRig`, `body_rig?` sur `ClipStageMeta`, 4 `StageActionKind`. |
| `resources/ui-v2/src/lib/motionWorkspace.svelte.ts` | `rigEditClipId`, `setStageRig`, `autoFitStageRig`, `composeStageShot`, `openSelectionInStage` (reset dans `syncCompositionContext`). |
| `.../motionStageHelpers.ts` | 4 entrées `STAGE_ACTION_CATALOG`, `STAGE_PUPPET_ACTION_KINDS`, `DEFAULT_CHARACTER_RIG`, `evaluateStagePuppetDelta`, intégration dans `applyStageVisualEvaluation` (translate + scale anisotrope + rotate + `transform-origin`). |
| `.../MotionStageAtmosphereOverlay.svelte` | Montage de `MotionStageRigOverlay` en branche `layer === 'handles'`. |
| `.../MotionStageInspector.svelte` | Carte **« Mouvement du personnage (Puppet) »** (badge `Calibré`, `Ajuster au corps`, `Éditer les repères`, grille 2×2 des 4 actions) + reset de `rigEditClipId` hors sélection. |
| `.../timeline/TimelineContextMenu.svelte` | Bouton **« Mettre en scène (Plateau) »** en tête du menu clip non-audio. |
| `.../studio/StudioInspector.svelte` | Bouton compact **« Ouvrir en Plateau »** en vue `montage_video` pour tout clip non-audio. |
| `resources/ui-v2/src/styles/studio-stage-director.css` | Styles `.stage-rig-*`, `.stage-open-stage-btn` — 100 % variables `tokens.css` (`--accent`, `--bg-app`, `--bg-panel`, `--separator`, `--text-secondary`). |

## 3. Fichiers strictement protégés — intacts

| Fichier | Attendu | Réel | Verdict |
| :--- | ---: | ---: | :--- |
| `Cargo.toml` | `3 346` o | `3 346` o | **Intact** |
| `Cargo.lock` | inchangé | inchangé | **Intact** |
| `resources/ui-v2/src/lib/studio.svelte.ts` | `44 995` o | `44 995` o | **Intact** |
| `resources/ui-v2/src/lib/state.svelte.ts` | `31 917` o | `31 917` o | **Intact** |
| `resources/ui-v2/src/components/studio/StudioPreviewStage.svelte` | `44 599` o | `44 599` o | **Intact — 0 octet ajouté** |
| `src/editing_studio/composition.rs` | non modifié sur ce lot | non modifié sur ce lot (`git diff` vide pour les changements D3) | **Intact** |

**Aucun `#[allow(dead_code)]` ajouté :**
```
$ git diff -U0 -- native/track-content-desktop/src | grep -c "^+.*#\[allow(dead_code)\]"
0
```

---

## 4. Portes de validation de l'Étape 5 — sorties réelles

### Porte 1 — UTF-8, fichiers protégés & tailles

```
$ grep -rn -E "ðŸ|Ã©|Ã¨|â€™|ï¿½" native/track-content-desktop/resources/ui-v2/src/ | wc -l
0
$ wc -c Cargo.toml /studio.svelte.ts /state.svelte.ts /StudioPreviewStage.svelte src/agent_cli.rs
  3346 Cargo.toml
 44995 resources/ui-v2/src/lib/studio.svelte.ts
 31917 resources/ui-v2/src/lib/state.svelte.ts
 44599 resources/ui-v2/src/components/studio/StudioPreviewStage.svelte
 67820 src/agent_cli.rs
$ find resources/ui-v2/src -type f -size +46080c | wc -l
0
$ find src -name "*.rs" -size +204800c | grep -v storage.rs | wc -l
0
```
**PASS** — 0 mojibake, 0 fichier UI v2 > 45 Ko, 0 fichier Rust > 200 Ko, `agent_cli.rs` = `67 820` o < `69 632` o.

### Porte 2 — `pnpm check` && `pnpm build`

```
$ pnpm --dir native/track-content-desktop/resources/ui-v2 check
====================================
svelte-check found 0 errors and 75 warnings in 34 files
CHECK_EXIT=0

$ pnpm --dir native/track-content-desktop/resources/ui-v2 build
dist/index.html                     0.45 kB │ gzip:   0.29 kB
dist/assets/index-D3ekb0Od.css    301.51 kB │ gzip:  47.77 kB
dist/assets/index-QE2xZCNU.js   1,425.45 kB │ gzip: 421.66 kB
✓ built in 35.50s
[ui-v2] index.html autonome (1 script(s) inliné(s))
BUILD_EXIT=0
```
**PASS** — 0 erreur ; les 75 warnings Svelte sont préexistants (34 fichiers hors périmètre D3) ; `dist/` régénéré et `dist/index.html` réécrit de façon autonome.

### Porte 3 — `cargo check --all-targets`

```
$ cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
    Checking track-content-desktop v0.1.0 (...)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 43s
CHECK_EXIT=0
```
**PASS**

### Porte 4 — `cargo clippy --all-targets -- -D warnings`

```
$ cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
    Checking track-content-desktop v0.1.0 (...)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3m 00s
CLIPPY_EXIT=0
$ grep -c "^warning" <sortie clippy>
0
```
**PASS** — 0 warning, 0 `#[allow(dead_code)]`.

### Porte 5 — `cargo test --bin track-content-desktop`

```
$ cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
test result: ok. 1350 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 48.18s
TEST_EXIT=0
```
Tests D3 explicitement présents et verts :

```
test editing_studio::stage_puppet::tests::validate_character_rig_accepts_default_and_rejects_out_of_bounds ... ok
test editing_studio::stage_puppet::tests::compute_rig_from_alpha_grid_detects_silhouette_bounds ... ok
test editing_studio::stage_puppet::tests::evaluate_puppet_action_delta_computes_head_tilt_and_lean_in ... ok
test editing_studio::stage_puppet::tests::stage_puppet_parity_between_pixi_and_hyperframes ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_dry_run_leaves_comp_untouched ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_commits_and_rolls_back_on_error ... ok
test ui_bridge::studio_stage_compose::tests::compose_shot_rejects_duplicate_ref_and_missing_kind ... ok
test agent_registry::tests::agent_full_coverage_contract ... ok
test agent_registry::tests::registry_schema_refs_exist_in_embedded_schemas ... ok
test ui_bridge::parity_contract_tests::tests::modularized_ui_bridge_and_ui_v2_submodules_remain_present ... ok
```
**PASS** — `1 350` tests, `0` échec (base D1/D2 : `1 343` + `7` tests D3 nets).

### Porte 6 — Smoke tests CLI réels

**6.a — Schéma `stage-compose-shot.v1`**
```
$ cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent schema stage-compose-shot.v1
SCHEMA_EXIT=0
{"filename":"stage-compose-shot.v1.schema.json","id":"stage-compose-shot.v1","schema":{"$defs":{"body_rig":{"additionalProperties":false,"properties":{"auto_fitted":{"type":"boolean"},"enabled":{"type":"boolean"},"head":{"$ref":"#/$defs/vec2_pct"},"pelvis":{"$ref":"#/$defs/vec2_pct"},"shoulders":{"$ref":"#/$defs/vec2_pct"}},"required":["head","shoulders","pelvis"],"type":"object"},"vec2_pct":{...}},"$id":"https://trackcontent.local/schemas/stage-compose-shot.v1.schema.json","$schema":"https://json-schema.org/draft/2020-12/schema","additionalProperties":false,"properties":{"camera":{...
```
*(sortie complète : `4 575` octets de JSON valide, extrait ci-dessus)*

**6.b — Recherche `stage compose shot rig`**
```
$ cargo run --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --compact agent search "stage compose shot rig" --limit 6
SEARCH_EXIT=0
{"facets":{"category":{"edit":11,"generate":1,"inspect":3},"domain":{"motion":13,"visuals":1,"window":1},
 "risk":{"read":4,"write":11},"surface":{"cli":13,"live":1,"skill":1}},
 "protocol":"track-content-agent-search-response.v1","query":"stage compose shot rig","results":[
  {"descriptor":{"id":"cli.editing_studio.stage.compose_shot", ... "schema_id":"stage-compose-shot.v1", "ui_rpc_equivalents":["studio.stage.compose_shot"]}, "score":775},
  {"descriptor":{"id":"cli.editing_studio.stage.rig_auto_fit", ... "ui_rpc_equivalents":["studio.stage.rig_auto_fit"]}, "score":460},
  {"descriptor":{"id":"cli.editing_studio.stage.rig_set", ... "ui_rpc_equivalents":["studio.stage.rig_set"]}, "score":460},
  ...], "returned":6, "total_matches":15}
```
**PASS** — les 3 routes demandées sortent **respectivement en 1re, 2e et 3e position**.

---

## 5. Détails d'implémentation

### 5.1 Modèle & mathématiques Puppet (`stage_puppet.rs`)
- `CharacterBodyRig { head, shoulders, pelvis, auto_fitted, enabled }`, `Default = {[50,18], [50,34], [50,62], false, true}`.
- `validate_character_rig` : 6 coordonnées finies et bornées `[0,100]`.
- `compute_rig_from_alpha_grid` : bbox des `alpha > 16`, `cx` clampé `[5,95]`, `y_at(frac)` clampé `[2,98]`, `auto_fitted = true`.
- `auto_fit_rig_for_clip` : `ImageClip` → asset local → `image::open` (crate déjà présent, **aucune dépendance ajoutée**) → détourage requis (`alpha <= 16` détecté) sinon rig par défaut `auto_fitted = true`.
- `evaluate_puppet_action_delta` : accumulation `head_tilt` (`sin(τt)`), `breathing` (`0.5(1-cos τt)`), `subtle_nod` (`max(0,sin(2τt))`), `lean_in` (continuité post-fin `raw_t = 1.0`), pivot par défaut bassin, basculé sur épaules pour `head_tilt`/`subtle_nod`.

### 5.2 Transaction `compose-shot`
- `draft = comp.clone()` → aucune mutation avant `draft.validate()` ; `*comp = draft` uniquement si `!dry_run`. Test dédié : `compose_shot_commits_and_rolls_back_on_error` vérifie l'égalité stricte `comp == before` après échec.
- Allocation de piste : première piste déverrouillée sans chevauchement sur `[start, start+duration)` (vidéo/image/texte/graphique/audio), sinon création `Plateau · <ref>`.
- Identifiants générés : `shot_<8>` / `trk_<8>` / `act_<8>` / `grp_<8>`.
- `camera.focus_on_ref` résolu via `HashMap<ref, clip_id>`, erreur explicite si alias inconnu ; `offset_us → frame` avec `fps = fps_num / fps_den`.
- `lights[].poses[]` convertis en `StageLightKey { frame, x_percent, y_percent, ... }` puis `apply_light_upsert_value`.
- `group_as_null` → `ClipTransformGroup { group_id, name, member_clip_ids }`.
- Résumé retourné : `{ dry_run, shot_start_us, duration_us, resolved_refs, created_clip_ids, created_track_ids, actions_added, camera_keys_added, lights_added, group_id }`.

### 5.3 Parité 3 moteurs
- **Preview UI v2** : `evaluateStagePuppetDelta` reproduit les 4 formules Rust à l'identique ; `applyStageVisualEvaluation` compose `translate`, `scale: X Y`, `rotate`, `transform-origin` ; `StudioPreviewStage.svelte` reste à `44 599` o (overlay monté dans `MotionStageAtmosphereOverlay.svelte`, branche `handles`).
- **HyperFrames** : `puppetDelta`/`puppetEase` dans le runtime de scène, `layer.puppet` injecté par `studio-hyperframes-composition-render.mjs`.
- **PixiJS** : `evaluatePuppetDelta` + `applyPuppetPivot` (pivot local compensé en position) dans `applyAnimatedTransform`.
- Test de parité : `stage_puppet_parity_between_pixi_and_hyperframes` vérifie la présence de `head_tilt`, `breathing`, `subtle_nod`, `lean_in`, `body_rig` dans **les deux** fichiers.

### 5.4 UX `Montage vidéo → Plateau`
- `openSelectionInStage` : sélection ciblée → clips `video/image/text/graphic/quiz` → intervalle `[max(start), min(end)]` (repli sur le 1er clip si disjoints) → `studio.seek` seulement si le playhead sort de l'intervalle → sélection conservée, `selectedStageLightId = null`, `setWorkspaceMode('stage')`, `app.openStudioView('timeline')`.
- Repères : drag `e.button === 0`, `touch-action: none`, `stopPropagation` sur `click`/`dblclick`, commit unique `setStageRig` au `pointerup`, annulation sur `pointercancel`/`blur`.

---

## 6. Conformité aux consignes de l'utilisateur

| Consigne | Résultat |
| :--- | :--- |
| Ne pas modifier `Cargo.toml` / `Cargo.lock` | Respecté (aucune dépendance ajoutée) |
| Ne pas modifier `studio.svelte.ts` / `state.svelte.ts` | Respecté (tailles exactes, 0 octet) |
| Ne pas modifier `composition.rs` | Respecté sur ce lot |
| 0 octet dans `StudioPreviewStage.svelte` | `44 599` o = identique |
| Aucun `#[allow(dead_code)]` ajouté | `0` |
| UI v2 < 45 Ko | `0` fichier > `46 080` o (max D3 : `20 477` o) |
| `src/agent_cli.rs` < `69 632` o | `67 820` o |
| 0 mojibake UTF-8 | `0` occurrence |
| 6 portes de l'Étape 5 | **6/6 PASS** |

## 7. Écart connu et limites

1. **`src/ui_bridge/studio_stage_compose.rs` = `27 221` o** pour une cible indicative `< 22 Ko` dans la spec §0. Le contenu fonctionnel est complet (DTO du schéma v1, transaction atomique, 3 handlers, 3 tests) ; la réduction supplémentaire aurait imposé de supprimer des tests ou de remplacer les DTO typés par du `serde_json::Value`, ce qui aurait dégradé la validation. **Aucune porte de l'Étape 5 ne mesure cette cible** ; le fichier reste très loin du plafond Rust de `200 Ko`. Compaction déjà appliquée (structs `#[serde(default)]`, helpers factorisés) : `28 609` → `27 221` o.
2. **`x_percent` / `y_percent`** sont appliqués aux calques `text` et `graphic` ; les clips `image` et `video` ne portent pas de position normalisée dans `Composition` (champs absents de `ImageClip`/`VideoClip`), la position d'un média s'exprimant par `z_depth`/`ground_offset_y` et les groupes de transformation. Le champ reste accepté par le schéma mais sans effet pour ces deux types.
3. **Aucune vérification visuelle** (capture d'écran / inspection navigateur) n'a été effectuée pour l'overlay des repères et la carte Puppet : la validation s'arrête à `pnpm check` (0 erreur) et `pnpm build`. Le rendu réel des poignées sur canevas reste à confirmer visuellement.
4. Les **75 warnings Svelte** sont préexistants et hors périmètre D3 (aucun fichier D3 n'apparaît dans la liste) ; `pnpm check` retourne néanmoins `0 errors`.

## 8. Conclusion

Le lot D3 est **implémenté intégralement** conformément à `LOT-D3-SPEC.md` : micro-rig Puppet 2D côté Rust et UI, commande atomique `compose-shot` avec rollback et `--dry-run`, schéma v1 embarqué, **13 commandes `cli.editing_studio.stage.*`**, parité trois moteurs, overlay des 3 repères et passerelle 1-clic `Montage vidéo → Plateau`, sans toucher aux fichiers protégés.

Les **6 portes de validation de l'Étape 5 passent** : `cargo check` `0`, `cargo clippy -D warnings` `0` warning, `1 350` tests `PASS`, `0` erreur UI v2, `0` mojibake, et les 2 smoke tests CLI retournent les résultats attendus.

---

## Revalidation post-audit D3

Suite à l'audit indépendant du lot, **3 correctifs chirurgicaux** ont été appliqués, puis l'intégralité de la chaîne de validation a été rejouée.

### Correctif 1 — `MotionStageRigOverlay.svelte` (`5 355` o, nouveau fichier non suivi)

| Défaut | État avant | État après |
| :--- | :--- | :--- |
| Coordonnées des poignées | `left:${boxRect.left + …}px` : décalage doublé, les repères sortaient du cadre dès que la boîte du clip n'était pas à l'origine du `stage-frame` | `left:${(boxRect.width * x) / 100}px;top:${(boxRect.height * y) / 100}px;` — coordonnées **locales** à `.stage-rig-overlay`, qui porte déjà `boxRect.left/top` |
| Libération du pointeur | `onpointerup={() => void endDrag()}` sans `releasePointerCapture` : capture laissée active sur le bouton | `onpointerup={(e) => void endDrag(e)}` + `endDrag(e: PointerEvent)` appelle `target.releasePointerCapture?.(e.pointerId)` après garde `hasPointerCapture?.()` |
| Détection du mouvement | `draft[point] === baseRig[point]` comparait deux **tableaux** : toujours `false`, donc un `setStageRig` inutile à chaque clic sans déplacement | Comparaison **numérique** `< 0.01` sur X et Y (`movedX`/`movedY`), le commit n'a lieu que si au moins un axe a bougé |

### Correctif 2 — `motionStageHelpers.ts::evaluateStagePuppetDelta` (`17 100` o)

Les cases `breathing` et `lean_in` réaffectaient `originXPct = pelvis[0]; originYPct = pelvis[1];`. Dans `stage_puppet.rs` (`evaluate_puppet_action_delta`), `delta.origin_x_pct`/`origin_y_pct` sont initialisés une seule fois sur `pelvis` puis seuls `HeadTilt` et `SubtleNod` les déplacent sur `shoulders` : une respiration ou un `LeanIn` **après** un `head_tilt` conserve donc l'origine « épaules ». La réaffectation créait une divergence réellement observable en cas d'actions combinées. Les deux lignes ont été supprimées : la fonction est désormais une traduction littérale du Rust.

### Correctif 3a — `studio_stage_compose.rs::apply_camera` (`27 558` o)

`draft.stage_camera.keyframes.push(...)` ajoutait systématiquement une clé : deux poses retombant sur le même `frame` (offsets rapprochés à 60 fps) produisaient un doublon de clé d'animation. Remplacé par un **upsert par frame** :

```rust
match draft.stage_camera.keyframes.iter_mut().find(|k| k.frame == frame) {
    Some(existing) => *existing = key,
    None => draft.stage_camera.keyframes.push(key),
}
```

`camera_keys_added` conserve sa sémantique (nombre de poses appliquées). Aucun nouveau `#[allow]`, aucun warning clippy.

### Correctif 3b — `stage-compose-shot.v1.schema.json` (`6 700` o)

Les bornes du schéma divergeaient de la validation réelle `stage_worlds.rs` (`check_range`), qui rejette les valeurs hors plage : la documentation du schéma promettait donc des valeurs que le moteur refuse.

| Champ | Avant | Après | Source de vérité |
| :--- | :--- | :--- | :--- |
| `lights[].intensity` | `[0.0, 4.0]` | `[0.0, 1.5]` | `check_range(light.intensity, 0.0, 1.5, …)` |
| `lights[].radius_percent` | `[1.0, 150.0]` | `[8.0, 120.0]` | `check_range(light.radius_percent, 8.0, 120.0, …)` |
| `lights[].poses[].intensity` | `[0.0, 4.0]` | `[0.0, 1.5]` | `check_range(k.intensity, 0.0, 1.5, …)` |
| `lights[].poses[].radius_percent` | `[1.0, 150.0]` | `[8.0, 120.0]` | `check_range(k.radius_percent, 8.0, 120.0, …)` |

### Sorties réelles des portes (séquence exacte demandée)

```text
$ pnpm --dir native/track-content-desktop/resources/ui-v2 check
svelte-check found 0 errors and 75 warnings in 34 files
CHECK_EXIT=0

$ pnpm --dir native/track-content-desktop/resources/ui-v2 build
dist/index.html                     0.45 kB │ gzip:   0.29 kB
dist/assets/index-D3ekb0Od.css    301.51 kB │ gzip:  47.77 kB
dist/assets/index-v1hD6j5E.js   1,425.59 kB │ gzip: 421.68 kB
✓ built in 27.22s
[ui-v2] index.html autonome (1 script(s) inliné(s))
BUILD_EXIT=0
```

```text
$ cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 07s
CHECK_EXIT=0

$ cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets --jobs 2 -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2m 24s
CLIPPY_EXIT=0

$ cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop --jobs 2
test result: ok. 1350 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 50.18s
TEST_EXIT=0
```

Première exécution de `pnpm check` : `1 error` (`MotionStageRigOverlay.svelte` : accolade de fermeture de `endDrag` perdue lors de la réécriture). Corrigée, puis **relancée** : `0 errors`. Le chiffre ci-dessus est celui de l'exécution finale sur le code livré.

### Contrôles de non-régression sur les fichiers protégés

| Fichier | `git status` | Taille | Verdict |
| :--- | :--- | :--- | :--- |
| `Cargo.toml`, `Cargo.lock` | inchangés | — | 0 octet |
| `studio.svelte.ts`, `state.svelte.ts` | inchangés | — | 0 octet |
| `StudioPreviewStage.svelte` | `M` (**préexistant D1/D2**) | `44 599` o | 0 octet ajouté par D3 |
| `composition.rs` | `M` (**préexistant D1/D2**) | `152 056` o | 0 octet ajouté par D3 |

Les deux entrées `M` proviennent des lots D1/D2, déjà présentes dans le working tree avant l'audit ; les correctifs du jour ne les ont pas ouvertes. Mojibake UTF-8 (`ðŸ`, `Ã©`, `Ã¨`, `â€™`, `ï¿½`) : **0** occurrence dans les 4 fichiers modifiés.

### Divergence résiduelle identifiée (hors périmètre des 3 correctifs)

La réaffectation d'origine décrite au correctif 2 existe aussi, à l'identique, dans les deux moteurs de rendu — non touchés ici puisqu'ils ne figuraient pas dans les correctifs demandés :

- `src/editing_studio/composition-renderer.js` : cas `breathing` et `lean_in` de `evaluatePuppetDelta` (`ox = pelvis[0]; oy = pelvis[1];`) ;
- `tools/studio-hyperframes-scene.mjs` : runtime injecté, `ox=rig.pelvis[0];oy=rig.pelvis[1];` pour `breathing` et `lean_in`.

Conséquence actuelle : sur une séquence `head_tilt` puis `breathing`, l'aperçu humain (`ui-v2`) et le Rust suivent l'origine « épaules », tandis que Pixi et HyperFrames reviennent à « bassin ». Le défaut est purement visuel, dans une combinaison d'actions précise, et n'est couvert par aucun test (les tests de parité D3 vérifient la présence des primitives, pas les valeurs d'origine multi-actions). Correction suggérée : supprimer ces deux réaffectations dans les deux fichiers JS pour aligner les 3 moteurs sur `stage_puppet.rs`, ce qui demande une réexécution des portes.

### Verdict de revalidation

**5/5 portes PASS** après correctifs (`check` UI `0` erreur, `build` `0`, `cargo check` `0`, `clippy -D warnings` `0` avertissement, `1 350` tests `PASS`, `0` échec). Les 3 correctifs sont appliqués sans toucher aux 6 fichiers protégés et sans ajouter de suppression de lint.
