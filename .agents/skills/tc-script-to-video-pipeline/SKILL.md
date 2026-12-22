---
name: tc-script-to-video-pipeline
description: "Enchaîne les 6 portes obligatoires du passage d'un long script à une vidéo montée sans image fixe, sans papier peint répétitif et avec contrôle visuel réel des rendus. Utiliser quand : Dès qu'un projet possède un script long ou narré et qu'il faut planifier, sourcer, animer, assembler et contrôler visuellement la ti..."
metadata:
source: track-content-desktop
section: visual_research
skill_id: script_to_video_pipeline
entry_command: "editing-studio script-visuals check"
---

# Pipeline Script → Vidéo

## Intention

Structurer toute production longue en actes et beats visuels vérifiables (A-roll, B-roll, archives, motion SVG, Google Flow) puis contrôler la qualité avant et après montage.

## Quand l'utiliser

Dès qu'un projet possède un script long ou narré et qu'il faut planifier, sourcer, animer, assembler et contrôler visuellement la timeline complète.

## Quand ne pas l'utiliser

Ne pas utiliser pour une retouche ponctuelle d'un seul plan déjà monté (utiliser broll_insert ou punch_in_zoom).

## Commande CLI d'entrée

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research script_to_video_pipeline
```

## Consigne agent

Applique le skill 'Pipeline Script → Vidéo' : lis memory/agents/13-pipeline-script-vers-video.md et .agents/skills/script-to-video-pipeline/SKILL.md. 1) Vérifie le voice_reference et découpe chaque acte en beats visuels de 2 à 6 s (set_passage_visual_spec / split_passage_into_beats). 2) Route chaque beat vers le bon médium avec tools/script-visuals-orchestrator.mjs plan-route. 3) Acquiers de vrais médias diversifiés (4 à 8 actifs distincts/min, max 2 réutilisations) ou pilote Google Flow CEF + flow-collect. 4) Règle Zéro image fixe : chaque ImageClip DOIT être animé (keyframes, Ken Burns <= 6s ou calque GraphicClip/TextClip motion superposé). 5) Passe editing-studio script-visuals check puis génère un preview 240p via editing-studio timeline preview et inspecte les images extraites.

## Procédure détaillée

# Pipeline Script → Vidéo (`script_to_video_pipeline`)

Guide canonique de référence : `memory/agents/13-pipeline-script-vers-video.md`.

## Les 6 portes obligatoires

1. **Voix off & carte temporelle** : verrouiller `voice_reference` et la synchronisation `text-audio check`.
2. **Découpage en Actes & Beats (2–6 s)** : remplir `act_id`, `act_label`, `visual_role`, `target_medium`, `recommended_skill`, `visual_brief` via `script-visuals edit` (`split_passage_into_beats`, `set_passage_visual_spec`).
3. **Routage multi-sources** : exécuter `node tools/script-visuals-orchestrator.mjs plan-route` pour répartir stock vidéo, Wikimedia/archives, SVG/motion et Google Flow CEF.
4. **Acquisition & Google Flow CEF** : geler des fichiers réels dans `medias/<folderId>/` (aucun `idea`/`reference` final), utiliser `flow-collect` pour les générations Flow, dédupliquer avec `image-phash` (`--max-perceptual-distance`) et ingérer via `ingest-acquired`.
5. **Animation obligatoire — Zéro image fixe** : après transfert (`transfer-all --confirm`), animer **chaque** `ImageClip` (keyframes sur position/échelle/rotation/opacité, `slow_zoom` ≤ 6 s ou calque `GraphicClip`/`TextClip` `code_motion`/`vector_rig` superposé). Aucune image figée > 6 s.
6. **Contrôle qualité & rendu progressif** : valider `editing-studio script-visuals check <project-id>` (0 erreur bloquante), rendre d'abord un preview borné (`144p` ou `240p` via `editing-studio timeline preview`), extraire des images clés et les inspecter visuellement avant le rendu final 1080p.
