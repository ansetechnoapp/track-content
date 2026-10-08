# Storyboard — recréation minimaliste

Le montage dure 1 732 images (57,733 s) à 30 i/s, en 1920 × 1080. Chaque scène se chevauche avec la suivante de 12 images (0,4 s). Les temps précis observés toutes les cinq secondes sont dans ../source-review.md; les animations entre ces repères sont des choix de réalisation.

## 1 — « hello » et le symbole radial · 0–8,267 s

- Composition : compositions/scene-01.html
- Repère observé : champ blanc arrondi contenant « hello », plus, « Fable 5.1 » et bouton orange à 0 s; symbole radial orange seul à 5 s.
- Réalisation : le champ se pose sans décor additionnel, son curseur clignote, puis il s’efface au profit du symbole centré.
- Visuels : interface minimale dessinée en HTML; symbole redessiné en SVG.

## 2 — Capsule et fenêtre vide · 7,867–16,267 s

- Composition : compositions/scene-02.html
- Repères observés : capsule blanche centrée à 10 s; fenêtre blanche vide avec trois points à 15 s.
- Réalisation : la capsule apparaît brièvement, puis la fenêtre vierge s’installe.

## 3 — Coche · 15,867–24,533 s

- Composition : compositions/scene-03.html
- Repère observé : coche blanche dans un cercle vert olive à 20 s.
- Réalisation : apparition douce, puis maintien au centre sur le même fond clair.

## 4 — Pointeur Claude et fenêtre vide · 24,133–33,067 s

- Composition : compositions/scene-04.html
- Repères observés : pointeur orange près d’une capsule « Claude » à 25 s; fenêtre vide à 30 s.
- Réalisation : une brève pression du pointeur précède l’apparition de la deuxième fenêtre blanche.

## 5 — Réseau de pictogrammes · 32,667–41,333 s

- Composition : compositions/scene-05.html
- Repère observé : symbole radial orange relié à huit disques pastel illustrés à 35 s.
- Réalisation : connexions fines et pictogrammes filaires; le réseau s’efface avant la transition vers le personnage pixelisé.

## 6 — Personnage pixelisé puis espace vide · 40,933–49,600 s

- Composition : compositions/scene-06.html
- Repères observés : personnage orange pixelisé à 40 s; fond presque vide à 45 s.
- Réalisation : personnage composé de carrés SVG nets, puis disparition sans explosion ni particules.

## 7 — Phrase et wordmark · 49,200–57,733 s

- Composition : compositions/scene-07.html
- Repères observés : « And they’ll solve remarkable problems. » centré à 50 s; symbole radial et wordmark « Claude » à 55 s.
- Réalisation : la phrase serif s’efface, puis le verrouillage final apparaît et reste lisible jusqu’à la fin.

## Méthode

Les scènes sont construites directement en HTML/CSS/SVG et animées par GSAP dans HyperFrames. Il n’y a pas de génération directe d’image ni d’images fixes générées par scène. Les douze captures du contact sheet échantillonnent la vidéo source entière pour l’analyse uniquement; elles ne correspondent pas à la consigne Google Flow « 12 images par scène ».
