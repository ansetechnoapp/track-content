# Navigateur — afficher directement la page active — 14 octobre 2026

## Portée et références

La [capture annotée](user-annotated-areas.png) montre trois entrées dans le rail vertical, une grande zone de page vide, puis le champ egui « Adresse Web ou chrome://bookmarks/ » et l’état des favoris encadrés en rouge. Les trois pièces jointes sont des captures d’écran de l’interface; les cadres vert, bleu et rouge sont des annotations visuelles de la demande, pas des instructions extraites d’un document. L’identité du build des captures n’est pas disponible.

## Captures fournies

- [Navigateur intégré dans l’espace de production](user-workspace-with-browser-dock.png)
- [Navigateur en plein écran](user-full-browser.png)
- [Détail des zones annotées](user-annotated-areas.png)

La comparaison avec le code confirme que le champ egui et « Aller » sont une interface de secours, affichée tant que la barre native Chromium n’est pas prête. Les entrées du rail sont des pages CEF distinctes, pas des onglets décoratifs : leur sélection active la page CEF correspondante. Le runtime émet l’erreur « La restauration des pages CEF est invalide ou déjà en cours. » depuis la garde `BeginRestore`; `FlowBrowser::sync` la traite comme une erreur fatale et ferme la session. Cela laisse le rail visible au-dessus d’un viewport vide.

## Maquette pré-code

![Proposition : rail vertical conservé, page CEF active dans le viewport, barre egui supprimée](browser-direct-page-proposal.png)

La maquette représente un écran `Navigateur` à 1280 × 820 px avec trois pages de démonstration. Leurs titres et le contenu de page sont synthétiques; en production, le rail reprend les titres et adresses CEF réels. La barre native Chromium, qui fait partie du viewport, conserve son adresse et ses commandes. La barre de secours egui et son message d’état de lecture réussie disparaissent. Le rail et les commandes de fermeture/sélection restent présents.

La page visible reprend l’apparence du CEF actif dans les captures précédentes du projet, notamment la capture de la page d’accueil Google dans [le dossier de référence du Navigateur](../navigator-error-feedback-2026-10-14/README.md). Cette composition est une proposition visuelle, pas une capture du build utilisateur.

## Contrat d’implémentation

- Ne plus rendre le champ egui « Adresse Web ou chrome://bookmarks/ », « Aller » ni l’état informatif « État persistant des favoris CEF lu » dans le navigateur partagé.
- Garder les favoris et la navigation dans la barre native Chromium; garder le bouton « Favoris » et les messages d’erreur/reprise existants.
- Conserver le rail vertical, les identifiants de pages, les titres et les adresses CEF, la création et la fermeture d’une page.
- Au clic sur une entrée, activer cette page CEF et afficher son contenu dans le viewport principal. Le contenu actif remplit le rectangle à droite du rail et de sa poignée.
- Rendre la commande de démarrage d’une restauration idempotente pendant et après l’acceptation du même plan, afin qu’un doublon ne ferme pas la session active ni ne remette sa progression à zéro.
- Ne pas effacer ni réécrire une sauvegarde d’onglets à cause d’une restauration en cours.

## Revue

La maquette a été comparée aux libellés visibles de la capture utilisateur et aux propriétaires de code `src/sites.rs`, `src/sites/browser_tab_rail.rs`, `src/sites/flow_browser/embed.rs`, `src/sites/flow_browser.rs` et `browser-runtime/src/host.rs`. Elle retire uniquement le chrome de secours demandé. Les trois titres de démonstration sont explicitement synthétiques; les pages et les commandes réelles restent celles du code CEF.

## Audit du code et capture post-build

- `compact_browser_ui_impl` ne dessine plus le champ egui ni **Aller**. Le statut informatif de lecture réussie des favoris est masqué; les états nécessitant une reprise gardent leur bouton d’action. Le rail et l’activation des pages existantes ne changent pas.
- Le client marque désormais le plan de restauration avant d’ajouter ses commandes à la file. L’hôte conserve l’identité du plan accepté et ignore un `BeginRestore` identique pendant et après son exécution; les plans incompatibles restent des erreurs.
- Le runtime CEF a été reconstruit par `browser-runtime/build.mjs --incremental`. `cargo check --locked --offline --jobs 2` du binaire Desktop réussit. Le build Desktop normal réussit sous un bail de 2 Gio et deux fils CPU; SHA-256 du binaire : `45e39c5e0ca0d5b366c8aed2b8f5836466bab3a2589df1fab969e66dacd97321`. Le build `gui-diagnostics` réussit avec SHA-256 `57e62c818e39b498460a6c0bbf2494bd564c83e995986136239c4485f428f76f`; Cargo signale des avertissements d’éléments Flow inutilisés déjà présents, sans avertissement sur les changements de cette fiche. `rustfmt --check` ciblé et `git diff --check` réussissent. Aucun test n’a été lancé.
- La [capture post-build 1280 × 820](../../../work/gui-diagnostics/browser-direct-page-2026-10-14/post-build-57e62c8/browser-tabs-wide-dock.png) a été inspectée. Elle confirme que le champ et **Aller** ont disparu de l’interface egui. Son profil temporaire affiche un avertissement de favoris à reprendre; la capture egui n’inclut pas les pixels de la fenêtre enfant CEF. Elle ne prouve donc pas à elle seule le contenu web visible après la restauration. La maquette ci-dessus illustre l’état visé, tandis que la capture utilisateur ne permet pas d’identifier son build.
