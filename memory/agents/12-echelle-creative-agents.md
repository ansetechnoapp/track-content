# Échelle créative à 4 niveaux pour agents (équivalent AE / Illustrator)

Consigne canonique de routage pour tout agent réalisant un montage, un habillage, une infographie ou une scène motion dans Track Content. Aucune 11e vue du Studio n’est nécessaire : tout passe par `Composition` (SSOT), `Code & Artefacts`, `editing-studio motion` et `editing-studio timeline`.

## Règle de choix immédiat (prendre le niveau minimal suffisant)

| Demande utilisateur | Niveau | Voie exacte dans Track Content |
|---|---|---|
| Coupes, B-roll, rythme, sous-titres, zooms/pans, transitions, étalonnage léger, ombres/lueurs, vignette, révélation par masque, mode de fusion, mouvement de caméra 2.5D | **Niveau 1 · Natif** | `editing-studio timeline edit` (`VideoClip`, `ImageClip`, `TextClip`, `GraphicClip`, keyframes Bézier, `clip_effects`, `clip_masks`, `set_clip_blend_mode`, `create_transform_group`) et `stage_director` |
| Flèches/tracés qui se dessinent, soulignements, jauges, viseurs, pictogrammes vectoriels ; image fixe composée, éventuellement en parallaxe | **Niveau 2 · Vectoriel et frame fixe** | `GraphicClip.box_style.vector_rig` (`VectorRig v1`), `.svg` nettoyé (`svgo`) ou vectorisé (`VTracer`) ; **Frame & Design** (`frame_studio`) pour les images fixes et la parallaxe 2.5D |
| Toute scène animée : infographie, data-viz, schéma, comparaison, zoom d'interface, typographie, HTML/SVG + GSAP | **Niveau 3 · LiveScene v1 (moteur par défaut)** | `editing-studio motion craft-render` : 8 composants structurés ou `custom_html` |
| Illustration à créer, retouche photo, personnage 2D articulé, plan héros impossible à filmer | **Niveau 4 · Pipeline externe** | Google Flow (≤ 25 % des plans) → GIMP (`video.gimp-image-treatment-*`) → VTracer (`vectorize_pipeline.py`), ou OpenToonz (VP9 alpha) |

## LiveScene v1 (Niveau 3)

- **8 composants structurés**, à essayer d'abord : `kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`, `stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`.
- **`custom_html`**, quand aucun ne convient : HTML/CSS/SVG + GSAP 3.14.2 local, sans réseau. Chaque élément manipulable porte `data-tc-id`, `data-tc-label`, `data-tc-kind`, `data-tc-start` et `data-tc-duration`.
- **Recette** : la source de vérité est `Composition.motion_craft_recipes`. La table SQLite et les fichiers `.recipe.json` ne sont que des miroirs.
- **Retouches humaines** : elles vivent dans `sceneOverrides`. Un agent les conserve quand il met une scène à jour.
- **Cuisson** : l'export recuit en tâche de fond les scènes modifiées, qu'il soit lancé par l'interface ou par un agent. Son statut expose l'avancement et `liveSceneWarnings` ; il s'annule comme un rendu.

### Moteurs gelés

- **`CodeMotionSpec` (`code_motion.rs`) : Legacy, aucun nouvel usage.** Il reste en service pour les compositions existantes. `gsap_local`, `html_css_animated`, `motion_local` et `three_local` sont remplacés par `custom_html`.
- **`template_macro.rs` : gelé.** Il est conservé pour les 15 manifestes existants et les quiz. Tout nouveau gabarit animé est une recette LiveScene.

## Boucle de travail agent obligatoire

1. **Découvrir** : `editing-studio motion craft-catalog` (composants, paramètres et exemples).
2. **Vérifier la requête** : `editing-studio motion craft-render <request.json> --dry-run`.
3. **Poser ou modifier** : `craft-render` pour une nouvelle scène, `craft-recipe` puis `craft-update` pour un clip existant.
4. **Contrôler l'image** : `editing-studio preview capture <project-id> <composition-id> --contact-sheet <N>`, puis ouvrir la planche. Elle montre les vraies images des vidéos. Dans le rapport :
   - `placeholder_video_frame_count` doit valoir `0` (sinon une vidéo est illisible) ;
   - `unbaked_live_scene_clip_ids` doit être vide (sinon l'image montrée est périmée : `editing-studio motion fast-preview` ou l'export recuit la scène) ;
   - `missing_asset_paths` doit être vide sur chaque image.
5. **Auditer** : `editing-studio retention audit --project <id>` et `editing-studio copyright audit --project <id>`. Un hook diaporama sans mouvement (`SLIDESHOW_HOOK_NO_MOTION`) bloque `min_retention_score`, quel que soit le score.
