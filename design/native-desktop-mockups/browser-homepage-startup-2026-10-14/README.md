# Page d’accueil au démarrage du Navigateur — 14 octobre 2026

## Références fournies par l’utilisateur

- [État à remplacer](baseline-empty-browser.png) : le Navigateur est sélectionné, aucune page Chromium n’est ouverte et l’écran invite à cliquer sur `+`.
- [Cible approuvée](approved-browser-homepage.png) : le panneau Flow reste au-dessus du rail vertical et une vraie page s’affiche immédiatement dans Chromium.

La page `example.com` de la cible illustre une page chargée; elle ne définit pas l’adresse de départ. Le comportement implémenté utilise `https://www.google.com/` comme page d’accueil et de recherche par défaut.

## Comportement

- À la première ouverture du Navigateur, afficher la page d’accueil dans le viewport CEF. Si la restauration des onglets est activée et qu’une sauvegarde existe, restaurer ces pages; une sauvegarde contenant encore `about:blank` ouvre la page d’accueil à sa place.
- Le bouton `+` et les nouveaux onglets ouverts par CEF affichent la page d’accueil.
- Si le champ d’adresse est vide, `Ouvrir` ou `Aller` ouvre la page d’accueil. Le bouton `Favoris` continue d’ouvrir `chrome://bookmarks/`.
- La fermeture du dernier onglet conserve une page d’accueil active.
- Pendant l’initialisation, remplacer l’ancien état « Aucune page ouverte / Prêt à explorer » par « Ouverture de la page d’accueil… ».
- Conserver le panneau Flow, les commandes natives Chromium, le rail vertical, sa sélection et son redimensionnement. Le rail ne simule aucune page.

## Propriétaires du code

- `native/track-content-desktop/src/sites.rs` : démarrage à l’entrée dans Navigateur, champ vide et état d’attente.
- `native/track-content-desktop/src/sites/flow_browser.rs`, `src/sites/flow_browser/embed.rs` et `src/sites/flow_browser/session_worker.rs` : démarrage, IPC, création de la vue, supervision du processus et restauration des onglets.
- `native/track-content-desktop/browser-runtime/src/ipc.rs` : reconnexion courte au canal IPC pendant le démarrage du processus CEF.
- `native/track-content-desktop/browser-runtime/src/protocol.rs` et `src/host.rs` : transmettre l’adresse de la page d’accueil aux nouveaux onglets CEF.

## Correctif du démarrage IPC et recette — 14 octobre 2026

Le parent garde le canal IPC ouvert jusqu’au `Hello` authentifié et met une fermeture anticipée en attente; le processus CEF réessaie brièvement une connexion refusée. L’interface distingue le lancement du processus, la connexion IPC et la création de la vue, avec un délai explicite. Un seul redémarrage automatique est autorisé et attend la sortie confirmée du premier processus, ce qui libère le verrou de profil avant la reprise. Une seconde panne laisse un diagnostic et permet de relancer avec **Ouvrir**. Le profil CEF, les favoris et les onglets persistés ne sont pas réinitialisés; Google reste la page d’accueil.

**Tests et builds :** la suite native Desktop a réussi avec 373 tests, 0 échec et 1 test ignoré. `rustfmt --check` et `git diff --check` ciblés ont réussi. Le runtime CEF incrémental et le build `gui-diagnostics` ont réussi. Le binaire Desktop normal qui contient le correctif a été activé pour le prochain lancement; une fenêtre déjà ouverte doit être redémarrée.

**Recette dans une fenêtre native :** la [capture initiale](../../../work/gui-diagnostics/browser-startup-ipc-fix-2026-10-14/reports/initial.png) montre le shell réel, le panneau Flow, le rail vertical, la barre Chromium et la page dans la vue enfant CEF. Le [rapport de démarrage](../../../work/gui-diagnostics/browser-startup-ipc-fix-2026-10-14/reports/report.json) réussit avec pixels validés; une seconde ouverture du même profil diagnostique réussit aussi dans [reopened.json](../../../work/gui-diagnostics/browser-startup-ipc-fix-2026-10-14/reports/reopened.json). La recette distincte de [fermeture/réouverture et masquage/réaffichage](../../../work/gui-diagnostics/browser-startup-ipc-lifecycle-2026-10-14/reports/report.json) réussit en 31,7 s avec pixels validés et le même PID Chromium (33148) aux quatre étapes. Ce PID de recette était terminé au contrôle suivant; aucun processus utilisateur n’a été arrêté.

Ces recettes utilisent une page HTTP locale déterministe pour inspecter la vraie fenêtre CEF; elles ne valident pas le chargement distant de Google ni une connexion Google. L’adresse d’accueil Google est conservée dans le code et le profil utilisateur réel n’a pas été touché.
