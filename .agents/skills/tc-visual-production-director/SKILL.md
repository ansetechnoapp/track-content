---
name: tc-visual-production-director
description: "Découpe le script en shot-list.v1.json varié et humain, puis produit des LiveScenes 30 fps (8 composants + custom_html GSAP 3.14.2 annoté data-tc-id) éditables façon Canva × Figma dans l'atelier Scène. Utiliser quand : À l'étape 09 (visual_shot_list) et avant tout assemblage vidéo."
metadata:
source: track-content-desktop
section: visual_research
skill_id: visual_production_director
entry_command: "editing-studio visual-formats list"
---

# Directeur Visuel Universel & LiveScene v1

## Intention

Réconcilier la puissance créative HTML/CSS/SVG/GSAP des agents avec une manipulation humaine temps réel 60 fps (8 poignées, arbre de calques, sous-timeline voix off, auto-bake à l'export).

## Quand l'utiliser

À l'étape 09 (visual_shot_list) et avant tout assemblage vidéo.

## Quand ne pas l'utiliser

Pour retoucher un élément isolé sur le lecteur (cliquer directement sur le canevas ou double-cliquer le clip pour ouvrir l'atelier Scène).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio visual-formats list
track-content-desktop --compact editing-studio skills show visual_research visual_production_director
```

## Consigne agent

Agis comme Directeur Visuel Universel pour le projet {{project_id}} (domaine : {{domain_archetype}}, ratio : {{aspect_ratio}}, déclinaison : {{style_variation_id}}). Lis niche-forge style get (DesignTokens) et editing-studio motion craft-catalog (8 composants + custom_html GSAP 3.14.2). Produis docs/shot-list.v1.json et rends des LiveScenes via editing-studio motion craft-render. Sur tout custom_html, annote obligatoirement chaque bloc visuel avec data-tc-id, data-tc-label, data-tc-kind, data-tc-start et data-tc-duration pour garantir la manipulation directe Figma/Canva et la sous-timeline voix. Injecte la présence humaine (backdrop B-roll libre vérifié, feutre hand_drawn + handNote, médaillon speakerOverlay), capture les UI réelles via browser capture-target (--exact/--index), exporte les sous-titres 16:9 en .srt sidecar et valide obligatoirement via editing-studio motion fast-preview.

## Procédure détaillée

# Directeur Visuel Universel & LiveScene v1 (HyperFrames Agent × Canva/Figma Humain)

Ce skill global est **obligatoire à l'étape `09 · visual_shot_list`** de tout projet vidéo dans Track Content Desktop, quel que soit le domaine de la chaîne.

Son objectif : offrir aux agents **la puissance créative totale du moteur LiveScene 30 fps (8 composants structurés + `custom_html` HTML/CSS/SVG + GSAP 3.14.2 façon HyperFrames)** tout en garantissant à l'utilisateur humain **une expérience Canva × Figma × DaVinci Resolve** (1 seule vérité vivante à 60 fps sans bouton manuel de synchro, double-clic pour ouvrir l'atelier `◈ Scène` avec arbre de calques et sous-timeline calée sur la voix off).

## Procédure exécutable en 6 étapes

### 1. Lire l'identité, les DesignTokens et le catalogue LiveScene
```text
track-content-desktop --compact niche-forge style get
track-content-desktop --compact editing-studio visual-formats list --domain <domainArchetype>
track-content-desktop --compact editing-studio motion craft-catalog
```

### 2. Découper la narration en scènes courtes (2 à 8 s ; 1,5 à 3 s en 9:16)
Classer chaque scène dans l'une des **12 intentions fonctionnelles universelles (`sceneIntent`)** et respecter l'anti-monotonie via `editing-studio visual-formats recommend --recent <n-1,n-2>`.

### 3. Produire des scènes LiveScene éditables façon Canva/Figma (Pyramide Économe 0 €)
1. **Priorité 1 — Sources réelles & captures ciblées :** `intelli_search`, Pexels/Pixabay, archives libres, `browser capture-target --text "..." [--exact] [--index <n>]`.
2. **Priorité 2 — LiveScene v1 (8 composants + `custom_html` libre) :**
   - Utiliser les 8 composants structurés (`kinetic_stat_hero`, `proportional_bar_duel`, `workflow_pipeline_flow`, `ui_zoom_spotlight`, `clean_typo_punch`, `stacked_ui_cards`, `split_verdict_matrix`, `chapter_card_clean`) pour les patterns récurrents.
   - Pour une mise en scène sur-mesure (schéma animé complexe, infographie éditoriale, data-viz custom), utiliser **`component: "custom_html"`** avec `params: { html, css, script, useGsap: true }` (**GSAP 3.14.2 local embarqué**, `window.__timelines`).
   - **Contrat DOM obligatoire sur tout `custom_html` :** annoter chaque bloc visuel avec **`data-tc-id`**, **`data-tc-label`**, **`data-tc-kind`** (`text|card|badge|image|shape`), **`data-tc-start`** et **`data-tc-duration`** afin que l'utilisateur puisse immédiatement le manipuler avec les 8 poignées Figma, le renommer au double-clic et ajuster sa barre dans la sous-timeline voix (`◈ Scène`).
   - **Jamais écraser les retouches humaines :** les modifications faites à la souris vivent dans `sceneOverrides` (SQLite + `.recipe.json`) et sont auto-cuites silencieusement lors de `fast-preview` et de l'export final.
3. **Priorité 3 — Présence humaine obligatoire :** B-roll humain libre (`params.backdrop`), surlignage feutre main levée (`hand_drawn` + `handNote`), médaillon Duo/Présentateur (`params.speakerOverlay`).
4. **Priorité 4 — IA générative (Google Flow)** réservée aux plans héros impossibles à filmer (`<= 25 %`).

### 4. Produire `docs/shot-list.v1.json` & contrôler via `fast-preview`
Vérifier systématiquement `retention_audit`, `copyright_audit` et `editing-studio motion fast-preview --start-sec 0 --end-sec 30` (auto-bake transparent des LiveScenes + mesure LUFS/SFX/crêtes, 0 alerte audio).
