# Inventaire détaillé des outils natifs et CLI Scripts — 30 septembre 2026

## Contexte

Poursuite de la migration de `/tools` vers `native/track-content-desktop` après le socle d’import. Le travail porte sur la visibilité de la parité et sur le parcours existant du module Scripts, le 30 septembre 2026.

## Symptôme observé

- Les fiches natives exposaient de brèves capacités génériques, sans distinguer réglages, précontrôles, actions, sorties et historique/erreurs.
- Le pont et l’écran natifs du registre Scripts étaient présents dans le workspace; la CLI avait déjà les commandes `scripts list/plan/run/history/show/cancel`, mais le statut du catalogue et la documentation n’étaient pas alignés.
- Une nouvelle compilation a révélé un champ de choix affichant à la fois un champ texte et un menu et réutilisant une clé déplacée.

## Cause confirmée

- `tool_catalog.rs` ne portait qu’un tableau `capabilities`; la GUI et la CLI ne pouvaient pas présenter le détail demandé pour chaque composant web.
- `agent_cli.rs` distingue les commandes `scripts`; des alias parallèles ne sont pas nécessaires. Le pont refuse les entrées inconnues et n’exécute depuis la CLI que les scripts à risque `read`.
- Dans `app.rs`, la boucle des entrées consommait `id`/`placeholder` dans la branche texte, puis les réutilisait pour le menu de choix; cela empêchait la compilation et laissait deux contrôles concurrents.

## Résolution

- Étendu le catalogue commun à 18 modules avec source web, réglages, précontrôles, actions, sorties, historique/erreurs et statut natif; la recherche et la fiche egui couvrent ces champs, et `tools`/`tool <id>` les renvoient en JSON.
- Créé `native/track-content-desktop/docs/tool-parity.md` et relié le guide à ce document ainsi qu’au schéma des demandes Scripts.
- Marqué explicitement Scripts comme GUI/pont/CLI partiels, en attente de packaging; les 17 autres modules restent en inventaire seulement. Les deux pages stickman restent indiquées comme portages partiels.
- Corrigé le champ de choix de Scripts : menu unique pour les choix déclarés, champ texte uniquement pour les autres entrées. Conservé le CLI existant `scripts …` au lieu d’ajouter des alias concurrents.

## Prévention

- Toute nouvelle commande ou fiche doit réutiliser le catalogue partagé GUI/CLI et exposer les contrôles réels de son composant source, sans déclarer un adaptateur prêt avant ses validations.
- Les écritures/rendus Scripts restent bloqués en CLI et demandent une approbation GUI portant sur le script, le projet et les entrées exactes.
- Pour un champ de script à choix, afficher uniquement le menu généré à partir du registre; valider la compilation après chaque évolution de l’UI native.

## Validation

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 10/10.
- `pnpm typecheck` : réussi.
- Tests Node ciblés : 5/5 pour le pont Scripts (allowlist, refus des entrées inconnues, confirmation d’écriture, exécution lecture seule, annulation depuis un second pont) et 1/1 pour le catalogue d’artefacts web.
- Smoke CLI `scripts list` : 30 entrées; `scripts plan` sur `runtime.node-version` : risque `read`, une commande résolue, aucune chaîne shell.
- `git diff --check` : réussi.

## Limites / risques

L’inventaire Rust est une première extraction source et doit être complété à mesure de l’audit exhaustif des formulaires/domaines/services. Les 17 modules hors Scripts n’ont pas encore leurs adaptateurs natifs. Le pont et ses runtimes ne sont pas encore dans un installateur autonome; les flux complets CapCut et les mesures bout en bout restent à valider. Garder `/tools` actif.

## Formulaires d’actions allowlistées dans les fiches — même journée

### Constat

Les commandes existantes du registre étaient consultables depuis le module Scripts, mais les fiches métier n’exposaient pas leurs commandes associées. Les identifiants des commandes n’étaient pas présents dans les réponses `tools`/`tool <id>`, et un changement d’action pouvait conserver des entrées d’un formulaire précédent.

### Résolution

- Ajout de `available_script_ids` au catalogue commun. Les modules captures, voix, CapCut, reuse, Motion, compilation et dossiers annoncent les scripts déjà allowlistés correspondants; la CLI `tools` et `tool <id>` renvoie la même liste.
- Ajout d’actions CLI natives fermées dans le même catalogue pour Texte dynamique : `available_native_commands` annonce `dynamic-text validate` et `dynamic-text export`, chacun utilisant le schéma JSON versionné du module.
- Ajout dans ces fiches de boutons qui ouvrent le formulaire correspondant sur place. Les entrées et choix proviennent du registre, les champs `draftId` reprennent le brouillon lié, le précontrôle est exigé, les écritures/rendus restent soumis à une confirmation Desktop, et progression, annulation, sorties et journaux restent visibles.
- Les changements d’action vident les entrées et le précontrôle périmés sans abandonner une exécution déjà en cours. Les captures gardent leur formulaire dédié pour les planches; les dossiers conservent leur écran dédié et exposent aussi leurs commandes allowlistées.
- Les fiches sans commande raccordée disent clairement que leur inventaire n’est pas exécutable. Cette amélioration ne déclare aucun module entièrement porté.
- Mise à jour de `native/track-content-desktop/README.md`, de `docs/tool-parity.md` et du statut `execution_status` des dossiers.
- Corrigé le contrat de lecture de la demande Texte dynamique : il renvoie le couple `projectId`/draft consommé par `validate` et `export`; retrait des deux branches de dispatch CLI dupliquées.

### Validation réalisée

- `cargo test --manifest-path native/track-content-desktop/Cargo.toml` : 26/26 tests réussis.
- `pnpm exec node --test tests/native-script-bridge.test.mjs` : 6/6; `pnpm exec node --test tests/tool-artifact-catalog.test.mjs` : 1/1.
- Smoke CLI sur le catalogue : 18 modules, 26 raccourcis de scripts, 2 commandes natives, aucun identifiant de script non enregistré.
- `cargo check --manifest-path native/track-content-desktop/Cargo.toml` a réussi après correction du contrat CLI Texte dynamique. `cargo fmt --check` n’a pas pu être exécuté : `rustfmt` n’est pas installé pour le toolchain stable du poste.

### Limites / risques

Les raccourcis n’implémentent que les commandes déjà présentes; ils ne couvrent pas les réglages ni toutes les actions actives de chaque module. Le module Texte dynamique produit ses fichiers SRT et manifeste, mais ne rend pas encore le MP4. L’installateur par utilisateur et la validation sur copies CapCut ne sont pas faits, et l’ancien `/tools` doit rester accessible jusqu’à la parité complète.
