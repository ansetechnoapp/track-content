# LOT-X3-SPEC — Dock Créatif Unifié (`StudioCatalog`), Sous-Projets Composés Réutilisables & Raccourcis `Générer IA`

Date : 2026-12-16  
Plan directeur : `native/track-content-desktop/docs/studio-experience-evolution/MASTER-PLAN.md`  
Tâches couvertes : **T09** (Moteur Rust `StudioCatalog` + favoris SQLite + filtre `Pour cette niche` `ChannelDna` + parité CLI/RPC/SSOT) · **T10** (Composant générique `StudioCatalogBrowser.svelte` + store `studioCatalog.svelte.ts`) · **T11** (Dock créatif pro unifié dans `StudioMontageView.svelte` + passerelles ateliers honnêtes) · **T12** (Sous-projets / Clips composés réutilisables `subprojects.rs`) · **T13** (Sous-onglet `Générer IA` dans le chutier `Médias`).  
Objectif : **Fédérer tous les catalogues créatifs sous une seule grammaire CapCut-grade partagée 1:1 entre l'opérateur humain et le petit agent local, tout en ajoutant les sous-projets composés réutilisables sans modifier aucun fichier protégé.**

---

## 0. Garde-fous Absolus & Inventaire Exact

### Fichiers STRICTEMENT PROTÉGÉS (NE PAS MODIFIER)
- `native/track-content-desktop/Cargo.toml`
- `native/track-content-desktop/Cargo.lock`
- `native/track-content-desktop/resources/ui-v2/package.json`
- `native/track-content-desktop/resources/ui-v2/pnpm-lock.yaml`
- `native/track-content-desktop/src/storage.rs`
- `native/track-content-desktop/resources/ui-v2/src/lib/state.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/lib/studio.svelte.ts`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioPreviewStage.svelte`
- `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioTimelineStrip.svelte`
- `scripts/bridge-watch.ps1`

### Contraintes transversales obligatoires
- **100 % `tokens.css` (Clair & Sombre) :** **0** nouvelle couleur hexadécimale ni `rgba(...)` codée en dur dans UI v2 (`color-mix(in srgb, var(...) X%, transparent)` autorisé).
- **Zéro warning & Zéro code mort :** `pnpm check` = `0 errors and 0 warnings`, `cargo clippy --bins --tests -- -D warnings` = `0 warning`, `0 #[allow(dead_code)]`, `0 std::process::Command::new` brut.
- **Modularité stricte :**
  - `src/editing_studio/catalog.rs` : **`< 26 000` octets**
  - `src/editing_studio/subprojects.rs` : **`< 24 000` octets**
  - `src/ui_bridge/studio_catalog.rs` : **`< 16 000` octets**
  - `resources/ui-v2/src/lib/studio/studioCatalog.svelte.ts` : **`< 10 000` octets**
  - `resources/ui-v2/src/components/studio/StudioCatalogBrowser.svelte` : **`< 18 000` octets**
  - `resources/ui-v2/src/components/studio/StudioDomainBridgeCard.svelte` : **`< 7 000` octets**
  - `resources/ui-v2/src/components/studio/TabMediaSubprojects.svelte` : **`< 11 000` octets**
  - `resources/ui-v2/src/components/studio/TabMedia.svelte` : **`< 28 000` octets**
  - `resources/ui-v2/src/components/studio/StudioMontageView.svelte` : **`< 20 000` octets**
  - `0` fichier Rust `> 204 800 o`, `0` fichier UI v2 `> 46 080 o`.

### Nouveaux fichiers à créer (9 fichiers)
1. `native/track-content-desktop/src/editing_studio/catalog.rs` *(T09, `< 26 000 o`)*
2. `native/track-content-desktop/src/editing_studio/subprojects.rs` *(T12, `< 24 000 o`)*
3. `native/track-content-desktop/src/ui_bridge/studio_catalog.rs` *(T09 + T12, `< 16 000 o`)*
4. `native/track-content-desktop/schemas/studio-catalog-request.v1.schema.json` *(T09)*
5. `native/track-content-desktop/schemas/studio-subprojects-request.v1.schema.json` *(T12)*
6. `native/track-content-desktop/resources/ui-v2/src/lib/studio/studioCatalog.svelte.ts` *(T10, `< 10 000 o`)*
7. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioCatalogBrowser.svelte` *(T10, `< 18 000 o`)*
8. `native/track-content-desktop/resources/ui-v2/src/components/studio/StudioDomainBridgeCard.svelte` *(T11, `< 7 000 o`)*
9. `native/track-content-desktop/resources/ui-v2/src/components/studio/TabMediaSubprojects.svelte` *(T12 + T13, `< 11 000 o`)*

### Rapport de clôture obligatoire
- `native/track-content-desktop/docs/studio-experience-evolution/LOT-X3-REPORT.md`

---

## 1. Étape 1 (T09) — Moteur Rust Unifié `StudioCatalog` (`src/editing_studio/catalog.rs`)

Créer `native/track-content-desktop/src/editing_studio/catalog.rs` (`< 26 000 o`) et le déclarer `pub mod catalog;` dans `src/editing_studio/mod.rs`.

### 1.1 Persistance des favoris sans toucher `src/storage.rs`
- Créer un helper `ensure_catalog_tables(conn: &rusqlite::Connection) -> Result<(), String>` exécutant `CREATE TABLE IF NOT EXISTS studio_catalog_favorites (item_id TEXT PRIMARY KEY, domain TEXT NOT NULL, created_at_ms INTEGER NOT NULL);` à l'ouverture (`Database::open()?`).
- Exposer :
  - `pub fn set_catalog_favorite(item_id: &str, domain: &str, favorite: bool) -> Result<bool, String>`
  - `pub fn list_catalog_favorite_ids() -> Result<std::collections::HashSet<String>, String>`

### 1.2 Modèles & Domaines unifiés (`#[serde(rename_all = "camelCase")]`)
- `pub enum CatalogDomain`:
  - `TextStyles` (`"text_styles"`)
  - `Effects` (`"effects"`)
  - `FiltersWorlds` (`"filters_worlds"`)
  - `Templates` (`"templates"`)
  - `TemplateBricks` (`"template_bricks"`)
  - `Subprojects` (`"subprojects"`)
- `pub struct StudioCatalogQuery`:
  - `project_id: Option<String>`
  - `domain: Option<String>`
  - `query: Option<String>`
  - `category: Option<String>`
  - `aspect_ratio: Option<String>`
  - `min_slots: Option<usize>`
  - `max_slots: Option<usize>`
  - `max_duration_sec: Option<f64>`
  - `for_niche: bool`
  - `favorites_only: bool`
- `pub struct StudioCatalogItem`:
  - `id: String` *(préfixé par domaine : `text:main_title`, `effect:grayscale`, `world:clean_studio`, `template:<id>`, `brick:<template_id>:<track_name>`, `subproject:<id>`)*
  - `domain: String`
  - `category: String`
  - `title: String`
  - `subtitle: String`
  - `tags: Vec<String>`
  - `aspect_ratio: Option<String>`
  - `slot_count: Option<usize>`
  - `duration_sec: Option<f64>`
  - `license: String` (`"local_builtin"` ou `"project_local"`)
  - `favorite: bool`
  - `niche_score: u32`
  - `niche_matched: bool`
  - `preview_style: serde_json::Value` *(métadonnées visuelles : `colorHex`, `bgHex`, `borderHex`, `gradientHex`, `pill` pour rendu vignette fidèle sans hex côté Svelte)*
- `pub struct StudioCatalogSearchResult`:
  - `channel_id: Option<String>`
  - `channel_name: Option<String>`
  - `total_count: usize`
  - `niche_match_count: usize`
  - `favorite_count: usize`
  - `categories: Vec<String>`
  - `items: Vec<StudioCatalogItem>`

### 1.3 Agrégation des sources existantes & Score `Pour cette niche` (`ChannelDna`)
1. **Agrégation réelle (zéro donnée inventée) :**
   - `text_styles` : les 6 presets de `super::text_presets::TextPresetKind` (`default`, `main_title`, `subtitle`, `accent_badge`, `framed_callout`, `highlight_yellow`) + styles web de `resources/editing-studio/text-motion-templates.json` (`webstyle:<id>`).
   - `effects` : `CompositionClipEffectKind::ALL` (`grayscale`, `sepia`, `gaussian_blur`, `drop_shadow`, `glow`, `color_adjust`, etc.) avec leurs catégories (`Couleur`, `Flou`, `Ombre & lueur`).
   - `filters_worlds` : les 8 ambiances de `super::stage_worlds` (`clean_studio`, `warm_editorial`, `cyber_terminal`, `deep_space`, `paper_archive`, `blueprint_grid`, etc.) + looks d'ajustement rapide (`adjust:contrast_doc`, `adjust:warm_film`, `adjust:cold_tech`, `adjust:bw_archive`).
   - `templates` & `template_bricks` : lus depuis `super::template_catalog_db::load_template_catalog()` avec leur `aspect_ratio`, leur nombre réel de slots/pistes (`slot_count`) et leur durée (`duration_sec`).
   - `subprojects` : lus depuis `super::subprojects::list_subprojects(project_id.as_deref())`.
2. **Score déterministe `ChannelDna` :**
   - Résoudre le `ChannelRecord` du `project_id` via `crate::workspace_hub::store::WorkspaceHubStore::open()` (`project_channel_map`, repli `active_channel`).
   - Calculer `niche_score`:
     - `+50` si `dna.default_world_id == Some(world_id)`.
     - `+20` si `aspect_ratio` correspond à `channel.target_format`.
     - `+15` par correspondance insensible à la casse entre `dna.tone_keywords` / `dna.preferred_skills` et `title` / `category` / `tags`.
     - `-40` si un terme de `dna.avoid_rules` apparaît dans `title` / `tags`.
   - `niche_matched = niche_score >= 15`. Si `query.for_niche == true`, filtrer `niche_matched == true` (avec repli propre si la chaîne n'a pas encore de `ChannelDna` configuré : retourner les éléments triés par score décroissant avec `niche_matched = true` sur le top 6).

### 1.4 Exécution `apply_catalog_item`
`pub fn apply_catalog_item(project_id: &str, composition_id: Option<&str>, item_id: &str, playhead_us: Option<i64>, clip_id: Option<&str>) -> Result<serde_json::Value, String>`:
- Résout la composition cible dans `StudioStore::open()?` et exécute l'opération réelle selon le préfixe de `item_id` (`text:`, `webstyle:`, `effect:`, `world:`, `adjust:`, `template:`, `brick:`, `subproject:`), sauvegarde la composition incrémentée et retourne `{ "ok": true, "appliedItemId": item_id, "composition": updated_comp }`.

---

## 2. Étape 2 (T12) — Sous-Projets / Clips Composés Réutilisables (`src/editing_studio/subprojects.rs`)

Créer `native/track-content-desktop/src/editing_studio/subprojects.rs` (`< 24 000 o`) et le déclarer `pub mod subprojects;` dans `src/editing_studio/mod.rs`.

1. **Table SQLite auto-initialisée (`ensure_subprojects_table`) :**
   ```sql
   CREATE TABLE IF NOT EXISTS studio_subprojects (
     subproject_id TEXT PRIMARY KEY,
     project_id TEXT NOT NULL,
     channel_id TEXT,
     name TEXT NOT NULL,
     aspect_ratio TEXT NOT NULL,
     duration_us INTEGER NOT NULL,
     clip_count INTEGER NOT NULL,
     payload_json TEXT NOT NULL,
     created_at_ms INTEGER NOT NULL,
     updated_at_ms INTEGER NOT NULL
   );
   ```
2. **Opérations déterministes :**
   - `create_subproject(project_id: &str, composition_id: Option<&str>, name: &str, clip_ids: &[String]) -> Result<SubprojectSummary, String>`:
     - Vérifie `!clip_ids.is_empty()` et résout tous les clips correspondants dans la composition (`video_clips`, `image_clips`, `text_clips`, `graphic_clips`, `quiz_clips`, `audio_clips`).
     - Calcule `min_start_us` et `max_end_us` ; normalise chaque clip capturé avec `start_us = clip.start_us - min_start_us` et `duration_us = max_end_us - min_start_us`, ainsi que les `keyframes`, `clip_effects`, `clip_visual_variations` et `assets` référencés.
     - Persiste dans `studio_subprojects` et retourne `SubprojectSummary` (`subprojectId`, `projectId`, `channelId`, `name`, `aspectRatio`, `durationUs`, `clipCount`, `createdAtMs`).
   - `list_subprojects(project_id: Option<&str>) -> Result<Vec<SubprojectSummary>, String>` (retourne les sous-projets du projet actif + ceux partagés sur la même chaîne `channel_id`).
   - `insert_subproject(project_id: &str, composition_id: Option<&str>, subproject_id: &str, playhead_us: i64) -> Result<serde_json::Value, String>`:
     - Charge le `payload_json`, génère de nouveaux `clip_id` uniques, décale tous les `start_us` de `+ playhead_us.max(0)`, réutilise ou crée les pistes nécessaires dans la composition, enregistre une `CompositionSequence` portant le nom du sous-projet, sauvegarde la composition et retourne `{ "ok": true, "subprojectId": subproject_id, "insertedClipIds": [...], "composition": updated_comp }`.
   - `delete_subproject(subproject_id: &str) -> Result<bool, String>`.

---

## 3. Étape 3 — Parité 100 % Agent-First (Schémas v1 + RPC + CLI + Registre SSOT + Garde-Bail)

1. **2 Schémas JSON v1 (Draft 2020-12, `additionalProperties: false`, enregistrés dans `src/agent_cli/schemas.rs`) :**
   - `schemas/studio-catalog-request.v1.schema.json`
   - `schemas/studio-subprojects-request.v1.schema.json`
2. **Handlers RPC (`src/ui_bridge/studio_catalog.rs`, `< 16 000 o` + dispatch dans `src/ui_bridge/handlers/studio_dispatch.rs`) :**
   - `studio.catalog.search`
   - `studio.catalog.favorite`
   - `studio.catalog.apply` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.subprojects.create`
   - `studio.subprojects.list`
   - `studio.subprojects.insert` *(émet `PushEvent::new("studio.composition.updated", ...)`)*
   - `studio.subprojects.delete`
3. **Garde-bail (`src/workspace_leases/guard.rs`) :**
   - Ajouter `"studio.catalog.search"` et `"studio.subprojects.list"` dans `READ_METHODS` pour qu'un bail agent actif ne bloque jamais la navigation dans le dock créatif.
4. **CLI (`src/agent_cli/editing_studio/template.rs` ou sous-module dédié `< 15 000 o` + routage dans `src/agent_cli/editing_studio.rs` & `src/agent_cli.rs`) :**
   - `editing-studio catalog search [--domain <d>] [--query <q>] [--category <c>] [--aspect-ratio <r>] [--min-slots <n>] [--max-slots <n>] [--max-duration-sec <f>] [--for-niche] [--favorites-only] [--project <id>]`
   - `editing-studio catalog favorite --id <item_id> --favorite <true|false>`
   - `editing-studio catalog apply --id <item_id> [--project <id>] [--composition <id>] [--playhead-us <us>]`
   - `editing-studio subprojects create --name <nom> --clip-ids <id1,id2,...> [--project <id>] [--composition <id>]`
   - `editing-studio subprojects list [--project <id>]`
   - `editing-studio subprojects insert --id <subproject_id> [--playhead-us <us>] [--project <id>] [--composition <id>]`
   - `editing-studio subprojects delete --id <subproject_id>`
5. **Registre SSOT (`src/agent_registry/catalog_cli_studio_ext.rs`) :**
   - Enregistrer les **7 actions CLI** (`cli.editing_studio.catalog.search`, `.favorite`, `.apply` et `cli.editing_studio.subprojects.create`, `.list`, `.insert`, `.delete`) avec leurs schémas, tags FR/EN et `rpc_method` correspondants (`agent_registry` tests à `0 failed`).
6. **Tests unitaires hors-ligne obligatoires (minimum 8 nouveaux tests) :**
   - Dans `src/editing_studio/catalog.rs` (4 tests) : agrégation multi-domaines, persistance favori `☆`, filtre `for_niche` selon `ChannelDna` (`default_world_id` & `avoid_rules`), et `apply_catalog_item` sur texte/effet.
   - Dans `src/editing_studio/subprojects.rs` (4 tests) : normalisation temporelle relative à `0` lors de `create_subproject`, persistance & listing par projet/chaîne, `insert_subproject` à `playhead_us` avec création de `CompositionSequence`, et `delete_subproject`.

---

## 4. Étape 4 (T10, T11, T13) — Dock Créatif Unifié UI v2, Sous-Projets & `Générer IA`

### 4.1 Store `resources/ui-v2/src/lib/studio/studioCatalog.svelte.ts` (`< 10 000 o`)
- État réactif `$state` : `items: StudioCatalogItem[]`, `categories: string[]`, `loading: boolean`, `error: string | null`, `domain: string`, `query: string`, `selectedFilter: 'all' | 'for_niche' | 'favorites' | 'category'`, `selectedCategory: string`, `aspectFilter: string`, `subprojects: SubprojectSummary[]`.
- Méthodes : `search(domain?, overrides?)`, `toggleFavorite(item)`, `applyItem(item, opts?)`, `refreshSubprojects()`, `createSubprojectFromSelection(name)`, `insertSubproject(subprojectId)`, `deleteSubproject(subprojectId)`.

### 4.2 Composant générique `StudioCatalogBrowser.svelte` (`< 18 000 o`, `100 % tokens.css`)
- **Props :** `{ domain: 'text_styles' | 'effects' | 'filters_worlds' | 'templates' | 'template_bricks'; title: string; subtitle: string; workshopView?: string; workshopLabel?: string }`.
- **Disposition CapCut-grade 3 zones :**
  1. En-tête compact + champ de recherche instantanée + pilules de filtre contextuelles (`Tout`, `16:9`, `9:16` sur `templates` / `filters_worlds`).
  2. Colonne gauche étroite (`112 px`) d'arbre de catégories :
     - **`Pour cette niche`** (badge compteur `nicheMatchCount`)
     - **`Favoris ☆`** (badge compteur `favoriteCount`)
     - Catégories réelles retournées par `studioCatalog.categories`
     - Lien discret en bas : `{workshopLabel} →` (`app.openStudioView(workshopView)`) quand `workshopView` est fourni.
  3. Grille visuelle 2–3 colonnes (`auto-fill, minmax(96px, 1fr)`) :
     - Aperçu visuel piloté par `item.previewStyle` (`colorHex`, `bgHex`, `borderHex`, `gradientHex`, `pill` — aucune couleur codée en dur dans le composant) ou pictogramme vectoriel `Icon`.
     - Badges compacts (`slotCount` ex. `5 clips`, `durationSec` ex. `8s`, étoile favori `★`, bouton `+` d'application 1-clic, `draggable="true"` avec `application/x-tc-catalog-item`).

### 4.3 Passerelles honnêtes `StudioDomainBridgeCard.svelte` (`< 7 000 o`, `100 % tokens.css`)
- Utilisé pour les onglets **`Son`** et **`Légendes`** dans le dock créatif de `Montage vidéo` :
  - Pour `Son` : présente les accès directs en 1 clic vers `Audio` (`app.openStudioView('audio_workshop')`), `Voice Studio` (génération voix IA), et la détection/coupe des silences du clip sélectionné (`studio.analyzeClipSilences()`), avec mention claire de l'arrivée du pack SFX local en Lot X4.
  - Pour `Légendes` : présente l'accès direct vers l'atelier `Texte & Sous-titres` (`app.openStudioView('text_audio_workshop')` — import sous-titres CapCut & synchronisation passages) et un raccourci rapide pour poser un sous-titre stylé (`studio.addTextPreset('subtitle')`).

### 4.4 Sous-projets & `Générer IA` dans `TabMediaSubprojects.svelte` (`< 11 000 o`) & `TabMedia.svelte` (`< 28 000 o`)
1. Dans `TabMedia.svelte` : étendre `studio.mediaSubTab` (`'project' | 'subprojects' | 'generate' | 'stock'`) avec 4 boutons segmentés compacts : `Projet`, `Sous-projets`, `Générer IA`, `Banques libres`.
2. Déléguer les vues `subprojects` et `generate` à `<TabMediaSubprojects mode={studio.mediaSubTab} />` afin de garder `TabMedia.svelte` confortablement sous `28 000` octets :
   - Mode `subprojects` : bouton **`Créer depuis la sélection ({selectedCount} clips)`** (saisie nom inline sans `<form>`, zéro rechargement), liste des sous-projets réutilisables avec durée, nombre de clips, bouton **`Insérer`** à la tête de lecture et suppression.
   - Mode `generate` : 3 cartes d'action réelles (zéro stub) ouvrant les ateliers existants : **Voix off IA (Voice Studio)** (`audio_workshop`), **Visuels & B-roll IA (Google Flow)** (`script_visuals` ou `browser`), **Scène 2.5D & Worlds** (`timeline`).

### 4.5 Dock créatif unifié dans `catalog.ts` & `StudioMontageView.svelte` (`< 20 000 o`)
- Mettre à jour `COMPOSITION_PANELS` dans `resources/ui-v2/src/lib/catalog.ts` :
  ```ts
  export const COMPOSITION_PANELS = [
    'Médias',
    'Son',
    'Texte',
    'Légendes',
    'Transitions',
    'Effets',
    'Filtres',
    'Ajustement',
    'Modèles & Worlds',
    'Séquences',
    'Skills',
  ] as const;
  ```
- Dans `StudioMontageView.svelte`, router :
  - `'Médias'` → `<TabMedia />`
  - `'Son'` → `<StudioDomainBridgeCard domain="audio" />`
  - `'Texte'` → `<StudioCatalogBrowser domain="text_styles" title="Texte & Styles" subtitle="Titres et cartels prêts à poser" workshopView="text_audio_workshop" workshopLabel="Atelier Texte & Script" />`
  - `'Légendes'` → `<StudioDomainBridgeCard domain="captions" />`
  - `'Transitions'` → `<StudioCatalogBrowser domain="template_bricks" title="Transitions & Briques" subtitle="Briques animées et transitions rapides" workshopView="timeline" workshopLabel="Atelier Motion & Vector" />`
  - `'Effets'` → `<StudioCatalogBrowser domain="effects" title="Effets vidéo" subtitle="Effets appliqués au clip sélectionné" />`
  - `'Filtres'` → `<StudioCatalogBrowser domain="filters_worlds" title="Filtres & Worlds" subtitle="Ambiances visuelles et looks" workshopView="timeline" workshopLabel="Mode Plateau 2.5D" />`
  - `'Ajustement'` → `<StudioCatalogBrowser domain="filters_worlds" title="Ajustement rapide" subtitle="Contraste, chaleur et looks couleur" />`
  - `'Modèles & Worlds'` → `<StudioCatalogBrowser domain="templates" title="Modèles & Worlds" subtitle="Recettes de montage filtrées par niche" workshopView="motion" workshopLabel="Bibliothèque Motion" />`
  - `'Séquences'` et `'Skills'` inchangés.
- Enregistrer les 9 nouveaux fichiers dans `expected_paths` de `src/ui_bridge/parity_contract_tests.rs`.

---

## 5. Portes de Validation Séquentielles Obligatoires (TOUTES à code retour 0)

Exécuter dans cet ordre exact sur **100 % des cœurs logiques** (sans bridage `--jobs 2` inutile, avec `-- --test-threads=1` sur les tests SQLite/registre), puis rédiger `native/track-content-desktop/docs/studio-experience-evolution/LOT-X3-REPORT.md` :

1. **Intégrité des 10 fichiers protégés, tailles exactes & hygiène CSS :**
   - Vérifier `0` modification sur `Cargo.toml`, `Cargo.lock`, `package.json`, `pnpm-lock.yaml`, `src/storage.rs`, `state.svelte.ts`, `studio.svelte.ts`, `StudioPreviewStage.svelte`, `StudioTimelineStrip.svelte`, `scripts/bridge-watch.ps1`.
   - Vérifier tous les plafonds de taille (`catalog.rs < 26 000 o`, `subprojects.rs < 24 000 o`, `studio_catalog.rs < 16 000 o`, `StudioCatalogBrowser.svelte < 18 000 o`, `TabMedia.svelte < 28 000 o`, `StudioMontageView.svelte < 20 000 o`, `0` Rust `> 204 800 o`, `0` UI v2 `> 46 080 o`), `0 #[allow(dead_code)]`, `0` nouvelle couleur hex/rgba dans UI v2.
2. **Svelte Check strict :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 check
   ```
   *(BLOQUANT : `0 errors and 0 warnings`.)*
3. **Build UI v2 multi-chunks :**
   ```powershell
   pnpm --dir native/track-content-desktop/resources/ui-v2 build
   ```
4. **Cargo Clippy strict :**
   ```powershell
   cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --bins --tests -- -D warnings
   ```
5. **Tests ciblés hors-ligne (`-- --test-threads=1`, tous `0 failed`) :**
   ```powershell
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop catalog -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop subprojects -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop workspace_leases -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop agent_registry -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop schemas -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop parity_contract_tests -- --test-threads=1
   cargo test --manifest-path native/track-content-desktop/Cargo.toml --test no_unprotected_commands -- --test-threads=1
   ```
6. **Porte Qualité Unifiée :**
   ```powershell
   pwsh -NoProfile -ExecutionPolicy Bypass -File native/track-content-desktop/packaging/Invoke-MaintenanceGate.ps1 -SkipTests
   ```
   *(BLOQUANT : `PASS`, `FAIL: 0`, `WARN: 0`.)*
7. **Build `debug` + Smoke Tests CLI réels & Rapport :**
   ```powershell
   cargo build --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio catalog search --for-niche
   native/track-content-desktop/target/debug/track-content-desktop.exe editing-studio subprojects list
   ```
   Consigner toutes les tailles en octets, les sorties exactes des 7 portes et le contrôle des 10 fichiers protégés dans `native/track-content-desktop/docs/studio-experience-evolution/LOT-X3-REPORT.md`.
