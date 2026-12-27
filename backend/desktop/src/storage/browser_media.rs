use super::{ArtifactRecord, Database, OperationRecord};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

impl Database {
    /// Persist Flow/Navigator media against an active canonical project ID.
    /// This path does not require a business-project row, CapCut link, or
    /// project revision. Passing no artifacts updates only the operation.
    pub fn save_browser_media_import(
        &mut self,
        operation: &OperationRecord,
        artifacts: &[ArtifactRecord],
    ) -> Result<(), String> {
        if operation.project_id.trim().is_empty() || operation.tool_id != "sites-browser" {
            return Err(
                "L’opération média du navigateur doit utiliser un projectId et l’outil sites-browser."
                    .to_owned(),
            );
        }
        if artifacts.iter().any(|artifact| {
            artifact.project_id != operation.project_id || artifact.tool_id != "sites-browser"
        }) {
            return Err(
                "L’opération média du navigateur et ses artefacts doivent partager le même projectId et l’outil sites-browser."
                    .to_owned(),
            );
        }
        let operation_json = serde_json::to_string(operation)
            .map_err(|error| format!("Opération média du navigateur illisible : {error}"))?;
        let serialized_artifacts = artifacts
            .iter()
            .map(|artifact| {
                serde_json::to_string(artifact).map_err(|error| {
                    format!(
                        "Artefact média du navigateur {} illisible : {error}",
                        artifact.artifact_id
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;

        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!(
                    "Impossible de réserver l’enregistrement des médias du navigateur : {error}"
                )
            })?;
        let registry_project_active: bool = transaction
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM project_registry WHERE project_id=?1 AND archived=0)",
                [&operation.project_id],
                |row| row.get(0),
            )
            .map_err(|error| {
                format!(
                    "Impossible de vérifier l’identité canonique des médias du navigateur : {error}"
                )
            })?;
        if !registry_project_active {
            return Err(format!(
                "Le projet {} est absent ou archivé dans le registre canonique.",
                operation.project_id
            ));
        }

        let legacy_operation: Option<(String, String)> = transaction
            .query_row(
                "SELECT project_id,tool_id FROM operations WHERE operation_id=?1",
                [&operation.operation_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier l’identifiant de l’opération navigateur : {error}")
            })?;
        if let Some((legacy_project_id, legacy_tool_id)) = &legacy_operation {
            if legacy_project_id != &operation.project_id || legacy_tool_id != "sites-browser" {
                return Err(format!(
                    "L’identifiant d’opération {} existe déjà pour un autre projet ou un autre outil.",
                    operation.operation_id
                ));
            }
            let duplicate_browser_operation: bool = transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM browser_media_operations WHERE operation_id=?1)",
                    [&operation.operation_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    format!("Impossible de vérifier l’opération média du navigateur : {error}")
                })?;
            if duplicate_browser_operation {
                return Err(format!(
                    "L’identifiant d’opération {} existe dans les deux catalogues média.",
                    operation.operation_id
                ));
            }

            let settings_json = serde_json::to_string(&operation.settings)
                .map_err(|error| format!("Réglages de l’opération média illisibles : {error}"))?;
            let inputs_json = serde_json::to_string(&operation.inputs)
                .map_err(|error| format!("Entrées de l’opération média illisibles : {error}"))?;
            let outputs_json = serde_json::to_string(&operation.outputs)
                .map_err(|error| format!("Sorties de l’opération média illisibles : {error}"))?;
            let changed = transaction
                .execute(
                    "UPDATE operations SET draft_id=?2,status=?3,settings_json=?4,inputs_json=?5,
                        outputs_json=?6,error=?7,started_at_ms=?8,completed_at_ms=?9,duration_ms=?10
                     WHERE operation_id=?1 AND project_id=?11 AND tool_id='sites-browser'",
                    params![
                        operation.operation_id,
                        operation.draft_id,
                        operation.status,
                        settings_json,
                        inputs_json,
                        outputs_json,
                        operation.error,
                        operation.started_at_ms,
                        operation.completed_at_ms,
                        operation.duration_ms,
                        operation.project_id,
                    ],
                )
                .map_err(|error| {
                    format!("Impossible de mettre à jour l’opération média du navigateur : {error}")
                })?;
            if changed != 1 {
                return Err(format!(
                    "L’opération média du navigateur {} a changé pendant la reprise.",
                    operation.operation_id
                ));
            }
            for artifact in artifacts {
                let browser_artifact_exists: bool = transaction
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM browser_media_artifacts WHERE artifact_id=?1)",
                        [&artifact.artifact_id],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        format!(
                            "Impossible de vérifier l’identifiant d’artefact navigateur : {error}"
                        )
                    })?;
                if browser_artifact_exists {
                    return Err(format!(
                        "L’identifiant d’artefact {} existe dans les deux catalogues média.",
                        artifact.artifact_id
                    ));
                }
                let metadata_json = serde_json::to_string(&artifact.metadata).map_err(|error| {
                    format!("Métadonnées de l’artefact navigateur illisibles : {error}")
                })?;
                let changed = transaction
                    .execute(
                        "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
                         ON CONFLICT(artifact_id) DO UPDATE SET
                           name=excluded.name,mime_type=excluded.mime_type,storage_ref=excluded.storage_ref,
                           prompt=excluded.prompt,metadata_json=excluded.metadata_json,updated_at_ms=excluded.updated_at_ms
                         WHERE artifacts.project_id=excluded.project_id AND artifacts.tool_id=excluded.tool_id
                           AND artifacts.kind=excluded.kind AND artifacts.sha256=excluded.sha256",
                        params![
                            artifact.artifact_id,
                            artifact.project_id,
                            artifact.tool_id,
                            artifact.kind,
                            artifact.name,
                            artifact.mime_type,
                            artifact.storage_ref,
                            artifact.sha256,
                            artifact.prompt,
                            metadata_json,
                            artifact.created_at_ms,
                            artifact.updated_at_ms,
                        ],
                    )
                    .map_err(|error| {
                        format!("Impossible de mettre à jour l’artefact navigateur {} : {error}", artifact.artifact_id)
                    })?;
                if changed != 1 {
                    return Err(format!(
                        "L’identifiant d’artefact {} existe déjà avec un autre projet ou un autre contenu.",
                        artifact.artifact_id
                    ));
                }
            }
            return transaction.commit().map_err(|error| {
                format!("Impossible de valider la reprise des médias du navigateur : {error}")
            });
        }

        for artifact in artifacts {
            let legacy_artifact_exists: bool = transaction
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM artifacts WHERE artifact_id=?1)",
                    [&artifact.artifact_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    format!("Impossible de vérifier l’identifiant d’artefact navigateur : {error}")
                })?;
            if legacy_artifact_exists {
                return Err(format!(
                    "L’identifiant d’artefact {} existe déjà dans le catalogue métier.",
                    artifact.artifact_id
                ));
            }
        }

        let operation_changed = transaction
            .execute(
                "INSERT INTO browser_media_operations(
                    operation_id,project_id,draft_id,tool_id,operation_json,created_at_ms,updated_at_ms
                 ) VALUES(?1,?2,?3,?4,?5,?6,?7)
                 ON CONFLICT(operation_id) DO UPDATE SET
                    draft_id=excluded.draft_id,operation_json=excluded.operation_json,
                    updated_at_ms=excluded.updated_at_ms
                 WHERE browser_media_operations.project_id=excluded.project_id
                   AND browser_media_operations.tool_id=excluded.tool_id",
                params![
                    operation.operation_id,
                    operation.project_id,
                    operation.draft_id,
                    operation.tool_id,
                    operation_json,
                    operation.created_at_ms,
                    operation.completed_at_ms.unwrap_or(operation.created_at_ms),
                ],
            )
            .map_err(|error| {
                format!(
                    "Impossible d’enregistrer l’opération média du navigateur {} : {error}",
                    operation.operation_id
                )
            })?;
        if operation_changed != 1 {
            return Err(format!(
                "L’identifiant d’opération {} existe déjà avec une autre identité ou un autre outil.",
                operation.operation_id
            ));
        }

        for (artifact, json) in artifacts.iter().zip(serialized_artifacts) {
            let changed = transaction
                .execute(
                    "INSERT INTO browser_media_artifacts(
                        artifact_id,operation_id,project_id,tool_id,kind,sha256,artifact_json,created_at_ms,updated_at_ms
                     ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
                     ON CONFLICT(artifact_id) DO UPDATE SET
                        artifact_json=excluded.artifact_json,updated_at_ms=excluded.updated_at_ms
                     WHERE browser_media_artifacts.operation_id=excluded.operation_id
                       AND browser_media_artifacts.project_id=excluded.project_id
                       AND browser_media_artifacts.tool_id=excluded.tool_id
                       AND browser_media_artifacts.kind=excluded.kind
                       AND browser_media_artifacts.sha256=excluded.sha256",
                    params![
                        artifact.artifact_id,
                        operation.operation_id,
                        artifact.project_id,
                        artifact.tool_id,
                        artifact.kind,
                        artifact.sha256,
                        json,
                        artifact.created_at_ms,
                        artifact.updated_at_ms,
                    ],
                )
                .map_err(|error| {
                    format!("Impossible d’enregistrer l’artefact navigateur {} : {error}", artifact.artifact_id)
                })?;
            if changed != 1 {
                return Err(format!(
                    "L’identifiant d’artefact {} existe déjà avec une autre opération ou un autre contenu.",
                    artifact.artifact_id
                ));
            }
        }
        transaction.commit().map_err(|error| {
            format!(
                "Impossible de valider l’opération média du navigateur {} : {error}",
                operation.operation_id
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;
    use std::fs;

    #[test]
    fn browser_media_tables_are_added_when_reopening_schema_v7() {
        let root = std::env::temp_dir().join(format!(
            "track-content-browser-media-migration-{}",
            uuid::Uuid::new_v4()
        ));
        {
            let database = Database::open_at(&root).unwrap();
            database
                .connection
                .execute_batch(
                    "DROP TABLE browser_media_artifacts;
                     DROP TABLE browser_media_operations;
                     DROP TABLE studio_script_visual_transfer_operations;
                     DROP TABLE studio_script_visual_transfers;
                     DROP TABLE studio_script_visual_documents;
                     PRAGMA user_version = 7;",
                )
                .unwrap();
        }
        for _ in 0..2 {
            let database = Database::open_at(&root).unwrap();
            let table_count: i64 = database
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table'
                     AND name IN ('browser_media_operations','browser_media_artifacts')",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let schema_version: i64 = database
                .connection
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .unwrap();
            assert_eq!(table_count, 2);
            assert_eq!(schema_version, super::super::CURRENT_SCHEMA_VERSION);
        }
        fs::remove_dir_all(root).unwrap();
    }

    fn registry_project(database: &Database, project_id: &str, link_status: &str) {
        database.connection.execute(
            "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
             VALUES(?1,?2,'Browser import',NULL,0,?3,'fixture',1)",
            params![format!("folder-{}", project_id), project_id, link_status],
        ).unwrap();
    }

    fn operation(project_id: &str, operation_id: &str) -> OperationRecord {
        OperationRecord {
            operation_id: operation_id.to_owned(),
            project_id: project_id.to_owned(),
            draft_id: Some("draft-not-required-by-browser-media".to_owned()),
            tool_id: "sites-browser".to_owned(),
            status: "completed".to_owned(),
            settings: serde_json::json!({"quality":"displayed_source"}),
            inputs: serde_json::json!({"page":"https://flow.google.com/project/demo"}),
            outputs: serde_json::json!({"artifact_ids":["browser-artifact"]}),
            error: None,
            created_at_ms: 10,
            started_at_ms: Some(10),
            completed_at_ms: Some(20),
            duration_ms: Some(10),
        }
    }

    fn artifact(project_id: &str) -> ArtifactRecord {
        ArtifactRecord {
            artifact_id: "browser-artifact".to_owned(),
            project_id: project_id.to_owned(),
            tool_id: "sites-browser".to_owned(),
            kind: "image".to_owned(),
            name: "flow-source.jpg".to_owned(),
            mime_type: "image/jpeg".to_owned(),
            storage_ref: "C:/TrackContent/fixture/flow-source.jpg".to_owned(),
            sha256: "browser-media-sha256".to_owned(),
            prompt: None,
            metadata: serde_json::json!({"quality":"displayed_source"}),
            created_at_ms: 20,
            updated_at_ms: 20,
        }
    }

    #[test]
    fn registry_only_browser_import_is_idempotent_and_operation_updates_keep_artifacts() {
        let root = std::env::temp_dir().join(format!(
            "track-content-browser-media-registry-{}",
            uuid::Uuid::new_v4()
        ));
        let mut database = Database::open_at(&root).unwrap();
        registry_project(&database, "registry-only-browser-project", "missing");
        let operation = operation("registry-only-browser-project", "browser-registry-import-1");
        let artifact = artifact(&operation.project_id);

        database
            .save_browser_media_import(&operation, std::slice::from_ref(&artifact))
            .unwrap();
        database
            .save_browser_media_import(&operation, std::slice::from_ref(&artifact))
            .unwrap();
        let mut resumed = operation.clone();
        resumed.status = "partial".to_owned();
        resumed.error = Some("Un média demande une nouvelle vérification.".to_owned());
        resumed.completed_at_ms = Some(30);
        database.save_browser_media_import(&resumed, &[]).unwrap();

        assert_eq!(
            database
                .list_operations(&operation.project_id)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            database.list_operations(&operation.project_id).unwrap()[0].status,
            "partial"
        );
        assert_eq!(
            database
                .list_artifacts(&operation.project_id)
                .unwrap()
                .len(),
            1
        );
        assert!(
            database
                .has_operation(
                    &operation.operation_id,
                    &operation.project_id,
                    "sites-browser"
                )
                .unwrap()
        );
        for table in ["projects", "operations", "artifacts"] {
            let query = format!("SELECT COUNT(*) FROM {table}");
            assert_eq!(
                database
                    .connection
                    .query_row(&query, [], |row| row.get::<_, i64>(0))
                    .unwrap(),
                0,
                "registry-only imports must not write the {table} business table"
            );
        }

        let mut archived = resumed.clone();
        archived.operation_id = "browser-registry-import-archived".to_owned();
        database
            .connection
            .execute(
                "UPDATE project_registry SET archived=1 WHERE project_id=?1",
                [&operation.project_id],
            )
            .unwrap();
        assert!(database.save_browser_media_import(&archived, &[]).is_err());
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn browser_reverify_updates_legacy_operations_without_revision_or_capcut_checks() {
        let root = std::env::temp_dir().join(format!(
            "track-content-browser-media-legacy-{}",
            uuid::Uuid::new_v4()
        ));
        let mut database = Database::open_at(&root).unwrap();
        registry_project(&database, "legacy-browser-project", "blocked");
        database.connection.execute(
            "UPDATE project_registry SET draft_id='registry-draft' WHERE project_id='legacy-browser-project'",
            [],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,created_at_ms,updated_at_ms)
             VALUES('legacy-browser-project','Legacy import',7,1,1)",
            [],
        ).unwrap();
        database.connection.execute(
            "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
             VALUES('legacy-browser-operation','legacy-browser-project','old-draft','sites-browser','completed','{}','{}','{}',1,1,2,1)",
            [],
        ).unwrap();
        let legacy_artifact = artifact("legacy-browser-project");
        database.connection.execute(
            "INSERT INTO artifacts(artifact_id,project_id,tool_id,kind,name,mime_type,storage_ref,sha256,prompt,metadata_json,created_at_ms,updated_at_ms)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)",
            params![
                legacy_artifact.artifact_id, legacy_artifact.project_id, legacy_artifact.tool_id,
                legacy_artifact.kind, legacy_artifact.name, legacy_artifact.mime_type,
                legacy_artifact.storage_ref, legacy_artifact.sha256, legacy_artifact.prompt,
                serde_json::to_string(&legacy_artifact.metadata).unwrap(),
                legacy_artifact.created_at_ms, legacy_artifact.updated_at_ms,
            ],
        ).unwrap();

        let mut resumed = operation("legacy-browser-project", "legacy-browser-operation");
        resumed.draft_id = None;
        resumed.status = "partial".to_owned();
        database.save_browser_media_import(&resumed, &[]).unwrap();
        assert_eq!(
            database.list_operations(&resumed.project_id).unwrap().len(),
            1
        );
        assert_eq!(
            database.list_artifacts(&resumed.project_id).unwrap().len(),
            1
        );
        assert_eq!(
            database.connection.query_row(
                "SELECT current_revision FROM projects WHERE project_id='legacy-browser-project'",
                [], |row| row.get::<_, i64>(0)
            ).unwrap(),
            7
        );
        assert_eq!(
            database
                .connection
                .query_row("SELECT COUNT(*) FROM browser_media_operations", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap(),
            0
        );

        registry_project(&database, "other-browser-project", "missing");
        let mut other_project = resumed.clone();
        other_project.project_id = "other-browser-project".to_owned();
        assert!(
            database
                .save_browser_media_import(&other_project, &[])
                .is_err()
        );
        database.connection.execute(
            "INSERT INTO operations(operation_id,project_id,tool_id,status,settings_json,inputs_json,outputs_json,created_at_ms)
             VALUES('browser-operation-other-tool','legacy-browser-project','dynamic-text','completed','{}','{}','{}',4)",
            [],
        ).unwrap();
        let mut other_tool = resumed;
        other_tool.operation_id = "browser-operation-other-tool".to_owned();
        assert!(
            database
                .save_browser_media_import(&other_tool, &[])
                .is_err()
        );

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }
}
