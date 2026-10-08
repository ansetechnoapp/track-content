# L8a — Diagnostics stderr et intégration du lecteur vidéo

## Portée et constat

Reprise de la priorité Rust de Desktop après les lots L0–L8. Le dépôt était déjà modifié par plusieurs travaux en cours; les changements hors de cette correction ont été conservés. La première compilation a révélé trois intégrations cassées dans ces changements locaux : appel au nom précédent du lecteur vidéo, test utilisant `tools_lifecycle_url` sans l’importer, et normalisation d’une URL `file:///...` en une adresse HTTPS. La lecture stderr du pont Node utilisait `lines().flatten()`, ce qui abandonnait les erreurs de lecture; l’accumulation n’avait pas de limite de ligne.

## Modifications et décisions

- Le lecteur stderr utilise `BufRead::fill_buf`/`consume` sur les octets, tolère `Interrupted`, remplace les séquences UTF-8 invalides pour garder le diagnostic, limite le contenu utile d’une ligne à 8 Kio (+ un octet possible pour CRLF) et continue à drainer le reste. Une erreur fatale garde sa cause et le fragment déjà reçu.
- Le tail conserve au plus 40 lignes et coupe chaque diagnostic à 2 000 octets sur une frontière UTF-8. stdout reste le protocole JSON-lines; les avertissements stderr ne deviennent pas des réponses JSON. Le schéma `bridge.error` ne change pas.
- L’URL d’un navigateur accepte les schémas explicites HTTP(S) seulement. Les formes de domaine sans schéma restent HTTPS et `example.net:8080` reste accepté. Les messages du cycle de vie Desktop continuent à n’accepter que l’origine locale et le chemin `/tools`.
- L’appel du lecteur est passé au nouvel adaptateur `start_video_player(Stickman, false)`; le test importe explicitement le prédicat lifecycle privé dans son module.

## Pratiques générales et choix du projet

**Pratique générale :** limiter la mémoire d’un flux au moment de sa lecture et garder la cause d’une erreur d’E/S. La documentation standard Rust précise que `fill_buf` renvoie un résultat E/S, que le buffer vide marque EOF et que `consume` ne doit pas dépasser les octets disponibles. Le livre Rust et ses API Guidelines recommandent de ne pas jeter l’erreur lorsqu’une cause aide l’appelant.

**Décision Track Content :** stderr est un flux de diagnostic; il ne fait pas partie du contrat stdout. Le pont garde un tail de taille fixe pour l’afficher uniquement si le processus se termine en erreur. Les plafonds empêchent un seul message ou un grand nombre de lignes de rendre la mémoire non bornée. La navigation visible dans Sites et le message IPC local sont deux contrôles séparés.

Sources vérifiées le 7 octobre 2026 :

- [Rust std — `BufRead::fill_buf`](https://doc.rust-lang.org/std/io/trait.BufRead.html#tymethod.fill_buf) et [`consume`](https://doc.rust-lang.org/std/io/trait.BufRead.html#tymethod.consume) : buffer d’octets, EOF et erreurs de lecture.
- [Rust Book — gestion des erreurs](https://doc.rust-lang.org/book/ch09-00-error-handling.html) : choix et propagation de `Result`.
- [Rust API Guidelines — erreurs](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err) : messages qui conservent un contexte utile.

## Validation

- `cargo test --offline` sous bail `cargo-target:native-track-content-desktop` : **233 réussis, 0 échec, 1 ignoré** (234 au total). Inclut erreurs de lecture stdout/stderr, ligne très longue, UTF-8 invalide, frontière CRLF, URL `file:`, `data:`, `javascript:` et `ftp:`, domaine avec port et séparation entre navigation et IPC.
- `cargo clippy --offline --all-targets --message-format=json` sous le même verrou : code de sortie 0; aucun avertissement pour `script_bridge.rs`. Des avertissements Clippy restent dans d’autres modules et n’ont pas été promus en seuil bloquant.
- `rustfmt --edition 2024 --check` sur les cinq fichiers Rust touchés : passe. `git diff --check` : passe.
- Aucun `Cargo.lock` n’a été modifié; aucune donnée SQLite, D1 ou CapCut n’a été lue ou écrite par ces validations.

## Limites et suite

La normalisation et les contrats IPC sont vérifiés par tests unitaires; aucune WebView2 réelle ni aucun processus Node installé n’a été démarré. L8a est terminé. Le prochain lot, L8b, audite les frontières Rust qui peuvent réduire des erreurs E/S, JSON ou processus à `None` ou à une valeur par défaut, puis traite un chemin précis avec cause observable et test injectable. L11 D1/Drizzle reste prévu après cette priorité Rust.
