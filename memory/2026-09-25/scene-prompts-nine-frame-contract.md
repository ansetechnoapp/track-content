# Historique : convention précédente de neuf prompts image par clip

> Note historique. Cette convention a été remplacée le 25 septembre 2026 par la règle actuelle : 12 images pour chaque clip de 8 secondes. Voir [le compte rendu actuel](./flow-12-images-per-8-seconds.md) et les consignes AGENTS.md avant toute production.

## Contexte observé à cette étape

Avant la mise à jour de cadence, l’utilisateur avait précisé qu’il fallait neuf prompts image par clip et un fichier de scène par clip. Cette décision clarifiait le regroupement, mais ne constitue plus la cadence actuelle.

## Cause confirmée à cette étape

La première organisation avait regroupé les images de jalon de manière ambiguë et n’indiquait pas clairement le nombre d’images attendu pour chaque clip.

## Résolution alors appliquée

- Création de neuf fichiers dans project/00000003/Prompts/Scenes/, un par clip.
- Regroupement des prompts image et du prompt CLIP correspondant dans chaque fichier.
- Présentation du calcul alors demandé : 9 clips × 9 prompts image = 81 images, plus 9 prompts vidéo.
- Organisation des repères aux raccords; guides communs et scènes restaient accessibles dans /tools.

## Prévention qui reste valable

Garder un fichier par clip et conserver les prompts image avec le prompt vidéo associé. Le nombre d’images et la durée doivent suivre la dernière consigne de l’utilisateur; à présent, appliquer 12 prompts image pour chaque clip de 8 secondes. Lire users.md et préserver les propos de l’utilisateur.

## Validation historique

Lors de cette étape, les neuf fichiers de scène avaient chacun 9 sections FRAME et 1 section CLIP, et l’API locale renvoyait les neuf scènes et six guides. Cet état est historique; le compte rendu actuel valide la structure de 12 images par scène.
