use super::print_json;
use serde_json::json;
use std::fs;
use std::sync::{Arc, mpsc};
use std::time::Duration;

pub(super) fn list() -> Result<(), String> {
    super::projects::sync_registry()?;
    let rows = crate::dossiers::DossierStore::discover()?.list()?;
    print_json(&dossier_list_response(&rows))
}

pub(super) fn show(folder_id: &str) -> Result<(), String> {
    super::projects::sync_registry()?;
    let view = crate::dossiers::DossierStore::discover()?.load(folder_id)?;
    print_json(&dossier_show_response(&view))
}

fn dossier_list_response(rows: &[crate::dossiers::DossierSummary]) -> serde_json::Value {
    let projects = rows
        .iter()
        .map(|row| {
            json!({
                "folder_id": row.folder_id,
                "title": row.title,
                "content_type": row.content_type,
            })
        })
        .collect::<Vec<_>>();
    json!({"schema_version": 1, "projects": projects})
}

fn dossier_show_response(view: &crate::dossiers::DossierView) -> serde_json::Value {
    let prompts = view
        .prompt_files
        .iter()
        .map(prompt_file_json)
        .collect::<Vec<_>>();
    let revisions = view
        .revisions
        .iter()
        .map(|revision| {
            let prompts = revision
                .prompt_files
                .iter()
                .map(prompt_file_json)
                .collect::<Vec<_>>();
            json!({
                "source_fingerprint": revision.source_fingerprint,
                "documents": revision.documents,
                "prompts": prompts,
            })
        })
        .collect::<Vec<_>>();
    json!({
        "schema_version": 1,
        "project": {
            "folder_id": view.summary.folder_id,
            "title": view.summary.title,
            "content_type": view.summary.content_type,
        },
        "documents": view.documents,
        "prompts": prompts,
        "revisions": revisions,
        "users_sha256": view.users_sha256,
        "read_only": true,
    })
}

fn prompt_file_json(prompt: &crate::dossiers::DossierPromptFile) -> serde_json::Value {
    json!({
        "file_name": prompt.file_name,
        "title": prompt.title,
        "content": prompt.content,
        "is_scene": prompt.is_scene,
    })
}

pub(super) fn preview_create(project_id: &str) -> Result<(), String> {
    let project = crate::storage::Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            format!("Le projet natif {project_id} n’existe pas dans la bibliothèque Desktop.")
        })?;
    let preview = crate::dossiers::DossierStore::discover()?.preview_project_dossier(&project)?;
    print_json(&serde_json::json!({
        "schema_version": 1,
        "format": "track-content-dossier-create-preview-v1",
        "approval_required_in_desktop": true,
        "preview": preview,
    }))
}

pub(super) fn preview_import(source_path: &str) -> Result<(), String> {
    let source = resolve_dossier_import_source_path(source_path)?;
    let store = crate::dossiers::DossierStore::discover()?;
    let preview = run_dossier_import_with_progress("preview", move |control| {
        store.preview_import_controlled(&source, &control)
    })?;
    let apply_args = json!([
        "dossiers",
        "import-apply",
        preview.source_path.clone(),
        preview.source_fingerprint.clone(),
        "--confirm"
    ]);
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-dossier-import-preview-v1",
        "preview": {
            "source_path": preview.source_path,
            "source_fingerprint": preview.source_fingerprint,
            "project_count": preview.project_count,
            "file_count": preview.file_count,
            "artifact_count": preview.artifact_count,
            "legacy_artifact_count": preview.legacy_artifact_count,
            "legacy_execution_count": preview.legacy_execution_count,
            "unlinked_history_count": preview.unlinked_history_count,
            "bytes": preview.bytes,
            "new_projects": preview.new_projects,
            "divergent_projects": preview.divergent_projects,
            "already_imported": preview.already_imported,
        },
        "confirmation_required": true,
        "apply_args": apply_args,
        "source_read_only": true,
    }))
}

pub(super) fn apply_import(source_path: &str, fingerprint: &str) -> Result<(), String> {
    if fingerprint.len() != 64 || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("Empreinte source invalide : indique les 64 caractères hexadécimaux retournés par import-preview.".to_owned());
    }
    let source = resolve_dossier_import_source_path(source_path)?;
    let expected_fingerprint = fingerprint.to_owned();
    let store = crate::dossiers::DossierStore::discover()?;
    let report = run_dossier_import_with_progress("apply", move |control| {
        store.apply_import_controlled(&source, &expected_fingerprint, &control)
    })?;
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-dossier-import-result-v1",
        "source_fingerprint": report.source_fingerprint,
        "projects_added": report.projects_added,
        "files_added": report.files_added,
        "artifact_count": report.artifact_count,
        "legacy_artifact_count": report.legacy_artifact_count,
        "legacy_execution_count": report.legacy_execution_count,
        "unlinked_history_count": report.unlinked_history_count,
        "divergent_projects_preserved": report.divergent_projects_preserved,
        "already_imported": report.already_imported,
        "index_cleanup_warning": report.index_cleanup_warning,
        "confirmed_in_cli": true,
        "source_read_only": true,
    }))
}

fn resolve_dossier_import_source_path(source_path: &str) -> Result<std::path::PathBuf, String> {
    if source_path.trim().is_empty() {
        return Err("Le chemin source project/ est obligatoire.".to_owned());
    }
    let source = std::path::PathBuf::from(source_path);
    let metadata = fs::symlink_metadata(&source)
        .map_err(|error| format!("Dossier source project/ inaccessible : {error}"))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err("La source d’import doit être un dossier project/ régulier.".to_owned());
    }
    source
        .canonicalize()
        .map_err(|error| format!("Impossible de résoudre le chemin source project/ : {error}"))
}

fn run_dossier_import_with_progress<T>(
    phase: &'static str,
    task: impl FnOnce(Arc<crate::dossiers::DossierImportControl>) -> Result<T, String> + Send + 'static,
) -> Result<T, String>
where
    T: Send + 'static,
{
    let control = Arc::new(crate::dossiers::DossierImportControl::new());
    let worker_control = Arc::clone(&control);
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .name(format!("dossiers-import-{phase}"))
        .spawn(move || {
            let _ = sender.send(task(worker_control));
        })
        .map_err(|error| format!("Impossible de démarrer le travail d’import : {error}"))?;

    let mut last_progress = crate::dossiers::DossierImportProgress::default();
    let cancellation_marker = std::env::var_os("TRACK_AGENT_CANCEL_FILE")
        .map(std::path::PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty());
    let mut cancellation_requested = false;
    loop {
        match receiver.recv_timeout(Duration::from_secs(2)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if !cancellation_requested
                    && cancellation_marker
                        .as_ref()
                        .is_some_and(|marker| marker.is_file())
                {
                    control.request_cancel();
                    cancellation_requested = true;
                }
                let progress = control.progress();
                if progress != last_progress {
                    eprintln!(
                        "{}",
                        json!({
                            "schema_version": 1,
                            "event": "dossier-import-progress",
                            "phase": phase,
                            "progress": {
                                "phase": progress.phase.clone(),
                                "completed_bytes": progress.completed_bytes,
                                "total_bytes": progress.total_bytes,
                                "files_completed": progress.files_completed,
                                "total_files": progress.total_files,
                                "current_file": progress.current_file.clone(),
                            }
                        })
                    );
                    last_progress = progress;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(
                    "Le travailleur d’import s’est arrêté sans transmettre son résultat."
                        .to_owned(),
                );
            }
        }
    }
}

#[cfg(test)]
mod contract_tests {
    use crate::dossiers::{DossierPromptFile, DossierRevision, DossierSummary, DossierView};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    fn assert_matches_schema(value: &Value, schema_source: &str) {
        let schema: Value = serde_json::from_str(schema_source).expect("schema must be valid JSON");
        let validator = jsonschema::validator_for(&schema).expect("schema must compile");
        let errors = validator
            .iter_errors(value)
            .map(|error| error.to_string())
            .collect::<Vec<_>>();
        assert!(errors.is_empty(), "schema validation errors: {errors:#?}");
    }

    #[test]
    fn dossier_list_response_preserves_the_v1_project_fields() {
        let rows = vec![DossierSummary {
            folder_id: "00000012".to_owned(),
            title: "Projet test".to_owned(),
            content_type: "formation".to_owned(),
        }];

        let response = super::dossier_list_response(&rows);
        assert_matches_schema(
            &response,
            include_str!("../../schemas/dossier-response.v1.schema.json"),
        );
        assert_eq!(
            response,
            json!({
                "schema_version": 1,
                "projects": [{
                    "folder_id": "00000012",
                    "title": "Projet test",
                    "content_type": "formation",
                }],
            })
        );
    }

    #[test]
    fn dossier_show_response_preserves_documents_prompts_and_revisions() {
        let prompt = DossierPromptFile {
            file_name: "scene-01.md".to_owned(),
            title: "Scène 1".to_owned(),
            content: "Plan d’ouverture".to_owned(),
            is_scene: true,
        };
        let documents = BTreeMap::from([
            ("Info.md".to_owned(), "Identité".to_owned()),
            ("Prompts.md".to_owned(), "Prompt racine".to_owned()),
            ("plan.md".to_owned(), "Plan".to_owned()),
            ("users.md".to_owned(), "Notes".to_owned()),
        ]);
        let view = DossierView {
            summary: DossierSummary {
                folder_id: "00000012".to_owned(),
                title: "Projet test".to_owned(),
                content_type: "formation".to_owned(),
            },
            documents: documents.clone(),
            prompt_files: vec![prompt.clone()],
            revisions: vec![DossierRevision {
                source_fingerprint: "0123456789abcdef".to_owned(),
                documents,
                prompt_files: vec![prompt],
            }],
            users_sha256: "a".repeat(64),
        };

        let response = super::dossier_show_response(&view);
        assert_matches_schema(
            &response,
            include_str!("../../schemas/dossier-response.v1.schema.json"),
        );
        let prompt = json!({
            "file_name": "scene-01.md",
            "title": "Scène 1",
            "content": "Plan d’ouverture",
            "is_scene": true,
        });
        let documents = json!({
            "Info.md": "Identité",
            "Prompts.md": "Prompt racine",
            "plan.md": "Plan",
            "users.md": "Notes",
        });
        assert_eq!(
            response,
            json!({
                "schema_version": 1,
                "project": {
                    "folder_id": "00000012",
                    "title": "Projet test",
                    "content_type": "formation",
                },
                "documents": documents,
                "prompts": [prompt.clone()],
                "revisions": [{
                    "source_fingerprint": "0123456789abcdef",
                    "documents": documents,
                    "prompts": [prompt],
                }],
                "users_sha256": "a".repeat(64),
                "read_only": true,
            })
        );
    }
}
