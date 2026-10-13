# Spécification pré-code — sélecteur d’espace principal

## Page, état et sources

- **Page :** Accueil agents, espace `Atelier natif` actif.
- **État :** accueil du build courant, aucun projet actif, Bibliothèque fermée, onglet `Accueil agents` sélectionné.
- **Viewport :** capture de contenu natif 1920 × 1058 points; maquette finale 1920 × 1080 avec bandeau Windows de 22 px repris de la capture de l’utilisateur.
- **Source code :** `native/track-content-desktop/src/app/shell_ui.rs`, barre supérieure de `render_shell` autour des appels de destinations; `Screen` et actions existantes dans `src/app.rs` et `shell_ui.rs`.
- **Capture de base :** `baseline/home-library-closed-1920x1058.png`, produite par le binaire `gui-diagnostics` local dont le SHA-256 est indiqué dans `README.md`. Elle montre une fixture projectless synthétique. Aucun plan, run ou changement de révision n’a été créé.
- **Capture utilisateur :** le contenu montre un projet actif, mais son identité de build est inconnue. Elle sert à établir l’intention et à reprendre le bandeau de fenêtre; les pixels du contenu viennent du build diagnostique courant.

## Changement proposé

Remplacer les quatre `selectable_label` affichés côte à côte par un seul `egui::ComboBox` de largeur fixe d’environ 158 points, au même emplacement dans la disposition droite-à-gauche de la barre.

- **Fermé :** texte de la section active, chevron vers le bas et accent vert de sélection. Dans l’état de référence, le seul libellé visible est `Atelier natif`.
- **Ouvert :** menu sous le contrôle, options dans l’ordre actuel : `Atelier natif`, `Outils web`, `Studio de montage`, `HyperFrames Studio`. L’option correspondant à l’écran courant garde un fond vert pâle; quand Sites est actif, le sélecteur affiche `Atelier natif`, l’option native y sert au retour vers le dernier écran natif.
- **Section affichée :** `Outils web` pour `Screen::Tools`; `Studio de montage` pour `Screen::EditingStudio`; `HyperFrames Studio` pour `Screen::HyperframesStudio`; `Atelier natif` pour `Screen::Sites` et les autres écrans natifs du shell. Sites est une destination distincte dans le rail et n’est pas une option du sélecteur.
- **Destination des actions :** conserver les mêmes commandes et chemins : mode natif (`requested_mode = Some(true)`), mode Outils web (`Some(false)`), ouverture/focalisation de l’onglet Studio de montage, et ouverture/focalisation de l’onglet HyperFrames Studio.
- **Aide au survol :** conserver les textes actuels sur chacune des quatre options. Le contrôle fermé indique simplement qu’il permet de choisir un espace.
- **Portée fonctionnelle :** ne pas modifier la navigation des onglets, la Bibliothèque, Sites et médias, les panneaux ou les données. Le rail est documenté dans la correction utilisateur du 12 octobre : Sites y apparaît sous Paramètres et Outils web en est absent.
- **Mouvement :** aucun mouvement personnalisé. L’ouverture/fermeture est celle du menu egui.

## Comparaison code–capture avant conception

La capture diagnostique affiche `Fichier`, `Modifier`, `Affichage`, `Aide`, les onglets `Accueil agents`, `Projets`, `Nouvelle production`, les quatre libellés principaux, puis les icônes de contexte et de disposition. Le code courant contient ces mêmes libellés dans le même groupe et marque `Atelier natif` actif sur `Screen::Home`. La capture est projectless alors que celle de l’utilisateur montre un projet actif; ce décalage concerne uniquement le contenu sous la barre et ne change pas l’état de navigation examiné.

Le diagnostic standard ouvrait la Bibliothèque. Pour obtenir l’état correspondant à la capture utilisateur, le profil temporaire a été réglé sur `navigation_visible = false`, puis la capture 1920 × 1058 a été prise avec le même binaire. Le profil de diagnostic est isolé sous TEMP.

## Revue des deux images avant code

`proposed-collapsed.png` garde l’état d’accueil, montre seulement `Atelier natif` et préserve les autres éléments de barre. `proposed-menu-open.png` montre exactement les quatre options existantes, dans leur ordre visuel actuel, avec `Atelier natif` marqué comme actif. Les deux images reprennent le bandeau natif de la capture utilisateur et le contenu d’accueil du build diagnostique courant. Les textes, valeurs et états de la fixture restent exacts; aucun projet synthétique n’apparaît.

## Critères d’acceptation

1. Un seul nom d’espace est visible lorsque le menu est fermé.
2. Le nom affiché suit l’écran courant; quand `Screen::Sites` est actif, le sélecteur indique `Atelier natif` et permet de revenir au dernier écran natif.
3. L’ouverture montre les quatre libellés existants; une option est marquée active seulement si l’écran courant correspond à l’une des quatre destinations.
4. Chaque option déclenche la même action qu’avant et conserve son infobulle.
5. La barre reste lisible dans le viewport minimum de 980 × 680 et les icônes à droite restent accessibles.
6. Les captures de revue correspondent aux libellés exacts, à l’état actif et au contenu de la capture de base; l’ouverture réelle du menu est vérifiée après compilation.

## Revue après implémentation

Le critère 1 est visible sur les captures egui natives : [menu fermé à 1920 × 1058](post-build/home-selector-current-1920x1058.png), [1280 × 820](post-build/home-selector-current-1280x820.png) et [980 × 680](post-build/home-selector-current-980x680.png). Le [menu réellement ouvert à 980 × 680](post-build/menu-open-980x680/primary-section-open.png) confirme les quatre options et l’état actif; le critère 2 a été relu dans le code, sans capture de chacun des trois autres écrans. Le vrai menu fait 158 points de large; la [maquette v2 ouverte](proposed-menu-open-v2.png) reprend cette mesure. La capture à 980 conserve les icônes de barre accessibles et montre la troncature existante du libellé d’onglet.

Le surface de diagnostic `primary-section-open` ouvre le popup par son ID egui sans injecter de clic; elle est confinée à `gui-diagnostics`. La capture ouverte à 1920 × 1058 ([fichier](post-build/menu-open-1920x1058-v2/primary-section-open.png), [manifeste](post-build/menu-open-1920x1058-v2/snapshots.json)) affiche encore la Bibliothèque latérale. La capture ouverte à 980 × 680 ne l’affiche pas. Cette différence de capture est conservée comme limite de diagnostic; le menu y est effectivement rendu, et l’état fermé à 1920 est la référence fiable pour le reste du shell.

L’audit initial avait modifié le mapping de `Screen::Sites` vers `Sites et médias`; cette correction a été remplacée par la demande du 12 octobre décrite ci-dessous. Les captures associées à l’audit initial restent historiques et ne définissent plus le comportement attendu.

Les anciennes explorations restent intactes dans `post-build/`; la première maquette ouverte de 244 points est conservée comme v1, puis la v2 est resserrée à la largeur native de 158 points. Le build Cargo ciblé, `rustfmt --edition 2024 --check`, `node --check` et `git diff --check` passent. Les routes et textes d’aide ont été relus dans le code, sans clic interactif; aucun test n’a été exécuté.
