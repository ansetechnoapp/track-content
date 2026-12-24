<!-- source: track-content-desktop · section: visual_research · skill_id: script_to_video_pipeline -->

# Pipeline Script → Vidéo

Enchaîne les 6 portes obligatoires du passage d'un long script à une vidéo montée sans image fixe, sans papier peint répétitif et avec contrôle visuel réel des rendus.

## Intention

Structurer toute production longue en actes et beats visuels vérifiables (A-roll, B-roll, archives, motion SVG, Google Flow) puis contrôler la qualité avant et après montage.

## Quand utiliser

Dès qu'un projet possède un script long ou narré et qu'il faut planifier, sourcer, animer, assembler et contrôler visuellement la timeline complète.

## Quand ne pas utiliser

Ne pas utiliser pour une retouche ponctuelle d'un seul plan déjà monté (utiliser broll_insert ou punch_in_zoom).

## Commande CLI

```text
track-content-desktop --compact editing-studio script-visuals check
track-content-desktop --compact editing-studio skills show visual_research script_to_video_pipeline
```

## Consigne agent

Applique le skill 'Pipeline Script → Vidéo' : lis memory/agents/13-pipeline-script-vers-video.md et .agents/skills/tc-domain-pipeline-and-audit/references/script_to_video_pipeline.md. 1) Vérifie le voice_reference et découpe chaque acte en beats visuels de 2 à 6 s (set_passage_visual_spec / split_passage_into_beats). 2) Route chaque beat vers le bon médium avec tools/script-visuals-orchestrator.mjs plan-route. 3) Acquiers de vrais médias diversifiés (4 à 8 actifs distincts/min, max 2 réutilisations) ou pilote Google Flow CEF + flow-collect. 4) Règle Zéro image fixe : chaque ImageClip DOIT être animé (keyframes, Ken Burns <= 6s ou calque GraphicClip/TextClip motion superposé). 5) Passe editing-studio script-visuals check puis génère un preview 240p via editing-studio timeline preview et inspecte les images extraites.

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

## Procédure opérationnelle complète

Appliquer [13-pipeline-script-vers-video.md](../../../../memory/agents/13-pipeline-script-vers-video.md) dès qu’un script (court ou long) doit devenir une vidéo dans Track Content.

### Séquence exécutoire rapide

1. **Voix off validée (*radio cut*)** : ne jamais chercher de visuels avant que la narration et son SRT existent dans la composition.
2. **Découpage visuel (`split_passage_into_beats` + `set_passage_visual_spec`)** : transformer les longues répliques en beats de 3 à 6 s avec `act_id`, `visual_role`, `target_medium`, `recommended_skill` et `visual_brief`.
3. **Routage skills (`tools/script-visuals-orchestrator.mjs plan-route`)** : dispatcher chaque beat vers `search_wikimedia_archives`, `search_stock_video_public`, `search_internet_archive`, `search_open_museums_science`, `search_svg_vectors_icons` + `editing-studio motion`, ou `google-flow-images` (`flow-batch-plan --from-routing` + `flow-collect`).
4. **Ingestion & déduplication (`ingest-acquired`)** : vérifier SHA-256, `image-phash`, licences et provenance locale avant `editing-studio script-visuals import` (en ciblant une **autre chronologie** via `--composition-id` ou `--new-chronology` pour toute nouvelle recherche).
5. **Contrôle bloquant (`editing-studio script-visuals check`)** :
   - Zéro image fixe : toute image placée doit être animée (keyframes, transition, ou couche `GraphicClip`/`TextClip` animée) et ne pas rester exposée > 6 s sans transformation.
   - Anti-boucle : max 2 réutilisations sur toute la vidéo, 0 répétition consécutive ou dans le même acte.
   - Diversité plancher : ≥ 4 actifs distincts/minute.
   - Zéro livraison fantôme (`idea`/`reference` ou `0 placements`).
6. **Transfert & animation (`transfer-all --confirm` + `timeline edit`)** : poser les clips, ajouter keyframes / motion / texte, vérifier `text-audio check`.
7. **Pilote Acte 1 (`editing-studio timeline preview`)** : rendre l’Acte 1 en 240p/360p (plage ≤ 3 min), inspecter visuellement avant de produire les actes suivants.
