# Production vidéo — projet 00000009

## Correction après retour utilisateur — 2026-10-09

- Le retour de l’utilisateur dans `project/00000009/users.md` rejette le master v1 comme livrable : l’image est dominée par le texte, et la narration parlée dure 42,89 s pour une vidéo de 60 s. Même si les flux audio et vidéo du MP4 ont chacun une durée technique de 60 s, le flux audio contient environ 17,11 s de silence après la voix.
- Cause racine : le contrôle s’est arrêté à la durée du flux MP4, sans mesurer le dernier échantillon de parole. La décision de prolonger jusqu’à 60 s par une conclusion visuelle a répondu au choix antérieur de l’utilisateur, mais elle ne satisfait pas sa correction actuelle. Cette approbation antérieure ne rend pas le v1 acceptable après le nouveau retour.
- L’utilisateur demande que chaque passage soit porté par une image, une vidéo ou une illustration signifiante, avec le texte en appui, et souhaite des médias réels libres de droit quand ils sont accessibles. Le précontrôle Sites Pexels/Pixabay est bloqué par l’absence de clé API; `projects list` signale aussi que la synchronisation de la bibliothèque Desktop est non vérifiée parce que `runtime/node.exe` manque. Aucun contournement ou téléchargement libre n’est autorisé par les règles du projet.
- Le texte v2 raccourci de 185 mots et l’audio Edge TTS Vivienne `f02c0065-d0b5-4509-9773-3eb316ad0f4f` sont approuvés. Le MP3 dure 59,640 s et le dernier repère se termine à 59,376 s. Les repères couvrent 183/185 mots, donc le SRT partiel n’est pas utilisable. Les transitions sont calées sur les fins audibles de paragraphes à 14,375 s, 27,746 s, 38,909 s et 49,755 s.
- Le master v2 a été rendu : `project/00000009/production/canvas-webcodecs/renders/8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4`, H.264/AAC, 1080 × 1920, 30 i/s, 1 800 images, 60,000 s. Taille 40 693 671 octets; SHA-256 `e6132c02e44e06226e8d50c4f5d35800835a853e153a30af87bcee84f6c2a919`. FFprobe et le décodage intégral FFmpeg ont réussi.
- La planche finale `project/00000009/production/revision-v2-final-contact-sheet.jpg` a été examinée. Le plan du carnet a été recomposé après le premier aperçu pour remplir le cadre avec la main qui écrit, le carnet, une tasse et le soulier.
- Ce MP4 est le master local Canvas/WebCodecs, pas un export CapCut natif. Le brouillon CapCut contient encore le clip v1; le master v2 n’y a pas été inséré. Le moteur d’export natif est désactivé et un audit signale des divergences de titre/dossier et de statut CapCut/Desktop. Ne pas modifier l’identité pour contourner ces gardes.
- L’audit `pnpm run project:registry-audit` exécuté le 2026-10-09 échoue sur le nom de dossier CapCut et le statut/blocage SQLite Desktop du projet. Identités inchangées; la divergence doit être résolue par les parcours autorisés avant toute mutation de projet.

## Résultat historique v1

- L’utilisateur a demandé la vidéo complète dans `project/00000009`, a explicitement approuvé le texte et la voix, puis a choisi de conserver l’audio de 42,89 s et de compléter jusqu’à 60 s par une conclusion visuelle animée.
- Vidéo : `Une minute pour commencer`. Script et voix Vivienne approuvés; artefact vocal `2e358b50-8e04-42aa-8a69-9c8f3063f74f`. Les repères sont partiels (134/136 mots); ils servent à placer les graphiques, jamais à fabriquer un SRT.
- Une composition Canvas 2D + WebCodecs originale a produit un master H.264/AAC de 60,000 s, 1 800 images, 1080 × 1920, 30 i/s. Taille : 42 310 329 octets. SHA-256 : `d70ea34b83763ab30c828e91db64dcce99db29892650a64e384303a2ba56cac7`.
- L’export complet est décodable selon le rapport de rendu. Une planche contact finale à 3 s et des captures isolées ont été examinées; aucune lecture subjective intégrale vidéo ou écoute intégrale du master n’a été effectuée. L’approbation utilisateur porte sur la source audio.
- L’entrée officielle `capcut.production-export` a importé le master comme un clip unique avec audio intégré dans le brouillon `94D1C057-99FA-46FE-BF50-E5D052FBC705`, piste `track-df6b059c3848a32d`. Le rapport confirme que les miroirs de timeline sont synchronisés et les pistes/segments préexistants préservés.
- Ce MP4 est le master Canvas, pas un export natif CapCut. `nativeExactEngineReady()` vaut `false`; l’exporteur refuse le repli FFmpeg approximatif. Les deux lancements UI ont échoué à exposer une fenêtre CapCut cible. Aucun contournement ou export natif n’a eu lieu.
- L’audit final `pnpm run project:registry-audit` a échoué : le nom de dossier CapCut observé est `Une-minute-pour-commencer-1791541241422-830e728c` au lieu du titre humain indiqué dans `Info.md`; le statut SQLite Desktop diffère également de l’inventaire CapCut sans motif de blocage. Aucun identifiant ni brouillon n’a été modifié pour masquer ces écarts.

## Décisions et incidents utiles

- Le format vertical 9:16 (1080 × 1920) a été utilisé provisoirement parce que le brief ne donne ni canal ni destination. Les faire confirmer avant une éventuelle nouvelle sortie.
- Le connecteur Sites de recherche Pexels/Pixabay n’était pas exposé; aucune recherche de stock n’est déclarée et aucun média externe n’a été utilisé. Les visuels sont des tracés, formes et textes originaux Canvas.
- Un premier rendu s’est arrêté avant l’encodage : les chemins du manifeste étaient interprétés depuis la racine du projet. Après correction de leur préfixe, le rendu final a passé le décodage complet.
- Les premières passes utilisaient des frontières de silence trop larges. Les cartes ont ensuite été recalées à l’aide des repères vocaux disponibles; un chevauchement de titre vers 48 s et la position du point sur le badge final ont aussi été corrigés.
- La réduction de la planche contact donnait à tort l’impression d’une image vide vers 36 s; la capture isolée confirmait la carte « 60 secondes ».

## Fichiers canoniques

- Master livré : `project/00000009/production/canvas-webcodecs/renders/8c267d0b-b3f5-4544-bfaa-f8d671604354-final.mp4`.
- Preuve visuelle v2 : `project/00000009/production/revision-v2-final-contact-sheet.jpg`.
- Détails de revue : `project/00000009/production/quality-review.md`.
- Storyboard v2 : `project/00000009/production/revision-v2/storyboard-v2-proposed.md`.
- Master v1 historique : `project/00000009/production/canvas-webcodecs/renders/2d69cffb-82ab-4884-a090-a61b1998784e-final.mp4`.
- `Info.md`, `plan.md` et `Prompts.md` ont été mis à jour; `users.md` reste intact. L’identité du projet n’a pas été modifiée.
- L’audit a confirmé le décompte 9 projets dans `project/`, Index, Desktop et Studio/D1; seulement les écarts CapCut/SQLite liés au projet 00000009 restent à résoudre.
