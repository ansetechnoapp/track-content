# Montage vidéo — parcours OpenToonz dans Médias

## Objectif

Ajouter une option repérable dans **Montage vidéo → Médias** pour passer de la scène OpenToonz enregistrée à un clip animé utilisable dans la composition. Le rig, les poses et les dessins alternatifs restent préparés dans OpenToonz. Track Content Desktop garde les actions de précontrôle et de rendu soumises au gestionnaire de scripts et à sa confirmation Desktop.

## État de référence et preuves

- Capture live de l’application ouverte le 5 novembre 2026 : [Montage vidéo — onglet Séquences](baseline/montage-video-sequences.png), 1920 × 1028. L’écran montre le projet actif, son aperçu, l’inspecteur et la timeline.
- Le bac gauche est partagé entre **Séquences**, **Médias** et **Bibliothèque**. La capture live avait **Séquences** actif. Le comportement de **Médias** a été confronté au code de `composition_workspace_panel` et `composition_assets_panel_ui` dans `native/track-content-desktop/src/app/editing_studio_composition_ui.rs` : titre **MÉDIAS DE LA COMPOSITION**, menu d’import, puis sources du montage.
- Le modèle d’import dans `native/track-content-desktop/src/editing_studio/workspace/composition_editor.rs::build_imported_asset_composition` ajoute déjà un `VideoClip` à la piste après l’import. La cadence vient de l’actif vidéo. Avant cette modification, l’import vidéo n’acceptait que MP4/H.264.
- La maquette utilise la capture live comme fond, active visuellement **Médias** et remplace seulement le contenu du bac gauche. Les deux vignettes sous **SOURCES DU PROJET** sont des exemples illustratifs; elles ne viennent pas du projet de la capture.

## Maquette pré-code

![Proposition OpenToonz dans le panneau Médias](mockup/open-toonz-media-panel-composite.png)

Le bloc **Animation de personnage · OpenToonz** regroupe les trois actions dans le panneau déjà consacré aux sources : **Précontrôler la scène**, **Rendre** et **Importer le rendu WebM**. L’import utilise le sélecteur vidéo existant et insère le résultat comme un clip unique. Le contrôle d’approbation du gestionnaire reste la dernière étape avant tout rendu.

Le parcours est maintenant implémenté autour d’un WebM VP9 avec alpha, assemblé à partir des PNG validés du rendu OpenToonz. Il réutilise le modèle de clip vidéo existant et évite de transformer la séquence en image fixe. Le lecteur reconnaît `video/webm`; l’import WebM est limité au VP9 déclaré avec alpha et sans piste son, tandis que le contrat MP4 H.264 reste disponible. L’alpha compose le personnage sur les autres pistes; le canevas final de la composition reste opaque.

## Décisions d’interface

- Conserver les onglets existants, le menu **+ Importer** et les cartes des sources.
- Placer le parcours OpenToonz avant la liste des médias pour qu’il reste visible quand la composition contient déjà des sources.
- **Précontrôler** ouvre l’action `opentoonz.preflight`; **Rendre** ouvre `opentoonz.render`. Les paramètres et l’approbation passent par le gestionnaire natif existant. Si le rendu est demandé sans préflight valable pour le même projet et manifeste, le Studio sélectionne automatiquement le préflight.
- **Importer le rendu WebM** ouvre un sélecteur limité au WebM OpenToonz. L’import ajoute l’actif et un clip au curseur sur une nouvelle piste nommée **Personnage**, au-dessus des pistes existantes.
- Le précontrôle exige le canal alpha dans le manifeste ainsi que FFmpeg, FFprobe, VP9 `yuva420p` et le filtre de décodage alpha. Le rendu garde les PNG et assemble un WebM à la cadence déclarée (1–60 i/s); sa durée est `frameCount / cadence`. `frameRange.step` saute des dessins et raccourcit le plan à cadence identique. Pour garder approximativement la durée source, diviser la cadence source par le pas. FFprobe contrôle cadence, dimensions et nombre d’images, puis FFmpeg vérifie le décodage alpha.
- Limite assumée : le clic sur le précontrôle/rendu ouvre le module Scripts natif pour réutiliser le contrôle d’approbation. L’utilisateur revient au Studio pour choisir le fichier WebM produit. Le contrôle confirme un canal alpha décodable mais ne juge pas si le fond visible de la scène est transparent.

## Points d’acceptation

1. Le bloc est présent seulement dans le panneau **Médias** de Montage vidéo, avec des libellés compréhensibles et aucun changement aux autres onglets.
2. Les deux actions ouvrent le module Scripts avec l’action OpenToonz correspondante sélectionnée.
3. Le runner produit la séquence PNG conservée et un WebM VP9; dimensions, cadence, nombre d’images et décodage du canal alpha sont vérifiés avant le rapport `completed`.
4. L’import du WebM crée un actif vidéo et un unique clip de timeline sur une nouvelle piste supérieure. Le code du preview utilise le lecteur vidéo de la composition; l’aperçu alpha dans le bundle livré reste à observer.
5. Une source MP4/H.264 existante garde son filtre et son import d’origine.

La capture live de référence montre **Séquences**, pas **Médias**. La revue post-build utilise deux captures diagnostiques synthétiques : [Médias à 1920 × 1028](postbuild/diagnostic-open-toonz-media-corrected/editing-studio-montage-video.png) et [Médias à 1280 × 820](postbuild/diagnostic-open-toonz-media-compact/editing-studio-montage-video.png). La carte est visible dans les deux largeurs; à 1280 px, l’Inspecteur global est partiellement hors cadre sans recouvrir la carte. La capture initiale [avant correction](postbuild/diagnostic-open-toonz-media/editing-studio-montage-video.png) a révélé une condition d’affichage inversée, corrigée et compilée dans le bundle diagnostique `286be8a363402c62c403b76f70745d5160ad5a0ec2a2d51a81f14cfebb2e240f` (SHA-256 de l’exécutable `33d3b2bd928c19e2c50c64b8cef1f10e5d930063ee9a3bec6b128554b88c66a1`). Ces fixtures vérifient le framebuffer, pas les interactions réelles ni l’aperçu WebM alpha. La fenêtre du Studio déjà ouverte n’a pas été remplacée ou relancée. La transparence visuelle reste à vérifier sur un rendu réel.
