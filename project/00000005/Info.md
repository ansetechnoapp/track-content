# Informations du projet — dossier `00000005`

## Identité et liaison

- Identifiant local du dossier : `00000005`
- Titre exact du projet : `0925`
- Identifiant Studio (`projectId`) : `projet-2152ed50-75a9-479e-91f4-1517190770c9`
- Identifiant CapCut (`draftId`) : `AC58AB6D-0E56-48b5-AF45-E4E7A58BF8CD`
- Titre CapCut vérifié : `0925`
- État de la liaison : Studio ↔ CapCut vérifiée; brouillon CapCut exact préexistant réutilisé
- Date de liaison connue : 2026-09-26T00:14:46.078Z
- Dernier contrôle : 2026-09-26

## Production

- Catégorie : À classer
- Sujet : Stratégie pour obtenir les 1000 premiers utilisateurs de l'application Reneau
- Type de contenu : Vidéo explainer avec illustrations et animations synchronisées au discours
- Niche : À préciser
- Ligne éditoriale : À préciser
- Format : Horizontal 16:9, 1920x1080, 30 fps (observé dans le brouillon CapCut 0925)
- Durée cible : À définir
- Outil de génération image/vidéo : Remotion pour les animations, CapCut pour le montage final
- Éditeur final : CapCut
- Destination / canal : À préciser

## État technique observé

- Brouillon CapCut lié `0925` : avant traitement, 2 pistes (1 vidéo de 2 min 13,7 s + 1 piste texte de 84 légendes automatiques Pro portant `recognize_task_id`).
- Légendes Pro converties le 2026-09-26 via le service de conversion protégée (opération `caption-conversion-0925-20260926-auto`) : le brouillon compte désormais 3 pistes — vidéo d'origine intacte, 84 légendes Pro d'origine masquées (conservées), et la piste `Track Content · Textes standards · c6dd97c5c20a` de 84 textes standards sans marqueurs Pro.
- Narration extraite dans [production/narration-timeline.json](./production/narration-timeline.json) : 84 segments horodatés, explainer « build in public » (jour 20/90 du challenge 5 K MRR, application Reneau).
- Réalisation visuelle : 4 scènes d'illustration animée Remotion en ProRes 4444 alpha (`yuva444p12le`), incrustées par-dessus la vidéo (vidéo source jamais masquée), selon [production/overlay-manifest.json](./production/overlay-manifest.json).
- Scènes rendues et vérifiées ffprobe dans [production/overlay-media/](./production/overlay-media/) : scène 1 « 0 → 1000 UTILISATEURS » (0,4–7,7 s), scène 2 « JOUR 20/90 » (7,9–16,0 s), scène 3 « escalier 5/100/1000+ » (17,8–33,1 s), scène 4 « Apple en attente » (94,8–104,4 s). Positions latérales basses, visage toujours dégagé.
- Insertion CapCut réalisée le 2026-09-26 via l'outil protégé `capcut:overlay-insert` : le brouillon `0925` compte 4 pistes — vidéo d'origine (intacte), 84 légendes Pro masquées, 84 textes standards, et la nouvelle piste `Track Content · 0925 · Illustrations dynamiques` (4 segments aux positions absolues, médias MOV copiés dans le dossier interne du brouillon). 4 miroirs synchronisés, pistes existantes vérifiées inchangées, `existingTracksUntouched: true`.
- Aperçu composé lisible : [public/demos/00000005-overlay-preview.mp4](../../public/demos/00000005-overlay-preview.mp4) (2 min 14, 0 erreur de décodage, incrustations aux bons moments).
- Canevas du brouillon : 1920 × 1080, 30 i/s, ratio original 16:9; l'insertion a ajouté une nouvelle piste vidéo dédiée sans modifier les pistes existantes.

## Direction et précisions

- Style : Dynamique et captivant, illustrations animées qui appuient les propos en direct
- Public : À préciser
- Promesse : Stratégie pour obtenir les 1000 premiers utilisateurs de l'application Reneau
- Prompt pack : [Prompts.md](./Prompts.md)
- Progression : [plan.md](./plan.md)
- Avis de l’utilisateur : [users.md](./users.md)
