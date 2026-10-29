# Aperçu du montage — audit de structure et du transport

**29 octobre 2026 · proposition déterministe pré-code.** Cette fiche compare la capture actuelle fournie et la référence utilisateur; les flèches de la référence désignent les deux actions d’en-tête. Le contenu vidéo varie entre les captures et ne fait pas partie de la correction.

## Sources et état comparé

- [Capture actuelle fournie — 439 × 466](user-current-capture.png) : aperçu portrait, icônes d’agrandissement et de partage déjà présentes. La capture ne fournit pas le build ni le facteur pixels-per-point.
- [Référence de disposition fournie — 592 × 408](user-layout-reference.png) : en-tête à actions à droite, média portrait centré, transport au bas du panneau et icône plein écran à droite. La troisième image fournie est une copie identique de cette référence.
- [Proposition — 592 × 408](preview-transport-proposal-592x408.png) : rendue à partir de la frame réellement visible dans la capture actuelle; seule la disposition est proposée. Le cadrage conserve le ratio de la composition.
- [Générateur déterministe](render_proposal.mjs) et [SVG source](proposal.svg).

Les tailles de capture sont différentes : la comparaison porte sur les alignements relatifs et la répartition de l’espace, pas sur des coordonnées absolues ni sur un seuil responsive déduit des pixels.

## Audit code/capture

Le code source de `preview_panel` place le titre, les dimensions et les actions dans un `horizontal_wrapped`, sans espace flexible. La capture actuelle confirme que les icônes suivent les dimensions au lieu de rejoindre le bord droit. Le calcul du cadre vidéo respecte déjà le ratio et son centre horizontal; il alloue toutefois seulement la hauteur du média, donc ne garde pas un centre vertical stable si la largeur contraint le ratio. Le transport réserve un nombre fixe de 150 points au lieu de mesurer ses éléments, le timecode courant et la durée ont le même ton, et aucun bouton plein écran n’existe dans la rangée bien qu’il apparaisse sur la référence.

## Spécification de correction

- Conserver le libellé et les dimensions à gauche; ancrer les icônes Agrandir/Réduire et Partager à droite. Sous la largeur nécessaire aux groupes réels, passer les actions dans une deuxième rangée plutôt que les superposer.
- Donner au média un cadre central occupant tout l’espace restant; conserver son ratio et le centrer horizontalement et verticalement dans ce cadre.
- Étendre la rangée de lecture sur la largeur utile : Lecture/Pause et Arrêt à gauche, curseur élastique au centre, temps courant turquoise suivi de la durée claire, puis icône plein écran à droite.
- Le plein écran bascule le viewport natif et expose une infobulle de sortie quand il est actif. Les actions de lecture, d’arrêt, de recherche et de partage gardent leurs comportements existants.
- Maintenir l’accès au partage de sélection en variante compacte; sa présence conditionnelle peut demander une deuxième rangée.

La proposition n’est pas une capture logicielle. La revue post-code doit relever la capture native du build, son viewport et l’état d’aperçu, puis vérifier le centrage, la largeur du transport, l’accès aux actions et l’effet du bouton plein écran.
