use crate::catalog;
use crate::domain::{ExecutorKind, RecipeManifest, RunPlan};
use crate::{
    planner,
    storage::{ArtifactRecord, Database, OperationRecord, ProjectRegistryProjection},
    worker,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

const MAX_REQUEST_BYTES: u64 = 1024 * 1024;
const MAX_SUBMISSION_BYTES: u64 = 2 * 1024 * 1024;
const MAX_MEDIA_REQUEST_BYTES: u64 = 8 * 1024 * 1024;
const MAX_COMPARISON_REQUEST_BYTES: u64 = 8 * 1024 * 1024;
static COMPACT_OUTPUT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanRequest {
    schema_version: u32,
    recipe_id: String,
    project_title: String,
    #[serde(default)]
    project_id: Option<String>,
    brief: String,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentTaskSubmission {
    schema_version: u32,
    run_id: String,
    task_id: String,
    project_id: String,
    #[serde(default)]
    agent_id: Option<String>,
    result: serde_json::Value,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AgentScriptRequest {
    schema_version: u32,
    script_id: String,
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    inputs: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct DynamicTextRequest {
    schema_version: u32,
    project_id: String,
    title: String,
    text: String,
    template_id: String,
    duration_seconds: u32,
    #[serde(default)]
    accent_color: Option<String>,
    #[serde(default)]
    show_progress: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct QuizVideoRequest {
    schema_version: u32,
    project_id: String,
    country_id: String,
    template_id: String,
    title: String,
    hook: String,
    question: String,
    options: [String; 3],
    correct_index: usize,
    explanation: String,
    duration_seconds: u32,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MediaCatalogRequest {
    schema_version: u32,
    project_id: String,
    expected_revision: i64,
    media: Vec<crate::media::ContentMediaRecord>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComparisonRequest {
    schema_version: u32,
    project_id: String,
    expected_revision: i64,
    comparison: crate::comparison::Draft,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ComparisonInspectRequest {
    schema_version: u32,
    media_path: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapturePreflightRequest {
    schema_version: u32,
    project_id: String,
    media_id: String,
    mode: String,
    interval_seconds: f64,
    captures_per_sheet: u8,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapcutTransitionPlanRequest {
    schema_version: u32,
    project_id: String,
    action: String,
    #[serde(default)]
    transition_slug: String,
    #[serde(default)]
    transition_sequence: Vec<String>,
    #[serde(default)]
    backup: String,
    #[serde(default)]
    expected_fingerprint: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapcutCutPreviewRequest {
    schema_version: u32,
    project_id: String,
    cut: u64,
    #[serde(default)]
    track_index: Option<usize>,
}

/// Closed native command surface for local agents. No command accepts a shell string.
pub fn run(args: &[String]) -> Result<(), String> {
    let (compact, command_args) = match args.first().map(String::as_str) {
        Some("--compact") => (true, &args[1..]),
        _ => (false, args),
    };
    COMPACT_OUTPUT.store(compact, Ordering::Relaxed);
    dispatch(command_args)
}

fn dispatch(args: &[String]) -> Result<(), String> {
    match args {
        [command, action] if command == "agent" && action == "context" => print_agent_context(None),
        [command, action, project_id] if command == "agent" && action == "context" => {
            print_agent_context(Some(project_id))
        }
        [command, action] if command == "agent" && action == "capabilities" => {
            print_agent_capabilities(None)
        }
        [command, action, module_id] if command == "agent" && action == "capabilities" => {
            print_agent_capabilities(Some(module_id))
        }
        [command, action, title] if command == "projects" && action == "preview-create" => {
            print_json(&crate::project_coordinator::run(title, true)?)
        }
        [command, action, title, confirm] if command == "projects" && action == "create" && confirm == "--confirm" => {
            print_json(&crate::project_coordinator::run(title, false)?)
        }
        [command, action] if command == "projects" && action == "sync" => {
            print_json(&run_project_registry_sync()?)
        }
        [command, action, request_path] if command == "projects" && action == "sync-apply" => {
            let request: crate::project_registry_sync::ProjectionRequest = serde_json::from_slice(
                &fs::read(request_path).map_err(|error| format!("Reçu de projection illisible : {error}"))?,
            )
            .map_err(|error| format!("Reçu de projection invalide : {error}"))?;
            print_json(&crate::project_registry_sync::apply_request(request)?)
        }
        [command, action] if command == "projects" && action == "list" => {
            list_native_projects(0, 25)
        }
        [command, action, offset, limit] if command == "projects" && action == "list" => {
            let offset = offset
                .parse::<usize>()
                .map_err(|_| "projects list offset doit être un entier positif.".to_owned())?;
            let limit = limit
                .parse::<usize>()
                .map_err(|_| "projects list limit doit être un entier positif.".to_owned())?;
            list_native_projects(offset, limit)
        }
        [command, action, project_id] if command == "projects" && action == "show" => {
            show_native_project(project_id)
        }
        [command] if command == "recipes" => print_json(&catalog::load_recipes()?),
        [command] if command == "tools" => print_tool_catalog(),
        [command, tool_id] if command == "tool" => print_tool(tool_id),
        [command, action] if command == "sites" && action == "catalog" => {
            print_json(&crate::sites::catalog())
        }
        [command, action] if command == "sites" && action == "runtime" => {
            print_json(&crate::sites::runtime_status())
        }
        [command, action, provider] if command == "sites" && action == "open" => {
            print_json(&crate::sites::open_provider(provider)?)
        }
        [command, provider] if command == "sites" && provider != "catalog" => {
            print_json(&crate::sites::open_provider(provider)?)
        }
        [command, action, request_path] if command == "sites" && action == "preflight" => {
            print_json(&crate::sites::preflight_file(request_path)?)
        }
        [command, action, request_path] if command == "sites" && action == "submit" => {
            print_json(&crate::sites::submit_file(request_path)?)
        }
        [command, action, request_id] if command == "sites" && action == "task" => {
            print_json(&crate::sites::show_job(request_id)?)
        }
        [command, action, request_id]
            if command == "sites" && matches!(action.as_str(), "pause" | "resume" | "cancel") =>
        {
            print_json(&crate::sites::transition_job(request_id, action)?)
        }
        [command, action] if command == "motion" && action == "catalog" => {
            print_json(&crate::motion::catalog_json()?)
        }
        [command, action, project_id] if command == "motion" && action == "show" => {
            show_motion(project_id)
        }
        [command, action, request_path] if command == "motion" && action == "validate" => {
            validate_motion(request_path)
        }
        [command, action, request_path] if command == "motion" && action == "export" => {
            export_motion(request_path)
        }
        [command, group, action]
            if command == "motion" && group == "templates" && action == "catalog" =>
        {
            print_json(&crate::motion_templates::catalog()?)
        }
        [command, group, action, project_id]
            if command == "motion" && group == "templates" && action == "show" =>
        {
            show_motion_templates(project_id)
        }
        [command, group, action, request_path]
            if command == "motion" && group == "templates" && action == "validate" =>
        {
            validate_motion_templates(request_path)
        }
        [command, group, action, request_path]
            if command == "motion" && group == "templates" && action == "export" =>
        {
            export_motion_templates(request_path)
        }
        [command, group, action, request_path]
            if command == "motion" && group == "templates" && action == "recipe" =>
        {
            export_motion_template_recipe(request_path)
        }
        [command, action, request_path] if command == "dynamic-text" && action == "validate" => {
            validate_dynamic_text(request_path)
        }
        [command, action, request_path] if command == "dynamic-text" && action == "export" => {
            export_dynamic_text(request_path)
        }
        [command, action, request_path] if command == "comparison" && action == "validate" => {
            validate_comparison(request_path)
        }
        [command, action, request_path] if command == "comparison" && action == "export" => {
            export_comparison(request_path)
        }
        [command, action, request_path] if command == "comparison" && action == "inspect" => {
            inspect_comparison_media(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "validate" => {
            validate_speech_review(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "export" => {
            export_speech_review(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "separation-plan" => {
            speech_separation_plan(request_path)
        }
        [command, action, request_path] if command == "quiz-video" && action == "validate" => {
            validate_quiz_video(request_path)
        }
        [command, action, request_path] if command == "quiz-video" && action == "export" => {
            export_quiz_video(request_path)
        }
        [command, action, project_id] if command == "media" && action == "list" => {
            list_media_catalog(project_id)
        }
        [command, action, project_id, query] if command == "media" && action == "search" => {
            search_media_catalog(project_id, query)
        }
        [command, action, request_path] if command == "media" && action == "validate" => {
            validate_media_catalog(request_path)
        }
        [command, action, request_path] if command == "media" && action == "save" => {
            save_media_catalog(request_path)
        }
        [command, action, project_id] if command == "vectorize" && action == "sources" => {
            list_vectorize_sources(project_id)
        }
        [command, action, project_id] if command == "captures" && action == "sources" => {
            list_capture_sources(project_id)
        }
        [command, action, project_id, media_id]
            if command == "captures" && action == "resolve-source" =>
        {
            resolve_capture_source(project_id, media_id)
        }
        [command, action, request_path] if command == "captures" && action == "preflight" => {
            preflight_capcut_captures(request_path)
        }
        [command, action, project_id] if command == "capcut" && action == "audit" => {
            audit_capcut_control(project_id)
        }
        [command, action, request_path] if command == "capcut" && action == "transitions-plan" => {
            plan_capcut_transitions(request_path)
        }
        [command, action, request_path] if command == "capcut" && action == "cut-preview" => {
            preview_capcut_cut(request_path)
        }
        [command, project_id] if command == "operations" => list_native_operations(project_id),
        [command, action, project_id, operation_id]
            if command == "operations" && action == "show" =>
        {
            show_native_operation(project_id, operation_id)
        }
        [command, action, project_id, offset, limit]
            if command == "operations" && action == "page" =>
        {
            list_native_operation_page(project_id, offset, limit)
        }
        [command, project_id] if command == "artifacts" => list_native_artifacts(project_id),
        [command, action, project_id, offset, limit]
            if command == "artifacts" && action == "page" =>
        {
            list_native_artifact_page(project_id, offset, limit)
        }
        [command, action, project_id, artifact_id]
            if command == "artifacts" && action == "text" =>
        {
            access_native_artifact(project_id, artifact_id, None, Some((0, 8 * 1024)))
        }
        [command, action, project_id, artifact_id, offset, limit]
            if command == "artifacts" && action == "text" =>
        {
            let offset = offset.parse::<usize>().map_err(|_| {
                "artifacts text offset_bytes doit être un entier positif.".to_owned()
            })?;
            let limit = limit.parse::<usize>().map_err(|_| {
                "artifacts text limit_bytes doit être un entier positif.".to_owned()
            })?;
            if !(4..=8 * 1024).contains(&limit) {
                return Err(
                    "artifacts text limit_bytes doit être compris entre 4 et 8192.".to_owned(),
                );
            }
            access_native_artifact(project_id, artifact_id, None, Some((offset, limit)))
        }
        [command, action, project_id, artifact_id, destination]
            if command == "artifacts" && action == "export" =>
        {
            access_native_artifact(project_id, artifact_id, Some(destination), None)
        }
        [command, action] if command == "dossiers" && action == "list" => list_native_dossiers(),
        [command, action, folder_id] if command == "dossiers" && action == "show" => {
            show_native_dossier(folder_id)
        }
        [command, action, source_path]
            if command == "dossiers" && action == "import-preview" =>
        {
            preview_native_dossier_import(source_path)
        }
        [command, action, source_path, fingerprint, confirmation]
            if command == "dossiers"
                && action == "import-apply"
                && confirmation == "--confirm" =>
        {
            apply_native_dossier_import(source_path, fingerprint)
        }
        [command, action, ..]
            if command == "dossiers" && action == "import-apply" =>
        {
            Err("Import documentaire désactivé : Desktop lit directement le registre canonique project/ et refuse d’en créer une copie.".to_owned())
        }
        [command, action, project_id] if command == "dossiers" && action == "preview-create" => {
            preview_native_dossier_create(project_id)
        }
        [command, action, ..]
            if command == "dossiers" && action == "project-preview" =>
        {
            Err("Utilise projects preview-create <title> pour prévisualiser la création par le coordinateur canonique partagé.".to_owned())
        }
        [command, action, ..]
            if command == "dossiers" && action == "project-create" =>
        {
            Err("Utilise projects preview-create <title>, puis projects create <title> --confirm pour créer le projet par le coordinateur canonique partagé.".to_owned())
        }
        [command, action] if command == "scripts" && action == "list" => list_agent_scripts(),
        [command, action, project_id] if command == "scripts" && action == "history" => {
            list_agent_script_runs(project_id)
        }
        [command, action, request_path] if command == "scripts" && action == "plan" => {
            plan_agent_script(request_path)
        }
        [command, action, request_path] if command == "scripts" && action == "run" => {
            run_agent_script(request_path)
        }
        [command, action, project_id, run_id] if command == "scripts" && action == "show" => {
            show_agent_script_run(project_id, run_id)
        }
        [command, action, project_id, run_id] if command == "scripts" && action == "cancel" => {
            cancel_agent_script_run(project_id, run_id)
        }
        [command, source_path, fingerprint, confirmation]
            if command == "import-d1-apply" && confirmation == "--confirm" =>
        {
            apply_d1_import(source_path, fingerprint)
        }
        [command, ..] if command == "import-d1-apply" => Err(
            "Import D1 refusé : utilise import-d1-preview <readonly-sqlite-file>, puis import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm après avoir vérifié l’aperçu.".to_owned(),
        ),
        [command, source_path] if command == "import-d1-preview" => preview_d1_import(source_path),
        [command] if command == "stickman" => print_stickman_catalog(),
        [command, action] if command == "hyperframes" && action == "resources" => {
            print_json(&crate::hyperframes_resources::catalog())
        }
        [command, action, resource, destination]
            if command == "hyperframes" && action == "export-reference" =>
        {
            print_json(&crate::hyperframes_resources::export(
                resource,
                std::path::Path::new(destination),
            )?)
        }
        [command, subcommand, kind]
            if command == "stickman" && subcommand == "export" && kind == "bundle" =>
        {
            export_stickman("bundle", None)
        }
        [command, subcommand, kind]
            if command == "stickman" && subcommand == "export" && kind == "manifest" =>
        {
            export_stickman("manifest", None)
        }
        [command, subcommand, kind]
            if command == "stickman" && subcommand == "export" && kind == "mp4" =>
        {
            export_stickman("mp4", None)
        }
        [command, subcommand, kind, pose_id]
            if command == "stickman" && subcommand == "export" && kind == "pose" =>
        {
            export_stickman("pose", Some(pose_id))
        }
        [command, source_path] if command == "d1-preview" => preview_d1_import(source_path),
        [command, source_path] if command == "browser-export-preview" => {
            preview_browser_import(source_path)
        }
        [command, request_path] if command == "validate" => validate_request(request_path),
        [command, request_path] if command == "create" => create_plan(request_path),
        [command, run_id] if command == "show" => show_run(run_id),
        [command, run_id, format] if command == "show" && format == "--summary" => {
            show_run_summary(run_id)
        }
        [command, run_id] if command == "run-checks" => run_local_checks(run_id),
        [command, run_id, claim_flag, agent_id]
            if command == "next-task" && claim_flag == "--claim" =>
        {
            next_task(run_id, Some(agent_id))
        }
        [command, run_id] if command == "next-task" => next_task(run_id, None),
        [command, action, run_id, task_id, agent_id]
            if command == "task-claim" && action == "release" =>
        {
            release_agent_task_claim(run_id, task_id, agent_id)
        }
        [command, run_id, task_id, result_path] if command == "submit-task" => {
            submit_task(run_id, task_id, result_path)
        }
        [command, run_id] if command == "--native-worker-checks" => run_worker_checks(run_id),
        [command] if command == "help" || command == "--help" || command == "-h" => {
            print_help();
            Ok(())
        }
        _ => Err("Commande native inconnue ou paramètres invalides.".to_owned()),
    }
}

fn read_dynamic_text_request(
    request_path: &str,
) -> Result<(String, crate::dynamic_text::Draft), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Texte dynamique : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande Texte dynamique dépasse 1 Mio.".to_owned());
    }
    let request: DynamicTextRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Texte dynamique JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let _project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    if request.title.trim().is_empty() || request.title.chars().count() > 160 {
        return Err("title est obligatoire et limité à 160 caractères.".to_owned());
    }
    if request.text.chars().count() > 5000 {
        return Err("text est limité à 5 000 caractères.".to_owned());
    }
    if !(crate::dynamic_text::MIN_DURATION_SECONDS..=crate::dynamic_text::MAX_DURATION_SECONDS)
        .contains(&request.duration_seconds)
    {
        return Err("duration_seconds doit être compris entre 3 et 180.".to_owned());
    }
    let mut draft = crate::dynamic_text::Draft::default();
    if !crate::dynamic_text::TEMPLATES
        .iter()
        .any(|template| template.id == request.template_id)
    {
        return Err(format!(
            "Template Texte dynamique inconnu : {}.",
            request.template_id
        ));
    }
    draft.set_template(&request.template_id);
    draft.title = request.title;
    draft.text = request.text;
    draft.duration_seconds = request.duration_seconds;
    draft.show_progress = request.show_progress.unwrap_or(true);
    if let Some(color) = request.accent_color {
        if color.len() != 7
            || !color.starts_with('#')
            || !color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Err("accent_color doit respecter le format #RRGGBB.".to_owned());
        }
        draft.accent_color = color;
    }
    draft.refresh_cues();
    Ok((request.project_id, draft))
}

fn read_comparison_request(request_path: &str) -> Result<(ComparisonRequest, String), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Comparaison : {error}"))?;
    if bytes.len() as u64 > MAX_COMPARISON_REQUEST_BYTES {
        return Err("La demande Comparaison dépasse 8 Mio.".to_owned());
    }
    let request: ComparisonRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Comparaison JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty()
        || request.project_id == "desktop-global"
        || request.project_id.len() > 150
    {
        return Err(
            "project_id doit désigner un projet natif existant, limité à 150 caractères."
                .to_owned(),
        );
    }
    if request.expected_revision < 1 {
        return Err("expected_revision doit être supérieur ou égal à 1.".to_owned());
    }
    let database = Database::open()?;
    let project = database
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    let (revision, _) = database.load_project_revision(&request.project_id)?;
    if revision != request.expected_revision {
        return Err(format!(
            "La révision active est {revision}, pas {}; recharge la comparaison avant validation.",
            request.expected_revision
        ));
    }
    Ok((request, project.title))
}

fn validate_comparison(request_path: &str) -> Result<(), String> {
    let (request, project_title) = read_comparison_request(request_path)?;
    let preflight = request.comparison.preflight();
    print_json(&json!({
        "schema_version": 1, "tool_id": "comparison", "project_id": request.project_id,
        "project_title": project_title, "expected_revision": request.expected_revision,
        "ready": preflight.ready, "blockers": preflight.blockers, "warnings": preflight.warnings,
        "segment_count": request.comparison.timeline.len(), "duration_seconds": request.comparison.target_duration_seconds,
        "manifest": request.comparison.manifest(&request.project_id, &project_title)
    }))
}

fn export_comparison(request_path: &str) -> Result<(), String> {
    let (request, _) = read_comparison_request(request_path)?;
    let saved = crate::comparison::save_outputs(
        &request.project_id,
        request.expected_revision,
        &request.comparison,
    )?;
    print_json(&json!({
        "schema_version": 1, "tool_id": "comparison", "project_id": request.project_id,
        "operation": saved.operation, "artifacts": saved.artifacts, "result_dir": saved.result_dir
    }))
}

fn inspect_comparison_media(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path).map_err(|error| {
        format!("Impossible de lire la demande d’inspection Comparaison : {error}")
    })?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande d’inspection Comparaison dépasse 1 Mio.".to_owned());
    }
    let request: ComparisonInspectRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande d’inspection Comparaison JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.media_path.trim().is_empty() || request.media_path.len() > 32_768 {
        return Err(
            "media_path doit désigner un fichier local et rester sous 32 768 caractères."
                .to_owned(),
        );
    }
    let path = Path::new(&request.media_path);
    let inspection = worker::inspect_media_file(path)?;
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let (sha256, file_size_bytes) =
        crate::comparison::sha256_file(path, &cancelled, |read, total| {
            if total > 0 {
                eprintln!("SHA-256 {}/{} octets", read, total);
            }
        })?;
    print_json(
        &json!({"schema_version":1,"tool_id":"comparison","media_path":request.media_path,
        "inspection":inspection,"sha256":sha256,"file_size_bytes":file_size_bytes}),
    )
}

fn validate_speech_review(request_path: &str) -> Result<(), String> {
    let request = crate::speech::read_request(request_path)?;
    let preflight = request.preflight();
    if preflight.ready {
        let database = Database::open()?;
        crate::speech::validate_link(&request, &database)?;
        crate::speech::verify_source(&request)?;
    }
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "speech",
        "project_id": request.project_id,
        "draft_id": request.draft_id,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "remove_count": preflight.remove_count,
        "keep_count": preflight.keep_count,
        "removed_duration_seconds": preflight.removed_duration_seconds,
        "report": request.report()
    }))
}

fn export_speech_review(request_path: &str) -> Result<(), String> {
    let request = crate::speech::read_request(request_path)?;
    let saved = crate::speech::save_outputs(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "speech",
        "project_id": request.project_id,
        "operation": saved.operation,
        "artifacts": saved.artifacts,
        "result_dir": saved.result_dir,
        "capcut_write_performed": false
    }))
}

fn speech_separation_plan(request_path: &str) -> Result<(), String> {
    let request = crate::speech::read_request(request_path)?;
    let database = Database::open()?;
    crate::speech::validate_link(&request, &database)?;
    crate::speech::verify_source(&request)?;
    let ranges = request.separation_ranges()?;
    print_json(&json!({
        "format": "track-content-speech-separation-plan-v1",
        "schema_version": 1,
        "tool_id": "speech",
        "project_id": request.project_id,
        "draft_id": request.draft_id,
        "expected_revision": request.expected_revision,
        "source_media_id": request.source_media_id,
        "source_sha256": request.source_sha256,
        "ranges": ranges,
        "capcut_write_performed": false
    }))
}

fn validate_dynamic_text(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_dynamic_text_request(request_path)?;
    let preflight = draft.preflight();
    let project_title = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .map(|project| project.title)
        .unwrap_or_default();
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "dynamic-text",
        "project_id": project_id,
        "project_title": project_title,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "word_count": preflight.word_count,
        "estimated_lines": preflight.estimated_lines,
        "duration_seconds": draft.duration_seconds,
        "manifest": draft.manifest(),
    }))
}

fn export_dynamic_text(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_dynamic_text_request(request_path)?;
    let saved = crate::dynamic_text::save_outputs(&project_id, None, &draft)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "dynamic-text",
        "project_id": project_id,
        "operation": saved.operation,
        "artifacts": saved.artifacts,
        "result_dir": saved.result_dir,
    }))
}

fn read_quiz_video_request(
    request_path: &str,
) -> Result<(String, crate::quiz_video::Draft), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Quiz vidéo : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande Quiz vidéo dépasse 1 Mio.".to_owned());
    }
    let request: QuizVideoRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Quiz vidéo JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le project_id natif {} n’existe pas.", request.project_id))?;
    if project.project_id.is_empty() {
        return Err("Le project_id natif est vide.".to_owned());
    }
    if !crate::quiz_video::COUNTRIES
        .iter()
        .any(|country| country.id == request.country_id)
    {
        return Err(format!(
            "Pays cible Quiz vidéo inconnu : {}.",
            request.country_id
        ));
    }
    if !crate::quiz_video::TEMPLATES
        .iter()
        .any(|template| template.id == request.template_id)
    {
        return Err(format!(
            "Template Quiz vidéo inconnu : {}.",
            request.template_id
        ));
    }
    for (field, value, maximum) in [
        ("title", request.title.as_str(), 160usize),
        ("hook", request.hook.as_str(), 120usize),
        ("question", request.question.as_str(), 220usize),
        ("explanation", request.explanation.as_str(), 320usize),
    ] {
        if value.chars().count() > maximum {
            return Err(format!("{field} dépasse {maximum} caractères."));
        }
    }
    if request
        .options
        .iter()
        .any(|option| option.chars().count() > 80)
    {
        return Err("Chaque option est limitée à 80 caractères.".to_owned());
    }
    let draft = crate::quiz_video::Draft {
        version: crate::quiz_video::VERSION,
        template_id: request.template_id,
        country_id: request.country_id,
        title: request.title,
        hook: request.hook,
        question: request.question,
        options: request
            .options
            .into_iter()
            .map(|value| value.trim().to_owned())
            .collect(),
        correct_index: request.correct_index,
        explanation: request.explanation.trim().to_owned(),
        duration_seconds: request.duration_seconds,
        updated_at: String::new(),
    };
    Ok((request.project_id, draft))
}

fn validate_quiz_video(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_quiz_video_request(request_path)?;
    let project_title = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .map(|project| project.title)
        .unwrap_or_default();
    let preflight = draft.preflight();
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "quiz-video",
        "project_id": project_id,
        "project_title": project_title,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "keyframe_count": crate::quiz_video::KEYFRAMES.len(),
        "duration_seconds": draft.duration_seconds,
        "manifest": draft.manifest(),
    }))
}

fn export_quiz_video(request_path: &str) -> Result<(), String> {
    let (project_id, draft) = read_quiz_video_request(request_path)?;
    let saved = crate::quiz_video::save_outputs(&project_id, &draft)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "quiz-video",
        "project_id": project_id,
        "operation": saved.operation,
        "artifacts": saved.artifacts,
        "result_dir": saved.result_dir,
    }))
}

fn validate_motion(request_path: &str) -> Result<(), String> {
    let request = crate::motion::read_export_request(request_path)?;
    let project = crate::motion::validate_export_request(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "project_id": request.project_id,
        "project_title": project.title,
        "expected_revision": request.expected_revision,
        "ready": true,
        "sequence_count": crate::motion::catalog().sequences.len(),
        "selected_sequence": request.snapshot.selected_sequence().map(|sequence| sequence.key.as_str()),
        "montage": request.snapshot.montage,
        "format": request.snapshot.format,
        "settings": request.snapshot
    }))
}

fn show_motion(project_id: &str) -> Result<(), String> {
    let (project, snapshot) = crate::motion::load_snapshot(project_id)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "project_id": project.project_id,
        "project_title": project.title,
        "expected_revision": project.current_revision,
        "draft_id": project.draft_id,
        "snapshot": snapshot
    }))
}

fn export_motion(request_path: &str) -> Result<(), String> {
    let request = crate::motion::read_export_request(request_path)?;
    let saved = crate::motion::save_outputs(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "project_id": request.project_id,
        "operation": saved.operation,
        "artifacts": [saved.artifact],
        "result_dir": saved.result_dir,
    }))
}

fn show_motion_templates(project_id: &str) -> Result<(), String> {
    let (project, draft) = crate::motion_templates::load_draft(project_id)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "workspace": "remotion-templates",
        "project_id": project.project_id,
        "project_title": project.title,
        "expected_revision": project.current_revision,
        "draft_id": project.draft_id,
        "draft": draft,
        "preflight": draft.preflight()?,
    }))
}

fn validate_motion_templates(request_path: &str) -> Result<(), String> {
    let request = crate::motion_templates::read_export_request(request_path)?;
    let (project, preflight) = crate::motion_templates::validate_export_request(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "workspace": "remotion-templates",
        "project_id": request.project_id,
        "project_title": project.title,
        "expected_revision": request.expected_revision,
        "ready": preflight.ready,
        "blockers": preflight.blockers,
        "warnings": preflight.warnings,
        "manifest": request.draft.manifest()?,
    }))
}

fn export_motion_templates(request_path: &str) -> Result<(), String> {
    let request = crate::motion_templates::read_export_request(request_path)?;
    let saved = crate::motion_templates::save_outputs(&request)?;
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "motion",
        "workspace": "remotion-templates",
        "project_id": request.project_id,
        "operation": saved.operation,
        "artifacts": [saved.artifact],
        "result_dir": saved.result_dir,
    }))
}

fn export_motion_template_recipe(request_path: &str) -> Result<(), String> {
    let request = crate::motion_templates::read_export_request(request_path)?;
    let saved = crate::motion_templates::save_automation_recipe(&request)?;
    print_json(&json!({
        "tool_id": "motion",
        "workspace": "remotion-templates",
        "action": "export-automation-recipe",
        "operation_id": saved.operation.operation_id,
        "artifact_id": saved.artifact.artifact_id,
        "storage_ref": saved.artifact.storage_ref,
        "sha256": saved.artifact.sha256,
    }))
}

fn read_agent_script_request(request_path: &str) -> Result<AgentScriptRequest, String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande agent : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande agent dépasse 1 Mio.".to_owned());
    }
    let request: AgentScriptRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande de script JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.script_id.trim().is_empty() {
        return Err("script_id est obligatoire.".to_owned());
    }
    Ok(request)
}

fn validate_caption_conversion_target(
    script_id: &str,
    project_id: Option<&str>,
    inputs: &BTreeMap<String, String>,
) -> Result<(), String> {
    if !matches!(
        script_id,
        "capcut.caption-conversion-preflight" | "capcut.caption-conversion-apply"
    ) {
        return Ok(());
    }
    let project_id = project_id
        .filter(|value| !value.trim().is_empty() && *value != "desktop-global")
        .ok_or_else(|| {
            "Cette opération CapCut exige le projectId natif actif et sa liaison persistante."
                .to_owned()
        })?;
    let requested_draft = inputs
        .get("draftId")
        .map(String::as_str)
        .unwrap_or_default();
    if requested_draft.trim().is_empty() {
        return Err("Le draftId CapCut lié est obligatoire.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project.draft_id.as_deref().ok_or_else(|| {
        format!(
            "Le projet {} n’a aucune liaison CapCut persistante.",
            project.title
        )
    })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        requested_draft,
    )
}

fn validate_exact_caption_link(
    studio_title: &str,
    capcut_title: Option<&str>,
    linked_draft: &str,
    requested_draft: &str,
) -> Result<(), String> {
    if capcut_title != Some(studio_title) {
        return Err("La liaison CapCut est bloquée : le titre Studio et le titre CapCut doivent être identiques.".to_owned());
    }
    if requested_draft != linked_draft {
        return Err(
            "Le draftId demandé ne correspond pas au brouillon lié au projectId natif.".to_owned(),
        );
    }
    Ok(())
}

fn list_vectorize_sources(project_id: &str) -> Result<(), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err(
            "vectorize sources exige le projectId natif lié au brouillon CapCut.".to_owned(),
        );
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = agent_script_bridge()?;
    let result = bridge.request(
        "cli.vectorize.sources",
        "vectorize.sources",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
        }),
    )?;
    if result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("name").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err("Le résultat d’inspection ne correspond plus à la liaison CapCut exacte du projet natif.".to_owned());
    }
    print_json(&result)
}

fn audit_capcut_control(project_id: &str) -> Result<(), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("capcut audit exige le projectId natif lié au brouillon CapCut.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = agent_script_bridge()?;
    let result = bridge.request(
        "cli.capcut.audit",
        "capcut.audit",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
        }),
    )?;
    if result.get("format").and_then(Value::as_str) != Some("track-content-capcut-control-audit-v1")
        || result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
        || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err(
            "Le rapport CapCut ne correspond plus à la liaison exacte du projet natif.".to_owned(),
        );
    }
    print_json(&result)
}

fn plan_capcut_transitions(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande de plan CapCut : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande de plan CapCut dépasse 1 Mio.".to_owned());
    }
    let request: CapcutTransitionPlanRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande de plan CapCut JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if !matches!(request.action.as_str(), "apply" | "remove-all" | "restore") {
        return Err("action doit être apply, remove-all ou restore.".to_owned());
    }
    if request.transition_sequence.len() > 24
        || request
            .transition_sequence
            .iter()
            .any(|slug| slug.trim().is_empty())
    {
        return Err("transition_sequence doit contenir au plus 24 slugs non vides.".to_owned());
    }
    if !request.transition_slug.is_empty() && !request.transition_sequence.is_empty() {
        return Err("Fournis transition_slug ou transition_sequence, pas les deux.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le projectId natif {} n’existe pas.", request.project_id))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = agent_script_bridge()?;
    let result = bridge.request(
        "cli.capcut.transitions-plan",
        "capcut.transitions.plan",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
            "action": request.action,
            "transition_slug": request.transition_slug,
            "transition_sequence": request.transition_sequence,
            "backup": request.backup,
            "expected_fingerprint": request.expected_fingerprint,
        }),
    )?;
    if result.get("format").and_then(Value::as_str)
        != Some("track-content-capcut-transition-plan-v1")
        || result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
        || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err(
            "Le plan CapCut ne correspond plus à la liaison exacte du projet Desktop.".to_owned(),
        );
    }
    print_json(&result)
}

fn preview_capcut_cut(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande d’aperçu CapCut : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande d’aperçu CapCut dépasse 1 Mio.".to_owned());
    }
    let request: CapcutCutPreviewRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande d’aperçu CapCut JSON invalide : {error}"))?;
    if request.schema_version != 1 || request.cut == 0 {
        return Err("schema_version doit valoir 1 et cut doit être positif.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id == "desktop-global" {
        return Err("capcut cut-preview exige un projectId natif lié à un brouillon.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == request.project_id)
        .ok_or_else(|| format!("Le projectId natif {} n’existe pas.", request.project_id))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let operation_id = format!("capcut-preview-cli-{}", uuid::Uuid::new_v4());
    let started_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let bridge = agent_script_bridge()?;
    let execution = (|| -> Result<(Value, Vec<ArtifactRecord>), String> {
        let mut result = bridge.request("cli.capcut.cut-preview", "capcut.cut.preview", json!({
            "project_id": project.project_id, "draft_id": linked_draft, "project_title": project.title,
            "cut": request.cut, "track_index": request.track_index,
        }))?;
        if result.get("format").and_then(Value::as_str)
            != Some("track-content-capcut-cut-preview-v1")
            || result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
            || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
            || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
            || result.get("cut").and_then(Value::as_u64) != Some(request.cut)
        {
            return Err("Le reçu d’aperçu ne correspond plus au projet, au brouillon et au raccord demandés.".to_owned());
        }
        let local_app_data = crate::desktop_data::local_root_os()
            .map(std::path::PathBuf::from)
            .ok_or_else(|| {
                "LOCALAPPDATA est absent; les aperçus CapCut ne peuvent pas être enregistrés."
                    .to_owned()
            })?;
        let data_root = local_app_data
            .join("TrackContent/Desktop")
            .canonicalize()
            .map_err(|error| format!("Le stockage Desktop est introuvable : {error}"))?;
        let preview_root = data_root
            .join("artifacts/capcut/previews")
            .canonicalize()
            .map_err(|error| format!("Le stockage des aperçus CapCut est introuvable : {error}"))?;
        let mut artifacts = Vec::new();
        for side in ["before", "after"] {
            let item = result
                .get(side)
                .ok_or_else(|| format!("Le JPEG {side} manque dans le reçu."))?;
            let storage_ref = item
                .get("storageRef")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let path = std::path::PathBuf::from(storage_ref)
                .canonicalize()
                .map_err(|error| format!("Le JPEG {side} est introuvable : {error}"))?;
            if !path.starts_with(&preview_root) || !path.is_file() {
                return Err(format!(
                    "Le JPEG {side} ne se trouve pas dans les aperçus CapCut Desktop."
                ));
            }
            let metadata = fs::metadata(&path)
                .map_err(|error| format!("Métadonnées du JPEG {side} indisponibles : {error}"))?;
            let expected_size = item
                .get("sizeBytes")
                .and_then(Value::as_u64)
                .unwrap_or_default();
            if expected_size == 0
                || expected_size > 10 * 1024 * 1024
                || metadata.len() != expected_size
            {
                return Err(format!(
                    "La taille du JPEG {side} ne correspond pas au reçu ou dépasse 10 Mio."
                ));
            }
            let image_bytes = fs::read(&path)
                .map_err(|error| format!("Impossible de lire le JPEG {side} : {error}"))?;
            let sha256 = format!("{:x}", Sha256::digest(&image_bytes));
            if sha256
                != item
                    .get("sha256")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
            {
                return Err(format!(
                    "L’empreinte SHA-256 du JPEG {side} ne correspond pas au reçu."
                ));
            }
            let decoded = image::load_from_memory(&image_bytes)
                .map_err(|error| format!("Le JPEG {side} est illisible : {error}"))?;
            if decoded.width() == 0
                || decoded.height() == 0
                || u64::from(decoded.width()).saturating_mul(u64::from(decoded.height()))
                    > 24_000_000
            {
                return Err(format!(
                    "Les dimensions du JPEG {side} dépassent la limite autorisée."
                ));
            }
            let mut artifact = ArtifactRecord {
                artifact_id: format!("{operation_id}-{side}"),
                project_id: project.project_id.clone(),
                tool_id: "capcut".to_owned(),
                kind: "preview".to_owned(),
                name: format!("raccord-{:04}-{side}.jpg", request.cut),
                mime_type: "image/jpeg".to_owned(),
                storage_ref: path.display().to_string(),
                sha256,
                prompt: None,
                metadata: json!({"action": "preview-cut", "cut": request.cut, "side": side, "draftId": linked_draft,
                    "trackIndex": item.get("trackIndex"), "timeSeconds": item.get("timeSeconds"), "sizeBytes": expected_size}),
                created_at_ms: started_at_ms,
                updated_at_ms: started_at_ms,
            };
            artifact.created_at_ms = started_at_ms;
            artifacts.push(artifact);
        }
        if let Some(object) = result.as_object_mut() {
            object.insert("operationId".to_owned(), json!(operation_id));
        }
        Ok((result, artifacts))
    })();
    let completed_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or(started_at_ms);
    match execution {
        Ok((result, mut artifacts)) => {
            for artifact in &mut artifacts {
                artifact.created_at_ms = completed_at_ms;
                artifact.updated_at_ms = completed_at_ms;
            }
            let operation = OperationRecord {
                operation_id,
                project_id: project.project_id.clone(),
                draft_id: Some(linked_draft.to_owned()),
                tool_id: "capcut".to_owned(),
                status: "completed".to_owned(),
                settings: json!({"action": "preview-cut", "cut": request.cut, "readOnly": true}),
                inputs: json!({"projectTitle": project.title, "draftId": linked_draft, "cut": request.cut, "trackIndex": request.track_index}),
                outputs: result.clone(),
                error: None,
                created_at_ms: started_at_ms,
                started_at_ms: Some(started_at_ms),
                completed_at_ms: Some(completed_at_ms),
                duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
            };
            let mut database = Database::open()?;
            database.save_operation_and_artifacts(&operation, &artifacts)?;
            print_json(&result)
        }
        Err(error) => {
            let operation = OperationRecord {
                operation_id,
                project_id: project.project_id.clone(),
                draft_id: Some(linked_draft.to_owned()),
                tool_id: "capcut".to_owned(),
                status: "failed".to_owned(),
                settings: json!({"action": "preview-cut", "cut": request.cut, "readOnly": true}),
                inputs: json!({"projectTitle": project.title, "draftId": linked_draft, "cut": request.cut, "trackIndex": request.track_index}),
                outputs: Value::Null,
                error: Some(error.clone()),
                created_at_ms: started_at_ms,
                started_at_ms: Some(started_at_ms),
                completed_at_ms: Some(completed_at_ms),
                duration_ms: Some(completed_at_ms.saturating_sub(started_at_ms).max(0)),
            };
            let save_result = Database::open()
                .and_then(|mut database| database.save_operation_record(&operation));
            match save_result {
                Ok(()) => Err(error),
                Err(save_error) => Err(format!(
                    "{error} L’échec n’a pas pu être inscrit dans Opérations et résultats : {save_error}"
                )),
            }
        }
    }
}

fn capture_sources(
    project_id: &str,
) -> Result<(crate::storage::NativeProjectSummary, Value), String> {
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("captures exige le projectId natif lié au brouillon CapCut.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le projectId natif {project_id} n’existe pas."))?;
    let linked_draft = project
        .draft_id
        .as_deref()
        .filter(|draft_id| !draft_id.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "Le projet {} n’a aucune liaison CapCut persistante.",
                project.title
            )
        })?;
    validate_exact_caption_link(
        &project.title,
        project.capcut_title.as_deref(),
        linked_draft,
        linked_draft,
    )?;
    let bridge = agent_script_bridge()?;
    let result = bridge.request(
        "cli.captures.sources",
        "captures.sources",
        json!({
            "project_id": project.project_id,
            "draft_id": linked_draft,
            "project_title": project.title,
        }),
    )?;
    if result.get("projectId").and_then(Value::as_str) != Some(project.project_id.as_str())
        || result.get("draftId").and_then(Value::as_str) != Some(linked_draft)
        || result.get("name").and_then(Value::as_str) != Some(project.title.as_str())
        || result.get("projectTitle").and_then(Value::as_str) != Some(project.title.as_str())
    {
        return Err(
            "Le résultat Captures ne correspond plus à la liaison CapCut exacte du projet natif."
                .to_owned(),
        );
    }
    Ok((project, result))
}

fn list_capture_sources(project_id: &str) -> Result<(), String> {
    let (_, result) = capture_sources(project_id)?;
    print_json(&result)
}

fn resolve_capture_source(project_id: &str, media_id: &str) -> Result<(), String> {
    let (_, result) = capture_sources(project_id)?;
    let media = result
        .get("media")
        .and_then(Value::as_array)
        .and_then(|entries| {
            let matches: Vec<&Value> = entries
                .iter()
                .filter(|item| item.get("mediaId").and_then(Value::as_str) == Some(media_id))
                .collect();
            (matches.len() == 1).then(|| matches[0])
        })
        .ok_or_else(|| {
            "Le mediaId doit désigner une source CapCut unique du projet lié.".to_owned()
        })?;
    if media.get("available").and_then(Value::as_bool) != Some(true) {
        return Err(media
            .get("blocker")
            .and_then(Value::as_str)
            .unwrap_or("La source CapCut sélectionnée n’est pas exploitable.")
            .to_owned());
    }
    let source_path = media
        .get("sourcePath")
        .and_then(Value::as_str)
        .filter(|path| !path.trim().is_empty())
        .ok_or_else(|| {
            "Le service CapCut n’a pas résolu un chemin de source vérifié.".to_owned()
        })?;
    let source_encoding = media
        .get("sourceEncoding")
        .and_then(Value::as_str)
        .filter(|encoding| matches!(*encoding, "plain" | "capcut-xor-encrypted"))
        .ok_or_else(|| "L’encodage du média CapCut n’est pas vérifié.".to_owned())?;
    print_json(&json!({
        "schema_version": 1,
        "format": "track-content-capcut-capture-source",
        "projectId": result["projectId"],
        "projectTitle": result["projectTitle"],
        "draftId": result["draftId"],
        "mediaId": media_id,
        "name": media["name"],
        "fileName": media["fileName"],
        "sourcePath": source_path,
        "sourceEncoding": source_encoding,
        "sizeBytes": media["sizeBytes"],
    }))
}

fn preflight_capcut_captures(request_path: &str) -> Result<(), String> {
    let bytes = fs::read(request_path)
        .map_err(|error| format!("Impossible de lire la demande Captures : {error}"))?;
    if bytes.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande Captures dépasse 1 Mio.".to_owned());
    }
    let request: CapturePreflightRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande Captures JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty()
        || request.project_id == "desktop-global"
        || request.media_id.trim().is_empty()
    {
        return Err("project_id et media_id CapCut sont obligatoires.".to_owned());
    }
    if !matches!(request.mode.as_str(), "interval" | "scene") {
        return Err("mode doit être « interval » ou « scene ».".to_owned());
    }
    if !request.interval_seconds.is_finite() || !(0.1..=300.0).contains(&request.interval_seconds) {
        return Err("interval_seconds doit être compris entre 0,1 et 300.".to_owned());
    }
    if !matches!(request.captures_per_sheet, 4 | 6 | 9) {
        return Err("captures_per_sheet doit valoir 4, 6 ou 9.".to_owned());
    }

    let (_, sources) = capture_sources(&request.project_id)?;
    let matches: Vec<&Value> = sources
        .get("media")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|media| {
            media.get("mediaId").and_then(Value::as_str) == Some(request.media_id.as_str())
        })
        .collect();
    if matches.len() != 1 || matches[0].get("available").and_then(Value::as_bool) != Some(true) {
        return Err(matches.first().and_then(|media| media.get("blocker")).and_then(Value::as_str)
            .unwrap_or("Le media_id doit désigner une source vidéo CapCut unique et exploitable du projet lié.").to_owned());
    }

    let selected_media = matches[0];
    let inputs = json!({
        "projectId": request.project_id.as_str(),
        "mediaId": request.media_id.as_str(),
        "mode": request.mode,
        "intervalSeconds": request.interval_seconds.to_string(),
        "capturesPerSheet": request.captures_per_sheet.to_string(),
    });
    let bridge = agent_script_bridge()?;
    let plan = bridge.request(
        "cli.captures.plan",
        "plan",
        json!({
            "script_id": "video.contact-sheets",
            "inputs": inputs,
        }),
    )?;
    if plan
        .pointer("/resolved_inputs/projectId")
        .and_then(Value::as_str)
        != Some(request.project_id.as_str())
        || plan
            .pointer("/resolved_inputs/mediaId")
            .and_then(Value::as_str)
            != Some(request.media_id.as_str())
        || plan
            .pointer("/requires_human_approval")
            .and_then(Value::as_bool)
            != Some(true)
    {
        return Err("Le précontrôle du registre ne correspond pas au projet, au média ou à l’approbation Desktop requise.".to_owned());
    }
    print_json(&json!({
        "schema_version": 1,
        "tool_id": "captures",
        "project_id": request.project_id,
        "ready": true,
        "source": {
            "media_id": selected_media.get("mediaId"),
            "name": selected_media.get("name"),
            "file_name": selected_media.get("fileName"),
            "duration": selected_media.get("duration"),
            "width": selected_media.get("width"),
            "height": selected_media.get("height"),
            "source_encoding": selected_media.get("sourceEncoding"),
            "size_bytes": selected_media.get("sizeBytes"),
        },
        "resolved_inputs": plan.get("resolved_inputs"),
        "resolved_commands": plan.get("resolved_commands"),
        "resources": plan.pointer("/script/resources"),
        "requires_desktop_approval": true,
        "launch_surface": "Track Content Desktop GUI",
    }))
}

fn agent_script_bridge() -> Result<crate::script_bridge::ScriptBridge, String> {
    crate::script_bridge::ScriptBridge::start()
}

fn list_agent_scripts() -> Result<(), String> {
    let bridge = agent_script_bridge()?;
    let result = bridge.request("cli.scripts.list", "catalog", json!({}))?;
    print_json(&result)
}

fn list_agent_script_runs(project_id: &str) -> Result<(), String> {
    let bridge = agent_script_bridge()?;
    let result = bridge.request(
        "cli.scripts.history",
        "runs",
        json!({"project_id": project_id}),
    )?;
    print_json(&json!({"schema_version": 1, "runs": result}))
}

fn list_native_operations(project_id: &str) -> Result<(), String> {
    let operations = Database::open()?.list_operations(project_id)?;
    print_json(&json!({"schema_version": 1, "project_id": project_id, "operations": operations}))
}

fn show_native_operation(project_id: &str, operation_id: &str) -> Result<(), String> {
    let operation = Database::open()?
        .get_operation(project_id, operation_id)?
        .ok_or_else(|| format!("L’opération {operation_id} n’appartient pas au projet demandé."))?;
    print_json(&json!({
        "schema_version": 1,
        "project_id": project_id,
        "operation": operation,
    }))
}

fn list_native_operation_page(project_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = parse_page_args(offset, limit)?;
    let database = Database::open()?;
    let (total, _) = database.project_result_counts(project_id)?;
    let operations = database.operation_summaries_page(project_id, offset, limit)?;
    let next_offset = offset
        .checked_add(operations.len())
        .filter(|next_offset| i64::try_from(*next_offset).is_ok_and(|next| next < total));
    print_json(&json!({
        "schema_version": 1,
        "project_id": project_id,
        "offset": offset,
        "limit": limit,
        "total": total,
        "next_offset": next_offset,
        "operations": operations,
    }))
}

fn list_native_artifacts(project_id: &str) -> Result<(), String> {
    let artifacts = Database::open()?.list_artifacts(project_id)?;
    print_json(&json!({"schema_version": 1, "project_id": project_id, "artifacts": artifacts}))
}

fn list_native_artifact_page(project_id: &str, offset: &str, limit: &str) -> Result<(), String> {
    let (offset, limit) = parse_page_args(offset, limit)?;
    let database = Database::open()?;
    let (_, total) = database.project_result_counts(project_id)?;
    let artifacts = database.artifact_summaries_page(project_id, offset, limit)?;
    let next_offset = offset
        .checked_add(artifacts.len())
        .filter(|next_offset| i64::try_from(*next_offset).is_ok_and(|next| next < total));
    print_json(&json!({
        "schema_version": 1,
        "project_id": project_id,
        "offset": offset,
        "limit": limit,
        "total": total,
        "next_offset": next_offset,
        "artifacts": artifacts,
    }))
}

fn parse_page_args(offset: &str, limit: &str) -> Result<(usize, usize), String> {
    let offset = offset
        .parse::<usize>()
        .map_err(|_| "Offset doit être un entier positif.".to_owned())?;
    let limit = limit
        .parse::<usize>()
        .map_err(|_| "Limit doit être un entier positif.".to_owned())?;
    if !(1..=100).contains(&limit) {
        return Err("Limit doit être compris entre 1 et 100.".to_owned());
    }
    Ok((offset, limit))
}

fn access_native_artifact(
    project_id: &str,
    artifact_id: &str,
    destination: Option<&String>,
    text_page: Option<(usize, usize)>,
) -> Result<(), String> {
    let artifact = Database::open()?
        .get_artifact(project_id, artifact_id)?
        .ok_or("Cet artefact n’appartient pas au projet demandé.")?;
    let source = crate::artifact_access::local_path(&artifact.storage_ref)?;
    let mut response = json!({"schema_version": 1, "project_id": project_id, "artifact_id": artifact_id, "sha256": artifact.sha256});
    if let Some(destination) = destination {
        crate::artifact_access::export(&source, &artifact.sha256, Path::new(destination))?;
        response["destination"] = json!(destination);
    } else {
        let (offset_bytes, limit_bytes) = text_page.unwrap_or((0, 8 * 1024));
        let content = crate::artifact_access::text(&source, &artifact.sha256)?;
        let total_bytes = content.len();
        if offset_bytes > total_bytes {
            return Err(format!(
                "artifacts text offset_bytes dépasse la taille du texte ({total_bytes})."
            ));
        }
        if !content.is_char_boundary(offset_bytes) {
            return Err(
                "artifacts text offset_bytes doit pointer vers le début d’un caractère UTF-8."
                    .to_owned(),
            );
        }
        let mut end_bytes = offset_bytes.saturating_add(limit_bytes).min(total_bytes);
        while !content.is_char_boundary(end_bytes) {
            end_bytes -= 1;
        }
        response["content"] = json!(&content[offset_bytes..end_bytes]);
        response["offset_bytes"] = json!(offset_bytes);
        response["limit_bytes"] = json!(limit_bytes);
        response["total_bytes"] = json!(total_bytes);
        response["next_offset_bytes"] = if end_bytes < total_bytes {
            json!(end_bytes)
        } else {
            Value::Null
        };
    }
    print_json(&response)
}

fn list_native_projects(offset: usize, limit: usize) -> Result<(), String> {
    if !(1..=100).contains(&limit) {
        return Err("projects list limit doit être compris entre 1 et 100.".to_owned());
    }
    let synchronization = registry_read_synchronization();
    let database = Database::open()?;
    let business_projects = database
        .list_projects()?
        .into_iter()
        .chain(database.list_archived_projects()?)
        .map(|project| project.project_id)
        .collect::<std::collections::HashSet<_>>();
    let mut projects = read_canonical_registry(&database)?;
    if synchronization["verified"] == false {
        for project in &mut projects {
            project.link_status = "unverified".to_owned();
        }
    }
    projects.sort_by(|left, right| left.folder_id.cmp(&right.folder_id));
    let total = projects.len();
    let page = projects.iter().skip(offset).take(limit).collect::<Vec<_>>();
    let next_offset = offset
        .checked_add(page.len())
        .filter(|next_offset| *next_offset < total);
    print_json(&json!({
        "schema_version": 1,
        "synchronization": synchronization,
        "projects": page.iter().map(|project| registry_project_json(project, business_projects.contains(&project.project_id))).collect::<Vec<_>>(),
        "offset": offset,
        "limit": limit,
        "total": total,
        "active": projects.iter().filter(|project| !project.archived).count(),
        "archived": projects.iter().filter(|project| project.archived).count(),
        "next_offset": next_offset,
    }))
}

fn show_native_project(project_id: &str) -> Result<(), String> {
    let synchronization = registry_read_synchronization();
    let database = Database::open()?;
    let mut project = read_canonical_registry(&database)?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| {
            format!(
                "Le projectId {project_id} n’existe pas dans le registre canonique synchronisé."
            )
        })?;
    if synchronization["verified"] == false {
        project.link_status = "unverified".to_owned();
    }
    let business_project = database
        .list_projects()?
        .into_iter()
        .chain(database.list_archived_projects()?)
        .find(|native| native.project_id == project_id);
    let (counts, recent_runs) = if business_project.is_some() {
        let (operation_count, artifact_count) = database.project_result_counts(project_id)?;
        let recent_runs = database
            .recent_project_runs(project_id, 5)?
            .into_iter()
            .map(|run| {
                json!({
                    "run_id": run.run_id,
                    "recipe_id": run.recipe_id,
                    "recipe_version": run.recipe_version,
                    "status": run.status,
                    "created_at_ms": run.created_at_ms,
                })
            })
            .collect::<Vec<_>>();
        (
            json!({"operations": operation_count, "artifacts": artifact_count}),
            json!(recent_runs),
        )
    } else {
        (Value::Null, json!([]))
    };
    print_json(&json!({
        "schema_version": 1,
        "synchronization": synchronization,
        "project": registry_project_json(&project, business_project.is_some()),
        "native_business_data": if business_project.is_some() { json!({"available": true}) } else { json!({"available": false, "reason": "Les identités sont synchronisées; les révisions et historiques métier ne sont pas importés automatiquement."}) },
        "counts": counts,
        "recent_runs": recent_runs,
    }))
}

fn print_agent_context(project_id: Option<&String>) -> Result<(), String> {
    let synchronization = registry_read_synchronization();
    let database = Database::open()?;
    let business_ids = database
        .list_projects()?
        .into_iter()
        .chain(database.list_archived_projects()?)
        .map(|project| project.project_id)
        .collect::<std::collections::HashSet<_>>();
    let mut projects = read_canonical_registry(&database)?;
    if synchronization["verified"] == false {
        for project in &mut projects {
            project.link_status = "unverified".to_owned();
        }
    }
    projects.sort_by(|left, right| left.folder_id.cmp(&right.folder_id));
    let modules = crate::tool_catalog::MODULES
        .iter()
        .map(|module| {
            json!({
                "id": module.id,
                "title": module.title,
                "execution_status": crate::tool_catalog::execution_status(module.id),
                "native_command_count": crate::tool_catalog::available_native_commands(module.id).len(),
            })
        })
        .collect::<Vec<_>>();
    let selected_project = match project_id {
        Some(project_id) => Some(
            projects
                .iter()
                .find(|project| project.project_id == project_id.as_str())
                .ok_or_else(|| format!("Le projectId {project_id} n’existe pas dans le registre canonique synchronisé."))?,
        ),
        None => None,
    };
    let project_context = if let Some(project) = selected_project {
        let business_available = business_ids.contains(&project.project_id);
        let (counts, recent_runs) = if business_available {
            let (operation_count, artifact_count) =
                database.project_result_counts(&project.project_id)?;
            let recent_runs = database
                .recent_project_runs(&project.project_id, 5)?
                .into_iter()
                .map(|run| {
                    json!({
                        "run_id": run.run_id,
                        "recipe_id": run.recipe_id,
                        "recipe_version": run.recipe_version,
                        "status": run.status,
                        "created_at_ms": run.created_at_ms,
                    })
                })
                .collect::<Vec<_>>();
            (
                json!({"operations": operation_count, "artifacts": artifact_count}),
                json!(recent_runs),
            )
        } else {
            (Value::Null, json!([]))
        };
        json!({
            "selection": registry_project_json(project, business_available),
            "native_business_data": if business_available { json!({"available": true}) } else { json!({"available": false, "reason": "Les identités sont synchronisées; les révisions et historiques métier ne sont pas importés automatiquement."}) },
            "counts": counts,
            "recent_runs": recent_runs,
        })
    } else {
        let project_page = projects
            .iter()
            .take(25)
            .map(|project| {
                registry_project_json(project, business_ids.contains(&project.project_id))
            })
            .collect::<Vec<_>>();
        json!({
            "projects": project_page,
            "project_count": projects.len(),
            "active_project_count": projects.iter().filter(|project| !project.archived).count(),
            "archived_project_count": projects.iter().filter(|project| project.archived).count(),
            "projects_next_offset": (projects.len() > 25).then_some(25),
        })
    };
    print_json(&json!({
        "schema_version": 1,
        "protocol": "track-content-agent-cli.v1",
        "synchronization": synchronization,
        "product": "Track Content Desktop",
        "application_version": env!("CARGO_PKG_VERSION"),
        "selection_policy": "Pass an explicit project_id to every project-scoped action; GUI selection is never inferred.",
        "approval_policy": "Protected writes and renders require an explicit Desktop approval receipt.",
        "project_context": project_context,
        "modules": modules,
        "discovery": {
            "module_details": "tool <module-id>",
            "projects": "projects list <offset> <limit>; projects show <project-id>; projects preview-create <title>; projects create <title> --confirm",
            "operations": "operations page <project-id> <offset> <limit>; operations show <project-id> <operation-id>",
            "artifacts": "artifacts page <project-id> <offset> <limit>; artifacts text <project-id> <artifact-id> [<offset-bytes> <limit-bytes>]; artifacts export <project-id> <artifact-id> <absolute-destination>",
            "recipes": "recipes",
            "schemas": {
                "context": "native/track-content-desktop/schemas/agent-context.v1.schema.json",
                "projects": "native/track-content-desktop/schemas/agent-projects.v1.schema.json",
                "history_pages": "native/track-content-desktop/schemas/agent-history-pages.v1.schema.json",
                "artifact_text": "native/track-content-desktop/schemas/agent-artifact-text.v1.schema.json",
                "next_task": "native/track-content-desktop/schemas/agent-next-task.v1.schema.json",
                "run_summary": "native/track-content-desktop/schemas/agent-run-summary.v1.schema.json",
                "task_accepted": "native/track-content-desktop/schemas/agent-task-accepted.v1.schema.json",
                "error": "native/track-content-desktop/schemas/agent-cli-error.v1.schema.json",
            }
        }
    }))
}

fn registry_project_json(
    project: &ProjectRegistryProjection,
    native_business_available: bool,
) -> Value {
    json!({
        "folder_id": project.folder_id,
        "project_id": project.project_id,
        "title": project.title,
        "draft_id": project.draft_id,
        "archived": project.archived,
        "link_status": project.link_status,
        "capcut_title": project.observed_capcut_title,
        "link_issue": project.link_issue,
        "source": "project_registry",
        "native_business_available": native_business_available,
    })
}

fn read_canonical_registry(database: &Database) -> Result<Vec<ProjectRegistryProjection>, String> {
    let mut cached = database.list_project_registry(false)?;
    cached.extend(database.list_project_registry(true)?);
    crate::project_registry_sync::read_canonical_projects(&cached)
}

fn registry_read_synchronization() -> Value {
    match run_project_registry_sync() {
        Ok(_) => {
            json!({"verified": true, "error": null, "data_dir": crate::desktop_data::root().ok()})
        }
        Err(error) => {
            json!({"verified": false, "error": error, "data_dir": crate::desktop_data::root().ok()})
        }
    }
}

fn run_project_registry_sync() -> Result<Value, String> {
    let bridge = crate::script_bridge::ScriptBridge::start()?;
    let started = bridge.request(
        "project.registry-sync.run",
        "run",
        json!({"script_id": "project.registry-sync", "project_id": "desktop-global"}),
    )?;
    let run_id = started
        .get("runId")
        .and_then(Value::as_str)
        .ok_or_else(|| "Le synchroniseur n’a pas retourné son identifiant d’exécution.".to_owned())?
        .to_owned();
    for _ in 0..1440 {
        let run = bridge.request(
            "project.registry-sync.status",
            "status",
            json!({"project_id": "desktop-global", "run_id": run_id}),
        )?;
        match run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default()
        {
            "completed" => {
                let output = run
                    .get("logs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .rev()
                    .find(|entry| entry.get("stream").and_then(Value::as_str) == Some("stdout"))
                    .and_then(|entry| entry.get("message"))
                    .and_then(Value::as_str)
                    .ok_or_else(|| "La synchronisation est terminée sans reçu JSON.".to_owned())?;
                return serde_json::from_str(output.trim()).map_err(|error| {
                    format!("Le reçu de synchronisation est illisible : {error}")
                });
            }
            "failed" | "cancelled" => {
                let summary = run
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("La synchronisation automatique a échoué.");
                let detail = run
                    .get("logs")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .rev()
                    .find(|entry| entry.get("stream").and_then(Value::as_str) == Some("stderr"))
                    .and_then(|entry| entry.get("message"))
                    .and_then(Value::as_str);
                return Err(match detail {
                    Some(detail) if !detail.is_empty() && !summary.contains(detail) => {
                        format!("{summary} Détail : {detail}")
                    }
                    _ => summary.to_owned(),
                });
            }
            _ => thread::sleep(Duration::from_millis(250)),
        }
    }
    Err("La synchronisation automatique n’a pas terminé dans les six minutes; le registre local reste consultable.".to_owned())
}

fn print_agent_capabilities(module_id: Option<&str>) -> Result<(), String> {
    let capabilities = match module_id {
        Some(module_id) => {
            let module = crate::tool_catalog::find_module(module_id)
                .ok_or_else(|| format!("Module inconnu dans le catalogue natif : {module_id}."))?;
            json!({
                "id": module.id,
                "title": module.title,
                "requires_project": module.requires_project,
                "source_route": module.source_route,
                "execution_status": crate::tool_catalog::execution_status(module.id),
                "native_status": module.native_status,
                "available_native_command_count": crate::tool_catalog::available_native_commands(module.id).len(),
                "available_script_count": crate::tool_catalog::available_script_ids(module.id).len(),
                "available_native_commands": crate::tool_catalog::available_native_commands(module.id),
                "available_script_ids": crate::tool_catalog::available_script_ids(module.id),
                "source_inventory": {
                    "scope": "web_module_descriptions_not_native_execution_map",
                    "preflight": module.preflight,
                    "actions": module.actions,
                    "outputs": module.outputs,
                },
            })
        }
        None => json!(crate::tool_catalog::MODULES.iter().map(|module| json!({
            "id": module.id,
            "title": module.title,
            "requires_project": module.requires_project,
            "execution_status": crate::tool_catalog::execution_status(module.id),
            "available_native_command_count": crate::tool_catalog::available_native_commands(module.id).len(),
            "available_script_count": crate::tool_catalog::available_script_ids(module.id).len(),
        })).collect::<Vec<_>>()),
    };

    let scope = if module_id.is_some() {
        "module"
    } else {
        "catalog"
    };
    let response = if module_id.is_some() {
        json!({
            "schema_version": 1,
            "protocol": "track-content-agent-capabilities.v1",
            "scope": scope,
            "schema_path": "native/track-content-desktop/schemas/agent-capabilities.v1.schema.json",
            "policies": agent_capabilities_policies(),
            "detail_command": "tool <module-id>",
            "script_plan_command": "scripts plan <request.json>",
            "script_commands": crate::tool_catalog::SCRIPT_COMMANDS,
            "module": capabilities,
        })
    } else {
        json!({
            "schema_version": 1,
            "protocol": "track-content-agent-capabilities.v1",
            "scope": scope,
            "schema_path": "native/track-content-desktop/schemas/agent-capabilities.v1.schema.json",
            "policies": agent_capabilities_policies(),
            "detail_command": "tool <module-id>",
            "script_plan_command": "scripts plan <request.json>",
            "script_commands": crate::tool_catalog::SCRIPT_COMMANDS,
            "modules": capabilities,
        })
    };
    print_json(&response)
}

fn agent_capabilities_policies() -> serde_json::Value {
    json!({
        "access": "local_same_windows_profile",
        "remote_relay": false,
        "project_scope": "explicit_project_id_required",
        "protected_writes_and_renders": "explicit_desktop_receipt_required",
        "script_approval": "per_request_scripts_plan",
        "catalog_entries_prove_full_parity": false,
        "status_scope": "declared_module_integration",
    })
}

fn load_media_catalog_request(
    path: &str,
) -> Result<
    (
        MediaCatalogRequest,
        Vec<crate::media::ContentMediaRecord>,
        i64,
        Value,
    ),
    String,
> {
    let bytes = fs::read(path)
        .map_err(|error| format!("Impossible de lire la demande de catalogue média : {error}"))?;
    if bytes.len() as u64 > MAX_MEDIA_REQUEST_BYTES {
        return Err("La demande de catalogue média dépasse 8 Mio.".to_owned());
    }
    let request: MediaCatalogRequest = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Demande de catalogue média JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err("schema_version doit être égal à 1.".to_owned());
    }
    if request.project_id.trim().is_empty() || request.project_id.len() > 150 {
        return Err("project_id est obligatoire et limité à 150 caractères.".to_owned());
    }
    if request.expected_revision < 1 {
        return Err("expected_revision doit être supérieur ou égal à 1.".to_owned());
    }
    let records = crate::media::validate_catalog(&request.media)?;
    let database = Database::open()?;
    let (revision, content) = database.load_project_revision(&request.project_id)?;
    if revision != request.expected_revision {
        return Err(format!(
            "La révision active est {revision}, pas {}; recharge le catalogue avant validation.",
            request.expected_revision
        ));
    }
    Ok((request, records, revision, content))
}

fn list_media_catalog(project_id: &str) -> Result<(), String> {
    let (revision, records) = load_media_records(project_id)?;
    let summary = crate::media::summarize(&records);
    let (workflow_stages, voice) = crate::media::workflow_requirements(&records);
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": project_id, "revision": revision,
        "summary": summary, "workflow": {"stages": workflow_stages, "voice": voice}, "media": records
    }))
}

fn search_media_catalog(project_id: &str, query: &str) -> Result<(), String> {
    if query.trim().is_empty() || query.chars().count() > 300 {
        return Err("La recherche doit contenir entre 1 et 300 caractères.".to_owned());
    }
    let (revision, records) = load_media_records(project_id)?;
    let matched: Vec<_> = records
        .into_iter()
        .filter(|record| crate::media::matches_search(record, query))
        .collect();
    let summary = crate::media::summarize(&matched);
    let (workflow_stages, voice) = crate::media::workflow_requirements(&matched);
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": project_id, "revision": revision,
        "query": query, "summary": summary,
        "workflow": {"stages": workflow_stages, "voice": voice}, "media": matched
    }))
}

fn load_media_records(
    project_id: &str,
) -> Result<(i64, Vec<crate::media::ContentMediaRecord>), String> {
    if project_id.trim().is_empty() {
        return Err("project_id est obligatoire.".to_owned());
    }
    let database = Database::open()?;
    let (revision, content) = database.load_project_revision(project_id)?;
    let artifacts = crate::media::artifact_values(&database.list_artifacts(project_id)?);
    let assets = crate::media::media_asset_values(&database.list_project_media_assets(project_id)?);
    let records = crate::media::reconcile_catalog(
        &content,
        &artifacts,
        &assets,
        None,
        &crate::media::now_iso8601(),
    );
    Ok((revision, records))
}

fn validate_media_catalog(path: &str) -> Result<(), String> {
    let (request, records, revision, _) = load_media_catalog_request(path)?;
    let summary = crate::media::summarize(&records);
    let (workflow_stages, voice) = crate::media::workflow_requirements(&records);
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": request.project_id,
        "expected_revision": revision, "ready": true, "media_count": records.len(),
        "summary": summary, "workflow": {"stages": workflow_stages, "voice": voice}
    }))
}

fn save_media_catalog(path: &str) -> Result<(), String> {
    let (request, records, revision, mut content) = load_media_catalog_request(path)?;
    let serialized = serde_json::to_value(&records)
        .map_err(|error| format!("Impossible de sérialiser le catalogue média validé : {error}"))?;
    let changed = content.get("media") != Some(&serialized);
    let object = content
        .as_object_mut()
        .ok_or_else(|| "Le contenu du projet actif n’est pas un objet JSON.".to_owned())?;
    object.insert("media".to_owned(), serialized);
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let summary = crate::media::summarize(&records);
    let operation = OperationRecord {
        operation_id: format!("media-catalog-cli-{}", uuid::Uuid::new_v4().simple()),
        project_id: request.project_id.clone(),
        draft_id: None,
        tool_id: "media".to_owned(),
        status: "completed".to_owned(),
        settings: json!({"catalogVersion": 4, "source": "native-cli"}),
        inputs: json!({"expectedRevision": revision, "mediaCount": records.len()}),
        outputs: json!({"localRevision": revision + 1, "projectRevision": content.get("revision").and_then(Value::as_i64).unwrap_or(0).saturating_add(1), "classification": summary.classification, "classifiedCount": summary.classified_count, "unclassifiedCount": summary.unclassified_count}),
        error: None,
        created_at_ms: now_ms,
        started_at_ms: Some(now_ms),
        completed_at_ms: Some(now_ms),
        duration_ms: Some(0),
    };
    let mut database = Database::open()?;
    let next_revision = if changed {
        database.save_project_revision_and_operation(
            &request.project_id,
            revision,
            &content,
            &operation,
        )?
    } else {
        revision
    };
    let (_, saved_content) = database.load_project_revision(&request.project_id)?;
    print_json(&json!({
        "schema_version": 1, "tool_id": "media", "project_id": request.project_id,
        "saved": next_revision != revision, "local_revision": next_revision,
        "project_revision": saved_content.get("revision").and_then(Value::as_i64), "summary": summary,
        "operation_id": if changed { Some(operation.operation_id) } else { None }
    }))
}

fn list_native_dossiers() -> Result<(), String> {
    run_project_registry_sync()?;
    let rows = crate::dossiers::DossierStore::discover()?.list()?;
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
    print_json(&json!({"schema_version": 1, "projects": projects}))
}

fn show_native_dossier(folder_id: &str) -> Result<(), String> {
    run_project_registry_sync()?;
    let view = crate::dossiers::DossierStore::discover()?.load(folder_id)?;
    let prompts = view
        .prompt_files
        .iter()
        .map(|prompt| {
            json!({
                "file_name": prompt.file_name,
                "title": prompt.title,
                "content": prompt.content,
                "is_scene": prompt.is_scene,
            })
        })
        .collect::<Vec<_>>();
    let revisions = view
        .revisions
        .iter()
        .map(|revision| {
            let prompts = revision
                .prompt_files
                .iter()
                .map(|prompt| {
                    json!({
                        "file_name": prompt.file_name,
                        "title": prompt.title,
                        "content": prompt.content,
                        "is_scene": prompt.is_scene,
                    })
                })
                .collect::<Vec<_>>();
            json!({
                "source_fingerprint": revision.source_fingerprint,
                "documents": revision.documents,
                "prompts": prompts,
            })
        })
        .collect::<Vec<_>>();
    print_json(&json!({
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
    }))
}

fn preview_native_dossier_create(project_id: &str) -> Result<(), String> {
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

fn preview_native_dossier_import(source_path: &str) -> Result<(), String> {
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

fn apply_native_dossier_import(source_path: &str, fingerprint: &str) -> Result<(), String> {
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
    loop {
        match receiver.recv_timeout(Duration::from_secs(2)) {
            Ok(result) => return result,
            Err(mpsc::RecvTimeoutError::Timeout) => {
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

fn plan_agent_script(request_path: &str) -> Result<(), String> {
    let request = read_agent_script_request(request_path)?;
    validate_caption_conversion_target(
        request.script_id.as_str(),
        request.project_id.as_deref(),
        &request.inputs,
    )?;
    let bridge = agent_script_bridge()?;
    let result = bridge.request(
        "cli.scripts.plan",
        "plan",
        json!({
            "script_id": request.script_id,
            "inputs": request.inputs,
        }),
    )?;
    print_json(&result)
}

fn run_agent_script(request_path: &str) -> Result<(), String> {
    let request = read_agent_script_request(request_path)?;
    validate_caption_conversion_target(
        request.script_id.as_str(),
        request.project_id.as_deref(),
        &request.inputs,
    )?;
    let project_id = request
        .project_id
        .unwrap_or_else(|| "desktop-global".to_owned());
    let bridge = agent_script_bridge()?;
    let plan = bridge.request(
        "cli.scripts.plan",
        "plan",
        json!({
            "script_id": request.script_id,
            "inputs": request.inputs,
        }),
    )?;
    let requires_approval = plan
        .get("requires_human_approval")
        .and_then(Value::as_bool)
        .unwrap_or_else(|| plan.pointer("/script/risk").and_then(Value::as_str) != Some("read"));
    if requires_approval {
        return Err("Ce script demande une validation humaine dans l’interface Desktop avant son exécution.".to_owned());
    }
    let mut run = bridge.request(
        "cli.scripts.run",
        "run",
        json!({
            "script_id": request.script_id,
            "project_id": project_id,
            "inputs": request.inputs,
        }),
    )?;
    let run_id = run
        .get("runId")
        .and_then(Value::as_str)
        .ok_or_else(|| "Le moteur n’a pas renvoyé de runId.".to_owned())?
        .to_owned();
    loop {
        let status = run
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if !matches!(status, "queued" | "running") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        run = bridge.request(
            "cli.scripts.status",
            "status",
            json!({"project_id": project_id, "run_id": run_id}),
        )?;
    }
    print_json(&json!({"schema_version": 1, "run": run}))?;
    if run.get("status").and_then(Value::as_str) != Some("completed") {
        return Err("L’exécution du script agent ne s’est pas terminée avec succès.".to_owned());
    }
    Ok(())
}

fn show_agent_script_run(project_id: &str, run_id: &str) -> Result<(), String> {
    let bridge = agent_script_bridge()?;
    let run = bridge.request(
        "cli.scripts.show",
        "status",
        json!({"project_id": project_id, "run_id": run_id}),
    )?;
    print_json(&json!({"schema_version": 1, "run": run}))
}

fn cancel_agent_script_run(project_id: &str, run_id: &str) -> Result<(), String> {
    let bridge = agent_script_bridge()?;
    let run = bridge.request(
        "cli.scripts.cancel",
        "cancel",
        json!({"project_id": project_id, "run_id": run_id}),
    )?;
    print_json(&json!({"schema_version": 1, "run": run}))
}

fn validate_request(request_path: &str) -> Result<(), String> {
    let (recipe, request) = load_request(request_path)?;
    let project = resolve_plan_project(&request)?;
    let plan = planner::build_plan(
        &recipe,
        &project.project_id,
        &request.project_title,
        &request.brief,
        &request.inputs,
    )?;
    print_json(&json!({
        "valid": true,
        "recipe_id": recipe.id,
        "recipe_version": recipe.version,
        "project_id": plan.project_id,
        "project_title": plan.project_title,
        "media_mode": recipe.media_mode,
        "task_count": plan.tasks.len(),
        "inputs": plan.inputs,
    }))
}

fn create_plan(request_path: &str) -> Result<(), String> {
    let (recipe, request) = load_request(request_path)?;
    let project = resolve_plan_project(&request)?;
    let plan = planner::build_plan(
        &recipe,
        &project.project_id,
        &request.project_title,
        &request.brief,
        &request.inputs,
    )?;
    Database::open()?.save_plan(&plan)?;
    print_json(&plan)
}

fn resolve_plan_project(
    request: &PlanRequest,
) -> Result<crate::storage::NativeProjectSummary, String> {
    let project_id = request.project_id.as_deref().ok_or_else(|| {
        "project_id est obligatoire pour valider ou créer un plan; ajoute l’identifiant exact d’un projet Desktop actif.".to_owned()
    })?;
    if project_id.trim().is_empty() || project_id == "desktop-global" {
        return Err("project_id doit désigner un projet natif existant.".to_owned());
    }
    let project = Database::open()?
        .list_projects()?
        .into_iter()
        .find(|project| project.project_id == project_id)
        .ok_or_else(|| format!("Le project_id natif {project_id} n’existe pas."))?;
    if request.project_title != project.title {
        return Err(format!(
            "Le titre fourni ne correspond pas exactement au project_id {project_id}; utilise « {} ».",
            project.title
        ));
    }
    Ok(project)
}

fn show_run(run_id: &str) -> Result<(), String> {
    let plan = Database::open()?.load_plan(run_id)?;
    print_json(&plan)
}

fn show_run_summary(run_id: &str) -> Result<(), String> {
    let plan = Database::open()?.load_plan(run_id)?;
    print_json(&run_summary_json(&plan))
}

fn run_summary_json(plan: &RunPlan) -> Value {
    let completed = plan
        .tasks
        .iter()
        .filter(|task| task.status == "completed")
        .count();
    let pending_agents = plan
        .tasks
        .iter()
        .filter(|task| {
            task.executor == ExecutorKind::AgentPlan
                && !matches!(
                    task.status.as_str(),
                    "completed" | "failed" | "blocked_dependency"
                )
        })
        .count();
    let pending_reviews = plan
        .tasks
        .iter()
        .filter(|task| {
            task.executor == ExecutorKind::HumanReview && task.status == "awaiting_review"
        })
        .count();
    json!({
        "schema_version": 1,
        "run_id": plan.run_id,
        "project_id": plan.project_id,
        "project_title": plan.project_title,
        "recipe_id": plan.recipe_id,
        "recipe_version": plan.recipe_version,
        "status": plan.status,
        "progress": {
            "completed": completed,
            "total": plan.tasks.len(),
            "pending_agent_tasks": pending_agents,
            "pending_human_reviews": pending_reviews,
        },
        "tasks": plan.tasks.iter().map(|task| json!({
            "task_id": task.id,
            "title": task.title,
            "executor": task.executor,
            "status": task.status,
            "depends_on": task.depends_on,
            "error": task.error,
        })).collect::<Vec<_>>(),
    })
}

fn run_local_checks(run_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    database.recover_interrupted()?;
    let plan = database.load_plan(run_id)?;
    drop(database);
    let plan = worker::execute_local_checks(plan)?;
    print_json(&plan)
}

fn run_worker_checks(run_id: &str) -> Result<(), String> {
    let plan = worker::execute_checks_with_inherited_lease(run_id)?;
    print_json(&plan)
}

fn next_task(run_id: &str, claim_owner: Option<&String>) -> Result<(), String> {
    let mut database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    database.validate_plan_project(&plan)?;
    if plan.status == "running_checks" {
        return Err(format!(
            "Le plan {run_id} exécute encore ses contrôles locaux."
        ));
    }
    let recipe = load_matching_recipe(&plan)?;
    let mut claimed_by_other_count = 0;
    for task in &plan.tasks {
        if task.executor != ExecutorKind::AgentPlan
            || matches!(
                task.status.as_str(),
                "completed" | "failed" | "blocked_dependency"
            )
        {
            continue;
        }
        let dependencies_ready = task.depends_on.iter().all(|dependency| {
            plan.tasks
                .iter()
                .find(|candidate| candidate.id == *dependency)
                .is_some_and(|candidate| candidate.status == "completed")
        });
        if !dependencies_ready {
            continue;
        }
        let definition = recipe
            .tasks
            .iter()
            .find(|candidate| candidate.id == task.id)
            .ok_or_else(|| {
                format!(
                    "La tâche {} n’existe plus dans le catalogue de recette.",
                    task.id
                )
            })?;
        let contract = definition.output_contract.ok_or_else(|| {
            format!(
                "La tâche {} n’a pas de contrat de sortie dans le catalogue.",
                task.id
            )
        })?;
        if task.output_contract != Some(contract) {
            return Err(format!(
                "Le contrat sauvegardé de {} diffère du catalogue; recrée ce plan avec la recette actuelle.",
                task.id
            ));
        }
        let task_claim = if let Some(agent_id) = claim_owner {
            match database.claim_agent_task(run_id, &task.id, agent_id, 900) {
                Ok(claim) => Some(claim),
                Err(error) if error.starts_with("AGENT_TASK_ALREADY_CLAIMED:") => {
                    claimed_by_other_count += 1;
                    continue;
                }
                Err(error) => return Err(error),
            }
        } else {
            if database
                .active_agent_task_claim(run_id, &task.id)?
                .is_some()
            {
                claimed_by_other_count += 1;
                continue;
            }
            None
        };
        let completed_dependencies = task
            .depends_on
            .iter()
            .filter_map(|dependency| {
                plan.tasks
                    .iter()
                    .find(|candidate| candidate.id == *dependency)
            })
            .map(|dependency| {
                let result = dependency.result.as_deref().map(|text| {
                    serde_json::from_str::<serde_json::Value>(text).unwrap_or_else(|_| json!(text))
                });
                json!({"task_id": dependency.id, "title": dependency.title, "result": result})
            })
            .collect::<Vec<_>>();
        return print_json(&json!({
            "schema_version": 1,
            "ready": true,
            "run_id": plan.run_id,
            "project_id": plan.project_id,
            "project_title": plan.project_title,
            "recipe_id": plan.recipe_id,
            "recipe_version": plan.recipe_version,
            "content_family": plan.content_family,
            "production_approach": plan.production_approach,
            "media_mode": plan.media_mode,
            "brief": plan.brief,
            "inputs": plan.inputs,
            "task": {"id": task.id, "title": task.title, "depends_on": task.depends_on, "output_contract": contract},
            "task_claim": task_claim,
            "completed_dependencies": completed_dependencies,
            "result_schema": crate::agent_contract::result_schema(contract, &plan.inputs.keys().cloned().collect::<Vec<_>>())
        }));
    }
    print_json(&json!({
        "schema_version": 1,
        "ready": false,
        "run_id": plan.run_id,
        "project_id": plan.project_id,
        "plan_status": plan.status,
        "reason": if claimed_by_other_count > 0 { Some("all_ready_tasks_claimed") } else { None },
        "pending_agent_tasks": plan.tasks.iter().filter(|task| task.executor == ExecutorKind::AgentPlan && task.status != "completed").map(|task| json!({"task_id": task.id, "status": task.status})).collect::<Vec<_>>(),
        "pending_review_tasks": plan.tasks.iter().filter(|task| task.executor == ExecutorKind::HumanReview && task.status == "awaiting_review").map(|task| json!({"task_id": task.id, "status": task.status})).collect::<Vec<_>>()
    }))
}

fn release_agent_task_claim(run_id: &str, task_id: &str, agent_id: &str) -> Result<(), String> {
    let mut database = Database::open()?;
    database.release_agent_task_claim(run_id, task_id, agent_id)?;
    print_json(&json!({
        "schema_version": 1,
        "released": true,
        "run_id": run_id,
        "task_id": task_id,
        "agent_id": agent_id,
    }))
}

fn submit_task(run_id: &str, task_id: &str, submission_path: &str) -> Result<(), String> {
    let path = Path::new(submission_path);
    let metadata = fs::metadata(path).map_err(|error| {
        format!(
            "Impossible de lire le résultat {} : {error}",
            path.display()
        )
    })?;
    if !metadata.is_file() {
        return Err("Le résultat agent doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > MAX_SUBMISSION_BYTES {
        return Err("Le résultat agent dépasse la limite de 2 Mio.".to_owned());
    }
    let contents = fs::read(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir le résultat {} : {error}",
            path.display()
        )
    })?;
    if contents.len() as u64 > MAX_SUBMISSION_BYTES {
        return Err(
            "Le résultat agent a dépassé la limite de 2 Mio pendant sa lecture.".to_owned(),
        );
    }
    let submission: AgentTaskSubmission = serde_json::from_slice(&contents)
        .map_err(|error| format!("Enveloppe de résultat JSON invalide : {error}"))?;
    if submission.schema_version != 1 {
        return Err(format!(
            "Version de résultat non prise en charge : {}.",
            submission.schema_version
        ));
    }
    if submission
        .agent_id
        .as_deref()
        .is_some_and(|agent_id| agent_id.trim().is_empty() || agent_id.chars().count() > 120)
    {
        return Err("agent_id de soumission doit contenir de 1 à 120 caractères.".to_owned());
    }
    if submission.run_id != run_id || submission.task_id != task_id {
        return Err(
            "Les identifiants run_id/task_id du fichier ne correspondent pas à la commande."
                .to_owned(),
        );
    }

    let mut database = Database::open()?;
    let plan = database.load_plan(run_id)?;
    validate_submission_project_id(&submission.project_id, plan.project_id.as_deref())?;
    database.validate_plan_project(&plan)?;
    let recipe = load_matching_recipe(&plan)?;
    let definition = recipe
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .ok_or_else(|| format!("Tâche inconnue dans le catalogue : {task_id}."))?;
    if definition.executor != ExecutorKind::AgentPlan {
        return Err(format!(
            "La tâche {task_id} n’est pas ouverte à une soumission agent."
        ));
    }
    let contract = definition
        .output_contract
        .ok_or_else(|| format!("La tâche {task_id} ne déclare aucun contrat de sortie."))?;
    let planned_task = plan
        .tasks
        .iter()
        .find(|task| task.id == task_id)
        .ok_or_else(|| format!("Tâche absente du plan : {task_id}."))?;
    if planned_task.output_contract != Some(contract) {
        return Err(format!(
            "Le contrat du plan pour {task_id} diffère du catalogue; recrée ce plan."
        ));
    }
    let validated_result =
        crate::agent_contract::validate_result(contract, &submission.result, &plan)?;
    let result_json = serde_json::to_string_pretty(&validated_result)
        .map_err(|error| format!("Impossible de sérialiser le résultat validé : {error}"))?;
    let updated = database.submit_agent_result(
        run_id,
        task_id,
        contract,
        &result_json,
        submission.agent_id.as_deref(),
    )?;
    let summary = run_summary_json(&updated);
    print_json(&json!({
        "schema_version": 1,
        "accepted": true,
        "run_id": run_id,
        "task_id": task_id,
        "project_id": submission.project_id,
        "plan_status": updated.status,
        "progress": summary["progress"],
        "next_action": if updated.status == "completed" {
            "complete"
        } else if summary["progress"]["pending_human_reviews"].as_u64().unwrap_or(0) > 0
            && summary["progress"]["pending_agent_tasks"].as_u64().unwrap_or(0) == 0
        {
            "human_review"
        } else {
            "agent_or_local_checks"
        },
    }))
}

fn validate_submission_project_id(
    submission_project_id: &str,
    plan_project_id: Option<&str>,
) -> Result<(), String> {
    if submission_project_id.trim().is_empty() || submission_project_id.chars().count() > 150 {
        return Err(
            "Le project_id de la soumission est vide ou dépasse 150 caractères.".to_owned(),
        );
    }
    let Some(plan_project_id) = plan_project_id else {
        return Err(
            "Ce plan historique sans project_id ne peut pas accepter de résultat agent.".to_owned(),
        );
    };
    if submission_project_id != plan_project_id {
        return Err(format!(
            "Le project_id de la soumission ne correspond pas au projet du plan ({plan_project_id})."
        ));
    }
    Ok(())
}

fn load_matching_recipe(plan: &RunPlan) -> Result<RecipeManifest, String> {
    let recipes = catalog::load_recipes()?;
    if let Some(recipe) = recipes
        .iter()
        .find(|recipe| recipe.id == plan.recipe_id && recipe.version == plan.recipe_version)
    {
        return Ok(recipe.clone());
    }

    // Keep unfinished v2 plans resumable after the sound-design contract upgrade.
    // The plan retains its original task IDs/contracts; restore v1 only for those
    // existing storyboard steps, and ignore tasks introduced by the newer recipe.
    let Some(mut recipe) = recipes
        .into_iter()
        .find(|recipe| recipe.id == plan.recipe_id && recipe.version == 3)
        .filter(|_| plan.recipe_version == 2)
    else {
        return Err(format!(
            "La recette {} v{} de ce plan n’existe plus dans le catalogue.",
            plan.recipe_id, plan.recipe_version
        ));
    };
    let planned_ids = plan
        .tasks
        .iter()
        .map(|task| task.id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let planned_by_id = plan
        .tasks
        .iter()
        .map(|task| (task.id.as_str(), task))
        .collect::<std::collections::HashMap<_, _>>();
    recipe
        .tasks
        .retain(|task| planned_ids.contains(task.id.as_str()));
    if recipe.tasks.len() != plan.tasks.len() {
        return Err(format!(
            "Les étapes de la recette {} v{} ne correspondent plus au plan enregistré.",
            plan.recipe_id, plan.recipe_version
        ));
    }
    for task in &mut recipe.tasks {
        let Some(planned) = planned_by_id.get(task.id.as_str()) else {
            return Err(format!(
                "La tâche {} du plan ne correspond plus au catalogue.",
                task.id
            ));
        };
        if task.executor != planned.executor {
            return Err(format!(
                "Le type d’exécution de la tâche {} a changé depuis la recette v{}.",
                task.id, plan.recipe_version
            ));
        }
        if planned.output_contract == Some(crate::domain::AgentOutputContract::ProductionPlanV1)
            && task.output_contract == Some(crate::domain::AgentOutputContract::ProductionPlanV2)
        {
            task.output_contract = Some(crate::domain::AgentOutputContract::ProductionPlanV1);
        }
        if task.output_contract != planned.output_contract {
            return Err(format!(
                "Le contrat de sortie de la tâche {} ne correspond plus à la recette v{}.",
                task.id, plan.recipe_version
            ));
        }
    }
    recipe.version = plan.recipe_version;
    Ok(recipe)
}

fn load_request(request_path: &str) -> Result<(RecipeManifest, PlanRequest), String> {
    let path = Path::new(request_path);
    let metadata = fs::metadata(path)
        .map_err(|error| format!("Impossible de lire la demande {} : {error}", path.display()))?;
    if !metadata.is_file() {
        return Err("La demande doit être un fichier JSON.".to_owned());
    }
    if metadata.len() > MAX_REQUEST_BYTES {
        return Err("La demande dépasse la limite de 1 Mio.".to_owned());
    }
    let contents = fs::read(path).map_err(|error| {
        format!(
            "Impossible d’ouvrir la demande {} : {error}",
            path.display()
        )
    })?;
    if contents.len() as u64 > MAX_REQUEST_BYTES {
        return Err("La demande a dépassé la limite de 1 Mio pendant sa lecture.".to_owned());
    }
    let request: PlanRequest = serde_json::from_slice(&contents)
        .map_err(|error| format!("Demande JSON invalide : {error}"))?;
    if request.schema_version != 1 {
        return Err(format!(
            "Version de demande non prise en charge : {}.",
            request.schema_version
        ));
    }
    let recipe = catalog::load_recipes()?
        .into_iter()
        .find(|recipe| recipe.id == request.recipe_id)
        .ok_or_else(|| format!("Recette inconnue : {}.", request.recipe_id))?;
    Ok((recipe, request))
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    let json = if COMPACT_OUTPUT.load(Ordering::Relaxed) {
        serde_json::to_string(value)
    } else {
        serde_json::to_string_pretty(value)
    }
    .map_err(|error| format!("Impossible de sérialiser la réponse JSON : {error}"))?;
    println!("{json}");
    Ok(())
}

#[cfg(test)]
mod linked_caption_target_tests {
    use super::{
        CapcutCutPreviewRequest, CapcutTransitionPlanRequest, CapturePreflightRequest,
        validate_exact_caption_link,
    };

    #[test]
    fn plan_request_keeps_legacy_v1_readable_but_actions_require_exact_project_id() {
        let legacy = br#"{"schema_version":1,"recipe_id":"software-tutorial","project_title":"Projet A","brief":"Pr\u00e9parer le tutoriel."}"#;
        let legacy_request: super::PlanRequest = serde_json::from_slice(legacy).unwrap();
        assert_eq!(legacy_request.project_id, None);
        assert!(
            super::resolve_plan_project(&legacy_request)
                .unwrap_err()
                .contains("project_id est obligatoire")
        );

        let linked = br#"{"schema_version":1,"recipe_id":"software-tutorial","project_title":"Projet A","project_id":"project-a","brief":"Pr\u00e9parer le tutoriel."}"#;
        let linked_request: super::PlanRequest = serde_json::from_slice(linked).unwrap();
        assert_eq!(linked_request.project_id.as_deref(), Some("project-a"));

        let unknown = br#"{"schema_version":1,"recipe_id":"software-tutorial","project_title":"Projet A","project_id":"project-a","brief":"Pr\u00e9parer le tutoriel.","shell":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<super::PlanRequest>(unknown).is_err());
    }

    #[test]
    fn agent_task_submission_requires_the_exact_project_id_of_its_plan() {
        let valid = br#"{"schema_version":1,"run_id":"7616e8cf-2aef-428a-a8d0-e9c87096bf86","task_id":"draft-outline","project_id":"project-a","result":{}}"#;
        let submission: super::AgentTaskSubmission = serde_json::from_slice(valid).unwrap();
        assert_eq!(submission.project_id, "project-a");
        assert!(
            super::validate_submission_project_id(&submission.project_id, Some("project-a"))
                .is_ok()
        );
        assert!(
            super::validate_submission_project_id(&submission.project_id, Some("project-b"))
                .unwrap_err()
                .contains("ne correspond pas")
        );
        assert!(
            super::validate_submission_project_id(&submission.project_id, None)
                .unwrap_err()
                .contains("plan historique")
        );
        let too_long_project_id = "x".repeat(151);
        assert!(
            super::validate_submission_project_id(&too_long_project_id, Some("project-a"))
                .unwrap_err()
                .contains("150 caractères")
        );

        let missing_project_id = br#"{"schema_version":1,"run_id":"7616e8cf-2aef-428a-a8d0-e9c87096bf86","task_id":"draft-outline","result":{}}"#;
        assert!(serde_json::from_slice::<super::AgentTaskSubmission>(missing_project_id).is_err());
    }

    #[test]
    fn capcut_cut_preview_request_is_versioned_closed_and_typed() {
        let valid = br#"{"schema_version":1,"project_id":"project-7","cut":2,"track_index":1}"#;
        let request: CapcutCutPreviewRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.project_id, "project-7");
        assert_eq!(request.cut, 2);
        assert_eq!(request.track_index, Some(1));
        let unknown = br#"{"schema_version":1,"project_id":"project-7","cut":2,"file_path":"C:\\outside.mp4"}"#;
        assert!(serde_json::from_slice::<CapcutCutPreviewRequest>(unknown).is_err());
        let missing = br#"{"schema_version":1,"project_id":"project-7"}"#;
        assert!(serde_json::from_slice::<CapcutCutPreviewRequest>(missing).is_err());
    }

    #[test]
    fn capcut_transition_plan_request_is_versioned_closed_and_bounded() {
        let valid = br#"{"schema_version":1,"project_id":"p1","action":"apply","transition_sequence":["fondu-panneau"]}"#;
        let request: CapcutTransitionPlanRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.action, "apply");
        assert_eq!(request.transition_sequence, ["fondu-panneau"]);
        let unknown =
            br#"{"schema_version":1,"project_id":"p1","action":"apply","command":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<CapcutTransitionPlanRequest>(unknown).is_err());
        let too_many = serde_json::json!({
            "schema_version": 1, "project_id": "p1", "action": "apply",
            "transition_sequence": (0..25).map(|index| format!("t{index}")).collect::<Vec<_>>()
        });
        let request: CapcutTransitionPlanRequest = serde_json::from_value(too_many).unwrap();
        assert!(
            request.transition_sequence.len() > 24,
            "limite vérifiée avant toute commande d’adaptateur"
        );
    }

    #[test]
    fn capture_preflight_request_is_versioned_and_rejects_file_paths_and_confirmation_fields() {
        let valid = br##"{"schema_version":1,"project_id":"p1","media_id":"m1","mode":"interval","interval_seconds":2.0,"captures_per_sheet":6}"##;
        let request: CapturePreflightRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.project_id, "p1");

        let with_path = br##"{"schema_version":1,"project_id":"p1","media_id":"m1","source_path":"C:\\Videos\\outside.mp4","mode":"interval","interval_seconds":2.0,"captures_per_sheet":6}"##;
        assert!(serde_json::from_slice::<CapturePreflightRequest>(with_path).is_err());
        let with_confirmation = br##"{"schema_version":1,"project_id":"p1","media_id":"m1","mode":"interval","interval_seconds":2.0,"captures_per_sheet":6,"confirm":true}"##;
        assert!(serde_json::from_slice::<CapturePreflightRequest>(with_confirmation).is_err());
    }

    #[test]
    fn dynamic_text_requests_have_a_closed_versioned_schema() {
        let valid = br##"{"schema_version":1,"project_id":"p1","title":"Titre","text":"Texte","template_id":"clean-captions","duration_seconds":30,"accent_color":"#aabbcc","show_progress":true}"##;
        assert!(serde_json::from_slice::<super::DynamicTextRequest>(valid).is_ok());
        let unknown = br##"{"schema_version":1,"project_id":"p1","title":"Titre","text":"Texte","template_id":"clean-captions","duration_seconds":30,"arbitrary_command":"cmd.exe"}"##;
        assert!(serde_json::from_slice::<super::DynamicTextRequest>(unknown).is_err());
    }

    #[test]
    fn quiz_video_requests_require_three_options_and_reject_unknown_fields() {
        let valid = br#"{"schema_version":1,"project_id":"p1","country_id":"ghana","template_id":"africa-flags-mosaic","title":"Quiz","hook":"Accroche","question":"Quel pays ?","options":["Aaa","Bbb","Ccc"],"correct_index":0,"explanation":"Explication suffisante","duration_seconds":9}"#;
        assert!(serde_json::from_slice::<super::QuizVideoRequest>(valid).is_ok());
        let invalid_count = br#"{"schema_version":1,"project_id":"p1","country_id":"ghana","template_id":"africa-flags-mosaic","title":"Quiz","hook":"Accroche","question":"Quel pays ?","options":["Aaa","Bbb"],"correct_index":0,"explanation":"Explication suffisante","duration_seconds":9}"#;
        assert!(serde_json::from_slice::<super::QuizVideoRequest>(invalid_count).is_err());
        let unknown = br#"{"schema_version":1,"project_id":"p1","country_id":"ghana","template_id":"africa-flags-mosaic","title":"Quiz","hook":"Accroche","question":"Quel pays ?","options":["Aaa","Bbb","Ccc"],"correct_index":0,"explanation":"Explication suffisante","duration_seconds":9,"command":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<super::QuizVideoRequest>(unknown).is_err());
    }

    #[test]
    fn media_catalog_cli_request_is_versioned_and_rejects_unknown_top_level_fields() {
        let valid = br#"{"schema_version":1,"project_id":"p1","expected_revision":4,"media":[]}"#;
        let request: super::MediaCatalogRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.project_id, "p1");
        assert_eq!(request.expected_revision, 4);
        let unknown = br#"{"schema_version":1,"project_id":"p1","expected_revision":4,"media":[],"shell":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<super::MediaCatalogRequest>(unknown).is_err());
    }

    #[test]
    fn comparison_inspection_request_is_versioned_and_closed() {
        let valid = br#"{"schema_version":1,"media_path":"C:/media/source.mp4"}"#;
        let request: super::ComparisonInspectRequest = serde_json::from_slice(valid).unwrap();
        assert_eq!(request.schema_version, 1);
        assert_eq!(request.media_path, "C:/media/source.mp4");
        let unknown =
            br#"{"schema_version":1,"media_path":"C:/media/source.mp4","command":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<super::ComparisonInspectRequest>(unknown).is_err());
    }

    #[test]
    fn speech_review_requests_are_versioned_and_reject_unknown_fields() {
        let valid = br#"{"format":"track-content-speech-review-request-v1","schema_version":1,"project_id":"p1","draft_id":"d1","expected_revision":2,"source_path":"C:/media/source.mp4","source_sha256":null,"duration_seconds":8.0,"sensitivity":"normal","keep_ambiguous":true,"merge_short_gaps":true,"segments":[{"segment_id":"s1","start_seconds":1.0,"end_seconds":2.0,"text":"Bonjour","confidence":0.9,"reason":"confirmed speech","sources":["speech"],"decision":"remove"}]}"#;
        let request = serde_json::from_slice::<crate::speech::ReviewRequest>(valid).unwrap();
        assert_eq!(request.segments.len(), 1);
        let unknown = br#"{"format":"track-content-speech-review-request-v1","schema_version":1,"project_id":"p1","draft_id":"d1","expected_revision":2,"source_path":"C:/media/source.mp4","duration_seconds":8.0,"sensitivity":"normal","keep_ambiguous":true,"merge_short_gaps":true,"segments":[],"shell":"cmd.exe"}"#;
        assert!(serde_json::from_slice::<crate::speech::ReviewRequest>(unknown).is_err());
    }

    #[test]
    fn caption_conversion_requires_exact_titles_and_exact_draft_id() {
        assert!(
            validate_exact_caption_link("Formation", Some("Formation"), "draft-1", "draft-1")
                .is_ok()
        );
        assert!(
            validate_exact_caption_link("Formation", Some("Formation 2026"), "draft-1", "draft-1")
                .is_err()
        );
        assert!(
            validate_exact_caption_link("Formation", Some("Formation"), "draft-1", "draft-2")
                .is_err()
        );
    }
}

fn print_tool_catalog() -> Result<(), String> {
    // Shared result actions apply to every module, not only to one engine.
    print_json(&serde_json::json!({
        "schema_version": 1,
        "native_features": {"sites": crate::sites::catalog()},
        "agent_commands": crate::tool_catalog::AGENT_COMMANDS,
        "artifact_commands": crate::tool_catalog::ARTIFACT_COMMANDS,
        "operation_commands": crate::tool_catalog::OPERATION_COMMANDS,
        "modules": crate::tool_catalog::MODULES.iter().map(|module| serde_json::json!({
            "id": module.id,
            "title": module.title,
            "category": module.category,
            "summary": module.summary,
            "source_route": module.source_route,
            "source_component": module.source_component,
            "requires_project": module.requires_project,
            "settings": module.settings,
            "preflight": module.preflight,
            "actions": module.actions,
            "outputs": module.outputs,
            "history_and_errors": module.history_and_errors,
            "capabilities": module.actions,
            "engine": module.engine,
            "native_status": module.native_status,
            "execution_status": crate::tool_catalog::execution_status(module.id),
            "available_script_ids": crate::tool_catalog::available_script_ids(module.id),
            "available_native_commands": crate::tool_catalog::available_native_commands(module.id)
        })).collect::<Vec<_>>(),
        "reference_pages": crate::tool_catalog::REFERENCE_PAGES.iter().map(|page| serde_json::json!({
            "id": page.id,
            "title": page.title,
            "source_route": page.source_route,
            "source_component": page.source_component,
            "summary": page.summary,
            "assets": page.assets,
            "settings": page.settings,
            "actions": page.actions,
            "outputs": page.outputs,
            "source_reference": page.source_reference,
            "source_url": page.source_url,
            "available_native_commands": page.native_commands,
            "native_status": page.native_status
        })).collect::<Vec<_>>()
    }))
}

fn print_tool(tool_id: &str) -> Result<(), String> {
    let module = crate::tool_catalog::find_module(tool_id)
        .ok_or_else(|| format!("Module inconnu dans le catalogue natif : {tool_id}."))?;
    print_json(&serde_json::json!({
        "schema_version": 1,
        "module": {
            "id": module.id,
            "title": module.title,
            "category": module.category,
            "summary": module.summary,
            "source_route": module.source_route,
            "source_component": module.source_component,
            "requires_project": module.requires_project,
            "settings": module.settings,
            "preflight": module.preflight,
            "actions": module.actions,
            "outputs": module.outputs,
            "history_and_errors": module.history_and_errors,
            "capabilities": module.actions,
            "engine": module.engine,
            "native_status": module.native_status,
            "execution_status": crate::tool_catalog::execution_status(module.id),
            "available_script_ids": crate::tool_catalog::available_script_ids(module.id),
            "available_native_commands": crate::tool_catalog::available_native_commands(module.id)
        }
    }))
}

fn print_stickman_catalog() -> Result<(), String> {
    print_json(&serde_json::json!({
        "schema_version": 1,
        "master_prompt": crate::stickman::MASTER_PROMPT,
        "presets": crate::stickman::PRESETS.iter().map(|preset| serde_json::json!({
            "id": preset.id,
            "label": preset.label,
            "description": preset.description,
            "accessory": preset.accessory,
            "prompt": crate::stickman::reuse_prompt(crate::stickman::PRESETS.iter().position(|candidate| candidate.id == preset.id).unwrap_or(0))
        })).collect::<Vec<_>>(),
        "poses": crate::stickman::POSES.iter().map(|pose| serde_json::json!({
            "index": pose.index,
            "time": pose.time,
            "name": pose.name,
            "prompt": pose.prompt,
            "asset": format!("stickman-mocap-5s-poses/pose-{:02}.png", pose.index)
        })).collect::<Vec<_>>(),
        "assets": ["stickman-mocap-5s.json", "stickman-mocap-5s.mp4", "stickman-mocap-5s-poses/pose-01.png", "… pose-09.png"]
    }))
}

fn export_stickman(kind: &str, pose_id: Option<&str>) -> Result<(), String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            "LOCALAPPDATA est absent; impossible de déterminer le dossier Desktop.".to_owned()
        })?;
    let root = local_app_data
        .join("TrackContent")
        .join("Desktop")
        .join("resources");
    let paths = match kind {
        "bundle" => crate::stickman::export_bundle(&root)?,
        "manifest" => vec![crate::stickman::export_manifest(&root)?],
        "mp4" => vec![crate::stickman::export_video(&root)?],
        "pose" => {
            let pose_index = pose_id
                .and_then(|value| value.parse::<u8>().ok())
                .ok_or_else(|| {
                    "Identifiant de pose invalide; utilise un nombre de 1 à 9.".to_owned()
                })?;
            vec![crate::stickman::export_pose(&root, pose_index)?]
        }
        _ => return Err("Type d’export stickman inconnu.".to_owned()),
    };
    print_json(&serde_json::json!({
        "schema_version": 1,
        "exported": true,
        "kind": kind,
        "paths": paths
    }))
}

fn preview_d1_import(source_path: &str) -> Result<(), String> {
    let database = Database::open()?;
    let preview = database.preview_d1_import(Path::new(source_path))?;
    print_json(&preview)
}

fn apply_d1_import(source_path: &str, expected_fingerprint: &str) -> Result<(), String> {
    if expected_fingerprint.len() != 64
        || !expected_fingerprint
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit())
    {
        return Err(
            "Empreinte D1 invalide : indique les 64 caractères hexadécimaux retournés par import-d1-preview.".to_owned(),
        );
    }
    let mut database = Database::open()?;
    let report = database.apply_d1_import(Path::new(source_path), expected_fingerprint)?;
    print_json(&report)
}

fn preview_browser_import(source_path: &str) -> Result<(), String> {
    let database = Database::open()?;
    let preview = database.preview_browser_import(Path::new(source_path))?;
    print_json(&preview)
}

fn print_help() {
    eprintln!(
        "Track Content native agent commands:\n\
         --compact <command>  (emit compact JSON for the command)\n\
         agent context [project-id]\n\
         agent capabilities [module-id]\n\
         projects sync\n\
         projects list\n\
         projects list <offset> <limit>\n\
         projects show <project-id>\n\
         projects preview-create <title>\n\
         projects create <title> --confirm\n\
         tools\n\
         tool <module-id>\n\
         sites catalog\n\
         sites runtime\n\
         sites open <provider-id>\n\
         sites preflight <request.json>\n\
         sites submit <request.json>\n\
         sites task <request-id>\n\
         sites pause|resume|cancel <request-id>\n\
         comparison validate|export <request.json>\n\
         comparison inspect <request.json>\n\
         dynamic-text validate|export <request.json>\n\
         quiz-video validate|export <request.json>\n\
         hyperframes resources\n\
         hyperframes export-reference <mp4|webm|captions> <absolute-directory>\n\
         motion catalog\n\
         motion show <project-id>\n\
         motion validate|export <request.json>\n\
         motion templates catalog\n\
         motion templates show <project-id>\n\
         motion templates validate|export <request.json>\n\
         motion templates recipe <request.json>\n\
         media list <project-id>\n\
         media search <project-id> <query>\n\
         media validate|save <media-request.json>\n\
         vectorize sources <project-id>\n\
         captures sources <project-id>\n\
         captures resolve-source <project-id> <media-id>\n\
         captures preflight <request.json>\n\
         capcut audit <project-id>\n\
         capcut cut-preview <request.json>\n\
         capcut transitions-plan <request.json>\n\
         operations <project-id>\n\
         operations page <project-id> <offset> <limit>\n\
         operations show <project-id> <operation-id>\n\
         artifacts <project-id>\n\
         artifacts page <project-id> <offset> <limit>\n\
         artifacts text <project-id> <artifact-id> [<offset-bytes> <limit-bytes>]\n\
         artifacts export <project-id> <artifact-id> <absolute-destination>\n\
         dossiers list\n\
         dossiers show <folder-id>\n\
         dossiers preview-create <project-id>\n\
         scripts list\n\
         scripts history <project-id>\n\
         scripts plan <request.json>\n\
         scripts run <request.json>\n\
         scripts show <project-id> <run-id>\n\
         scripts cancel <project-id> <run-id>\n\
         task-claim release <run-id> <task-id> <agent-id>\n\
         import-d1-preview <readonly-sqlite-file>\n\
         import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm\n\
         stickman\n\
         stickman export bundle|manifest|mp4\n\
         stickman export pose <1-9>\n\
         d1-preview <source.sqlite>  (legacy alias for read-only D1 preview)\n\
         browser-export-preview <export.json>  (read-only; confirm imports in the desktop GUI)\n\
         recipes\n\
         validate <request.json>\n\
         create <request.json>\n\
         show <run-id>\n\
         run-checks <run-id>\n\
         next-task <run-id> [--claim <agent-id>]\n\
         submit-task <run-id> <task-id> <result.json>\n\n\
         show <run-id> [--summary]\n\
         Requests require schema_version, recipe_id, project_id, its exact project_title, and brief; inputs are optional. A legacy JSON without project_id can be decoded but validate/create reject it until the exact ID is added. Historical stored runs without an ID remain readable and cannot be resumed.\n\
         Task results require schema_version: 1, run_id, task_id, the exact project_id returned by next-task, and result. A project mismatch or historical unlinked plan is rejected.\n\
         Use a stable agent_id with `next-task <run-id> --claim <agent-id>` to reserve one ready task for 15 minutes; repeating the call as that owner renews the lease. Include agent_id in submit-task. Release early with `task-claim release`; expired leases are reclaimed automatically.\n\
         Agent context reports the protocol/version, project IDs and exact CapCut bindings (up to 25 projects). It does not infer the GUI’s selected project. Use the returned projects_next_offset with `projects list <offset> <limit>` for the next page. `projects show` includes revision, operation/artifact counts and recent runs.\n\
         Project creation uses the canonical dossier coordinator: preview-create checks the next identity and required sources; create --confirm creates or resumes the same project and verifies Desktop synchronization. Project reads preserve the canonical list when services are unavailable and report synchronization.verified=false.\n\
         CLI errors are JSON v1 on stderr; successful command responses are JSON on stdout. Prefix a command with --compact to omit formatting whitespace.\n\
         Script requests use schema_version: 1, script_id, optional project_id, and declared string inputs. Capture sources are always resolved from the exact persistent Studio/CapCut link; captures preflight is read-only and accepts no source path. Launch a capture render in the Desktop GUI to record its approval.\n\
         Sites requests use schema_version: 1, request_id, project_id, provider, action, and params. Pexels/Pixabay media.search and media.download need API keys stored in Windows Credential Manager. Meta AI, Flow, and Google Vids generation actions remain unavailable until their signed-in adapters are verified. `sites open` is queued for the Desktop GUI; it does not start another browser or transfer Chrome cookies.\n\
         Comparison requests use schema_version: 1, project_id, expected_revision, and a comparison document; export writes a manifest and Markdown plan. The inspect request uses schema_version: 1 and media_path for bounded, read-only FFprobe metadata.\n\
         Dynamic-text requests use schema_version: 1, project_id, title, text, template_id, duration_seconds, optional accent_color and show_progress.\n\
         Quiz-video requests use schema_version: 1, project_id, country_id, template_id, title, hook, question, three options, correct_index, explanation, duration_seconds.\n\
         Media requests use schema_version: 1, project_id, expected_revision, and a complete media array; save appends an immutable project revision.\n\
         Generic CLI script execution is limited to read-only entries. Captures preflight is read-only; render and other writing runs need confirmation in the Desktop GUI.\n\
         Dossier reads are available to agents directly from canonical project/; saving users.md remains a GUI action with conflict detection. Documentary imports into the canonical store are disabled; do not create a second copy.\n\
         `tools` lists the complete native migration inventory; catalogued modules are not implicitly executable.\n\
         `import-d1-preview` reads the D1 source only. `import-d1-apply` requires its exact 64-character preview fingerprint and `--confirm`; it rechecks the fingerprint, uses the transactional/idempotent importer and keeps the source read-only."
    );
}
