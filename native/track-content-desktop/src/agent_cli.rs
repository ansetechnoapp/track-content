use crate::catalog;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

mod agent_runs;
mod agent_scripts;
mod capcut;
mod comparison;
mod desktop;
mod dossiers;
mod dynamic_text;
mod editing_studio;
mod imports;
mod media_catalog;
mod motion;
mod projects;
mod quiz_video;
mod results;
mod speech_review;

pub(crate) fn resolve_timeline_media_source(
    project_id: &str,
    expected_revision: i64,
    media_id: &str,
) -> Result<
    (
        std::path::PathBuf,
        crate::editing_studio::CompositionAssetKind,
    ),
    String,
> {
    media_catalog::resolve_timeline_source(project_id, expected_revision, media_id)
}

const MAX_REQUEST_BYTES: u64 = 1024 * 1024;
const MAX_SUBMISSION_BYTES: u64 = 2 * 1024 * 1024;
const MAX_MEDIA_REQUEST_BYTES: u64 = 8 * 1024 * 1024;
const MAX_COMPARISON_REQUEST_BYTES: u64 = 8 * 1024 * 1024;
static COMPACT_OUTPUT: AtomicBool = AtomicBool::new(false);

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
    if args.first().is_some_and(|arg| arg == "desktop") {
        return desktop::dispatch(&args[1..]);
    }
    match args {
        [command, action] if command == "agent" && action == "context" => {
            projects::print_agent_context(None)
        }
        [command, action, project_id] if command == "agent" && action == "context" => {
            projects::print_agent_context(Some(project_id))
        }
        [command, action] if command == "agent" && action == "capabilities" => {
            print_agent_capabilities(None)
        }
        [command, action, module_id] if command == "agent" && action == "capabilities" => {
            print_agent_capabilities(Some(module_id))
        }
        [command, action, project_id, offset, limit]
            if command == "editing-studio" && action == "renders" =>
        {
            editing_studio::renders(project_id, offset, limit)
        }
        [command, action, project_id, render_id, offset, limit]
            if command == "editing-studio" && action == "versions" =>
        {
            editing_studio::versions(project_id, render_id, offset, limit)
        }
        [command, action, project_id, version_id, offset, limit]
            if command == "editing-studio" && action == "frames" =>
        {
            editing_studio::frames(project_id, version_id, offset, limit)
        }
        [command, action, request_path]
            if command == "editing-studio" && action == "present" =>
        {
            editing_studio::present(request_path)
        }
        [command, group, action, project_id]
            if command == "editing-studio" && group == "timeline" && action == "list" =>
        {
            editing_studio::timeline_list(project_id)
        }
        [command, group, action, project_id, composition_id]
            if command == "editing-studio" && group == "timeline" && action == "show" =>
        {
            editing_studio::timeline_show(project_id, composition_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "create" =>
        {
            editing_studio::timeline_create(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "cut-candidates" =>
        {
            editing_studio::timeline_cut_candidates(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "edit" =>
        {
            editing_studio::timeline_edit(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "insert-media" =>
        {
            editing_studio::timeline_insert_media(request_path)
        }
        [command, group, action]
            if command == "editing-studio" && group == "text-audio" && action == "capabilities" =>
        {
            editing_studio::text_audio_capabilities()
        }
        [command, group, action, project_id, composition_id]
            if command == "editing-studio" && group == "text-audio" && action == "show" =>
        {
            editing_studio::text_audio_show(project_id, composition_id, "0", "100")
        }
        [command, group, action, project_id, composition_id, offset, limit]
            if command == "editing-studio" && group == "text-audio" && action == "show" =>
        {
            editing_studio::text_audio_show(project_id, composition_id, offset, limit)
        }
        [command, group, action, project_id, composition_id, offset, limit, script_offset, script_limit]
            if command == "editing-studio" && group == "text-audio" && action == "show" =>
        {
            editing_studio::text_audio_show_paged(
                project_id,
                composition_id,
                offset,
                limit,
                script_offset,
                script_limit,
            )
        }
        [command, group, action, project_id, composition_id]
            if command == "editing-studio" && group == "text-audio" && action == "check" =>
        {
            editing_studio::text_audio_check(project_id, composition_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "text-audio" && action == "edit" =>
        {
            editing_studio::text_audio_edit(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "text-audio" && action == "preview" =>
        {
            editing_studio::text_audio_preview(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "text-audio" && action == "review" =>
        {
            editing_studio::text_audio_review(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "text-audio" && action == "propose" =>
        {
            editing_studio::text_audio_propose(request_path)
        }
        [command, group, action, sub, set_id]
            if command == "editing-studio"
                && group == "text-audio"
                && action == "proposal"
                && sub == "show" =>
        {
            editing_studio::text_audio_proposal_show(set_id)
        }
        [command, group, action, set_id, proposal_id]
            if command == "editing-studio" && group == "text-audio" && action == "apply-proposal" =>
        {
            editing_studio::text_audio_apply_proposal(set_id, proposal_id)
        }
        [command, group, action, set_id]
            if command == "editing-studio"
                && group == "text-audio"
                && action == "discard-proposal" =>
        {
            editing_studio::text_audio_discard_proposal(set_id)
        }
        [command, action, project_id, version_id, offset, limit]
            if command == "editing-studio" && action == "comments" =>
        {
            editing_studio::comments(project_id, version_id, offset, limit)
        }
        [command, group, action, project_id, offset, limit]
            if command == "editing-studio" && group == "corrections" && action == "list" =>
        {
            editing_studio::list_batches(project_id, offset, limit)
        }
        [command, group, action, project_id, batch_id]
            if command == "editing-studio" && group == "corrections" && action == "show" =>
        {
            editing_studio::show_batch(project_id, batch_id)
        }
        [command, group, action, project_id, claim_flag, agent_id]
            if command == "editing-studio"
                && group == "corrections"
                && action == "next"
                && claim_flag == "--claim" =>
        {
            editing_studio::claim_next(project_id, agent_id)
        }
        [command, group, action, project_id, batch_id, agent_id]
            if command == "editing-studio" && group == "corrections" && action == "renew" =>
        {
            editing_studio::renew(project_id, batch_id, agent_id)
        }
        [command, group, action, project_id, batch_id, agent_id]
            if command == "editing-studio" && group == "corrections" && action == "release" =>
        {
            editing_studio::release(project_id, batch_id, agent_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "corrections" && action == "submit" =>
        {
            editing_studio::submit(request_path)
        }
        [command, group, action, project_id]
            if command == "editing-studio" && group == "design" && action == "board" =>
        {
            editing_studio::design_board(project_id)
        }
        [command, group, action, project_id]
            if command == "editing-studio"
                && group == "design"
                && action == "require-approved" =>
        {
            editing_studio::design_require_approved(project_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "design" && action == "plan" =>
        {
            editing_studio::design_plan(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "design" && action == "present" =>
        {
            editing_studio::design_present(request_path)
        }
        [command, group, action, project_id, revision_id, offset, limit]
            if command == "editing-studio" && group == "design" && action == "comments" =>
        {
            editing_studio::design_comments(project_id, revision_id, offset, limit)
        }
        [command, group, action, project_id, cursor]
            if command == "editing-studio" && group == "design" && action == "events" =>
        {
            editing_studio::design_events(project_id, cursor, "0")
        }
        [command, group, action, project_id, cursor, wait_ms]
            if command == "editing-studio" && group == "design" && action == "events" =>
        {
            editing_studio::design_events(project_id, cursor, wait_ms)
        }
        [command, group, corrections, action, project_id, claim_flag, agent_id]
            if command == "editing-studio"
                && group == "design"
                && corrections == "corrections"
                && action == "next"
                && claim_flag == "--claim" =>
        {
            editing_studio::design_claim_next(project_id, agent_id)
        }
        [command, group, corrections, action, project_id, claim_id, agent_id]
            if command == "editing-studio"
                && group == "design"
                && corrections == "corrections"
                && action == "acknowledge" =>
        {
            editing_studio::design_acknowledge(project_id, claim_id, agent_id)
        }
        [command, group, corrections, action, project_id, claim_id, agent_id]
            if command == "editing-studio"
                && group == "design"
                && corrections == "corrections"
                && action == "renew" =>
        {
            editing_studio::design_renew(project_id, claim_id, agent_id)
        }
        [command, group, corrections, action, project_id, claim_id, agent_id]
            if command == "editing-studio"
                && group == "design"
                && corrections == "corrections"
                && action == "release" =>
        {
            editing_studio::design_release(project_id, claim_id, agent_id)
        }
        [command, action, title] if command == "projects" && action == "preview-create" => {
            projects::preview_create_by_title(title)
        }
        [command, action, title, confirm] if command == "projects" && action == "create" && confirm == "--confirm" => {
            projects::create_by_title(title)
        }
        [command, action] if command == "projects" && action == "sync" => {
            print_json(&projects::sync_registry()?)
        }
        [command, action, request_path] if command == "projects" && action == "sync-apply" => {
            projects::apply_registry_sync(request_path)
        }
        [command, action] if command == "projects" && action == "list" => {
            projects::list_native_projects(0, 25)
        }
        [command, action, offset, limit] if command == "projects" && action == "list" => {
            projects::list_native_projects_page(offset, limit)
        }
        [command, action, project_id] if command == "projects" && action == "show" => {
            projects::show_native_project(project_id)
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
        [command, action] if command == "browser" && action == "cdp" => {
            print_json(&crate::browser_cdp::status()?)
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
            motion::show(project_id)
        }
        [command, action, request_path] if command == "motion" && action == "validate" => {
            motion::validate(request_path)
        }
        [command, action, request_path] if command == "motion" && action == "export" => {
            motion::export(request_path)
        }
        [command, group, action]
            if command == "motion" && group == "templates" && action == "catalog" =>
        {
            print_json(&crate::motion_templates::catalog()?)
        }
        [command, group, action, project_id]
            if command == "motion" && group == "templates" && action == "show" =>
        {
            motion::show_templates(project_id)
        }
        [command, group, action, request_path]
            if command == "motion" && group == "templates" && action == "validate" =>
        {
            motion::validate_templates(request_path)
        }
        [command, group, action, request_path]
            if command == "motion" && group == "templates" && action == "export" =>
        {
            motion::export_templates(request_path)
        }
        [command, group, action, request_path]
            if command == "motion" && group == "templates" && action == "recipe" =>
        {
            motion::export_template_recipe(request_path)
        }
        [command, action, request_path] if command == "dynamic-text" && action == "validate" => {
            dynamic_text::validate(request_path)
        }
        [command, action, request_path] if command == "dynamic-text" && action == "export" => {
            dynamic_text::export(request_path)
        }
        [command, action, request_path] if command == "comparison" && action == "validate" => {
            comparison::validate(request_path)
        }
        [command, action, request_path] if command == "comparison" && action == "export" => {
            comparison::export(request_path)
        }
        [command, action, request_path] if command == "comparison" && action == "inspect" => {
            comparison::inspect_media(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "validate" => {
            speech_review::validate(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "export" => {
            speech_review::export(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "separation-plan" => {
            speech_review::separation_plan(request_path)
        }
        [command, action, request_path] if command == "quiz-video" && action == "validate" => {
            quiz_video::validate(request_path)
        }
        [command, action, request_path] if command == "quiz-video" && action == "export" => {
            quiz_video::export(request_path)
        }
        [command, action, project_id] if command == "media" && action == "list" => {
            media_catalog::list(project_id)
        }
        [command, action, project_id, query] if command == "media" && action == "search" => {
            media_catalog::search(project_id, query)
        }
        [command, action, request_path] if command == "media" && action == "validate" => {
            media_catalog::validate(request_path)
        }
        [command, action, request_path] if command == "media" && action == "save" => {
            media_catalog::save(request_path)
        }
        [command, action, project_id] if command == "vectorize" && action == "sources" => {
            capcut::list_vectorize_sources(project_id)
        }
        [command, action, project_id] if command == "captures" && action == "sources" => {
            capcut::list_capture_sources(project_id)
        }
        [command, action, project_id, media_id]
            if command == "captures" && action == "resolve-source" =>
        {
            capcut::resolve_capture_source(project_id, media_id)
        }
        [command, action, request_path] if command == "captures" && action == "preflight" => {
            capcut::preflight_captures(request_path)
        }
        [command, action, project_id] if command == "capcut" && action == "audit" => {
            capcut::audit(project_id)
        }
        [command, action, request_path] if command == "capcut" && action == "transitions-plan" => {
            capcut::plan_transitions(request_path)
        }
        [command, action, request_path] if command == "capcut" && action == "cut-preview" => {
            capcut::preview_cut(request_path)
        }
        [command, project_id] if command == "operations" => results::list_operations(project_id),
        [command, action, project_id, operation_id]
            if command == "operations" && action == "show" =>
        {
            results::show_operation(project_id, operation_id)
        }
        [command, action, project_id, offset, limit]
            if command == "operations" && action == "page" =>
        {
            results::list_operation_page(project_id, offset, limit)
        }
        [command, project_id] if command == "artifacts" => results::list_artifacts(project_id),
        [command, action, project_id, offset, limit]
            if command == "artifacts" && action == "page" =>
        {
            results::list_artifact_page(project_id, offset, limit)
        }
        [command, action, project_id, artifact_id]
            if command == "artifacts" && action == "text" =>
        {
            results::access_artifact(project_id, artifact_id, None, None)
        }
        [command, action, project_id, artifact_id, offset, limit]
            if command == "artifacts" && action == "text" =>
        {
            results::access_artifact(project_id, artifact_id, None, Some((offset, limit)))
        }
        [command, action, project_id, artifact_id, destination]
            if command == "artifacts" && action == "export" =>
        {
            results::access_artifact(project_id, artifact_id, Some(destination), None)
        }
        [command, action] if command == "dossiers" && action == "list" => dossiers::list(),
        [command, action, folder_id] if command == "dossiers" && action == "show" => {
            dossiers::show(folder_id)
        }
        [command, action, source_path]
            if command == "dossiers" && action == "import-preview" =>
        {
            dossiers::preview_import(source_path)
        }
        [command, action, source_path, fingerprint, confirmation]
            if command == "dossiers"
                && action == "import-apply"
                && confirmation == "--confirm" =>
        {
            dossiers::apply_import(source_path, fingerprint)
        }
        [command, action, ..]
            if command == "dossiers" && action == "import-apply" =>
        {
            Err("Import documentaire désactivé : Desktop lit directement le registre canonique project/ et refuse d’en créer une copie.".to_owned())
        }
        [command, action, project_id] if command == "dossiers" && action == "preview-create" => {
            dossiers::preview_create(project_id)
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
        [command, action] if command == "scripts" && action == "list" => {
            agent_scripts::list_agent_scripts()
        }
        [command, action, project_id] if command == "scripts" && action == "history" => {
            agent_scripts::list_agent_script_runs(project_id)
        }
        [command, action, request_path] if command == "scripts" && action == "plan" => {
            agent_scripts::plan_agent_script(request_path)
        }
        [command, action, request_path] if command == "scripts" && action == "run" => {
            agent_scripts::run_agent_script(request_path)
        }
        [command, action, project_id, run_id] if command == "scripts" && action == "show" => {
            agent_scripts::show_agent_script_run(project_id, run_id)
        }
        [command, action, project_id, run_id] if command == "scripts" && action == "cancel" => {
            agent_scripts::cancel_agent_script_run(project_id, run_id)
        }
        [command, source_path, fingerprint, confirmation]
            if command == "import-d1-apply" && confirmation == "--confirm" =>
        {
            imports::apply_d1_import(source_path, fingerprint)
        }
        [command, ..] if command == "import-d1-apply" => Err(
            "Import D1 refusé : utilise import-d1-preview <readonly-sqlite-file>, puis import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm après avoir vérifié l’aperçu.".to_owned(),
        ),
        [command, source_path] if command == "import-d1-preview" => {
            imports::preview_d1_import(source_path)
        }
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
        [command, source_path] if command == "d1-preview" => {
            imports::preview_d1_import(source_path)
        }
        [command, source_path] if command == "browser-export-preview" => {
            imports::preview_browser_import(source_path)
        }
        [command, request_path] if command == "validate" => {
            agent_runs::validate_request(request_path)
        }
        [command, request_path] if command == "create" => agent_runs::create_plan(request_path),
        [command, run_id] if command == "show" => agent_runs::show_run(run_id),
        [command, run_id, format] if command == "show" && format == "--summary" => {
            agent_runs::show_run_summary(run_id)
        }
        [command, run_id] if command == "run-checks" => agent_runs::run_local_checks(run_id),
        [command, run_id, claim_flag, agent_id]
            if command == "next-task" && claim_flag == "--claim" =>
        {
            agent_runs::next_task(run_id, Some(agent_id))
        }
        [command, run_id] if command == "next-task" => agent_runs::next_task(run_id, None),
        [command, action, run_id, task_id, agent_id]
            if command == "task-claim" && action == "release" =>
        {
            agent_runs::release_agent_task_claim(run_id, task_id, agent_id)
        }
        [command, run_id, task_id, result_path] if command == "submit-task" => {
            agent_runs::submit_task(run_id, task_id, result_path)
        }
        [command, run_id] if command == "--native-worker-checks" => {
            agent_runs::run_worker_checks(run_id)
        }
        [command] if command == "help" || command == "--help" || command == "-h" => {
            print_help();
            Ok(())
        }
        _ => Err("Commande native inconnue ou paramètres invalides.".to_owned()),
    }
}

fn agent_script_bridge() -> Result<crate::script_bridge::ScriptBridge, String> {
    crate::script_bridge::ScriptBridge::start()
}

fn print_agent_capabilities(module_id: Option<&str>) -> Result<(), String> {
    let capabilities = match module_id {
        Some("editing-studio") => editing_studio::catalog()?,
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
            "native_features": {"editing_studio": editing_studio::catalog()?, "desktop_live": crate::agent_runtime::contract::capabilities()},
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

fn print_tool_catalog() -> Result<(), String> {
    // Shared result actions apply to every module, not only to one engine.
    print_json(&serde_json::json!({
        "schema_version": 1,
        "native_features": {
            "sites": crate::sites::catalog(),
            "editing_studio": editing_studio::catalog()?,
        },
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
    if tool_id == "editing-studio" {
        return print_json(&serde_json::json!({
            "schema_version": 1,
            "native_feature": editing_studio::catalog()?,
        }));
    }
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
        "assets": ["stickman-mocap-5s.json", "stickman-mocap-5s.mp4", "stickman-mocap-5s-poses/pose-01.png", "… pose-09.png"],
        "asset_status": {
            "manifest": "available",
            "video": if crate::demo_media::video_exists("stickman-mocap-5s.mp4") { "available" } else { "missing_optional" },
            "poses": "available"
        }
    }))
}

fn export_stickman(kind: &str, pose_id: Option<&str>) -> Result<(), String> {
    let local_app_data = crate::desktop_data::local_root_os()
        .map(std::path::PathBuf::from)
        .ok_or_else(|| {
            "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); impossible de déterminer le dossier Desktop.".to_owned()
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

fn print_help() {
    println!(
        "Desktop live: desktop status | desktop capabilities | desktop command <request.json> | desktop result <request_id> | desktop events <session_id> <after_event_id> [wait_ms]"
    );
    eprintln!(
        "Track Content native agent commands:\n\
         --compact <command>  (emit compact JSON for the command)\n\
         agent context [project-id]\n\
         agent capabilities [module-id]\n\
         projects sync\n\
         projects sync-apply <request.json>\n\
         projects list\n\
         projects list <offset> <limit>\n\
         projects show <project-id>\n\
         projects preview-create <title>\n\
         projects create <title> --confirm\n\
         tools\n\
         tool <module-id>\n\
         sites catalog\n\
         sites runtime\n\
         browser cdp\n\
         editing-studio renders <project-id> <offset> <limit>\n\
         editing-studio versions <project-id> <render-id> <offset> <limit>\n\
         editing-studio frames <project-id> <version-id> <offset> <limit>\n\
         editing-studio present <request.json>\n\
         editing-studio timeline list <project-id>\n\
         editing-studio timeline show <project-id> <composition-id>\n\
         editing-studio timeline create <request.json>\n\
         editing-studio timeline edit <request.json>\n\
         editing-studio timeline insert-media <request.json>\n\
         editing-studio comments <project-id> <version-id> <offset> <limit>\n\
         editing-studio corrections list <project-id> <offset> <limit>\n\
         editing-studio corrections show <project-id> <batch-id>\n\
         editing-studio corrections next <project-id> --claim <agent-id>\n\
         editing-studio corrections renew <project-id> <batch-id> <agent-id>\n\
         editing-studio corrections release <project-id> <batch-id> <agent-id>\n\
         editing-studio corrections submit <result.json>\n\
         editing-studio design board <project-id>\n\
         editing-studio design require-approved <project-id>\n\
         editing-studio design plan|present <request.json>\n\
         editing-studio design comments <project-id> <revision-id> <offset> <limit>\n\
         editing-studio design events <project-id> <after-event-id> [wait-ms]\n\
         editing-studio design corrections next <project-id> --claim <agent-id>\n\
         editing-studio design corrections acknowledge|renew|release <project-id> <claim-id> <agent-id>\n\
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
         dossiers import-preview <project-path>\n\
         dossiers import-apply <project-path> <source-fingerprint> --confirm\n\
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
         Browser surfaces: Tools and HyperFrames Studio use isolated CEF profiles and CDP; Tools is restricted to its verified `/tools` route, and HyperFrames to the active project’s verified loopback port. The editing-studio player continues to use WebView2. Sites uses an embedded CEF Chrome-style component; `browser cdp` reports chrome_sites only in media mode, while manual Google sign-in mode has no CDP. Browser page control needs no separate approval or site allowlist.\n\
         Sites requests use schema_version: 1, request_id, project_id, provider, action, and params. Pexels/Pixabay media.search and media.download need API keys stored in Windows Credential Manager. Meta AI, Flow, and Google Vids generation actions remain unavailable until their signed-in adapters are verified. `sites open` is queued for the Desktop GUI; it does not start another browser or transfer Chrome cookies.\n\
         Studio requests use schema_version: 1 and an explicit project_id. Present requests carry request_id, origin: agent, sha256 and exactly one artifact_id or path. Correction results report each frozen comment revision, explanation and verification frame; agents cannot resolve comments. Claims expire after 15 minutes. Use `agent capabilities editing-studio` for its contract.\n\
         Design requests use schema_version: 1 and the exact project_id. Plan requests declare ordered scenes against expected_board_revision. Present requests carry a local PNG/JPEG/WebP path, SHA-256, scene/frame identities, intention, visual rationale and motion/transition. Corrections are reserved with `design corrections next`, acknowledged before work appears as in progress, and submitted as a new immutable image revision with the exact comment revision and explanation. Events use a durable project-scoped event_id cursor; only the Desktop user can accept corrections or validate the board.\n\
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
