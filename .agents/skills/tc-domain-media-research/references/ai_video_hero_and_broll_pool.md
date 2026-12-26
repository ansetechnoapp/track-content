<!-- source: track-content-desktop · section: visual_research · skill_id: ai_video_hero_and_broll_pool -->

# Pool Vidéo IA 0 € Monétisable (A-roll & B-roll)

Planifier et acquérir 4 à 8 clips vidéo IA 100 % monétisables (<= 20 % durée) via Google Flow, LoreMotion LTX-2.5, HF ZeroGPU, Firefly ou secours validés.

## Intention

Sécuriser des plans cinéma A-roll/B-roll impossibles à filmer sans dépasser le cap YPP anti-contenu inauthentique et en coupant toujours l'audio IA.

## Quand utiliser

À l'étape 09 (visual_shot_list) et 10 (broll_and_archive_sourcing) uniquement pour les 2-3 A-roll héros et 2-5 B-roll clés impossibles à sourcer en archives réelles ou LiveScene.

## Quand ne pas utiliser

Jamais pour des vidéos 100 % IA, jamais pour fabriquer de fausses archives historiques ou fausses captures d'interface BenchLab, et jamais avec un fournisseur liste noire (Movoa, Flyne, Dreamina, PixVerse, Qwen, Raphael, Viggle, Bing, Meta Vibes, Pavo).

## Commande CLI

```text
track-content-desktop --compact editing-studio ai-video pool-status
track-content-desktop --compact editing-studio skills show visual_research ai_video_hero_and_broll_pool
```

## Consigne agent

Vérifie d'abord `editing-studio ai-video pool-status` (heure WAT et quotas). Qualifie au plus 2-3 A-roll et 2-5 B-roll (<= 20 % durée) en First-Frame I2V depuis Frame & Design, scelle chaque SHA-256 en provenance commerciale, et coupe systématiquement la piste son IA à la pose.

## Procédure détaillée

# Pool Vidéo IA 0 € Monétisable (A-roll & B-roll)

Ce skill encadre l'utilisation chirurgicale de clips vidéo générés par IA dans **Track Content Desktop** afin de rester **100 % conforme YouTube Partner Program (AdSense)** tout en opérant à **0 € · Sans carte · Zéro IA locale** depuis Cotonou (`WAT = UTC+1`).

## 1. Budget strict par épisode (Monétisation YPP)
- **80–85 % minimum** de l'épisode reste natif (`LiveScene / Motion Craft`, `Plateau 2.5D`, `Frame & Design Parallaxe`, archives réelles Wikimedia/NASA/Internet Archive).
- **Plafond vidéo IA :** **4 à 8 clips max** (`2–3 A-roll héros` + `2–5 B-roll`), **<= 20 %** de la durée visuelle totale (blocage dur à `> 25 %`). `0 clip IA` reste toujours 100 % valide.
- **Interdits absolus :** jamais de fausse archive historique photoréaliste ; jamais de fausse UI logicielle en comparatif *BenchLab*.

## 2. Ordre de priorité du Pool Monétisable 0 €
1. **P1 — Google Flow CEF (`google_flow`) :** 5 clips/j `Veo 3.1 Lite` 720p 8 s 16:9 (`Number of outputs = 1`, `Visible watermarking` désactivé au Bénin). **Éviter 15h00–18h00 WAT** (`14h–17h UTC`).
2. **P2 — LoreMotion CEF Guidé (`loremotion`) :** **LTX-2.5 uniquement** (720p, First-Frame I2V, 0 filigrane, commercial §4.3, purge 48 h). **Interdit :** modèle `minimax-h3` (exclu US/UE) et jamais de bot CDP sur les pré-rolls pub.
3. **P3 — Hugging Face Spaces ZeroGPU (`hf_zerogpu`) :** Wan 2.2 TI2V-5B (Apache-2.0) / Kandinsky 6.0 Pro Distill (MIT) via CEF Guidé (2–3 runs/j). Ne jamais réutiliser `hf-token:default` du Coffre.
4. **P4 — Adobe Firefly Free (`adobe_firefly`) :** 1 clip/j sur le modèle Firefly propriétaire pour un plan héros sensible.
5. **Secours ciblés :** `vheer` (First+End Frame 16:9, purge 6 h), `taaft` (100/j reset `01h00 WAT`, 480p -> fonds floutés/incrustés ou upscale via `upsampler`), `zsky` (rognage obligatoire 1 200 ms en fin de clip pour supprimer le carton `zsky.ai`).
6. **Liste noire monétisation (refusée en `adsense_*`) :** `movoa`, `flyne`, `dreamina`, `pixverse`, `qwen_chat`, `raphael`, `viggle`, `bing_video`, `meta_vibes`, `gizai`, `pavo_app`.

## 3. Procédure exécutable (Étapes 09 -> 10 -> 12 -> 15)
1. **Étape 09 (`visual_shot_list`) :** qualifier chaque beat IA via `editing-studio ai-video set-beat-spec <project-id> <passage-id> <spec.json>` (1 seul mouvement caméra explicite).
2. **Previs 0 crédit :** préparer l'image clé 16:9 dans *Frame & Design* avant tout tir I2V.
3. **Étape 10 (`broll_and_archive_sourcing`) :** consulter `editing-studio ai-video pool-status`, acquérir les clips, ranger dans `medias/<folderId>/02_generations/ai_videos/` et sceller `media_provenance_by_sha256`.
4. **Étape 12 (`timeline_rough_cut`) :** tout clip vidéo IA posé sur la timeline doit avoir sa piste audio coupée (`source_audio_muted_clip_ids`) au profit du mixage maison (`Gemini 3.8 TTS + SFX CC0 -14 LUFS`).
5. **Étape 15/19 :** `copyright_audit` vérifie 0 bloqueur commercial, 0 audio IA actif, <= 20–25 % durée et active `synthetic_disclosure_recommended`.
