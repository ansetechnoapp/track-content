# Import des checkpoints historiques D1 dans Track Content Desktop

## Contexte

Le 3 octobre 2026, correction de l’import natif des projets depuis un instantané SQLite D1 local.

## Symptôme observé

L’import lisait les documents courants de `content_production_projects`, mais ignorait les checkpoints `production_document_history`. L’empreinte de confirmation ne couvrait ni ces checkpoints ni tous les champs source qui les identifient. Une évolution de l’historique pouvait donc être invisible au précontrôle et aucun historique n’était conservé dans les révisions Desktop.

## Cause confirmée

`read_snapshot` ne sélectionnait que les colonnes courantes `owner_user_id`, `project_id`, `title`, `project_json`, puis construisait l’empreinte depuis `project_id` et le JSON projet. La table D1 expose aussi `owner_user_id`, `kind`, `document_id`, `revision`, `document_json` et `created_at`; le chemin natif ne la lisait pas.

## Résolution

`migration.rs` lit désormais, si la table existe, les checkpoints `kind='project'` du propriétaire de la source et de chaque `document_id` correspondant au projet courant. Il vérifie que `projectId` du JSON correspond au document, conserve le titre et le contenu du snapshot, et convertit la date D1 en millisecondes. Les snapshots deviennent des lignes `project_revisions` de source `d1-history`; le pointeur `projects.current_revision` reste sur la version D1 actuelle. L’empreinte porte sur les colonnes actuelles et les champs d’historique. Les ré-imports identiques sont reconnus par reçu, et les lignes historiques déjà conservées sont dédupliquées par leur empreinte de provenance. Le rapport JSON expose `history_revisions_added`; le nombre total de révisions ajoutées comprend aussi les snapshots.

Des tests source couvrent les filtres owner/type/document, l’identité du JSON, les dates, l’état courant, les rejeux idempotents, l’empreinte des changements d’historique/propriétaire et la compatibilité d’un D1 sans table d’historique via le fixture existant.

## Prévention

Avant confirmation, l’empreinte doit toujours inclure les colonnes source qui déterminent l’isolation propriétaire et chaque snapshot importé. Les versions historiques sont ajoutées comme versions de comparaison et ne déplacent pas le pointeur courant. Si une table historique existe mais contient un JSON, une identité ou une date invalide, interrompre la lecture avant la transaction plutôt que de perdre silencieusement ce snapshot.

## Validation

Les tests source ont été ajoutés dans `native/track-content-desktop/src/migration_tests.rs`. L’aperçu Desktop affiche le nombre de checkpoints trouvés et le reçu distingue les checkpoints historiques du total de révisions. Cargo et les tests n’ont pas été lancés, conformément au bail partagé. Le contrôle statique `git diff --check` est à effectuer avant transmission finale.

## Limites / risques

Seuls les snapshots liés à un projet toujours présent dans `content_production_projects` sont importés, selon l’association exacte owner/type/document demandée. La table historique reste facultative pour accepter les anciennes bases D1.
