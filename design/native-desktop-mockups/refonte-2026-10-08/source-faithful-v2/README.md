# Étape intermédiaire v2 — fidélité des états

Les SVG/PNG ci-dessous sont des **propositions de composition**, pas des captures de l’application. Ils reprennent les données, états et libellés des captures utilisateur du 8 octobre 2026 et du build diagnostique. Cette étape corrige plusieurs erreurs de fidélité de la première galerie, mais elle garde encore presque la géométrie du shell courant. L’utilisateur demande une refonte de zéro : la v2 n’est donc **pas approuvée comme direction finale ni comme base d’implémentation**. La prochaine passe doit reconstruire la navigation et l’espace de travail de façon nettement distincte.

La direction choisie pour cette passe est une surface sombre bleu ardoise, une hiérarchie de travail plus éditoriale et des états de panneau clairement séparés. Les réglages Clair / Sombre / Automatique du logiciel restent à conserver; la galerie présente le thème sombre observé dans la capture native utilisateur. Le réagencement ne supprime ni ne renomme les commandes existantes.

## États du shell natif

| État | Proposition PNG | Source |
|---|---|---|
| Accueil · projet actif · Terminal à droite et menu `+` ouvert | [PNG](native/home-active-terminal-right.png) | [SVG](native/home-active-terminal-right.svg) |
| Navigateur intégré docké à droite | [PNG](native/browser-docked-right.png) | [SVG](native/browser-docked-right.svg) |
| Navigateur intégré agrandi | [PNG](native/browser-expanded.png) | [SVG](native/browser-expanded.svg) |
| Terminal docké en bas · session arrêtée | [PNG](native/terminal-bottom-session.png) | [SVG](native/terminal-bottom-session.svg) |
| Terminal docké en bas · Ports | [PNG](native/terminal-bottom-ports.png) | [SVG](native/terminal-bottom-ports.svg) |
| Infobulle `Projets` du rail | [PNG](native/navigation-rail-tooltip.png) | [SVG](native/navigation-rail-tooltip.svg) |
| Outils web · WebView locale indisponible · Ports en bas | [PNG](native/tools-service-offline.png) | [SVG](native/tools-service-offline.svg) |
| Nouvelle production · profil « Explication de données » | [PNG](native/production-profile-data.png) | [SVG](native/production-profile-data.svg) |

## Preuves actuelles

- Capture native utilisateur de l’accueil sombre, projet actif et Terminal à droite : reçue dans la conversation, pas copiée dans le dépôt.
- Captures utilisateur de l’intégration navigateur (dockée et agrandie), du Terminal inférieur, des Ports et de l’état /tools hors service : mêmes conditions; les valeurs d’adresses/ports/PID restent volontairement omises.
- [Paroles et transcription du build diagnostique](../observations/build-current/speech-current.png) : profil isolé, thème clair par défaut, aucun projet ni brouillon CapCut. Elle prouve uniquement les contrôles rendus dans cet état.
- Les libellés et comportements non visibles dans ces captures sont relus depuis leurs propriétaires Rust; l’inventaire de chaque page reste à compléter.

## Correspondances de commandes et décisions

- Shell, modes, menus, onglets, rail et affichage des panneaux : `native/track-content-desktop/src/app/shell_ui.rs`.
- États de projet, navigation et préférences d’agencement : `native/track-content-desktop/src/app/app_state.rs` et `native/track-content-desktop/src/app/workspace_screens_ui.rs`.
- Navigateur intégré : `native/track-content-desktop/src/tools_web_workspace.rs` et propriétaires d’état correspondants.
- Terminal et panneau inférieur : `native/track-content-desktop/src/terminal.rs` et `native/track-content-desktop/src/app/shell_ui.rs`.
- Accueil : `native/track-content-desktop/src/app/shell_ui.rs` et les fonctions de rendu de l’accueil appelées depuis ce shell.
- Rails : six destinations métier sont affichées par icônes; Paramètres reste séparé. Le panneau adjacent reste consacré à la recherche, aux 18 modules et aux deux ressources Stickman. Le rail `Sites et médias` n’apparaît pas dans le relevé de code courant.
- Le résumé du projet réutilise les valeurs visibles dans la capture utilisateur. Les messages d’exécution et d’erreur correspondent à la même capture; aucun résultat supplémentaire n’est ajouté.
- Les adresses, ports et PID de la table Ports sont dynamiques; ils ne sont pas reproduits. Les tirets signalent cette omission dans les maquettes.

## Direction de présentation

- Le contexte projet reste dans la carte de travail et ne remplace pas les onglets de panneau.
- Le plan vide devient une zone calme distincte; activité et erreurs partagent une seule colonne de revue afin de réduire le quadrillage du premier brouillon.
- Terminal, Navigateur et panneau inférieur restent des surfaces dockables distinctes. L’état agrandi du navigateur conserve une commande visible pour restaurer la disposition.
- Les icônes du rail sont dessinées avec les noms accessibles déjà portés par les boutons; la maquette ajoute un état d’infobulle `Projets`.
- La maquette du mode Outils web garde le WebView clair, car cette surface est une page web. Son bandeau de mode, le message CDP/service, le terminal et le panneau Ports sont les états de la capture utilisateur.

## Mouvement

La première passe ne promet pas d’animation nouvelle. Si l’agencement eframe le permet sans retarder l’accès aux commandes, l’ouverture/fermeture d’un panneau peut utiliser un glissement de 120–160 ms en ease-out; sinon le changement reste immédiat. Le hover du rail peut faire apparaître son infobulle immédiatement. Le logiciel n’expose pas de réglage réduit-motion dans l’inventaire actuel.

## État du gate

Ces huit états prouvent la reprise des contrôles et des états, pas l’acceptation de la nouvelle architecture. Les destinations natives, les 18 modules, les ressources détaillées et les 19 routes `/tools` n’ont pas encore leurs maquettes fidèles. **Aucun code UI ne doit changer avant que chaque page et chaque état matériel du périmètre soient représentés par un PNG et un relevé de contrôles vérifié.** Voir l’[audit de comparaison](../COMPARISON-AUDIT.md) pour les écarts avec les six captures utilisateur et le constat de géométrie trop proche.
