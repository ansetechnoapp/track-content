# Bascule vers le Navigateur et retour — 14 octobre 2026

## Demande et portée

Sur l’écran natif **Navigateur**, retirer le sélecteur de section supérieur. Le bouton **Navigateur** devient une bascule : un clic ouvre l’écran; un second clic revient à l’onglet qui était actif juste avant l’ouverture. L’onglet de retour conserve aussi les identifiants de module ou de ressource quand il en a.

La suppression du sélecteur ne concerne que `Screen::Browser`. Les autres écrans gardent le sélecteur, qui donne accès à **Atelier natif**, **Outils web**, **Studio de montage** et **HyperFrames Studio**. Les autres zones du Navigateur, les onglets CEF et les données ne changent pas.

Cette demande remplace le choix antérieur, documenté dans le dossier parent, de garder le sélecteur visible sur `Screen::Browser`.

## Preuves de référence

- `baseline-browser-1920x1005.png` est une copie du snapshot natif pris dans l’application ouverte le 14 octobre 2026. `agent-control` rapportait `screen: browser`, `destination: browser`, une fenêtre de 1920 × 1005 points et 1 pixel par point. Le snapshot original se trouvait dans `%USERPROFILE%\.track-content\TrackContent\Desktop\agent-snapshots\7a1290ff7f66e8cb968ac644b2288147efca625ec88e8d1c923d03168645d68d.png` (SHA-256 `91148e981c08992bbd05b75efd94fd86be600463d38208ceda7aad99b7ad0f83`). Le pointeur local de build indiquait `57e62c818e39b498460a6c0bbf2494bd564c83e995986136239c4485f428f76f`; l’API live ne retourne pas l’empreinte de l’exécutable chargé, donc l’identité exacte du processus n’est pas démontrée.
- `mockup-browser-sans-selecteur-1920x1005.png` est une composition déterministe depuis ce snapshot. Elle efface la zone du sélecteur et déplace le même bouton actif au bord droit, comme le fera la mise en page alignée à droite lorsque le sélecteur sera absent.
- Le snapshot natif capture le framebuffer egui, pas les pixels de la fenêtre enfant CEF. La zone web visible dans cette référence est donc l’état vide/chargement du framebuffer; les pixels Google de la capture utilisateur ne sont ni reproduits ni présentés comme observés dans ce build.

## Comparaison code–capture et revue de la maquette

Le code courant de `TrackContentApp::menu_bar` rend sur `Screen::Browser` l’icône `Icon::Browser` et le `ComboBox` `primary-section-selector`, tandis que menus, onglets d’espace, commandes d’ancrage et contexte sont déjà masqués. La capture de référence confirme l’icône active et le sélecteur **Navigateur** à droite; les contrôles et textes du corps correspondent aux composants navigateur rendus dans `menu_bar` et `sites.rs`. Aucun pixel du document CEF n’est vérifiable dans un snapshot egui.

La maquette conserve tous les textes et contrôles visibles en dehors du sélecteur, enlève le libellé **Navigateur** et son chevron, puis aligne la même icône sur la marge droite. Elle ne change ni la page active, ni Flow, ni le rail de pages, ni les commandes médias, ni Favoris. Les deux états d’interaction et les règles de retour sont détaillés dans [la spécification](implementation-spec.md).

## État

**Implémenté et capturé après build.** Le build `9f832865a87a6f6ab252cd8dde6197457b9e326681fee37eb37ffd7916041dd8` compile. La capture [Navigateur 1280 × 820](post-build-browser-1280x820.png) montre le sélecteur absent et l’icône au bord droit; la capture [Accueil 1280 × 820](post-build-home-1280x820.png) confirme que le sélecteur revient sur les autres écrans. Un clic depuis Accueil ouvre Navigateur; un second clic revient à Accueil, confirmé par l’état `agent-control` et le snapshot. Le framebuffer egui n’inclut toujours pas les pixels de la page CEF.

L’audit de suivi a corrigé une mutation de l’onglet de retour quand une sortie asynchrone d’Outils web était déjà en attente et qu’une autre activation était refusée. Le garde s’exécute maintenant avant la mémorisation, sans modifier le comportement des transitions acceptées. Le build correspondant à ce dernier garde reste en attente : le budget mémoire partagé exige environ 11 Gio libres, alors que 8,2 Gio étaient disponibles. `rustfmt --check` et `git diff --check` passent après la correction.
