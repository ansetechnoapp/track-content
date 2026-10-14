# Contrôle qualité — Une minute pour commencer

## Statut du livrable

Le master v2 est rendu et contrôlé. Le master v1 reste conservé comme historique, mais il ne répondait pas au retour de l’utilisateur : la voix parlée s’arrêtait après 42,89 s dans une vidéo de 60 s et les visuels reposaient trop sur le texte.

## Master v2

- Fichier prêt : [`8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4`](./canvas-webcodecs/renders/8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4).
- Durée conteneur : 60,000 s; vidéo : 1 800 images à 30 i/s (59,9994 s selon FFprobe).
- Image : 1080 × 1920, H.264 High, BT.709 limité. Audio : AAC stéréo, 48 kHz, 60,000 s.
- Taille : 40 693 671 octets. SHA-256 : `e6132c02e44e06226e8d50c4f5d35800835a853e153a30af87bcee84f6c2a919`.
- Narration source : [MP3 Vivienne approuvé](./revision-v2/narration-v2-shortened-approved.mp3), SHA-256 `bf6150172d79cf360a952ebe786195241de09d1cafcd83753c2b0646b329b157`. Le MP3 dure 59,640 s; le MP4 garde une queue de 0,360 s jusqu’à 60 s.
- Composition : [composition-v2.mjs](./revision-v2/composition-v2.mjs), calée sur l’audio approuvé; manifeste : [manifest-v2.json](./revision-v2/manifest-v2.json).
- Rapport du moteur : `C:\Users\kevin\.track-content\TrackContent\Desktop\artifacts\canvas-webcodecs\25a5310c23d36d3a7131977e\8c267d0b-b3f5-4544-bfaa-f8d671604354-final.json`.

## Synchronisation et contenu

- Le texte raccourci de 185 mots et la narration complète Vivienne ont été approuvés explicitement par l’utilisateur.
- Le dernier repère vocal se termine à 59,376 s. Les transitions des cinq scènes suivent les fins de paragraphe à 14,375 s, 27,746 s, 38,909 s et 49,755 s, avec des fondus de 0,5 s.
- Edge a produit 183 repères WordBoundary pour 185 mots. Aucun SRT incomplet n’est utilisé comme sous-titres.
- Les scènes dessinées montrent une personne devant sa tâche, un carnet et une main qui écrit, une respiration, un calendrier et un départ à pied. Le plan du carnet a été agrandi et recomposé après la première prévisualisation, qui laissait trop d’espace vide.
- Aucun média externe, stock, musique ou sous-titre n’a été ajouté. Les visuels sont des illustrations Canvas originales, pas des photos ou vidéos réelles.

## Vérifications effectuées

- Le moteur a terminé les 1 800 images, créé l’audio AAC stéréo 48 kHz et fourni le rapport avec le SHA-256 du MP4.
- FFprobe confirme les codecs, dimensions, cadence, nombre d’images et durées ci-dessus; le SHA-256 a été recalculé sur le fichier livré et correspond au rapport.
- Décodage complet FFmpeg réussi (`-xerror`).
- La planche finale [revision-v2-final-contact-sheet.jpg](./revision-v2-final-contact-sheet.jpg) a été examinée; elle contient 12 échantillons de 0 à 55 s, espacés de 5 s. La scène du carnet est pleine page et les illustrations restent lisibles dans les autres scènes.
- La validation porte sur les échantillons visuels et les mesures techniques; il n’y a pas eu de lecture subjective continue de toute la vidéo ni d’écoute humaine intégrale du MP4 réencodé. L’utilisateur a écouté et approuvé le MP3 source exact utilisé pour le master.

## CapCut et portée de l’export

- Le fichier livré est un master MP4 local rendu avec Canvas 2D + WebCodecs; ce n’est pas un export MP4 natif de CapCut.
- Le brouillon CapCut lié contient encore le clip historique v1. Le master v2 n’a pas été inséré dans le brouillon : le moteur d’export natif exact est désactivé, et l’audit de liaison relève un écart entre le titre attendu et le nom de dossier CapCut ainsi qu’entre les statuts CapCut/Desktop. Aucun identifiant ni brouillon n’a été modifié pour contourner ces écarts.
- Le format 9:16 est resté le choix provisoire faute de canal ou destination précisés.

## Historique v1

- Master : [`2d69cffb-82ab-4884-a090-a61b1998784e-final.mp4`](./canvas-webcodecs/renders/2d69cffb-82ab-4884-a090-a61b1998784e-final.mp4), 60 s, 1080 × 1920, 30 i/s, H.264/AAC. Il demeure archivé et n’est pas le livrable demandé.
- Le clip v1 avait été importé dans la piste CapCut `Track Content · Une minute pour commencer`; il n’a pas été remplacé par le master v2.

## Révision v3 en revue dans le Studio — 13 octobre 2026

- Nouvelle direction : trois plans Pexels verticaux de cottonbro studio, même personnage et même pièce. Les durées contrôlées sont 11,4 s, 38,6 s et 33,88 s; dimensions 1440 × 2732, H.264, 25 i/s. Métadonnées et empreintes dans [`revision-v3/review/report.json`](./revision-v3/review/report.json); provenance/licence dans [`revision-v3/media-acquisition.json`](./revision-v3/media-acquisition.json).
- La voix approuvée de 59,64 s est inchangée. Les cinq repères de titre suivent les fins de paragraphes à 14,375 s, 27,746 s, 38,909 s et 49,755 s. Voir [`storyboard v3`](./revision-v3/storyboard.md).
- La composition Canvas/WebCodecs et le manifeste sont présents sous `revision-v3/`. Les cinq PNG exacts à 2 s, 16 s, 29 s, 41 s et 52 s ont été produits dans une iframe temporaire de la WebView2 du logiciel et examinés. Ils sont déposés par scène dans le Studio, avec intention, choix visuels et mouvement. Le cinquième plan montre le retour dans la pièce avec une tasse; sa description de revue a été ajustée à cette image réelle.
- Les trois MP4 source ont été indexés par le moteur natif : 285, 965 et 847 images à 25 i/s. Les masters v1 et v2 sont deux versions d’un même rendu de bibliothèque : 1 800 images chacun, 60 s. Le lecteur WebView2 a chargé le master v2 avec `readyState:4`, 1080 × 1920 et une durée de 60 s. Les [captures live](./revision-v3/review/studio-frame-live.png), [pixels du lecteur intégré](./revision-v3/review/studio-video-player-live.png), [reçu](./revision-v3/studio-review.json.studio-receipt.json) et [identifiants vérifiés](./revision-v3/review/studio-live-verification.json) sont conservés.
- L’ancien refus de préparation par conversation est corrigé dans le registre selon la demande utilisateur de déposer les travaux dans le Studio. La préparation et le dépôt sont autorisés; la validation de la planche reste humaine. Aucun MP4 v3 n’a été encodé et CapCut n’a pas été touché.
