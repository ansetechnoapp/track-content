pub mod catalog_cli;
pub mod catalog_cli_active_planner;
pub mod catalog_cli_autopilot;
pub mod catalog_cli_capability_lab;
pub mod catalog_cli_channel_plan;
pub mod catalog_cli_creators;
pub mod catalog_cli_frame_studio;
pub mod catalog_cli_niche_forge;
pub mod catalog_cli_stage;
pub mod catalog_cli_studio;
pub mod catalog_cli_studio_ext;
pub mod tool_governance;
pub mod catalog_cli_tools;
pub mod catalog_cli_visual_formats;
pub mod catalog_cli_voice;
pub mod catalog_cli_workspace;
pub mod catalog_live;
pub mod catalog_scripts;
pub mod history;
pub mod search;
pub mod suggest;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Cli,
    Live,
    Script,
    Skill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Domain {
    Discovery,
    Window,
    Projects,
    Dossiers,
    Media,
    Timeline,
    Montage,
    Motion,
    TextAudio,
    AudioTts,
    Visuals,
    Rhythm,
    DesignReview,
    VideoReview,
    CodeArtefacts,
    Capcut,
    Browser,
    Sites,
    Drive,
    Hyperframes,
    Scripts,
    Runs,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Discover,
    Inspect,
    Navigate,
    Edit,
    Generate,
    Review,
    Render,
    Sync,
    Manage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskLevel {
    Read,
    Write,
    Render,
    Destructive,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HumanGate {
    None,
    ConfirmFlag,
    DesktopReceipt,
    ExplicitAuthorization,
    HumanOnlyUi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Precondition {
    DesktopLive,
    ActiveProject,
    CompositionLoaded,
    ExpectedRevision,
    LinkedCapcutDraft,
    BrowserReady,
    DriveConfigured,
    DesignApproved,
    LiveHandlerWired,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommandDescriptor {
    pub id: String,
    pub surface: Surface,
    pub domain: Domain,
    pub category: Category,
    pub title: String,
    pub summary: String,
    pub command_template: String,
    pub aliases: Vec<String>,
    pub keywords: Vec<String>,
    pub schema_id: Option<String>,
    pub live_action: Option<String>,
    pub ui_rpc_equivalents: Vec<String>,
    pub screens: Vec<String>,
    pub studio_views: Vec<String>,
    pub risk: RiskLevel,
    pub human_gate: HumanGate,
    pub idempotent: bool,
    pub supports_dry_run: bool,
    pub ui_v2_wired: bool,
    pub preconditions: Vec<Precondition>,
    pub unblock_with: Vec<String>,
    pub typical_next: Vec<String>,
    pub example_invocation: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RuntimeContext {
    pub desktop_live: bool,
    pub active_screen: Option<String>,
    pub active_studio_view: Option<String>,
    pub active_project_id: Option<String>,
    pub has_composition: bool,
    pub active_composition_id: Option<String>,
    pub active_composition_revision: Option<String>,
    #[serde(default)]
    pub linked_capcut_draft: bool,
    #[serde(default)]
    pub browser_ready: bool,
    #[serde(default)]
    pub drive_configured: bool,
    #[serde(default)]
    pub design_approved: bool,
}

static REGISTRY: OnceLock<Vec<CommandDescriptor>> = OnceLock::new();

pub fn registry() -> &'static [CommandDescriptor] {
    REGISTRY
        .get_or_init(|| {
            let mut all = Vec::new();
            all.extend(catalog_cli::cli_commands());
            all.extend(catalog_cli_frame_studio::cli_frame_studio_commands());
            all.extend(catalog_cli_tools::cli_tools_commands());
            all.extend(catalog_cli_voice::entries());
            all.extend(catalog_cli_workspace::cli_workspace_commands());
            all.extend(catalog_cli_creators::cli_creators_commands());
            all.extend(catalog_cli_capability_lab::cli_capability_lab_commands());
            all.extend(catalog_cli_autopilot::cli_autopilot_commands());
            all.extend(catalog_cli_niche_forge::cli_niche_forge_commands());
            all.extend(catalog_cli_active_planner::cli_active_planner_commands());
            all.extend(catalog_cli_channel_plan::cli_channel_plan_commands());
            all.extend(catalog_cli_studio::cli_studio_commands());
            all.extend(catalog_cli_studio_ext::cli_studio_ext_commands());
            all.extend(catalog_live::live_commands());
            all.extend(catalog_cli_visual_formats::cli_visual_formats_commands());
            all.extend(catalog_scripts::script_and_skill_commands());
            all
        })
        .as_slice()
}

pub fn find_by_id(id: &str) -> Option<&'static CommandDescriptor> {
    registry().iter().find(|cmd| cmd.id == id)
}

pub fn enum_label<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub fn resolve_cli_command_id(args: &[String]) -> (String, String) {
    let joined = args
        .iter()
        .take(4)
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let normalized = search::normalize_text(&joined);

    let mut best: Option<(&CommandDescriptor, usize)> = None;
    for cmd in registry() {
        if cmd.surface != Surface::Cli {
            continue;
        }
        let literal_part = cmd
            .command_template
            .split(['<', '['])
            .next()
            .unwrap_or(&cmd.command_template);
        let template_norm = search::normalize_text(literal_part);
        let template_words: Vec<&str> = template_norm.split_whitespace().collect();
        let arg_words: Vec<&str> = normalized.split_whitespace().collect();
        if template_words.is_empty() || arg_words.len() < template_words.len() {
            continue;
        }
        if arg_words[..template_words.len()] == template_words[..] {
            let prefix_len = template_words.len();
            if best.is_none_or(|(_, prev)| prefix_len > prev) {
                best = Some((cmd, prefix_len));
            }
        }
    }

    if let Some((cmd, _)) = best {
        (cmd.id.clone(), enum_label(&cmd.domain))
    } else {
        let fallback = args
            .iter()
            .take(2)
            .map(|s| s.as_str())
            .collect::<Vec<_>>()
            .join(".");
        (
            if fallback.is_empty() {
                "cli.unknown".to_owned()
            } else {
                format!("cli.{fallback}")
            },
            "discovery".to_owned(),
        )
    }
}

pub fn build_index_payload() -> Value {
    let items = registry();
    let mut by_surface: BTreeMap<String, usize> = BTreeMap::new();
    let mut wired_live = 0usize;
    let mut unwired_live = 0usize;

    for item in items {
        *by_surface.entry(enum_label(&item.surface)).or_insert(0) += 1;
        if item.surface == Surface::Live {
            if item.ui_v2_wired {
                wired_live += 1;
            } else {
                unwired_live += 1;
            }
        }
    }

    let domains = vec![
        "discovery",
        "window",
        "projects",
        "dossiers",
        "media",
        "timeline",
        "montage",
        "motion",
        "text_audio",
        "audio_tts",
        "visuals",
        "rhythm",
        "design_review",
        "video_review",
        "code_artefacts",
        "capcut",
        "browser",
        "sites",
        "drive",
        "hyperframes",
        "scripts",
        "runs",
        "settings",
    ];
    let categories = vec![
        "discover", "inspect", "navigate", "edit", "generate", "review", "render", "sync", "manage",
    ];

    json!({
        "schema_version": 1,
        "protocol": "track-content-agent-command-index.v1",
        "schema_path": "native/track-content-desktop/schemas/agent-command-index.v1.schema.json",
        "counts": {
            "total": items.len(),
            "by_surface": by_surface,
            "wired_live": wired_live,
            "unwired_live": unwired_live,
        },
        "domains": domains,
        "categories": categories,
        "commands": items,
    })
}

fn enrich_context_with_composition(ctx: &mut RuntimeContext) {
    if let Some(ref pid) = ctx.active_project_id
        && let Ok(studio) = crate::editing_studio::StudioStore::open()
        && let Ok(list) = studio.list_compositions(pid)
    {
        ctx.has_composition = !list.is_empty();
        let selected = ctx
            .active_composition_id
            .as_deref()
            .and_then(|cid| list.iter().find(|c| c.composition_id == cid))
            .or_else(|| list.first());
        if let Some(comp) = selected {
            ctx.active_composition_id = Some(comp.composition_id.clone());
            ctx.active_composition_revision = Some(comp.revision.to_string());
        }
    }
}

pub fn runtime_context_from_status_json(
    status: &Value,
    explicit_project_id: Option<String>,
) -> RuntimeContext {
    let desktop_live = status
        .get("running")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let state = status
        .get("sessions")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|s| s.get("state"));

    let active_screen = if desktop_live {
        state
            .and_then(|s| s.get("screen"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
    } else {
        None
    };
    let active_studio_view = if desktop_live {
        state
            .and_then(|s| s.get("studio_view"))
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_owned)
    } else {
        None
    };
    let active_project_id = explicit_project_id
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if desktop_live {
                state
                    .and_then(|s| s.get("project_id"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.trim().is_empty())
                    .map(str::to_owned)
            } else {
                None
            }
        });

    RuntimeContext {
        desktop_live,
        active_screen,
        active_studio_view,
        active_project_id,
        ..RuntimeContext::default()
    }
}

pub fn build_headless_context(project_id: Option<String>) -> RuntimeContext {
    let status = crate::agent_runtime::store::Store::open()
        .ok()
        .and_then(|store| store.status().ok())
        .unwrap_or_else(|| json!({}));
    let mut ctx = runtime_context_from_status_json(&status, project_id);
    if ctx.active_project_id.is_none()
        && let Ok(db) = crate::storage::Database::open()
        && let Ok(Some(pid_val)) = db.setting_value("active_project_id")
        && let Some(pid) = pid_val.as_str()
        && !pid.trim().is_empty()
    {
        ctx.active_project_id = Some(pid.to_owned());
    }
    enrich_context_with_composition(&mut ctx);
    enrich_context_with_project_and_services(&mut ctx, None);
    ctx
}

pub fn runtime_context_from_bridge(
    context: &crate::ui_bridge::handlers::BridgeContext,
    project_override: Option<&str>,
) -> RuntimeContext {
    let (active_screen, active_studio_view, session_pid, session_draft_id) = {
        let session = context
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        (
            if session.active_screen.trim().is_empty() {
                None
            } else {
                Some(session.active_screen.clone())
            },
            if session.active_studio_view.trim().is_empty() {
                None
            } else {
                Some(session.active_studio_view.clone())
            },
            if session.active_project_id.trim().is_empty() {
                None
            } else {
                Some(session.active_project_id.clone())
            },
            !session.active_draft_id.trim().is_empty(),
        )
    };
    let live_comp_id = context
        .ui_live_state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .pointer("/timeline/composition_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned);
    let active_project_id = project_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or(session_pid);

    let mut ctx = RuntimeContext {
        desktop_live: true,
        active_screen,
        active_studio_view,
        active_project_id,
        active_composition_id: live_comp_id,
        linked_capcut_draft: project_override.is_none() && session_draft_id,
        ..RuntimeContext::default()
    };
    let browser_snapshot = context
        .browser_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot
        .clone();
    enrich_context_with_composition(&mut ctx);
    enrich_context_with_project_and_services(&mut ctx, Some(&browser_snapshot));
    ctx
}

pub fn enrich_context_with_project_and_services(
    ctx: &mut RuntimeContext,
    browser_snapshot: Option<&Value>,
) {
    let db = crate::storage::Database::open().ok();
    if let Some(pid) = ctx.active_project_id.as_deref() {
        if let Some(db) = db.as_ref() {
            let active_hit = db
                .list_project_registry(false)
                .ok()
                .and_then(|rows| rows.into_iter().find(|r| r.project_id == pid));
            let archived_hit = if active_hit.is_none() {
                db.list_project_registry(true)
                    .ok()
                    .and_then(|rows| rows.into_iter().find(|r| r.project_id == pid))
            } else {
                None
            };
            if let Some(project) = active_hit.or(archived_hit) {
                ctx.linked_capcut_draft = project
                    .draft_id
                    .as_deref()
                    .is_some_and(|d| !d.trim().is_empty());
            }
        }
        if let Ok(store) = crate::editing_studio::DesignStore::open()
            && let Ok(board) = store.board(pid)
        {
            ctx.design_approved = board.approved_revision.is_some();
        }
    }

    if let Some(db) = db.as_ref()
        && let Ok(cfg) = crate::google_drive::load_config(db)
    {
        let det = crate::google_drive::detect_environment(&cfg);
        ctx.drive_configured = det.api_v3_token_present || det.configured_root_accessible;
    }

    ctx.browser_ready = if let Some(snap) = browser_snapshot {
        let phase_visible = snap
            .pointer("/flow/presentationPhase")
            .and_then(Value::as_str)
            == Some("visible");
        let has_pages = snap
            .get("pages")
            .and_then(Value::as_array)
            .is_some_and(|pages| !pages.is_empty());
        let controls_ready = snap
            .get("controlsReady")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        phase_visible || has_pages || controls_ready
    } else {
        crate::browser_cdp::status().ok().is_some_and(|s| {
            s.get("ready").and_then(Value::as_bool).unwrap_or(false)
                || s.get("pages")
                    .and_then(Value::as_array)
                    .is_some_and(|p| !p.is_empty())
        })
    };
}

pub fn cli_index() -> Result<Value, String> {
    Ok(build_index_payload())
}

pub fn cli_search(args: &[String]) -> Result<Value, String> {
    let (query, project_id) = search::parse_cli_search_args(args)?;
    let ctx = build_headless_context(project_id);
    Ok(search::execute_search(&query, &ctx))
}

pub fn cli_suggest(args: &[String]) -> Result<Value, String> {
    let (project_id, agent_id, limit) = suggest::parse_cli_suggest_args(args)?;
    let ctx = build_headless_context(project_id);
    let agent = agent_id.unwrap_or_else(history::current_agent_id);
    Ok(suggest::suggest_next(&ctx, &agent, limit))
}

pub fn cli_history(args: &[String]) -> Result<Value, String> {
    let mut agent_id: Option<String> = None;
    let mut limit: usize = 20;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--agent-id" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --agent-id attend une valeur.".to_owned())?;
                agent_id = Some(val.clone());
            }
            "--limit" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --limit attend un entier.".to_owned())?;
                limit = val
                    .parse::<usize>()
                    .map_err(|_| format!("Valeur --limit invalide : {val}"))?
                    .clamp(1, 200);
            }
            other => {
                return Err(format!(
                    "Option inconnue pour `agent history` : {other}. Options valides : --agent-id, --limit."
                ));
            }
        }
        i += 1;
    }
    let resolved_agent = agent_id.unwrap_or_else(history::current_agent_id);
    let actions = history::recent_actions(Some(&resolved_agent), limit);
    Ok(json!({
        "schema_version": 1,
        "agent_id": resolved_agent,
        "count": actions.len(),
        "actions": actions,
    }))
}

pub fn rpc_index() -> Result<Value, String> {
    Ok(build_index_payload())
}

pub fn rpc_search(params: &Value, context: &RuntimeContext) -> Result<Value, String> {
    let query = search::parse_rpc_search_params(params)?;
    Ok(search::execute_search(&query, context))
}

pub fn rpc_suggest(params: &Value, context: &RuntimeContext) -> Result<Value, String> {
    let agent_id = params
        .get("agent_id")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .unwrap_or_else(history::current_agent_id);
    let limit = params
        .get("limit")
        .and_then(Value::as_u64)
        .map(|v| (v as usize).clamp(1, 20))
        .unwrap_or(8);
    Ok(suggest::suggest_next(context, &agent_id, limit))
}
