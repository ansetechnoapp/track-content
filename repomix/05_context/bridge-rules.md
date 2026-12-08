# Bridge Rules - Track Content Desktop (Rust)

## Synchronisation bidirectionnelle automatique
- **Local -> Cloud :** toute modification locale (edition, ajout, suppression, git pull, rollback, .bridge-scope.txt) est detectee automatiquement avec anti-rafale (4s) et republiee dans `05_context/` uniquement si le SHA-256 du contenu change.
- **Pilotage du scope depuis le Cloud :** ecrire une liste de chemins relatifs (1 par ligne, ou `FULL` pour reinitialiser) dans `05_context/scope-request.txt`. Le watcher met a jour `.bridge-scope.txt`, regenere `codebase-snapshot.md` et supprime `scope-request.txt` automatiquement.
- **Etat temps reel :** `04_reports/bridge-status.json` indique l'etat du watcher (idle/syncing/building), le scope actif et le dernier SHA-256 publie.
- **Cloud -> Local :** tout `.zip` depose dans `03_bundles/` est verifie (integrite ZIP + SHA-256 + detection de conflit), sauvegarde dans `.bridge-backups/`, applique en local, controle par Cargo, puis rapporte dans `04_reports/bridge-report.md`.

## Stack active
- Application desktop native Rust sous `native/track-content-desktop/` (Rust edition 2024, rust-version 1.90, eframe/egui 0.33.3, wry, rusqlite).
- Le code React/web historique (app/, components/, db/, worker/) est abandonne : ne jamais y toucher ni proposer de code React/Next.js.
- Compilation, tests et execution ont lieu uniquement en local via `scripts/bridge-watch.ps1`.

## Contexte fourni dans 05_context/
- `codebase-index.md` : arbre complet des fichiers suivis du perimetre actif avec leur taille.
- `codebase-snapshot.md` : code source du perimetre actif (mode courant : Cible (.bridge-scope.txt / -Scope) : native/track-content-desktop/browser-runtime/src/host.rs, native/track-content-desktop/browser-runtime/src/session_contexts.rs, native/track-content-desktop/browser-runtime/src/placement.rs, native/track-content-desktop/src/sites/flow_browser/local_surface.rs) avec son `Snapshot SHA-256` en en-tete.
- `bridge-rules.md` : ce fichier de contrat minimal.

## Contrat de livraison (03_bundles/)
- Deposer uniquement un `.zip` SemVer (ex. `tc_v0.1.0_scope.zip`) contenant les chemins relatifs exacts depuis la racine du depot.
- Inclure a la racine du zip `release-manifest.json` : `{"summary": "...", "delete": ["chemin/relatif"], "baseSnapshotSha256": "(optionnel)"}`.
- Perimetre accepte : `native/track-content-desktop/{src,resources,tests,schemas,docs,packaging,browser-runtime,renderer-runtime,build.rs}`.
- UI v2 : sources Svelte/TS/CSS sous `native/track-content-desktop/resources/ui-v2/src/` ; `resources/ui-v2/dist/` (bundle genere) et `resources/ui-v2/parity/` (shell egui de reference) sont exclus du snapshot.
- REGLE ABSOLUE UI v2 (non transgressible, autorite: `memory/agents/07-logiciel-de-bureau.md`) : migration stricte 1:1 de l'interface `egui` existante (jamais de refonte de zero). Conserver exactement les memes dispositions, emplacements, libelles francais, boutons, options, caracteristiques, comportements, actions, menus, raccourcis et etats. Corriger uniquement : (1) typographie DirectWrite/ClearType nette, (2) physique d'interaction (transitions douces, inertie, ombres multi-couches), (3) finition a ilots arrondis et gouttieres nettes sans bordures 1 px omnipresentes ni cyan agressif. Toujours comparer l'ancien (`egui`) et le nouveau (`--ui=v2`) controle par controle avant livraison. Toujours livrer les sources `resources/ui-v2/src/` synchronisees avec `resources/ui-v2/dist/index.html` (outillage `pnpm` exclusivement).
- Ne pas modifier Cargo.toml (ignore sans -AllowCargoToml).

## Qualite et modularite
- Checks locaux automatiques : `cargo check --manifest-path native/track-content-desktop/Cargo.toml --all-targets`, `cargo clippy --manifest-path native/track-content-desktop/Cargo.toml --all-targets -- -D warnings`, `cargo test --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop`.
- Modularite : placer chaque nouvelle responsabilite dans un sous-module coherent; ne pas grossir les fichiers centraux deja lourds (`app.rs`, `editing_studio_composition_ui.rs`, `composition_editor.rs`, `timeline_edit.rs`, `storage.rs`, `sites.rs`).
- Scripts `.ps1` en ASCII pur uniquement.