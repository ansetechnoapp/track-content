# LOT-VD2-SPEC — Déclinaisons de Style Multi-Domaines (`niche_forge` + `channel_plan`), Contrat `shot-list.v1` & Pont Découverte `creators_radar`

**Vague :** 2 / 4 (**Code-Only — n'exécute AUCUN `cargo` ni `pnpm` à la fin de cette vague**)
**Plan parent :** `native/track-content-desktop/docs/visual-director-evolution/MASTER-PLAN.md`

---

## 1. Objectif
1. Donner à chaque niche son **`domainArchetype`** (pour ne plus jamais supposer qu'une chaîne est un documentaire) et ses **Déclinaisons de Style (`styleVariations`, 0 à 10, 3 à 5 recommandées)** dans `niche_forge`.
2. Faire en sorte que `channel-plan launch` sélectionne automatiquement une déclinaison cohérente **sans répéter celle du dernier épisode lancé** (sauf override explicite) et l'injecte de manière ultra-compacte dans `topic-seed` (`<= 6 000 B` garanti).
3. Formaliser le contrat JSON canonique **`visual-shot-list.v1.schema.json`** produit à l'étape `09 · visual_shot_list`.
4. Relier `creators_radar` (`radar_video_patterns`) au Registre Vivant via `visual_format_id` pour boucler la veille hebdomadaire de nouveaux formats sur n'importe quelle niche.

---

## 2. Inventaire Exact des Fichiers (Vague 2)

### Nouveaux fichiers à créer (1)
1. `native/track-content-desktop/schemas/visual-shot-list.v1.schema.json`

### Fichiers existants à modifier (chirurgical — ZÉRO touche à `src/storage.rs` ni `Cargo.toml`)
1. `native/track-content-desktop/src/niche_forge/mod.rs` *(ajouter `StyleVariation` dans les exports, champs `domain_archetype: String` + `style_variations: Vec<StyleVariation>` sur `NicheStyleProfile` avec `#[serde(default)]`)*
2. `native/track-content-desktop/src/niche_forge/store.rs` *(migration idempotente dans `ensure_style_profile_columns()` : `domain_archetype TEXT NOT NULL DEFAULT 'custom'` et `style_variations_json TEXT NOT NULL DEFAULT '[]'`)*
3. `native/track-content-desktop/src/niche_forge/store_skills.rs` *(struct `StyleVariation`, validation stricte `0..=10` variantes, validation `domainArchetype` contre `DOMAIN_ARCHETYPES`, lecture/écriture des 2 colonnes dans `style_for` et `save_style`)*
4. `native/track-content-desktop/schemas/niche-forge-style-request.v1.schema.json` *(ajouter `domainArchetype` et `styleVariations`)*
5. `native/track-content-desktop/src/channel_plan/mod.rs` & `store.rs` & `store_items.rs` *(colonne idempotente `style_variation_id TEXT NOT NULL DEFAULT ''` sur `channel_plan_items`, acceptée dans `channel-plan-item-request.v1.schema.json`)*
6. `native/track-content-desktop/src/channel_plan/launch.rs` *(sélection automatique anti-répétition de `style_variation_id` depuis `niche_style_profiles.style_variations_json` + injection compacte dans `topic-seed`)*
7. `native/track-content-desktop/schemas/channel-plan-item-request.v1.schema.json` *(ajouter `styleVariationId` optionnel)*
8. `native/track-content-desktop/src/creators_radar/mod.rs` & `store_videos.rs` *(colonne idempotente `visual_format_id TEXT NOT NULL DEFAULT ''` sur `radar_video_patterns` + exposition sur `VideoPatternRecord`)*
9. `native/track-content-desktop/schemas/creators-pattern-request.v1.schema.json` *(ajouter `visual_format_id` optionnel max 80 car.)*
10. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"visual-shot-list.v1.schema.json"`)*

---

## 3. Spécifications Détaillées

### A. Struct `StyleVariation` (`src/niche_forge/store_skills.rs`)
```rust
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StyleVariation {
    pub variation_id: String,         // slug 1..=64 car., unique dans la niche
    pub title: String,                // 1..=80 car. (ex. "Salle Blanche Tech", "Atelier Cuisine Lumineux")
    #[serde(default)]
    pub world_id: Option<String>,     // World optionnel compatible (ou None si pas de World 2.5D)
    #[serde(default)]
    pub accent_hex: String,           // ex. "#38bdf8" (0..=16 car.)
    #[serde(default)]
    pub mood_summary: String,         // 0..=240 car.
    #[serde(default)]
    pub preferred_format_ids: Vec<String>, // 0..=8 formatIds du Registre Vivant
    #[serde(default)]
    pub avoid_format_ids: Vec<String>,     // 0..=8 formatIds
    #[serde(default)]
    pub when_to_use: String,          // 0..=200 car. (ex. "Tests produits haut de gamme / comparatifs")
}
```
- **Validation :** max `10` variations par niche, `variationId` uniques (`validate_slug`), `domainArchetype` défaut `"custom"` si absent (rétrocompatibilité 100 % sur les 3 niches existantes !).

### B. Sélection Anti-Répétition à `channel-plan launch` (`src/channel_plan/launch.rs`)
Lors du lancement d'un sujet (`launch_item_inner`) :
1. Lire `(domain_archetype, style_variations_json)` dans `niche_style_profiles` pour `(account_id, channel_id)`.
2. Si `style_variations` est non vide :
   - Si `item.style_variation_id` est explicitement renseigné et existe dans `style_variations`, l'utiliser.
   - Sinon, chercher le `style_variation_id` du dernier item lancé (`ORDER BY updated_at_ms DESC LIMIT 1` où `linked_project_id IS NOT NULL AND style_variation_id <> ''`).
   - Choisir la **variante suivante dans l'ordre** (ou la 1re variante dont les mots-clés de `when_to_use` / `title` matchent le titre/angle du sujet tout en étant différente de la dernière utilisée ; si 1 seule variante existe, la réutiliser).
   - Persister le `style_variation_id` retenu sur `channel_plan_items` au moment du `UPDATE status='in_production'`.
3. Injecter de façon **ultra-compacte** (1 à 2 lignes courtes, toujours bien sous 6 000 octets) dans `topic-seed` (`project_skills`) :
   - `"Domaine niche : {domain_archetype} · Déclinaison épisode : {variation.title} ({variation.variation_id})"`
   - Si `preferred_format_ids` non vide : `"Formats privilégiés : {ids.join(\", \")}"`
   - `parametersOverride`: `{"domainArchetype": ..., "styleVariationId": ..., "styleVariationWorldId": ...}`
   - `allowedCommandsAdd`: `"editing-studio visual-formats recommend --intent <intent> --domain {domain_archetype}"`
4. Si `style_variations` est vide, ne rien ajouter de superflu (comportement existant préservé à 100 %).

### C. Schéma Canonique `schemas/visual-shot-list.v1.schema.json`
Format structuré produit à l'étape `09 · visual_shot_list` (sauvegardé dans le projet, ex. `docs/shot-list.v1.json`) :
- `schemaVersion`: `1`
- `projectId`: string
- `domainArchetype`: enum `DOMAIN_ARCHETYPES`
- `aspectRatio`: enum `["16:9", "9:16", "1:1", "4:5"]`
- `styleVariationId`: string (optionnel)
- `scenes`: array (minItems 1, maxItems 400) d'objets :
  - `sceneId`: string (`"S01"`, `"S02"`, ...)
  - `startUs`: integer >= 0
  - `endUs`: integer > 0
  - `narrationExcerpt`: string (1..=300 car.)
  - `sceneIntent`: enum `SCENE_INTENTS`
  - `formatId`: string (slug d'un format du Registre Vivant)
  - `styleVariationId`: string (optionnel, hérite de la racine)
  - `generationMethod`: enum `["reuse_archive", "template_svg_html", "stage_25d", "frame_parallax", "video_broll", "threejs_3d", "ai_generative", "hybrid"]`
  - `assetCount`: integer (1..=20)
  - `timingCues`: array optionnel `{ "offsetMs": int, "action": string, "element": string }`
  - `oneLineJustification`: string (5..=220 car.)

### D. Tests Unitaires à inclure (Vague 2)
1. Dans `niche_forge/tests.rs` : sauvegarde & relecture de `domainArchetype` + `styleVariations` (2 variantes), rejet au-delà de 10 ou `variationId` dupliqué.
2. Dans `channel_plan/tests.rs` : lancement séquentiel de 2 items sur une chaîne ayant 3 `styleVariations` → vérifie que l'épisode #2 ne répète pas la variante de l'épisode #1 et que `topic-seed` reçoit bien `domainArchetype` + `styleVariationId`.
3. Dans `creators_radar/tests.rs` : création d'un pattern horodaté avec `visual_format_id: "comic_manga_panel_flow"` (ou un format émergent) et relecture intacte.
