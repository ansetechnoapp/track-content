# L6a — Handlers de production CLI par domaine

## Contexte

Le 7 octobre 2026, le lot L6a de la réforme Rust a déplacé les handlers CLI de production et leurs contrats dans des sous-modules dédiés, dans le dossier de travail canonique.

## Symptôme observé

`agent_cli.rs` contenait le dispatch, des DTO JSON fermés, les validations de requêtes, les appels métier et les projections de réponses pour plusieurs outils. Les tests de contrats étaient regroupés dans un module de test transversal. Ce mélange rendait les responsabilités difficiles à localiser et augmentait le risque de changer un schéma CLI en touchant un handler voisin.

## Cause confirmée

Les routes étaient déjà séparées par nom de commande, mais leurs implémentations n’avaient pas suivi cette séparation. Les contrats de comparaison, texte dynamique, quiz vidéo, catalogue média, motion, revue vocale et CapCut partageaient le même fichier et le même bloc de tests. Les fonctions CapCut/captures/Vectorize s’appuyaient aussi sur les mêmes contrôles d’identité `projectId`/`draftId`, ce qui justifie leur frontière commune.

## Résolution

Le dispatch et le sérialiseur JSON commun restent dans `agent_cli.rs`. Les handlers et leurs DTO sont désormais rangés dans :

- `agent_cli/capcut.rs` — CapCut, captures, sources Vectorize et contrôle exact des liaisons;
- `agent_cli/comparison.rs` — comparaison et inspection média;
- `agent_cli/dynamic_text.rs` — texte dynamique;
- `agent_cli/media_catalog.rs` — catalogue média;
- `agent_cli/motion.rs` — Motion et modèles Remotion;
- `agent_cli/quiz_video.rs` — Quiz vidéo;
- `agent_cli/speech_review.rs` — revue vocale et plan de séparation.

Les tests des schémas fermés sont proches de leurs DTO. Les gardes existantes sur la taille des requêtes, `schema_version`, les révisions, les IDs projet/brouillon et l’approbation Desktop sont conservées. Aucun catalogue, schéma de sortie, registre, base, brouillon CapCut ou projet n’a été modifié par cette extraction.

Pendant l’édition, deux patches contextuels ont échoué parce que leurs extraits supposaient une forme de route ou de ligne documentaire différente de l’état réel après les extractions précédentes. Aucun patch partiel n’a été appliqué. La correction a consisté à relire les blocs présents puis à découper les changements en hunks vérifiés; l’extraction CapCut a ensuite utilisé des ancres de fonction uniques contrôlées avant écriture.

## Prévention

Pour les futurs handlers CLI, conserver le dispatch dans `agent_cli.rs`, placer le DTO, le parsing/validateur et la projection de réponse dans le module du domaine, puis déplacer le test de contrat avec le DTO. Ne rendre visibles au parent que les fonctions de routage nécessaires. Pour les routes CapCut, garder la validation de la liaison exacte centralisée et ne pas remplacer l’ID ou le titre par une approximation.

## Validation

- `rustfmt --check --edition 2024 --config skip_children=true` sur `agent_cli.rs` et les sept modules extraits : réussi.
- `cargo check --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml` sous bail partagé `cargo-target:native-track-content-desktop` (4 096 Mio, 1 thread) : réussi.
- Tests CLI ciblés avant l’extraction CapCut : 11 réussis, 0 échec.
- Suite finale `cargo test --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml --bin track-content-desktop -- --test-threads=1` sous le même verrou : 214 réussis, 0 échec, 1 ignoré.
- `git diff --check` : réussi; les avertissements de conversion LF/CRLF du dépôt persistent.
- `cargo check` conserve les cinq avertissements `dead_code` déjà observés dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`; aucun avertissement nouveau n’a été introduit.

## Limites / risques

Cette validation confirme la compilation et les contrats unitaires; elle ne lance pas les commandes natives contre une session Desktop réelle. Les handlers d’orchestration projets/Dossiers, opérations/artefacts, scripts et plans/tâches restent dans `agent_cli.rs` et constituent le lot L6b. La vérification globale `cargo fmt` et Clippy restent prévues au lot L8; Clippy n’est pas disponible dans le toolchain observé.
