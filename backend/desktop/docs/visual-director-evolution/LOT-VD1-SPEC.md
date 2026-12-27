# LOT-VD1-SPEC — Registre Vivant Universel (36 Formats Visuels Multi-Domaines) & Moteur de Recommandation

**Vague :** 1 / 4 (**Code-Only — n'exécute AUCUN `cargo` ni `pnpm` à la fin de cette vague**)
**Plan parent :** `native/track-content-desktop/docs/visual-director-evolution/MASTER-PLAN.md`

---

## 1. Objectif
Construire le **Registre Vivant Universel des Formats Visuels** de Track Content Desktop : un catalogue piloté par données (JSON embarqué + extension SQLite à chaud), couvrant **tous les domaines vidéo** (documentaire, éducation/tutoriels, fiction/storytelling, quiz/classements/gaming, tests/comparatifs produits, bien-être/cuisine/lifestyle, actualités/sport/finance, Shorts 9:16) et exposant un **moteur de recommandation déterministe** pour guider les petits agents en 1 commande.

---

## 2. Inventaire Exact des Fichiers (Vague 1)

### Nouveaux fichiers à créer (5)
1. `native/track-content-desktop/resources/editing-studio/visual-formats-catalog.v1.json`
2. `native/track-content-desktop/src/editing_studio/visual_formats.rs` *(<= 28 Ko)*
3. `native/track-content-desktop/src/agent_cli/editing_studio/visual_formats.rs` *(<= 10 Ko)*
4. `native/track-content-desktop/src/agent_registry/catalog_cli_visual_formats.rs` *(<= 8 Ko)*
5. `native/track-content-desktop/schemas/visual-format-upsert.v1.schema.json`

### Fichiers existants à modifier (chirurgical)
1. `native/track-content-desktop/src/editing_studio/mod.rs` *(exposer `pub mod visual_formats;`)*
2. `native/track-content-desktop/src/agent_cli/editing_studio.rs` *(déclarer `mod visual_formats;`, router `["visual-formats", rest @ ..]`)*
3. `native/track-content-desktop/src/agent_cli/schemas.rs` *(enregistrer `"visual-format-upsert.v1.schema.json"`)*
4. `native/track-content-desktop/src/agent_registry/mod.rs` *(déclarer `pub mod catalog_cli_visual_formats;` et l'ajouter à `registry()`)*
5. `native/track-content-desktop/src/ui_bridge/studio_catalog.rs` *(ou `studio_visuals.rs` : ajouter le routage RPC `studio.visual_formats.list`, `studio.visual_formats.show`, `studio.visual_formats.recommend`, `studio.visual_formats.upsert`, `studio.visual_formats.delete` — vérifier la taille < 200 Ko)*
6. `native/track-content-desktop/src/ui_bridge/handlers/studio_dispatch.rs` *(router `m if m.starts_with("studio.visual_formats.")`)*

---

## 3. Taxonomie Universelle Verrouillée (Rust Consts + JSON)

### A. 9 Archétypes de Domaines (`DOMAIN_ARCHETYPES`)
```rust
pub const DOMAIN_ARCHETYPES: [&str; 9] = [
    "documentary_investigation",
    "education_tutorial",
    "storytelling_fiction",
    "entertainment_quiz_ranking",
    "product_review_comparison",
    "lifestyle_wellness_mindset",
    "news_commentary_sports",
    "short_form_vertical",
    "custom",
];
```

### B. 12 Intentions de Scène Universelles (`SCENE_INTENTS`)
```rust
pub const SCENE_INTENTS: [&str; 12] = [
    "hook_attention",
    "prove_fact_source",
    "show_data_metric",
    "compare_evaluate",
    "explain_mechanism",
    "demonstrate_howto",
    "locate_journey",
    "tell_story_character",
    "entertain_gamify",
    "showcase_product_object",
    "evoke_emotion_breathe",
    "transition_cta_chapter",
];
```

### C. 9 Familles de Formats (`VISUAL_FORMAT_FAMILIES`)
`proof_archive`, `data_comparison`, `explainer_education`, `typography_ui`, `storytelling_craft`, `entertainment_interactive`, `cinema_atmosphere`, `spatial_3d`, `custom_discovered`.

### D. Les 36 Formats Built-In de `visual-formats-catalog.v1.json`
Chaque entrée respecte le schéma `VisualFormatRecord` (`camelCase`) :
- `formatId` (slug unique `snake_case`)
- `nameFr` (libellé clair <= 80 car.)
- `family` (l'une des 9 familles)
- `summaryFr` (description concrète <= 240 car.)
- `bestForIntents` (1..=4 intentions parmi `SCENE_INTENTS`)
- `avoidForIntents` (0..=4 intentions déconseillées)
- `domainAffinities` (1..=9 domaines parmi `DOMAIN_ARCHETYPES`, avec `"all"` accepté ou liste explicite — utiliser des slugs explicites de `DOMAIN_ARCHETYPES`)
- `aspectRatios` (`["16:9", "9:16", "1:1"]` selon pertinence)
- `generationMethod` (`"reuse_archive" | "template_svg_html" | "stage_25d" | "frame_parallax" | "video_broll" | "threejs_3d" | "ai_generative" | "hybrid"`)
- `engineTargets` (ex. `["frame_studio", "stage_director"]`, `["hyperframes", "motion_templates"]`, `["broll_assembler", "intelli_search"]`, `["google_flow_cef"]`, `["quiz_clip"]`)
- `trackContentRecipe` (1 à 4 étapes CLI/Studio concrètes <= 160 car. chacune)
- `costTier` (`"free_zero_eur"` | `"free_quota_ai"`)
- `maturityStatus` (`"native_ready"` | `"template_ready"` | `"ai_hybrid"` | `"software_gap"`)
- `recommendedDurationSec`: `{ "min": f32, "ideal": f32, "max": f32 }`
- `baseRoiTier`: `"S" | "A" | "B"`
- `isCustom`: `bool` (`false` pour les 36 built-ins, `true` pour les formats ajoutés en SQLite)

**Liste obligatoire des 36 `formatId` built-ins :**
1. `press_clipping_highlight` (`proof_archive`, `S`, `template_ready`)
2. `document_redacted_board` (`proof_archive`, `A`, `native_ready`)
3. `parallax_25d_photo` (`proof_archive`, `S`, `native_ready`)
4. `real_archive_clip` (`proof_archive`, `S`, `native_ready`)
5. `animated_chart_graph` (`data_comparison`, `S`, `template_ready`)
6. `kpi_counter_card` (`data_comparison`, `S`, `native_ready`)
7. `split_screen_ab` (`data_comparison`, `A`, `native_ready`)
8. `scrolling_timeline` (`data_comparison`, `A`, `native_ready`)
9. `bento_grid_focus` (`data_comparison`, `A`, `template_ready`)
10. `spec_table_scorecard` (`data_comparison`, `S`, `template_ready`) — *Reviews, Produits, Tech, Auto, Sport*
11. `animated_map_route` (`explainer_education`, `A`, `template_ready`)
12. `process_flow_diagram` (`explainer_education`, `A`, `native_ready`)
13. `exploded_blueprint_callout` (`explainer_education`, `A`, `native_ready`)
14. `whiteboard_sketch_draw` (`explainer_education`, `A`, `native_ready`)
15. `code_terminal_walkthrough` (`explainer_education`, `S`, `native_ready`) — *Dev, Code, Cyber, Tech*
16. `screencast_ui_zoom` (`explainer_education`, `S`, `native_ready`) — *Tutoriels logiciels, SaaS, Gaming, Finance*
17. `step_recipe_checklist` (`explainer_education`, `S`, `native_ready`) — *Cuisine, Fitness, DIY, Cours*
18. `kinetic_typography_pure` (`typography_ui`, `A`, `native_ready`)
19. `behind_subject_title` (`typography_ui`, `A`, `native_ready`)
20. `text_match_cut_burst` (`typography_ui`, `A`, `native_ready`)
21. `social_chat_ui_mockup` (`typography_ui`, `A`, `template_ready`) — *Actu, Réseaux, Storytelling, Commentaire*
22. `news_broadcast_lower_third` (`typography_ui`, `A`, `template_ready`) — *Actu, Sport, Finance, Débat*
23. `cutout_mixed_media_collage` (`storytelling_craft`, `A`, `native_ready`)
24. `stage_25d_puppet_scene` (`storytelling_craft`, `S`, `native_ready`)
25. `comic_manga_panel_flow` (`storytelling_craft`, `S`, `template_ready`) — *Fiction, Horreur, Mythologie, Contes*
26. `minimal_character_explainer` (`storytelling_craft`, `A`, `native_ready`) — *Vulgarisation, Psychologie, Humour*
27. `retro_analog_crt_film` (`storytelling_craft`, `A`, `native_ready`)
28. `quiz_countdown_board` (`entertainment_interactive`, `S`, `native_ready`) — *Quiz, Éducation ludique, Shorts*
29. `ranking_tierlist_countdown` (`entertainment_interactive`, `S`, `template_ready`) — *Top 10, Tier-Lists, Gaming, Cinéma, Produits*
30. `reaction_pip_commentary` (`entertainment_interactive`, `A`, `native_ready`) — *Commentaire, Gaming, Divertissement*
31. `broll_atmospheric_real` (`cinema_atmosphere`, `S`, `native_ready`)
32. `cinematic_ai_hero_shot` (`cinema_atmosphere`, `B`, `ai_hybrid`, `costTier: "free_quota_ai"`)
33. `editorial_concept_illustration` (`cinema_atmosphere`, `A`, `native_ready`)
34. `contemplative_ambient_quote` (`cinema_atmosphere`, `A`, `native_ready`) — *Bien-être, Psychologie, Motivation, Ambient*
35. `parametric_3d_threejs` (`spatial_3d`, `B`, `template_ready`)
36. `liquid_glass_floating_cards` (`spatial_3d`, `A`, `native_ready`)

---

## 4. Store SQLite Extensible (`studio_custom_visual_formats`) & Algorithme de Recommandation

### A. Table SQLite auto-initialisée (dans `src/editing_studio/visual_formats.rs`, ZÉRO touche à `src/storage.rs`)
```sql
CREATE TABLE IF NOT EXISTS studio_custom_visual_formats (
    format_id TEXT PRIMARY KEY,
    payload_json TEXT NOT NULL,
    source_pattern_id TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
```
- `list_formats()` fusionne les 36 built-ins embarqués (`include_str!("../../resources/editing-studio/visual-formats-catalog.v1.json")`) avec les overrides/ajouts de `studio_custom_visual_formats` (un custom peut soit ajouter un 37ᵉ+ format découvert dans `Creators Radar`, soit enrichir la recette d'un format existant).

### B. Moteur de Recommandation Déterministe (`recommend_formats`)
Paramètres d'entrée (`VisualFormatRecommendQuery`) :
- `intent: String` *(requis, validé contre `SCENE_INTENTS`)*
- `domain: Option<String>` *(optionnel, défaut `"custom"` / neutre si absent)*
- `aspect_ratio: Option<String>` *(ex. `"16:9"`, `"9:16"`, `"1:1"`)*
- `recent_format_ids: Vec<String>` *(derniers formats utilisés dans les scènes N-1, N-2 pour anti-monotonie)*
- `preferred_format_ids: Vec<String>` *(issus de la déclinaison de style de la niche)*
- `avoid_format_ids: Vec<String>` *(issus de la déclinaison de style ou `avoidRules`)*
- `zero_cost_first: bool` *(défaut `true`)*
- `limit: usize` *(défaut `5`, borné `1..=12`)*

Scoring déterministe (transparent dans la réponse `scoreBreakdown`) :
- `+40` si `intent` est dans `bestForIntents` (ou `-60` si dans `avoidForIntents`)
- `+25` si `domain` est dans `domainAffinities`
- `+15` si `formatId` est dans `preferred_format_ids` (`-50` si dans `avoid_format_ids`)
- `+12` si `aspect_ratio` correspond (ou `-30` si incompatible)
- `+10` pour Tier `S`, `+6` pour Tier `A`, `+2` pour Tier `B`
- `+8` si `zero_cost_first && costTier == "free_zero_eur"` (`-10` pour `free_quota_ai` sauf sur `hook_attention` ou `storytelling_fiction`)
- `+5` si `maturityStatus == "native_ready"` (`+2` pour `template_ready`, `-20` pour `software_gap`)
- **Anti-monotonie :** `-45` si `formatId` == dernier format utilisé (`recent[last]`), `-22` si présent dans l'avant-dernier (`recent[len-2]`).

### C. Commandes CLI & RPC
- `editing-studio visual-formats list [--domain <d>] [--family <f>] [--intent <i>] [--maturity <m>]`
- `editing-studio visual-formats show <format-id>`
- `editing-studio visual-formats recommend --intent <i> [--domain <d>] [--aspect <16:9|9:16|1:1>] [--recent <id1,id2>] [--limit <n>] [--allow-ai]`
- `editing-studio visual-formats upsert <request.json>` *(valide contre `visual-format-upsert.v1.schema.json`)*
- `editing-studio visual-formats delete <format-id> [--confirm]` *(supprime uniquement un override/format custom SQLite ; refuse de supprimer un built-in)*

### D. Tests Unitaires à inclure dans `src/editing_studio/visual_formats.rs`
1. `builtin_catalog_loads_all_36_valid_formats_across_all_domains` (vérifie `len() == 36`, tous les `domainAffinities` / `bestForIntents` valides, et couverture des 8 archétypes de domaines).
2. `recommend_adapts_ranking_to_domain_and_penalizes_recent_repeats` (vérifie que pour `demonstrate_howto` en `education_tutorial` on obtient `code_terminal_walkthrough`/`screencast_ui_zoom`, pour `compare_evaluate` en `product_review_comparison` on obtient `spec_table_scorecard`/`split_screen_ab`, pour `entertain_gamify` en `entertainment_quiz_ranking` on obtient `quiz_countdown_board`/`ranking_tierlist_countdown`, et qu'un format dans `recent_format_ids` descend immédiatement).
3. `custom_format_upsert_persists_and_extends_living_registry` (ajoute un 37ᵉ format découvert, vérifie son apparition dans `list` et `recommend`, puis le supprime proprement).
