# L6b — Orchestration CLI des projets et des runs

## Contexte

Le 7 octobre 2026, le lot L6b de la réforme Rust a séparé les commandes projets, Dossiers, opérations/artefacts, scripts, plans et tâches du fichier `agent_cli.rs`.

## Symptôme observé

Après L6a, `agent_cli.rs` contenait encore le routeur ainsi que les lectures du registre, les appels Dossiers, l’accès aux résultats, le pont des scripts, la planification et les transitions de tâches. Leur regroupement rendait les contrats d’identité et les étapes d’exécution difficiles à relire séparément.

## Cause confirmée

Les routes étaient nommées par domaine, mais leurs handlers restaient dans le même module que `dispatch`. L’extraction devait respecter plusieurs autorités distinctes : `project/` demeure le registre canonique; le coordinateur possède la création de projets; `Database` possède les opérations, artefacts et plans; le pont garde les commandes de scripts; l’approbation des écritures reste requise dans Desktop. Les tests unitaires et le contrôle de compilation n’ont exécuté aucune commande métier sur des projets réels.

## Résolution

Le routeur, l’entrée `run`, `print_json`, les constantes de limites et le helper partagé `agent_script_bridge` restent dans `agent_cli.rs`. Les handlers sont rangés dans :

- `agent_cli/projects.rs` — listes/lecture du registre canonique, synchronisation et contexte agent;
- `agent_cli/dossiers.rs` — lecture, prévisualisation et parcours d’import Dossiers;
- `agent_cli/imports.rs` — prévisualisation et application des imports D1 et navigateur;
- `agent_cli/results.rs` — opérations, pages d’artefacts et export/lecture de contenu;
- `agent_cli/agent_scripts.rs` — catalogue, planification, exécution, historique et contrôle des scripts via le pont;
- `agent_cli/agent_runs.rs` — validation de demandes, plans, tâches, claims et transitions de run.

Les motifs d’arguments, les enveloppes JSON versionnées, les clés de réponse, l’ordre des contrôles, la validation exacte des `project_id`, les approbations Desktop et les appels aux autorités de stockage/registre restent dans les parcours d’origine. Aucun projet, dossier, registre, run, artefact ou historique réel n’a été modifié.

Une vérification complémentaire a ensuite déplacé les traitements d’arguments de pagination vers `projects.rs` et `results.rs`, en gardant la validation du texte avant l’ouverture de la base; elle a aussi séparé les handlers de scripts des plans/tâches, extrait les imports D1/navigateur et mis à jour le schéma strict afin qu’il annonce les commandes projets que l’agent reçoit réellement. Le test de contrat lie désormais la chaîne de découverte au schéma, et le menu d’aide décrit les routes `projects sync-apply` et `dossiers import-*` déjà prises en charge.

La première compilation après extraction a révélé un `E0433`: un remplacement mécanique avait produit `capcut::super::capcut::validate_caption_conversion_target` au lieu de `super::capcut::validate_caption_conversion_target`. La même passe signalait aussi des imports devenus inutiles après le déplacement des fonctions. Le chemin a été corrigé et les imports nettoyés; aucune commande Desktop ou métier n’avait été lancée avant la correction. Cette erreur provenait d’une qualification ajoutée deux fois pendant la transformation des références, pas d’une dépendance circulaire réelle.

## Prévention

Après une extraction, vérifier les références `super::` et `crate::` depuis chaque nouveau module, nettoyer les imports au niveau du module déplacé, puis lancer immédiatement `cargo check` avant les validations plus longues. Pour préserver les autorités, déplacer les handlers seulement : ne pas remplacer les gestionnaires de stockage, le coordinateur canonique ou les contrôles d’approbation par une écriture directe.

## Validation

- `cargo check --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml` sous le bail partagé `cargo-target:native-track-content-desktop` (4 096 Mio, 1 thread) : réussi après correction.
- Tests CLI ciblés : 11 réussis, 0 échec.
- Suite initiale `cargo test --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml -- --test-threads=1` sous le même verrou : 214 réussis, 0 échec, 1 ignoré. Après les ajustements complémentaires de CLI et les changements alors présents dans l’arbre partagé, la suite a été relancée sous bail `cargo-target:native-track-content-desktop` (4 096 Mio, 2 threads) : 219 réussis, 0 échec, 1 ignoré.
- `cargo check --locked --jobs 2 --manifest-path native/track-content-desktop/Cargo.toml` sous le même verrou : réussi; cinq avertissements `dead_code` restent dans `dossiers.rs`, `storage.rs` et `tools_web_workspace.rs`.
- Filtre ciblé `cargo test ... agent_cli:: -- --test-threads=1` sous le même verrou après les ajustements complémentaires : 15 réussis, 0 échec, 0 ignoré.
- `rustfmt --check --edition 2024 --config skip_children=true` sur `agent_cli.rs` et ses treize modules : réussi.
- Le JSON de `agent-context.v1.schema.json` se parse; le test Rust vérifie aussi l’égalité de la liste `projects` découverte et de la constante du schéma.
- `git diff --check HEAD` sur le routeur, les modules CLI, le schéma et ce rapport : réussi; Git signale des conversions LF/CRLF sur les fichiers concernés.
- Revue de code indépendante en lecture seule : aucun changement concret de comportement relevé dans `projects`, `dossiers`, `results` ou `agent_runs`; routes, contrôles d’identité, fingerprint d’import, claims de 900 secondes et vérifications d’artefacts retrouvés. Aucun test CLI direct des projections de contexte projet, commandes Dossiers ou pages d’artefacts n’a été trouvé.
- Les quatre avertissements `dead_code` de la compilation test et les cinq avertissements du `cargo check` correspondent à la baseline déjà observée; aucun nouvel avertissement n’a été introduit.
- La revue CLI reste limitée aux tests de modules et à la compilation; aucune commande métier n’a été exécutée sur un projet réel. La couverture directe des sorties de `agent context`, Dossiers et pages d’opérations/artefacts reste au lot L8.

## Limites / risques

La vérification confirme le build, les tests présents et le formatage ciblé; elle n’exerce pas une session Desktop réelle ni l’exécution de scripts contre des données de production. La boucle de polling sans délai maximal du runner de scripts reste un problème déjà inventorié pour L11; elle n’a pas été modifiée dans ce lot d’extraction.

La couverture des contrats de réponse des commandes `agent context`, `dossiers list/show/import` et des pages opérations/artefacts n’est pas démontrée par les tests CLI ciblés actuels; L8 doit ajouter des tests unitaires ciblés avant d’étendre les portes de qualité Rust.
