# L8c — Erreurs de conversion Sites et de corps HTTP

## Contexte

Après L8b, l’audit s’est concentré sur deux conversions qui effaçaient les causes : les sorties JSON des tâches Sites relues depuis SQLite et la lecture du corps d’une réponse HTTP de session dans l’espace Web Tools.

## Symptôme observé et cause confirmée

- `row_to_site_job` transformait toute chaîne `outputs_json` non décodable en `None` avec `.ok()`. Une colonne SQL `NULL` est pourtant une absence autorisée, tandis qu’une chaîne présente et invalide indique une corruption qui doit rester visible à `get_job`, `list_jobs` et `show_job`.
- Le probe HTTP utilisait `response.text().unwrap_or_default()`. Si la lecture du corps échouait, le texte vide masquait la panne et le diagnostic se rabattait sur le seul statut HTTP.

## Modifications et décisions

- La conversion Sites conserve `outputs_json IS NULL` comme `None`. Une chaîne présente passe par `serde_json::from_str`; l’échec devient `rusqlite::Error::FromSqlConversionFailure` sur la colonne 8 avec l’erreur serde_json encapsulée. Les méthodes de lecture Sites ajoutent ensuite leur contexte habituel.
- Le probe Web transmet désormais le résultat de `response.text()` à un adaptateur diagnostique. En cas d’échec, `SESSION_HTTP_BODY_READ_FAILED` présente le statut HTTP et la cause de `reqwest`. La règle de reprise existante reste inchangée : statut 5xx transitoire, statut 4xx terminal.
- Aucun schéma CLI ni colonne SQLite ne change. Les nouvelles fonctions de diagnostic restent internes à la session WebView.

## Pratiques générales et choix du projet

**Pratique générale :** distinguer un champ SQL absent d’une valeur sérialisée corrompue et conserver l’erreur de lecture d’une réponse réseau. `Result` permet à l’appelant d’exposer la cause dans sa couche appropriée.

**Décision Track Content :** `outputs_json` demeure optionnel par `NULL`; JSON mal formé n’est jamais présenté comme une absence normale. Pour le probe de session, le statut continue de déterminer la reprise même si le corps est illisible, tout en exposant désormais la panne de lecture.

Sources officielles vérifiées le 7 octobre 2026 :

- [Rust Book — gestion des erreurs](https://doc.rust-lang.org/book/ch09-00-error-handling.html) : propagation de `Result` plutôt que suppression de l’erreur.
- [serde_json — `Error::is_io`](https://docs.rs/serde_json/latest/serde_json/error/struct.Error.html#method.is_io) : différencie les erreurs de flux des erreurs de syntaxe et de données.
- [reqwest — `Response::text`](https://docs.rs/reqwest/latest/reqwest/struct.Response.html#method.text) : lecture du corps renvoie un `Result<String>` et peut échouer.
- [rusqlite — `FromSqlConversionFailure`](https://docs.rs/rusqlite/latest/rusqlite/enum.Error.html#variant.FromSqlConversionFailure) : rapporte une erreur de conversion depuis une colonne SQL et conserve une cause d’erreur source.

## Validation

- `cargo test --offline` sous bail `cargo-target:native-track-content-desktop` : **243 réussis, 0 échec, 1 ignoré** (244 au total). Trois tests vérifient SQL `NULL`, JSON valide et JSON mal formé; deux tests injectent une panne de lecture de corps et vérifient le statut, la cause et le choix de reprise 503/401.
- `cargo clippy --offline --all-targets --message-format=json` sous le même verrou : code de sortie 0; 358 warnings informatifs dans l’état local du crate et aucun dans les plages modifiées de L8c.
- `rustfmt --edition 2024 --check` sur les sept fichiers Rust suivis en L8a–L8c : passe. `git diff --check` : passe, avec avertissements de normalisation LF/CRLF sur d’autres changements locaux.
- Cargo a travaillé hors ligne; `Cargo.lock` n’a pas été modifié. Le mode `--locked` n’a pas été utilisé, car `Cargo.toml` porte une modification locale préexistante.

## Limites et suite

Les tests HTTP injectent les résultats de lecture dans l’adaptateur et ne sollicitent pas un serveur ou un corps réseau tronqué. Les tests Sites utilisent une requête SQLite en mémoire pour exercer le convertisseur de ligne, pas une base projet. Aucun WebView2 ni service D1 n’a été démarré. L8c est terminé; la suite Rust doit auditer les frontières de reprise et de persistance dans les modules encore concentrés avant la reprise de L12 Vectorize.
