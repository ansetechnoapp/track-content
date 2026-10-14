# Sélecteur d’espace principal à droite — 14 octobre 2026

## Demande et portée

La capture fournie par l’utilisateur montre le sélecteur **Navigateur** au milieu de la barre supérieure (flèche bleue) et sa destination tout à droite (flèche rouge). La proposition déplace ce sélecteur vers le bord droit de la barre. Elle couvre uniquement le bandeau du shell sur l’écran **Navigateur**; le contenu du navigateur, les destinations, les onglets, les autres commandes et leurs actions restent inchangés.

La capture mesure 1919 × 1025 px. Elle montre les onglets `Accueil agents`, `Projets`, `Nouvelle production` et `Navigateur`, le sélecteur `Navigateur`, les commandes Navigateur/Contexte actif/panneaux, ainsi que l’écran Navigateur avec une page Google et l’état Flow visible. Les flèches sont des annotations de l’utilisateur, pas des contrôles de l’application. L’identité du build n’apparaît pas dans la capture.

## Comparaison code–capture

- `native/track-content-desktop/src/app/shell_ui.rs::menu_bar` possède le menu, la bande d’onglets, les commandes supérieures et le `ComboBox` `primary-section-selector`. Sur `Screen::Browser`, `primary_section_label` fournit `Navigateur`; la liste de cinq choix comprend `Atelier natif`, `Outils web`, `Studio de montage`, `HyperFrames Studio` et `Navigateur`.
- `workspace_tab_strip` et `workspace_tab_label` déclarent les onglets visibles. Le groupe d’icônes comprend Navigateur, Contexte actif et les contrôles d’ancrage; ces derniers sont désactivés sur l’écran Navigateur.
- `native/track-content-desktop/src/app/workspace_screens_ui.rs::browser_screen` réutilise `SitesWorkspace::compact_browser_ui`. `sites.rs` possède le titre et les actions du navigateur; `sites/flow_browser/ui.rs` possède le titre FLOW, la sélection média et son état de préparation. Les libellés visibles dans la capture correspondent à ces sources. Le document Google est rendu par le composant CEF.
- La capture est la référence visuelle utilisateur du tour, pas une capture fraîche d’un build identifié. L’inventaire CUA n’a exposé aucune fenêtre native ouverte; le rapprochement prouve la correspondance des éléments visibles avec le code, mais pas l’identité du binaire ayant produit la capture.

## Maquette pré-code

- [Comparaison de la barre actuelle et de la proposition](before-after.png)
- [Bandeau proposé](mockup-proposed-header.png)
- [Capture originale fournie par l’utilisateur](baseline-user-capture.png)
- [Script de composition déterministe](render_mockup.py)

La proposition reprend les pixels du bandeau fourni. Le sélecteur conserve son libellé, sa largeur et son accent vert; il est aligné au bord droit intérieur. Dans la disposition droite-vers-gauche d’egui, le sélecteur est dessiné en premier, suivi du séparateur puis des icônes existantes. Le groupe d’icônes se décale vers la gauche pour libérer l’emplacement. Aucun choix ou comportement de navigation ne change. Le bandeau proposé a été comparé à la capture et au code avant l’édition Rust; les flèches de repérage ont été retirées de la ligne proposée.

## Revue après implémentation

La revue du bloc modifié confirme que seul l’ordre d’affichage change pour cette demande : le `ComboBox`, son libellé courant, ses cinq options, infobulles et signaux de navigation restent identiques; les boutons d’icône conservent leur logique active/désactivée. L’espacement calculé depuis la largeur du viewport a été retiré afin que le sélecteur reste aligné à droite.

`rustfmt --edition 2024 --config skip_children=true --check` sur `shell_ui.rs` et `flow_browser.rs`, ainsi que `git diff --check` ciblé, réussissent. `cargo check --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` réussit sous le scheduler partagé (1 024 Mio, 1 thread, verrou `cargo-target:native-track-content-desktop`). Il reste neuf avertissements dans des zones non liées au placement du sélecteur.

L’audit Cargo a d’abord révélé trois erreurs dans les modifications déjà présentes de `flow_browser.rs` : le type de `status` ne pouvait pas être inféré et un appel à `set_error_feedback` empruntait `self` pendant l’usage mutable de la session. J’ai précisé `Option<String>` et écrit les deux champs de feedback disjoints directement. La compilation passe ensuite. Aucun test automatisé n’a été lancé.

Une capture native post-build n’a pas été obtenue dans ce tour : l’inventaire CUA ne présentait aucune fenêtre d’application à capturer. L’alignement et le comportement dans une fenêtre réelle restent à observer; la maquette n’est pas présentée comme une capture post-build.
