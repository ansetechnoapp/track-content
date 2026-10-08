# Plan de production — dossier `00000007`

## Objectif et état

- Projet Studio/CapCut : **Le buffet du raton laveur** (liaison et identifiants dans [`Info.md`](./Info.md)).
- Sujet certain : production vidéo autour d’un raton laveur.
- Format 9:16 : indiqué par les deux plans historiques.
- État : dossier lié créé; production non lancée. Aucune image, aucun clip ni aucun média audio n’a été ajouté au brouillon CapCut lors de la création.
- Durée, narration, structure et traitement visuel : **à arbitrer**, car les sources historiques décrivent deux vidéos différentes.

## Sources historiques à préserver

Le dossier éditorial [`PROJECT/0001`](../espace-editorial/PROJECT/0001/00_FICHE_PRODUCTION.md) reste en place comme archive source. Son identifiant `0001` ne remplace pas l’identifiant canonique `00000007`.

| Source | Ce qu’elle décrit | Statut pour le plan actuel |
|---|---|---|
| [Fiche de production](../espace-editorial/PROJECT/0001/00_FICHE_PRODUCTION.md), [storyboard 10 s](../espace-editorial/PROJECT/0001/01_STORYBOARD_10S.md), [prompts historiques](../espace-editorial/PROJECT/0001/02_PROMPTS_GENERATION.md) | Test animalier muet de 10 s : buffet, pomme, maïs, myrtilles et œuf; deux clips de 5 s; 18 images de référence. | Proposition historique; le compte d’images et la cadence sont remplacés par la convention actuelle. Ne pas reprendre comme plan confirmé. |
| [Script audio de 67 s](../espace-editorial/PROJECT/0001/04_SCRIPT_AUDIO_67S.md), [plan visuel de 67 s](../espace-editorial/PROJECT/0001/05_PLAN_VISUEL_67S.md) | Narration factuelle sur l’alimentation, le toucher et le comportement du raton laveur; 15 blocs visuels. | Direction distincte du buffet muet; durée et script non confirmés pour le projet actuel. Le découpage d’images ancien est remplacé. |
| [État de génération](../espace-editorial/PROJECT/0001/06_GENERATION_STATUS.md), [règle audio](../espace-editorial/PROJECT/0001/SOUNDS/README.md) | Essais et narration Kokoro `ff_siwis` conservés en attente d’écoute; Edge TTS `fr-FR-DeniseNeural` rejetée. | Préserver les fichiers et statuts; ne rien insérer dans CapCut sans validation utilisateur. |

## Décisions nécessaires avant production

1. Choisir entre le test muet « buffet » d’environ 10 secondes et le sujet narratif historique de 67 secondes, ou fournir un brief révisé.
2. Confirmer la structure et la durée; ne pas déduire la cible des seuls noms de fichiers historiques.
3. Si une narration est retenue, écouter et valider une voix avant toute utilisation. La voix rejetée reste interdite.
4. Après arbitrage, préparer le storyboard et les prompts actuels. Pour chaque clip retenu pour une génération image-vers-vidéo et planifié sur 8 secondes, écrire exactement 12 prompts image distincts et un prompt vidéo détaillé; ne pas créer artificiellement des clips pour atteindre un nombre d’images. Les visuels rendus par le code ou animés dans CapCut suivent le rythme narratif, pas cette cadence.
5. Présenter les options de réalisation adaptées avant de produire les médias. Garder CapCut comme seul éditeur final et ajouter le montage sur une nouvelle piste sans toucher aux pistes existantes.

## Progression

| Étape | Critère de fin | État |
|---|---|---|
| 1. Créer le dossier canonique lié | Gestionnaire : paire Studio/CapCut exacte, dossier `00000007`, index mis à jour; audit `7 ↔ 7`, zéro erreur | **Terminée — 2026-09-27** |
| 2. Conserver et indexer les sources historiques | Sources et audios conservés dans `project/espace-editorial/PROJECT/0001`; liens ajoutés ici | **Terminée — 2026-09-27** |
| 3. Arbitrer la direction, le script et la durée | Décision consignée dans `users.md`, sans effacer les choix antérieurs | **En attente utilisateur** |
| 4. Préparer les scènes et prompts conformes aux règles actuelles | Un fichier par clip, 12 images par clip image-vers-vidéo de 8 s et prompt vidéo associé | **À faire après arbitrage** |
| 5. Produire et contrôler les médias | Sources accessibles dans `/tools`; continuité, cadrage et qualité contrôlés | **À faire** |
| 6. Monter et relire dans CapCut | Nouvelle piste, pistes existantes préservées, export validé | **À faire** |

Dernière mise à jour : 2026-10-08 (portée de la densité d’images précisée à l’étape 4; direction toujours en attente d’arbitrage).
