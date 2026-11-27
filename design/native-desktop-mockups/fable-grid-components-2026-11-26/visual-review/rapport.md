# Revue visuelle — Fable CSS Wave Card

## Référence observée

Source : [extrait vidéo Fable 5.2](https://media.skillry.dev/fable-5-2/iamwesleysmits-599912/video.098948ba5b.w1920.mp4), plan repéré à 00:13.4. La source fait 1080 × 1920 à 60 i/s. Les pièces locales de référence sont [source-13.400.jpg](source-13.400.jpg) et [source-13.4-17.4-10fps.jpg](source-13.4-17.4-10fps.jpg).

La capture exacte à 13.4 s montre un titre blanc condensé « a css animation », l’étiquette lime « FRONTEND · 4/4 », le fichier `wave.css`, une grille carrée 7 × 7 et le code `@keyframes wave { 50% { scale: .3; rotate: 90deg } }`. Le cadre est presque noir et arrondi. Les cellules du pourtour sont lime/vert pâle; le centre forme des tons lavande et violets. La feuille multi-instants rassemble 40 échantillons espacés de 100 ms entre 13.4 et 17.3 s. La carte Wave laisse place à la carte rouge « backend? » autour de 15.0 s : la durée visible de ce passage est donc d’environ 1.5–1.6 s.

## Modifications du pilote

La capture intégrée `captures/provenance-corrected/editing-studio-montage-video.png` a montré le kicker et le titre en collision à 1.5 s. Comparés à la source portrait, ils étaient trop rapprochés et le titre était trop grand. Le manifeste place maintenant le kicker à 13 % / 18 px et le titre à 16.5 % / 64 px (interlignage 72 px) en 9:16. Cette correction est une révision de mise en page basée sur la capture observée.

Une [capture diagnostique post-correction](../captures/typography-corrected/editing-studio-montage-video.png) prise ensuite à 1,5 s montre que le kicker et le titre sont distincts. La fixture est isolée et sa révision est inchangée. Cette pose unique ne démontre pas la lecture continue ni la fidélité de l’export; la fonte et la distribution des couleurs restent visiblement différentes de la source.

Le manifeste garde tous les éléments éditables : grille 7 × 7, cadrage portrait et carte recentrés, titre condensé, accents lime et violet, et ligne de code CSS. La durée par défaut devient 2 s, correspondant à la fenêtre de mouvement observée; plage éditable conservée : 2–8 s. Les métadonnées skill du manifeste sont `1.2.0` et `b088423fb2ab482b311058cc3121407808f59fc4df704f20d453dff9d5d34645`.

Les quatre moteurs autorisés acceptent désormais `center_band_size`, `wave_scale_min`, `wave_rotation_degrees` et `wave_phase_offset`. La grille pilote utilise respectivement 3, 0.3, 90° et π. Pour chaque cellule, la phase est `2π × progress × wave_speed − 0.7 × distance + phase_offset`; la pulsation vaut `(1 − cos(phase)) / 2` et module l’échelle et la rotation. La rotation va de 0° à la valeur configurée puis revient à 0°. Quand les options sont absentes ou `null`, le tracé de grille historique est conservé, avec une rotation nulle.

## Compatibilité temporelle du playbook

Le playbook actuel demande 4 s pour cette scène. Cette durée reste dans la plage du manifeste et reste éditable. L’insertion de scène ajuste les offsets, durées et images-clés par le facteur `4 / 2 = 2`; le playbook demeure donc structurellement compatible. Il ne reproduit pas la durée observée de la source : la carte Wave y reste visible environ 4 s au lieu d’environ 1.5–1.6 s. Le défaut du manifeste est 2 s; la durée de 4 s du playbook est une décision de montage distincte, conservée sans changer le playbook.

## Vérifications et limites

- Le manifeste passe l’analyse JSON.
- `node --check` passe pour `composition-renderer.js` et `studio-hyperframes-scene.mjs`.
- `null-compatibility-check.mjs` compare les deux rendus JS avec options omises et explicitement nulles : résultats égaux, 49 cellules et zéro rotation dans le cas historique.
- Le générateur HyperFrames ciblé produit 49 cellules et atteint 90° au pic configuré. Le build Rust intégré a réussi avec trois avertissements `dead_code`.
- Les deux images source et la feuille multi-instants documentent la référence; aucun média source n’est utilisé comme fond de composition.
- La capture post-correction confirme l’absence de collision à un instant. La comparaison de l’export complet avec les frames de la source reste à effectuer; aucune équivalence visuelle complète n’est revendiquée.
- Une composition synthétique créée et éditée via la CLI contient trois clips graphiques, quatre clips texte, aucun clip vidéo et conserve le titre « TITRE RÉÉDITÉ » après sauvegarde (révisions 2 puis 3). Le script `inspect-template-flow.mjs` reproduit cette vérification dans un profil temporaire.
- Un rendu test HyperFrames 0.8.41 de cette composition (2 s, 450 × 800, 30 i/s, H.264) s’est terminé avec le SHA-256 `c1367f41602f41c755f3784ce5d040b2708edba4a09ccb821b20aba03e1d6ca4`, mais les trois images de contrôle [`export-crop/`](export-crop/) montrent que la scène est coupée en haut à gauche. L’encodage réussi ne constitue donc pas une validation visuelle. Un premier essai sous un chemin temporaire plus long a échoué lors de `mkdtemp`; le rendu s’est lancé seulement après déplacement de la fixture sous un chemin court. Les deux défauts sont en cours de diagnostic.

La source ne fournit pas le fichier CSS original. La vitesse exacte, la fonction d’easing et la durée précise du cycle ne peuvent donc pas être récupérées avec certitude à partir de la vidéo seule; les valeurs de mouvement du manifeste sont une approximation paramétrable des instants observés.
