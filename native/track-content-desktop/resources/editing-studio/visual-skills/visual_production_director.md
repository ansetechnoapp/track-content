# Directeur Visuel Universel & Découpage Scène par Scène

Ce skill global est **obligatoire à l'étape `09 · visual_shot_list`** de tout projet vidéo dans Track Content Desktop, quel que soit le domaine de la chaîne : documentaire/enquête, éducation/tutoriels/code, fiction/storytelling, quiz/classements/gaming, tests/comparatifs produits, bien-être/cuisine/lifestyle, actualités/sport/finance ou Shorts/Reels 9:16.

Son objectif est simple : **éliminer l'improvisation visuelle et la monotonie**, même avec un petit agent rapide, en s'appuyant sur le Registre Vivant des 36+ formats visuels (`editing-studio visual-formats`) et sur le moteur natif **Motion Craft 30 fps** (`editing-studio motion craft-catalog` / `craft-render` / `fast-preview`).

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

### 4. Appliquer la Pyramide Économe (0 € d'abord)
1. **Priorité 1 — Réutilisation & sources réelles libres** (`intelli_search`, archives domaine public, stock libre, captures réelles via `browser capture-target`).
2. **Priorité 2 — Moteur natif Motion Craft 30 fps (8 composants + 20 logos SVG intégrés) :** `editing-studio motion craft-render <request.json>` pour `kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight` (auto-lecture `.meta.json` + curseur animé), `clean_typo_punch`, `stacked_ui_cards` (CodeHead), `split_verdict_matrix` (ByteByteGo) et `chapter_card_clean`, avec `DomPreRenderAudit` bloquant, cache SHA-256 et `sfxCues` automatiques. **Interdiction** d'improviser des scripts HTML/CDP jetables quand un composant Motion Craft couvre le besoin.
3. **Priorité 3 — 3D paramétrique ciblée** (Three.js léger uniquement si elle apporte une vraie clarté).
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

## Les 5 lois impératives de production faceless (anti-diaporama)

1. **Loi Anti-Diaporama (Motion Craft 30 fps obligatoire) :** interdiction stricte d'aplatir des graphiques, compteurs, cartes Bento ou schémas de workflow en suite de PNG fixes (`ImageClip`). Utiliser en voie n°1 les 8 composants `editing-studio motion craft-render <request.json>` (rendu MP4 30 fps natif piloté par les `DesignTokens` de la niche, 20 logos vectoriels SVG officiels intégrés, `DomPreRenderAudit` bloquant, mouvement interne continu — zéro frame gelée > 1,5 s).
2. **Loi des 3 Références 100 % Faceless :** pour toute chaîne faceless, le Lookbook préalable (3 vidéos récentes via `creators references top3 --prefer-faceless`) doit inclure des références **100 % faceless animées** (ex. ByteByteGo, Fireship, CodeHead en Tech/SaaS), jamais uniquement des créateurs face-caméra.
3. **Loi Capture UI Réelle & Ciblée (`browser capture-target`) :** ne jamais fabriquer de fausse carte de remplacement si un site bloque le mode headless (Cloudflare) ni deviner les coordonnées d'un surligneur ; utiliser `browser capture-target <out.png> --url <url> --text "<chiffre>"` via le navigateur CEF intégré pour obtenir la vraie capture `1920×1080` + son `<nom>.meta.json` (`targetRectPx` exact au pixel près), lu automatiquement par `ui_zoom_spotlight`.
4. **Loi Sous-titres 16:9 propres, Ordre Z & Couverture Continue :** en 16:9 long-form (`captionMode16x9: "srt_sidecar"`), privilégier les sous-titres natifs YouTube via `editing-studio captions generate --sidecar-only` et `editing-studio captions export-srt` (zéro bandeau noir permanent collé sur les schémas ; réserver la typo plein écran aux punchlines `clean_typo_punch`). Si des légendes brûlées sont utilisées (ex. Shorts 9:16), la piste `Légendes Auto` doit rester à l'index `0` de `comp.tracks`. Couverture visuelle continue à 100 % (0 trou >= 0,5 s).
5. **Loi Mixage SFX Audible & Mini-Export Test (`fast-preview`) :** activer `autoPlaceSfx: true` sur Motion Craft (SFX v2 tactiles normalisés) et vérifier obligatoirement le mix réel du Hook ou du bloc via `editing-studio motion fast-preview --start-sec 0 --end-sec 30` (contrôle `audioBusMetrics` : 0 alerte `SFX_TOO_QUIET`, `SFX_TOO_LOUD` ni `MIX_CLIPPING`, et relecture fluide sans flash de chargement).
