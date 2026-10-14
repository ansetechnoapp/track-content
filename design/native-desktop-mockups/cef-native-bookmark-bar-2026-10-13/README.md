# Barre de favoris native — cible et preuve technique

La cible reprend les pixels de la barre Chromium montrée dans la vidéo utilisateur, au-dessus du contenu du dock actuel. Le navigateur doit fournir les liens, dossiers, menus contextuels, déplacement et commandes de visibilité. Aucun contrôle de favoris n’est redessiné dans egui.

La [maquette](native-bookmark-bar-target.png) est un montage statique : shell du build `9914e963…` sur un profil synthétique et rangée native extraite de la vidéo. Les libellés de cette référence ne constituent pas des données à importer. Elle ne prouve pas la prise en charge par CEF.

Comparaison avant Rust : les commandes de navigation, la sélection/import médias, le projet, le diagnostic et le rail de pages correspondent à la capture live. Le seul ajout prévu est la surface de favoris appartenant à Chromium; elle réduit la hauteur du document. Menus et focus doivent rester fournis par le navigateur.

L’essai de préférence sur l’hôte enfant actuel conserve `bookmark_bar.show_on_all_tabs=true` et lit les favoris synthétiques, mais n’affiche pas leur barre. Le code Chromium 154 réserve cette vue aux fenêtres de navigateur normales : les BrowserView CEF Views sont créés en type popup, qui ne prend pas en charge la barre. L’étape technique vérifie donc une fenêtre Chrome normale créée et contrôlée par le runtime CEF existant avant d’activer une nouvelle intégration.

L’intégration doit conserver le profil et les callbacks CEF, ne transférer aucune session de Chrome/Edge, vérifier PID/parent/DPI, puis qualifier les menus, le clavier, les pages, les contrôles médias et les deux docks avec pixels réels.
# Variante après qualification du runtime : navigation native

`native-navigation-target.png` compose la capture réelle du prototype CEF normal
du 13 octobre (`native-chrome-owner-render-2026-10-13/initial.png`). Les favoris
Exemple et Dossier test sont synthétiques. Cette image reste une maquette.

Changement intentionnel par rapport à la première cible : la barre d'adresse,
Retour, Avancer, Recharger, l'étoile Chromium et son menu restent natifs et visibles.
Cela préserve Ctrl+L, Ctrl+D et la navigation au clavier. Leurs doublons egui sont
masqués uniquement lorsque la vue native est prête. Le champ d'ouverture reste
disponible avant son lancement. Favoris, Ouvrir, le rail de pages, les commandes
Sélectionner les médias / Importer et leurs états restent accessibles.

Revue avant code : comparaison avec sites.rs/compact_browser_ui et la capture du
prototype ; aucun favori ni gestionnaire egui ajouté. La première maquette demeure
une exploration de la barre seule. La variante retenue conserve les commandes
natives pour leur accessibilité. Le test HWND et pixels du prototype intact passe
en dock droit avec des largeurs sous 516 px, après correction du placement Win32.
La zone native visible sera mesurée par UI Automation, sans taille de barre codée
en dur. Les preuves finales devront provenir de captures du binaire reconstruit.

## En-tête compact retenu

`compact-native-target.png` est comparé au code et à la capture du prototype
`native-chrome-cropped-right-v2`. Les commandes et le sélecteur de projet restent
visibles. Une fois CEF prêt, les conseils répétitifs deviennent des infobulles ;
le statut de synchronisation normal reste dans les diagnostics. Les erreurs,
lectures périmées, reprise de transfert, sélection, import et résultats restent
affichés. Ce changement intentionnel rend de la hauteur à la page en dock bas.
Revue avant Rust : labels des boutons, rail de pages, navigateur natif, étoile,
dossier et débordement conservés ; aucune gestion de favoris créée dans egui.

## Suppression de la bande signalée par l’utilisateur

`inline-native-target.png` est revue avant la correction finale de sites.rs et
flow_browser/ui.rs. Elle conserve Favoris, Ouvrir, Sélectionner les médias,
Importer et Choisir un projet sur une rangée qui se replie quand le dock rétrécit.
Le navigateur et le rail remontent sous cette rangée ; erreurs et progression
restent affichées lorsqu’elles existent. La bande des onglets Chromium est
physiquement hors du conteneur enfant CEF, et n’est plus masquée par une région
de fenêtre supérieure. La capture annotée de l’utilisateur du 13 octobre montre
le défaut précédent ; le prototype `native-chrome-viewport-*` valide la correction
de l’hébergement avec des captures et mesures Win32 réelles dans les deux docks.

## Validation finale du code compilé

Les [captures et rapports](validation/README.md) proviennent de fenêtres réelles avec un profil de test local. La [capture du dock inférieur](validation/bottom-initial.png) est revue face à la zone encadrée en vert : aucune bande d’onglets ni marge grise ne subsiste au-dessus de l’adresse Chromium. La [capture compacte du dock droit](validation/right-compact.png) conserve les boutons repliés, le rail et le débordement natif des favoris. Les pixels de ces preuves ne sont pas retouchés.

Les deux ancrages passent la mesure HWND et les pixels après réduction, agrandissement et 240 mouvements continus chacun. Les API Chromium ont ajouté, modifié, déplacé et supprimé les favoris; l’enregistrement natif a été constaté pendant l’exécution, puis le cache Desktop a reconnu la liste vide. Le menu contextuel, la popup avec son opener et le retour du plein écran ont été vérifiés. Les lectures de fichier absent et invalide gardent le dernier état valide, puis reviennent à `synchronized` après rétablissement. La suite Rust passe à **347 réussis, 0 échec, 1 ignoré**. La connexion Google Flow et l’import authentifié de médias restent hors de cette qualification locale.

