# LOT-LS4B-SPEC — Recettes LiveScene SSOT dans `Composition`, Voie 1 Non Destructive & Validation Isolation Edge (LS4-A.1 + LS4-B)

- **Date :** 2026-12-24
- **Plan parent :** `native/track-content-desktop/docs/motion-craft-evolution/MASTER-PLAN.md`
- **Prérequis livrés :**
  - `LS4-A` validé (7/7 PASS navigateur, 1 067 tests `tc-studio` verts, 0 warning Clippy).
  - `LS4-A.1` **déjà appliqué sur disque** par Auto-Bridge (`tc_v1.185.0`) dans `resources/motion-runtimes/studio-motion-craft-render.mjs` : profil Edge isolé (`seedIsolatedProfilePreferences`, drapeaux anti-connexion Microsoft/WAM, `removeDirWithRetries(..., 18)`, `sweepStaleTempProfiles`, `sourceInSec` et vérification d'erreurs post-rendu).
- **Taille estimée :** M (6 fichiers Rust + 2 fichiers UI v2 + 1 test navigateur ajouté).
- **Rapport obligatoire en fin de tâche :** `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4B-REPORT.md`

---

## 0. Garde-fous Absolus & Fichiers Protégés

### 0.1 Fichiers STRICTEMENT INTERDITS à la modification
- `native/track-content-desktop/Cargo.toml`, `Cargo.lock`, `resources/ui-v2/package.json`, `pnpm-lock.yaml`, `src/storage/mod.rs`, `scripts/bridge-watch.ps1`.
- Aucune migration SQLite destructive ; la table `motion_craft_clip_recipes` reste fonctionnelle en repli lecture seule / miroir de transition.
- **Plafonds UI v2 :** `motionCraftLive.svelte.ts` doit rester **< 45 000 octets** (actuellement 42 767 o, ajout visé ≤ 700 o).
- **Zéro test Cargo sur la base SQLite utilisateur :** TOUJOURS définir `TRACK_CONTENT_DESKTOP_DATA_DIR` vers un dossier temporaire isolé avant tout `cargo test` !
- **Cible Cargo exacte :** `src/editing_studio/` appartient au crate workspace **`tc-studio`** (`cargo clippy --workspace --bins --tests -- -D warnings` et `cargo test -p tc-studio --lib ...`).

### 0.2 Périmètre EXACT autorisé
1. `native/track-content-desktop/src/editing_studio/composition.rs`
2. `native/track-content-desktop/src/editing_studio/timeline_edit.rs`
3. `native/track-content-desktop/src/editing_studio/motion_craft_recipes.rs`
4. `native/track-content-desktop/src/editing_studio/motion_craft.rs`
5. `native/track-content-desktop/src/editing_studio/motion_craft_unpack.rs`
6. `native/track-content-desktop/resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts`
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/inspector/InspectorMotionCraftTab.svelte`
8. `native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` *(ajout du test #8 d'isolation Edge LS4-A.1 + `sourceInSec`)*
9. *(Si le test #8 révèle que Microsoft Edge local importe encore un compte malgré les flags de LS4-A.1)* `native/track-content-desktop/resources/motion-runtimes/studio-motion-craft-render.mjs`
10. *(Rapport)* `native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4B-REPORT.md`

---

## 1. Étape 1 — Embarquer les Recettes LiveScene dans `Composition` (`composition.rs` & `timeline_edit.rs`)

### 1.1 `src/editing_studio/composition.rs`
Modèle exact déjà utilisé par `clip_stage_meta` (lignes 824, 1330, 1475) — **0 changement de version de schéma** :

1. Dans `pub struct Composition` (juste après `pub teaser_recipes: BTreeMap<String, super::RecapRecipe>,`, vers ligne 818) :
   ```rust
   /// Recettes LiveScene / Motion Craft embarquées (SSOT, Lot LS4-B) : suivent
   /// automatiquement la révision, Ctrl+Z, les checkpoints et la duplication de chronologie.
   #[serde(default)]
   pub motion_craft_recipes: BTreeMap<String, super::motion_craft_recipes::MotionCraftClipRecipe>,
   ```
2. Dans `Composition::blank(...)` (vers ligne 1475) : initialiser `motion_craft_recipes: BTreeMap::new(),`.
3. Dans `prune_stale_stage_refs(&mut self)` (lignes 1327–1343) — ou via une méthode dédiée `pub fn prune_stale_motion_craft_recipes(&mut self)` appelée dans `normalize_linked_clip_groups(&mut self)` :
   ```rust
   pub fn prune_stale_motion_craft_recipes(&mut self) {
       self.motion_craft_recipes
           .retain(|clip_id, _| self.video_clips.iter().any(|c| c.clip_id == *clip_id));
   }
   ```
   Appeler `self.prune_stale_motion_craft_recipes();` au tout début de `normalize_linked_clip_groups(&mut self)` (juste après `self.prune_stale_stage_refs();`).

### 1.2 `src/editing_studio/timeline_edit.rs` (Coupe `TimelineEdit::Split`)
Dans le bras `TimelineEdit::Split { clip_id, at_us } =>` (lignes 1600–1618), juste après `let second_id = split_clip(&mut candidate, clip_id, *at_us)?;` :
```rust
if let Some(recipe) = candidate.motion_craft_recipes.get(clip_id).cloned() {
    candidate.motion_craft_recipes.insert(second_id.clone(), recipe);
}
```
Ainsi, couper un clip LiveScene sur la timeline copie automatiquement sa recette vers la seconde moitié (avec son `source_in_us` nativement avancé par `split_clip`), sans jamais écraser l'original ni perdre la scène.

---

## 2. Étape 2 — Résolution SSOT & Persistance Atomique (`motion_craft_recipes.rs` & `motion_craft.rs`)

### 2.1 `src/editing_studio/motion_craft_recipes.rs`
1. Mettre à jour `is_motion_craft_video_clip(comp: &Composition, clip_id: &str) -> bool` :
   - Retourner `true` immédiatement si `comp.motion_craft_recipes.contains_key(clip_id)`.
   - Sinon conserver la détection historique par `asset.path` / `asset.source_path` / fichier compagnon `.recipe.json`.
2. Ajouter le résolveur SSOT unique :
   ```rust
   /// Résout la recette d'un clip selon l'ordre SSOT (Lot LS4-B) :
   /// 1. `comp.motion_craft_recipes` (source de vérité versionnée par révision)
   /// 2. Repli legacy lecture seule : table SQLite `motion_craft_clip_recipes`
   /// 3. Repli ultime : fichier compagnon `<clip>.recipe.json`
   pub fn resolve_recipe_in_composition(
       comp: &Composition,
       project_id: &str,
       clip_id: &str,
   ) -> Option<MotionCraftClipRecipe> {
       if let Some(embedded) = comp.motion_craft_recipes.get(clip_id) {
           return Some(embedded.clone());
       }
       let vclip = comp.video_clips.iter().find(|c| c.clip_id == clip_id);
       let asset = vclip.and_then(|vc| comp.assets.iter().find(|a| a.asset_id == vc.asset_id));
       let asset_path = asset.map(|a| Path::new(&a.path));
       let source_path = asset.and_then(|a| a.source_path.as_deref()).map(Path::new);
       resolve_recipe_for_clip_paths(
           project_id,
           &comp.composition_id,
           clip_id,
           asset_path,
           source_path,
       )
   }
   ```

### 2.2 `src/editing_studio/motion_craft.rs`
1. **Passer tous les points de lecture sur `resolve_recipe_in_composition(&comp, project_id, clip_id)` :**
   - `get_motion_craft_clip_recipe`
   - `update_motion_craft_clip_on_timeline`
   - `build_motion_craft_preview_html`
   - `save_motion_craft_clip_recipe_only`
   - `list_composition_live_scenes`
   - `ensure_dirty_live_scenes_baked_for_composition`
2. **Passer tous les points d'écriture dans `comp.motion_craft_recipes` AVANT `store.save_composition(&comp)?` :**
   - **`insert_rendered_clip_into_timeline` (l. 1270–1295) :** construire `recipe` avant `store.save_composition(&comp)?`, faire `comp.motion_craft_recipes.insert(clip_id.clone(), recipe.clone());`, puis sauvegarder `comp`. Conserver le miroir `rec_store.upsert` + `write_companion_recipe` en best-effort (sans faire échouer l'opération).
   - **`update_motion_craft_clip_on_timeline` (l. 1615–1650) :** insérer `updated_recipe` dans `comp.motion_craft_recipes` avant `store.save_composition(&comp)?`.
   - **`save_motion_craft_clip_recipe_only` (l. 1850–1940) :**
     - Ouvrir `let mut store = StudioStore::open()?;` et `let mut comp = ...;`
     - Insérer `updated` dans `comp.motion_craft_recipes.insert(req.clip_id.clone(), updated.clone());`
     - Valider et persister **via `let saved = store.save_composition(&comp)?;`** (incrémente `composition.revision` !).
     - Retourner `"revision": saved.revision` et `"composition": saved` dans le JSON de réponse (en gardant toutes les clés existantes `ok`, `saved`, `mp4Dirty`, `clipId`, `compositionId`, `recipe`).
     - **Important :** ne PLUS réécrire aveuglément le fichier compagnon partagé `.recipe.json` d'un asset source lorsqu'une chronologie dupliquée est éditée (l'écriture compagnon ne se fait qu'à la création/cuisson d'un MP4 dédié, jamais dans `save_motion_craft_clip_recipe_only` ! Cela supprime définitivement la corruption croisée entre chronologies).
   - **`ensure_dirty_live_scenes_baked_for_composition` (l. 1985–2110) :**
     - Prendre aussi `source_in_us` dans `clip_snapshot` : `(i, c.clip_id.clone(), c.start_us, c.duration_us, c.source_in_us, c.track_id.clone(), c.asset_id.clone())`.
     - Calculer `let source_in_sec = (source_in_us.max(0) as f64) / 1_000_000.0;`.
     - Si `source_in_sec > 0.001` : passer `source_in_sec` à `build_motion_craft_scene_with_mode` / `BuiltMotionCraftScene` (et l'inclure dans le calcul SHA-256 de `cache_key` + dans le JSON `job`: `"sourceInSec": built.source_in_sec`).
     - Sur le clip recuit pour la fenêtre `[source_in_sec, source_in_sec + dur_sec]`, le MP4 cuit démarre déjà à `source_in_sec` (donc les deux moitiés d'un clip coupé jouent chacune leur vrai segment au lieu de rejouer le début !). Mettre à jour `comp.motion_craft_recipes.insert(clip_id.clone(), updated_recipe.clone())` avant `store.save_composition(comp)?`.
   - **Bonus sécurité `build_motion_craft_scene_with_mode` :** ajouter `pub source_in_sec: f64` sur `BuiltMotionCraftScene` (défaut `0.0`), injecté dans le hash `cache_key` uniquement si `source_in_sec > 0.001` (zéro invalidation des clés existantes à `0.0`).
   - Vérifier si `MotionCraftRenderRequest` a besoin de `#[serde(default)] pub source_in_sec: Option<f64>` (défaut `None` -> `0.0`, 100 % rétrocompatible).

---

## 3. Étape 3 — Voie 1 Non Destructive & Fidèle aux `sceneOverrides` (`motion_craft_unpack.rs` & `InspectorMotionCraftTab.svelte`)

### 3.1 `src/editing_studio/motion_craft_unpack.rs`
1. **`keep_source_clip` à `true` par défaut :**
   ```rust
   fn default_true() -> bool {
       true
   }
   ```
   Sur `MotionCraftUnpackRequest` (l. 31) :
   ```rust
   #[serde(default = "default_true")]
   pub keep_source_clip: bool,
   ```
   *(Quand l'utilisateur veut vraiment supprimer la scène source, il décoche explicitement l'option.)*
2. **Résolution SSOT dans `unpack_motion_craft_clip_on_timeline` :** remplacer `resolve_recipe_for_clip_paths(...)` par `resolve_recipe_in_composition(&comp, &req.project_id, &req.clip_id)`.
3. **Appliquer `recipe.scene_overrides` dans `unpack_recipe_into_composition` :**
   - Lire `elements` (`Map<String, Value>`) et `added` (`Vec<Value>`) depuis `recipe.scene_overrides`.
   - Ajouter un helper `apply_element_override(ov: &Value, canvas_w: f64, canvas_h: f64, base_x_pct: f64, base_y_pct: f64, base_font_px: f64, base_color: &str, base_text: &str) -> Option<(String, f64, f64, f64, String)>` :
     - Si `ov.get("hidden").and_then(Value::as_bool) == Some(true)` → retourne `None` (calque masqué ignoré lors de l'éclatement !).
     - Applique `dx` / `dy` (`x_pct = (base_x_pct + dx * 100.0 / canvas_w).clamp(2.0, 98.0)`, idem `y_pct`), `text` (si non vide), `color` (si chaîne `#...`), `fontSizePx` (si `> 6.0`).
   - Brancher ce helper sur les éléments textuels/lignes éclatés des composants principaux (`clean_typo_punch` : `kicker`, `line_0..N` ; `kinetic_stat_hero` : `eyebrow`, `stat_num`, `stat_unit` ; `chapter_card_clean` : `chapter_pill`, `chapter_title`, `chapter_sub` ; `custom_html` : premier élément ou titre).
   - Matérialiser les éléments humains `added` non masqués (`kind == "text" | "badge" | "image"`) :
     - `text` / `badge` → `push_text(...)` positionné à `(xPct + dx/W*100, yPct + dy/H*100)` avec `text`, `color`, `bgColor`, `fontSizePx`, et fenêtre temporelle `startSec` / `durationSec` si renseignée.
     - `image` (avec `imagePath` résolu existant sur disque) → `push_image(...)` sur piste dédiée.
4. Mettre à jour ou compléter le test unitaire de `motion_craft_unpack.rs` pour vérifier :
   - `MotionCraftUnpackRequest` désérialisé sans `keepSourceClip` a bien `keep_source_clip == true`.
   - Un élément `hidden: true` dans `sceneOverrides` n'est pas éclaté ; un élément `text` modifié et un badge `added` sont bien matérialisés en `TextClip` natifs avec leur texte et décalage `dx`/`dy`.

### 3.2 `resources/ui-v2/src/components/studio/inspector/InspectorMotionCraftTab.svelte`
Ligne 20 : passer `let keepSourceOnUnpack = $state<boolean>(false);` à `let keepSourceOnUnpack = $state<boolean>(true);` pour aligner l'UI sur le comportement non destructif par défaut.

---

## 4. Étape 4 — Cache Sensible à la Révision (`motionCraftLive.svelte.ts`)

Dans `resources/ui-v2/src/lib/studio/motionCraftLive.svelte.ts` (rester **strictement sous 45 000 octets**) :
1. Ajouter `compositionRevision: number | null;` dans `interface CachedSceneBundle` (l. 90).
2. Dans `loadClip(clipId, initialTimeSec, force = false)` :
   - Récupérer `const currentRev = studio.activeComp?.revision ?? null;`.
   - Lors d'un hit dans `this.sceneCache.get(clipId)`, considérer le cache **périmé** si `!force` et `cached.compositionRevision !== null && currentRev !== null && cached.compositionRevision !== currentRev` (forçant un rechargement frais depuis la composition).
3. Dans `syncCompositionLiveScenes(projectId, compositionId, revision)` :
   - Lorsque `revision` change par rapport à la révision précédemment indexée (`key !== this.indexedCompKey`), si `this.clipId` est chargé et qu'aucune sauvegarde humaine locale n'est en cours (`!this.saving && this.saveTimer === null`), invalider le cache des clips de cette composition et recharger silencieusement `this.clipId` si sa `compositionRevision` ne correspond plus — ainsi, une édition faite par un agent est immédiatement visible sans jamais être écrasée par un vieux cache UI.
4. Lorsque `saveRecipe` / sauvegarde live renvoie `res.composition` (avec la nouvelle `revision`), appeler `studio.replaceComposition(res.composition)` (ou mettre à jour la révision du cache) pour que la révision locale reste synchronisée sans boucle de rechargement.

---

## 5. Étape 5 — Tests Unitaires Rust + Test Navigateur #8 (Isolation Edge `LS4-A.1` & `sourceInSec`)

### 5.1 Tests Rust (`tc-studio`)
Ajouter dans `src/editing_studio/motion_craft_recipes.rs` (ou `motion_craft.rs` / `timeline_edit/tests.rs`) les tests unitaires suivants (100 % isolés, **0 écriture dans la base utilisateur**) :
1. **`composition_embeds_motion_craft_recipe_across_clone_split_and_prune`** :
   - Insère un `VideoClip` + sa `MotionCraftClipRecipe` dans `comp.motion_craft_recipes`.
   - Vérifie la sérialisation/désérialisation JSON aller-retour (duplication de chronologie / checkpoint).
   - Exécute `TimelineEdit::Split` à mi-durée → vérifie que les **deux** `clip_id` possèdent leur entrée indépendante dans `comp.motion_craft_recipes` et que la seconde moitié a `source_in_us > 0`.
   - Supprime la seconde moitié (`TimelineEdit::Delete`) → vérifie que `prune_stale_motion_craft_recipes` nettoie uniquement l'entrée supprimée et préserve la première.
2. **`resolve_recipe_in_composition_prefers_embedded_over_legacy_sidecar`** :
   - Vérifie que `comp.motion_craft_recipes` prime toujours sur un `.recipe.json` différent sur disque.
3. **`source_in_sec_changes_cache_key_for_split_half`** :
   - Vérifie que `build_motion_craft_scene` produit un `cache_key` distinct pour `source_in_sec = Some(2.0)` vs `None`, et reste identique entre `None` et `Some(0.0)`.
4. **`unpack_respects_scene_overrides_and_keeps_source_by_default`** (dans `motion_craft_unpack.rs`).

### 5.2 Test Navigateur #8 (`tests/live-scene-engine-fidelity.test.mjs`)
Ajouter le **8ᵉ cas** : `isolated_edge_profile_blocks_signin_cleans_temp_and_supports_source_in_sec` :
1. Vérifie `sourceInSec` : rend une scène `custom_html` de 2 s avec `sourceInSec: 1.0`, `durationSec: 0.4`, `fps: 5` (2 frames) via `studio-motion-craft-render.mjs` → `exitCode === 0`, `report.sourceInSec === 1`, MP4 écrit (`> 0` o).
2. Vérifie l'isolation Edge (`LS4-A.1`) :
   - Relève la liste des dossiers `tc-mc-cdp-*` dans `os.tmpdir()` avant et après le rendu → **0 nouveau dossier orphelin laissé** dans `os.tmpdir()`.
   - Vérifie sur `studio-motion-craft-render.mjs` (et/ou lors d'un lancement réel du navigateur avec les mêmes drapeaux `buildIsolatedBrowserArgs` + `seedIsolatedProfilePreferences` dans un dossier temporaire inspecté avant suppression dans `finally`) qu'**aucun jeton de connexion, aucun favori importé ni aucun fichier d'historique utilisateur** (`Bookmarks` absent, `Web Data` sans saisies importées, `Preferences` contient `signin.allowed === false` et `edge.implicit_signin_enabled === false`) n'est créé.
   - **Auto-correction autorisée :** si Edge local ignore encore `--incognito` et importe malgré tout des données du compte Microsoft pendant ce test #8, durcir immédiatement `buildIsolatedBrowserArgs` (ex. ajouter `--guest` ou `--disable-features=...` supplémentaire) et revalider les 8/8 cas navigateur !

---

## 6. Passe Unique de Validation (Séquentielle, Base Isolée Obligatoire)

Exécuter **dans l'ordre exact**, avec `TRACK_CONTENT_DESKTOP_DATA_DIR` pointant vers un répertoire temporaire neuf (jamais la base SQLite utilisateur) :
1. `node --test native/track-content-desktop/tests/live-scene-engine-fidelity.test.mjs` → **8/8 PASS** (code 0)
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **0 error, 0 warning**
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --workspace --bins --tests -- -D warnings` → **code 0, 0 warning**
5. `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib motion_craft -- --test-threads=1` → **PASS (0 failed)**
6. `cargo test --manifest-path native/track-content-desktop/Cargo.toml -p tc-studio --lib timeline_edit -- --test-threads=1` → **PASS (0 failed)**
7. Vérifier les tailles (`motionCraftLive.svelte.ts < 45 000 o`) et `git diff --name-only`.
8. Rédiger **`native/track-content-desktop/docs/motion-craft-evolution/LOT-LS4B-REPORT.md`** avec toutes les preuves chiffrées.
