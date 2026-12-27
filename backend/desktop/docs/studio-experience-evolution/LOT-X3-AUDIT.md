# LOT-X3-AUDIT — Audit Architecte Cloud & 5 Correctifs Chirurgicaux Obligatoires Post-X3

Date : 2026-12-16  
Périmètre audité : **100 % des fichiers créés et modifiés du Lot X3** (`LOT-X3-REPORT.md`, `catalog.rs`, `catalog_sources.rs`, `subprojects.rs`, `ui_bridge/studio_catalog.rs`, `agent_cli/editing_studio/catalog.rs`, `studio-catalog-request.v1.schema.json`, `studio-subprojects-request.v1.schema.json`, `studioCatalog.svelte.ts`, `StudioCatalogBrowser.svelte`, `StudioDomainBridgeCard.svelte`, `TabMediaSubprojects.svelte`, `TabMedia.svelte`, `StudioMontageView.svelte`, `workspace_leases/guard.rs`, `parity_contract_tests.rs`, `maintenance-gate-report.md`).  
Verdict : **NON VALIDÉ — 5 correctifs chirurgicaux obligatoires (4 bugs fonctionnels critiques + 1 finition tokens/icône/DnD/CLI) avant validation définitive du Lot X3 et lancement du Lot X4.**

---

## 0. Ce qui est DÉJÀ validé (ne pas casser)
- **10 fichiers protégés intacts :** `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
- **Portes qualité & budgets :** `pnpm check` (`0 errors, 0 warnings`), `pnpm build` (`93` assets), `cargo clippy --bins --tests -- -D warnings` (`0 warning`, `0 #[allow(dead_code)]`), `workspace_leases/guard.rs` (`studio.catalog.search` & `studio.subprojects.list` en `READ_METHODS`), 7 suites ciblées au vert, `Invoke-MaintenanceGate.ps1` (`PASS`, `FAIL: 0, WARN: 0`).

---

## Correctif 1 (CRITIQUE — `TabMedia.svelte` : `<TabMediaSubprojects>` écrasé dans `.media-top-bar` et `Banques libres` affiché en double)

### Défaut constaté dans le code
Dans `resources/ui-v2/src/components/studio/TabMedia.svelte:162–164` :
1. `<TabMediaSubprojects>` est rendu **à l'intérieur de `<div class="media-top-bar">`** (flex row entre `.seg-group` et `.import-menu-wrap`).
2. Juste en dessous, le bloc `{#if studio.mediaSubTab === 'project'} ... {:else}` affiche tout le contenu `Banques libres` (Pixabay/Pexels) dès que `studio.mediaSubTab` vaut `'subprojects'` ou `'generate'`.

### Correction exacte
Dans `TabMedia.svelte` (`< 28 000 o`) :
1. Retirer `<TabMediaSubprojects ... />` de `<div class="media-top-bar">`.
2. Remplacer le branchement principal sous `.media-top-bar` par :
   ```svelte
   {#if studio.mediaSubTab === 'project'}
     <!-- contenu Projet inchangé -->
   {:else if (studio.mediaSubTab as string) === 'subprojects' || (studio.mediaSubTab as string) === 'generate'}
     <TabMediaSubprojects mode={studio.mediaSubTab as 'subprojects' | 'generate'} />
   {:else}
     <!-- contenu Banques libres (stock) inchangé -->
   {/if}
   ```

---

## Correctif 2 (CRITIQUE — `catalog.rs` : `template:`, `brick:`, `webstyle:` et `adjust:` sont des no-op silencieux + `TextTreatment` jeté)

### Défauts constatés dans le code
1. Dans `src/editing_studio/catalog.rs::apply_catalog_item_to_composition` (lignes 342–412) :
   - `text:` appelle `let (clip, _) = build_preset_clip_and_treatment(...)` et **jette le `TextTreatment`** : tous les styles (`main_title`, `subtitle`, `accent_badge`, `framed_callout`, `highlight_yellow`) perdent leur fond, cadre, ombre et pilule.
   - `template:`, `brick:`, `webstyle:` et `adjust:` tombent sur le `Ok(())` final sans rien modifier dans la composition !
   - Tout `item_id` inconnu renvoie `Ok(())` au lieu d'une erreur explicite.

### Correction exacte
Dans `src/editing_studio/catalog.rs` (`< 26 000 o`) :
1. **`text:`** : récupérer `(clip, treatment)` de `build_preset_clip_and_treatment(...)` ; pousser `clip` dans `comp.text_clips` ET, si `Some(t)` est retourné, l'enregistrer dans la structure de traitements texte de `comp` (reprendre exactement le champ utilisé par `studio_assets.rs` / `composition_editor` lors de l'ajout d'un preset texte).
2. **`webstyle:`** : créer un `TextClip` à `start_us` (durée `3_000_000 µs`) configuré avec le style / preset demandé (ou appliquer la recette de `text_motion_templates` correspondante).
3. **`adjust:` (`contrast_doc`, `warm_film`, `cold_tech`, `bw_archive`)** :
   - Si un clip cible existe (ou premier clip vidéo/image), appliquer un effet réel (`ColorAdjust` ou `Grayscale` pour `bw_archive`, avec intensité calibrée), sinon retourner une erreur claire `"Aucun clip visuel cible pour appliquer ce look."`.
4. **`template:<template_id>`** : appliquer réellement le manifeste depuis `load_template_catalog()` à `start_us` (en réutilisant le helper natif existant `apply_template_manifest` / `template_macro` utilisé par `studio.template.apply`).
5. **`brick:<template_id>:<track_name>`** : appeler le helper natif `super::apply_template_component(comp, template_id, track_name, start_us, None)` (déjà utilisé par `studio_assets.rs`).
6. **Rejet explicite** : supprimer le `Ok(())` final par défaut et retourner `Err(format!("Identifiant catalogue non pris en charge : {item_id}"))`.
7. **Test unitaire** : étendre les tests de `catalog.rs` pour vérifier que `text:accent_badge` enregistre bien le traitement texte, que `adjust:bw_archive` applique un effet réel, et qu'un ID inconnu retourne `Err(...)`.

---

## Correctif 3 (CRITIQUE — `catalog_sources.rs` : templates/briques vides si FTS5 absent + faux `brick:<id>:main`)

### Défauts constatés dans le code
Dans `src/editing_studio/catalog_sources.rs:161–217` :
1. `collect_templates_and_bricks` lit uniquement `templates_catalog.db` (qui peut être vide ou absent hors indexation préalable) et ignore les manifests embarqués de `load_template_catalog()`.
2. Il génère des faux IDs `brick:{entry.id}:main` et un faux `slot_count = Some(1)` au lieu des vraies pistes du manifeste.

### Correction exacte
Dans `src/editing_studio/catalog_sources.rs` (`< 16 000 o`) :
1. Charger le catalogue intégré via `super::load_template_catalog()` (`catalog.visible_manifests()`, comme `studio_assets.rs::load_template_bricks()`) :
   - Pour chaque manifeste (`include_templates`) : émettre `template:<manifest.id>` avec `slot_count: Some(manifest.timeline_recipe.clips.len())` (ou nombre de pistes non-backdrop), `duration_sec: Some(manifest.duration_seconds_default as f64)` et `aspect_ratio`.
   - Pour chaque piste non-backdrop (`!super::is_backdrop_track_name(&track.name)`) ayant au moins 1 clip (`include_bricks`) : émettre **`brick:<manifest.id>:<track.name>`** avec le vrai nom de piste et `slot_count: Some(clip_count)`.
2. Compléter (avec déduplication par `id`) depuis `search_catalog_at(...)` si des templates additionnels existent dans le hub FTS5.
3. Ajouter `"src/editing_studio/catalog_sources.rs"` et `"src/agent_cli/editing_studio/catalog.rs"` dans `expected_paths` de `src/ui_bridge/parity_contract_tests.rs`.

---

## Correctif 4 (CRITIQUE — `subprojects.rs` : perte des `assets`, `keyframes` et traitements texte + empilement sur piste 0)

### Défauts constatés dans le code
Dans `src/editing_studio/subprojects.rs` :
1. `SubprojectPayload` ne capture ni les `assets` référencés (`asset_id`), ni les `keyframes`, ni les traitements texte : insérer un sous-projet dans une autre composition ou un autre projet de la même chaîne crée des clips média cassés et perd toutes les animations.
2. `ensure_track_id(comp, name)` (ligne 297) retombe sur `comp.tracks.first()` quand aucune piste ne porte le nom exact, mélangeant vidéo, texte et audio sur la piste 0.

### Correction exacte
Dans `src/editing_studio/subprojects.rs` (`< 24 000 o`) :
1. Ajouter dans `SubprojectPayload` (`#[serde(default)]`) :
   - `assets: Vec<CompositionAsset>` (tous les assets de `comp.assets` référencés par les clips vidéo/image/audio capturés)
   - `keyframes: Vec<ClipKeyframe>` (toutes les keyframes de `comp.keyframes` dont `clip_id` est dans `wanted`)
   - les traitements texte des `text_clips` capturés.
2. Dans `insert_subproject_into_composition` :
   - Fusionner les `assets` manquants dans `comp.assets` (si aucun asset avec le même `asset_id` n'existe déjà).
   - Recréer les `keyframes` et traitements texte avec les nouveaux `clip_id` remappés via `id_map`.
   - Dans `ensure_track_id(comp, name)` : si aucune piste portant `name` n'existe, **créer** une nouvelle `CompositionTrack` nommée `name` (ne plus retomber sur `comp.tracks.first()`).
3. Enrichir le test `insert_subproject_shifts_clips_and_adds_sequence` pour vérifier la préservation des `assets` / `keyframes` et la création de piste propre.

---

## Correctif 5 (HAUT — Tokens CSS inexistants, icône `"type"` invisible, onglet `Ajustement`, Drag & Drop & CLI `--project` optionnel)

1. **`StudioCatalogBrowser.svelte` :**
   - Remplacer `color: var(--danger);` (absent de `tokens.css`) par `color: var(--error);`.
   - Ajouter la prop optionnelle `initialCategory?: string` : si renseignée, initialiser le premier `studioCatalog.search(currentDomain, ...)` sur `selectedFilter: 'category', selectedCategory: initialCategory`.
   - Dans `handleDragStart(e, item)` : en plus de `application/x-tc-catalog-item`, poser les MIME types natifs déjà acceptés par la timeline (`application/x-tc-text-preset` si `item.id.startsWith('text:')`, `application/x-tc-effect` si `item.id.startsWith('effect:')`, `application/x-tc-template` si `item.id.startsWith('template:')`).
2. **`StudioDomainBridgeCard.svelte` :**
   - Remplacer `border-radius: var(--radius-md);` (absent de `tokens.css`) par `border-radius: var(--radius-panel);`.
   - Remplacer `<Icon name="type" size={16} />` (icône inexistante dans `Icon.svelte`) par `<Icon name="text" size={16} />`.
3. **`StudioMontageView.svelte` :**
   - Supprimer les 3 loaders devenus inutilisés (`loadTabText`, `loadTabEffects`, `loadTabTemplate`).
   - Sur l'onglet `'Ajustement'`, passer `initialCategory="Ajustement rapide"` à `<StudioCatalogBrowser domain="filters_worlds" ... />` pour le distinguer réellement de `'Filtres'`.
4. **`src/agent_cli/editing_studio/catalog.rs` :**
   - Lorsque `--project` est omis sur `catalog apply`, `subprojects create` ou `subprojects insert`, résoudre automatiquement le projet actif via `Database::open()?.setting_value("active_project_id")` (repli premier projet non archivé), conformément à la signature `[--project <id>]`.

---

## Portes de Revalidation Séquentielles Obligatoires (8 cœurs logiques, TOUTES à code retour 0)

Exécuter dans cet ordre exact puis ajouter **`## 4. Revalidation post-audit X3`** dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X3-REPORT.md` :

1. Vérifier les 10 fichiers protégés (`0` modification), les tailles exactes (`catalog.rs < 26 000 o`, `catalog_sources.rs < 16 000 o`, `subprojects.rs < 24 000 o`, `TabMedia.svelte < 28 000 o`, `StudioMontageView.svelte < 20 000 o`, `StudioCatalogBrowser.svelte < 18 000 o`), `0 #[allow(dead_code)]`, `0` variable `--danger`/`--radius-md`, `0` nouvelle couleur hex/rgba UI v2.
2. `pnpm --dir native/track-content-desktop/resources/ui-v2 check` → **`0 errors and 0 warnings`**.
3. `pnpm --dir native/track-content-desktop/resources/ui-v2 build` → **code 0**.
4. `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings` → **code 0**.
5. Tests ciblés (`-- --test-threads=1`, tous `0 failed`) : `catalog`, `subprojects`, `workspace_leases`, `agent_registry`, `schemas`, `parity_contract_tests`, `--test no_unprotected_commands`.
6. `pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests` → **`PASS` (`FAIL: 0, WARN: 0`)**.
7. `cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` + smoke tests CLI réels (`editing-studio catalog search --domain templates` confirmant `totalCount > 0`, `editing-studio catalog search --domain template_bricks` confirmant des vrais IDs `brick:<id>:<track>` != `:main`, et `editing-studio subprojects list`).
