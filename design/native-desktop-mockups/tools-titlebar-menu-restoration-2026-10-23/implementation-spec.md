# Spécification — menus de la barre de titre dans Outils web

## Portée

- Écran natif : `Screen::Tools` (contenu `/tools` dans WebView2).
- État : service local non vérifié, écran vide tel que montré par l’utilisateur.
- Capture de référence : 1274 × 827 px; identité de build non exposée et aucune fenêtre live ouverte au contrôle.
- Barre de titre egui : conserver la hauteur et le style existants.

## Disposition exacte

De gauche à droite :

1. Marque de l’application `e`.
2. Menus existants : `Fichier`, `Modifier`, `Affichage`, `Aide`.
3. Zone libre de déplacement et de double-clic pour agrandir/restaurer.
4. Commandes Windows réduire, agrandir/restaurer et fermer.

Le menu reste dans la barre de titre native. Aucune copie n’est ajoutée dans la rangée Outils web.

## Comportement à préserver

- Réutiliser `draw_application_menus`; conserver tous les libellés, actions, raccourcis, états activés/désactivés et états de focus/hover.
- Rendre les menus visibles dans `Screen::Tools`, comme dans les autres écrans qui les affichent déjà.
- Garder les boutons de contexte et de panneau de la barre de titre masqués dans `Screen::Tools`; cette rangée possède ses propres commandes et ne doit pas recevoir de doublons.
- Garder la zone de déplacement, le double-clic pour agrandir/restaurer et les trois commandes Windows.
- Ne modifier ni la rangée Outils web, ni les onglets, le serveur local, la WebView2, ou les destinations des menus.

## Contrôle visuel

- Les quatre libellés apparaissent après `e`, sur le fond graphite, sans rectangle rouge.
- La rangée Outils web, sa sélection d’espace/projet et ses commandes restent identiques.
- Les boutons de fenêtre restent à droite et la zone de déplacement reste utilisable.
- Comparer une capture native post-build au viewport utilisateur 1274 × 827; si le viewport diffère, le signaler et comparer explicitement la zone de titre visée.

La capture native post-build `post-build-egui-1280x820.png` confirme l’état fermé dans `Screen::Tools`. Son viewport `1280 × 820` diffère de la capture de départ `1274 × 827`; le framebuffer egui ne valide pas les pixels de la WebView2. L’ouverture du menu par entrée native n’a pas été confirmée, donc seul l’affichage fermé est validé visuellement.
