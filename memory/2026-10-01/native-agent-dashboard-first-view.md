# Accueil agent-first de Track Content Desktop

## Contexte

Le 1er octobre 2026, pendant la migration native de `/tools`, l’accueil egui était centré sur le catalogue des modules. Les plans, opérations et historiques existaient déjà dans les écrans Production et Opérations, mais n’étaient pas réunis dans la première vue.

## Symptôme observé

À l’ouverture, l’utilisateur voyait le contexte projet, des raccourcis et le catalogue. L’état des tâches, les exécutions récentes et les échecs exigeaient d’ouvrir d’autres écrans.

## Cause confirmée

`home_screen` n’appelait pas le chargement de l’historique et ne présentait ni `current_plan`, ni les opérations enregistrées, ni les exécutions du pont de scripts.

## Résolution

- `native/track-content-desktop/src/app.rs` charge les plans, opérations, artefacts et historiques de scripts à l’arrivée sur l’accueil, au changement de projet, à la demande et au plus toutes les 15 secondes.
- Le nouvel aperçu indique la progression du plan, les quatre premières tâches incomplètes, les trois exécutions récentes de chaque source et jusqu’à cinq échecs ou étapes à reprendre. Le catalogue reste en dessous.
- Le résumé utilise les statuts réellement produits par `worker.rs`; il n’interprète pas les états inconnus comme terminés.
- `native/track-content-desktop/docs/tool-parity.md` marque cette surface comme partielle et précise que la validation visuelle reste à faire.

## Prévention

Ne pas charger SQLite à chaque image egui; rafraîchir sur changement de projet, explicitement ou avec un délai borné. Garder les statuts alignés sur le worker et distinguer les échecs enregistrés d’une validation métier universelle.

## Validation

- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml dashboard_progress_tests -- --nocapture` : 2 réussis.
- `cargo test --locked --jobs 4 --manifest-path native/track-content-desktop/Cargo.toml` : 92 réussis, 0 échec, 1 ignoré.
- `git diff --check` : code 0.
- `cargo fmt --check` n’a pas pu s’exécuter : le composant `rustfmt` n’est pas installé dans ce toolchain.

## Limites / risques

La vue est un aperçu limité aux tâches et exécutions les plus récentes; elle ne remplace pas l’historique complet. Le comptage d’états n’est pas une validation métier universelle. La fenêtre egui Release et le paquet installable n’ont pas été vérifiés après cette modification; la migration des 18 modules reste incomplète.
