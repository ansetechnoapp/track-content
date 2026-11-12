# Studio Audio — disposition de Sources

Date : 12 novembre 2026  
État : implémentation terminée; revue visuelle post-build large et compacte effectuée sur fixtures synthétiques.

## Demande et état de référence

La demande porte sur la présentation de la zone **Audio → Sources** encadrée en rouge dans les deux captures fournies. Le cadre rouge est une annotation de la capture, pas un élément de l’interface.

Une capture live de la fenêtre Desktop a été prise après ouverture de l’onglet **Audio**, sans modifier le montage. Elle est conservée dans [baseline-audio-wide-live.png](baseline-audio-wide-live.png) : framebuffer egui 1920 × 1028 px, viewport 1920 × 1028 points, `pixels_per_point = 1`. Le projet et l’état visible correspondent aux captures de la demande : **Sources** est actif, **Tout 3** est sélectionné, aucune source n’est sélectionnée et la fenêtre de génération est fermée.

Le code propriétaire est `native/track-content-desktop/src/app/editing_studio_audio_ui/sources.rs` : `audio_sources_panel`, `render_voice_generator_button`, `audio_sources_list`, `sort_dropdown` et `clip_card`. La capture live et le code concordent sur les onglets **Sources / Repères / Skills / Bibliothèque**, le bouton **+ Générer une voix**, le champ **Rechercher…**, le tri, les filtres à compteurs et les trois cartes audio.

## Proposition

[proposal-audio-sources-layout.png](proposal-audio-sources-layout.png) est une composition raster déterministe à partir de la capture live. Les cartes et les filtres proviennent directement de cette capture; seules leur position et la barre de commandes ont été composées. Le rendu montre donc les libellés, fichiers, durées, gains, contrôles, projet et panneaux réellement visibles dans l’état de référence. L’image est une proposition, pas une capture de l’application modifiée.

Dans le mode large, le bouton, la recherche et le tri forment une seule barre horizontale : le bouton garde sa largeur actuelle à gauche, la recherche prend la largeur restante et **Tri : Nom** reste à droite. Le regroupement n’est activé que si `roomier_cards` est vrai et que la largeur locale du contenu atteint 520 points. En dessous, le bouton garde sa rangée et le champ reprend la largeur disponible après le tri. Les filtres restent sur la rangée suivante; un séparateur les distingue de la liste. Les cartes gardent leur format, leurs actions et leur ordre.

Dans le mode compact, le bouton reste sur sa rangée actuelle. Le champ de recherche utilise la largeur restante lorsqu’elle suffit et conserve une largeur minimale lisible. Aucun contrôle, libellé, état, fichier, donnée ou action n’est ajouté, supprimé ou renommé. Aucun mouvement n’est requis.

## Comparaison et critères d’acceptation

La proposition conserve les textes et valeurs visibles dans le code et la capture : **Tout 3**, **Voix 3**, **Musique 0**, **Effets 0**; trois voix off de **6.2 s**, **29.4 s** et **29.4 s**, chacune à **0.0 dB**, avec les contrôles d’écoute et d’action présents. Le filtre actif, l’absence de sélection audio, l’aperçu noir et la timeline restent ceux de la capture live. Le nom affiché sur les deux dernières cartes est identique dans la capture; la composition conserve cet état sans supposer que le doublon est une erreur.

La revue post-build confirme :

1. À 1920 × 1028, la barre combinée ne chevauche ni les onglets ni les contrôles; **Tri : Nom** reste à droite et la recherche prend l’espace disponible.
2. Les filtres et leurs compteurs restent sur une rangée dédiée, séparée visuellement des cartes.
3. Le bouton, le champ et le tri restent dans la zone défilante; le bouton garde son branchement vers la fenêtre de génération existante.
4. Les trois cartes restent sur une rangée, avec noms, durées, gains, audition et menu visibles.
5. À 980 × 780, la disposition compacte conserve le bouton sur sa rangée et donne au champ la largeur disponible après le tri.

## Implémentation et revue post-build

`sources.rs::audio_sources_panel` regroupe le bouton, la recherche et le tri lorsque `roomier_cards` est actif et que la largeur locale atteint 520 points. Le champ garde une largeur minimale de 72 points, utilise un identifiant stable et s’étend dans l’espace restant. En dessous du seuil et dans la disposition compacte, le bouton reste sur sa rangée et le champ s’élargit après le tri. Une séparation distingue les filtres de la liste. Le bouton reste dans la même zone défilante qu’avant.

Une fixture `audio-sources` limitée aux diagnostics crée trois voix synthétiques dans le profil temporaire afin de capturer la liste non vide; elle ne lit ni n’écrit le montage utilisateur. Le build diagnostique `0ab7163e417cb021cd65ba3f35a42958762114393e8bf9ba65dc0b16f26cc988` a compilé avec l’exécutable SHA-256 `37c6e26f9a34d258da7b3ab41822ac288770a83e57e09aa08185ad6bf2d45b6a`.

Les captures examinées sont [la disposition large 1920 × 1028](postbuild-audio-sources-wide-1920x1028-final/editing-studio-audio.png) et [la disposition compacte 980 × 780](postbuild-audio-sources-compact-980x780-final/editing-studio-audio-compact.png). Leurs manifestes indiquent `fixtureRevisionUnchanged: true`, `visualInspectionComplete: true`, `actionParityTested: false` et `releasePackageTested: false`. Le bundle diagnostique reste en staging et n’a pas été activé dans la fenêtre live. Aucun test automatisé n’a été lancé.

Le focus clavier, l’ouverture du menu de tri, l’audition, le menu d’une carte et le clic sur le bouton de génération n’ont pas été vérifiés par interaction native.
