# Accès aux panneaux du Studio de montage — 30 octobre 2026

## Demande et portée

Dans la vue **Timeline**, déplacer les commandes **Médias**, **Séquences** et **Inspecteur** de la barre de vue vers l’angle inférieur droit de l’aperçu. Les remplacer dans la barre par une seule icône dédiée. Son infobulle indique **Panneaux du montage**; un clic ouvre un menu contenant les trois commandes.

La capture [fournie par l’utilisateur](reference-user.png) est le point de départ. Elle montre les trois commandes dans la barre et désigne la destination au coin inférieur droit de l’aperçu. Le cadre jaune et le rectangle rouge sont des annotations, pas des éléments de l’application. La capture fait 1919 × 1029 pixels; le build, le facteur DPI et les dimensions egui correspondantes ne sont pas identifiés.

## Maquettes avant code

- [Infobulle au survol](proposal-hover.png) ([source SVG](proposal-hover.svg)) : les commandes ont disparu de la barre, l’icône occupe la zone rouge et l’infobulle donne son rôle.
- [Menu après clic](proposal-menu-open.png) ([source SVG](proposal-menu-open.svg)) : le menu ancré au coin supérieur droit du bouton s’ouvre vers le haut et liste **Médias**, **Séquences** et **Inspecteur**. Dans la capture de départ, les panneaux latéraux sont fermés; aucun élément n’est sélectionné.

Les maquettes réutilisent la capture comme fond et composent uniquement le changement demandé. Les autres éléments visibles servent de fond de comparaison et ne confirment pas leur état courant dans le dépôt. La maquette large utilise le bouton standard de 36 × 30 points; sous 380 points de largeur disponible, la barre passe en mode compact avec des boutons réduits et le temps courant seul. Ces tailles sont des points egui, pas des pixels physiques de la capture.

## Contrat d’interaction

- Le contrôle apparaît dans **Timeline** quand un montage est actif. L’icône est en bas à droite de l’aperçu, après les commandes de lecture. Sous 380 points de largeur disponible, les boutons de lecture et plein écran passent à 26 × 28 points, l’icône à 28 × 28, l’affichage conserve le temps courant et le curseur peut rétrécir jusqu’à zéro pour éviter de repousser l’icône hors du panneau.
- Survol ou focus : infobulle **Panneaux du montage**. Le bouton et les éléments de menu doivent rester accessibles au clavier comme au pointeur; le parcours clavier reste à vérifier en fenêtre.
- Clic : ouvre le menu **Panneaux** au-dessus du bouton. Un choix ferme le menu; Échap et un clic extérieur le ferment selon le comportement `egui::Popup::menu`. La consommation d’un clic extérieur par rapport aux contrôles dessous reste à vérifier en fenêtre.
- **Médias** et **Séquences** reprennent le comportement existant : un choix ouvre le panneau latéral correspondant; rechoisir le panneau actif le ferme. Ces deux choix sont exclusifs.
- **Inspecteur** reprend son comportement existant et s’ouvre ou se ferme indépendamment.
- Après un choix, le menu se ferme; les panneaux déjà ouverts et leurs sélections conservent le comportement actuel.
- L’icône existante qui gère les vues du Studio reste inchangée.

## Comparaison code / capture / proposition

Avant le déplacement, le code plaçait les trois commandes dans `timeline_panel_commands` de `src/app/editing_studio_composition_ui.rs`; leurs libellés et infobulles correspondaient à ceux visibles dans la capture. Les deux premières commandent un panneau latéral partagé; l’Inspecteur a un état indépendant. La capture utilisateur confirme leur emplacement source et la destination visée. Le build exact de la capture n’est pas fourni, donc cette comparaison confirme les éléments visibles et le contrat source, pas l’identité du binaire.

Revue des maquettes : elles montrent le retrait des trois libellés du bandeau, l’ajout d’un bouton icône dans la zone demandée et les libellés existants dans le menu. Les autres éléments restent le fond de comparaison de la capture et ne confirment pas l’état courant du dépôt. Le menu ouvert n’invente aucun panneau ni état; il reprend les trois commandes du code.

## Évaluation et limites

Le déplacement réduit la rangée de commandes en haut et place son accès près de l’aperçu qu’elle organise. Le nom accessible et l’infobulle gardent le sens de l’icône identifiable; la liste exposée au clic rend les options explicites. La capture utilisateur n’identifie pas son build. Une modification distincte en cours dans `editing_studio_ui.rs` retire l’action **Importer des médias** du bandeau; cette action n’est pas représentée dans la maquette, qui compare seulement la zone de panneaux avec la capture fournie. Les maquettes statiques ne prouvent ni le comportement egui, ni l’ordre Tab, ni la fermeture extérieure sans activation d’un contrôle dessous, ni les annonces d’accessibilité native.

## Implémentation et preuves

- Le bandeau n’appelle plus `timeline_panel_commands`. `preview_panel` réserve une place après le bouton plein écran et ancre l’icône au bord droit de la rangée complète uniquement pour **Timeline** avec un montage actif. `transport_controls` adapte les tailles et le curseur quand la largeur est réduite. `panel_menu.rs` conserve le comportement d’ouverture/fermeture des deux panneaux latéraux exclusifs et de l’Inspecteur indépendant. `shell_icons.rs` ajoute le pictogramme à trois panneaux.
- Revue de code : les libellés ont été vérifiés dans le code et la capture utilisateur; le code static place le menu au-dessus du bouton, donne un nom accessible et ferme le menu après choix. La revue statique ne confirme pas le focus clavier ou la fermeture extérieure dans une fenêtre.
- L’audit du framebuffer a d’abord montré que la rangée de lecture se rétrécissait avant d’atteindre le bord du panneau. La capture intermédiaire [avant l’ancrage à la frame](post-build-audit/editing-studio-timeline-980x680-before-panel-width-fix.png) a confirmé le défaut; le code final réserve la place de l’icône puis l’ancre au rectangle de la rangée complète. La [capture native finale à 980 × 680](post-build-audit/editing-studio-timeline-980x680-anchored.png) confirme son alignement au bord droit de l’aperçu. Elle utilise la fixture synthétique `editing-studio-timeline`; elle montre le menu fermé.
- Le correctif de mesure `egui` (chaîne possédée) et les deux corrections de largeur ont été compilés. `cargo check --locked --offline`, `rustfmt --check` et `git diff --check` passent. Aucun test automatisé ni clic réel du menu n’a été lancé; la fermeture extérieure, le clavier et la capture du mode compact restent à vérifier en fenêtre.
- Aucun build après changement ni capture native post-build n’est disponible. La maquette image a été comparée visuellement à la capture utilisateur et au code source, mais le rendu réellement compilé et les interactions restent à vérifier.
