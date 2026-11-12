# Spécification — largeur fiable de la barre de lecture

## État

Proposition déterministe pré-code pour **Montage vidéo**, état synthétique à 980 × 780 points. Conserver tous les contrôles actuels et leur ordre.

## Calcul des groupes

`transport_controls` dispose les commandes sur une seule rangée. La largeur fixe de gauche comprend :

- Lecture et Arrêt : `2 × button_size.x`;
- Image précédente et Image suivante lorsque `compact_controls` est faux : `2 × 0,7 × button_size.x`;
- espacements entre les éléments : 2 en mode compact (Lecture, Arrêt, curseur) et 4 avec les deux pas d’image.

La largeur fixe de droite comprend le timecode, le bouton **Plein écran**, l’éventuel menu **Panneaux du montage**, et les intervalles entre ces commandes. Le curseur reçoit la largeur restante après soustraction des groupes fixes; il ne force pas son minimum au-delà de la rangée.

Mesurer le libellé de largeur stable à partir de la durée de la composition (`durée / durée` en mode complet, durée seule en mode compact). Le texte visible conserve le temps courant et la durée réelle. Ainsi, la position du curseur et du bouton Plein écran ne change pas quand le temps courant passe par exemple de `00:09.000` à `00:10.000`.

## Fidélité visuelle et comportement

- Garder les glyphes, la palette, les dimensions de boutons, les infobulles et les actions source.
- Garder les deux tailles de commande actuelles selon `compact_controls`.
- Repositionner les repères de passages au vrai bord de départ du curseur après prise en compte des boutons d’image.
- Ne pas modifier le zoom de la timeline, les raccourcis, la composition, les sauvegardes ou le rendu.

## Évaluation

- À 980 × 780, relire le timecode complet et vérifier le bouton Plein écran dans les limites de l’aperçu.
- À 1920 × 1028, vérifier que la largeur du curseur absorbe l’espace supplémentaire et que les repères de passages restent au-dessus du curseur.
- Le retour de capture doit indiquer `fixtureRevisionUnchanged: true`.
- Le contrôle interactif du pointeur et le rendu de la WebView2 restent distincts de la capture egui.
