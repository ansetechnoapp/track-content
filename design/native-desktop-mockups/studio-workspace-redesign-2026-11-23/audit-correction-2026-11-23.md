# Audit et corrections — Cockpit CapCut

Audit final du 23 novembre 2026 sur l’implémentation du cockpit Montage vidéo / Visuels.

## Défauts confirmés et corrigés

- **Création d’une deuxième chronologie avant persistance du premier montage vierge.** Après un échec de sauvegarde, le premier montage pouvait quitter l’état actif et ne plus être réessayable. La création de `Chronologie 02` attend maintenant la confirmation de sauvegarde de `Chronologie 01`; en cas d’échec, le premier montage reste actif, sale et réessayable. Deux tests couvrent le chargement vide mémoire-only et l’échec de la première sauvegarde.
- **Retour visuel trompeur au glisser-déposer.** La carte n’affiche « Relâcher pour importer » que si l’import est réellement permis; un test couvre le cas bloqué.
- **Reprise de chargement absente sous Windows.** L’erreur détaillée et le bouton « Réessayer le chargement » apparaissent maintenant dans le corps du Studio Windows.
- **Ratio ancien non pris en charge affiché comme 16:9.** Les dimensions existantes restent visibles et le ratio est indiqué comme personnalisé tant que la personne ne choisit pas 16:9 ou 9:16; un test couvre le 4:3.
- **Seuil compact incohérent dans Frame Review.** Un test existant échouait car le code exigeait 900 points alors que le panneau prévisualisation/planche tient dès 364 points (200 + 160 + 4). Le layout utilise maintenant ce minimum calculé; le seuil minimal a un test explicite.

## Validation automatisée

- `cargo fmt --manifest-path native/track-content-desktop/Cargo.toml -- --check` : réussi.
- `git diff --check` : réussi; Git signale seulement ses conversions habituelles LF→CRLF.
- `cargo test --locked --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --format terse` : **1 353 tests réussis, 0 échec, 4 ignorés**.
- `frame_review_stage_keeps_preview_and_board_accessible_at_compact_sizes`, relancé seul après correction : réussi.

## Preuves visuelles et limites

Le bundle diagnostique est `81388d6c465077af72e8ef195d4d61f07efb5e100c9f72f419d017db27774953`; SHA-256 de l’exécutable : `c060debfecce2ff8f89e21c25e427fab756dc71d6e20597d1c74fcb01ff1f1b1`. Le manifeste du bundle porte le SHA-256 `11b4d52783bbbb04f24b999b6036819faf9c259109192dcc92eb22163cd0f1bc`. Le binaire a été compilé avec `gui-diagnostics`, sans erreur; six avertissements `dead_code` subsistent.

| Surface | Capture à 1280 × 820 | SHA-256 PNG |
|---|---|---|
| Montage vidéo | [PNG](post-audit-corrections-2026-11-23/montage-video/editing-studio-montage-video.png) · [manifeste](post-audit-corrections-2026-11-23/montage-video/snapshots.json) | `9459b752b82065d44852f671d16dc468213e786429383b5626fb843053c18779` |
| Visuels | [PNG](post-audit-corrections-2026-11-23/visuels/editing-studio-script-visuals.png) · [manifeste](post-audit-corrections-2026-11-23/visuels/snapshots.json) | `3a7c0c1c96b2914feeeaccb1d83e0acd609e2c58e2587383034c5c4a497cca60` |

La revue des images confirme les quatre panneaux du cockpit, l’import dans Médias, le ratio dans Détails, l’invite de timeline et l’accès direct à la galerie Visuels avec son action d’import de montage. **Défaut visuel restant :** à 1280 × 820, Montage conserve environ 160 px de fond vide sous la piste; la hauteur utile ne rejoint pas encore la maquette.

Les deux manifestes indiquent le même exécutable, la fixture `empty-workspace` isolée, `fixtureRevisionUnchanged: true`, `actionParityTested: false` et `releasePackageTested: false`. Les PNG ont été inspectés après capture (`visualInspectionComplete: true`). Aucune action native, aucun glisser-déposer réel, aucune fenêtre Release et aucune sauvegarde utilisateur ne sont couverts par ces images; le Desktop vivant était arrêté.
