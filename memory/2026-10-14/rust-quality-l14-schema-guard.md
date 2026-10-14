# L14 — Refus des schémas SQLite futurs

**Date : 14 octobre 2026**

**Statut : terminé et validé**

## Résultat

`Database::open_at` lit maintenant `PRAGMA user_version` juste après l’ouverture et le réglage de `busy_timeout`. Si la version dépasse `CURRENT_SCHEMA_VERSION` (v6), il retourne une erreur qui nomme les versions et demande une mise à jour de Desktop. La garde précède le changement durable `journal_mode=WAL`, le DDL, les index et les appels `ensure_*`.

Le test `opening_database_rejects_a_future_schema_without_mutating_it` remplace l’ancien test devenu inopérant : celui-ci écrivait v6, qui est désormais la version courante. Le nouveau fixture crée une base v7 en journal `DELETE`, avec une table et une ligne sentinelles. Après le refus, il confirme que la version reste 7, le journal reste `DELETE`, la ligne est intacte et la table normale `runs` n’a pas été créée.

Ce choix s’appuie sur le fait que SQLite laisse `user_version` à l’usage de l’application et ne le gère pas automatiquement ([documentation SQLite](https://www.sqlite.org/pragma.html#pragma_user_version)). La règle propre à Track Content est de refuser une structure plus récente avant toute modification, plutôt que de tenter une rétrogradation.

## Validation

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` : réussi.
- `cargo fmt --manifest-path native/track-content-desktop/browser-runtime/Cargo.toml -- --check` : réussi.
- `rustfmt --edition 2024 --check native/track-content-desktop/src/storage.rs` : réussi.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi sous le verrou Cargo partagé, avec attente bornée.
- Test ciblé `opening_database_rejects_a_future_schema_without_mutating_it` : **1 réussi**.
- Suite `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml` : **346 réussis, 0 échec, 1 ignoré**.
- Le test Cargo a affiché un avertissement de cible double pour `src/main.rs` et trois `unused_variables` dans `terminal.rs` (`row`, `sidebar`, `main`). Ils ne proviennent pas du lot L14 et sont conservés pour une revue séparée. Clippy n’a pas été lancé pendant ce lot.

## Pratiques générales retenues

| Recommandation générale | Pourquoi elle s’applique ici | Sources |
|---|---|---|
| Propager les échecs attendus avec `Result`, garder leur source et ajouter du contexte à la frontière qui le connaît. Créer des catégories typées là où l’appelant choisit un comportement. | La GUI et la CLI convertissent les erreurs internes en messages et codes versionnés. Une conversion globale des `Result<_, String>` risquerait de changer ces contrats ou d’effacer une cause utile. | [Rust `Result`](https://doc.rust-lang.org/std/result/), [Rust `Error::source`](https://doc.rust-lang.org/std/error/trait.Error.html), [Rust API Guidelines — erreurs](https://rust-lang.github.io/api-guidelines/interoperability.html#c-good-err) |
| Décomposer par responsabilité, propriétaire d’état et dépendances; la taille seule ne justifie pas une abstraction. | Le binaire a déjà extrait des domaines de `app.rs`; `storage.rs`, `dossiers.rs` et `sites.rs` concentrent plusieurs responsabilités. Leur cartographie doit précéder toute nouvelle extraction. | [Rust Book — packages, crates et modules](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html), [modules en fichiers séparés](https://doc.rust-lang.org/book/ch07-05-separating-modules-into-different-files.html) |
| Garder `App::update` et les closures de contexte courtes; effectuer requêtes, processus et I/O dans des workers, puis publier les résultats et demander un repaint. | Le thread UI appelle actuellement des ouvertures et transactions SQLite. Le `busy_timeout` de 10 secondes rend le gel observable si la base est verrouillée. C’est le prochain lot L15. | [eframe 0.33.3 — `App`](https://docs.rs/eframe/0.33.3/eframe/trait.App.html), [egui 0.33.3 — `Context`](https://docs.rs/egui/0.33.3/egui/struct.Context.html) |
| En Rust 2024, isoler les opérations `unsafe` et documenter leurs préconditions et invariants locaux. | Le runtime CEF utilise callbacks, pointeurs et handles Win32; plusieurs blocs récents n’ont pas de commentaire `SAFETY` proche, même si aucun défaut mémoire n’a été démontré. | [Rust Reference — `unsafe`](https://doc.rust-lang.org/reference/unsafe-keyword.html), [Rust 2024 — `unsafe_op_in_unsafe_fn`](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-op-in-unsafe-fn.html) |
| Vérifier ensemble MSRV, `Cargo.lock`, résolveur, targets et périmètre de Clippy. | Desktop et `browser-runtime` sont des crates séparés; leur cible Windows, leur verrou de dépendances et les features activées influent sur ce qui est effectivement compilé. | [Cargo — `rust-version`](https://doc.rust-lang.org/cargo/reference/rust-version.html), [Cargo — lockfile](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html), [Cargo — résolveur](https://doc.rust-lang.org/cargo/reference/resolver.html), [Clippy — CI](https://doc.rust-lang.org/clippy/continuous_integration/index.html) |

## Constats à traiter dans les lots suivants

1. **P1 — appels bloquants depuis l’interface.** `SitesWorkspace::poll` ouvre SQLite sur les minuteries, tandis que recherche, transition de job, erreurs de supervision et migration des favoris utilisent aussi la base depuis des callbacks/polls. Le rafraîchissement du registre projet et la persistance de résultats Comparaison sont également dans les chemins `App::update`. Les boutons et les échéances restent concernés même quand l’écran Sites est caché. Le lot L15 doit couvrir ces callsites et les autres écrans avant d’être validé.
2. **P2 — FFI CEF.** La revue a relevé des commentaires `SAFETY` manquants dans `browser-runtime/src/host.rs`, `native_chrome.rs`, `native_metrics.rs` et `src/sites/flow_browser/{embed,windows}.rs`. Les durées de vie des chaînes CEF examinées sont statiques; il s’agit d’écarts documentaires, pas d’une preuve de défaut de sûreté. L’export C ABI `RunWinMain` et le timeout de création de fenêtre restent à examiner.
3. **P2 — état publié et résultat rapporté.** La création Dossiers peut publier les fichiers puis renvoyer `Err` si l’audit SQLite échoue. L’import navigateur valide un premier snapshot, relit le fichier pour l’aperçu et peut reprendre les compteurs du second. La classification des erreurs Sites dépend encore de texte. Ces frontières sont regroupées dans L17 avec tests d’injection et de concurrence.
4. **P2 — chemins CEF.** Le démarrage prépare profil/fichiers et crée un processus dans un chemin appelé par l’UI; `WindowReady` peut être replanifié sans échéance propre au runtime. Il faut vérifier l’arrêt et le nettoyage quand la fenêtre n’est jamais prête.
5. **Portée d’audit.** Les callbacks `capture`, `capcut`, `media`, `voice` et certaines opérations de démarrage n’ont pas tous été parcourus. Les risques confirmés sont fondés sur les callsites inspectés; ils ne représentent pas encore un audit exhaustif de 133 fichiers Rust.

Les lots ordonnés et critères d’acceptation sont maintenus dans [le plan de réforme Rust](../../native/track-content-desktop/docs/rust-quality-reform.md). L’ordre courant après L14 est L15 UI/runtime, L16 FFI CEF, L17 erreurs et persistance, L18 registre/CapCut, puis L19 réaudit des couches non Rust.
