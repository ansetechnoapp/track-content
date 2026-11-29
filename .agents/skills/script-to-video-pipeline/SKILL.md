---
name: script-to-video-pipeline
description: Pipeline complet pour transformer un script vidéo long en montage maîtrisé dans Track Content : radio cut, découpage en beats de 3-6 s, routage multi-matières, zéro image fixe, porte script-visuals check, pilote Acte 1 en timeline preview.
---

# Pipeline Script → Vidéo Maîtrisée

Appliquer [13-pipeline-script-vers-video.md](../../../memory/agents/13-pipeline-script-vers-video.md) dès qu’un script (court ou long) doit devenir une vidéo dans Track Content.

## Séquence exécutoire rapide

1. **Voix off validée (*radio cut*)** : ne jamais chercher de visuels avant que la narration et son SRT existent dans la composition.
2. **Découpage visuel (`split_passage_into_beats` + `set_passage_visual_spec`)** : transformer les longues répliques en beats de 3 à 6 s avec `act_id`, `visual_role`, `target_medium`, `recommended_skill` et `visual_brief`.
3. **Routage skills (`tools/script-visuals-orchestrator.mjs plan-route`)** : dispatcher chaque beat vers `search-wikimedia-archives`, `search-stock-video-public`, `search-internet-archive`, `search-open-museums-science`, `search-svg-vectors-icons` + `editing-studio motion`, ou `google-flow-images` (`flow-batch-plan --from-routing` + `flow-collect`).
4. **Ingestion & déduplication (`ingest-acquired`)** : vérifier SHA-256, `image-phash`, licences et provenance locale avant `editing-studio script-visuals import` (en ciblant une **autre chronologie** via `--composition-id` ou `--new-chronology` pour toute nouvelle recherche).
5. **Contrôle bloquant (`editing-studio script-visuals check`)** :
   - Zéro image fixe : toute image placée doit être animée (keyframes, transition, ou couche `GraphicClip`/`TextClip` animée) et ne pas rester exposée > 6 s sans transformation.
   - Anti-boucle : max 2 réutilisations sur toute la vidéo, 0 répétition consécutive ou dans le même acte.
   - Diversité plancher : ≥ 4 actifs distincts/minute.
   - Zéro livraison fantôme (`idea`/`reference` ou `0 placements`).
6. **Transfert & animation (`transfer-all --confirm` + `timeline edit`)** : poser les clips, ajouter keyframes / motion / texte, vérifier `text-audio check`.
7. **Pilote Acte 1 (`editing-studio timeline preview`)** : rendre l’Acte 1 en 240p/360p (plage ≤ 3 min), inspecter visuellement avant de produire les actes suivants.
