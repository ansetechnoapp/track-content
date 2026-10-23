# Spécification — menus de la barre de titre dans Navigateur

## Portée

- Écran : `Screen::Browser` dans Track Content Desktop sous Windows.
- État représenté : page Navigateur ouverte, menus fermés.
- Bandeau : 1920 × 38 px dans la maquette; hauteur egui conservée à 38 points.
- Changement demandé : afficher les menus applicatifs déjà présents dans la barre supérieure de Navigateur.

## Disposition exacte

De gauche à droite :

1. Marque de l’application `e`, sans titre texte `Track Content Desktop`.
2. Menus existants, dans cet ordre : `Fichier`, `Modifier`, `Affichage`, `Aide`.
3. Zone vide de déplacement/double-clic, réduite de la largeur nécessaire aux menus.
4. Commandes de fenêtre alignées à droite : réduire, agrandir/restaurer, fermer.

La barre garde son fond `#1F1F1F`, ses états de survol/focus et ses commandes de fenêtre. Aucun menu dupliqué n’est ajouté à la rangée du navigateur.

## Comportement à préserver

- Réutiliser `draw_application_menus` : conserver les actions, libellés, états activé/désactivé et raccourcis déjà déclarés.
- Garder le déplacement de la fenêtre par glisser, le double-clic sur la zone libre pour agrandir/restaurer et les trois contrôles de fenêtre.
- Afficher les menus dans les écrans natifs qui les montrent déjà et dans `Screen::Browser`.
- Garder les menus masqués dans `Screen::Tools`.
- Ne modifier ni l’URL, ni les onglets, ni la session, ni le profil CEF, ni la rangée d’actions Flow.

## Critères de revue

- En `Screen::Browser`, les quatre libellés apparaissent entre `e` et la zone de déplacement.
- Les trois contrôles de fenêtre restent visibles et à droite.
- La rangée d’actions du navigateur reste la seule rangée métier au-dessus de CEF; aucun menu n’y est répété.
- Ouvrir les menus conserve les actions de code existantes; les menus ne sont plus masqués par la condition d’écran.
- `Screen::Tools` conserve sa variante sans menus.
- Après compilation, comparer une capture de Navigateur au viewport 1920 × 1028 avec la capture utilisateur et la maquette; signaler séparément toute limite de build ou de fenêtre.
