# Notes de production — dossier 00000008

## Méthode retenue

Il ne faut pas de pack de prompts d’image pour cette animation. Les éléments visibles sont recréés directement avec HTML, CSS, SVG et GSAP dans HyperFrames. Ce flux n’utilise pas Google Flow, les « 12 images par scène », ni une génération directe d’image.

La planche production/reference-contact-sheet.jpg contient douze échantillons répartis sur toute la vidéo source. Elle sert à noter les repères observables; elle n’est pas utilisée dans le rendu. Le détail et les limites de la comparaison sont dans production/source-review.md.

## Cadrage du storyboard

> Analyse les repères visuels réellement observés dans la vidéo fournie. Sépare les faits visibles des choix de recréation. Préserve le fond ivoire, les objets simples et isolés, l’accent orange, le rythme calme et les deux textes lisibles. Décris les mouvements intermédiaires comme des choix, car les captures sont espacées de cinq secondes. N’ajoute pas d’histoire, de slogans, d’interfaces détaillées ou de décor absents de la référence.

## Direction technique

- Format de la composition : 16:9, 1920 × 1080, 30 i/s, 57,733 s.
- Formes originales vectorielles uniquement : champ, capsule, fenêtres vides, coche, pointeur, connexions/pictogrammes, personnage pixelisé, symbole radial et wordmark.
- Toutes les ressources doivent être locales; aucune dépendance de réseau pendant le rendu.
- La piste ambiante doit rester marquée comme provisoire tant que l’audio source n’a pas été écouté et comparé.
