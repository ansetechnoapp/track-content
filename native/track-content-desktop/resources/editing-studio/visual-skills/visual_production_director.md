# Directeur Visuel Universel & Découpage Scène par Scène

Ce skill global est **obligatoire à l'étape `09 · visual_shot_list`** de tout projet vidéo dans Track Content Desktop, quel que soit le domaine de la chaîne : documentaire/enquête, éducation/tutoriels/code, fiction/storytelling, quiz/classements/gaming, tests/comparatifs produits, bien-être/cuisine/lifestyle, actualités/sport/finance ou Shorts/Reels 9:16.

Son objectif est simple : **éliminer l'improvisation visuelle, la monotonie et l'aspect « 100 % machine »**, en s'appuyant sur le Registre Vivant des 36+ formats visuels (`editing-studio visual-formats`) et sur le moteur natif **Motion Craft 30 fps ré-éditable** (`editing-studio motion craft-catalog` / `craft-render` / `craft-recipe` / `craft-update` / `fast-preview`).

## Procédure exécutable en 6 étapes

### 1. Lire l'identité, les DesignTokens et la déclinaison active
Avant de découper quoi que ce soit, récupérer :
- `domainArchetype` (l'un des 9 archétypes universels de domaine)
- `visualGrammar.designTokens` (palette mate, `allowNeonGlow`, `bottomSafeZonePx`, `captionMode16x9`, `preferFacelessReferences`)
- `aspectRatio` (`16:9`, `9:16`, `1:1` ou `4:5`)
- `styleVariationId` active (sélectionnée automatiquement sans répétition par `channel-plan launch`)

Commandes utiles :
```text
track-content-desktop --compact niche-forge style get
track-content-desktop --compact editing-studio visual-formats list --domain <domainArchetype>
track-content-desktop --compact editing-studio motion craft-catalog
```

### 2. Découper la narration en scènes courtes et intentionnelles
Découper le script ou l'audio minuté en segments de **2 à 8 secondes** (**1,5 à 3 s** en `short_form_vertical`).
Classer chaque scène dans l'une des **12 intentions fonctionnelles universelles (`sceneIntent`)** :
- `hook_attention`, `prove_fact_source`, `show_data_metric`, `compare_evaluate`
- `explain_mechanism`, `demonstrate_howto`, `locate_journey`, `tell_story_character`
- `entertain_gamify`, `showcase_product_object`, `evoke_emotion_breathe`, `transition_cta_chapter`

### 3. Interroger le moteur de recommandation déterministe
Pour chaque scène, interroger le Registre Vivant en passant les deux derniers formats utilisés (`--recent`) afin de garantir l'anti-monotonie :
```text
track-content-desktop --compact editing-studio visual-formats recommend --intent <sceneIntent> --domain <domainArchetype> --aspect <ratio> --recent <n-1,n-2> --limit 3
```
**Règle d'or :** jamais 3 scènes consécutives dans le même `formatId` (sauf mode contemplatif explicite en `lifestyle_wellness_mindset`).

### 4. Appliquer la Pyramide Économe (0 € d'abord) + Présence Humaine Modulaire
1. **Priorité 1 — Réutilisation & sources réelles libres** (`intelli_search`, Pexels/Pixabay, archives domaine public, captures réelles via `browser capture-target --text "..." [--exact] [--index <n>]`).
2. **Priorité 2 — Moteur natif Motion Craft 30 fps ré-éditable (8 composants + 20 glyphes + `logoPath` officiels) :** `editing-studio motion craft-render <request.json>` pour `kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight` (auto-lecture `.meta.json`, cercle **feutre main levée `hand_drawn`** + `handNote`), `clean_typo_punch`, `stacked_ui_cards`, `split_verdict_matrix` et `chapter_card_clean`. Chaque clip inséré sauvegarde sa recette dans SQLite + `.recipe.json` et reste **100 % modifiable depuis l'onglet `Scène` de l'Inspecteur** ou via `editing-studio motion craft-update <request.json>`. **Interdiction** d'improviser des scripts HTML/CDP jetables.
3. **Priorité 3 — Présence humaine obligatoire (casser la froideur « machine ») :** sur les punchlines (`clean_typo_punch`), chapitres (`chapter_card_clean`) et relances de dialogue, injecter un vrai B-roll humain en arrière-plan (`params.backdrop: { mediaPath, dimOpacity, blurPx, kenBurns }`), activer le surlignage feutre main levée (`highlightStyle: "hand_drawn"`, `handNote`) et/ou le médaillon Duo/Présentateur (`params.speakerOverlay: { enabled: true, name, role, avatarPath, position, showWaveform }`).
4. **Priorité 4 — IA générative (Google Flow)** réservée aux plans héros impossibles à filmer (`<= 25 %` par défaut, tolérance plus large en `storytelling_fiction`).

### 5. Produire `docs/shot-list.v1.json`
Écrire le plan de plans conforme au contrat `schemas/visual-shot-list.v1.schema.json` :
- `sceneId`, `startUs`, `endUs` (`endUs > startUs`), `narrationExcerpt`
- `sceneIntent`, `formatId`, `generationMethod`, `assetCount`
- `timingCues` précis si le format anime des éléments clés
- `oneLineJustification` expliquant le choix visuel en une phrase courte

Ce fichier est vérifié automatiquement par `shot_list_format_diversity` et `shot_list_zero_cost_discipline`.

### 6. Boucle de découverte continue (`Creators Radar`)
Si un format émergent performant est observé dans `Creators Radar` et absent du catalogue built-in :
- l'enregistrer à chaud via `editing-studio visual-formats upsert <request.json>`,
- ou ouvrir un `software_gap` dans `Capability Lab` si un moteur/template manque encore.

## Les 6 lois impératives de production faceless (anti-diaporama & présence humaine)

1. **Loi Anti-Diaporama & Ré-éditabilité (Motion Craft 30 fps) :** interdiction stricte d'aplatir des graphiques, compteurs, cartes ou schémas en suite de PNG fixes. Utiliser les 8 composants `editing-studio motion craft-render` (recette persistée, ré-éditable depuis la timeline via l'onglet `Scène` ou `craft-update`, `DomPreRenderAudit` + `BROKEN_IMAGE` bloquants, reconnu nativement par `retention_audit`).
2. **Loi Présence Humaine (Anti-Froid) :** ne jamais enchaîner plus de 10 s de fonds sombres unis sans ancrage humain (B-roll humain réel via `params.backdrop`, annotation feutre main levée `hand_drawn` + `handNote`, ou médaillon Duo/Présentateur `speakerOverlay` / personnage animé Puppet sur les relances de dialogue).
3. **Loi des 3 Références 100 % Faceless :** le Lookbook préalable (`creators references top3 --prefer-faceless`) doit inclure des références 100 % faceless animées (ex. ByteByteGo, Fireship, CodeHead).
4. **Loi Capture UI Réelle & Ciblée (`browser capture-target`) :** capturer les vraies pages `1920×1080` via CEF avec `--text` + `--exact`/`--index` pour éviter les faux matchs (`50K` au lieu de `50 €`) et vérifier `targetRectPx` dans `.meta.json`.
5. **Loi Sous-titres 16:9 propres, Ordre Z & Couverture Continue :** en 16:9 long-form, privilégier le `.srt` sidecar (`captions export-srt`) ; en 9:16 brûlé, garder `Légendes Auto` en index `0`. Couverture visuelle continue à 100 % (0 trou >= 0,5 s).
6. **Loi Mixage SFX Audible & Mini-Export Test (`fast-preview`) :** activer `autoPlaceSfx: true` (SFX v2.1 tactiles non destructifs) et vérifier obligatoirement `editing-studio motion fast-preview --start-sec 0 --end-sec 30` (`estimatedLufs`, `sfxToVoicePeakDeltaDb` dans `[-12, -3]`, 0 `SFX_TOO_QUIET`, 0 `MIX_CLIPPING`, 0 `MISSING_AUDIO_FILE`).
