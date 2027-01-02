use crate::catalog;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

mod active_planner;
mod agent_runs;
mod agent_scripts;
mod analytics;
mod assisted;
mod autopilot;
mod benchmark;
mod capcut;
mod channel_plan;
mod channel_publish;
mod chat;
mod connections;
mod creators;
pub mod desktop;
pub mod desktop_rpc;
mod dossiers;
mod dynamic_text;
mod editing_studio;
mod google_drive;
mod imports;
mod media_catalog;
mod motion;
mod niche_forge;
mod projects;
mod results;
pub(crate) mod schemas;
mod shortcuts;
mod speech_review;
mod storage;
mod vision;
mod workspace;
pub(crate) mod workspace_leases;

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
static COMPACT_OUTPUT: AtomicBool = AtomicBool::new(false);

pub enum HostCommandResult {
    NotHandled,
    Json(Value),
    Handled,
}

pub trait DesktopCommandHost {
    fn set_compact_output(&self, _compact: bool) {}
    fn settings_show(&self) -> Result<Value, String>;
    fn settings_update(&self, args: &[String]) -> Result<Value, String>;
    fn dispatch_desktop_command(&self, args: &[String]) -> Result<HostCommandResult, String>;
    fn sites_catalog(&self) -> Value;
}

struct UnavailableDesktopCommandHost;

impl DesktopCommandHost for UnavailableDesktopCommandHost {
    fn settings_show(&self) -> Result<Value, String> {
        Err("Les réglages CLI nécessitent l'hôte Desktop.".to_owned())
    }

    fn settings_update(&self, _args: &[String]) -> Result<Value, String> {
        Err("Les réglages CLI nécessitent l'hôte Desktop.".to_owned())
    }

    fn dispatch_desktop_command(&self, _args: &[String]) -> Result<HostCommandResult, String> {
        Ok(HostCommandResult::NotHandled)
    }

    fn sites_catalog(&self) -> Value {
        json!({})
    }
}

/// Closed native command surface for local agents. No command accepts a shell string.
pub fn run(args: &[String]) -> Result<(), String> {
    run_with_host(args, &UnavailableDesktopCommandHost)
}

pub fn run_with_host(args: &[String], host: &dyn DesktopCommandHost) -> Result<(), String> {
    let (compact, command_args) = match args.first().map(String::as_str) {
        Some("--compact") => (true, &args[1..]),
        _ => (false, args),
    };
    host.set_compact_output(compact);
    COMPACT_OUTPUT.store(compact, Ordering::Relaxed);
    let started = std::time::Instant::now();
    let result = dispatch(command_args, host);
    let skip_log = matches!(
        command_args,
        [a, b, ..] if a == "agent" && b == "history"
    ) || matches!(command_args, [a, ..] if a == "help" || a == "--help" || a == "-h")
        || matches!(command_args, [a, b, ..] if a == "agent" && b == "search")
        || matches!(command_args, [a, b] if a == "storage" && b == "stats")
        || matches!(command_args, [a, b, rest @ ..] if a == "storage" && b == "compact" && !rest.iter().any(|arg| arg == "--apply"))
        || command_args.is_empty();
    if !skip_log {
        let (command_id, domain) = crate::agent_registry::resolve_cli_command_id(command_args);
        let err = result.as_ref().err().cloned();
        crate::agent_registry::history::record_cli_action(
            &command_id,
            &domain,
            None,
            result.is_ok(),
            err,
            started.elapsed().as_millis() as i64,
        );
    }
    result
}

fn dispatch(args: &[String], host: &dyn DesktopCommandHost) -> Result<(), String> {
    crate::local_chat::guard::assert_cli_allowed_in_chat_mode(args)?;
    if matches!(
        args.first().map(String::as_str),
        Some("sites" | "hyperframes" | "desktop")
    )
        || matches!(args, [command, action, ..] if command == "browser" && action != "page")
    {
        return match host.dispatch_desktop_command(args)? {
            HostCommandResult::Json(value) => print_json(&value),
            HostCommandResult::Handled => Ok(()),
            HostCommandResult::NotHandled => {
                Err("Cette commande nécessite l'hôte Desktop.".to_owned())
            }
        };
    }
    match args {
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "frame-studio" => {
            editing_studio::frame_studio::run(sub, rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "visual-formats" => {
            editing_studio::visual_formats::handle(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "ai-video" => {
            editing_studio::ai_video::handle(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "storyboard" => {
            editing_studio::storyboard::handle(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "voice-image" => {
            editing_studio::voice_image::handle(rest)
        }
        [command, rest @ ..] if command == "connections" => {
            connections::handle_connections_cli(rest)
        }
        [command, rest @ ..] if command == "chat" => chat::handle_chat_cli(rest),
        [command, rest @ ..] if command == "vision" => vision::dispatch(rest),
        [command, rest @ ..] if command == "assisted" => assisted::dispatch(rest),
        [command, rest @ ..] if command == "creators" => creators::dispatch(rest),
        [command, rest @ ..] if command == "analytics" => print_json(&analytics::dispatch(rest)?),
        [command, rest @ ..] if command == "autopilot" => autopilot::dispatch(rest),
        [command, rest @ ..] if command == "niche-forge" => niche_forge::dispatch(rest),
        [command, rest @ ..] if command == "active-planner" => active_planner::dispatch(rest),
        [command, rest @ ..] if command == "channel-plan" => channel_plan::dispatch(rest),
        [command, rest @ ..] if command == "channel-publish" => channel_publish::dispatch(rest),
        [command, rest @ ..] if command == "benchmark" => benchmark::dispatch(rest),
        [command, rest @ ..] if command == "workspace" => workspace::dispatch(rest),
        [command, action] if command == "storage" && action == "stats" => storage::stats(),
        [command, action, rest @ ..] if command == "storage" && action == "compact" => {
            storage::compact(rest)
        }
        [command, action] if command == "settings" && action == "show" => {
            let val = host.settings_show()?;
            print_json(&val)
        }
        [command, action, rest @ ..] if command == "settings" && action == "update" => {
            let val = host.settings_update(rest)?;
            print_json(&val)
        }
        [command, action] if command == "agent" && action == "context" => {
            projects::print_agent_context(None)
        }
        [command, action, project_id] if command == "agent" && action == "context" => {
            projects::print_agent_context(Some(project_id))
        }
        [command, action] if command == "agent" && action == "capabilities" => {
            print_agent_capabilities(host, None)
        }
        [command, action, module_id] if command == "agent" && action == "capabilities" => {
            print_agent_capabilities(host, Some(module_id))
        }
        [command, action] if command == "agent" && action == "index" => {
            print_json(&crate::agent_registry::cli_index()?)
        }
        [command, action, rest @ ..] if command == "agent" && action == "search" => {
            print_json(&crate::agent_registry::cli_search(rest)?)
        }
        [command, action, rest @ ..] if command == "agent" && action == "suggest" => {
            print_json(&crate::agent_registry::cli_suggest(rest)?)
        }
        [command, action, rest @ ..] if command == "agent" && action == "resolve" => {
            print_json(&crate::agent_registry::resolve::cli_resolve(rest)?)
        }
        [command, action, rest @ ..] if command == "agent" && action == "history" => {
            print_json(&crate::agent_registry::cli_history(rest)?)
        }
        [command, action] if command == "agent" && action == "shortcuts" => shortcuts::print(),
        [command, group, action] if command == "agent" && group == "schema" && action == "list" => {
            schemas::list()
        }
        [command, group, identifier]
            if command == "agent"
                && group == "schema"
                && identifier != "list"
                && identifier != "show"
                && !identifier.starts_with('-') =>
        {
            schemas::show(identifier, &[])
        }
        [command, group, action, identifier, options @ ..]
            if command == "agent" && group == "schema" && action == "show" =>
        {
            schemas::show(identifier, options)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "pipeline" => {
            editing_studio::pipeline::handle_pipeline_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "audio" => {
            editing_studio::audio_ops::handle_audio_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "catalog" => {
            editing_studio::catalog::handle_catalog_cli(rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "visual-fx" && sub == "ir" => {
            editing_studio::visual_fx::run_visual_fx_ir(rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "transitions" => {
            editing_studio::visual_fx::run_transitions(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "grade" => {
            editing_studio::visual_fx::run_grade(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "adjustment-layer" => {
            editing_studio::visual_fx::run_adjustment_layer(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "subject-mask" => {
            editing_studio::subject_reframe::run_subject_mask(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "subject-fx" => {
            editing_studio::subject_reframe::run_subject_fx(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "auto-reframe" => {
            editing_studio::subject_reframe::run_auto_reframe(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "timeline-diff" => {
            editing_studio::supervision::run_timeline_diff(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "intellisearch" => {
            editing_studio::supervision::run_intellisearch(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "retention" => {
            editing_studio::supervision::run_retention(sub, rest)
        }
        [command, group, sub, rest @ ..] if command == "editing-studio" && group == "packaging" => {
            editing_studio::supervision::run_packaging(sub, rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "subprojects" => {
            editing_studio::catalog::handle_subprojects_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "captions" => {
            editing_studio::audio_captions::handle_captions_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "vault" => {
            editing_studio::vault::handle_vault_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "copyright" => {
            editing_studio::audio_captions::handle_copyright_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "transcript" => {
            editing_studio::audio_captions::handle_transcript_cli(rest)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "stage" => {
            editing_studio::stage_director::handle_stage_cli(rest)
        }
        [command, group, action, request_path]
            if command == "editing-studio"
                && group == "frame-review"
                && action == "thumbnail-export" =>
        {
            editing_studio::frame_review_thumbnail_export(request_path, false)
        }
        [command, group, action, request_path, dry_flag]
            if command == "editing-studio"
                && group == "frame-review"
                && action == "thumbnail-export"
                && dry_flag == "--dry-run" =>
        {
            editing_studio::frame_review_thumbnail_export(request_path, true)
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
        [command, group, action, project_id, composition_id, options @ ..]
            if command == "editing-studio" && group == "timeline" && action == "show" =>
        {
            editing_studio::timeline_show(project_id, composition_id, options)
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
            if command == "editing-studio" && group == "timeline" && action == "sequence" =>
        {
            editing_studio::timeline_sequence(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "insert-media" =>
        {
            editing_studio::timeline_insert_media(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "import-asset" =>
        {
            editing_studio::timeline_import_asset(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "replace-asset" =>
        {
            editing_studio::timeline_replace_asset(request_path)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio" && group == "media" && action == "proxies" =>
        {
            editing_studio::media_proxies(rest)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio" && group == "preview" && action == "capture" =>
        {
            editing_studio::preview_capture(rest)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio" && group == "timeline" && action == "sync-assets" =>
        {
            editing_studio::timeline_sync_assets(rest)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "replace-missing-asset" =>
        {
            editing_studio::timeline_replace_missing_asset(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "remove-asset" =>
        {
            editing_studio::timeline_remove_asset(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "transfer-track" =>
        {
            editing_studio::timeline_transfer_track(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "rename" =>
        {
            editing_studio::timeline_rename_composition(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "duplicate" =>
        {
            editing_studio::timeline_duplicate_composition(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "delete" =>
        {
            editing_studio::timeline_delete_composition(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "reorder" =>
        {
            editing_studio::timeline_reorder_compositions(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "timeline" && action == "preview" =>
        {
            editing_studio::timeline_preview(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "quiz" && action == "apply" =>
        {
            editing_studio::quiz_apply(request_path)
        }
        [command, group, action] if command == "editing-studio" && group == "skills" && action == "list" => {
            editing_studio::skills_list(None)
        }
        [command, group, action, section]
            if command == "editing-studio" && group == "skills" && action == "list" =>
        {
            editing_studio::skills_list(Some(section))
        }
        [command, group, action, section, skill_id]
            if command == "editing-studio" && group == "skills" && action == "show" =>
        {
            editing_studio::skills_show(section, skill_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "skills" && action == "render-prompt" =>
        {
            editing_studio::skills_render_prompt(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "skills" && action == "edit" =>
        {
            editing_studio::skills_edit(request_path)
        }
        [command, group, action, section, skill_id, confirm]
            if command == "editing-studio"
                && group == "skills"
                && action == "delete"
                && confirm == "--confirm" =>
        {
            editing_studio::skills_delete(section, skill_id, true)
        }
        [command, group, action, section, skill_id]
            if command == "editing-studio" && group == "skills" && action == "delete" =>
        {
            editing_studio::skills_delete(section, skill_id, false)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio"
                && group == "skills"
                && action == "sync-agent-standard" =>
        {
            let mut dry_run = false;
            let mut section: Option<&str> = None;
            let mut out_dir: Option<&str> = None;
            let mut i = 0;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--dry-run" => {
                        dry_run = true;
                        i += 1;
                    }
                    "--section" => {
                        let val = rest
                            .get(i + 1)
                            .ok_or_else(|| "Flag --section requiert une valeur.".to_owned())?;
                        section = Some(val.as_str());
                        i += 2;
                    }
                    "--out-dir" => {
                        let val = rest
                            .get(i + 1)
                            .ok_or_else(|| "Flag --out-dir requiert une valeur.".to_owned())?;
                        out_dir = Some(val.as_str());
                        i += 2;
                    }
                    other => {
                        return Err(format!(
                            "Flag inconnu pour editing-studio skills sync-agent-standard : {other}"
                        ));
                    }
                }
            }
            editing_studio::skills_sync_agent_standard(dry_run, section, out_dir)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "recap" && action == "plan" =>
        {
            editing_studio::recap_plan(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "recap" && action == "generate" =>
        {
            editing_studio::recap_generate(request_path)
        }
        [command, group, action]
            if command == "editing-studio" && group == "template" && action == "list" =>
        {
            editing_studio::template_list()
        }
        [command, group, action]
            if command == "editing-studio" && group == "template" && action == "search" =>
        {
            editing_studio::template_search(None)
        }
        [command, group, action, query_or_request]
            if command == "editing-studio" && group == "template" && action == "search" =>
        {
            editing_studio::template_search(Some(query_or_request))
        }
        [command, group, action]
            if command == "editing-studio" && group == "template" && action == "index" =>
        {
            editing_studio::template_index()
        }
        [command, group, action, template_id]
            if command == "editing-studio" && group == "template" && action == "show" =>
        {
            editing_studio::template_show(template_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "template" && action == "apply" =>
        {
            editing_studio::template_apply(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "template" && action == "save-custom" =>
        {
            editing_studio::template_save_custom(request_path)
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
        [command, group, action]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "capabilities" =>
        {
            editing_studio::script_visuals_capabilities()
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "show" =>
        {
            editing_studio::script_visuals_show(rest)
        }
        [command, group, action, request_path]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "edit" =>
        {
            editing_studio::script_visuals_edit(request_path)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "transfer" =>
        {
            editing_studio::script_visuals_transfer(rest)
        }
        [command, group, action, request_path]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "undo-transfer" =>
        {
            editing_studio::script_visuals_undo_transfer(request_path)
        }
        [command, group, action, project_id, operation_id]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "resume-transfer" =>
        {
            editing_studio::script_visuals_resume_transfer(project_id, operation_id)
        }
        [command, group, action, project_id, operation_id]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "cancel-transfer" =>
        {
            editing_studio::script_visuals_cancel_transfer(project_id, operation_id)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "import" =>
        {
            editing_studio::script_visuals_import(rest)
        }
        [command, group, action]
            if command == "editing-studio" && group == "motion" && action == "capabilities" =>
        {
            editing_studio::motion_capabilities()
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "motion" && action == "validate" =>
        {
            editing_studio::motion_validate(request_path)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "motion" && action == "preview-frames" =>
        {
            editing_studio::motion_preview_frames(request_path)
        }
        [command, group, rest @ ..] if command == "editing-studio" && group == "motion" => {
            editing_studio::motion_studio::handle_motion_cli(rest)
        }
        [command, group, action, project_id]
            if command == "editing-studio" && group == "code-artefacts" && action == "scan" =>
        {
            editing_studio::code_artefacts_scan(project_id)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "code-artefacts" && action == "classify" =>
        {
            editing_studio::code_artefacts_classify(request_path)
        }
        [command, group, action, request_path, confirm]
            if command == "editing-studio"
                && group == "code-artefacts"
                && action == "purge"
                && confirm == "--confirm" =>
        {
            editing_studio::code_artefacts_purge(request_path, true)
        }
        [command, group, action, request_path]
            if command == "editing-studio" && group == "code-artefacts" && action == "purge" =>
        {
            editing_studio::code_artefacts_purge(request_path, false)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "check" =>
        {
            editing_studio::script_visuals_check(rest)
        }
        [command, group, action, rest @ ..]
            if command == "editing-studio"
                && group == "script-visuals"
                && action == "transfer-all" =>
        {
            editing_studio::script_visuals_transfer_all(rest)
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
        [command, group, action, set_id, proposal_id]
            if command == "editing-studio"
                && group == "text-audio"
                && action == "retain-proposal" =>
        {
            editing_studio::text_audio_retain_proposal(set_id, proposal_id)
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
        [command, group, action, request_path]
            if command == "editing-studio"
                && group == "corrections"
                && action == "submit-targeted" =>
        {
            editing_studio::submit_targeted(request_path)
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
        [command, group, action, request_path]
            if command == "editing-studio"
                && group == "design"
                && action == "sync-composition" =>
        {
            editing_studio::design_sync_composition(request_path)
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
        [command, action, project_id] if command == "projects" && action == "archive" => {
            projects::set_archived(project_id, true)
        }
        [command, action, project_id] if command == "projects" && action == "unarchive" => {
            projects::set_archived(project_id, false)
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
        [command] if command == "tools" => print_tool_catalog(host),
        [command, tool_id] if command == "tool" => print_tool(tool_id),
        [command, sub, action, page_id] if command == "browser" && sub == "page" => {
            desktop::browser_page_action(action, page_id)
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
        [command, action, request_path] if command == "speech" && action == "validate" => {
            speech_review::validate(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "export" => {
            speech_review::export(request_path)
        }
        [command, action, request_path] if command == "speech" && action == "separation-plan" => {
            speech_review::separation_plan(request_path)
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
        [command, action, project_id, media_id] if command == "captures" && action == "list" => {
            capcut::list_video_captures(project_id, media_id)
        }
        [command, action, request_path] if command == "captures" && action == "extract" => {
            capcut::extract_video_captures(request_path)
        }
        [command, action, project_id, media_id, confirm]
            if command == "captures" && action == "purge" && confirm == "--confirm" =>
        {
            capcut::purge_video_captures(project_id, media_id, true)
        }
        [command, action, project_id, media_id] if command == "captures" && action == "purge" => {
            capcut::purge_video_captures(project_id, media_id, false)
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
        [command, action] if command == "google-drive" && action == "status" => {
            google_drive::status()
        }
        [command, action, request_path]
            if command == "google-drive" && action == "configure" =>
        {
            google_drive::configure(request_path)
        }
        [command, action, client_json_path]
            if command == "google-drive" && action == "import-oauth-client" =>
        {
            google_drive::import_oauth_client(client_json_path)
        }
        [command, action] if command == "google-drive" && action == "auth-connect" => {
            google_drive::auth_connect()
        }
        [command, action] if command == "google-drive" && action == "auth-disconnect" => {
            google_drive::auth_disconnect()
        }
        [command, action, folder_id] if command == "google-drive" && action == "plan" => {
            google_drive::plan(folder_id, None)
        }
        [command, action, folder_id, direction]
            if command == "google-drive" && action == "plan" =>
        {
            google_drive::plan(folder_id, Some(direction))
        }
        [command, action, folder_id, plan_digest, confirmation]
            if command == "google-drive"
                && action == "apply"
                && confirmation == "--confirm" =>
        {
            google_drive::apply(folder_id, plan_digest, None, None)
        }
        [command, action, folder_id, plan_digest, direction, confirmation]
            if command == "google-drive"
                && action == "apply"
                && confirmation == "--confirm" =>
        {
            google_drive::apply(folder_id, plan_digest, Some(direction), None)
        }
        [command, action, folder_id, plan_digest, direction, flag, policy, confirmation]
            if command == "google-drive"
                && action == "apply"
                && flag == "--conflict-policy"
                && confirmation == "--confirm" =>
        {
            google_drive::apply(folder_id, plan_digest, Some(direction), Some(policy))
        }
        [command, action, ..] if command == "google-drive" && action == "apply" => Err(
            "Synchronisation Google Drive refusée sans confirmation : lance `google-drive plan <folder-id> [bidirectional|push|pull]`, puis `google-drive apply <folder-id> <plan-digest> [bidirectional|push|pull] [--conflict-policy skip|copy-conflict|keep-local|keep-remote] --confirm`."
                .to_owned(),
        ),
        [command, action, rest @ ..] if command == "scripts" && action == "list" => {
            let active_only = rest.iter().any(|a| a == "--active-only" || a == "--exclude-legacy");
            if rest.iter().any(|a| a != "--active-only" && a != "--exclude-legacy") {
                Err("Usage: scripts list [--active-only | --exclude-legacy]".to_owned())
            } else {
                agent_scripts::list_agent_scripts(active_only)
            }
        }
        [command, action, query, rest @ ..] if command == "scripts" && action == "search" => {
            let active_only = rest.iter().any(|a| a == "--active-only" || a == "--exclude-legacy");
            if rest.iter().any(|a| a != "--active-only" && a != "--exclude-legacy") {
                Err("Usage: scripts search <query> [--active-only | --exclude-legacy]".to_owned())
            } else {
                agent_scripts::search_agent_scripts(query, active_only)
            }
        }
        [command, action] if command == "scripts" && action == "scheduler-status" => {
            agent_scripts::scheduler_status()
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

fn print_agent_capabilities(
    host: &dyn DesktopCommandHost,
    module_id: Option<&str>,
) -> Result<(), String> {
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
            "schema_path": "backend/desktop/schemas/agent-capabilities.v1.schema.json",
            "policies": agent_capabilities_policies(),
            "detail_command": "tool <module-id>",
            "script_plan_command": "scripts plan <request.json>",
            "script_commands": crate::tool_catalog::SCRIPT_COMMANDS,
            "schema_commands": AGENT_SCHEMA_COMMANDS,
            "discovery_commands": AGENT_DISCOVERY_COMMANDS,
            "module": capabilities,
        })
    } else {
        json!({
            "schema_version": 1,
            "protocol": "track-content-agent-capabilities.v1",
            "scope": scope,
            "schema_path": "backend/desktop/schemas/agent-capabilities.v1.schema.json",
            "policies": agent_capabilities_policies(),
            "detail_command": "tool <module-id>",
            "script_plan_command": "scripts plan <request.json>",
            "script_commands": crate::tool_catalog::SCRIPT_COMMANDS,
            "schema_commands": AGENT_SCHEMA_COMMANDS,
            "discovery_commands": AGENT_DISCOVERY_COMMANDS,
            "modules": capabilities,
            "native_features": {"sites": host.sites_catalog(), "editing_studio": editing_studio::catalog()?, "desktop_live": crate::agent_runtime::contract::capabilities()},
        })
    };
    print_json(&response)
}

const AGENT_SCHEMA_COMMANDS: &[&str] = &[
    "agent schema list",
    "agent schema show <schema-id-or-filename> [--action <name> | --pointer </$defs/...>]",
];

const AGENT_DISCOVERY_COMMANDS: &[&str] = &[
    "agent capabilities [module-id]",
    "agent index",
    "agent search [query] [filters]",
    "agent suggest [--project-id <id>]",
    "agent resolve --task <intention> [--project-id <id>]",
    "agent history [--limit <n>]",
    "agent shortcuts",
    "agent schema list",
    "desktop capabilities",
];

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

fn print_tool_catalog(host: &dyn DesktopCommandHost) -> Result<(), String> {
    // Shared result actions apply to every module, not only to one engine.
    print_json(&serde_json::json!({
        "schema_version": 1,
        "native_features": {
            "sites": host.sites_catalog(),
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

fn print_help() {
    println!(
        "Desktop live: desktop status | desktop inspect [--depth summary|full] [--domains <list>] | settings show | desktop capabilities | desktop command <request.json> | desktop result <request_id> | desktop cancel <request_id> | desktop events <session_id> <after_event_id> [wait_ms]"
    );
    eprintln!(
        "Track Content native agent commands:\n\
         --compact <command> (emit compact JSON for the command)\n\
         agent context [project-id]\n\
         agent capabilities [module-id]\n\
         agent index\n\
         agent search [query] [--domain <d>] [--category <c>] [--surface <s>] [--risk <r>] [--executable-now] [--limit <n>]\n\
         agent suggest [--project-id <id>] [--agent-id <id>] [--limit <n>]\n\
         agent resolve --task \"<intention>\" [--project-id <id>]\n\
         agent history [--agent-id <id>] [--limit <n>]\n\
         agent schema list\n\
         agent schema show <schema-id-or-filename> [--action <name> | --pointer </$defs/...>]\n\
         agent shortcuts\n\
         vision ensure|list|show|run|copy-batch|release|attach-mp4|import|apply|poll-inbox|policy|cache-status\n\
         assisted enqueue|list|show|arm|disarm|copy-batch|deliver|cancel|poll-inbox\n\
         benchmark summary|blueprint|list|create|evaluate|delete|gaps\n\
         autopilot status|runs|run|decisions|next-action\n\
         niche-forge summary|study-pack|channels|style|skills|template|pack|sync-dna\n\
         active-planner status|list|init|show|next|complete|block|insert-step|skip|receipts\n\
         channel-plan summary|board|pillars|items|launch\n\
         channel-publish status|oauth-start|oauth-disconnect|youtube-upload|open-studio\n\
         chat status|models [--refresh]|threads [--project-id <id>]|send --prompt <texte> ...|cancel --thread-id <id>\n\
         Storage SQLite: storage stats | storage compact [--apply] [--vacuum] [--keep-revisions N] [--retention-days N] [--prune-browser-storage]\n\
         desktop inspect [--depth summary|full] [--domains <list>]\n\
         settings show\n\
         editing-studio timeline cut-candidates|preview <request.json>\n\
         editing-studio template search|index [query]\n\
         editing-studio text-audio capabilities|show|check|edit|preview|review|propose|proposal show|apply-proposal|retain-proposal|discard-proposal\n\
         editing-studio motion capabilities|validate|preview-frames\n\
         editing-studio stage show|clip-meta|action-upsert|action-delete|camera-set|apply-patch|world-list|world-apply|light-upsert|light-delete\n\
         editing-studio stage rig-set|rig-auto-fit|compose-shot <request.json> [--dry-run]\n\
         editing-studio frame-review thumbnail-export <request.json> [--dry-run]\n\
         editing-studio code-artefacts scan|classify|purge\n\
         editing-studio pipeline capabilities|radio-cut|auto-beats|status|animate-stills|sound-design|pilot-review|delivery-gate\n\
         editing-studio script-visuals check <project-id>\n\
         speech validate|export|separation-plan <request.json>\n\
         projects sync\n\
         projects sync-apply <request.json>\n\
         projects list\n\
         creators summary|list|add|remove|sync|videos|patterns|discover|api-key ...\n\
         workspace status | workspace account list|create|login|update|lock|unlock | workspace channel list|create|activate|update|assign-project\n\
         projects list <offset> <limit>\n\
         projects show <project-id>\n\
         projects preview-create <title>\n\
         projects create <title> --confirm\n\
         tools\n\
         tool <module-id>\n\
         sites catalog\n\
         sites runtime\n\
         browser extensions status | sync | apply | install <path> | enable|disable|remove <id> | update [<id> [--accept-permissions]]\n\
         browser session list | select <id> | create <name> | rename <id> <name> | detach <id> | delete <id> --user-authorization \"<user words>\"\n\
         desktop rpc list [filter] | desktop rpc <method> [--params <json> | --params-file <file.json>] [--timeout-ms <ms>] [--user-authorization \"<user words>\"] (every action of the interface)\n\
         browser cdp | ensure [--url <url>] [--session <profile>] [--reveal] [--force] [--timeout-ms <ms>] | targets [--surface <id>] [--no-ensure] | open <url> [--screenshot <out.png>] [--wait-ms <ms>] [--reveal] | screenshot <out.png> [--url <url>] [--target-id <id>] | eval <js> [--url <url>] [--target-id <id>]\n\
         editing-studio renders <project-id> <offset> <limit>\n\
         editing-studio versions <project-id> <render-id> <offset> <limit>\n\
         editing-studio frames <project-id> <version-id> <offset> <limit>\n\
         editing-studio present <request.json>\n\
         editing-studio timeline list <project-id>\n\
         editing-studio timeline show <project-id> <composition-id> [--summary] [--window-sec <start:end>] [--track <id>] [--clip <id>] [--include-recipes]\n\
         editing-studio timeline create <request.json>\n\
         editing-studio timeline edit <request.json>\n\
         editing-studio timeline sequence <request.json>\n\
         editing-studio timeline insert-media <request.json>\n\
         editing-studio timeline import-asset <request.json>\n\
         editing-studio timeline replace-missing-asset <request.json>\n\
         editing-studio timeline remove-asset <request.json>\n\
         editing-studio timeline transfer-track <request.json>\n\
         editing-studio timeline rename <request.json>\n\
         editing-studio timeline duplicate <request.json>\n\
         editing-studio timeline delete <request.json>\n\
         editing-studio timeline reorder <request.json>\n\
         editing-studio quiz apply <request.json>\n\
         editing-studio recap plan <request.json>\n\
         editing-studio recap generate <request.json>\n\
         editing-studio template list\n\
         editing-studio template show <template-id>\n\
         editing-studio template apply <request.json>\n\
         editing-studio template save-custom <request.json>\n\
         editing-studio comments <project-id> <version-id> <offset> <limit>\n\
         editing-studio corrections list <project-id> <offset> <limit>\n\
         editing-studio corrections show <project-id> <batch-id>\n\
         editing-studio corrections next <project-id> --claim <agent-id>\n\
         editing-studio corrections renew <project-id> <batch-id> <agent-id>\n\
         editing-studio corrections release <project-id> <batch-id> <agent-id>\n\
         editing-studio corrections submit <result.json>\n\
         editing-studio corrections submit-targeted <request.json>\n\
         editing-studio design board <project-id>\n\
         editing-studio design require-approved <project-id>\n\
         editing-studio design plan|present <request.json>\n\
         editing-studio design sync-composition <request.json>\n\
         editing-studio script-visuals capabilities\n\
         editing-studio script-visuals show <project-id>\n\
         editing-studio script-visuals import|edit <request.json>\n\
         editing-studio script-visuals transfer <request.json> [--confirm]\n\
         editing-studio script-visuals undo-transfer <request.json>\n\
         editing-studio script-visuals resume-transfer|cancel-transfer <project-id> <operation-id>\n\
         editing-studio script-visuals transfer-all <project-id> --track-id <id> [--composition-id <id>] [--confirm]\n\
         editing-studio skills list [text_motion|video_montage|audio|visual_research|workflow_delivery]\n\
         editing-studio skills show <section> <skill-id>\n\
         editing-studio skills render-prompt <request.json>\n\
         editing-studio skills edit <request.json>\n\
         editing-studio skills delete <section> <skill-id> [--confirm]\n\
         editing-studio skills sync-agent-standard [--dry-run] [--section <section>] [--out-dir <dir>]\n\
         editing-studio design comments <project-id> <revision-id> <offset> <limit>\n\
         editing-studio design events <project-id> <after-event-id> [wait-ms]\n\
         editing-studio design corrections next <project-id> --claim <agent-id>\n\
         editing-studio design corrections acknowledge|renew|release <project-id> <claim-id> <agent-id>\n\
         sites open <provider-id>\n\
         sites preflight <request.json>\n\
         sites submit <request.json> [--execute-now]\n\
         sites task <request-id>\n\
         sites pause|resume|cancel <request-id>\n\
         dynamic-text validate|export <request.json>\n\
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
         captures list <project-id> <media-id>\n\
         captures extract <request.json>\n\
         captures purge <project-id> <media-id> [--confirm]\n\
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
         google-drive status\n\
         google-drive configure <config.json>\n\
         google-drive import-oauth-client <client_secret.json>\n\
         google-drive auth-connect\n\
         google-drive auth-disconnect\n\
         google-drive plan <folder-id> [bidirectional|push|pull]\n\
         google-drive apply <folder-id> <plan-digest> [bidirectional|push|pull] [--conflict-policy skip|copy-conflict|keep-local|keep-remote] --confirm\n\
         scripts list [--active-only | --exclude-legacy]\n\
         scripts search <query> [--active-only | --exclude-legacy]\n\
         scripts scheduler-status\n\
         scripts history <project-id>\n\
         scripts plan <request.json>\n\
         scripts run <request.json>\n\
         scripts show <project-id> <run-id>\n\
         scripts cancel <project-id> <run-id>\n\
         task-claim release <run-id> <task-id> <agent-id>\n\
         import-d1-preview <readonly-sqlite-file>\n\
         import-d1-apply <readonly-sqlite-file> <source-fingerprint> --confirm\n\
         d1-preview <source.sqlite> (legacy alias for read-only D1 preview)\n\
         browser-export-preview <export.json> (read-only; confirm imports in the desktop GUI)\n\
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
Browser surfaces: HyperFrames Studio CEF is removed (mode: native_option_a); motion scenes render through the unified native Studio engine (WebGL 2 / HTML / GSAP / Three.js / FFmpeg). The editing-studio player uses WebView2. Sites uses an embedded CEF Chrome-style component; `browser ensure` and `browser open` automatically start Desktop if needed, keep the user's current screen unless `--reveal` is passed, and switch CEF into CDP controlled mode whenever no active Google login or Cloudflare challenge is present. Browser page control needs no separate approval or site allowlist.\n\
Sites requests use schema_version: 1, request_id, project_id, provider, action, and params. Pexels/Pixabay media.search and media.download need API keys stored in Windows Credential Manager. Meta AI, Flow, and Google Vids generation actions remain unavailable until their signed-in adapters are verified. `sites open` is queued for the Desktop GUI; it does not start another browser or transfer Chrome cookies.\n\
Studio requests use schema_version: 1 and an explicit project_id. Present requests carry request_id, origin: agent, sha256 and exactly one artifact_id or path. Correction results report each frozen comment revision, explanation and verification frame; agents cannot resolve comments. Claims expire after 15 minutes. Use `agent capabilities editing-studio` for its contract.\n\
Design requests use schema_version: 1 and the exact project_id. Plan requests declare ordered scenes against expected_board_revision. Present requests carry a local PNG/JPEG/WebP path, SHA-256, scene/frame identities, intention, visual rationale and motion/transition. Corrections are reserved with `design corrections next`, acknowledged before work appears as in progress, and submitted as a new immutable image revision with the exact comment revision and explanation. Events use a durable project-scoped event_id cursor; only the Desktop user can accept corrections or validate the board.\n\
Comparison requests use schema_version: 1, project_id, expected_revision, and a comparison document; export writes a manifest and Markdown plan. The inspect request uses schema_version: 1 and media_path for bounded, read-only FFprobe metadata.\n\
Dynamic-text requests use schema_version: 1, project_id, title, text, template_id, duration_seconds, optional accent_color and show_progress.\n\
Template requests use schema_version: 1, project_id, composition_id, expected_revision, template_id, start_us, optional instance_id and parameters. `component_track` poses a single decomposable brick instead of the scene and accepts `target_track_id`; `transparent_background` hides the V_Fond layer of a full scene. `template list` reports `decomposable_components` for every bundled and custom manifest.\n\
Media requests use schema_version: 1, project_id, expected_revision, and a complete media array; save appends an immutable project revision.\n\
Generic CLI script execution is limited to read-only entries. Captures preflight is read-only; render and other writing runs need confirmation in the Desktop GUI.\n\
Dossier reads are available to agents directly from canonical project/; saving users.md remains a GUI action with conflict detection. Documentary imports into the canonical store are disabled; do not create a second copy.\n\
`tools` lists the complete native migration inventory; catalogued modules are not implicitly executable.\n\
`import-d1-preview` reads the D1 source only. `import-d1-apply` requires its exact 64-character preview fingerprint and `--confirm`; it rechecks the fingerprint, uses the transactional/idempotent importer and keeps the source read-only."
    );
}
