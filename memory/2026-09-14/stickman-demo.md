# Prototype stickman productivité — 2026-09-14

## Contexte

Création à la demande d’un prototype MP4 d’une minute pour évaluer une approche d’animation stickman automatique, sans abonnement ni outil IA local lourd. Le rendu a été réalisé dans le périmètre `/tools` avec Remotion, React et SVG.

## Symptôme observé

Le projet devait fournir un résultat cohérent avant de choisir la suite de la bibliothèque d’animations stickman.

## Cause confirmée

La machine HP ProBook 640 G5, avec Intel UHD 620, est adaptée à une animation vectorielle CPU simple mais pas à une génération vidéo IA locale régulière. Un rig SVG procédural permet de réutiliser le personnage et de calculer automatiquement les poses intermédiaires.

## Résolution

- Ajout de `remotion/StickmanDemoComposition.tsx` avec huit scènes, poses articulées, expressions, mouvements, transitions, éléments de décor et textes incrustés.
- Ajout de `remotion/stickman-index.tsx` comme entrée Remotion autonome.
- Ajout de `tools/render-stickman-demo.mjs` pour automatiser le bundle, le rendu 540×960, l’agrandissement FFmpeg et le contrôle du résultat.
- Ajout de `public/demos/stickman-productivite-60s.html` avec lecteur intégré, nom du prototype, étapes visibles et téléchargements MP4/manifeste.
- Sujet : « Le stickman qui voulait devenir productif ». L’histoire suit une journée complète et se termine par « Demain, je commence ».

## Prévention

Conserver le rendu vectoriel paramétrique et les données de scènes séparées du moteur. Générer les images intermédiaires à partir de poses clés, conserver un seul job CPU à la fois et publier chaque prototype depuis l’interface web avec son manifeste et son lien de téléchargement. Garder CapCut pour le montage final uniquement.

## Validation

- `pnpm exec tsc --noEmit` réussi.
- `node --check tools/render-stickman-demo.mjs` réussi.
- Rendu Remotion terminé sans erreur bloquante.
- FFprobe : MPEG-4, 1080×1920, 30 fps, durée exacte 60,000 s, sans piste audio.
- Huit images de contrôle extraites à 0, 8, 18, 27, 36, 45, 53 et 59 secondes ; continuité visuelle et textes lisibles.
- `http://localhost:3100/demos/stickman-productivite-60s.html` répond en HTTP 200 et expose le MP4 et le manifeste.

## Limites / risques

Le prototype est silencieux et utilise un codec MPEG-4 de secours, car l’encodeur local libx264 n’est pas disponible dans le binaire FFmpeg sélectionné. Les expressions sont stylisées et la chorégraphie démontre la méthode ; une production plus ambitieuse devra ajouter un vrai système d’actions, de cinématique inverse, d’anticipation et de synchronisation avec une voix validée.

