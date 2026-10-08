# Reprise de validation L8g — 8 octobre 2026

## Contexte

Le [rapport initial L8g](../2026-10-07/rust-quality-l8g-dossier-write-lock.md) avait laissé le lot ouvert après une suite à **267 réussis, 1 échec et 1 ignoré**. L’échec signalé était `ui_theme::tests::density_configures_global_spacing`, avec `[8, 6]` au lieu de `[6, 5]`. L’objectif de cette reprise était de vérifier si cet échec persistait avant d’autoriser L13.

## Symptôme observé et cause

La première tentative Cargo dans l’état de travail actuel n’a pas compilé : la branche `Icon::Stop` de `src/shell_icons.rs` retournait `ShapeIdx`, alors que les autres branches du `match` renvoyaient `()`. Cette modification locale, non indexée et étrangère au verrou L8g, provenait des changements d’icônes déjà présents dans le dossier partagé.

La branche `Icon::Stop` a été entourée d’un bloc et l’appel `painter.rect_filled(...)` terminé par un point-virgule. Cela conserve les autres changements d’interface et permet de compiler le binaire de tests.

Après cette correction, le test ciblé `ui_theme::tests::density_configures_global_spacing` passe **1/1**, puis la suite complète passe **268 réussis, 0 échec et 1 ignoré**. `ui_theme.rs` n’a pas été modifié. L’échec historique n’est donc pas reproduit dans l’état courant; les éléments disponibles ne permettent pas d’en confirmer la cause. Aucun lien causal avec L8g n’est établi.

## Validation

Toutes les commandes Cargo ont attendu le bail partagé `cargo-target:native-track-content-desktop`; aucune compilation n’a été lancée en parallèle avec le build qui détenait d’abord ce verrou.

- `cargo test --offline --locked --jobs 2 --bin track-content-desktop ui_theme::tests::density_configures_global_spacing -- --exact --nocapture` : **1 réussi**.
- `cargo test --offline --locked --jobs 2 --bin track-content-desktop -- --test-threads=2` : **268 réussis, 0 échec, 1 ignoré**.
- `cargo clippy --offline --locked --all-targets --jobs 2 --message-format=json` : code **0**, 354 diagnostics d’avertissement sur tous les targets; aucun avertissement ne vise le nouveau code du verrou. Les avertissements `dossiers.rs` et `app/dossier_ui.rs` concernent des blocs préexistants; `shell_icons.rs` signale aussi `clippy::too_many_arguments` dans le code d’icônes hors L8g.
- `rustfmt --edition 2024 --config skip_children=true --check src/dossiers.rs src/app/dossier_ui.rs src/shell_icons.rs` : passe.
- `git diff --check` et `git diff --cached --check` sur ces fichiers : passent; Git affiche seulement ses avis habituels de conversion LF/CRLF.
- Les validations Cargo étaient hors ligne et verrouillées par `--locked`; aucune base utilisateur, aucun projet réel, WebView2 ou partage réseau n’a été touché.

## Résolution et état

Le fichier OS permanent sous `local_app_data_root/locks/dossiers/` reste le verrou partagé pour création, import appliqué, notes et exports internes. Les limites du protocole décrites dans le rapport initial restent valides.

L8g est **validé et terminé** sur le code courant. La suite complète passe; l’échec antérieurement observé n’a pas été reproduit et sa cause demeure inconnue. L13 peut commencer. Aucun changement n’a été ajouté au staging et aucun commit n’a été créé.
