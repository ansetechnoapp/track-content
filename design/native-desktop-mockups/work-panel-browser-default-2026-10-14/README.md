# Navigateur comme onglet par défaut — 14 octobre 2026

## Portée et état de référence

La demande porte sur le dock partagé montré à droite dans la capture : supprimer l’onglet **Accueil** et ouvrir **Navigateur** par défaut. Elle ne change pas l’écran principal **Accueil agents**.

La capture [fournie par l’utilisateur](baseline-user-1919x1025.png) fait 1919 × 1025 px. Elle montre **Accueil** sélectionné, **Navigateur** déjà ouvert à côté, puis le contenu et les compteurs réels de l’accueil du panneau. L’identité du build n’est pas visible : la capture prouve cet état rendu, sans attester quelle révision l’a produite.

La correspondance avec le code courant a été vérifiée avant l’édition : `work_panel::Workspace::default` ouvrait et sélectionnait `Home`; `work_panel_ui.rs` dessinait l’onglet et son tableau de bord; le même composant affichait le contenu existant de `Browser` après sélection. Le `+`, l’agrandissement et le masquage étaient déjà dans l’en-tête.

## Maquettes pré-code et revue de contenu

![Maquette pré-code du panneau droit avec Navigateur actif](proposed-browser-default-right-panel.png)

![État sans vue ouverte après fermeture du dernier onglet](empty-panel-state.png)

La première maquette retire seulement le chip **Accueil**. Elle conserve le chip **Navigateur**, son `×`, `+`, les contrôles d’agrandissement et de masquage. Les titres, l’aide, **Favoris**, **Ouvrir**, le champ d’adresse, **Aller** et le texte d’attente sont repris du rendu Rust existant; le rectangle ne prétend pas montrer une vraie page CEF.

La seconde maquette décrit le cas où l’utilisateur ferme toutes les vues. Le dock garde `+` et affiche **Aucun onglet ouvert.** puis **Utilisez + pour ouvrir une vue.** Le contenu actif n’est jamais remplacé silencieusement par l’ancien accueil.

Revue de la maquette contre le code et la capture : l’état initial de la capture et le `Default` Rust contiennent tous deux **Accueil** et montrent les vues du panneau. La proposition a un seul onglet **Navigateur** sélectionné et ne retire ni ne duplique les commandes fixes. Les libellés du navigateur correspondent aux chaînes dans `work_panel_ui.rs` et `sites.rs`; la zone de page reste explicitement une attente, comme le prévoit le code.

## Contrat d’implémentation

- Au premier affichage du dock, **Navigateur** est sélectionné et constitue l’unique onglet ouvert. L’interface n’ouvre plus le chip **Accueil**.
- Le navigateur CEF s’initialise au premier affichage du panneau quand Navigateur est l’onglet actif; il n’est pas démarré si le panneau reste masqué au lancement.
- Le menu `+` garde ses vues et actions actuelles. **Accueil** n’y est pas ajouté.
- Les anciens déclenchements internes de l’onglet `home` sont redirigés vers **Navigateur**. Cela ne touche pas l’écran principal **Accueil agents**.
- Les vues restent fermables. Si la dernière vue est fermée, le corps montre l’état vide ci-dessus et `+` permet d’en ouvrir une autre. La remise à zéro de la disposition revient à **Navigateur**.

## Capture après implémentation

[La capture native finale](post-build-captures/work-panel-browser-default-right-1280x820-verified.png) provient de la surface historique `work-panel-home-right` du build `gui-diagnostics`; elle utilise désormais le dock **Navigateur** par défaut, à 1280 × 820 px. Le fixture force le thème sombre et un dock droit de 500 points; son libellé compact **Navig.** est la variante responsive prévue sous 390 points de largeur de rangée. Dans la capture utilisateur, le panneau est plus large et affiche **Navigateur** en entier.

La capture finale montre **Navigateur** actif sans **Accueil**, le contenu natif existant, ainsi que `+`, agrandir et masquer. Le profil Desktop est temporaire et sans favoris initialisés; le rendu confirme le shell egui et le choix d’onglet, pas le chargement d’une page distante, la connexion Google ou un parcours CEF réel. L’état vide a une maquette et un chemin de rendu source; il n’a pas fait l’objet d’une capture native distincte.

`cargo check --locked --jobs 1 --features gui-diagnostics` et la reconstruction du snapshot réussissent, avec les avertissements déjà présents sur les méthodes de migration de favoris et la cible `main.rs` double. `rustfmt --edition 2024 --check` a été exécuté sur les trois fichiers Rust touchés. Aucun test n’a été exécuté.
