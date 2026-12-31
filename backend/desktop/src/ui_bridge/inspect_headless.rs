use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::agent_registry::search::compute_action_availability;
use crate::agent_registry::{RuntimeContext, runtime_context_from_status_json};
use crate::editing_studio::{
    Composition, DesignStore, SkillSection, StudioStore, audio_skills_catalog,
    load_skill_catalogs, motion_skills_catalog, video_montage_skills_catalog,
    visual_research_skills_catalog, workflow_delivery_skills_catalog,
};
use crate::storage::Database;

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

fn read_setting_or(db: &Database, key: &str, default_val: Value) -> Value {
    db.setting_value(key)
        .ok()
        .flatten()
        .unwrap_or(default_val)
}

fn build_settings_payload_with_drive(db: &Database, cached_drive: Option<&Value>) -> Value {
    let appearance = read_setting_or(db, "ui_appearance", json!("dark"));
    let density = read_setting_or(db, "ui_density", json!("standard"));
    let browser_restore_tabs = read_setting_or(db, "sites_browser_restore_tabs_v1", json!(true));
    let compact_layout = read_setting_or(db, "editing_studio_compact_layout", json!(false));
    let layout_prefs = db
        .setting_value(crate::layout::LAYOUT_SETTING_KEY)
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_value::<crate::layout::LayoutPreferences>(v).ok())
        .map(|p| p.normalized())
        .unwrap_or_default();
    let layout = serde_json::to_value(layout_prefs).unwrap_or_else(|_| json!({}));
    let activity_bar = read_setting_or(
        db,
        "ui_v2_activity_bar_v1",
        json!({
            "position": "bottom",
            "activeDrawer": "studio",
            "hiddenDrawers": [],
            "showBadges": true,
        }),
    );
    let studio_view_overrides =
        read_setting_or(db, "ui_v2_studio_view_visibility_v1", json!({}));

    let drive = match cached_drive {
        Some(val) => val.clone(),
        None => match crate::google_drive::load_config(db) {
            Ok(cfg) => {
                let det = crate::google_drive::detect_environment(&cfg);
                json!({
                    "config": cfg,
                    "detection": det,
                })
            }
            Err(err) => json!({ "error": err }),
        },
    };

    json!({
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
    })
}

pub fn handle_settings_show() -> Result<Value, (&'static str, String)> {
    let db = Database::open().map_err(|e| ("storage_error", e))?;
    Ok(build_settings_payload_with_drive(&db, None))
}

pub fn build_human_gates(ctx: &RuntimeContext, browser_snapshot: Option<&Value>) -> Vec<Value> {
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

#[allow(clippy::too_many_arguments)]
fn build_timeline_and_studio_blocks_with_shared(
    project_id: &str,
    ui_live: &Value,
    render_status: Value,
    subrender_status: Value,
    silence_summary: Value,
    active_view: &str,
    shared_studio: Option<&StudioStore>,
    comps: &[Composition],
    capcut_base: Option<&Value>,
    include_studio_details: bool,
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

    if !comps.is_empty() {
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

    let script_visuals = if include_studio_details
        && !project_id.trim().is_empty()
        && !active_comp_id.is_empty()
    {
        shared_studio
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

    let skills_counts = if include_studio_details {
        load_skill_catalogs()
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
            .unwrap_or_else(|| json!({}))
    } else {
        json!({})
    };

    let mut capcut_caption = capcut_base
        .cloned()
        .unwrap_or_else(|| json!({}));
    if let Some(obj) = capcut_caption.as_object_mut() {
        obj.insert("text_clip_count".to_owned(), json!(text_clip_count));
    }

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

pub fn build_timeline_and_studio_blocks(
    project_id: &str,
    ui_live: &Value,
    render_status: Value,
    subrender_status: Value,
    silence_summary: Value,
    active_view: &str,
) -> (Value, Value, Value, Value) {
    let shared_studio = if !project_id.trim().is_empty() {
        StudioStore::open().ok()
    } else {
        None
    };
    let comps = shared_studio
        .as_ref()
        .and_then(|store| store.list_compositions(project_id).ok())
        .unwrap_or_default();
    let capcut_base = if !project_id.trim().is_empty() {
        Database::open()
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
                })
            })
    } else {
        None
    };
    build_timeline_and_studio_blocks_with_shared(
        project_id,
        ui_live,
        render_status,
        subrender_status,
        silence_summary,
        active_view,
        shared_studio.as_ref(),
        &comps,
        capcut_base.as_ref(),
        true,
    )
}

fn load_design_review_summary(project_id: &str) -> (bool, Value) {
    if project_id.trim().is_empty() {
        return (false, json!({ "exists": false }));
    }
    DesignStore::open()
        .ok()
        .and_then(|s| s.board(project_id).ok())
        .map(|board| {
            let approved = board.approved_revision.is_some();
            (
                approved,
                json!({
                    "exists": true,
                    "board_revision": board.revision,
                    "approved": approved,
                    "scene_count": board.scenes.len(),
                    "open_comments_count": 0,
                }),
            )
        })
        .unwrap_or_else(|| (false, json!({ "exists": false })))
}

fn build_review_block_with_store(
    project_id: &str,
    shared_studio: Option<&StudioStore>,
    cached_design_review: Option<Value>,
) -> Value {
    if project_id.trim().is_empty() {
        return json!({
            "design_review": { "exists": false },
            "video_review": { "renders_count": 0, "latest_render_id": null, "latest_version_id": null },
        });
    }
    let design_review = cached_design_review.unwrap_or_else(|| load_design_review_summary(project_id).1);

    let video_review = shared_studio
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

pub fn build_review_block(project_id: &str) -> Value {
    let store = if !project_id.trim().is_empty() {
        StudioStore::open().ok()
    } else {
        None
    };
    build_review_block_with_store(project_id, store.as_ref(), None)
}

fn load_drive_summary(db: Option<&Database>) -> (bool, Value, Value) {
    let Some(db) = db else {
        return (
            false,
            json!({ "error": "Database unavailable" }),
            json!({ "error": "Database unavailable" }),
        );
    };
    match crate::google_drive::load_config(db) {
        Ok(cfg) => {
            let det = crate::google_drive::detect_environment(&cfg);
            let configured = det.api_v3_token_present || det.configured_root_accessible;
            let val = json!({
                "config": cfg,
                "detection": det,
            });
            (configured, val.clone(), val)
        }
        Err(err) => (
            false,
            json!({ "error": "Drive config unavailable" }),
            json!({ "error": err }),
        ),
    }
}

fn append_drive_full_details(out: &mut Value, db: Option<&Database>, folder_id: &str) {
    if folder_id.trim().is_empty() {
        return;
    }
    let Some(db) = db else {
        return;
    };
    let project_state = crate::google_drive::load_project_state(db, folder_id).ok();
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

pub fn build_drive_block(folder_id: &str, full: bool) -> Value {
    let db = Database::open().ok();
    let (_, mut out, _) = load_drive_summary(db.as_ref());
    if full && out.get("error").is_none() {
        append_drive_full_details(&mut out, db.as_ref(), folder_id);
    }
    out
}

pub fn build_dossiers_block(folder_id: &str) -> Value {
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

fn build_window_block_with_db(ui_live: &Value, synced: bool, db: Option<&Database>) -> Value {
    let mut prefs = ui_live
        .get("shell_preferences")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(db) = db {
        for (k, db_key, def) in [
            ("appearance", "ui_appearance", json!("dark")),
            ("density", "ui_density", json!("standard")),
            ("browser_restore_tabs", "sites_browser_restore_tabs_v1", json!(true)),
            ("editing_studio_compact_layout", "editing_studio_compact_layout", json!(false)),
        ] {
            prefs.entry(k).or_insert_with(|| {
                db.setting_value(db_key).ok().flatten().unwrap_or(def)
            });
        }
    }
    json!({
        "shell_preferences": Value::Object(prefs),
        "work_panel": ui_live.get("work_panel").cloned().unwrap_or_else(|| json!({})),
        "ui_state_synced": synced,
    })
}

pub fn build_window_block(ui_live: &Value, synced: bool) -> Value {
    let db = Database::open().ok();
    build_window_block_with_db(ui_live, synced, db.as_ref())
}

fn build_audio_block_with_comps(
    project_id: &str,
    comps: &[Composition],
    native_audio: Value,
) -> Value {
    let (audio_clips_count, buses_count) = if let Some(comp) = comps.first() {
        (
            comp.audio_clips.len(),
            serde_json::to_value(comp.text_audio.buses)
                .ok()
                .and_then(|v| v.as_object().map(|m| m.len()))
                .unwrap_or(4),
        )
    } else {
        (0, 0)
    };
    let project_results_count = if !project_id.trim().is_empty() {
        crate::editing_studio::load_project_audio_results(project_id)
            .map(|v| v.len())
            .unwrap_or(0)
    } else {
        0
    };
    json!({
        "native_audio": native_audio,
        "buses_count": buses_count,
        "audio_clips_count": audio_clips_count,
        "project_results_count": project_results_count,
    })
}

pub fn build_audio_block(project_id: &str, native_audio: Value) -> Value {
    let comps = if !project_id.trim().is_empty() {
        StudioStore::open()
            .ok()
            .and_then(|store| store.list_compositions(project_id).ok())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    build_audio_block_with_comps(project_id, &comps, native_audio)
}

pub fn build_scripts_block(script_bridge_started: bool, full: bool) -> Value {
    let mut out = json!({ "script_bridge_started": script_bridge_started });
    if full
        && let Ok(root) = crate::desktop_data::root()
        && let Ok(entries) = std::fs::read_dir(root.join("agent-script-runs"))
    {
        let count = entries
            .flatten()
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("json"))
            .count();
        if let Some(obj) = out.as_object_mut() {
            obj.insert("recent_runs_count".to_owned(), json!(count));
        }
    }
    out
}

pub fn handle_settings_update_cli(args: &[String]) -> Result<serde_json::Value, String> {
    if args.is_empty() {
        return Err(
            "Usage: settings update [--appearance light|dark|auto] [--density standard|compact] [--browser-restore-tabs true|false] [--compact-layout true|false]"
                .to_owned(),
        );
    }
    let mut appearance: Option<String> = None;
    let mut density: Option<String> = None;
    let mut browser_restore_tabs: Option<bool> = None;
    let mut compact_layout: Option<bool> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--appearance" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --appearance")?;
                match v.as_str() {
                    "light" | "dark" | "auto" => appearance = Some(v.clone()),
                    _ => return Err(format!("Apparence invalide: {v} (attendu: light|dark|auto)")),
                }
                i += 2;
            }
            "--density" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --density")?;
                match v.as_str() {
                    "standard" | "compact" => density = Some(v.clone()),
                    _ => return Err(format!("Densité invalide: {v} (attendu: standard|compact)")),
                }
                i += 2;
            }
            "--browser-restore-tabs" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --browser-restore-tabs")?;
                let parsed = v.parse::<bool>().map_err(|_| format!("Booléen invalide: {v}"))?;
                browser_restore_tabs = Some(parsed);
                i += 2;
            }
            "--compact-layout" => {
                let v = args.get(i + 1).ok_or("Valeur manquante pour --compact-layout")?;
                let parsed = v.parse::<bool>().map_err(|_| format!("Booléen invalide: {v}"))?;
                compact_layout = Some(parsed);
                i += 2;
            }
            other => return Err(format!("Option inconnue pour settings update: {other}")),
        }
    }

    let mut database = Database::open()?;
    if let Some(ref v) = appearance {
        database.set_setting_text("ui_appearance", v)?;
    }
    if let Some(ref v) = density {
        database.set_setting_text("ui_density", v)?;
    }
    if let Some(v) = browser_restore_tabs {
        database.set_setting_value("sites_browser_restore_tabs_v1", &serde_json::json!(v))?;
    }
    if let Some(v) = compact_layout {
        database.set_setting_value("editing_studio_compact_layout", &serde_json::json!(v))?;
    }

    let updated = build_settings_payload_with_drive(&database, None);
    crate::ui_bridge::cli_notify::notify_event(
        "app.refresh_requested",
        serde_json::json!({ "source": "cli" }),
    );
    Ok(updated)
}

pub fn build_headless_inspect(options: &InspectOptions) -> Result<Value, String> {
    build_headless_inspect_with_status(options, None)
}

/// Assemblage headless en passe unique : 1 connexion `Database`, 1 `StudioStore`,
/// 1 `list_compositions`, 1 `DesignStore::board` et 1 seul `google_drive::detect_environment`.
pub fn build_headless_inspect_with_status(
    options: &InspectOptions,
    store_status: Option<&Value>,
) -> Result<Value, String> {
    let fallback_status;
    let status = match store_status {
        Some(existing) => existing,
        None => {
            fallback_status = crate::agent_runtime::store::Store::open()
                .ok()
                .and_then(|store| store.status().ok())
                .unwrap_or_else(|| json!({}));
            &fallback_status
        }
    };

    let mut runtime_ctx = runtime_context_from_status_json(status, None);
    let shared_db = Database::open().ok();
    if runtime_ctx.active_project_id.is_none()
        && let Some(db) = shared_db.as_ref()
        && let Ok(Some(pid_val)) = db.setting_value("active_project_id")
        && let Some(saved_pid) = pid_val.as_str()
        && !saved_pid.trim().is_empty()
    {
        runtime_ctx.active_project_id = Some(saved_pid.to_owned());
    }

    let pid = runtime_ctx.active_project_id.clone().unwrap_or_default();
    let mut folder_id = String::new();
    let mut title = String::new();
    let mut draft_id = String::new();
    let mut capcut_base: Option<Value> = None;
    if !pid.is_empty()
        && let Some(db) = shared_db.as_ref()
    {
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
        if let Some(p) = active_hit.or(archived_hit) {
            runtime_ctx.linked_capcut_draft = p
                .draft_id
                .as_deref()
                .is_some_and(|d| !d.trim().is_empty());
            folder_id = p.folder_id;
            title = p.title.clone();
            draft_id = p.draft_id.clone().unwrap_or_default();
            capcut_base = Some(json!({
                "linked_draft_id": p.draft_id,
                "link_status": p.link_status,
                "capcut_title": p.title,
            }));
        }
    }

    let shared_studio = if !pid.is_empty() {
        StudioStore::open().ok()
    } else {
        None
    };
    let comps = shared_studio
        .as_ref()
        .and_then(|store| store.list_compositions(&pid).ok())
        .unwrap_or_default();
    if !comps.is_empty() {
        runtime_ctx.has_composition = true;
        let selected = runtime_ctx
            .active_composition_id
            .as_deref()
            .and_then(|cid| comps.iter().find(|c| c.composition_id == cid))
            .or_else(|| comps.first());
        if let Some(comp) = selected {
            runtime_ctx.active_composition_id = Some(comp.composition_id.clone());
            runtime_ctx.active_composition_revision = Some(comp.revision.to_string());
        }
    }

    let (design_approved, design_review_json) = load_design_review_summary(&pid);
    runtime_ctx.design_approved = design_approved;

    let (drive_configured, mut drive_block_json, settings_drive_json) =
        load_drive_summary(shared_db.as_ref());
    runtime_ctx.drive_configured = drive_configured;

    let (active_composition, timeline_block, studio_block, _) =
        build_timeline_and_studio_blocks_with_shared(
            &pid,
            &json!({}),
            json!({ "running": false }),
            json!({ "pending": false, "active": false, "asset": null }),
            json!({ "running": false, "status": "idle" }),
            "montage_video",
            shared_studio.as_ref(),
            &comps,
            capcut_base.as_ref(),
            options.has_domain("studio"),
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
        "hyperframes": { "removed": true, "mode": "native_option_a" },
        "human_gates": human_gates,
        "runtime_context": runtime_ctx,
        "available_actions": available_actions,
        "blocked_actions": blocked_actions,
    });

    let obj = payload.as_object_mut().expect("object");
    if options.has_domain("window") {
        obj.insert(
            "window".to_owned(),
            build_window_block_with_db(&json!({}), false, shared_db.as_ref()),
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
            build_audio_block_with_comps(&pid, &comps, json!({})),
        );
    }
    if options.has_domain("review") {
        obj.insert(
            "review".to_owned(),
            build_review_block_with_store(&pid, shared_studio.as_ref(), Some(design_review_json)),
        );
    }
    if options.has_domain("drive") {
        if options.is_full() && drive_block_json.get("error").is_none() {
            append_drive_full_details(&mut drive_block_json, shared_db.as_ref(), &folder_id);
        }
        obj.insert("drive".to_owned(), drive_block_json);
    }
    if options.has_domain("scripts") {
        obj.insert("scripts".to_owned(), build_scripts_block(false, options.is_full()));
    }
    if options.has_domain("dossiers") && options.is_full() {
        obj.insert("dossiers".to_owned(), build_dossiers_block(&folder_id));
    }
    if options.has_domain("settings") {
        obj.insert(
            "settings".to_owned(),
            shared_db
                .as_ref()
                .map(|db| build_settings_payload_with_drive(db, Some(&settings_drive_json)))
                .unwrap_or_else(|| json!({})),
        );
    }

    Ok(payload)
}
