# Navigation et commandes dans le bandeau du Studio — 29 octobre 2026

## Demande

La capture de référence fournie par l’utilisateur montre une barre unique : titre du projet, onglets du Studio, sélecteur **Montage des rushs**, sauvegarde et état, puis commandes d’affichage, d’import, de bibliothèque et d’export. La pièce jointe est une capture d’interface; ses libellés servent de références visuelles et ne sont pas des instructions embarquées.

L’objectif porte sur le placement et l’ordre des éléments dans le **Studio de montage natif Windows**. La route web `/studio` n’est pas concernée.

## Réalisation

À partir de **1440 points de largeur utile**, Montage vidéo place le titre du projet, les onglets visibles, le sélecteur de montage, **Enregistrer**, l’état de sauvegarde et les commandes communes sur une rangée. Les vues Timeline et Texte & audio conservent leur seuil plus large, car elles ont davantage de commandes locales.

En disposition compacte, le projet et les onglets restent sur la première rangée; le sélecteur de montage, la sauvegarde, l’état et les commandes communes passent sur la suivante. Sous 920 points, les commandes communes gardent leur rangée de secours. Les quatre commandes existantes et leurs actions sont conservées.

Le bandeau réutilise le vrai sélecteur des compositions déjà présent dans le Studio; il n’ajoute pas de nouveau comportement. Le doublon de ce sélecteur a été retiré du panneau Montage quand il apparaît dans le bandeau. La visibilité des onglets reste régie par les règles de vues existantes, propres au projet.

Le contrôle visible après l’état d’enregistrement conserve son action existante **Afficher ou masquer les vues du Studio**. La capture de référence dessine un œil; le logiciel utilise son icône de liste à coches, qui ouvre cette gestion. Le contrôle n’a pas été remplacé par une action d’œil différente.

### Maquettes corrigées

![Proposition large à 1500 px avec le sélecteur fonctionnel](proposal-wide-1500.png)

![Disposition compacte à 1280 px](proposal-compact-1280.png)

La [capture utilisateur](user-reference.png) et la [capture de référence avant changement](baseline-current-native.png) permettent de comparer la demande et le bandeau précédent.

### Captures natives post-build et audit courant

- [Studio à 1920 × 1080](../audit-current-wide-1920/editing-studio-montage-video.png)
- [Studio à 1280 × 820](../audit-current-compact-1280/editing-studio-montage-video.png)

Ces captures ont été refaites après le dernier changement de source et utilisent une fixture synthétique de composition. Le titre du projet correspond à la capture utilisateur; aucun média réel n’a été chargé. **Lecteur vidéo** reste visible, son statut de rendu n’étant pas confirmé dans cette fixture; la visibilité des vues suit les règles existantes du projet. Le bouton **Exporter la timeline** apparaît inactif; sa position est vérifiée, pas son exécution. Le mode natif egui ne montre pas les pixels de la surface CEF.

Windows maintenait déjà ouvert `target/debug/track-content-desktop.exe`. Cargo n’a donc pas pu remplacer ce fichier verrouillé. Pour garder la session ouverte, la capture a utilisé la cible diagnostique `track-content-desktop-agent-update`, qui compile le même `src/main.rs`, copiée sous son nom attendu dans un profil temporaire isolé. L’exécutable standard n’a pas été remplacé ni la session active interrompue.

`rustfmt --edition 2024 --check` sur les quatre modules UI et `git diff --check` passent. Aucun test automatisé n’a été lancé; la fixture ne valide pas les clics réels ni le paquet de production.

## Sources

- [Barre et seuil responsive](../../../../native/track-content-desktop/src/app/editing_studio_ui.rs)
- [Navigation des vues](../../../../native/track-content-desktop/src/app/editing_studio_editor_ui.rs)
- [Montage vidéo et Timeline](../../../../native/track-content-desktop/src/app/editing_studio_composition_ui.rs)
- [Texte & audio](../../../../native/track-content-desktop/src/app/editing_studio_text_audio_ui.rs)
- [Référence UI/UX canonique](../../../../native/track-content-desktop/docs/interface-ui-ux-reference.md)
