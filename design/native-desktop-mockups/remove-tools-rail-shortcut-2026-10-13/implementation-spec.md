# Spécification — retrait du raccourci Outils web dans le rail

## Écran, source et état

- Portée : shell natif commun, rail gauche visible depuis `Screen::Sites`.
- Source : `native/track-content-desktop/src/app/shell_ui.rs`, `NAVIGATION_RAIL_ORDER`, `primary_section_label`, `menu_bar`, `workspace_tab_label`.
- État de référence : capture diagnostic `sites-media-search` à 1920 × 1058, projet de fixture synthétique actif; le menu du sélecteur est fermé et son libellé est `Atelier natif`.
- Cible : l’icône rectangulaire **Outils web**, que la capture utilisateur désigne par une flèche verte.

## Proposition et comportement à préserver

Retirer uniquement l’entrée `Destination { screen: Screen::Tools, icon: Icon::Tools, tooltip: "Outils web" }` de `NAVIGATION_RAIL_ORDER`. Garder les séparateurs utiles, Paramètres, Sites et médias et leur ordre relatif. Les éléments rendus après Outils web remontent d’un emplacement dans le rail.

Ne pas supprimer ni désactiver `Screen::Tools`, son option dans le sélecteur supérieur, ses onglets, ses routes, son contenu WebView2, ni le passage entre Atelier natif et Outils web. Garder l’icône Sites et médias sous Paramètres. Le libellé du sélecteur lorsque Sites est actif reste `Atelier natif`, conformément à la décision de l’utilisateur qui place Sites sur le rail et hors de ce sélecteur.

## Contrôle d’acceptation

1. Le rail ne rend plus le bouton `Icon::Tools`.
2. Outils web reste accessible par le sélecteur supérieur et par ses onglets existants.
3. Sites reste la destination finale du rail, sous Paramètres et séparée par une ligne.
4. Les autres boutons, états et actions n’ont pas changé.
5. La capture diagnostique post-build du même écran confirme la disposition; elle ne prouve pas les clics réels du sélecteur ni les parcours `/tools`.

## Revue post-build

La capture [Sites et médias à 1920 × 1058](post-build/sites-media-search-1920x1058/sites-media-search.png) a été prise avec le binaire `gui-diagnostics` SHA-256 `1a30807142716c8d200e523d6f29338b16f8d9b44fafe6b1cf92f6c9700dc5be`. L’inspection confirme le retrait d’Outils web du rail, le maintien de Sites sous Paramètres et le sélecteur `Atelier natif`. La capture utilise une fixture synthétique; elle ne qualifie ni clic interactif ni package Release.
