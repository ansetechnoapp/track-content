# Atelier Audio — cartes de sources et séparation des panneaux

Date : 10 novembre 2026  
État : implémentation dans le worktree; build et capture post-build en attente. L’identité du build de la capture utilisateur n’est pas vérifiée.

## Référence et comparaison avec le code

`reference-user.png` est la capture fournie avec la demande : Studio de montage → Audio, projet « L’énigme de Chevaline », 1919 × 1025 pixels. Le SHA-256 de la pièce jointe est `2F89C69540C6A50EC95EDFFA88EF348B5B70B399839255634E21E75B7B2AE2E3`. Le facteur d’échelle, le DPI et l’identité du binaire ne sont pas connus. La capture montre trois sources audio, l’aperçu central et les sections de l’Inspecteur.

Le code propriétaire est `native/track-content-desktop/src/app/editing_studio_audio_ui.rs::audio_workbench_full` et `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs::{audio_sources_panel, clip_card}`.

La capture et le code concordent sur le contenu visible : onglets Sources / Repères / Skills / Bibliothèque, bouton TTS, recherche, tri, filtres Tout 3 / Voix 3 / Musique 0 / Effets 0, puis, par source, aperçu d’onde, type, nom, durée, gain, audition et menu d’actions. Les trois lignes visibles sont « Voix off narration.mp3 » (6.2 s), « voicebooking-guy-partition-a.wav » (29.4 s) et « voicebooking-lucile-partition-b.wav » (32.9 s); les trois gains sont 0.0 dB et aucune source n’est sélectionnée. L’Inspecteur montre ses messages d’état sans clip sélectionné. Le code les présente sur une rangée dans une carte, avec une marge interne de 6 × 4 points et 3 points entre les cartes. Le corps des trois panneaux du mode bureau utilise actuellement des rectangles adjacents; les deux poignées de redimensionnement occupent 8 points.

La capture utilisateur donne l’état visuel actuel et le code confirme les contrôles, mais le binaire correspondant n’a pas pu être identifié ni recapturé dans cette session. Une capture diagnostique antérieure n’avait pas les cartes audio et ne sert pas de preuve pour leur rendu.

## Proposition pré-code et implémentation

La maquette [mockup-provisional.png](mockup-provisional.png) conserve la capture et ses données. Elle retire les annotations rouges et jaunes et ne retouche que les trois cartes et les séparations des colonnes. C’est une composition raster à l’échelle de la capture en pixels, pas un rendu egui mesuré en points; le DPI de la capture n’étant pas connu, le retrait visible est indicatif.

- Mode bureau uniquement (`audio_workbench_full`, largeur disponible d’au moins 1000 points) : inset horizontal de 6 points sur les panneaux Sources, Aperçu et Inspecteur, sans changer la largeur des slots ni la position des poignées. La poignée de 8 points demeure au centre d’une séparation visuelle d’environ 20 points.
- Cartes : marge interne de 10 points horizontalement et 6 verticalement; espacement vertical de 6 points au lieu de 3. Le badge, le nom, la durée, le gain, le bouton d’audition et le menu restent sur la même rangée et gardent leur comportement. Le nom continue d’utiliser la troncature existante si la largeur l’exige.
- Pas d’animation, de nouvelle action, de nouvel état ou de changement de données. Le mode compact et les panneaux de la timeline restent hors périmètre.

La proposition ajoute de l’air autour des cartes et entre les surfaces tout en gardant leur alignement et la densité utile à l’écran. Le compromis est une hauteur de carte légèrement supérieure; les trois sources restent visibles dans l’exemple.

Le code reprend cette proposition dans `editing_studio_audio_ui.rs::audio_workbench_full` : les trois surfaces se contractent de 6 points de chaque côté, tandis que le curseur du parent avance toujours selon les slots d’origine. Les poignées de 8 points et leurs identifiants restent donc en place. Le panneau Sources reçoit une largeur de contenu réduite de 18 points pour compenser sa marge de frame de 8 points et son trait de 1 point par côté; l’Inspecteur reçoit la largeur réelle de son rectangle réduit. La zone de prévisualisation retournée est intersectée avec son nouveau rectangle. Le mode compact transmet `roomier_cards = false` et conserve la marge et l’espacement précédents.

Dans `editing_studio_audio_ui/sources.rs::clip_card`, la marge passe de 6 × 4 à 10 × 6 points et l’espace entre les cartes de 3 à 6 points. Les contrôles de la carte, le clic de sélection et le traitement des noms restent inchangés.

## Revue de contenu et points d’acceptation

La comparaison de `mockup-provisional.png` avec le code et la capture a été faite avant l’implémentation. Les mêmes trois noms, durées, gains, contrôles, aperçu et sections de l’Inspecteur sont conservés. La maquette n’ajoute ni n’efface de fonction. Les icônes rasterisées sont une approximation visuelle des boutons egui; elles ne prouvent pas leurs interactions.

Après implémentation, vérifier que :

1. **Code relu :** les cartes ont un retrait intérieur accru et 6 points entre elles; menus, audition et sélection réutilisent les widgets existants.
2. **Code relu :** les trois rectangles de panneaux sont réduits horizontalement; le curseur parent avance selon les rectangles initiaux et les poignées conservent leurs dimensions et identifiants.
3. **À vérifier dans la capture post-build :** rognage des cartes, actions, sélection et aperçu à 1919 × 1025. Le mode compact n’a pas été modifié par le changement de mise en page.

`git diff --check` est propre sur les fichiers concernés. `rustfmt --check` signale aussi des différences de formatage dans le reste des deux fichiers UI; seuls les blocs de cette correction ont été inspectés, sans reformatage global. Aucun test n’a été exécuté.

La tentative de build diagnostique s’est arrêtée avant la compilation de cette mise en page, car `src/app.rs` référençait l’ancien `voice_tts_editor_ui.rs` absent du répertoire de travail. Le 10 novembre 2026, l’utilisateur a demandé le retrait définitif de l’écran Voix; ce fichier et sa référence ont été supprimés, tandis que les fonctions TTS individuelles du Studio sont dans `app/voice_tts.rs`. Aucun build post-modification n’a été lancé; la capture post-build et la revue de fidélité restent à faire, et le mockup reste provisoire.
