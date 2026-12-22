---
name: tc-visual-production-director
description: "Transforme un script ou audio minuté en shot-list.v1.json varié et économe (0 € d'abord), quel que soit le domaine de la chaîne. Utiliser quand : À l'étape 09 (visual_shot_list) de TOUT projet vidéo (documentaire, tutoriel/code, fiction, quiz/gaming, test produit, cuisine/fitness, actu/sport ou Short 9:16), avant to..."
metadata:
source: track-content-desktop
section: visual_research
skill_id: visual_production_director
entry_command: "editing-studio visual-formats list"
---

# Directeur Visuel Universel & Découpage Scène par Scène

## Intention

Choisir le meilleur format visuel du Registre Vivant (36+ formats) pour chaque scène selon son intention fonctionnelle, son domaine et l'anti-monotonie.

## Quand l'utiliser

À l'étape 09 (visual_shot_list) de TOUT projet vidéo (documentaire, tutoriel/code, fiction, quiz/gaming, test produit, cuisine/fitness, actu/sport ou Short 9:16), avant tout sourcing ou montage.

## Quand ne pas l'utiliser

Ne pas utiliser pour retoucher un seul clip isolé déjà monté (utiliser frame_design_parallax_studio ou stage_director_25d_worlds).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio visual-formats list
track-content-desktop --compact editing-studio skills show visual_research visual_production_director
```

## Consigne agent

Agis comme Directeur Visuel Universel pour le projet {{project_id}} (domaine : {{domain_archetype}}, ratio : {{aspect_ratio}}, déclinaison : {{style_variation_id}}). Découpe la narration en scènes courtes (2 à 8 s, 1,5 à 3 s en 9:16), classe chaque scène dans l'une des 12 sceneIntent, interroge editing-studio visual-formats recommend --intent <intent> --domain <domain> --recent <n-1,n-2> en privilégiant les méthodes 0 €, et écris docs/shot-list.v1.json conforme à visual-shot-list.v1.schema.json.

## Procédure détaillée

# Directeur Visuel Universel & Découpage Scène par Scène

Ce skill global est **obligatoire à l'étape `09 · visual_shot_list`** de tout projet vidéo dans Track Content Desktop, quel que soit le domaine de la chaîne : documentaire/enquête, éducation/tutoriels/code, fiction/storytelling, quiz/classements/gaming, tests/comparatifs produits, bien-être/cuisine/lifestyle, actualités/sport/finance ou Shorts/Reels 9:16.

Son objectif est simple : **éliminer l'improvisation visuelle et la monotonie**, même avec un petit agent rapide, en s'appuyant sur le Registre Vivant des 36+ formats visuels (`editing-studio visual-formats`).

## Procédure exécutable en 6 étapes

### 1. Lire l'identité et la déclinaison active
Avant de découper quoi que ce soit, récupérer :
- `domainArchetype` (l'un des 9 archétypes universels de domaine)
- `aspectRatio` (`16:9`, `9:16`, `1:1` ou `4:5`)
- `styleVariationId` active (sélectionnée automatiquement sans répétition par `channel-plan launch`)

Commandes utiles :
```text
track-content-desktop --compact niche-forge style get
track-content-desktop --compact editing-studio visual-formats list --domain <domainArchetype>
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
1. **Priorité 1 — Réutilisation & sources réelles libres** (`intelli_search`, archives domaine public, stock libre, captures réelles).
2. **Priorité 2 — Templates & Motion natifs 0 €** (SVG, HyperFrames, Frame Studio parallaxe 2.5D, Stage 2.5D, Quiz natif).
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
