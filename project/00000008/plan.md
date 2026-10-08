# Plan de production — dossier 00000008

## État

- **Statut :** refonte après l’échec qualitatif de la première composition (note donnée par l’utilisateur : 5/20).
- **Erreur comprise :** j’avais inventé une histoire de jardin / « Idea Fair » et rempli l’image de cartes d’interface. Cela ne correspondait pas à la vidéo source, dont les plans sont minimalistes et centrés sur un seul symbole ou objet.
- **Nouvelle direction :** reproduire honnêtement la cadence visuelle et le ton de la référence à partir de repères observables, en dessinant des formes SVG/CSS originales et en les animant dans HyperFrames.
- **Méthode :** HTML/CSS/SVG/GSAP locaux. Pas de génération directe d’image, pas d’images fixes générées pour les scènes, et pas de flux Google Flow. La consigne « 12 images par scène » ne s’applique pas à cette production, comme l’a précisé l’utilisateur.
- **Format conservé :** 16:9, 1920 × 1080, 30 i/s, 57,733 s; sept compositions avec six chevauchements de 12 images.

## Référence observée

- Fichier fourni : A calm product promo animation for Claude- a Fable 5.5 video.mp4.
- Métadonnées mesurées : H.264, 1280 × 720, 30 i/s, 57,733 s; audio AAC stéréo à 48 kHz.
- Une planche de douze échantillons répartis sur toute la vidéo est disponible dans production/reference-contact-sheet.jpg.
- Les observations directes et les limites d’analyse sont documentées dans production/source-review.md.
- Le contact sheet sert exclusivement à la comparaison. Il n’est pas intégré au montage et n’est pas un jeu d’images générées.
- L’audio source n’a pas encore été écouté; aucune équivalence sonore n’est revendiquée.

## Storyboard retenu

1. **0–8,27 s :** champ de saisie « hello » avec commandes discrètes; fondu vers un symbole radial orange centré.
2. **7,87–16,27 s :** capsule blanche arrondie, puis fenêtre blanche vide avec trois points colorés.
3. **15,87–24,53 s :** coche blanche dans un disque vert olive.
4. **24,13–33,07 s :** pointeur vers la capsule orange « Claude », puis fenêtre blanche vide.
5. **32,67–41,33 s :** symbole radial relié à huit pictogrammes pastel; il cède la place au petit personnage pixelisé.
6. **40,93–49,60 s :** personnage pixelisé centré, puis fond presque vide.
7. **49,20–57,73 s :** phrase serif finale, puis symbole radial orange et wordmark Claude.

Ces plages viennent du montage HyperFrames; les captures source espacées de cinq secondes ne donnent pas le découpage exact des plans.

## Réalisation et contrôle

- **Terminé :** audit du projet et du brouillon CapCut lié; comparaison de la première réalisation à la planche source.
- **Terminé :** remplacement de l’histoire inventée par les motifs visuels effectivement observés.
- **En cours :** composition des sept scènes en SVG/CSS/GSAP; contrôle de l’aperçu, des raccords et des textes.
- **À faire :** contrôle HyperFrames complet, rendu MP4, lecture visuelle de plusieurs repères du fichier rendu et corrections éventuelles.
- **À faire :** comparer l’audio source si un chemin local d’écoute/inspection est disponible, puis traiter le bed audio en conséquence.
- **À faire :** inscrire le rendu dans le brouillon CapCut lié via l’exporteur protégé du projet et vérifier le résultat.

## Intégrité

La nouvelle vidéo est une recréation animée, pas un export de la source. Les pictogrammes, le personnage et le symbole radial sont redessinés en SVG. Le contact sheet n’est jamais décrit comme une génération d’images. La qualité finale ne sera pas déclarée acquise avant inspection du MP4 exporté.

## Incident de précontrôle résolu

Le premier rendu protégé n’a pas lancé Chromium : le résolveur ne reconnaissait pas les libellés canoniques dans Info.md parce que la mise à jour de ce fichier avait supprimé les accents de code autour de projectId et draftId. J’ai restauré les libellés exacts. Le résolveur local retourne maintenant le dossier 00000008 et sa composition HyperFrames; le précontrôle protégé confirme l’identité Studio, la liaison CapCut, le navigateur local et FFmpeg.
