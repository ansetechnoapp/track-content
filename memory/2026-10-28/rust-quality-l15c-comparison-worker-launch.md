# L15c — Démarrage récupérable des workers Comparaison

Date : **28 octobre 2026**

**Statut : six conversions C2 compilées; correction finale du nettoyage d’avis vérifiée par rustfmt et diff check, compilation de suivi en attente du scheduler; L15c reste ouvert.**

## Constat vérifié

La mémoire du 15 octobre décrivait les opérations Comparaison comme restant à sortir du thread UI. Le code courant a depuis évolué : chargement de projet, inspection média, sélection/import de fichier, sauvegarde de fiche et export sont déjà exécutés dans des workers. Cette actualisation vient d’une inspection des sources actuelles, pas d’une déduction à partir de l’ancien rapport.

Les six workers étaient toutefois créés avec `std::thread::spawn` depuis les actions UI. La documentation standard précise que cette fonction panique si l’OS refuse de créer le thread; `std::thread::Builder::spawn` retourne au contraire un `io::Result`. Une pénurie de ressources pouvait donc fermer l’application avant que l’erreur soit affichée ou que l’état « en cours » soit rétabli.

Le relevé Rust du jour compte **176 fichiers et 177 780 lignes** entre le binaire natif et `browser-runtime`. Les mesures et le plan détaillé sont tenus dans [`rust-quality-reform.md`](../../native/track-content-desktop/docs/rust-quality-reform.md). La taille dirige l’ordre de lecture, sans seuil automatique d’extraction.

## Correction appliquée

Dans `native/track-content-desktop/src/app/comparison_ui.rs`, les six démarrages (chargement, inspection, sélecteur de fichier, import, sauvegarde et export) utilisent maintenant des threads nommés via `Builder::spawn`.

- Un refus de lancement efface les récepteurs et drapeaux de chargement, annulation ou progression qui décrivent une tâche qui n’existe pas; le sélecteur retire aussi son avis de progression.
- L’écran affiche l’erreur système et retire l’avis de progression.
- Le chargement marque explicitement le projet comme ayant échoué; il ne relance pas en boucle à chaque frame. La reprise reste une action UI.
- Le travail des workers, les transactions, les contrôles de révision et le format des messages restent inchangés.

## Recherche de pratiques — généralités et choix du projet

Les recommandations générales vérifiées confirment :

- `eframe::App::update` peut être appelé à chaque repaint, de nombreuses fois par seconde; les I/O lentes restent donc hors de ce chemin. Source : [eframe 0.33.3 — `App`](https://docs.rs/eframe/0.33.3/eframe/trait.App.html).
- `Builder::spawn` expose l’échec du lancement dans `io::Result`, alors que `thread::spawn` panique sur cet échec. Sources : [Rust std — `thread::Builder`](https://doc.rust-lang.org/std/thread/struct.Builder.html#method.spawn) et [Rust std — `thread::spawn`](https://doc.rust-lang.org/std/thread/fn.spawn.html).
- Les erreurs récupérables doivent être retournées et communiquées afin que l’appelant puisse rapporter ou reprendre l’action. Source : [Rust Book — gestion des erreurs](https://doc.rust-lang.org/book/ch09-00-error-handling.html).
- Les modules suivent la responsabilité et les dépendances; la taille seule ne justifie pas un nouveau module ou crate. Source : [Rust Book — organisation des projets](https://doc.rust-lang.org/book/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html).
- `rust-version` déclare le toolchain pris en charge et `Cargo.lock` stabilise la résolution; Clippy doit utiliser le même toolchain que la compilation. Sources : [Cargo — `rust-version`](https://doc.rust-lang.org/cargo/reference/rust-version.html), [Cargo — résolution](https://doc.rust-lang.org/cargo/reference/resolver.html) et [Clippy — intégration continue](https://doc.rust-lang.org/clippy/continuous_integration/index.html).
- Les déclarations FFI sont des imports non vérifiés et l’Édition 2024 requiert `unsafe extern`. Source : [Rust Reference — blocs externes](https://doc.rust-lang.org/reference/items/external-blocks.html).
- David Tolnay documente les options `thiserror` et `anyhow`; elles restent des choix possibles, pas des dépendances obligatoires pour Track Content. Sources : [thiserror](https://github.com/dtolnay/thiserror) et [anyhow](https://github.com/dtolnay/anyhow).

Le choix propre au projet est plus étroit : lorsqu’une action egui doit pouvoir signaler un échec de création worker, employer `Builder::spawn`, remettre l’état de l’action à zéro et proposer une reprise explicite. Garder les messages versionnés et les contextes `projectId`/révision/génération existants; ne pas ajouter de crate d’erreur pour ce changement.

## Validation

- `rustfmt --edition 2024 --config skip_children=true --check native/track-content-desktop/src/app/comparison_ui.rs` : réussi.
- `git diff --check -- native/track-content-desktop/src/app/comparison_ui.rs` : réussi.
- `cargo check --locked --offline --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi sous le scheduler partagé, bail estimé à **2 048 Mio / 2 threads**, verrou `cargo-target:native-track-content-desktop`.
- Après l’ajout du nettoyage d’avis en cas de refus du sélecteur de fichier, une compilation de suivi a attendu sans bail : la mémoire libre était de **8 063 Mio**, sous la réserve de **8 192 Mio** et le besoin de **2 048 Mio**. L’attente a été annulée; reprendre le `cargo check` lorsque le scheduler accorde ce bail. La compilation réussie ci-dessus couvre les six conversions et précède uniquement cette dernière affectation de remise à zéro.
- Cargo signale **57 avertissements** sur l’arbre courant et l’avertissement de cible double `src/main.rs`; aucun avertissement ne cite `comparison_ui.rs`. L’arbre comprend aussi des modifications non validées dans d’autres vues, donc ces avertissements ne sont pas une baseline propre.
- Aucun test automatisé ni essai dans une fenêtre n’a été exécuté. La correction compile, mais le scénario OS réel de refus de création n’a pas été injecté.

## Suite de L15c

L15c n’est pas clos. Refaire l’audit des appels de `Database::open`, fichiers, processus et canaux depuis les callbacks egui; certaines vues Studio emploient encore `thread::spawn`, donc les erreurs de création restent à inventorier. Valider les réponses obsolètes, l’idempotence des écritures, les limites d’octets, les reprises UI et une latence mesurée avant la porte de clôture. L15d, puis les audits FFI L16, cohérence/persistance L17 et registre/CapCut L18 restent derrière cette porte.
