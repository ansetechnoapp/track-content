# Montage des rushs — 25 octobre 2026

Périmètre autorisé : Studio de montage natif. Ajouter le montage des sources vidéo, la navigation temporelle précise et les commandes agent partagées.

## Référence et comparaison avant code UI

Capture live : session `9448d9ea-57fc-49c7-b39d-875d1ee46371`, bundle `3754313c…`, viewport 1280 × 820 points, facteur 1, panneau droit ouvert. La capture `baseline.png` montre Timeline active, aucun montage du projet Mirinda, actions Ajouter texte/Piste audio/Média, Enregistrer/Rendre, et création vide/import vidéo. Ces contrôles concordent avec `editing_studio_composition_ui.rs`; la timeline, ses boutons et l’inspecteur sont conditionnels à une composition active et donc absents dans cet état vide. La navigation concorde avec `editing_studio_editor_ui.rs`.

`proposal.png` est une maquette déterministe, avec rushs synthétiques clairement indiqués. Elle propose le même écran après import. Les différences fonctionnelles intentionnelles sont : nom Montage vidéo, import vidéo direct, champs vidéo éditables, suppression avec raccord, zoom/panoramique et déplacement du curseur sur le clip. Les commandes de texte/audio, sauvegarde, rendu, bibliothèque et revue sont conservées; leur présentation dans la maquette est condensée. La maquette ne prouve pas la lecture vidéo ni l’état futur des données.

## Contrat d’interaction

- Clic sur un clip : sélectionner et placer le curseur au point cliqué; le glisser conserve déplacement et poignées de trim.
- Couper : uniquement à l’intérieur de la sélection, source offset conservé; Ctrl+B au clavier.
- Supprimer : laisser le vide. Supprimer et raccorder : fermer le vide sans désynchroniser les éléments ultérieurs, refuser une intersection ambiguë.
- Inspecteur : position timeline, entrée source et durée en secondes décimales; validation atomique, erreurs visibles et annulation existante.
- Zoom autour du curseur de lecture; Ctrl+molette autour de la souris. Molette horizontale/panoramique et barre de navigation pour atteindre toute la durée. Ajuster restaure la vue entière; détails jusqu’à l’image.
- Disposition : lignes d’actions avec retour à la ligne; timeline et navigateur conservent leur largeur locale avec panneau droit. L’inspecteur existant reste défilable. Aucune modification du minimum fenêtre.
- Les commandes agent reprennent les mêmes opérations domaine, projet explicite et révision attendue. Les modifications externes doivent être rechargées sans écraser les modifications locales.

## Revue pré-code

Contrôle maquette/code/capture effectué : libellés existants préservés sauf renommage autorisé pour rendre le montage vidéo découvrable; nouveaux boutons explicitement proposés. Une seule timeline, sélection visible et actions regroupées. Les dimensions de la maquette représentent un viewport logique, sans preuve de DPI dynamique. Contrôle natif après compilation requis pour conclure sur les clics et le cadrage.

## Ajustements et validation après code

La revue indépendante de la première version terminée confirme les commandes mais relève un aperçu portrait de seulement 57 × 101 pixels. L’état supplémentaire [Aperçu agrandi](proposal-large-preview.png), dessiné avant son code, conserve projet/montage/sélection/curseur, masque temporairement inspecteur et timeline et donne leur hauteur à l’image. « Agrandir »/« Réduire » et « Retour au montage » changent uniquement cette préférence d’affichage. Le pas d’une image, le timecode, la coupe et la lecture restent accessibles. Cette maquette correspond à un état synthétique distinct; elle n’est pas présentée comme l’écran antérieur. La comparaison pré-code conserve toutes les fonctions de montage dans leur vue initiale et n’ajoute que ce basculement autorisé par la demande de montage précis.

La première passe du binaire débordait en hauteur : le minimum de l’aperçu agrandissait son parent et coupait les pistes. La version finale alloue explicitement le rectangle de l’aperçu/inspecteur pour réserver la timeline, réduit les métadonnées vidéo en info-bulle et regroupe les trois bornes en haut. Les commandes texte/audio restent disponibles; le menu Média redondant a été retiré après ajout de Vidéo direct, puisque les mêmes imports restent accessibles. Les onglets et les actions reviennent à la ligne. Les graduations sont espacées selon la largeur réellement disponible, et le zoom est normalisé entre compositions.

La vraie session du bundle `9496a012…` est contrôlée à 1280 × 820 points, facteur 1, panneau droit visible : bornes, application/annulation, zoom/Ajuster, défilement, split/suppression et relecture des sauvegardes passent. Les [captures finales](README.md#résultat-et-preuves) montrent les commandes et pistes accessibles. Le lecteur CDP confirme une image 576 × 1024 au timecode 17,300 s, stable en pause. Les pixels du lecteur et du framebuffer natif sont des preuves distinctes; le rendu composite Windows, les transitions DPI et les moniteurs supplémentaires restent non qualifiés.

Le mode agrandi a ensuite été contrôlé dans ce même binaire : image 211 × 375 pixels, pas à 17,333333 s, coupe puis Annuler avec relecture de la révision 21 et rush complet restauré. Le retour à la vue normale est confirmé par le lecteur à 57 × 101 pixels. Le montage est laissé dans cette vue normale avec la source entière; aucune version vidéo finale n’est produite par ces essais.
