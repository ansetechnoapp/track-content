use super::{Database, OperationRecord};
use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde_json::Value;

impl Database {
    /// Read the active immutable project revision, which remains the authority
    /// for native project metadata and its media catalogue.
    pub fn load_project_revision(&self, project_id: &str) -> Result<(i64, Value), String> {
        let current: Option<(i64, Option<i64>, Option<String>)> = self
            .connection
            .query_row(
                "SELECT p.current_revision,r.revision,r.content_json FROM projects p
                 LEFT JOIN project_revisions r ON r.project_id=p.project_id AND r.revision=p.current_revision
                 WHERE p.project_id=?1 AND p.archived_at_ms IS NULL",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire la révision active du projet : {error}"))?;
        let Some((revision, stored_revision, raw)) = current else {
            return Err(format!(
                "Le projet {project_id} n’a pas de révision active lisible."
            ));
        };
        if stored_revision.is_none() {
            return Err(format!(
                "La révision courante {revision} du projet {project_id} est absente."
            ));
        }
        let Some(raw) = raw else {
            return Err(format!(
                "Le contenu de la révision {revision} du projet {project_id} est absent."
            ));
        };
        let content = serde_json::from_str(&raw).map_err(|error| {
            format!(
                "Le contenu de la révision {revision} du projet {project_id} est invalide : {error}"
            )
        })?;
        Ok((revision, content))
    }

    /// Save an edited project document as a new immutable revision. Optimistic
    /// revision checking prevents a stale desktop screen from overwriting a
    /// newer import or edit.
    #[cfg(test)]
    pub fn save_project_revision(
        &mut self,
        project_id: &str,
        expected_revision: i64,
        content: &Value,
    ) -> Result<i64, String> {
        self.save_project_revision_inner(project_id, expected_revision, content, None, None, true)
    }

    pub fn save_project_revision_and_operation(
        &mut self,
        project_id: &str,
        expected_revision: i64,
        content: &Value,
        operation: &OperationRecord,
    ) -> Result<i64, String> {
        self.save_project_revision_inner(
            project_id,
            expected_revision,
            content,
            Some(operation),
            Some("media"),
            true,
        )
    }

    #[allow(dead_code)]
    pub fn save_project_revision_and_operation_for_tool(
        &mut self,
        project_id: &str,
        expected_revision: i64,
        content: &Value,
        operation: &OperationRecord,
        expected_tool_id: &str,
    ) -> Result<i64, String> {
        if expected_tool_id.trim().is_empty() {
            return Err(
                "L’identifiant du module associé à la révision est obligatoire.".to_owned(),
            );
        }
        self.save_project_revision_inner(
            project_id,
            expected_revision,
            content,
            Some(operation),
            Some(expected_tool_id),
            false,
        )
    }

    fn save_project_revision_inner(
        &mut self,
        project_id: &str,
        expected_revision: i64,
        content: &Value,
        operation: Option<&OperationRecord>,
        expected_tool_id: Option<&str>,
        update_media_summary: bool,
    ) -> Result<i64, String> {
        let object = content
            .as_object()
            .ok_or_else(|| "Le document du projet doit être un objet JSON.".to_owned())?;
        if object.get("projectId").and_then(Value::as_str) != Some(project_id) {
            return Err("Le projectId du document ne correspond pas au projet actif.".to_owned());
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de réserver l’enregistrement du projet : {error}")
            })?;
        let current: Option<(String, i64, String, String)> = transaction
            .query_row(
                "SELECT p.title,p.current_revision,p.source,r.content_json FROM projects p
                 JOIN project_revisions r ON r.project_id=p.project_id AND r.revision=p.current_revision
                 WHERE p.project_id=?1 AND p.archived_at_ms IS NULL",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier la révision du projet : {error}"))?;
        let Some((title, current_revision, source, current_json)) = current else {
            return Err(format!(
                "Le projet {project_id} n’a pas de révision active."
            ));
        };
        if current_revision != expected_revision {
            return Err(format!(
                "La révision a changé (attendue {expected_revision}, active {current_revision}); recharge le projet avant de sauvegarder."
            ));
        }
        if object.get("title").and_then(Value::as_str) != Some(title.as_str()) {
            return Err(
                "Le titre du document ne correspond pas au titre du projet actif.".to_owned(),
            );
        }
        if let Some(operation) = operation
            && (operation.project_id != project_id
                || expected_tool_id.is_some_and(|tool_id| operation.tool_id != tool_id)
                || operation.status != "completed")
        {
            return Err(match expected_tool_id {
                Some(tool_id) => format!(
                    "L’opération liée doit appartenir au même projet, au module {tool_id} et être terminée."
                ),
                None => "L’opération liée doit appartenir au même projet et être terminée."
                    .to_owned(),
            });
        }
        let current_value: Value = serde_json::from_str(&current_json)
            .map_err(|error| format!("La révision active ne peut pas être comparée : {error}"))?;
        if current_value == *content {
            transaction.commit().map_err(|error| {
                format!("Impossible de clôturer la vérification de révision : {error}")
            })?;
            return Ok(current_revision);
        }
        let next_revision = current_revision + 1;
        let mut next_content = content.clone();
        let next_object = next_content
            .as_object_mut()
            .ok_or_else(|| "Le document du projet doit être un objet JSON.".to_owned())?;
        if let Some(value) = next_object.get("revision").and_then(Value::as_u64) {
            next_object.insert("revision".to_owned(), Value::from(value.saturating_add(1)));
        } else if let Some(value) = next_object.get("revision").and_then(Value::as_i64) {
            next_object.insert("revision".to_owned(), Value::from(value.saturating_add(1)));
        }
        next_object.insert(
            "updatedAt".to_owned(),
            Value::String(crate::media::now_iso8601()),
        );
        if update_media_summary && let Some(media) = next_object.get("media").cloned() {
            next_object.insert(
                "classificationSummary".to_owned(),
                crate::media::project_classification_summary_json(&media),
            );
        }
        let content_json = serde_json::to_string(&next_content)
            .map_err(|error| format!("Impossible de sérialiser le document du projet : {error}"))?;
        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
            .unwrap_or_default();
        transaction.execute(
            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms)
             VALUES(?1,?2,?3,?4,?5,NULL,?6)",
            params![project_id, next_revision, title, content_json, source, now_ms],
        ).map_err(|error| format!("Impossible d’ajouter la révision du projet : {error}"))?;
        let changed = transaction.execute(
            "UPDATE projects SET current_revision=?2,updated_at_ms=?3 WHERE project_id=?1 AND current_revision=?4 AND archived_at_ms IS NULL",
            params![project_id, next_revision, now_ms, expected_revision],
        ).map_err(|error| format!("Impossible d’activer la nouvelle révision du projet : {error}"))?;
        if changed != 1 {
            return Err("La révision du projet a changé pendant la sauvegarde; aucune modification n’a été validée.".to_owned());
        }
        if let Some(operation) = operation {
            let settings_json = serde_json::to_string(&operation.settings).map_err(|error| {
                format!("Impossible de sérialiser les réglages de classification : {error}")
            })?;
            let inputs_json = serde_json::to_string(&operation.inputs).map_err(|error| {
                format!("Impossible de sérialiser les entrées de classification : {error}")
            })?;
            let outputs_json = serde_json::to_string(&operation.outputs).map_err(|error| {
                format!("Impossible de sérialiser les sorties de classification : {error}")
            })?;
            let inserted = transaction.execute(
                "INSERT INTO operations(operation_id,project_id,draft_id,tool_id,status,settings_json,inputs_json,outputs_json,error,created_at_ms,started_at_ms,completed_at_ms,duration_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
                params![operation.operation_id, operation.project_id, operation.draft_id, operation.tool_id, operation.status,
                    settings_json, inputs_json, outputs_json, operation.error, operation.created_at_ms,
                    operation.started_at_ms, operation.completed_at_ms, operation.duration_ms],
            ).map_err(|error| format!("Impossible d’enregistrer l’opération avec la révision : {error}"))?;
            if inserted != 1 {
                return Err("L’opération de classification n’a pas été enregistrée.".to_owned());
            }
        }
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider la nouvelle révision : {error}"))?;
        Ok(next_revision)
    }

    pub fn ensure_native_initial_revision(
        &self,
        project_id: &str,
        title: &str,
    ) -> Result<bool, String> {
        let project_id = project_id.trim();
        let title = title.trim();
        if project_id.is_empty() || title.is_empty() {
            return Err("project_id et title doivent être non vides.".to_owned());
        }
        let has_revision: bool = self
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM project_revisions WHERE project_id=?1)",
                [project_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de vérifier project_revisions : {error}"))?;
        if has_revision {
            return Ok(false);
        }

        let existing_project: Option<(String, i64, Option<i64>)> = self
            .connection
            .query_row(
                "SELECT title, current_revision, archived_at_ms FROM projects WHERE project_id=?1",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier projects : {error}"))?;

        let now_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;

        let final_title = match existing_project {
            Some((existing_title, current_revision, archived_at_ms)) => {
                if current_revision != 1 || archived_at_ms.is_some() {
                    return Ok(false);
                }
                if existing_title.trim().is_empty() || existing_title == project_id {
                    self.connection
                        .execute(
                            "UPDATE projects SET title=?2, updated_at_ms=?3 WHERE project_id=?1",
                            params![project_id, title, now_ms],
                        )
                        .map_err(|error| {
                            format!("Impossible de mettre à jour le titre du projet natif : {error}")
                        })?;
                    title.to_owned()
                } else {
                    existing_title
                }
            }
            None => {
                self.connection
                    .execute(
                        "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES(?1,?2,1,'native',?3,?3)",
                        params![project_id, title, now_ms],
                    )
                    .map_err(|error| format!("Impossible d'insérer le projet natif : {error}"))?;
                title.to_owned()
            }
        };

        let content_json = serde_json::json!({
            "schemaVersion": 5,
            "revision": 1,
            "updatedAt": crate::media::now_iso8601(),
            "projectId": project_id,
            "title": final_title,
            "capcutDrafts": [],
            "media": []
        });
        let raw_json = serde_json::to_string(&content_json)
            .map_err(|error| format!("Impossible de sérialiser la révision 1 : {error}"))?;

        self.connection
            .execute(
                "INSERT INTO project_revisions(project_id,revision,title,content_json,source,source_fingerprint,created_at_ms) VALUES(?1,1,?2,?3,'native',NULL,?4)",
                params![project_id, final_title, raw_json, now_ms],
            )
            .map_err(|error| format!("Impossible d'insérer la révision 1 : {error}"))?;
        Ok(true)
    }

    pub fn ensure_native_initial_revision_from_registry(
        &self,
        project_id: &str,
    ) -> Result<bool, String> {
        let project_id = project_id.trim();
        if project_id.is_empty() {
            return Ok(false);
        }
        let title: Option<String> = self
            .connection
            .query_row(
                "SELECT title FROM project_registry WHERE project_id=?1 AND archived=0",
                [project_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire project_registry : {error}"))?;
        let Some(title) = title else {
            return Ok(false);
        };

        let existing_project: Option<(i64, Option<String>, Option<i64>)> = self
            .connection
            .query_row(
                "SELECT current_revision, source, archived_at_ms FROM projects WHERE project_id=?1",
                [project_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier projects : {error}"))?;
        if let Some((current_revision, source, archived_at_ms)) = existing_project
            && (current_revision != 1
                || !matches!(source.as_deref(), Some("native" | "registry"))
                || archived_at_ms.is_some())
        {
            return Ok(false);
        }

        let has_revision: bool = self
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM project_revisions WHERE project_id=?1)",
                [project_id],
                |row| row.get(0),
            )
            .map_err(|error| format!("Impossible de vérifier project_revisions : {error}"))?;
        if has_revision {
            return Ok(false);
        }

        self.ensure_native_initial_revision(project_id, &title)
    }
}

#[cfg(test)]
mod tests {
    use super::{Database, OperationRecord};
    use serde_json::json;
    use std::fs;

    #[test]
    fn comparison_revision_and_operation_are_saved_atomically_for_the_matching_tool() {
        let root = std::env::temp_dir().join(format!(
            "track-content-comparison-revision-{}",
            uuid::Uuid::new_v4()
        ));
        let mut database = Database::open_at(&root).unwrap();
        database.connection.execute(
            "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms) VALUES('project-a','Projet A',1,'native',1,1)",
            [],
        ).unwrap();
        let original = json!({
            "schemaVersion": 5,
            "revision": 1,
            "updatedAt": "2026-10-20T00:00:00.000Z",
            "projectId": "project-a",
            "title": "Projet A",
            "media": [],
            "comparison": {"title": "avant"},
        });
        database.connection.execute(
            "INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms) VALUES('project-a',1,'Projet A',?1,'native',1)",
            [serde_json::to_string(&original).unwrap()],
        ).unwrap();

        let mut content = original;
        content["comparison"]["title"] = json!("après");
        let operation = OperationRecord {
            operation_id: "comparison-save-1".to_owned(),
            project_id: "project-a".to_owned(),
            draft_id: Some("draft-a".to_owned()),
            tool_id: "comparison".to_owned(),
            status: "completed".to_owned(),
            settings: json!({"timelineMode": "split"}),
            inputs: json!({"expectedRevision": 1}),
            outputs: json!({"revision": 2}),
            error: None,
            created_at_ms: 20,
            started_at_ms: Some(20),
            completed_at_ms: Some(20),
            duration_ms: Some(0),
        };

        assert_eq!(
            database
                .save_project_revision_and_operation_for_tool(
                    "project-a",
                    1,
                    &content,
                    &operation,
                    "comparison",
                )
                .unwrap(),
            2
        );
        assert_eq!(database.list_operations("project-a").unwrap().len(), 1);
        assert_eq!(
            database
                .load_project_revision("project-a")
                .unwrap()
                .1
                .pointer("/comparison/title")
                .and_then(serde_json::Value::as_str),
            Some("après")
        );

        drop(database);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn active_project_with_missing_current_revision_is_distinct_from_absent_or_archived() {
        let root = std::env::temp_dir().join(format!(
            "track-content-project-revision-load-{}",
            uuid::Uuid::new_v4()
        ));
        let database = Database::open_at(&root).unwrap();
        database
            .connection
            .execute(
                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms,archived_at_ms)
                 VALUES('active-missing','Projet actif',2,'native',1,1,NULL),
                       ('archived-missing','Projet archivé',2,'native',1,1,2)",
                [],
            )
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO project_revisions(project_id,revision,title,content_json,source,created_at_ms)
                 VALUES('active-missing',1,'Projet actif','{}','native',1)",
                [],
            )
            .unwrap();

        let absent_error = database
            .load_project_revision("unknown-project")
            .unwrap_err();
        let archived_error = database
            .load_project_revision("archived-missing")
            .unwrap_err();
        let active_error = database
            .load_project_revision("active-missing")
            .unwrap_err();

        assert_eq!(
            absent_error,
            "Le projet unknown-project n’a pas de révision active lisible."
        );
        assert_eq!(
            archived_error,
            "Le projet archived-missing n’a pas de révision active lisible."
        );
        assert_eq!(
            active_error,
            "La révision courante 2 du projet active-missing est absente."
        );

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ensure_native_initial_revision_creates_project_and_rev1_and_is_idempotent() {
        let root = std::env::temp_dir().join(format!(
            "track-content-rev1-idempotent-{}",
            uuid::Uuid::new_v4()
        ));
        let database = Database::open_at(&root).unwrap();

        assert!(
            database
                .ensure_native_initial_revision("proj-rev1", "Projet Rev 1")
                .unwrap()
        );
        assert!(
            !database
                .ensure_native_initial_revision("proj-rev1", "Projet Rev 1")
                .unwrap()
        );

        let (revision, content) = database.load_project_revision("proj-rev1").unwrap();
        assert_eq!(revision, 1);
        assert_eq!(content["projectId"], "proj-rev1");
        assert_eq!(content["title"], "Projet Rev 1");
        assert_eq!(content["media"], json!([]));

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ensure_native_initial_revision_from_registry_heals_legacy_native_project_with_missing_rev1() {
        let root = std::env::temp_dir().join(format!(
            "track-content-rev1-heal-{}",
            uuid::Uuid::new_v4()
        ));
        let database = Database::open_at(&root).unwrap();

        database
            .connection
            .execute(
                "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
                 VALUES('00000017','proj-0017','EP01 ASML',NULL,0,'missing','0000',1)",
                [],
            )
            .unwrap();
        database
            .connection
            .execute(
                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms)
                 VALUES('proj-0017','EP01 ASML',1,'native',1,1)",
                [],
            )
            .unwrap();

        assert!(
            database
                .ensure_native_initial_revision_from_registry("proj-0017")
                .unwrap()
        );
        let (revision, content) = database.load_project_revision("proj-0017").unwrap();
        assert_eq!(revision, 1);
        assert_eq!(content["projectId"], "proj-0017");

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ensure_native_initial_revision_from_registry_heals_registry_sourced_project_and_allows_save() {
        let root = std::env::temp_dir().join(format!(
            "track-content-rev1-registry-heal-{}",
            uuid::Uuid::new_v4()
        ));
        let mut database = Database::open_at(&root).unwrap();

        database
            .connection
            .execute(
                "INSERT INTO project_registry(folder_id,project_id,title,draft_id,archived,link_status,source_fingerprint,updated_at_ms)
                 VALUES('00000017','proj-0017-reg','EP01 — ASML',NULL,0,'missing','0000',1)",
                [],
            )
            .unwrap();
        // Exact path hit by active-planner / studio when propagating from project_registry:
        // inserts projects with source='registry' and current_revision=1 without a project_revisions row.
        database.ensure_project_record("proj-0017-reg").unwrap();

        assert!(
            database
                .ensure_native_initial_revision_from_registry("proj-0017-reg")
                .unwrap()
        );
        let (revision, mut content) = database.load_project_revision("proj-0017-reg").unwrap();
        assert_eq!(revision, 1);
        assert_eq!(content["projectId"], "proj-0017-reg");
        assert_eq!(content["title"], "EP01 — ASML");

        content["media"] = json!([{"id": "m1"}]);
        let next_rev = database
            .save_project_revision("proj-0017-reg", 1, &content)
            .unwrap();
        assert_eq!(next_rev, 2);

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ensure_native_initial_revision_never_masks_corrupted_revision_two() {
        let root = std::env::temp_dir().join(format!(
            "track-content-rev2-corrupt-{}",
            uuid::Uuid::new_v4()
        ));
        let database = Database::open_at(&root).unwrap();

        database
            .connection
            .execute(
                "INSERT INTO projects(project_id,title,current_revision,source,created_at_ms,updated_at_ms)
                 VALUES('proj-corrupt','Corrupt',2,'native',1,1)",
                [],
            )
            .unwrap();

        assert!(
            !database
                .ensure_native_initial_revision("proj-corrupt", "Corrupt")
                .unwrap()
        );
        let err = database.load_project_revision("proj-corrupt").unwrap_err();
        assert!(err.contains("La révision courante 2"));

        drop(database);
        fs::remove_dir_all(root).unwrap();
    }
}
