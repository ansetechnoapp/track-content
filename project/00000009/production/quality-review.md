# Contrôle qualité — Une minute pour commencer

## Statut du livrable

Le master v3 a été rendu le 18 octobre 2026, puis rejeté artistiquement par l’utilisateur dans la conversation : il juge seul le B-roll réussi. Le travail de composition et d’animation reste ouvert. La réussite des contrôles techniques et l’approbation antérieure de la planche ne valent pas approbation du MP4. Les sections v1/v2 ci-dessous conservent leur historique.

## Master v3 — retour utilisateur du 18 octobre 2026

- Fichier concerné : [`d071e4d3-cb83-4730-b6ed-e3256536373d-final.mp4`](./canvas-webcodecs/renders/d071e4d3-cb83-4730-b6ed-e3256536373d-final.mp4), 60 s, 1080 × 1920, 30 i/s, 1 800 images, H.264 BT.709 et AAC stéréo 48 kHz. SHA-256 vérifié pendant le rendu : `8842583eb8bc728f3583a78846f4e6502de52278eb186c6b85e10bb945d07990`.
- Aperçu préalable : `2b65ad86-aa70-445c-bf31-009f2605ef08-preview.mp4`, 540 × 960, 60 s. Les contrôles réalisés étaient techniques et fondés sur des planches contact, des paires d’images et des détails isolés. Une lecture intégrale à vitesse réelle et une écoute subjective du MP4 n’ont pas été effectuées; les mesures de niveau audio ne remplacent pas cette écoute.
- Retour reçu : l’utilisateur apprécie l’acquisition autonome des B-rolls, mais rejette la pauvreté de la composition. Il demande une animation conçue seconde par seconde, une combinaison de matières et de techniques, des transitions animées et une synchronisation image/son qui maintiennent l’attention sur toute la durée.
- Diagnostic confirmé dans [composition-v3.mjs](./revision-v3/composition-v3.mjs) : un titre apparaît au début de chacun des cinq segments et s’efface après environ 5,5 s; les autres couches sont les plans filmés, leur léger mouvement de caméra, l’étalonnage et une barre de progression. Le mouvement intrinsèque des clips et du compteur a été accepté à tort comme preuve d’une animation composée suffisante.
- À préserver comme matière de reprise : les trois B-rolls et leurs informations de provenance, ainsi que les décisions de narration déjà approuvées. Le nouveau découpage doit suivre le [contrat permanent](../../../memory/agents/03-video-capcut-medias.md#animation-composée-seconde-par-seconde) avec la méthode [Chorégraphie](../../../.agents/skills/motion-design/references/choregraphie.md#2-organiser-les-beats), puis être revu sur le média réellement rendu.
- Cette intervention corrige les consignes, la méthode et le statut documentaire. Elle ne contient aucune preuve d’une animation corrigée; la v3 reste à reprendre.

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

## Refonte v4 — proposition du 18 octobre 2026

12 scènes, partition seconde par seconde et sons graphiques préparés. Planche Studio révision 20 déposée et observée; validation humaine encore absente au dépôt. Aucun MP4 v4 livré. [Observations et limites](./revision-v4/review/observations.md), [planche contact](./revision-v4/review/contact-sheet.png), [reçu Studio](./revision-v4/studio-review.json.studio-receipt.json).

### Master v4 encodé après validation humaine

Planche 20 approuvée. [Master v4](./canvas-webcodecs/renders/7eb3358a-8979-47b1-90d8-09704f5fd1bb-final.mp4), 60 s, 1080×1920, 30 FPS; SHA-256 7fac034cdb249d822000593a18e2a13e72d4ed957798f86e212d445040513d08. Décodage intégral réussi; 60 images extraites inspectées. Revue intégrale avec écoute non attestée. [Rapport](./revision-v4/review/final-render-report.json).
