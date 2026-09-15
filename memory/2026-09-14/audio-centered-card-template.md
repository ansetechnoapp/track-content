# Template audio et cartes centrées — 14 septembre 2026

## Contexte

Le prototype validé avec une narration, des cartes visuelles centrées et un fond image/vidéo devait devenir une recette réutilisable dans `/tools`. Le besoin inclut un basculement vertical 9:16 / paysage 16:9, sans abonnement ni génération vidéo IA locale.

## Symptôme observé

Le catalogue classait les recettes selon leur sujet ou leur animation, mais aucune catégorie ne décrivait précisément la chaîne audio → texte → carte centrale → fond image/vidéo → MP4. Le brouillon Template Video était également limité au format 9:16 et à l’import d’images.

## Cause confirmée

La preuve repose sur une chaîne spécialisée : audio local, repères Whisper.cpp optionnels, normalisation d’images, Remotion pour les cartes, FFmpeg pour l’encodage et FFprobe pour le contrôle. Cette combinaison justifie une catégorie dédiée `audio-card-pipeline`, sous la famille visuelle des chaînes multi-outils.

## Résolution

- Ajout de la recette `audio-centered-cards` et de la catégorie « Audio & cartes animées » dans `app/domain/motion-template-catalog.ts`.
- Ajout du pipeline sérialisable Audacity → Whisper.cpp → ImageMagick → Remotion → FFmpeg → FFprobe.
- Ajout des formats `9:16` et `16:9` dans le brouillon, le manifeste, la prévisualisation et le service de rendu.
- Ajout d’un fond image-série ou vidéo locale courte, avec validation de projet et limite actuelle de 10 Mo par média importé.
- Ajout de l’audio local comme piste AAC dans la composition Remotion.
- Ajout des contrôles dans `/tools` et des contrats de régression ciblés.

## Prévention

Le format, le mode de fond, les identifiants de médias et leurs métadonnées restent sérialisés dans le brouillon Redux sans stocker de `File`, `Blob` ou URL temporaire. Le service vérifie le projet, les images, la vidéo de fond et l’audio avant chaque rendu. La génération locale reste limitée aux animations 2D et au compositing : aucune génération vidéo IA n’est lancée sur cette machine sans GPU dédié.

## Validation

- TypeScript : `pnpm exec tsc --noEmit` réussi.
- Contrats Motion : 13/13 tests ciblés réussis.
- Rendu réel image-série : 540×960, 30 fps, H.264 + AAC, 16 s.
- Rendu réel paysage : 960×540, 30 fps, H.264 + AAC, 16 s.
- Rendu réel vidéo de fond : 540×960, 30 fps, H.264 + AAC, 5 s.
- Preuves locales : `public/demos/template-audio-cartes-centrees-9x16.mp4`, `public/demos/template-audio-cartes-centrees-16x9.mp4` et `public/demos/template-audio-cartes-centrees-fond-video.mp4`.

## Limites / risques

La première recette répartit encore les scènes à partir de l’ordre des cartes et de la durée du brouillon. Whisper.cpp est exposé comme module de repères temporels dans la chaîne, mais la transcription mot à mot automatique n’est pas encore connectée à l’éditeur Template Video. Les vidéos de fond doivent rester courtes ou être préparées en proxy sous 10 Mo pour l’import local actuel.

## Audit senior / corrections — 14 septembre 2026

L’audit a confirmé trois incohérences : le préflight utilisait toujours les seuils et le ratio 9:16 en sortie 16:9, le fond vidéo n’était pas explicitement bouclé par Remotion, et le serveur acceptait des médias que le navigateur ne garantit pas de lire dans ce parcours. Le texte commercial indiquait également que la longueur des textes pilotait le timing alors que cette version répartit les cartes selon leur ordre et la durée du projet.

Corrections appliquées : seuils source et contrôle de recadrage calculés selon le format choisi ; fond vidéo bouclé par une boucle Remotion déterministe basée sur la durée détectée à l’import ; import et validation limités à MP4/WebM pour la vidéo, avec M4A ajouté pour l’audio ; audio et au moins un texte de carte obligatoires côté interface et côté serveur ; service de rendu aligné avec le mode fond vidéo sans images.

Validation de l’audit : typecheck, contrats Motion 14/14, test paysage 16:9, lint ciblé, build complet réussi, et rendu réel de contrôle `public/demos/template-audio-cartes-centrees-fond-video-boucle.mp4` en 540×960, 10,048 s, H.264 + AAC. Le fond source de 5 s a été rendu sur 10 s ; deux images extraites à 1 s et 6 s confirment que la carte reste centrée et que le fond continue après le premier cycle.
