use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::agent_registry::search::compute_action_availability;
use crate::agent_registry::{
    RuntimeContext, build_headless_context, runtime_context_from_bridge,
};
use crate::editing_studio::{
    DesignStore, SkillSection, StudioStore, audio_skills_catalog, load_skill_catalogs,
    motion_skills_catalog, video_montage_skills_catalog, visual_research_skills_catalog,
    workflow_delivery_skills_catalog,
};
use crate::storage::Database;
use crate::ui_bridge::handlers::BridgeContext;

pub const VALID_DOMAINS: [&str; 10] = [
    "window", "studio", "timeline", "audio", "review", "browser", "drive", "scripts", "dossiers",
    "settings",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InspectDepth {
    Summary,
    Full,
}

impl InspectDepth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Summary => "summary",
            Self::Full => "full",
        }
    }
}

#[derive(Clone, Debug)]
pub struct InspectOptions {
    pub depth: InspectDepth,
    pub domains: Vec<String>,
}

impl Default for InspectOptions {
    fn default() -> Self {
        Self {
            depth: InspectDepth::Summary,
            domains: VALID_DOMAINS.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

impl InspectOptions {
    pub fn has_domain(&self, domain: &str) -> bool {
        self.domains.iter().any(|d| d == domain)
    }

    pub fn is_full(&self) -> bool {
        self.depth == InspectDepth::Full
    }
}

pub fn parse_inspect_options(
    depth: Option<&str>,
    domains: Option<&[String]>,
) -> Result<InspectOptions, String> {
    let parsed_depth = match depth.map(str::trim).filter(|s| !s.is_empty()) {
        None | Some("summary") => InspectDepth::Summary,
        Some("full") => InspectDepth::Full,
        Some(other) => {
            return Err(format!(
                "Profondeur invalide '{other}'. Valeurs valides : summary, full."
            ));
        }
    };

    let parsed_domains = if let Some(list) = domains {
        if list.is_empty() {
            VALID_DOMAINS.iter().map(|s| (*s).to_owned()).collect()
        } else {
            let mut seen = BTreeSet::new();
            let mut out = Vec::new();
            for raw in list {
                for part in raw.split(',') {
                    let dom = part.trim().to_ascii_lowercase();
                    if dom.is_empty() {
                        continue;
                    }
                    if !VALID_DOMAINS.contains(&dom.as_str()) {
                        return Err(format!(
                            "Domaine invalide '{dom}'. Valeurs valides : {}.",
                            VALID_DOMAINS.join(", ")
                        ));
                    }
                    if seen.insert(dom.clone()) {
                        out.push(dom);
                    }
                }
            }
            if out.is_empty() {
                VALID_DOMAINS.iter().map(|s| (*s).to_owned()).collect()
            } else {
                out
            }
        }
    } else {
        VALID_DOMAINS.iter().map(|s| (*s).to_owned()).collect()
    };

    Ok(InspectOptions {
        depth: parsed_depth,
        domains: parsed_domains,
    })
}

pub fn handle_ui_state_sync(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    if !params.is_object() {
        return Err((
            "invalid_params",
            "desktop.ui_state.sync attend un objet JSON.".to_owned(),
        ));
    }
    let serialized_len = serde_json::to_vec(params).map(|v| v.len()).unwrap_or(usize::MAX);
    if serialized_len > 64 * 1024 {
        return Err((
            "invalid_params",
            "Payload desktop.ui_state.sync supérieur à 64 Ko.".to_owned(),
        ));
    }
    *context
        .ui_live_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = params.clone();
    Ok(json!({ "ok": true }))
}

fn read_setting_or(db: &Database, key: &str, default_val: Value) -> Value {
    db.setting_value(key)
        .ok()
        .flatten()
        .unwrap_or(default_val)
}

pub fn handle_settings_show() -> Result<Value, (&'static str, String)> {
    let db = Database::open().map_err(|e| ("storage_error", e))?;
    let appearance = read_setting_or(&db, "ui_appearance", json!("dark"));
    let density = read_setting_or(&db, "ui_density", json!("standard"));
    let browser_restore_tabs = read_setting_or(&db, "sites_browser_restore_tabs_v1", json!(true));
    let compact_layout = read_setting_or(&db, "editing_studio_compact_layout", json!(false));
    let layout_prefs = db
        .setting_value(crate::layout::LAYOUT_SETTING_KEY)
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_value::<crate::layout::LayoutPreferences>(v).ok())
        .map(|p| p.normalized())
        .unwrap_or_default();
    let layout = serde_json::to_value(layout_prefs).unwrap_or_else(|_| json!({}));
    let activity_bar = read_setting_or(
        &db,
        "ui_v2_activity_bar_v1",
        json!({
            "position": "bottom",
            "activeDrawer": "studio",
            "hiddenDrawers": [],
            "showBadges": true,
        }),
    );
    let studio_view_overrides =
        read_setting_or(&db, "ui_v2_studio_view_visibility_v1", json!({}));

    let drive = match crate::google_drive::load_config(&db) {
        Ok(cfg) => {
            let det = crate::google_drive::detect_environment(&cfg);
            json!({
                "config": cfg,
                "detection": det,
            })
        }
        Err(err) => json!({ "error": err }),
    };

    Ok(json!({
        "schema_version": 1,
        "settings": {
            "appearance": appearance,
            "density": density,
            "browser_restore_tabs": browser_restore_tabs,
            "editing_studio_compact_layout": compact_layout,
        },
        "layout": layout,
        "activity_bar": activity_bar,
        "studio_view_overrides": studio_view_overrides,
        "drive": drive,
    }))
}

fn build_human_gates(ctx: &RuntimeContext, browser_snapshot: Option<&Value>) -> Vec<Value> {
    let mut gates = Vec::new();
    let browser_visible = browser_snapshot
        .and_then(|s| s.pointer("/flow/presentationPhase"))
        .and_then(Value::as_str)
        == Some("visible");

    gates.push(json!({
        "gate_id": "design_approval",
        "label": "Validation humaine du Design Board",
        "active": !ctx.design_approved,
        "reason": if ctx.design_approved {
            "Design Board approuvé"
        } else {
            "Le Design Board doit être validé avant la production vidéo"
        },
        "ui_action_required": "Approuver la planche Design dans l'interface UI v2 (Studio → Frame sélectionnée ; action humaine uniquement, jamais par CLI).",
    }));

    gates.push(json!({
        "gate_id": "capcut_draft_link",
        "label": "Liaison brouillon CapCut",
        "active": !ctx.linked_capcut_draft,
        "reason": if ctx.linked_capcut_draft {
            "Brouillon CapCut lié"
        } else {
            "Aucun brouillon CapCut lié au projet actif"
        },
        "ui_action_required": "Lier un brouillon CapCut dans le panneau Dossier ou Montage",
    }));

    gates.push(json!({
        "gate_id": "browser_human_login",
        "label": "Authentification / CAPTCHA navigateur CEF",
        "active": browser_visible && !ctx.browser_ready,
        "reason": if ctx.browser_ready {
            "Navigateur CEF prêt"
        } else {
            "Le navigateur CEF peut nécessiter une connexion ou validation humaine"
        },
        "ui_action_required": "Ouvrir l'onglet Navigateur et compléter l'action si demandée",
    }));

    gates
}

fn build_timeline_and_studio_blocks(
    project_id: &str,
    ui_live: &Value,
    render_status: Value,
    subrender_status: Value,
    silence_summary: Value,
    active_view: &str,
) -> (Value, Value, Value, Value) {
    let live_comp_id = ui_live
        .pointer("/timeline/composition_id")
        .and_then(Value::as_str)
        .map(str::to_owned);

    let mut compositions_summary = Vec::new();
    let mut active_comp_json = Value::Null;
    let mut active_tracks = Vec::new();
    let mut active_comp_id = live_comp_id.clone().unwrap_or_default();
    let mut text_clip_count = 0usize;

    if !project_id.trim().is_empty()
        && let Ok(store) = StudioStore::open()
        && let Ok(comps) = store.list_compositions(project_id)
    {
        let selected_idx = live_comp_id
            .as_deref()
            .and_then(|cid| comps.iter().position(|c| c.composition_id == cid))
            .unwrap_or(0);

        for (idx, comp) in comps.iter().enumerate() {
            let is_active = idx == selected_idx;
            let clip_count = comp.video_clips.len()
                + comp.image_clips.len()
                + comp.audio_clips.len()
                + comp.text_clips.len()
                + comp.graphic_clips.len()
                + comp.quiz_clips.len();
            compositions_summary.push(json!({
                "composition_id": comp.composition_id,
                "name": comp.name,
                "revision": comp.revision,
                "is_primary": idx == 0,
                "is_active": is_active,
                "duration_us": comp.duration_us(),
                "track_count": comp.tracks.len(),
                "clip_count": clip_count,
                "render_engine": comp.render_engine,
            }));
            if is_active {
                active_comp_id = comp.composition_id.clone();
                text_clip_count = comp.text_clips.len();
                active_comp_json = json!({
                    "composition_id": comp.composition_id,
                    "name": comp.name,
                    "revision": comp.revision,
                    "duration_us": comp.duration_us(),
                    "track_count": comp.tracks.len(),
                    "clip_count": clip_count,
                });
                for track in &comp.tracks {
                    active_tracks.push(json!({
                        "track_id": track.track_id,
                        "name": track.name,
                        "locked": track.locked,
                        "visible": track.visible,
                        "muted": track.muted,
                    }));
                }
            }
        }
    }

    let script_visuals = if !project_id.trim().is_empty() && !active_comp_id.is_empty() {
        StudioStore::open()
            .ok()
            .and_then(|store| {
                store
                    .load_script_visual_document_for_composition(project_id, Some(&active_comp_id))
                    .ok()
                    .flatten()
            })
            .map(|doc| {
                json!({
                    "exists": true,
                    "document_id": doc.document_id,
                    "revision": doc.revision,
                    "candidate_count": doc.candidates.len(),
                    "placement_count": doc.placements.len(),
                    "passage_count": doc.passages.len(),
                })
            })
            .unwrap_or_else(|| json!({ "exists": false }))
    } else {
        json!({ "exists": false })
    };

    let live_tl = ui_live.get("timeline").cloned().unwrap_or_else(|| json!({}));
    let timeline_block = json!({
        "composition_id": if active_comp_id.is_empty() { Value::Null } else { Value::String(active_comp_id.clone()) },
        "compositions": compositions_summary,
        "tracks": active_tracks,
        "playhead_us": live_tl.get("playhead_us").cloned().unwrap_or_else(|| json!(0)),
        "playing": live_tl.get("playing").cloned().unwrap_or(Value::Bool(false)),
        "playback_rate": live_tl.get("playback_rate").cloned().unwrap_or_else(|| json!(1.0)),
        "zoom_px_per_sec": live_tl.get("zoom_px_per_sec").cloned().unwrap_or(Value::Null),
        "scroll_left": live_tl.get("scroll_left").cloned().unwrap_or_else(|| json!(0)),
        "selected_clip_ids": live_tl.get("selected_clip_ids").cloned().unwrap_or_else(|| json!([])),
        "selected_track_id": live_tl.get("selected_track_id").cloned().unwrap_or(Value::Null),
        "snap_enabled": live_tl.get("snap_enabled").cloned().unwrap_or(Value::Bool(true)),
        "main_track_magnet_enabled": live_tl.get("main_track_magnet_enabled").cloned().unwrap_or(Value::Bool(false)),
        "tool_mode": live_tl.get("tool_mode").cloned().unwrap_or_else(|| json!("select")),
        "work_area": live_tl.get("work_area").cloned().unwrap_or(Value::Null),
        "can_undo": live_tl.get("can_undo").cloned().unwrap_or(Value::Bool(false)),
        "can_redo": live_tl.get("can_redo").cloned().unwrap_or(Value::Bool(false)),
        "loaded": live_tl.get("loaded").cloned().unwrap_or_else(|| json!(active_comp_json != Value::Null)),
        "loading": live_tl.get("loading").cloned().unwrap_or(Value::Bool(false)),
        "load_failed": live_tl.get("load_failed").cloned().unwrap_or(Value::Bool(false)),
        "dirty": live_tl.get("dirty").cloned().unwrap_or(Value::Bool(false)),
        "saving": live_tl.get("saving").cloned().unwrap_or(Value::Bool(false)),
        "media_import_pending": live_tl.get("media_import_pending").cloned().unwrap_or(Value::Bool(false)),
        "error": live_tl.get("error").cloned().unwrap_or(Value::Null),
    });

    let skills_counts = load_skill_catalogs()
        .ok()
        .map(|cat| {
            json!({
                "text_motion": cat.merge(SkillSection::TextMotion, motion_skills_catalog()).len(),
                "video_montage": cat.merge(SkillSection::VideoMontage, video_montage_skills_catalog()).len(),
                "audio": cat.merge(SkillSection::Audio, audio_skills_catalog()).len(),
                "visual_research": cat.merge(SkillSection::VisualResearch, visual_research_skills_catalog()).len(),
                "workflow_delivery": cat.merge(SkillSection::WorkflowDelivery, workflow_delivery_skills_catalog()).len(),
            })
        })
        .unwrap_or_else(|| json!({}));

    let capcut_caption = Database::open()
        .ok()
        .and_then(|db| {
            db.list_project_registry(false)
                .ok()
                .and_then(|rows| rows.into_iter().find(|r| r.project_id == project_id))
        })
        .map(|p| {
            json!({
                "linked_draft_id": p.draft_id,
                "link_status": p.link_status,
                "capcut_title": p.title,
                "text_clip_count": text_clip_count,
            })
        })
        .unwrap_or_else(|| json!({ "text_clip_count": text_clip_count }));

    let live_studio = ui_live.get("studio").cloned().unwrap_or_else(|| json!({}));
    let studio_block = json!({
        "active_view": active_view,
        "project_id": if project_id.is_empty() { Value::Null } else { Value::String(project_id.to_owned()) },
        "composition_id": if active_comp_id.is_empty() { Value::Null } else { Value::String(active_comp_id) },
        "composition_panel": live_studio.get("composition_panel").cloned().unwrap_or(Value::Null),
        "library_drawer_open": live_studio.get("library_drawer_open").cloned().unwrap_or(Value::Bool(false)),
        "library_tab": live_studio.get("library_tab").cloned().unwrap_or(Value::Null),
        "expanded_preview_open": live_studio.get("expanded_preview_open").cloned().unwrap_or(Value::Bool(false)),
        "timeline_sidebar": live_studio.get("timeline_sidebar").cloned().unwrap_or_else(|| json!({})),
        "modals_open": live_studio.get("modals_open").cloned().unwrap_or_else(|| json!({})),
        "composition_render": render_status,
        "subrender_preview": subrender_status,
        "composition_silence": silence_summary,
        "skills": skills_counts,
        "capcut_caption": capcut_caption,
        "comparison": live_studio.get("comparison").cloned().unwrap_or_else(|| json!({})),
        "script_visuals": script_visuals,
    });

    (active_comp_json, timeline_block, studio_block, json!({ "text_clip_count": text_clip_count }))
}

fn build_review_block(project_id: &str) -> Value {
    if project_id.trim().is_empty() {
        return json!({
            "design_review": { "exists": false },
            "video_review": { "renders_count": 0, "latest_render_id": null, "latest_version_id": null },
        });
    }
    let design_review = DesignStore::open()
        .ok()
        .and_then(|s| s.board(project_id).ok())
        .map(|board| {
            json!({
                "exists": true,
                "board_revision": board.revision,
                "approved": board.approved_revision.is_some(),
                "scene_count": board.scenes.len(),
                "open_comments_count": 0,
            })
        })
        .unwrap_or_else(|| json!({ "exists": false }));

    let video_review = StudioStore::open()
        .ok()
        .and_then(|s| s.list_renders(project_id, 0, 20).ok())
        .map(|renders| {
            let latest = renders.first();
            json!({
                "renders_count": renders.len(),
                "latest_render_id": latest.map(|r| r.render_id.clone()),
                "latest_version_id": latest.and_then(|r| r.latest_version.as_ref().map(|v| v.version_id.clone())),
            })
        })
        .unwrap_or_else(|| json!({ "renders_count": 0, "latest_render_id": null, "latest_version_id": null }));

    json!({
        "design_review": design_review,
        "video_review": video_review,
    })
}

fn build_drive_block(folder_id: &str, full: bool) -> Value {
    let Ok(db) = Database::open() else {
        return json!({ "error": "Database unavailable" });
    };
    let Ok(cfg) = crate::google_drive::load_config(&db) else {
        return json!({ "error": "Drive config unavailable" });
    };
    let det = crate::google_drive::detect_environment(&cfg);
    let mut out = json!({
        "config": cfg,
        "detection": det,
    });
    if full && !folder_id.trim().is_empty() {
        let project_state = crate::google_drive::load_project_state(&db, folder_id).ok();
        let proposals_count =
            crate::google_drive::editing_bridge::list_project_proposals_for_folder(folder_id)
                .map(|p| p.len())
                .unwrap_or(0);
        if let Some(obj) = out.as_object_mut() {
            obj.insert(
                "project_state".to_owned(),
                project_state
                    .and_then(|s| serde_json::to_value(s).ok())
                    .unwrap_or(Value::Null),
            );
            obj.insert("proposals_count".to_owned(), json!(proposals_count));
        }
    }
    out
}

fn build_dossiers_block(folder_id: &str) -> Value {
    if folder_id.trim().is_empty() {
        return json!({ "canonical_folder_id": null, "exists": false, "documents_present": [] });
    }
    let Ok(base) = crate::project_root::discover_canonical_project_root() else {
        return json!({ "canonical_folder_id": folder_id, "exists": false, "documents_present": [] });
    };
    let root = base.join(folder_id);
    let docs = ["Info.md", "plan.md", "Prompts.md", "users.md"];
    let present: Vec<&str> = docs
        .iter()
        .copied()
        .filter(|name| root.join(name).is_file())
        .collect();
    json!({
        "canonical_folder_id": folder_id,
        "exists": root.is_dir(),
        "documents_present": present,
    })
}

pub fn handle_desktop_inspect(
    params: &Value,
    context: &BridgeContext,
) -> Result<Value, (&'static str, String)> {
    let depth_arg = params.get("depth").and_then(Value::as_str);
    let domains_arg: Option<Vec<String>> = params
        .get("domains")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        });
    let options = parse_inspect_options(depth_arg, domains_arg.as_deref())
        .map_err(|err| ("invalid_params", err))?;

    let session = context
        .session
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let ui_live = context
        .ui_live_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let agent_runtime = context
        .agent_live_status
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let native_audio = context
        .native_audio
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .status_snapshot();
    let mut browser = context
        .browser_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot
        .clone();
    if let Some(browser_obj) = browser.as_object_mut() {
        let cef_lifecycle = context
            .cef_lifecycle
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        browser_obj.insert("cefLifecycle".to_owned(), cef_lifecycle);
    }
    let hyperframes = context
        .hyperframes_state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .snapshot
        .clone();

    let render_status = context
        .render_controller
        .cached_status_snapshot(&session.active_project_id);
    let subrender_status = context
        .render_controller
        .subrender_snapshot(&session.active_project_id);
    let silence_summary = context
        .silence_jobs
        .latest_summary_for_project(&session.active_project_id);

    let (active_composition, timeline_block, studio_block, _) = build_timeline_and_studio_blocks(
        &session.active_project_id,
        &ui_live,
        render_status,
        subrender_status,
        silence_summary,
        &session.active_studio_view,
    );

    let script_bridge_started = context
        .script_bridge
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some();

    let runtime_ctx = runtime_context_from_bridge(context, None);
    let human_gates = build_human_gates(&runtime_ctx, Some(&browser));
    let max_actions = if options.is_full() { 100 } else { 25 };
    let (available_actions, blocked_actions) = compute_action_availability(&runtime_ctx, max_actions);

    let mut payload = json!({
        "schema_version": 1,
        "protocol": "track-content-desktop-inspect.v1",
        "running": true,
        "depth": options.depth.as_str(),
        "domains": options.domains,
        "ui_host": "ui_v2_tao",
        "pid": std::process::id(),
        "bridge_port": context.bridge_port,
        "active_screen": session.active_screen,
        "active_studio_view": session.active_studio_view,
        "active_project": {
            "project_id": session.active_project_id,
            "folder_id": session.active_folder_id,
            "title": session.active_project_title,
            "draft_id": session.active_draft_id,
        },
        "active_composition": active_composition,
        "agent_runtime": agent_runtime,
        "native_audio": native_audio,
        "browser": browser,
        "hyperframes": hyperframes,
        "human_gates": human_gates,
        "runtime_context": runtime_ctx,
        "available_actions": available_actions,
        "blocked_actions": blocked_actions,
    });

    let obj = payload.as_object_mut().expect("object");
    if options.has_domain("window") {
        let synced = ui_live.as_object().is_some_and(|m| !m.is_empty());
        obj.insert(
            "window".to_owned(),
            inspect_heartbeat::build_window_block(&ui_live, synced),
        );
    }
    if options.has_domain("timeline") {
        obj.insert("timeline".to_owned(), timeline_block);
    }
    if options.has_domain("studio") {
        obj.insert("studio".to_owned(), studio_block);
    }
    if options.has_domain("audio") {
        let na = obj["native_audio"].clone();
        obj.insert(
            "audio".to_owned(),
            inspect_heartbeat::build_audio_block(&session.active_project_id, na),
        );
    }
    if options.has_domain("review") {
        obj.insert("review".to_owned(), build_review_block(&session.active_project_id));
    }
    if options.has_domain("drive") {
        obj.insert(
            "drive".to_owned(),
            build_drive_block(&session.active_folder_id, options.is_full()),
        );
    }
    if options.has_domain("scripts") {
        obj.insert(
            "scripts".to_owned(),
            inspect_heartbeat::build_scripts_block(script_bridge_started, options.is_full()),
        );
    }
    if options.has_domain("dossiers") && options.is_full() {
        obj.insert(
            "dossiers".to_owned(),
            build_dossiers_block(&session.active_folder_id),
        );
    }
    if options.has_domain("settings") {
        obj.insert(
            "settings".to_owned(),
            handle_settings_show().unwrap_or_else(|_| json!({})),
        );
    }

    Ok(payload)
}

pub fn build_headless_inspect(options: &InspectOptions) -> Result<Value, String> {
    let runtime_ctx = build_headless_context(None);
    let pid = runtime_ctx.active_project_id.clone().unwrap_or_default();
    let mut folder_id = String::new();
    let mut title = String::new();
    let mut draft_id = String::new();
    if !pid.is_empty()
        && let Ok(db) = Database::open()
        && let Ok(rows) = db.list_project_registry(false)
        && let Some(p) = rows.into_iter().find(|r| r.project_id == pid)
    {
        folder_id = p.folder_id;
        title = p.title;
        draft_id = p.draft_id.unwrap_or_default();
    }

    let (active_composition, timeline_block, studio_block, _) = build_timeline_and_studio_blocks(
        &pid,
        &json!({}),
        json!({ "running": false }),
        json!({ "pending": false, "active": false, "asset": null }),
        json!({ "running": false, "status": "idle" }),
        "montage_video",
    );

    let human_gates = build_human_gates(&runtime_ctx, None);
    let max_actions = if options.is_full() { 100 } else { 25 };
    let (available_actions, blocked_actions) = compute_action_availability(&runtime_ctx, max_actions);

    let mut payload = json!({
        "schema_version": 1,
        "protocol": "track-content-desktop-inspect.v1",
        "running": false,
        "depth": options.depth.as_str(),
        "domains": options.domains,
        "ui_host": "headless",
        "pid": null,
        "bridge_port": null,
        "active_screen": null,
        "active_studio_view": null,
        "active_project": {
            "project_id": pid,
            "folder_id": folder_id,
            "title": title,
            "draft_id": draft_id,
        },
        "active_composition": active_composition,
        "agent_runtime": {},
        "native_audio": {},
        "browser": {
            "cefLifecycle": crate::ui_v2::cef_idle_reaper::CefIdleReaper::default().snapshot_json(),
        },
        "hyperframes": {},
        "human_gates": human_gates,
        "runtime_context": runtime_ctx,
        "available_actions": available_actions,
        "blocked_actions": blocked_actions,
    });

    let obj = payload.as_object_mut().expect("object");
    if options.has_domain("window") {
        obj.insert(
            "window".to_owned(),
            inspect_heartbeat::build_window_block(&json!({}), false),
        );
    }
    if options.has_domain("timeline") {
        obj.insert("timeline".to_owned(), timeline_block);
    }
    if options.has_domain("studio") {
        obj.insert("studio".to_owned(), studio_block);
    }
    if options.has_domain("audio") {
        obj.insert(
            "audio".to_owned(),
            inspect_heartbeat::build_audio_block(&pid, json!({})),
        );
    }
    if options.has_domain("review") {
        obj.insert("review".to_owned(), build_review_block(&pid));
    }
    if options.has_domain("drive") {
        obj.insert("drive".to_owned(), build_drive_block(&folder_id, options.is_full()));
    }
    if options.has_domain("scripts") {
        obj.insert(
            "scripts".to_owned(),
            inspect_heartbeat::build_scripts_block(false, options.is_full()),
        );
    }
    if options.has_domain("dossiers") && options.is_full() {
        obj.insert("dossiers".to_owned(), build_dossiers_block(&folder_id));
    }
    if options.has_domain("settings") {
        obj.insert(
            "settings".to_owned(),
            handle_settings_show().unwrap_or_else(|_| json!({})),
        );
    }

    Ok(payload)
}


#[path = "inspect_heartbeat.rs"]
mod inspect_heartbeat;
pub use inspect_heartbeat::build_live_heartbeat_state;

pub(crate) use self::inspect_heartbeat::handle_settings_update_cli;

#[cfg(test)]
#[path = "inspect_tests.rs"]
mod tests;
