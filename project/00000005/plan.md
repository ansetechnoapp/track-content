# Plan de production — dossier `00000005`

> Plan spécialisé après lecture du brief et de la narration réelle du brouillon CapCut `0925`. Ne marquer une étape terminée qu'après vérification observable.

## Objectif

- Projet : 0925
- Brief connu : Stratégie pour obtenir les 1000 premiers utilisateurs de l'application Reneau (explainer « build in public », jour 20/90 du challenge 5 K MRR)
- Livrable : Vidéo explainer avec illustrations et animations synchronisées au discours, montée dans CapCut
- Public / destination : À préciser / À préciser
- Format : Horizontal 16:9, 1920 × 1080, 30 fps (observé dans le brouillon CapCut 0925)
- Prompt pack : [Prompts.md](./Prompts.md)

## Décisions confirmées

- Mode de réalisation : hybride. La vidéo filmée du brouillon reste la base (jamais masquée); des illustrations animées originales s'incrustent par-dessus pour illustrer les propos en direct, avec une touche dynamique (apparitions, compteurs, schémas qui se construisent).
- Génération vidéo IA : non utilisée; les illustrations sont des animations vectorielles Remotion originales.
- Les légendes Pro ont été converties en textes standards (règle AGENTS.md « Légendes Pro et conversion automatique ») avant tout montage.
- La musique reste à décider par l'utilisateur; aucune piste audio n'est ajoutée automatiquement.

## Étapes

- [x] 1. Confirmer le brief, le type de contenu et le format (brief transmis par l'utilisateur; format observé dans le brouillon).
- [x] 2. Extraire la narration horodatée (84 segments) vers [production/narration-timeline.json](./production/narration-timeline.json).
- [x] 3. Convertir les légendes Pro en textes standards (vérifié sur disque, pistes d'origine intactes).
- [x] 4. Définir le storyboard de superposition et le manifeste [production/overlay-manifest.json](./production/overlay-manifest.json).
- [x] 5. Rendre les scènes d'illustration (Remotion, ProRes 4444 alpha `yuva444p12le`) et contrôler par ffprobe + extraction alpha.
- [x] 6. Insérer les scènes positionnées dans une nouvelle piste de la timeline `0925` sans modifier les pistes existantes (4 miroirs vérifiés, médias intégrés au brouillon).
- [ ] 7. Relire le résultat dans CapCut (rouvrir `0925` : la piste « Track Content · 0925 · Illustrations dynamiques » doit apparaître au-dessus de la vidéo) et valider le montage.
- [ ] 8. Confirmer l'export et la destination.

## Scènes planifiées (positions absolues sur la timeline)

| # | Identifiant | Fenêtre | Ce que la narration dit | Illustration |
|---|---|---|---|---|
| 1 | `intro-1000-users` | 0,4 – 7,7 s | « ma stratégie pour obtenir mes 1000 premiers utilisateurs sur mon application Reneau » | Carte « 0 → 1000 UTILISATEURS », compteur animé, anneaux pulsés, 5 silhouettes |
| 2 | `jour-20-90` | 7,9 – 16,0 s | « on est au jour 20/90 du challenge 5 K de mrr … l'acquisition utilisateur » | Badge « JOUR 20/90 » avec anneau de progression, cartes « CHALLENGE 5K MRR », ticker surligné |
| 3 | `schema-3-paliers` | 17,8 – 33,1 s | « je vous ai fait 1 schéma … passer de 0 à plus de 1000 utilisateurs » | Escalier 5 → 100 → 1000+ qui se construit, bonhomme bâton, drapeau, étiquettes payant/gratuit/scalable |
| 4 | `apple-validation` | 94,8 – 104,4 s | « envoyé l'app pour validation à Apple … toujours en attente de vérification » | Carte iPhone, badge « ENVOYÉ À APPLE », pastille « EN ATTENTE », horloges orbitales, J+5 |

## Points d'arrêt et décisions

- Décisions ouvertes : canal de diffusion, musique, éventuelles scènes supplémentaires après relecture.
- Lire les retours dans [users.md](./users.md) avant chaque nouvelle passe.
- Dernière mise à jour : 2026-09-26
