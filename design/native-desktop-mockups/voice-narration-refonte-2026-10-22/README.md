# Voix · Nettoyage et narration — première tentative — 22 octobre 2026

Cette première tentative de réorganisation de la page native **module:voice** a été jugée insuffisante par l’utilisateur : elle conservait l’ancienne paire profils à gauche / Edge TTS à droite et ne changeait donc pas assez le parcours ni la géométrie. Elle est archivée comme preuve de l’itération rejetée; la proposition structurelle qui la remplace se trouve dans [Voix — réorganisation de l’atelier](../voice-workbench-organisation-2026-10-22/README.md).

## Maquettes

- [Capture native après application — position haute](post-build/voice-top-1920x1032.png) — 1920 × 1032.
- [Capture native après application — position basse](post-build/voice-lower-1920x1032.png) — 1920 × 1032.
- Maquettes d’exploration antérieures : [position haute](proposal-main-loaded.png), [position basse](proposal-lower-scroll.png), [sources SVG](proposal-main-loaded.svg) et [rendu reproductible](render_mockups.mjs). Elles gardent leur ancienne palette sombre et leur carte de contexte; elles documentent la piste initiale et ne représentent pas le résultat appliqué.
- [Spécification de contenu, contrôles et motion](implementation-spec.md).
- [Prompt ImageGen utilisé](imagegen-prompt.md).
- [Exploration ImageGen](explorations/imagegen-concept-v1.png) — conservée comme référence d’ambiance, pas comme maquette finale.
- Captures avant application : [position haute](references/baseline-current-top-1920x1032.png) et [position basse](references/baseline-current-lower-1920x1032.png).

## Organisation de cette tentative rejetée

- Le titre et sa description utilisent toute la largeur; le projet reste sélectionné dans la barre supérieure, sans carte de contexte dupliquée.
- La revue et son actualisation restent ensemble dans une rangée pleine largeur; l’action **Actualiser** est alignée à droite.
- La narration en attente se repère par un accent latéral ambre sans changer les décisions disponibles ni leur sens.
- Les profils et Edge TTS sont côte à côte sur grand écran; le nettoyage avancé reste sous les profils. Les actions natives et l’historique suivent le formulaire.
- La page suit les couleurs et le style actifs de l’application. La piste sombre des premières maquettes n’a pas été imposée.

Le shell Windows, le rail natif et la barre supérieure restent visibles dans les captures. Les captures utilisent l’état réel : Vivienne attend un choix, aucun fichier source n’est sélectionné, le texte d’audition est vide et aucun résultat n’est ajouté à l’historique.

## Preuves et limites

Les captures jointes par l’utilisateur correspondent au contenu et aux états de la capture live. Le shell de la capture live inclut aussi l’onglet **Assembler Vidéo A + Vidéo B**, déjà ouvert dans la session avant la capture; l’onglet reste visible dans les maquettes pour refléter ce shell.

Le premier rendu ImageGen et les deux maquettes SVG sont des explorations de la direction initiale; ils ne garantissent pas chaque détail de microtexte. Les deux PNG du dossier **post-build** montrent la disposition de cette tentative rejetée; ils ne prouvent pas la nouvelle organisation documentée dans le dossier lié.

Le contrôle visuel initial de cette tentative, à 1920 × 1032, a révélé que les glyphes `●`, `✓` et `×` s’affichaient comme des carrés avec la police native. La tentative de recompilation ultérieure a expiré faute de créneau CPU pendant le bail durable CEF; les captures `post-build/` correspondent au binaire précédent ce correctif typographique. Elles ne démontrent pas l’itération structurelle suivante. Aucun test n’a été lancé. Les états d’erreur de session, de chargement, d’audition réussie et de narration générée restent hors de ces captures. Aucune décision de voix, lecture audio ou génération n’a été déclenchée.
