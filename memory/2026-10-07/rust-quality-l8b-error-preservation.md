# L8b — Préservation des erreurs Dossiers et scheduler

## Contexte

Le suivi Rust après L8a a vérifié quelques frontières à risque où des erreurs de lecture ou de décodage pouvaient devenir une absence générique. L’audit a examiné les chemins legacy de Dossiers, le contrôle des baux hérités, les sorties JSON enregistrées par Sites et la lecture du corps HTTP dans l’espace Web Tools.

## Symptôme observé et cause confirmée

- `dossiers.rs` ouvrait un payload legacy avec `.ok()?` puis convertissait également toute erreur `serde_json` en `None`. Un fichier inaccessible ou une panne de lecture devenait donc indiscernable d’un JSON mal formé ou d’un contenu non reconnu, qui est archivé selon le comportement existant.
- `worker.rs::verify_inherited_lease` réduisait l’échec de `fs::read` et celui de `serde_json::from_slice` à `None`. Après cinq secondes, le worker ne signalait que l’absence du PID. La publication tardive du fichier est attendue; les erreurs de lecture et de JSON ont besoin d’un diagnostic distinct.
- L’audit agent a relevé deux cas à traiter en L8c : `sites.rs` convertit aussi bien JSON `NULL` que JSON non décodable en valeur absente pour `outputs`; `tools_web_workspace.rs` remplace une erreur de lecture de corps HTTP par une chaîne vide alors que le statut est disponible. Ils ne sont pas modifiés dans L8b.

## Modifications et décisions

- `parse_legacy_work_payload` renvoie maintenant `Result<Option<_>, String>`. L’ouverture et les erreurs d’E/S de `serde_json` gardent le chemin et la cause; le JSON mal formé garde le résultat `None` historique, sans modifier le classement ni l’archivage des payloads inconnus.
- Le helper testable `verify_inherited_lease_file` laisse `NotFound` réessayable pendant la fenêtre de cinq secondes à intervalles de 50 ms. Les autres erreurs E/S et les erreurs JSON gardent chemin et cause et sont rendues à l’expiration; un enregistrement valide sans le PID attendu reste refusé avec le message existant. Un enregistrement lisible efface une erreur temporaire antérieure.
- Les cas de `NULL` versus JSON invalide dans Sites et d’échec de lecture du corps HTTP sont reportés au lot L8c, avec leurs critères dans le plan. Cela évite de changer plusieurs contrats de stockage et de reprise dans un seul lot.

## Pratiques générales et choix du projet

**Pratique générale :** ne pas fusionner absence attendue, valeur optionnelle, corruption de données et panne d’E/S lorsqu’elles appellent des réponses différentes. `Result` conserve la cause; `serde_json::Error::is_io` permet de séparer les erreurs de flux des erreurs de syntaxe ou de fin de données.

**Décision Track Content :** seul `NotFound` est transitoire pendant la publication du bail hérité. À l’expiration, la lecture doit nommer le fichier et exposer la cause; un bail décodé mais qui ne prouve pas l’enregistrement du PID reste bloqué.

Sources officielles vérifiées le 7 octobre 2026 :

- [Rust Book — gestion des erreurs](https://doc.rust-lang.org/book/ch09-00-error-handling.html) : propagation explicite des erreurs avec `Result`.
- [serde_json — `Error::is_io`](https://docs.rs/serde_json/latest/serde_json/error/struct.Error.html#method.is_io) : distingue l’erreur d’E/S d’un flux des erreurs de données/syntaxe.
- [Rust std — `io::ErrorKind`](https://doc.rust-lang.org/std/io/enum.ErrorKind.html) : la catégorie `NotFound` permet de reconnaître l’absence réessayable sans analyser le texte.

## Validation

- `cargo test --offline` sous bail `cargo-target:native-track-content-desktop` : **238 réussis, 0 échec, 1 ignoré** (239 au total). Les cas couvrent panne de lecture et JSON mal formé Dossiers, fichier de bail d’abord absent puis publié, erreur E/S, JSON invalide, et bail valide sans le PID attendu.
- `cargo clippy --offline --all-targets --message-format=json` sous le même verrou : code de sortie 0. Le run rapporte 358 warnings dans l’état courant du crate; aucun n’est sur les lignes ajoutées pour le helper du worker ou les tests L8b. Un avertissement dans `worker.rs` sur un test antérieur (`ErrorKind::Other`) demeure hors du diff.
- `rustfmt --edition 2024 --check` sur les sept fichiers Rust touchés par L8a/L8b : passe. `git diff --check` : passe; Git affiche des avertissements de normalisation LF/CRLF sur plusieurs fichiers locaux.
- Les commandes Cargo étaient hors ligne et partageaient le verrou du target. `Cargo.lock` n’a pas été modifié. Le contrôle `--locked` n’a pas été utilisé, car `Cargo.toml` porte une modification locale préexistante.

## Limites et suite

Les deux chemins corrigés ont des tests déterministes; aucun scheduler réel, worker détaché, service HTTP ou base Sites réelle n’a été sollicité. L8b est terminé. L8c doit préserver `NULL` autorisé tout en exposant le JSON corrompu, puis conserver le statut HTTP et la cause si le corps ne peut pas être lu. Le rendu de la politique de reprise devra suivre les règles existantes; aucun changement de contrat CLI ou de persistance ne doit être implicite.
