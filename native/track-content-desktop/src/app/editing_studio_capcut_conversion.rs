//! Caption conversion receipt validation, persistence, and worker polling.

use super::{
    ArtifactRecord, Command, Database, Digest, OperationRecord, PathBuf, TrackContentApp, Value,
    egui, json, parse_run_timestamp_ms,
};
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    sync::mpsc::{self, TryRecvError},
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct CaptionConversionWorkerContext {
    generation: u64,
    active_project_id: String,
    run_id: String,
    run_project_id: String,
    script_id: String,
    draft_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CaptionConversionRetryAction {
    RereadRunResult,
    RetryRegistration,
}

pub(super) struct CaptionConversionWorkerMessage {
    context: CaptionConversionWorkerContext,
    output: CaptionConversionWorkerOutput,
}

pub(super) struct DesktopExplorerOpenMessage {
    generation: u64,
    path: PathBuf,
    result: Result<(), String>,
}

struct CaptionConversionWorkerOutput {
    result: Option<Value>,
    report_path: Option<PathBuf>,
    backup_path: Option<PathBuf>,
    result_error: Option<String>,
    notice: Option<String>,
    project_id: Option<String>,
    lists: Option<(Vec<OperationRecord>, Vec<ArtifactRecord>)>,
}

#[derive(Clone)]
struct CaptionConversionProjectLink {
    project_id: String,
    draft_id: Option<String>,
    title: String,
    capcut_title: Option<String>,
}

fn caption_conversion_context_matches(
    expected: &CaptionConversionWorkerContext,
    current: &CaptionConversionWorkerContext,
) -> bool {
    expected == current
}

fn caption_conversion_retry_context_for_failure(
    failed: &CaptionConversionWorkerContext,
    current: &CaptionConversionWorkerContext,
) -> Option<CaptionConversionWorkerContext> {
    caption_conversion_context_matches(failed, current).then(|| failed.clone())
}

fn caption_conversion_retry_action_for_state(
    has_result: bool,
    has_error: bool,
    is_loading: bool,
    retry_context_is_current: bool,
) -> Option<CaptionConversionRetryAction> {
    if !has_error || is_loading || !retry_context_is_current {
        return None;
    }
    Some(if has_result {
        CaptionConversionRetryAction::RetryRegistration
    } else {
        CaptionConversionRetryAction::RereadRunResult
    })
}

fn start_desktop_explorer_worker(
    ctx: &egui::Context,
    generation: u64,
    path: PathBuf,
    select_file: bool,
    launch: impl FnOnce(PathBuf, bool) -> Result<(), String> + Send + 'static,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send + 'static>) -> Result<(), String>,
) -> Result<mpsc::Receiver<DesktopExplorerOpenMessage>, String> {
    let (sender, receiver) = mpsc::channel();
    let worker_ctx = ctx.clone();
    let worker_path = path.clone();
    let task = Box::new(move || {
        let result = launch(worker_path.clone(), select_file);
        let _ = sender.send(DesktopExplorerOpenMessage {
            generation,
            path: worker_path,
            result,
        });
        worker_ctx.request_repaint();
    });
    spawn(task)?;
    Ok(receiver)
}

fn desktop_explorer_open_error(
    message: DesktopExplorerOpenMessage,
    current_generation: u64,
) -> Option<String> {
    (message.generation == current_generation)
        .then(|| {
            message.result.err().map(|error| {
                format!(
                    "Impossible d’ouvrir l’Explorateur sur {} : {error}",
                    message.path.display()
                )
            })
        })
        .flatten()
}

fn launch_desktop_explorer(path: PathBuf, select_file: bool) -> Result<(), String> {
    let mut command = Command::new("explorer.exe");
    if select_file {
        command.arg("/select,");
    }
    command
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn spawn_desktop_explorer_worker(task: Box<dyn FnOnce() + Send + 'static>) -> Result<(), String> {
    std::thread::Builder::new()
        .name("capture-reveal-desktop-path".to_owned())
        .spawn(task)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn project_lists_belong_to_active_project(active_project_id: &str, project_id: &str) -> bool {
    active_project_id == project_id
}

fn caption_conversion_receipt_from_run(run: &Value, script_id: &str) -> Result<Value, String> {
    let expected_format = if script_id == "capcut.caption-conversion-preflight" {
        "track-content-desktop-capcut-caption-preflight"
    } else {
        "track-content-desktop-capcut-caption-conversion"
    };
    let logs = run
        .get("logs")
        .and_then(Value::as_array)
        .ok_or_else(|| "Le run terminé ne contient aucun journal de sortie.".to_owned())?;
    let mut malformed_json = None;
    for entry in logs {
        if entry.get("stream").and_then(Value::as_str) != Some("stdout") {
            continue;
        }
        let Some(message) = entry.get("message").and_then(Value::as_str) else {
            continue;
        };
        match serde_json::from_str::<Value>(message) {
            Ok(value) if value.get("format").and_then(Value::as_str) == Some(expected_format) => {
                return Ok(value);
            }
            Ok(_) => {}
            Err(error) => malformed_json = Some(error),
        }
    }
    Err(match malformed_json {
        Some(error) => format!(
            "Aucun reçu natif CapCut n’a été trouvé; une ligne JSON du journal est illisible : {error}"
        ),
        None => {
            "Le run est terminé, mais son résultat CapCut ne contient pas le reçu natif attendu."
                .to_owned()
        }
    })
}

fn caption_conversion_receipt_draft_id<'a>(result: &'a Value, script_id: &str) -> Option<&'a str> {
    if script_id == "capcut.caption-conversion-preflight" {
        result.pointer("/result/draftId").and_then(Value::as_str)
    } else {
        result
            .pointer("/target/draftId")
            .and_then(Value::as_str)
            .or_else(|| result.get("draftId").and_then(Value::as_str))
    }
}

fn validate_caption_conversion_link(
    run: &Value,
    result: &Value,
    script_id: &str,
    project_link: Option<&CaptionConversionProjectLink>,
) -> Result<(), String> {
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty() && *value != "desktop-global")
        .ok_or_else(|| "Le run de conversion ne porte pas de projectId natif.".to_owned())?;
    let requested_draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| "Le run de conversion ne porte pas le draftId demandé.".to_owned())?;
    let receipt_draft_id = caption_conversion_receipt_draft_id(result, script_id)
        .ok_or_else(|| "Le reçu CapCut ne porte pas son draftId cible.".to_owned())?;
    if receipt_draft_id != requested_draft_id {
        return Err("Le draftId du reçu ne correspond pas aux entrées du run.".to_owned());
    }
    if result
        .get("draftId")
        .and_then(Value::as_str)
        .is_some_and(|draft_id| draft_id != requested_draft_id)
    {
        return Err("Le draftId racine du reçu ne correspond pas aux entrées du run.".to_owned());
    }
    if result
        .get("projectId")
        .and_then(Value::as_str)
        .is_some_and(|receipt_project_id| receipt_project_id != project_id)
    {
        return Err("Le projectId du reçu ne correspond pas au projet du run.".to_owned());
    }
    let Some(project) = project_link.filter(|project| project.project_id == project_id) else {
        return Err(
            "Le rapport est conservé, mais le projet natif du run n’est pas présent dans le catalogue."
                .to_owned(),
        );
    };
    if project.draft_id.as_deref() != Some(requested_draft_id)
        || project.capcut_title.as_deref() != Some(project.title.as_str())
    {
        return Err("Le rapport est conservé, mais le projet natif n’a plus la liaison CapCut exacte requise pour l’enregistrer.".to_owned());
    }
    Ok(())
}

fn caption_conversion_output_error(
    result: Option<Value>,
    report_path: Option<PathBuf>,
    backup_path: Option<PathBuf>,
    error: impl Into<String>,
) -> CaptionConversionWorkerOutput {
    CaptionConversionWorkerOutput {
        result,
        report_path,
        backup_path,
        result_error: Some(error.into()),
        notice: None,
        project_id: None,
        lists: None,
    }
}

fn load_caption_conversion_output(
    run: &Value,
    active_project_id: &str,
    project_link: Option<CaptionConversionProjectLink>,
) -> CaptionConversionWorkerOutput {
    let script_id = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let result = match caption_conversion_receipt_from_run(run, script_id) {
        Ok(result) => result,
        Err(error) => return caption_conversion_output_error(None, None, None, error),
    };
    if let Err(error) =
        validate_caption_conversion_link(run, &result, script_id, project_link.as_ref())
    {
        return caption_conversion_output_error(Some(result), None, None, error);
    }
    if script_id == "capcut.caption-conversion-preflight" {
        return CaptionConversionWorkerOutput {
            result: Some(result),
            report_path: None,
            backup_path: None,
            result_error: None,
            notice: None,
            project_id: None,
            lists: None,
        };
    }
    if result.get("status").and_then(Value::as_str) == Some("already_applied") {
        return CaptionConversionWorkerOutput {
            result: Some(result),
            report_path: None,
            backup_path: None,
            result_error: None,
            notice: Some("La piste de textes standards existe déjà et son audit confirme l’état idempotent; aucune écriture n’a été relancée.".to_owned()),
            project_id: None,
            lists: None,
        };
    }
    if result.get("status").and_then(Value::as_str) != Some("completed") {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Le reçu de conversion n’annonce ni un état déjà appliqué ni une conversion terminée.",
        );
    }
    let Some(report_text) = result.get("reportPath").and_then(Value::as_str) else {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Le reçu de conversion n’annonce aucun rapport local consultable.",
        );
    };
    let Some(local_app_data) = crate::desktop_data::local_root_os().map(PathBuf::from) else {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le rapport Desktop ne peut pas être consulté.",
        );
    };
    let backup_root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("backups")
        .join("capcut");
    let root = match fs::canonicalize(&backup_root) {
        Ok(path) => path,
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                format!("Dossier des sauvegardes Desktop inaccessible : {error}"),
            );
        }
    };
    let raw_report_path = Path::new(report_text);
    if !raw_report_path.is_absolute() {
        return caption_conversion_output_error(
            Some(result),
            None,
            None,
            "Le chemin du rapport de conversion n’est pas absolu.",
        );
    }
    match fs::symlink_metadata(raw_report_path) {
        Ok(metadata)
            if metadata.is_file()
                && !metadata.file_type().is_symlink()
                && metadata.len() <= 4 * 1024 * 1024 => {}
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                "Le rapport de conversion n’est pas un fichier JSON ordinaire de moins de 4 Mio.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                format!("Métadonnées du rapport indisponibles : {error}"),
            );
        }
    };
    let report_path = match fs::canonicalize(raw_report_path) {
        Ok(path)
            if path.starts_with(&root)
                && path
                    .file_name()
                    .is_some_and(|name| name == "conversion-result.json") =>
        {
            path
        }
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                "Le rapport de conversion se trouve hors des sauvegardes CapCut Desktop.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                None,
                None,
                format!("Rapport CapCut introuvable : {error}"),
            );
        }
    };
    let backup_path = report_path.parent().map(PathBuf::from);
    let mut report_file = match File::open(&report_path) {
        Ok(file) => file,
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                format!("Ouverture du rapport CapCut impossible : {error}"),
            );
        }
    };
    let opened_metadata = match report_file.metadata() {
        Ok(metadata) if metadata.is_file() && metadata.len() <= 4 * 1024 * 1024 => metadata,
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                "Le rapport de conversion a changé ou dépasse la limite de 4 Mio.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                format!("Métadonnées du rapport indisponibles : {error}"),
            );
        }
    };
    let mut report_bytes = Vec::with_capacity(opened_metadata.len() as usize);
    if let Err(error) = report_file
        .by_ref()
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut report_bytes)
    {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            format!("Lecture du rapport de conversion impossible : {error}"),
        );
    }
    if report_bytes.len() > 4 * 1024 * 1024 {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            "Le rapport de conversion dépasse la limite de lecture de 4 Mio.",
        );
    }
    let persisted: Value = match serde_json::from_slice::<Value>(&report_bytes) {
        Ok(value)
            if value.get("format").and_then(Value::as_str)
                == Some("track-content-desktop-capcut-caption-conversion") =>
        {
            value
        }
        Ok(_) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                "Le fichier de rapport de conversion n’a pas le format attendu.",
            );
        }
        Err(error) => {
            return caption_conversion_output_error(
                Some(result),
                Some(report_path),
                backup_path,
                format!("Le JSON du rapport de conversion est illisible : {error}"),
            );
        }
    };
    if persisted.get("operationId") != result.get("operationId")
        || persisted.pointer("/target/draftId") != result.pointer("/target/draftId")
    {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            "Le rapport disque ne correspond pas au reçu du run.",
        );
    }
    let project_id = run
        .get("projectId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let draft_id = run
        .pointer("/inputs/draftId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if persisted.pointer("/target/draftId").and_then(Value::as_str) != Some(draft_id) {
        return caption_conversion_output_error(
            Some(result),
            Some(report_path),
            backup_path,
            "Le draftId du rapport disque ne correspond pas au draftId exact du run.",
        );
    }
    let base_output =
        |result_error: Option<String>,
         notice: Option<String>,
         lists: Option<(Vec<OperationRecord>, Vec<ArtifactRecord>)>| {
            CaptionConversionWorkerOutput {
                result: Some(result.clone()),
                report_path: Some(report_path.clone()),
                backup_path: backup_path.clone(),
                result_error,
                notice,
                project_id: Some(project_id.to_owned()),
                lists,
            }
        };
    if let Err(error) =
        validate_caption_conversion_link(run, &result, script_id, project_link.as_ref())
    {
        return base_output(Some(error), None, None);
    }
    let Some(created_at_ms) = run.get("createdAt").and_then(parse_run_timestamp_ms) else {
        return base_output(
            Some("L’horodatage du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned()),
            None,
            None,
        );
    };
    let Some(completed_at_ms) = run.get("completedAt").and_then(parse_run_timestamp_ms) else {
        return base_output(
            Some("L’horodatage de fin du run est illisible; rapport conservé sans entrée d’opération SQLite.".to_owned()),
            None,
            None,
        );
    };
    let started_at_ms = run.get("startedAt").and_then(parse_run_timestamp_ms);
    let duration_ms = started_at_ms
        .and_then(|started| completed_at_ms.checked_sub(started))
        .filter(|duration| *duration >= 0);
    let operation_id = persisted
        .get("operationId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(operation_suffix) = operation_id.strip_prefix("caption-conversion-") else {
        return base_output(
            Some("Le rapport n’a pas d’identifiant d’opération.".to_owned()),
            None,
            None,
        );
    };
    if operation_suffix.len() != 36
        || !operation_suffix
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() || byte == b'-')
    {
        return base_output(
            Some("L’identifiant d’opération du rapport est invalide.".to_owned()),
            None,
            None,
        );
    }
    let scoped_id = format!(
        "{:x}",
        sha2::Sha256::digest(format!("{project_id}:{operation_id}").as_bytes())
    );
    let artifact_id = format!("reuse-{scoped_id}");
    let sha256 = format!("{:x}", sha2::Sha256::digest(&report_bytes));
    let backup = persisted.get("backup").cloned().unwrap_or(Value::Null);
    let operation = OperationRecord {
        operation_id: operation_id.to_owned(),
        project_id: project_id.to_owned(),
        draft_id: Some(draft_id.to_owned()),
        tool_id: "reuse".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"action": "caption-conversion", "alreadyApplied": false}),
        inputs: json!({"draftId": draft_id, "operationId": operation_id}),
        outputs: json!({"artifactId": artifact_id, "reportPath": report_path.display().to_string(), "backup": backup, "track": persisted.get("track"), "audit": persisted.pointer("/conversion/audit")}),
        error: None,
        created_at_ms,
        started_at_ms,
        completed_at_ms: Some(completed_at_ms),
        duration_ms,
    };
    let artifact = ArtifactRecord {
        artifact_id,
        project_id: project_id.to_owned(),
        tool_id: "reuse".to_owned(),
        kind: "report".to_owned(),
        name: format!("caption-conversion-{operation_suffix}.json"),
        mime_type: "application/json".to_owned(),
        storage_ref: report_path.display().to_string(),
        sha256,
        prompt: None,
        metadata: json!({"draftId": draft_id, "operationId": operation_id, "backup": backup}),
        created_at_ms,
        updated_at_ms: completed_at_ms,
    };
    let registration = Database::open().and_then(|mut database| {
        database.save_operation_and_artifact(&operation, &artifact)?;
        if project_lists_belong_to_active_project(active_project_id, project_id) {
            Ok(Some((
                database.list_operations(project_id)?,
                database.list_artifacts(project_id)?,
            )))
        } else {
            Ok(None)
        }
    });
    match registration {
        Ok(lists) => base_output(
            None,
            Some(format!(
                "Opération {operation_id} et rapport enregistrés dans SQLite pour {}.",
                project_link
                    .as_ref()
                    .map(|project| project.title.as_str())
                    .unwrap_or("le projet du run")
            )),
            lists,
        ),
        Err(error) => base_output(
            Some(format!(
                "La conversion a réussi et le rapport est conservé, mais son enregistrement dans SQLite a échoué : {error}"
            )),
            None,
            None,
        ),
    }
}

impl TrackContentApp {
    pub(super) fn ensure_caption_conversion_result_loaded(&mut self, ctx: &egui::Context) {
        let Some(run) = self.scripts.run.clone() else {
            self.reset_caption_conversion_context();
            return;
        };
        let script_id = run
            .get("scriptId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(
            script_id,
            "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
        ) {
            self.reset_caption_conversion_context();
            return;
        }
        let run_id = run
            .get("runId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let run_project_id = run
            .get("projectId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        let draft_id = run
            .pointer("/inputs/draftId")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        if run_id.is_empty() {
            self.reset_caption_conversion_context();
            return;
        }
        let context_changed = self
            .workspaces
            .editing_studio_ui
            .capcut_caption
            .active_project_id
            != self.shell.project_id
            || self.workspaces.editing_studio_ui.capcut_caption.context_run_id != run_id
            || self
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .context_run_project_id
                != run_project_id
            || self
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .context_script_id
                != script_id
            || self
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .context_draft_id
                != draft_id;
        if context_changed {
            self.workspaces.editing_studio_ui.capcut_caption.generation = self
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .generation
                .wrapping_add(1);
            self.workspaces.editing_studio_ui.capcut_caption.active_project_id =
                self.shell.project_id.clone();
            self.workspaces.editing_studio_ui.capcut_caption.context_run_id = run_id.clone();
            self.workspaces.editing_studio_ui.capcut_caption.context_run_project_id =
                run_project_id;
            self.workspaces.editing_studio_ui.capcut_caption.context_script_id =
                script_id.to_owned();
            self.workspaces.editing_studio_ui.capcut_caption.context_draft_id = draft_id;
            self.workspaces.editing_studio_ui.capcut_caption.loaded_run_id.clear();
            self.workspaces.editing_studio_ui.capcut_caption.worker_rx = None;
            self.workspaces.editing_studio_ui.capcut_caption.loading = false;
            self.workspaces.editing_studio_ui.capcut_caption.conversion_result = None;
            self.workspaces.editing_studio_ui.capcut_caption.report_path = None;
            self.workspaces.editing_studio_ui.capcut_caption.backup_path = None;
            self.workspaces.editing_studio_ui.capcut_caption.result_error = None;
            self.workspaces.editing_studio_ui.capcut_caption.retry_context = None;
        }
        self.poll_caption_conversion_worker(ctx);
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if matches!(status, "queued" | "running")
            || self.workspaces.editing_studio_ui.capcut_caption.loaded_run_id == run_id
            || self.workspaces.editing_studio_ui.capcut_caption.loading
        {
            return;
        }
        if status != "completed" {
            self.workspaces.editing_studio_ui.capcut_caption.loaded_run_id = run_id;
            if matches!(status, "failed" | "cancelled") {
                self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(format!(
                    "Le run de conversion CapCut s’est terminé avec l’état « {status} »."
                ));
            }
            return;
        }
        self.workspaces.editing_studio_ui.capcut_caption.loaded_run_id = run_id;
        self.start_caption_conversion_worker(ctx, run);
    }

    fn reset_caption_conversion_context(&mut self) {
        let had_context = !self
            .workspaces
            .editing_studio_ui
            .capcut_caption
            .context_run_id
            .is_empty()
            || self.workspaces.editing_studio_ui.capcut_caption.loading
            || self.workspaces.editing_studio_ui.capcut_caption.worker_rx.is_some()
            || self.workspaces.editing_studio_ui.capcut_caption.conversion_result.is_some();
        if had_context {
            self.workspaces.editing_studio_ui.capcut_caption.generation = self
                .workspaces
                .editing_studio_ui
                .capcut_caption
                .generation
                .wrapping_add(1);
        }
        self.workspaces.editing_studio_ui.capcut_caption.active_project_id =
            self.shell.project_id.clone();
        self.workspaces.editing_studio_ui.capcut_caption.context_run_id.clear();
        self.workspaces.editing_studio_ui.capcut_caption.context_run_project_id
            .clear();
        self.workspaces.editing_studio_ui.capcut_caption.context_script_id.clear();
        self.workspaces.editing_studio_ui.capcut_caption.context_draft_id.clear();
        self.workspaces.editing_studio_ui.capcut_caption.loaded_run_id.clear();
        self.workspaces.editing_studio_ui.capcut_caption.worker_rx = None;
        self.workspaces.editing_studio_ui.capcut_caption.loading = false;
        self.workspaces.editing_studio_ui.capcut_caption.conversion_result = None;
        self.workspaces.editing_studio_ui.capcut_caption.report_path = None;
        self.workspaces.editing_studio_ui.capcut_caption.backup_path = None;
        self.workspaces.editing_studio_ui.capcut_caption.result_error = None;
        self.workspaces.editing_studio_ui.capcut_caption.retry_context = None;
    }

    fn current_caption_conversion_context(&self) -> CaptionConversionWorkerContext {
        CaptionConversionWorkerContext {
            generation: self.workspaces.editing_studio_ui.capcut_caption.generation,
            active_project_id: self.workspaces.editing_studio_ui.capcut_caption.active_project_id.clone(),
            run_id: self.workspaces.editing_studio_ui.capcut_caption.context_run_id.clone(),
            run_project_id: self.workspaces.editing_studio_ui.capcut_caption.context_run_project_id
                .clone(),
            script_id: self.workspaces.editing_studio_ui.capcut_caption.context_script_id.clone(),
            draft_id: self.workspaces.editing_studio_ui.capcut_caption.context_draft_id.clone(),
        }
    }

    fn caption_conversion_context_is_current(
        &self,
        expected: &CaptionConversionWorkerContext,
    ) -> bool {
        let Some(run) = self.scripts.run.as_ref() else {
            return false;
        };
        caption_conversion_context_matches(expected, &self.current_caption_conversion_context())
            && self.shell.project_id == expected.active_project_id
            && run.get("scriptId").and_then(Value::as_str) == Some(expected.script_id.as_str())
            && run.get("runId").and_then(Value::as_str) == Some(expected.run_id.as_str())
            && run
                .get("projectId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                == expected.run_project_id
            && run
                .pointer("/inputs/draftId")
                .and_then(Value::as_str)
                .unwrap_or_default()
                == expected.draft_id
    }

    pub(super) fn caption_conversion_retry_action(
        &self,
        has_result: bool,
    ) -> Option<CaptionConversionRetryAction> {
        let retry_context_is_current = self
            .workspaces
            .editing_studio_ui
            .capcut_caption
            .retry_context
            .as_ref()
            .is_some_and(|expected| self.caption_conversion_context_is_current(expected));
        caption_conversion_retry_action_for_state(
            has_result,
            self.workspaces.editing_studio_ui.capcut_caption.result_error.is_some(),
            self.workspaces.editing_studio_ui.capcut_caption.loading,
            retry_context_is_current,
        )
    }

    pub(super) fn retry_caption_conversion_result(&mut self, ctx: &egui::Context) {
        let has_result = self
            .workspaces
            .editing_studio_ui
            .capcut_caption
            .conversion_result
            .is_some();
        if self.caption_conversion_retry_action(has_result).is_none() {
            self.workspaces.editing_studio_ui.capcut_caption.retry_context = None;
            return;
        }
        self.workspaces.editing_studio_ui.capcut_caption.retry_context = None;
        self.workspaces.editing_studio_ui.capcut_caption.loaded_run_id.clear();
        self.workspaces.editing_studio_ui.capcut_caption.result_error = None;
        self.ensure_caption_conversion_result_loaded(ctx);
    }

    fn start_caption_conversion_worker(&mut self, ctx: &egui::Context, run: Value) {
        self.workspaces.editing_studio_ui.capcut_caption.generation =
            self.workspaces.editing_studio_ui.capcut_caption.generation.wrapping_add(1);
        let context = self.current_caption_conversion_context();
        let project_link = run
            .get("projectId")
            .and_then(Value::as_str)
            .and_then(|project_id| {
                self.project_catalog
                    .projects
                    .iter()
                    .find(|project| project.project_id == project_id)
            })
            .map(|project| CaptionConversionProjectLink {
                project_id: project.project_id.clone(),
                draft_id: project.draft_id.clone(),
                title: project.title.clone(),
                capcut_title: project.capcut_title.clone(),
            });
        let active_project_id = context.active_project_id.clone();
        let worker_ctx = ctx.clone();
        let (sender, receiver) = mpsc::channel();
        self.workspaces.editing_studio_ui.capcut_caption.worker_rx = Some(receiver);
        self.workspaces.editing_studio_ui.capcut_caption.loading = true;
        let worker_context = context.clone();
        let spawn = std::thread::Builder::new()
            .name("caption-conversion-result-loader".to_owned())
            .spawn(move || {
                let output = load_caption_conversion_output(&run, &active_project_id, project_link);
                let _ = sender.send(CaptionConversionWorkerMessage {
                    context: worker_context,
                    output,
                });
                worker_ctx.request_repaint();
            });
        if let Err(error) = spawn {
            self.workspaces.editing_studio_ui.capcut_caption.worker_rx = None;
            self.workspaces.editing_studio_ui.capcut_caption.loading = false;
            let current = self.current_caption_conversion_context();
            self.workspaces.editing_studio_ui.capcut_caption.retry_context =
                caption_conversion_retry_context_for_failure(&context, &current);
            self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(format!(
                "Le worker de lecture du résultat de conversion CapCut n’a pas pu démarrer : {error}"
            ));
        }
    }

    fn poll_caption_conversion_worker(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self
            .workspaces
            .editing_studio_ui
            .capcut_caption
            .worker_rx
            .take()
        else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                self.workspaces.editing_studio_ui.capcut_caption.loading = false;
                if !self.caption_conversion_context_is_current(&message.context) {
                    return;
                }
                self.workspaces.editing_studio_ui.capcut_caption.retry_context =
                    message.output.result_error.as_ref().and_then(|_| {
                        let current = self.current_caption_conversion_context();
                        caption_conversion_retry_context_for_failure(&message.context, &current)
                    });
                if let Some(result) = message.output.result {
                    self.workspaces.editing_studio_ui.capcut_caption.conversion_result =
                        Some(result);
                }
                if let Some(path) = message.output.report_path {
                    self.workspaces.editing_studio_ui.capcut_caption.report_path = Some(path);
                }
                if let Some(path) = message.output.backup_path {
                    self.workspaces.editing_studio_ui.capcut_caption.backup_path = Some(path);
                }
                self.workspaces.editing_studio_ui.capcut_caption.result_error =
                    message.output.result_error;
                if let Some(notice) = message.output.notice {
                    self.shell.notice = Some(notice);
                }
                if message.output.project_id.as_deref() == Some(self.shell.project_id.as_str()) {
                    if let Some((operations, artifacts)) = message.output.lists {
                        self.shell.operations = operations;
                        self.shell.artifacts = artifacts;
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.workspaces.editing_studio_ui.capcut_caption.worker_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(120));
            }
            Err(TryRecvError::Disconnected) => {
                self.workspaces.editing_studio_ui.capcut_caption.loading = false;
                let current = self.current_caption_conversion_context();
                if self.caption_conversion_context_is_current(&current) {
                    self.workspaces.editing_studio_ui.capcut_caption.retry_context =
                        caption_conversion_retry_context_for_failure(&current, &current);
                    self.workspaces.editing_studio_ui.capcut_caption.result_error = Some(
                        "Le worker du résultat de conversion CapCut s’est arrêté sans transmettre son résultat."
                            .to_owned(),
                    );
                } else {
                    self.workspaces.editing_studio_ui.capcut_caption.retry_context = None;
                }
            }
        }
    }

    pub(super) fn reveal_desktop_path(
        &mut self,
        ctx: &egui::Context,
        path: &std::path::Path,
        select_file: bool,
    ) {
        if self.capture.desktop_open_pending {
            return;
        }
        self.capture.desktop_open_generation =
            self.capture.desktop_open_generation.wrapping_add(1).max(1);
        let generation = self.capture.desktop_open_generation;
        self.capture.desktop_open_error = None;
        match start_desktop_explorer_worker(
            ctx,
            generation,
            path.to_path_buf(),
            select_file,
            launch_desktop_explorer,
            spawn_desktop_explorer_worker,
        ) {
            Ok(receiver) => {
                self.capture.desktop_open_rx = Some(receiver);
                self.capture.desktop_open_pending = true;
            }
            Err(error) => {
                let message = format!(
                    "Impossible de démarrer l’ouverture de {} : {error}",
                    path.display()
                );
                self.capture.desktop_open_error = Some(message.clone());
                self.shell.notice = Some(message);
            }
        }
    }

    pub(super) fn poll_desktop_path_open(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.capture.desktop_open_rx.take() else {
            return;
        };
        match receiver.try_recv() {
            Ok(message) => {
                if message.generation == self.capture.desktop_open_generation {
                    self.capture.desktop_open_pending = false;
                    self.capture.desktop_open_error =
                        desktop_explorer_open_error(message, self.capture.desktop_open_generation);
                    if let Some(error) = self.capture.desktop_open_error.as_ref() {
                        self.shell.notice = Some(error.clone());
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                self.capture.desktop_open_rx = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            Err(TryRecvError::Disconnected) => {
                self.capture.desktop_open_pending = false;
                let error =
                    "Le worker d’ouverture de l’Explorateur s’est arrêté sans résultat.".to_owned();
                self.capture.desktop_open_error = Some(error.clone());
                self.shell.notice = Some(error);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_explorer_spawn_refusal_is_returned_to_the_caller() {
        let context = egui::Context::default();
        let result = start_desktop_explorer_worker(
            &context,
            3,
            PathBuf::from("C:/result/report.json"),
            true,
            |_, _| Ok(()),
            |_| Err("thread creation refused".to_owned()),
        );
        assert!(
            result
                .err()
                .is_some_and(|error| error.contains("thread creation refused"))
        );
    }

    #[test]
    fn desktop_explorer_worker_returns_visible_failure_and_rejects_stale_reply() {
        let context = egui::Context::default();
        let receiver = start_desktop_explorer_worker(
            &context,
            3,
            PathBuf::from("C:/result/report.json"),
            true,
            |_, _| Err("Explorer refused to start".to_owned()),
            |task| {
                task();
                Ok(())
            },
        )
        .expect("worker launch");
        let message = receiver.try_recv().expect("worker response");
        assert!(
            desktop_explorer_open_error(message, 3)
                .is_some_and(|error| error.contains("Explorer refused to start"))
        );

        let stale = DesktopExplorerOpenMessage {
            generation: 2,
            path: PathBuf::from("C:/old/result.json"),
            result: Err("late failure".to_owned()),
        };
        assert_eq!(desktop_explorer_open_error(stale, 3), None);
    }

    #[test]
    fn desktop_explorer_worker_disconnect_is_detectable() {
        let context = egui::Context::default();
        let receiver = start_desktop_explorer_worker(
            &context,
            3,
            PathBuf::from("C:/result/report.json"),
            false,
            |_, _| Ok(()),
            |task| {
                drop(task);
                Ok(())
            },
        )
        .expect("worker launch");
        assert!(matches!(
            receiver.try_recv(),
            Err(TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn desktop_explorer_worker_keeps_slow_process_start_off_the_calling_thread() {
        let context = egui::Context::default();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let receiver = start_desktop_explorer_worker(
            &context,
            3,
            PathBuf::from("C:/result/report.json"),
            false,
            move |_, _| {
                started_tx.send(()).expect("signal launcher start");
                release_rx.recv().expect("release launcher");
                Ok(())
            },
            |task| {
                std::thread::spawn(task);
                Ok(())
            },
        )
        .expect("worker launch");
        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("launcher starts asynchronously");
        assert!(matches!(receiver.try_recv(), Err(TryRecvError::Empty)));
        release_tx.send(()).expect("release launcher");
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        loop {
            if receiver.try_recv().is_ok() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "worker did not reply");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn project_lists_are_only_returned_for_the_active_project() {
        assert!(project_lists_belong_to_active_project(
            "project-a",
            "project-a"
        ));
        assert!(!project_lists_belong_to_active_project(
            "project-a",
            "historic-project"
        ));
    }

    #[test]
    fn caption_conversion_context_rejects_results_from_old_contexts() {
        let expected = CaptionConversionWorkerContext {
            generation: 9,
            active_project_id: "active-project".to_owned(),
            run_id: "run-1".to_owned(),
            run_project_id: "run-project".to_owned(),
            script_id: "capcut.caption-conversion-apply".to_owned(),
            draft_id: "draft-1".to_owned(),
        };
        assert!(caption_conversion_context_matches(&expected, &expected));

        let mut stale = expected.clone();
        stale.generation += 1;
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.active_project_id = "another-active-project".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.run_id = "run-2".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.run_project_id = "another-run-project".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.script_id = "capcut.caption-conversion-preflight".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
        stale = expected.clone();
        stale.draft_id = "draft-2".to_owned();
        assert!(!caption_conversion_context_matches(&expected, &stale));
    }

    #[test]
    fn caption_conversion_failure_without_result_can_be_retried_for_current_run() {
        let context = CaptionConversionWorkerContext {
            generation: 4,
            active_project_id: "active-project".to_owned(),
            run_id: "run-a".to_owned(),
            run_project_id: "project-a".to_owned(),
            script_id: "capcut.caption-conversion-apply".to_owned(),
            draft_id: "draft-a".to_owned(),
        };
        let retry_context = caption_conversion_retry_context_for_failure(&context, &context);

        assert_eq!(retry_context, Some(context.clone()));
        assert_eq!(
            caption_conversion_retry_action_for_state(
                false,
                true,
                false,
                retry_context
                    .as_ref()
                    .is_some_and(|retry| caption_conversion_context_matches(retry, &context)),
            ),
            Some(CaptionConversionRetryAction::RereadRunResult)
        );
    }

    #[test]
    fn caption_conversion_retry_requires_the_failed_run_context_and_an_idle_loader() {
        let failed = CaptionConversionWorkerContext {
            generation: 4,
            active_project_id: "active-project".to_owned(),
            run_id: "run-a".to_owned(),
            run_project_id: "project-a".to_owned(),
            script_id: "capcut.caption-conversion-apply".to_owned(),
            draft_id: "draft-a".to_owned(),
        };
        let retry_context = caption_conversion_retry_context_for_failure(&failed, &failed);

        assert_eq!(
            caption_conversion_retry_action_for_state(
                true,
                true,
                false,
                retry_context
                    .as_ref()
                    .is_some_and(|retry| caption_conversion_context_matches(retry, &failed)),
            ),
            Some(CaptionConversionRetryAction::RetryRegistration)
        );
        assert_eq!(
            caption_conversion_retry_action_for_state(true, true, true, true),
            None
        );

        let mut current = failed.clone();
        current.generation = current.generation.wrapping_add(1);
        assert_eq!(
            caption_conversion_retry_context_for_failure(&failed, &current),
            None
        );
        assert_eq!(
            caption_conversion_retry_action_for_state(true, true, false, false),
            None
        );
    }

    fn caption_conversion_project_link() -> CaptionConversionProjectLink {
        CaptionConversionProjectLink {
            project_id: "project-a".to_owned(),
            draft_id: Some("draft-a".to_owned()),
            title: "Projet A".to_owned(),
            capcut_title: Some("Projet A".to_owned()),
        }
    }

    fn caption_conversion_run(script_id: &str, receipt: Value) -> Value {
        json!({
            "scriptId": script_id,
            "runId": "run-a",
            "projectId": "project-a",
            "status": "completed",
            "inputs": {"draftId": "draft-a"},
            "logs": [{"stream": "stdout", "message": receipt.to_string()}],
        })
    }

    #[test]
    fn caption_conversion_preflight_receipt_is_loaded_without_report_or_database_work() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-preflight",
            "projectId": "project-a",
            "result": {"draftId": "draft-a", "ready": true},
        });
        let run = caption_conversion_run("capcut.caption-conversion-preflight", receipt.clone());

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert_eq!(output.result, Some(receipt));
        assert_eq!(output.report_path, None);
        assert_eq!(output.backup_path, None);
        assert_eq!(output.result_error, None);
        assert!(output.lists.is_none());
    }

    #[test]
    fn caption_conversion_already_applied_receipt_remains_idempotent() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-conversion",
            "status": "already_applied",
            "projectId": "project-a",
            "target": {"draftId": "draft-a"},
        });
        let run = caption_conversion_run("capcut.caption-conversion-apply", receipt.clone());

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert_eq!(output.result, Some(receipt));
        assert_eq!(output.report_path, None);
        assert_eq!(output.backup_path, None);
        assert_eq!(output.result_error, None);
        assert!(output.notice.unwrap().contains("idempotent"));
        assert!(output.lists.is_none());
    }

    #[test]
    fn caption_conversion_rejects_a_receipt_for_another_draft() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-conversion",
            "status": "already_applied",
            "projectId": "project-a",
            "target": {"draftId": "draft-other"},
        });
        let run = caption_conversion_run("capcut.caption-conversion-apply", receipt);

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert!(
            output
                .result_error
                .as_deref()
                .is_some_and(|error| error.contains("draftId du reçu"))
        );
        assert_eq!(output.report_path, None);
        assert!(output.lists.is_none());
    }

    #[test]
    fn caption_conversion_rejects_a_receipt_for_another_project() {
        let receipt = json!({
            "format": "track-content-desktop-capcut-caption-conversion",
            "status": "already_applied",
            "projectId": "project-other",
            "target": {"draftId": "draft-a"},
        });
        let run = caption_conversion_run("capcut.caption-conversion-apply", receipt);

        let output = load_caption_conversion_output(
            &run,
            "project-a",
            Some(caption_conversion_project_link()),
        );

        assert!(
            output
                .result_error
                .as_deref()
                .is_some_and(|error| error.contains("projectId du reçu"))
        );
        assert!(output.report_path.is_none());
        assert!(output.lists.is_none());
    }
}
