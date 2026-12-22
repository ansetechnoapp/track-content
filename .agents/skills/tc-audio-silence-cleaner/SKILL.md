---
name: tc-audio-silence-cleaner
description: "Détecte et réduit les silences excessifs et hésitations dans les pistes de voix pour dynamiser le rythme éditorial. Utiliser quand : Enregistrements vocaux bruts, interviews, narration documentaire dense, podcasts."
metadata:
source: track-content-desktop
section: audio
skill_id: audio_silence_cleaner
entry_command: "editing-studio timeline"
---

# Nettoyage des silences & Pauses de diction

## Intention

Repérer les silences à revoir et resserrer uniquement ceux qui nuisent au rythme, sans tronquer les consonnes ni altérer les pauses expressives.

## Quand l'utiliser

Enregistrements vocaux bruts, interviews, narration documentaire dense, podcasts.

## Quand ne pas l'utiliser

Ne pas utiliser pour des coupes visuelles rythmiques sur facecam (utiliser jump_cut_silence).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio timeline
track-content-desktop --compact editing-studio skills show audio audio_silence_cleaner
```

## Consigne agent

Applique le skill 'Nettoyage des silences & Pauses de diction' : utilise l'analyse de silence du Studio pour repérer les plages, examine la voix et propose les coupes avec marge de sécurité. Garde les pauses expressives et n'applique que les plages validées; respecte les réglages courants du Studio au lieu d'inventer des seuils ou fondus.

## Procédure détaillée

# Skill Audio : Nettoyage des silences & Pauses de diction

## Intention artistique & fonctionnelle
Ce skill permet d'automatiser la détection des silences, hésitations et respirations prolongées dans les pistes audio de voix afin d'optimiser le rythme global d'une vidéo courte ou d'un explicatif. Il préserve le naturel de l'élocution tout en éliminant les temps morts qui favorisent le décrochage du spectateur.

## Paramètres du Studio
Le panneau propose un seuil, une durée minimale et une marge à conserver au bord. Les valeurs initiales actuelles sont **-36 dB**, **0,60 s** et **0,12 s**; les trois sont modifiables. La détection porte sur le niveau du fichier source, pas sur la reconnaissance des hésitations verbales, et n'analyse que la première piste audio de la source.

Examiner les plages proposées, retirer de la sélection celles qui contiennent des respirations ou pauses intentionnelles, puis prévisualiser. Appliquer uniquement les plages choisies. Le Studio bloque une coupe qui perturberait un ancrage, une enveloppe ou un ducking; ne contourner pas cette protection.

## Directives pour l'agent
- Respecter les repères script : veiller à ce que les coupes ne désynchronisent pas les passages texte ou sous-titres associés.
- Ne pas couper les consonnes finales ni les résonances; écouter les raccords avant d'appliquer les coupes.

## Matérialisation Studio-First (Obligatoire pour les agents)
1. Vérifier ou créer la composition via `editing-studio timeline list <project-id>` puis `editing-studio timeline create <req.json>`.
2. Générer ou importer la voix via `editing-studio audio voice ...` (Voice Studio V1) ou `editing-studio timeline import-asset` + `editing-studio timeline insert-media` (`audio_kind: "voiceover"`).
3. Synchroniser le script via `editing-studio text-audio edit` (`set_script`) pour que l'utilisateur puisse lire, couper, masquer les pistes et commenter directement dans le Studio.
4. En cas de retour utilisateur horodaté, capitaliser la leçon via `active-planner project-skills upsert` (puis `promote` si durable).
