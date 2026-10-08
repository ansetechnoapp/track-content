# L8f — Nettoyage temporaire et erreurs secondaires

## Contexte

Le lot a poursuivi l’audit Rust centré sur les erreurs, en se concentrant sur les copies temporaires de migration SQLite et les fichiers de remplacement dans Dossiers, Comparaison et les flux d’assets Desktop.

## Symptômes observés

- Les chemins de migration supprimaient une copie temporaire après usage sans communiquer l’échec de suppression. Une migration pouvait donc réussir tout en laissant un résidu silencieux, ou échouer sans que le nettoyage secondaire soit visible.
- Plusieurs chemins de remplacement de fichier pouvaient perdre l’erreur de nettoyage ou de rollback derrière l’échec primaire. Dans un cas important, l’index était déjà publié et seul le retrait de sa sauvegarde échouait; retourner un échec aurait décrit à tort l’opération métier comme non publiée.
- Le destructeur de `DossierCreationLock` ignore encore l’erreur de retrait du verrou. Ce cas est isolé pour L8g, car `Drop` ne peut pas rendre une erreur à son appelant.

## Cause confirmée

Les chemins utilisaient des suppressions best-effort (`let _ = ...`) ou des résultats secondaires non conservés. Or le nettoyage intervient après une opération primaire dont le résultat peut déjà être irréversible ou publié; il faut donc conserver les deux causes et tenir compte du point de publication.

## Résolution

- `migrate_with_temporary_cleanup` centralise le résultat de migration et le nettoyage. `NotFound` compte comme nettoyé; si migration et nettoyage échouent, le message conserve l’erreur primaire, le chemin temporaire et la cause secondaire. Si la publication de destination a réussi mais que seul le retrait de la copie échoue, l’opération reste réussie et un avertissement explicite est émis.
- Les chemins temporaires de Dossiers et Comparaison conservent le contexte des erreurs primaire et secondaire. Les remplacements d’index distinguent l’échec de publication d’une suppression de sauvegarde après publication. La création/import Dossiers transporte l’avertissement jusqu’au rapport et à l’interface; elle ne supprime pas un dossier dont l’index a déjà été publié.
- Les assets temporaires Desktop conservent les erreurs de publication et de nettoyage, et les appels de fonctions passés en callbacks utilisent des closures explicites pour rester compatibles avec les diagnostics de Clippy sur Rust 1.90.
- Le plan ajoute L8g pour corriger et valider le cycle de vie du verrou de création Dossiers avant de passer à L13.

## Pratiques générales et décisions du projet

**Pratique générale :** conserver l’erreur primaire et ajouter le chemin ainsi que toute erreur secondaire utile. `NotFound` peut être traité comme un état déjà nettoyé lorsque l’invariant le permet. Après une publication réussie, un nettoyage secondaire échoué doit être présenté comme un avertissement si l’état métier publié demeure valide; il ne faut pas annoncer un échec de publication. La gestion d’erreurs de Rust et les recommandations d’API demandent des erreurs compréhensibles par l’appelant et leur propagation plutôt qu’un abandon silencieux.

**Décision Track Content :** avant publication, un échec de nettoyage s’ajoute à l’erreur primaire et doit nommer le résidu. Après publication d’une migration ou d’un index, le succès métier est conservé et le résidu est signalé comme avertissement. Les rapports Dossiers et l’interface portent cet avertissement; les migrations Desktop le consignent sur stderr. Les erreurs de libération du verrou de création restent à résoudre au lot L8g.

Sources officielles consultées :

- [Rust Book — gestion des erreurs](https://doc.rust-lang.org/book/ch09-00-error-handling.html) : propagation et traitement explicite des erreurs attendues.
- [Rust API Guidelines — erreurs](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err) : une erreur doit donner à l’appelant les éléments nécessaires pour comprendre et traiter l’échec; ce principe est appliqué ici aux frontières internes sans en faire un contrat externe.
- [`std::io::ErrorKind`](https://doc.rust-lang.org/std/io/enum.ErrorKind.html) : classification par type (`NotFound`) plutôt que par texte.

## Validation

- `cargo test --offline --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2`, sous `tools/resource-scheduler.mjs` et le verrou `cargo-target:native-track-content-desktop` : **268 réussis, 0 échec, 1 ignoré**.
- `cargo clippy --offline --locked --all-targets --jobs 2 --message-format=json --manifest-path native/track-content-desktop/Cargo.toml`, sous le même verrou : code de sortie 0, aucune erreur, 358 diagnostics d’avertissement tous targets. Clippy reste informatif selon la décision #11; ce compte est une observation de l’état partagé, pas une comparaison stricte avec les lots antérieurs.
- `rustfmt --edition 2024 --config skip_children=true --check` passe sur `app.rs`, `app/comparison_ui.rs`, `comparison.rs`, `dossiers.rs` et `storage.rs`. Les vérifications ciblées `git diff --check` et `git diff --cached --check` passent sur les fichiers suivis du lot.
- Cargo a été exécuté hors ligne; `Cargo.lock` n’a pas été modifié. Les validations utilisent des fixtures temporaires; aucune base utilisateur, production, projet réel ou brouillon CapCut n’a été modifié.

## Limites et suite

Le contrôle `cargo fmt --check` au niveau du crate trouve aussi des écarts de formatage dans des modules hors du périmètre L8f; le contrôle ciblé sur ses fichiers passe et ces autres modules n’ont pas été reformatés. L’audit avait isolé le verrou de création Dossiers pour L8g; le [rapport L8g](rust-quality-l8g-dossier-write-lock.md) consigne le remplacement par un verrou OS partagé pour les écritures Dossiers concernées. Une vérification globale `git diff --check` signale aussi une ligne vide finale dans le fichier préexistant `memory/2026-10-07/agent-script-runner-l10a.md`; ce fichier hors lot n’a pas été modifié. L’état partagé contient des changements déjà présents dans l’index; ce lot n’a rien ajouté à l’index.
