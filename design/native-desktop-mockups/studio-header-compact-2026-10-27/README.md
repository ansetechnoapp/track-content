# Studio de montage — en-tête compact — 27 octobre 2026

## Intention et périmètre

Réduire la hauteur du bandeau entouré en jaune dans la capture utilisateur. L’écran reste **Studio de montage → Montage vidéo**. La proposition met le titre et son sous-titre sur une seule ligne, puis garde à droite l’icône de visibilité des vues et les boutons **Importer des médias**, **Bibliothèque** et **Exporter la timeline**. L’icône conserve son nom accessible **Afficher ou masquer les vues du Studio**. La ligne d’état et la navigation remontent avec le bandeau plus court.

Le sous-titre est utile mais répète la vue sélectionnée dans la navigation immédiatement dessous. Le placer à côté du titre conserve le contexte et supprime une ligne. La maquette conserve la hiérarchie en affichant le titre en premier, l’indication de vue en plus petit et les actions à la même hauteur.

## Baseline et comparaison

- La baseline exacte avant implémentation est [`current-source-montage-video-1493x832.png`](baseline/current-source-montage-video-1493x832.png). Elle provient du build Debug `gui-diagnostics` dont l’exécutable a le SHA-256 `C111DB00AA1F418B384C90A7148E6D10BF3DAE962C3EC2402D57E3320514D6A9`; surface `editing-studio-text-audio`, viewport 1493 × 832 points et pixels, profil de diagnostic temporaire. Le code de l’en-tête correspond à la version compilée avant cette modification.
- Cette fixture sélectionne **Montage vidéo** et conserve le titre, le sous-titre et les contrôles de l’en-tête. Son projet synthétique n’a pas de composition enregistrée : l’avertissement du registre et l’état vide du reste de l’écran ne représentent pas le projet de la capture utilisateur. La comparaison sert à mesurer et revoir le bandeau; elle ne prouve pas le reflow d’une timeline remplie.
- Le PNG a bien été écrit puis inspecté. Le garde-délai de la surface diagnostique a ensuite terminé le processus avec le code 2, bien que le fichier ait été produit; son code de sortie n’est pas présenté comme une réussite. Le profil Desktop réel n’a pas été utilisé.
- Le snapshot post-build [`frame-manually-enabled-1920x1032.png`](../studio-view-visibility-2026-10-27/post-build/frame-manually-enabled-1920x1032.png) reste un contexte complémentaire : build c833 (`c833c5f6f47dd09f351b01fa4331953eaf6cc316dc137815cd4635fa4e46b4a6`, SHA exécutable `56c920fe3c178bd0f97ccc1c125770f6c47bd06d958cac738ef258fb7edab133`), projet **Expérience avec une bouteille Mirinda** et vue **Montage vidéo**. Il montre des clips, mais la source a changé depuis ce build.
- La capture jointe mesure 1493 × 832 pixels et son build/DPI sont inconnus. Elle montre le projet réel de la demande et confirme la zone ainsi que les libellés des trois boutons; elle n’identifie pas clairement l’icône **Afficher ou masquer les vues du Studio**.

## Proposition

![Détail de la proposition — en-tête compact](proposal/compact-header-detail-1920x252.png)

Le bandeau complet passe de 72 à environ 42 points dans le rendu final (30 points gagnés, environ 42 % de hauteur en moins). **Studio de montage** reste le titre; **Montage vidéo · pistes texte et audio** passe sur la même ligne en texte secondaire. L’icône de visibilité, les trois boutons et leurs états sont conservés. Le détail montre le shell, le bandeau, l’état et la navigation après le reflow du haut de page; il ne prétend pas montrer le réagencement du lecteur et de la timeline.

Le PNG de proposition est une composition déterministe à partir du snapshot c833 et des libellés du code. Le contrôle de visibilité reste identique et porte le nom accessible exact relevé dans `editing_studio_editor_ui.rs`. Le rendu du détail a été relu à sa taille réelle; le snapshot exact du code actuel est archivé séparément ci-dessus.

## Revue de conception

- **Hiérarchie et tâche :** le titre identifie l’écran; les commandes restent directement accessibles à droite; le nom de la vue reste lisible sans former une seconde rangée.
- **Densité :** la capture native post-build confirme un gain d’environ 30 points, sans ajouter de menu ni réduire les cibles d’action. La fixture diagnostique est vide; le reflow d’une timeline remplie reste à confirmer.
- **Lisibilité :** le sous-titre est réduit au style secondaire déjà utilisé par le Studio. Les libellés d’action ne sont pas abrégés.
- **État et accessibilité :** l’icône garde son nom accessible **Afficher ou masquer les vues du Studio**; les actions métier gardent leurs contrôles et leur ordre dans le code. Le focus clavier et l’ordre Tab ne sont pas validés visuellement.
- **Responsive :** la rangée d’une ligne est active à partir de 1400 points de largeur disponible; le code conserve les dispositions existantes en dessous de ce seuil, y compris le repli à 1000 points. Les captures aux frontières et le facteur DPI de l’image utilisateur ne sont pas disponibles.

## État

Implémentation dans `src/app/editing_studio_ui.rs` : à partir de 1400 points disponibles, l’en-tête alloue une rangée de 30 points et réduit son espacement vertical local; le bandeau complet mesuré dans la capture fait environ 42 points. À une largeur inférieure, les branches actuelles restent inchangées. Le premier essai à rangée de 42 points laissait encore 62 points visibles; il est archivé comme essai écarté dans [`rejected-42pt-row-montage-video-1493x832.png`](post-build/rejected-42pt-row-montage-video-1493x832.png).

Le build Debug `gui-diagnostics` final est passé avec 49 avertissements Rust; SHA-256 de l’exécutable : `207D860166BF482072503B8449CDE5FA228D5B984274E6D4C01135959E10A37F`. La capture [`final-montage-video-1493x832.png`](post-build/final-montage-video-1493x832.png), surface `editing-studio-text-audio`, confirme le bandeau sur une ligne à 1493 × 832. Le PNG a été vérifié (signature et dimensions); le processus diagnostique caché a été arrêté après son écriture. La fixture temporaire est vide : cette preuve confirme le bandeau et le déplacement du haut de page, pas le fonctionnement métier, la timeline remplie, le focus, Tab, ni les pixels de la vue vidéo.

![Capture native post-build du Studio de montage](post-build/final-montage-video-1493x832.png)

`rustfmt --edition 2024 --check` et `git diff --check` ciblés passent. Aucun test automatisé n’a été lancé. L’image pleine fenêtre étirée de la première exploration est conservée sous `proposal/exploration-stretched-layout-rejected.png` et n’est pas une proposition retenue.
