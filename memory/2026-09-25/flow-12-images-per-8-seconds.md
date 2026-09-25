# Convention actuelle : 12 images par clip de 8 secondes

## Contexte

Le 25 septembre 2026, l’utilisateur a actualisé la cadence de production des clips Google Flow du projet 00000003 : chaque clip doit désormais durer 8 secondes et avoir 12 prompts image. Cette consigne remplace la convention antérieure de 9 images pour 5 secondes.

## Symptôme observé

Les neuf fichiers de scène et plusieurs guides décrivaient encore 9 images par clip, des clips de 5 secondes et un calcul total de 81 images pour neuf clips. L’interface /tools affichait elle aussi le compte précédent.

## Cause confirmée

La convention documentée en réponse à la clarification antérieure n’avait pas encore été remplacée lorsque l’utilisateur a modifié la cadence.

## Résolution

- Mise à jour des règles dans AGENTS.md et project/AGENTS.md.
- Mise à jour des guides et du plan du projet 00000003; neuf clips prévus signifient maintenant 9 fichiers de scène, 108 prompts image et 9 prompts vidéo.
- Ajout de trois descriptions d’image intermédiaires à chacun des neuf fichiers de scène; conservation des étapes déjà écrites et recalage des repères sur 0,00 à 7,33 secondes.
- Recalage de chaque prompt vidéo sur une durée de 8 secondes.
- Mise à jour des libellés de scènes dans /tools.
- Conservation de users.md sans modification.

## Prévention

Appliquer la cadence fixe de 12 prompts image pour chaque clip de 8 secondes. Pour N clips, maintenir N fichiers de scène, 12 × N prompts image et N prompts vidéo. Garder les images d’un clip et son prompt vidéo ensemble. Lire les remarques de users.md avant une évolution du plan et ne jamais les réécrire au nom de l’utilisateur.

## Validation

Les neuf fichiers de scène contiennent chacun 12 sections FRAME et un prompt CLIP de 8 secondes. Les temps des repères sont 0,00, 0,67, 1,33, 2,00, 2,67, 3,33, 4,00, 4,67, 5,33, 6,00, 6,67 et 7,33 secondes. La durée totale de neuf clips serait de 72 secondes si tous sont retenus; ce total demeure indicatif puisque la durée du montage final n’est pas confirmée. Le contrôle de l’API locale confirme 9 fichiers, 108 prompts image et 9 prompts vidéo; pnpm run typecheck réussit.

## Limites

Aucune image ni vidéo n’a été générée dans Flow; cette mise à jour ne valide pas les résultats visuels ni la disponibilité actuelle des commandes de génération. L’utilisateur n’a pas confirmé la durée totale du montage.
