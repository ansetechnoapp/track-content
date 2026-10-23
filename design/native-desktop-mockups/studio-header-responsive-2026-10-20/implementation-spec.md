# Spécification — en-tête responsive du Studio

## Écran et état

- Écran : **Studio de montage**, vue **Frame sélectionnée**.
- Projet affiché dans la capture de référence : **Une minute pour commencer**.
- Owner du code : `native/track-content-desktop/src/app/editing_studio_ui.rs`.
- L’image de référence est fournie par l’utilisateur; son build est inconnu.

## Mise en page demandée

1. À partir de 1 400 points, conserver l’en-tête large sur une rangée.
2. De 520 à 1 399 points, utiliser deux rangées : titre/sous-titre avec sélecteur de projet, puis badge et commandes.
3. Sous 520 points, empiler le titre et le sélecteur; placer le badge au-dessus d’un groupe de commandes qui revient à la ligne si nécessaire.
4. À chaque largeur, garder les marges dans la surface Studio et laisser l’en-tête pousser le séparateur et les vues vers le bas.

Sous 1 100 points, garder le sous-titre masqué comme dans l’ancien mode compact; à partir de 1 100 points, le conserver avec le titre.

## Contenu et comportement à préserver

- Titre : **Studio de montage**; sous-titre selon la vue et l’état de rendu actuels.
- Projet : libellé **PROJET ACTIF**, le projet sélectionné ou **Choisir un projet…**; garder le menu et le changement de projet existants.
- Badge : **Éditeur de montage**.
- Actions existantes : **Importer des médias**, **Exporter la timeline**, **Bibliothèque**. Préserver les conditions de projet, la disponibilité de l’export et les gestionnaires actuels.
- Navigation : **Texte/Audio**, **Frame sélectionnée**, **Lecteur vidéo**, **Timeline**; garder les états et actions actuels.

## Critères de revue

- À 1 180 points, aucun chevauchement ni recouvrement des commandes.
- À 480 points, le titre, le sélecteur, le badge et les commandes restent lisibles; les boutons gardent leur taille naturelle et peuvent occuper plusieurs lignes.
- À 1 920 points, la rangée large conserve ses groupes et ses actions.
- Aucune étiquette, condition ou action métier ne change.
