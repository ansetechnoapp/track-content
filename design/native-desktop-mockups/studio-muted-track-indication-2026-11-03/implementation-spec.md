# Spécification — état visuel d’une piste masquée

## Intention

Rendre immédiatement perceptible qu’une piste est masquée lorsque l’utilisateur lit la timeline. Dans le modèle natif, le bouton œil inverse `CompositionTrack.visible`; cet état contrôle déjà le rendu dans l’aperçu et l’export. La modification concerne uniquement la représentation de la rangée dans la timeline.

## Décision visuelle

- Pour `visible = false`, teinter légèrement le fond de toute la rangée avec le gris ardoise du thème et afficher son nom en texte secondaire.
- Appliquer un voile ardoise translucide à chaque clip de cette piste après le dessin du corps, du filmstrip, de la forme d’onde et des marqueurs d’images-clés, mais avant la bande et le texte du libellé. La couleur d’origine reste discernable; le résultat devient nettement moins saturé et lumineux. Le texte utilise une couleur secondaire lisible.
- Atténuer le libellé du clip et utiliser un contour gris pour un clip masqué non sélectionné.
- Garder en cyan le contour d’un clip sélectionné, l’œil barré et les badges actifs de sélection de passages. Ces états gardent leur sens propre.
- Ne pas retirer les clips ni bloquer leurs interactions. Le verrouillage reste l’état qui empêche certaines éditions; masquer une piste ne doit pas transformer l’œil en verrou.

Pour `visible = true`, préserver exactement le rendu actuel. La sourdine audio n’active pas cet état visuel : elle reste portée par `muted` et son icône haut-parleur.

## Périmètre code

- Écran : **Studio de montage → Montage vidéo** et **Timeline**, même composition.
- Donnée d’autorité : `CompositionTrack.visible` dans `src/editing_studio/composition.rs`.
- Commande : `src/app/editing_studio_composition_ui/track_controls.rs::interact`.
- Rendu : `src/app/editing_studio_composition_ui.rs::paint_timeline` — rangées, textes, type de clip, texture, marqueurs, badge et contour.
- Garder le surlignage `ROW_SELECTED` indépendant de `visible` pour que la piste cible reste reconnaissable.

## Points d’acceptation

1. Une piste visible reste pixel-identique en comportement et en couleur.
2. Les clips vidéo, image, texte et audio d’une piste masquée sont tous atténués dans la ligne; le voile ne modifie ni le modèle ni le rendu de l’aperçu/export.
3. Le nom de la piste et le libellé des clips masqués sont secondaires mais restent lisibles.
4. La visibilité ne retire pas les clips du hit-test, de la sélection ou du déplacement. Un clip sélectionné conserve son contour cyan.
5. L’œil barré et le contrôle de réactivation restent clairement visibles et interactifs.
6. Les badges de partage et le curseur de lecture restent identifiables au-dessus des éléments atténués.

## Base de la maquette

La capture `baseline-live-1920x1028.png` provient de la fenêtre Desktop avant le changement; son empreinte figure dans le README. `proposal-hidden-tracks-muted.png` est un montage ImageMagick de cette capture, à 100 %, avec les rangées 2 et 4 représentées en état masqué. La capture native post-build est conservée dans [`post-build/`](post-build/README.md) : elle confirme Piste 4 atténuée et Piste 1 visible en couleur. Les dimensions sont des pixels physiques égaux aux points egui observés (1 pixel par point). La sélection cyan et le badge de partage actifs restent à vérifier dans leurs états respectifs.
