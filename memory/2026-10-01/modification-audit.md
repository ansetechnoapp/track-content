# Audit des modifications du dépôt — 1 octobre 2026

## Contexte

Audit du diff de travail Track Content le 1 octobre 2026, couvrant l’application web, les outils Node, le prototype natif Rust, les scripts agents, les recettes, la mémoire et les fichiers de projet modifiés.

## Symptômes observés

- Le premier `cargo test --manifest-path native/track-content-desktop/Cargo.toml` s’arrêtait sur un délimiteur non fermé dans `app.rs`.
- Après correction du bloc, le compilateur signalait deux emprunts mutables incompatibles dans des closures egui du rendu Frame Animation.
- Le lint ciblé signalait huit variables ou imports inutilisés dans les runners et outils modifiés.
- L’export navigateur sérialisait en parallèle les éléments des tableaux et `Set`; des références répétées vers le même objet pouvaient être prises à tort pour des cycles.
- Le diff marquait tous les fichiers de `project/espace-editorial/PROJECT/0001` comme supprimés, alors que les consignes du projet demandent de garder les sources historiques à leur emplacement.
- Le compte rendu Frame Animation lié par l’index annonçait 47 tests Rust, tandis que l’exécution courante en observait 46.

## Cause confirmée

- Une déclaration `fn module_screen` supplémentaire ouvrait un bloc avant la vraie définition de cette méthode.
- Deux closures d’interface conservaient un emprunt des résultats dans `self` tout en appelant des méthodes mutables de `self`.
- Des valeurs destructurées uniquement pour supprimer une propriété, des imports `spawn` et des paramètres jamais lus déclenchaient ESLint.
- `Promise.all` parcourait des références d’objet partagées en parallèle alors que le détecteur de cycles suit les objets visités dans une même branche.
- Les suppressions historiques étaient présentes dans le working tree et contredisaient la règle de conservation de `espace-editorial/PROJECT/`.

## Résolution

- Retrait de la déclaration Rust orpheline et clonage des résultats avant de les capturer dans les closures egui.
- Suppression des imports, valeurs et paramètres inutilisés; mise à jour des appels à `resolveAgentScriptResources` pour conserver l’identifiant de projet comme argument de portée.
- Sérialisation séquentielle des éléments de tableaux et de `Set`; les références partagées sont réencodées, tandis que les vrais cycles gardent leur marqueur explicite.
- Restauration de `project/espace-editorial/PROJECT/0001` depuis l’index Git, sans toucher aux remarques utilisateur dans `project/*/users.md`.
- Mise à jour des notes et de l’index mémoire avec le décompte actuel des tests Rust et la limite de validation de ce poste.

## Prévention

- Cloner les valeurs d’état avant une closure egui qui doit muter l’application.
- Garder les fonctions de ressources limitées à leurs entrées réellement utilisées et faire passer `projectId` explicitement.
- Vérifier le statut Git des dossiers historiques avant de conclure un audit et restaurer toute suppression qui n’est pas demandée et contredit leur règle de conservation.
- Rapporter les nombres observés par la commande de validation la plus récente; garder séparés les résultats historiques et courants.
- Parcourir séquentiellement les structures qui partagent un détecteur de cycles; ne pas confondre alias d’objet et cycle réel.

## Validation réalisée

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 46/46 tests Rust réussis.
- `pnpm run typecheck` : réussi.
- Après la correction de l’export IndexedDB, `pnpm run typecheck` et ESLint sur `tools-browser-storage-export.tsx` : réussis.
- ESLint ciblé sur les composants, services, runners et scripts modifiés : réussi après correction des huit erreurs.
- Suite Node ciblée : 90 réussis, 1 ignoré, 0 échec; les quatre tests du runner Frame Animation passent.
- Le test ignoré est le rendu de fixture du runner Contact Sheets, sauté par sa garde mémoire/CPU. Cette fixture avait réussi lors d’une première exécution; l’audit final ne l’a pas forcée quand la garde ne l’admettait plus.
- `pnpm run scripts:doctor` : 46 scripts agents, 5 raccourcis et 54 commandes pnpm valides.
- `git diff --check` : aucun défaut de whitespace; avertissements Git de conversion LF/CRLF uniquement.
- Aucun média n’a été rendu et aucun projet CapCut n’a été modifié.

## Limites

- `cargo fmt --check` n’a pas pu s’exécuter, car le composant `rustfmt` n’est pas installé; aucun composant n’a été installé pendant l’audit.
- Le build global n’a pas été lancé : le poste avait 8 290 Mio libres, soit seulement 98 Mio au-dessus de la réserve système documentée de 8 192 Mio.
- Aucune validation GUI, installation autonome, insertion CapCut ou reprise après redémarrage n’a été réalisée.
