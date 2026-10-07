# Audit et premier lot de réforme qualité Rust

## Contexte

Projet Track Content Desktop, 7 octobre 2026. Audit du code Rust natif puis premier lot de correction sur les erreurs perdues aux frontières du pont Node et de FFprobe. L’application utilise un workspace partagé; un changement indépendant était également présent dans `app.rs` pendant la validation et a été conservé.

## Symptôme observé

- Le lecteur du pont Node ignorait les lignes stdout qui n’étaient pas du JSON valide ainsi que les erreurs de lecture. Une requête pouvait alors attendre son délai de cinq minutes sans recevoir la cause immédiate.
- Le helper `read_bounded` du worker quittait sa boucle sur toute erreur `Read`, comme s’il avait atteint EOF. FFprobe pouvait ainsi être analysé à partir d’une sortie incomplète.
- L’inventaire avant le lot L1 comptait 47 fichiers et 75 673 lignes; l’état actuel en compte 75 784 après les 111 lignes nettes ajoutées par les corrections et tests. `app.rs` contient 358 champs dans `TrackContentApp` et fait 29 014 lignes; `storage.rs` concentre 44 méthodes marquées `pub` dans un module privé. C’est une dette de structure à traiter progressivement.

## Cause confirmée

Dans `script_bridge.rs`, le lecteur faisait `if let Ok(value) = serde_json::from_str(...)` et abandonnait silencieusement les erreurs. Dans `worker.rs`, `read_bounded` regroupait `Ok(0)` et `Err(_)` dans la même branche de sortie. Ces branches perdaient les causes au lieu de les transmettre à `request()` ou à `inspect_media_file()`.

## Résolution

- Le pont utilise maintenant `forward_json_lines`, qui émet un événement `bridge.error` immédiat avec numéro de ligne et cause pour le JSON invalide ou l’échec de lecture. Le contrat existant de `request()` reste inchangé.
- `read_bounded` renvoie `std::io::Result`; le worker joint les deux lecteurs et ajoute un contexte distinct pour stdout et stderr avant de propager l’erreur. La limite de taille et le signal de troncature restent inchangés.
- Des tests de non-régression couvrent les deux erreurs du pont, l’erreur après lecture partielle et le comportement EOF/troncature de FFprobe.
- La référence et le plan durables sont dans [rust-quality-reform.md](../../native/track-content-desktop/docs/rust-quality-reform.md).

## Prévention

Ne jamais traiter une erreur d’E/S comme une fin normale de flux. Aux lecteurs asynchrones, publier une erreur structurée vers le consommateur qui attend; aux frontières de processus, préserver à la fois le contexte fonctionnel et la cause technique. Les validations Cargo doivent attendre la fin des écritures sur l’arbre partagé et prendre le verrou scheduler.

## Validation

- `cargo test --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=2` : 206 réussis, 0 échec, 1 test local D1 ignoré. Les quatre nouveaux cas sont compris dans ce total.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop` : réussi; cinq avertissements `dead_code` restent dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`.
- `rustfmt --edition 2024 --check` sur `script_bridge.rs` et `worker.rs` : réussi après formatage ciblé; `git diff --check` : réussi.
- `cargo fmt -- --check` global échoue encore sur des écarts préexistants dans plusieurs modules. `cargo clippy` n’a pas pu être exécuté : `cargo-clippy.exe` n’est pas installé pour le toolchain Rust 1.90.

## Limites / risques

Le test D1 réel est ignoré sauf si une sauvegarde locale est explicitement configurée. Aucun test GUI ou WebView2 n’est requis par ce lot. La suite Rust a été exécutée avec une modification indépendante de `app.rs` présente dans l’arbre; cette modification et les notes UI associées n’ont pas été éditées dans ce lot.
