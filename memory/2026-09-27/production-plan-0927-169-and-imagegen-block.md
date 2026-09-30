# Préproduction 16:9 du projet `0927` (`00000006`) et blocage de la génération d'images

Date : 2026-09-27. Dossier concerné : `project/00000006`, brouillon CapCut `4BAA8E76-A93B-438a-9657-D2B1F4A18A4A`, projet Studio `projet-7ff0f8c8-f63b-4366-8a99-ba12c401958d`.

## Faits observés

- Canevas **réel** du brouillon, relu directement dans `draft_content.json` : un seul objet `canvas_config`, `"ratio":"original"`, `"width":1920`, `"height":1080`, 30 i/s. Aucune clé `last_align_canvas`, aucune clé `is_vertical` dans le projet (contrairement aux brouillons `00000003` et consorts où déclaré et réel divergeaient). Le 16:9 n'a donc pas à être converti : c'est un fait, pas une décision à préparer.
- `draft_agency_config.json` porte `video_resolution: 720` : le préréglage d'export du brouillon est en 720p alors que les médias visés sont en 1080p.
- Le brouillon ne contient **aucun média** : 0 segment vidéo, 0 segment audio, 609 segments de textes (piste source + piste `Track Content · Textes standards · 19a3d8f5f3be`) couvrant 0,533 s → 1 155,933 s.
- Garde de format de la chaîne de concaténation : `tools/capcut-production-export.mjs:114` exige `format: "9:16"`, 1080 × 1920, 30 i/s ; la ligne 170 refuse tout `canvas_config` dont le ratio n'est pas `"9:16"`. Cette chaîne est donc **inutilisable en l'état** sur ce projet.
- Garde de format de la chaîne d'incrustation : `tools/capcut-overlay-insert.mjs:155` n'accepte **que** `"16:9"` ou `"original"`. `project/00000005/production/overlay-manifest.json` porte `canvas: { width: 1920, height: 1080, fps: 30 }` : la chaîne overlay est déjà éprouvée en paysage sur ce dépôt.
- La branche de travail `freebuff-modif3` ne contient pas les commandes citées par `project/AGENTS.md` : `capcut:native-pipeline`, `capcut:doctor`, `capcut:material-insert`, `dola:evidence` et l'atlas de motion sont absents de `package.json` et de `tools/` (seul `tools/capcut-native-probe.cpp` subsiste, et `work/capcut-native/` est vide). Aucun texte de règle ne doit être pris pour un outil disponible sans relecture.
- Le générateur d'images mobilisable par l'agent a refusé la demande : `Insufficient Credits`. La génération de la série de 16 décors a été arrêtée avant tout envoi de requête supplémentaire.

## Cause confirmée

- La divergence « 16:9 ou 9:16 » venait d'une confusion entre **déclaré** et **réel** héritée des incidents précédents sur d'autres brouillons, et d'une convention d'`AGENTS.md` (montage final en 9:16) prise pour une contrainte technique du brouillon. La relecture de `draft_content.json` tranche : le projet est déjà en 16:9.
- Le blocage d'outillage n'est pas un défaut de script : la chaîne verticale a été écrite pour le flux TikTok du dépôt ; le 16:9 est couvert par l'autre chaîne (overlay), et `project/TYPOLOGIE_CONTENU_VIDEO.md` liste bien « Vidéo longue 16:9 » parmi les formats de diffusion.
- L'absence des outils natifs et la limite de crédits sont deux effets du même principe : l'état décrit par la documentation et l'état réellement exécutable dans la branche courante doivent être vérifiés avant de promettre une production.

## Résolution appliquée

- Type de contenu déclaré **par l'outil**, jamais à la main : `node tools/project-content-type-reconcile.mjs apply --folder 00000006 --type "Réaction documentée"` → `status: completed`, `canonique: true`, révision 2. Choix discuté avec l'utilisateur sur la base des six types canoniques (`tools/project-content-type-reconcile.mjs:25-32`) : « Test comparatif » écarté faute de tests propres, « Récit documentaire » écarté car le corpus garde une voix subjective.
- Vue régénérée puis contrôlée : `pnpm run project:dossiers -- index`, puis `audit` → `errors: []` (6 dossiers ↔ 6 projets Studio, 24 brouillons CapCut, prochain identifiant `00000007`).
- Décisions utilisateur enregistrées dans `plan.md`, `Info.md` et `Prompts.md` : 16:9 conservé, 19 min 16 s sans coupe (donc aucun segment de texte à retirer et aucune resynchronisation), voix off Kokoro locale, visuels = 16 décors + 6 plans héros.
- Préproduction écrite sur le corpus relu : six fichiers dans `project/00000006/Prompts/Scenes/` (un par clip héros de 8 s, **12 images de repère** horodatées au pas de 0,727 s plus **un prompt vidéo** de 8 s avec actions ordonnées, mouvements de caméra, physique et interdictions explicites) et `project/00000006/Prompts/Decors.md` (charte visuelle commune + seize décors reliés aux seize fenêtres de la carte narrative).
- Génération d'images stoppée sans contournnement ni dépense : trois voies gratuites documentées dans `plan.md` — plaques procédurales locales (Remotion / HyperFrames, 16:9 déjà supporté par `app/domain/motion-template-catalog.ts`, `MOTION_TEMPLATE_FORMATS = ["9:16", "16:9"]`), images fournies par l'utilisateur, ou hybride.

## Prévention

- Avant de parler de format d'un brouillon, relire `canvas_config` **et** l'absence de `last_align_canvas` dans `draft_content.json` : « déclaré » ne veut pas dire « réel » dans les deux sens.
- Avant de proposer une chaîne de production, vérifier la branche courante : `git branch --show-current` puis lecture de `package.json` et de `tools/`. Un script cité par un fichier de consignes peut ne pas exister là où on travaille.
- Choisir la chaîne en fonction du ratio : concaténation verticale → `capcut-production-export` ; paysage 16:9 → `capcut-overlay-insert` (ou extension gardée de l'exporteur, jamais une écriture directe dans les JSON).
- Toute limite de service payant (crédits, plan, carte bancaire) est un arrêt immédiat : on documente des solutions gratuites vérifiées, on ne propose pas de monter de plan.
- Le type de contenu se déclare par `project-content-type-reconcile.mjs` puis `index` avant `audit` ; la ligne canonique d'`Info.md` ne s'édite pas à la main.
- Relire la langue des fichiers générés avant livraison : cette session a produit des anglicismes et des caractères étrangers (« lighting », « fully », un idéogramme, « Previously », « heights », « leakage », « Branch ») qu'il a fallu corriger après coup.

## Validation réalisée

- `audit` final : `errors: []`, `localDossierCount: 6`, `studioProjectCount: 6`, `capcutInventoryCount: 24`, `nextId: 00000007` (contrôle du 2026-09-27 à 17:09 UTC+0, soit 19:09 en heure locale relative aux écritures).
- `Info.md` relu après l'édition manuelle des lignes de production : la ligne canonique `Type de contenu : Réaction documentée` est restée intacte et l'audit reste vert, preuve que l'édition des autres lignes ne casse pas la vue.
- Six fichiers de scène et un fichier de décors présents sous `project/00000006/Prompts/` ; aucun média généré, aucun projet CapCut modifié par cette session (le brouillon n'a été touché que par la conversion de légendes déjà consignée la même journée).
- Aucun rendu lancé : la chaîne de rendu (8788) n'a pas été sollicitée, faute de source d'images tranchée.
