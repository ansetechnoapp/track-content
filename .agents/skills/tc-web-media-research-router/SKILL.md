---
name: tc-web-media-research-router
description: "Décompose le script ou le passage en beats concrets, sélectionne le bon canal de recherche (stock, archives, musées, SVG, YouTube, presse) et gèle des fichiers locaux réels avec SHA-256 et placements. Utiliser quand : Pour orchestrer l'illustration complète d'un script ou d'un chapitre en combinant plusieurs sources..."
metadata:
source: track-content-desktop
section: visual_research
skill_id: web_media_research_router
entry_command: "editing-studio script-visuals check"
---

# Routeur Recherche Multi-Sources

## Intention

Remplacer le B-roll générique par une illustration sémantique vérifiée, diversifiée (4 à 8 actifs/min) et directement intégrée à la timeline.

## Quand l'utiliser

Pour orchestrer l'illustration complète d'un script ou d'un chapitre en combinant plusieurs sources gratuites sans navigateur externe.

## Quand ne pas l'utiliser

Ne pas utiliser si la source exacte est déjà connue (appeler directement le skill de recherche ciblé).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research web_media_research_router
```

## Consigne agent

Applique le skill 'Routeur Recherche Multi-Sources' : lis d'abord .agents/skills/web-media-research-router/SKILL.md et memory/agents/10-recherche-medias-broll.md. Décompose le passage ou les passages non illustrés en beats concrets (action + sujet + cadrage + ambiance + orientation), choisis la source la mieux adaptée sans utiliser de navigateur externe, télécharge de vrais fichiers locaux dans medias/<folderId>/01_sources/ via pnpm run video:media-research --acquire (zéro fiche idea/reference vide), déduplique avec image-phash et crée les placements exacts dans Visuels et Montage vidéo.

## Procédure détaillée

# Routeur de Recherche Média & Visuels (`web_media_research_router`)

## Objectif & périmètre

Ce skill orchestre la recherche visuelle d'un script ou d'un passage vidéo. Il découpe la narration en beats visuels de 3 à 6 secondes, sélectionne la famille de sources la plus pertinente (Stock vidéo, Wikimedia Commons, Internet Archive, Musées/NASA, icônes SVG Iconify, ou YouTube/Presse) et applique les règles anti-répétition avant d'importer les fichiers réels dans le hub média du projet.

## Commandes CLI exactes

```text
track-content-desktop --compact editing-studio script-visuals check --project <id>
track-content-desktop --compact editing-studio script-visuals import --project <id> --file <manifest_json>
track-content-desktop --compact editing-studio script-visuals transfer --project <id> --composition <id>
```

## Procédure étape par étape

1. **Découper le script en beats** : identifier chaque unité narrative de 3 à 6 secondes et définir le besoin visuel exact (preuve documentaire, B-roll d'ambiance, schéma vectoriel, archive historique).
2. **Router vers la bonne source** :
   - Ambiance/action moderne → `search_stock_video_public` (Pexels, Pixabay, Mixkit, Coverr).
   - Faits, cartes, portraits, schémas → `search_wikimedia_archives`.
   - Films historiques ou domaine public → `search_internet_archive`.
   - Espace, sciences, œuvres d'art CC0 → `search_open_museums_science`.
   - Pictogrammes et logos vectoriels → `search_svg_vectors_icons`.
   - Citations presse ou extraits YouTube → `search_web_factcheck_press` / `search_youtube_transcripts_clips`.
3. **Geler et importer** : stocker les fichiers réels localement avec SHA-256 et licence vérifiée, puis lancer `editing-studio script-visuals check` avant `script-visuals transfer`.

## Pièges à éviter & critères de vérification

- **Zéro image fixe prolongée** : varier les plans et sources d'un beat à l'autre.
- **Critère de validation** : `script-visuals check` passe sans média manquant ni licence ambiguë.
