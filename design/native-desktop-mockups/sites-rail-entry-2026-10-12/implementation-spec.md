# Spécification pré-code — accès Sites et médias dans le rail

## Intention

Suivre la capture de l’utilisateur du 12 octobre 2026. « Sites et médias » est une destination à part entière de la barre verticale gauche, sous Paramètres. Le nom de cette destination ne figure plus dans le sélecteur supérieur des espaces principaux.

## Proposition visuelle

Voir [proposed-sites-rail-placement.svg](proposed-sites-rail-placement.svg). La maquette schématique reproduit le rail et l’en-tête visibles dans la capture utilisateur. Elle n’est pas une capture du build. Les icônes du rail gardent le style egui et l’icône `Icon::Sites` déjà employée dans l’onglet Sites.

## Contrat des contrôles

- L’icône Sites suit Paramètres, après un séparateur visuel.
- L’icône utilise `Screen::Sites`, `Icon::Sites` et l’infobulle « Sites et médias ».
- Le clic reprend le routage existant `open_navigation_destination(Screen::Sites)`, donc ouvre ou active un onglet Sites sans toucher aux données, favoris ou à la WebView.
- L’état Sites sélectionne visuellement l’entrée du rail.
- Le sélecteur supérieur garde uniquement ses quatre destinations principales. Quand Sites est actif, son libellé fermé reste « Atelier natif », qui sert de retour vers le dernier écran natif; « Sites et médias » n’y apparaît plus.
- L’onglet actif « Sites et médias » reste affiché dans la barre d’onglets.

## Comparaison avant code

La capture utilisateur montre Sites ouvert, la valeur « Sites et médias » dans le sélecteur du haut, le rail sans destination Sites et Paramètres vers le bas. Le code courant confirme ces trois éléments : `Screen::Sites` a son propre onglet et écran, le sélecteur ajoute une valeur spécifique Sites, et `NAVIGATION_RAIL_ORDER` se termine par Paramètres. La cible ajoute une entrée séparée après Paramètres, puis fait correspondre Sites à « Atelier natif » dans le contrôle des quatre espaces principaux.

La capture intégrée est une preuve visuelle fournie par l’utilisateur; son empreinte de build n’est pas disponible. La maquette propose seulement la destination et le libellé du sélecteur; elle ne change pas l’écran Sites ni ses contrôles internes.
