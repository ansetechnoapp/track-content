# Démarrage sur Studio de montage avec le Navigateur — 16 octobre 2026

## Décision

À l’ouverture, afficher **Studio de montage** comme espace principal et le **Navigateur** dans le panneau droit. La capture plein écran du Navigateur représente le même navigateur agrandi; elle ne définit pas l’espace principal de démarrage.

Les deux captures fournies par l’utilisateur sont conservées ici comme références :

- [Studio de montage avec Navigateur à droite](studio-with-navigator-user-reference.png) — état de démarrage demandé.
- [Navigateur en plein écran](navigator-fullscreen-user-reference.png) — état obtenu en agrandissant le navigateur.

Le build des captures n’est pas identifié. La deuxième capture affiche le projet « Une minute pour commencer » et un avertissement indiquant que ses données métier ne sont pas importées dans Desktop. Le démarrage conserve le projet actif déjà enregistré et n’importe aucune donnée de projet.

## Spécification

- Écran principal initial : `Screen::EditingStudio`.
- Onglets initiaux, dans cet ordre : `Studio de montage` (actif), `Accueil agents`, `Navigateur`.
- Panneau partagé visible à droite, onglet `Navigateur` actif.
- Sur `Screen::EditingStudio`, préserver au moins 760 points pour le Studio avant de donner le reste au dock. À environ 1280 points de largeur, le dock est donc contraint à environ 515 points; vers 1920 points, il retrouve la largeur enregistrée de 840 points. Cette contrainte effective ne remplace pas la préférence enregistrée.
- Le Navigateur conserve le profil CEF, la session et les onglets persistés par le réglage existant. En l’absence de page restaurée, le Navigateur utilise sa page d’accueil Google actuelle.
- L’agrandissement ouvre le même espace Navigateur en plein écran; aucune deuxième session CEF n’est créée.
- Conserver les dimensions de panneau, l’apparence et la densité enregistrées. Le démarrage impose uniquement la visibilité et le dock droit afin de retrouver la composition demandée.
- Ne pas sélectionner ni importer un autre projet. Le Studio affiche l’état des données du projet actif, y compris l’avertissement existant lorsque ses données métier ne sont pas importées.

## Comparaison code–référence avant modification

| Élément de la capture | Code courant | Écart constaté |
|---|---|---|
| Studio de montage au centre | `Screen::EditingStudio` et `editing_studio_screen` existent. | L’application démarre sur `Screen::Home`. |
| Onglets Studio, Accueil agents, Navigateur | `WorkspaceTab` et les trois destinations existent. | Les onglets initiaux sont Accueil agents, Projets et import, Nouvelle production. |
| Navigateur à droite | Le panneau partagé peut afficher `RightPanelTab::Browser`; `SitesWorkspace` fournit la même vue CEF au dock. | La disposition par défaut masque le panneau. |
| Google ou pages restaurées | Le Navigateur conserve son profil et sa préférence de restauration; sa page d’accueil est Google. | Aucun navigateur docké ne démarre tant que l’écran et le panneau n’en demandent pas l’affichage. |
| Projet et avertissement | Le Studio lit le projet actif; son état métier n’est pas créé par cette disposition. | Aucun changement de projet ou import n’est requis pour la demande. |

Le gestionnaire de fenêtre signalait `running: false` au début de cette tâche. Les captures utilisateur documentent donc l’état cible, pas un relevé live du build courant. La revue après implémentation indiquera séparément les captures réellement obtenues.

## Retour utilisateur : dock trop large à largeur moyenne

Après la première correction du démarrage, la nouvelle [capture avec les flèches rouges](studio-dock-overflow-user-report.png) montre le Studio réduit à environ 431 px tandis que le dock conserve ses 840 px. Les flèches pointent la barre d’actions, les onglets du Studio et le panneau de revue qui débordent ou se font couper sous le bord du dock. Le problème est la largeur centrale minimale générique de 420 px, trop faible pour `EditingStudio`; le CEF suit bien le rectangle du dock.

La correction réserve maintenant 760 points au Studio lorsqu’il est possible de partager l’écran. À 1280 points, le dock s’adapte à environ 515 points; sur un écran de 1920 points, la largeur enregistrée de 840 points reste disponible comme dans la référence. L’application ne réécrit pas la préférence de largeur durant ce plafonnement : elle reste effective lors du redimensionnement.

## Revue de la première correction du démarrage

Le build ciblé de cette première itération a réussi avec le SHA-256 `B859C0759A3CA561EF09AAE8E1C031BDDCE3D258D877371A0FBF8512AD3B93CA`. Une tentative ultérieure a échoué au remplacement de l’exécutable alors qu’une fenêtre le gardait ouvert; cette instance a ensuite été relancée proprement pour la correction de largeur et le build courant est consigné plus bas. Aucun test automatisé n’a été exécuté.

La fenêtre active confirmait `screen: editing-studio`, les onglets `editing-studio`, `home`, `browser`, et `panel: visible=true, dock=right, tab=browser`. CEF était `running`, sans erreur; trois pages étaient restaurées et `Google` actif. Les autres pages étaient `Favoris` et `Image libre de droit, banque d’image gratuite et photos gratuites`.

La [capture egui après le premier build](post-build-egui-frame-1280x820.png) (1280 × 820, SHA-256 `A3A4D17F6899FA21C15BA472EF9CF749F1B60216B9F60521BA3D7706E613F436`) confirme la composition Studio à gauche, Navigateur à droite, ainsi que le projet actif et son avertissement d’import. Comme le contrat de capture l’indique, le PNG egui ne contient pas les pixels de la fenêtre enfant CEF : sa zone blanche ne décrit pas le rendu Google. Le mode manuel du navigateur n’expose pas CDP; son statut confirmait la page Google active, mais ses pixels n’étaient pas capturés après ce build.

## Revue de la correction de largeur — 16 octobre 2026

Le build ciblé courant `cargo build --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` a réussi après la synchronisation de la largeur mémorisée du `SidePanel`. SHA-256 du binaire : `113709B93D710090EF03948DDDEC802AA26CF03DA8BFF6AEA9BDF8C4B32C49CD`.

La fenêtre relancée à 1280 × 820 confirme l’écran `editing-studio`, les onglets `editing-studio`, `home`, `browser`, le dock droit `browser` et CEF `running`, sans erreur, avec Google actif. La [capture egui après correction](post-fix-egui-frame-1280x820.png), SHA-256 `8089F44F719B4CFD0398BD3AFA891EA8D8571234FC383308C45958945E09735F`, montre environ 772 points disponibles au Studio et le dock commençant à x=794. Les quatre onglets du Studio, son panneau de revue et le contenu inférieur tiennent dans la zone de gauche; aucun élément pointé par les flèches ne passe sous le dock.

Le PNG egui ne capture pas les pixels de la fenêtre enfant CEF : la zone blanche de la capture n’indique pas que Google est absent. Le statut live confirme que Google est la page active. `cargo check`, `rustfmt --check` et `git diff --check` passent; aucun test automatisé n’a été exécuté. La build standard n’active pas la fixture optionnelle `gui-diagnostics`.
