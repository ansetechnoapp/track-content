# Studio de montage — audit des onglets de chronologie — 22 novembre 2026

## Périmètre et constat

L’audit porte sur la rangée d’onglets au-dessus de la timeline de Montage vidéo. La capture live pré-correction, prise sur le build Desktop ouvert en 1920 × 1028, montre les commandes existantes dans l’état enregistré : deux chronologies, l’onglet actif, son menu, le bouton + de la timeline, les filtres Médias et le bouton + des sources visibles. Elle confirme que ces éléments étaient déjà présents et visibles à l’écran; elle ne contient pas assez d’onglets pour éprouver le débordement.

La capture est conservée dans le profil local, pas dans le dépôt : [PNG de référence](C:/Users/kevin/.track-content/TrackContent/Desktop/agent-snapshots/c222c0af70292020a62c38276765efb8e3a96f50c2fc35b5d101bad2fc387af7.png), SHA-256 05b65575ddef843ed67d564a13b7ce5cac56b7b246cfbe92b04603a9350c700c. Le statut Desktop consulté après restauration indique dirty=false et saving=false.

Le code crée une rangée à largeur fixe, alloue les onglets de gauche à droite et découpe leur contenu au bord de la barre. Avec assez de chronologies, les onglets de fin deviennent inaccessibles. Les titres longs peuvent également empiéter sur les contrôles voisins.

## Proposition et contrat

La maquette déterministe montre uniquement cette rangée dans le thème natif existant, avec douze chronologies synthétiques. La rangée défile horizontalement quand son contenu dépasse le viewport, garde le nouvel onglet actif visible après changement d’ordre ou de sélection, et tronque le titre au bord de son onglet. Le nom complet reste disponible dans l’infobulle. À une seule chronologie, la rangée reste masquée comme aujourd’hui.

Les contrôles existants gardent leur emplacement et leur comportement : clic pour basculer, menu contextuel pour renommer/dupliquer/définir la chronologie principale/supprimer, et sélection active sur fond relevé. La barre de défilement n’apparaît qu’en cas de débordement.

## Comparaison code ↔ capture et revue de la maquette

- La capture live correspond au build et à l’état observés dans la fenêtre; son projet demeure enregistré. Elle confirme le contraste, la hauteur générale, les labels Chronologie 01/02 et le menu de la sélection active.
- La source confirme que les noms proviennent de l’état de chronologie et que clic, menu, épinglage et suppression sont gérés dans le propriétaire chronology_tabs.rs.
- La maquette conserve ces labels et contrôles, et n’ajoute que le défilement et l’ellipse du nom long. Les chronologies 07 à 12 et le nom long sont explicitement synthétiques.
- La proposition est une coupe de composant pour un défaut de débordement, pas une refonte du Studio. Elle ne prétend pas prouver un geste natif.

## Audit, corrections et validation — 22 novembre 2026

L’audit du code a corrigé le débordement des onglets et la perte d’accès aux chronologies de fin : la rangée défile horizontalement, garde l’onglet actif visible après changement de sélection, d’ordre ou de largeur, et tronque le titre selon sa largeur mesurée; le nom complet reste dans l’infobulle. La barre de défilement est conditionnelle. Les contrôles existants et le cas à une seule chronologie restent inchangés.

La revue a aussi corrigé trois défauts de comportement : Windows masquait la cause de l’erreur du montage derrière un statut générique; un message temporaire d’attente restait affiché après une suppression réussie; et une synchronisation externe déjà lancée pouvait réintroduire une chronologie dont la suppression était en cours. Le libellé Windows expose maintenant l’erreur, la suppression efface uniquement les messages d’attente concernés, et la synchronisation en vol est annulée/ignorée pendant la suppression.

**Preuves code et tests :** les 9 tests du module `capcut_chronology_tests` passent (9 réussis, 0 échec), dont les tests de synchronisation externe et de nettoyage des erreurs. Le filtre large a exécuté 773 tests : 770 réussis, 2 échecs hors chronologies et 1 ignoré. Les deux échecs concernent `editing_studio::script_visuals` (`local_media_must_remain_inside_the_media_hub_and_match_its_hash` et `transfer_all_dry_run_then_confirm_inserts_three_verified_images_at_requested_times`) : les sous-processus demandent plus de ressources que le budget hérité de leur processus parent. `rustfmt --edition 2024 --config skip_children=true --check` passe pour les cinq fichiers Rust concernés, et `git diff --check` passe.

**Limite visuelle :** la capture live pré-correction ci-dessus atteste deux chronologies et les commandes déjà présentes; elle n’éprouve pas le débordement. La [maquette déterministe](./proposal-chronology-tabs-overflow-980x140.png) reste une proposition, pas une capture du binaire. La capture post-build n’a pas été produite : le build `gui-diagnostics` attendait le verrou Cargo détenu par une autre session `cargo run`; cette session a été laissée intacte. Aucun clic ni changement n’a été effectué dans le projet utilisateur; le statut restauré était `dirty=false`, `saving=false`.
