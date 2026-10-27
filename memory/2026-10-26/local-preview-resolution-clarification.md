# Clarification des rendus de travail locaux et du master

Date : 26 octobre 2026.

## Faits observés

- La politique permanente de résolution existe déjà dans `memory/agents/03-video-capcut-medias.md` depuis le 18 octobre : rendus de travail locaux en 144p/240p/360p, puis master 1080p60 recalculé depuis les sources après validation.
- Le storyboard `00000013` a été rendu localement à 640 × 360, 60 i/s, sans audio. C’est un aperçu de revue, pas le master final.
- `tools/pixi-storyboard-render.mjs` lit la largeur et la hauteur de sortie directement dans le manifeste; il n’a pas de paramètre `quality=preview|final`. Le contrôle impose une largeur minimale de 360 pixels et une hauteur minimale de 202 pixels : le palier 144p ne passe pas dans ce runner; le paysage 426 × 240 est accepté.
- L’action du registre est définie comme un rendu d’aperçu et les fichiers sont nommés `pompei-preview-*`.

## Cause de la confusion

Une réponse a traité la configuration matérielle du PC comme une décision sur la résolution à livrer et a proposé un essai en 1080p dès le début. Elle n’a pas appliqué la politique déjà écrite : basse définition pour accélérer le travail local, puis recalcul haute définition après satisfaction. Elle n’a pas non plus distingué le calcul local des outils hébergés dans le cloud.

## Résolution appliquée

- Clarification de la portée locale et de l’exception cloud dans la règle 03.
- Précision dans le contrat du moteur 08 et dans le guide vidéo sur la conservation des sources et le recalcul du master.
- Mise à jour du statut de `project/00000013/production/storyboard.md` : la sortie 640 × 360 est identifiée comme aperçu de travail; le master reste à produire après validation de l’aperçu.
- Le renderer et les dimensions des fichiers source n’ont pas été modifiés. Aucun master haute définition ni nouveau rendu n’a été créé.

## Validation et limites

Les règles, le manifeste et le registre du renderer ont été relus. L’audit du registre a réussi : 13 dossiers-projets sont synchronisés. Le contrôle `git diff --check` n’a signalé aucun espace final dans les changements. Aucune validation applicative ni mesure de performance n’a été lancée. Le support du palier 144p et d’un profil final nommé reste une limite technique du renderer Pixi storyboard.
