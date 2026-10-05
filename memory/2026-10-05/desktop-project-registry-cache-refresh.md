# Relecture du cache des projets Desktop — 5 octobre 2026

**Correction après la nouvelle capture :** le seul rafraîchissement ne résolvait pas le problème. Codex et le logiciel lancé normalement utilisaient deux bases à cause de la redirection AppX. La promesse d’affichage n’était pas étayée par un essai de fenêtre. Voir [la résolution et les vérifications suivantes](desktop-project-coordinator-resolution.md); ce texte conserve le diagnostic intermédiaire.

## Contexte

L’utilisateur a demandé que les dossiers canoniques `project/` apparaissent dans Track Content Desktop et que les agents LLM les synchronisent automatiquement à mesure que les projets sont ajoutés. La capture de l’écran **Projets** montrait zéro actif et zéro archivé après une erreur de synchronisation avec le code 1.

## Symptôme observé

L’audit en lecture seule `pnpm run project:registry-audit`, lancé au début de la tâche, a compté sept dossiers canoniques et sept lignes dans `project_registry` SQLite Desktop (six actifs, une archivée). Il a aussi signalé une divergence CapCut sur `00000003` et Studio/D1 indisponible (`fetch failed`). La capture affichait pourtant zéro ligne.

## Cause confirmée

Le gestionnaire d’écran chargeait la projection persistée au démarrage et après une synchronisation réussie, mais pas après une synchronisation échouée ni avant la tentative périodique suivante. Une fenêtre déjà ouverte pouvait donc conserver en mémoire une liste vide même si le cache SQLite contenait les sept projets. Le runner ne conservait que le message générique « a échoué avec le code 1 » dans l’état d’échec, bien qu’il journalise aussi `stderr`.

## Résolution

- L’écran **Projets** relit maintenant la projection SQLite avant chaque tentative de synchronisation et après un échec.
- Les lignes du cache restent visibles lorsque Studio/D1 est indisponible, avec un avertissement explicite que leur correspondance actuelle avec `project/` et Studio/D1 n’est pas vérifiée. Une liaison qui était vérifiée est décrite comme une observation de la dernière synchronisation, et non comme un contrôle frais.
- Le statut d’échec affiche la dernière ligne `stderr` du run, afin de présenter la cause de précontrôle au lieu du seul code de sortie.
- La synchronisation reste automatique au démarrage et périodique; après un succès, elle revient toutes les 60 secondes, après un échec elle réessaie dans 30 secondes. Les commandes agent `projects list`, `projects show` et `agent context` déclenchent aussi leur pré-synchronisation prévue.
- Les consignes racine et `project/AGENTS.md` demandent désormais à l’agent d’appeler `projects sync` puis de vérifier `projects list` après chaque création réussie, sans attendre une demande séparée.

## Prévention

Toujours distinguer une projection Desktop persistée d’une synchronisation actuellement confirmée. Garder le cache lisible lors d’une panne de source, mais marquer ses liaisons comme non vérifiées et conserver l’échec visible. Ne pas appliquer de projection d’identité tant qu’une source requise est indisponible.

## Validation

- Audit du registre : sept dossiers canoniques; sept lignes SQLite Desktop, dont six actives et une archivée; Studio/D1 non vérifié et écart CapCut `00000003` signalés.
- `cargo check --locked --jobs 2` réussi sous bail du scheduler partagé (4 096 Mio estimés, 2 threads, verrou `cargo-native`).
- `git diff --check` ciblé réussi.
- `rustfmt --check` sur le fichier `app.rs` entier n’est pas propre à cause de nombreux blocs préexistants non formatés dans le fichier partagé; aucun reformat global n’a été appliqué.
- Aucun test automatisé ni essai de fenêtre Desktop n’a été exécuté.

## Limites

Studio/D1 n’a pas répondu pendant l’audit, donc aucune nouvelle synchronisation n’a pu confirmer la parité actuelle. Le titre CapCut de `00000003` reste divergent et n’a pas été modifié. Le comportement visuel de la correction reste à observer dans une fenêtre reconstruite.
