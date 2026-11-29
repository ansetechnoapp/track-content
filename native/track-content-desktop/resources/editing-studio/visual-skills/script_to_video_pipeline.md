# Pipeline Script → Vidéo (`script_to_video_pipeline`)

Guide canonique de référence : `memory/agents/13-pipeline-script-vers-video.md`.

## Les 6 portes obligatoires

1. **Voix off & carte temporelle** : verrouiller `voice_reference` et la synchronisation `text-audio check`.
2. **Découpage en Actes & Beats (2–6 s)** : remplir `act_id`, `act_label`, `visual_role`, `target_medium`, `recommended_skill`, `visual_brief` via `script-visuals edit` (`split_passage_into_beats`, `set_passage_visual_spec`).
3. **Routage multi-sources** : exécuter `node tools/script-visuals-orchestrator.mjs plan-route` pour répartir stock vidéo, Wikimedia/archives, SVG/motion et Google Flow CEF.
4. **Acquisition & Google Flow CEF** : geler des fichiers réels dans `medias/<folderId>/` (aucun `idea`/`reference` final), utiliser `flow-collect` pour les générations Flow, dédupliquer avec `image-phash` (`--max-perceptual-distance`) et ingérer via `ingest-acquired`.
5. **Animation obligatoire — Zéro image fixe** : après transfert (`transfer-all --confirm`), animer **chaque** `ImageClip` (keyframes sur position/échelle/rotation/opacité, `slow_zoom` ≤ 6 s ou calque `GraphicClip`/`TextClip` `code_motion`/`vector_rig` superposé). Aucune image figée > 6 s.
6. **Contrôle qualité & rendu progressif** : valider `editing-studio script-visuals check <project-id>` (0 erreur bloquante), rendre d'abord un preview borné (`144p` ou `240p` via `editing-studio timeline preview`), extraire des images clés et les inspecter visuellement avant le rendu final 1080p.
