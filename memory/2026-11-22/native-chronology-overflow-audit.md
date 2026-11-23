# Audit des onglets de chronologie — 22 novembre 2026

## Faits observés

La rangée fixe de chronologies de **Montage vidéo** ne permettait plus d’atteindre les onglets de fin lorsque leur nombre dépassait la largeur disponible. Des noms longs pouvaient empiéter sur les contrôles voisins. L’inspection live pré-correction montre deux onglets et les contrôles existants, mais ne permet pas d’observer ce débordement. Le projet était enregistré; après restauration, le statut Desktop indiquait `dirty=false` et `saving=false`.

La revue du code a relevé trois problèmes supplémentaires : le statut Windows n’exposait pas la cause de l’erreur de montage; un message temporaire d’attente persistait après une suppression réussie; et un résultat de synchronisation externe déjà en vol pouvait réintroduire la chronologie pendant sa suppression.

## Cause et résolution

Les onglets étaient posés dans une rangée à largeur fixe sans viewport défilant ni mesure du texte. Ils utilisent maintenant un `ScrollArea` horizontal, un suivi de l’ancre active après changement de sélection/ordre/largeur et une ellipse mesurée; le nom complet est accessible dans l’infobulle.

Le statut Windows inclut la cause d’erreur dans son infobulle. Une suppression réussie efface uniquement les messages transitoires de suppression/réordonnancement. Lors du début de suppression, la synchronisation externe en vol est annulée; ses résultats et les nouveaux polls sont ignorés jusqu’à la fin; la suppression confirmée garde l’identifiant supprimé hors de la liste courante.

## Validation

- `capcut_chronology_tests` : 9 réussis, 0 échec, 0 ignoré. Les tests couvrent les gardes de suppression, la gestion des erreurs temporaires et la synchronisation externe concurrente.
- Filtre large : 773 tests, 770 réussis, 2 échecs, 1 ignoré. Les deux échecs sont hors chronologies et concernent `editing_studio::script_visuals`; ses sous-processus demandent plus de ressources que le budget hérité du processus parent.
- `rustfmt --edition 2024 --config skip_children=true --check` passe sur les cinq fichiers Rust concernés; `git diff --check` passe.
- Le build de tests a compilé les sources auditées avant l’exécution des 773 cas. La cible `gui-diagnostics` n’a pas été reconstruite : son build était en attente du verrou Cargo retenu par une session `cargo run` indépendante. Cette session n’a pas été interrompue.
- La maquette est une proposition déterministe. Aucune capture post-build du framebuffer n’est disponible. La capture live de référence présente seulement deux onglets et ne prouve pas le traitement du débordement.
- Aucun changement n’a été fait dans le projet utilisateur ouvert.

Références : [fiche d’audit et maquette](../../design/native-desktop-mockups/studio-chronologies-audit-2026-11-22/README.md), [référence UI/UX](../../native/track-content-desktop/docs/interface-ui-ux-reference.md#studio-de-montage--chronologies-et-affectation-des-pistes--22-novembre-2026).
