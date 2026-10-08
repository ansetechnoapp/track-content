# L8e — Révisions actives et erreur secondaire Dossiers

## Contexte

Après le probe de vie worker, l’audit ciblé a vérifié deux frontières de persistance indépendantes : le chargement de la révision SQLite courante et le cas de concurrence pendant l’installation d’un artefact importé dans Dossiers.

## Problèmes confirmés

- `load_project_revision` utilisait un `INNER JOIN` entre `projects` et `project_revisions`. Un projet actif dont la révision courante n’existait plus disparaissait donc comme un projet absent ou archivé; l’appelant recevait une erreur générique, sans identifier l’incohérence de révision.
- Après l’échec de `fs::rename`, la vérification d’une destination concurrente utilisait `hash_regular_file(...).ok()`. Une erreur de lecture ou un fichier destination non régulier se transformait en absence de correspondance et l’erreur de hash était perdue derrière le seul échec de renommage.

## Modifications

- Le chargement de révision utilise `LEFT JOIN`, lit séparément la révision courante du projet, la révision jointe et son contenu, puis produit des erreurs distinctes pour projet absent/archivé, ligne de révision absente, contenu absent et JSON invalide.
- La sémantique SQLite du `LEFT JOIN` conserve la ligne gauche et renvoie des colonnes droites `NULL` quand la ligne correspondante manque; cela expose l’incohérence sans écrire ni réparer la base. L’index, le schéma et le contrat de retour `(revision, Value)` restent inchangés.
- Le chemin de renommage Dossiers ajoute un helper de résolution testable. Une destination apparue pendant la course est idempotente seulement si sa taille et son SHA-256 correspondent. En cas de destination divergente ou illisible, le diagnostic contient l’erreur primaire de renommage et le résultat du contrôle secondaire.
- Aucun identifiant projet, statut persistant ou protocole CLI n’est modifié.

## Pratiques générales et choix du projet

**Pratique générale :** une jointure ne doit pas faire disparaître la donnée dont on veut diagnostiquer l’absence; conserver le côté gauche avec `LEFT JOIN` permet de distinguer absence d’association et absence de l’entité. Une erreur secondaire ne doit pas remplacer l’erreur primaire, mais doit rester visible avec son contexte.

**Décision Track Content :** un projet actif sans sa révision courante est une incohérence de persistance, pas une absence normale. Pour une copie concurrente, seul un contenu intégralement vérifié peut être traité comme succès idempotent; tout échec de vérification est communiqué en plus de l’échec de renommage.

Sources vérifiées le 7 octobre 2026 :

- [SQLite — `SELECT` et jointures externes](https://www.sqlite.org/lang_select.html) : pour une ligne gauche sans correspondance, `LEFT JOIN` conserve cette ligne et remplit les colonnes droites avec `NULL`.
- [Rust Book — gestion des erreurs](https://doc.rust-lang.org/book/ch09-00-error-handling.html) : propager les erreurs attendues au lieu de les ramener à une valeur par défaut.
- [Rust API Guidelines — erreurs](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err) : les erreurs doivent permettre à l’appelant de comprendre et traiter l’échec; cette recommandation d’API est adaptée ici aux frontières internes, pas présentée comme un contrat externe.

## Validation

- `cargo test --offline --jobs 2 --bin track-content-desktop -- --test-threads=2`, sous le bail du scheduler et le verrou `cargo-target:native-track-content-desktop` : **252 réussis, 0 échec, 1 ignoré**. Quatre tests couvrent la révision absente et les résultats de la course Dossiers (destination exacte, erreur de hash, contenu divergent); la suite inclut aussi les tests Windows et les garde-fous de reprise L8d.
- `cargo clippy --offline --all-targets --jobs 2 --message-format=json`, sous le même verrou : code de sortie 0; 225 avertissements informatifs dans le crate, aucun avec span dans les trois fichiers touchés (`storage.rs`, `storage/project_revisions.rs`, `dossiers.rs`).
- `rustfmt --edition 2024 --check` sur les trois fichiers Rust et `git diff --check` passent. Git signale seulement une normalisation LF/CRLF.
- Cargo est resté hors ligne; `Cargo.lock` n’a pas changé. `--locked` n’a pas été utilisé, car `Cargo.toml` porte une modification locale préexistante.

## Limites et suite

Les tests de révision utilisent une base SQLite temporaire; aucune base utilisateur n’a été inspectée ou réparée. Les tests Dossiers injectent un échec de renommage dans le helper et vérifient le contrôle de destinations temporaires; aucune importation de projet réel n’a été lancée. Aucun écran ou service externe n’a été sollicité. L8f doit traiter les erreurs de nettoyage des fichiers temporaires de migration et autres nettoyages Rust ciblés.
