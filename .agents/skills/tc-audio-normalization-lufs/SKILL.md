---
name: tc-audio-normalization-lufs
description: "Mesure et ajuste le niveau sonore du mix complet selon la destination de diffusion et sa cible explicitement choisie. Utiliser quand : Étape finale de mixage avant export vidéo, alignement de plusieurs épisodes ou scènes montées séparément."
metadata:
source: track-content-desktop
section: audio
skill_id: audio_normalization_lufs
entry_command: "editing-studio timeline"
---

# Normalisation sonore LUFS (EBU R128)

## Intention

Éviter toute saturation numérique ou rejet par les algorithmes de compression de volume des plateformes d'hébergement vidéo.

## Quand l'utiliser

Étape finale de mixage avant export vidéo, alignement de plusieurs épisodes ou scènes montées séparément.

## Quand ne pas l'utiliser

Ne pas utiliser pour baisser dynamiquement la musique sous la voix (utiliser audio_ducking_auto).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show audio audio_normalization_lufs
```

## Consigne agent

Applique le skill 'Normalisation sonore LUFS (EBU R128)' : mesure le mix complet et relève la cible de livraison si elle est fournie. Ajuste uniquement avec les contrôles disponibles, puis vérifie loudness intégré et true peak. Si aucune cible n'est connue, rapporte les mesures sans imposer de niveau ni ajouter de compresseur ou limiteur absent du Studio.

## Procédure détaillée

# Skill Audio : Normalisation sonore LUFS (EBU R128 / ITU-R BS.1770)

## Intention artistique & fonctionnelle
Ce skill garantit que l'intégralité du mixage audio respecte les normes professionnelles de volume sonore (Loudness) pour la diffusion numérique. Il évite que le spectateur doive monter ou baisser le volume entre les différentes parties de la vidéo ou lors de la transition avec d'autres contenus sur YouTube, TikTok ou les lecteurs de podcast.

## Procédure
1. Mesurer le mix final et lire les résultats de loudness intégré et True Peak du rapport de rendu.
2. Utiliser la cible fournie par l'utilisateur ou la destination de livraison confirmée. Si aucune cible n'est connue, rapporter la mesure et demander la cible avant d'appliquer une normalisation.
3. Modifier uniquement les paramètres disponibles et demandés; ne pas promettre un compresseur, un limiteur ou un autre effet qui n'existe pas dans le Studio.

## Chaîne de traitement recommandée

## Matérialisation Studio-First (Obligatoire pour les agents)
1. Vérifier ou créer la composition via `editing-studio timeline list <project-id>` puis `editing-studio timeline create <req.json>`.
2. Générer ou importer la voix via `editing-studio audio voice ...` (Voice Studio V1) ou `editing-studio timeline import-asset` + `editing-studio timeline insert-media` (`audio_kind: "voiceover"`).
3. Synchroniser le script via `editing-studio text-audio edit` (`set_script`) pour que l'utilisateur puisse lire, couper, masquer les pistes et commenter directement dans le Studio.
4. En cas de retour utilisateur horodaté, capitaliser la leçon via `active-planner project-skills upsert` (puis `promote` si durable).
