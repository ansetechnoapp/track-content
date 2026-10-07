# L8 — Contrats CLI et portes de qualité Rust

## Contexte

Lot L8 de la réforme qualité du Desktop Rust, le 7 octobre 2026. Les extractions CLI L6b avaient déplacé les réponses de projets, Dossiers et pages de résultats sans démontrer de couverture de leurs enveloppes JSON. Le crate ne possédait pas Clippy pour le toolchain actif.

## Constats et causes

- `agent context`, `dossiers list/show` et `operations/artifacts page` sérialisaient directement dans leurs handlers. Les tests CLI couvraient le parsing et certaines commandes déclarées, mais pas ces réponses.
- Les schémas `agent-context.v1`, `dossier-response.v1` et `agent-history-pages.v1` existent dans `schemas/`; le crate n’avait pas de validateur pour en vérifier réellement les contraintes.
- Quand la synchronisation du registre échouait, le cache canonique restait lisible et ses liaisons devenaient `unverified`; le champ `native_business_data.reason` affirmait néanmoins que les identités étaient synchronisées. C’était une incohérence observable entre deux champs de la même réponse.
- Les cinq warnings `dead_code` de la baseline `cargo check` étaient : `DossierNextFolderPreview`, `preview_next_project_folder`, `find_project_dossier`, `create_native_project_with_capcut`, `PROJECT_CREATION_URL`/`Workspace::request_project_creation`. Une recherche sur le crate et le dépôt n’a trouvé aucun appel aux méthodes de preview/recherche ni au parcours WebView de création. La méthode SQLite directe n’avait que des appelants dans ses tests.
- Le toolchain Rust 1.90 avait un proxy `cargo-clippy.exe`, mais le composant Clippy n’était pas installé. Le relevé Clippy après installation montre 172 warnings répartis dans le crate; le dépôt n’a donc pas encore de baseline propre permettant un seuil strict.

## Résolution

- Extraction de fonctions JSON pures dans `agent_cli/projects.rs`, `agent_cli/dossiers.rs` et `agent_cli/results.rs`. Les handlers continuent de synchroniser et lire la base; les builders reçoivent les résultats comme données et ne produisent aucun effet de bord.
- Tests de contrat sur la page de contexte sans sélection (25 entrées, total actif/archivé et pagination), le contexte sélectionné hors ligne, les réponses Dossiers list/show, et les pages opérations/artefacts avec offsets suivants intermédiaire et final. Les fixtures n’ouvrent pas la base Desktop.
- Après la revue indépendante, les réponses testées sont passées d’assertions de clés/fixtures à une validation JSON Schema complète contre les schémas du dépôt. `jsonschema = 0.58.6` est une dépendance de développement seulement, `default-features = false`; les tests exécutent `validator_for` sur le document local et `iter_errors` sur la réponse. Le crate prend en charge Draft 2020-12 et requiert Rust 1.85 ou plus, compatible avec le MSRV 1.90 du projet ([documentation `jsonschema` 0.58.6](https://docs.rs/jsonschema/0.58.6/jsonschema/), [métadonnées de version](https://docs.rs/crate/jsonschema/0.58.6)). Aucun accès réseau ou système de fichiers du validateur n’est activé.
- Le contexte hors ligne explique désormais que le cache reste consultable mais que sa synchronisation avec `project/` n’a pas été vérifiée. Le même helper sert également la réponse `projects show`.
- Retrait des trois méthodes/types inutilisés qui ne participaient pas au parcours canonique. Le parcours WebView `createProject=1` n’avait aucun appelant; la création actuelle reste portée par le coordinateur canonique `projects preview-create/create`. La méthode d’écriture SQLite directe est gardée seulement sous `#[cfg(test)]` pour tester les contraintes atomiques sans être offerte en production.
- Installation du composant Clippy 0.1.90 fourni avec Rust 1.90, sans dépendance payante.
- Le premier test ciblé a échoué parce que le test attendait `next_offset = 12` avec une seule opération renvoyée à l’offset 10. Le contrat existant calcule `offset + nombre d’éléments effectivement retournés`, soit 11. L’attendu du test a été corrigé; le code produit n’a pas changé. Prévention : calculer l’offset suivant depuis la taille de la page renvoyée, pas depuis sa limite maximale.

## Pratiques et décisions

- **Pratique générale :** séparer la lecture/persistance de la construction de réponse pour couvrir le contrat sans dépendre des services locaux.
- **Choix du projet :** valider les réponses contre les schémas versionnés existants plutôt que maintenir un validateur maison incomplet. Le validateur reste limité aux tests; il n’ajoute aucune dépendance au binaire livré et ne charge aucune référence distante.
- **Choix du projet :** Clippy reste informatif le temps de classer et réduire son baseline actuel de 172 warnings. Ne pas ajouter `-D warnings` avant ce travail; cette réforme ne tente pas de réécrire massivement les modules historiques.
- **Choix du projet :** préserver le coordinateur canonique de création et retirer seulement les chemins internes sans appelants. Garder les tests de contraintes SQLite comme test-only évite que la voie historique devienne une seconde autorité de production.

## Validation

- `cargo test --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml agent_cli:: -- --test-threads=1` sous scheduler partagé : 22 réussis, 0 échec.
- `cargo check --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml` sous scheduler : réussi, zéro warning, après la mise à jour du Cargo.lock.
- `cargo test --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml -- --test-threads=1` sous scheduler : 226 réussis, 0 échec, 1 ignoré (227 tests découverts).
- `cargo clippy --locked --jobs 1 --manifest-path native/track-content-desktop/Cargo.toml` sous scheduler : réussi, 172 warnings courants. Le flux JSON diagnostique filtré sur les lignes ajoutées/modifiées par L8 ne rapporte aucun warning.
- `rustfmt --check --edition 2024 --config skip_children=true` sur les six modules Rust concernés : réussi. `git diff --check` : réussi; Git rapporte seulement ses avertissements connus de conversion LF/CRLF.
- Revue indépendante finale : aucun défaut concret signalé; le point P3 sur l’absence de validation complète des schémas est levé après ajout du validateur JSON Schema test-only, épinglé et sans fonctionnalités réseau par défaut.
- Aucune synchronisation de projet, création de projet, écriture D1 ou modification CapCut n’a été exécutée.

## Prévention

- Garder les fonctions d’assemblage JSON pures et tester les réponses au niveau du DTO sérialisé.
- Lors d’un état non vérifié, ne pas écrire de message qui implique une synchronisation réussie.
- Avant de conserver un warning `dead_code`, chercher tous ses appelants; si une fonction reste nécessaire seulement aux invariants de tests, l’isoler sous `cfg(test)`.
- Suivre le nombre et les catégories Clippy avant d’activer un seuil de CI; ne pas accepter globalement une suggestion mécanique sans revue du comportement.
