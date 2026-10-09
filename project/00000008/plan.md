# Plan de production — dossier 00000008

## Classification et profil de production

- **Classification confirmée :** animation promotionnelle de produit autour de Claude et de Fable 5.5. L’objectif déclaré dans `users.md` est de produire une vidéo de même nature que la référence, ou meilleure.
- **Format vérifié sur la référence :** 16:9, 1280 × 720, 30 i/s, 57,733 s. Le canevas de dessin interne est 1920 × 1080 et est réduit à la taille de sortie.
- **Profil retenu :** scènes vectorielles dessinées et animées image par image en Canvas 2D, encodage H.264 avec WebCodecs et muxage FFmpeg. La génération directe d’images n’est pas utilisée; la règle « 12 images par scène » de Google Flow ne concerne pas ce flux.
- **Destination et canal :** à préciser; aucune destination de publication confirmée.

## État

- La première réalisation reste **rejetée à 5/20**. Elle ne constitue pas la version actuelle ni un livrable final.
- **Dernier aperçu de travail :** `production/canvas-webcodecs/renders/b8fd25b6-f157-40b8-8710-3831fdea0ac9-preview.mp4` (run `agent-run-7df460be-a7c6-4a1b-b6aa-9aabefc15545`).
- **Rapport de rendu :** `C:\Users\kevin\.track-content\TrackContent\Desktop\artifacts\canvas-webcodecs\c665cc65f2735d4cc0d2ed0a\b8fd25b6-f157-40b8-8710-3831fdea0ac9-preview.json`.
- Caractéristiques confirmées : 1280 × 720, 30 i/s, 1 732 images, 57,733 s, H.264 High, BT.709 limité. SHA-256 du MP4 : `9351a8b71aa49229de4b36b4c72bdfd142bc6ec1c5c156920affd5c718a41064`; SHA-256 de la composition : `93c1855a0ca849fe57d5a79d281719f65c746b22407de0f4ff3221ba241c3b0b`.
- Le rapport confirme que l’AAC stéréo 48 kHz est copié depuis la référence. La piste n’a pas été écoutée; aucune conclusion sur le mixage ou le calage musical n’est établie.

## Travail intégré

- Pictogrammes d’interface, marque et contrôles repris en tracés Canvas; fond avec dégradé subtil et dither déterministe; ombres douces; détails animés dans les scènes qui restent à l’écran.
- La mascotte 3D utilise maintenant des pattes cubiques droites au lieu des bras en éventail. La rotation principale suit la référence (un tour de 43,0 à 43,8 s puis stabilisation), avec un modelé moins brillant, des yeux élargis et un raccord 42,8–43,0 s calé aux mêmes indices de frame.
- Le personnage pixel a été redessiné aux proportions mesurées sur les frames 726 et 1284 : tête plus haute, bras latéraux plus courts, pieds moins longs, bords francs et centre vertical réaligné. Le graphique a été élargi en hauteur pour correspondre à la carte de la source; les barres suivent leur ordre d’apparition et la courbe reprend ses cinq repères circulaires.
- Le raccord pixel → volume de 24,333 à 24,367 s a également été resynchronisé image par image; le logo de fin reste visible jusqu’à la dernière frame au lieu de s’effacer prématurément.
- Le terminal montre `Claude Code v2.1.289`, `Fable 5.5`, `~/acme/checkout` et « 45 passed ». Le sélecteur montre Fable 5.5, Opus 5.5, Sonnet 5.5 et Haiku 4.5. Les totaux du tableur sont 6 247, 6 661, 7 415 et 8 157.
- Le tableur aligne ses chiffres à droite; le navigateur vide conserve trois points de chargement; les fins de phrase et le mot-symbole se chevauchent par fondu plutôt que de laisser un écran vide.

## Relecture et éléments de preuve

- Les preuves v8 comparent la mascotte à 10 i/s sur 24,2–26,1 s (20 paires) et 42,2–45,4 s (33 paires), par mêmes indices de frame. Elles ne couvrent pas la nouvelle correction b8fd autour de 42,9–44,5 s. Pour b8fd, sept images appariées à des temps repères entre 42,90 et 44,50 s sont conservées sous `production/canvas-webcodecs/review-evidence/2026-10-09/v9-mascot-*.png`; elles ont confirmé le retour au pixel vers 44,1 s et le retrait du fantôme à 44,5 s, tout en révélant une entrée 3D trop précoce à 42,9 s et un carré final trop petit.
- Le centre de l’image a été contrôlé en grand sur dix secondes, de 47,7 à 57,7 s sur v8, avec 21 paires à 2 i/s. Cette passe a révélé le fondu de sortie prématuré du mot-symbole; il a été supprimé. La scène de fin n’a pas été touchée depuis v8, mais la passe n’a pas été regénérée sur b8fd; les différences typographiques restent visibles.
- Les preuves de cette passe sont dans `production/canvas-webcodecs/review-evidence/2026-10-09/`.
- Les porteurs d’attention codés par plan sont consignés dans `production/canvas-webcodecs/quality-review.md` : curseur de saisie, tracé et point du graphique, cartes qui respirent, réseau qui bouge, barres vocales, points de chargement, curseurs de terminal et JSON, bras de la mascotte, sélection du tableur, contrôles de diapositive, points de réflexion, cases de la grille, rayons et léger mouvement des slogans et du mot-symbole.

## Travail restant avant validation

1. Parcourir visuellement le fichier courant en continu, d’abord sans son; les planches et échantillons ne remplacent pas cette lecture.
2. Écouter la source et l’aperçu pour juger rythme, niveaux et appuis. Cette écoute n’a pas été réalisée; la bande-son n’est pas validée.
3. Réduire les écarts visuels restants : géométrie et proportions de la mascotte, détails des interfaces reconstruites, correspondance typographique et transitions objet-à-objet.
4. La comparaison complète à 10 i/s et la lecture continue portent encore sur des versions antérieures; produire ces contrôles sur le fichier b8fd avant toute validation. Recaler d’abord l’entrée 3D trop précoce à 42,9 s et la taille du carré orange.

Ne pas déclarer la vidéo terminée, ne pas produire de rendu final et ne pas importer cette version dans CapCut avant la fin des contrôles. L’ancien média provisoire reste dans le brouillon CapCut; il n’est pas remplacé par cette prévisualisation.
