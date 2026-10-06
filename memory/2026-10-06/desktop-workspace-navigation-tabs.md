# Navigation Desktop par onglets et onglet actif

## Faits observés

La capture fournie montre l’écran « Importer les projets » alors que la barre supérieure n’affiche que « Accueil agents », « Projets » et « Nouvelle production ». Dans `app.rs`, `open_tabs` ne contenait que ces trois `Screen`; le rail pouvait directement remplacer `self.screen` par Import, History, Sites ou Settings sans ajouter ces destinations à la barre. L’état actif comparait ensuite `self.screen` à ces trois onglets seulement, ce qui laissait « Importer les projets » sans onglet sélectionné.

## Cause confirmée

La barre d’onglets représentait une courte liste d’écrans principaux, pas les destinations ouvertes par le rail. Les choix bleus de la colonne latérale changeaient eux aussi l’écran global sans modèle d’onglet associé; un écran Module n’avait pas de titre d’onglet correspondant à son module.

## Résolution appliquée

- Les onglets contiennent maintenant leur écran et, pour les modules/ressources, leur identifiant de destination. Un index explicite suit l’onglet courant.
- Chaque choix du rail ouvre un nouvel onglet, y compris Importer les projets, Opérations et résultats, Sites, Paramètres et Outils web. La barre est visible aussi pendant l’affichage de `/tools`.
- Les libellés de modules et de ressources Stickman naviguent dans l’onglet actif. Une petite icône vectorielle placée avant chaque entrée ouvre la sélection dans un onglet distinct.
- Les titres Module/Ressource suivent leur sélection; les destinations dupliquées portent un numéro. L’onglet courant ressort par son fond, son contour, son texte bleu fort et un trait bleu inférieur. Une barre de défilement horizontale garde les onglets accessibles quand ils dépassent la largeur.
- Le changement depuis Outils web et la fermeture de son onglet respectent le reçu de cycle de vie WebView2 existant. L’unique hôte Tools reste réutilisé.

## Prévention à conserver

Synchroniser le modèle d’onglet avec les changements directs de `Screen` en fin de frame; sinon un écran peut redevenir invisible dans la barre. Les actions secondaires du menu latéral doivent continuer à remplacer l’onglet courant; l’icône dédiée sert seule à ouvrir un onglet séparé. Toute sortie ou fermeture depuis Outils web doit continuer à attendre le reçu du shell et ne pas effacer la session par une navigation forcée.

## Validation

- `pnpm run project:registry-audit` : 7 identités, 7 dossiers, parité locale synchronisée.
- Audit de navigation/fermeture : aucun défaut reproduit. L’index reste cohérent lors de la fermeture d’un onglet avant l’actif; les sorties et fermetures de `/tools` restent gardées par le reçu WebView2; un refus du reçu laisse l’onglet ouvert et `/tools` actif.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi; cinq avertissements `dead_code` dans des modules hors de ce changement.
- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : 189 réussis, 0 échec, 1 ignoré.
- `git diff --check` : réussi. `cargo fmt --check --manifest-path native/track-content-desktop/Cargo.toml` échoue sur des écarts de formatage préexistants répartis dans le crate; aucun reformatage large n’a été appliqué.
- Les lignes modifiées des onglets, du rail et de la nouvelle icône ont été corrigées selon rustfmt; le filtre ciblé ne signale plus d’écart sur ces lignes.
- Aucun essai de fenêtre n’a été effectué; le contraste réel, le défilement, les clics et le cycle WebView2 restent à observer.
