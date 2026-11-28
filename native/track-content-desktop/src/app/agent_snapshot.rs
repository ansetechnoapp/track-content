//! Nested `desktop status` sections kept out of the root snapshot builder.
//!
//! Each helper is read-only and derives its values from live UI state only;
//! none of them mutates a workspace, starts a scan or opens a panel.

use super::app_state::EditingStudioView;
use super::TrackContentApp;
use serde_json::{Value, json};

/// Stable studio-view keys shared with the `studio.view` field.
fn studio_view_key(view: EditingStudioView) -> &'static str {
    match view {
        EditingStudioView::MontageVideo => "montage_video",
        EditingStudioView::ReferenceComparison => "comparison",
        EditingStudioView::FrameReview => "frame",
        EditingStudioView::VideoReview => "video",
        EditingStudioView::Timeline => "timeline",
        EditingStudioView::TextAudioWorkshop => "text_audio_workbench",
        EditingStudioView::AudioWorkshop => "audio_workbench",
        EditingStudioView::ScriptVisuals => "script_visuals",
        EditingStudioView::Rhythm => "rhythm",
        EditingStudioView::CodeArtefacts => "code_artefacts",
    }
}

fn render_engine_key(engine: crate::editing_studio::CompositionRenderEngine) -> &'static str {
    match engine {
        crate::editing_studio::CompositionRenderEngine::PixiWebcodecs => "pixi_webcodecs",
        crate::editing_studio::CompositionRenderEngine::Hyperframes => "hyperframes",
    }
}

fn panel_tab_key(tab: crate::work_panel::Tab) -> &'static str {
    match tab {
        crate::work_panel::Tab::Home => "home",
        crate::work_panel::Tab::Agents => "agents",
        crate::work_panel::Tab::Terminal => "terminal",
        crate::work_panel::Tab::Journal => "journal",
        crate::work_panel::Tab::Ports => "ports",
        crate::work_panel::Tab::Browser => "browser",
        crate::work_panel::Tab::ArtifactPreview => "artifact-preview",
        crate::work_panel::Tab::MediaViewer => "media-viewer",
        crate::work_panel::Tab::Dossier => "dossier",
    }
}

pub(super) fn shell_preferences_state(app: &TrackContentApp) -> Value {
    json!({
        "ui_density": app.shell.ui_density.setting_value(),
        "ui_appearance": app.shell.ui_appearance.setting_value(),
        "browser_restore_tabs": app.shell.browser_restore_tabs,
        "project_panel_open": app.shell.project_panel_open,
        "editing_studio_compact_layout": app.shell.editing_studio_compact_layout,
        "editing_studio_compact_layout_override": app
            .shell
            .layout_preferences
            .editing_studio_compact_layout,
        "panel_visible": app.shell.layout_preferences.panel_visible,
        "panel_dock": match app.shell.layout_preferences.panel_dock {
            crate::layout::DockPosition::Right => "right",
            crate::layout::DockPosition::Bottom => "bottom",
        },
        "panel_open_tabs": app.workspaces
            .panel
            .open_tabs
            .iter()
            .copied()
            .map(panel_tab_key)
            .collect::<Vec<_>>(),
        "panel_expanded": app.workspaces.panel.expanded,
    })
}

pub(super) fn timeline_state(editor: &crate::editing_studio::CompositionEditorState) -> Value {
    let compositions = editor
        .compositions
        .iter()
        .enumerate()
        .map(|(index, composition)| {
            json!({
                "composition_id": composition.composition_id,
                "name": composition.name,
                "revision": composition.revision,
                "is_primary": index == 0,
                "is_active": editor
                    .active
                    .as_ref()
                    .is_some_and(|active| active.composition_id == composition.composition_id),
                "duration_us": composition.duration_us(),
                "render_engine": render_engine_key(composition.render_engine),
            })
        })
        .collect::<Vec<_>>();
    let mut selected_clip_ids = editor.selected_clip_ids.iter().cloned().collect::<Vec<_>>();
    selected_clip_ids.sort();
    let active = editor.active.as_ref();
    let tracks = active
        .map(|composition| {
            composition
                .tracks
                .iter()
                .map(|track| {
                    json!({
                        "track_id": track.track_id,
                        "name": track.name,
                        "locked": track.locked,
                        "visible": track.visible,
                        "muted": track.muted,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let work_area = editor.work_area.as_ref().map(|area| {
        json!({
            "in_us": area.in_us,
            "out_us": area.out_us,
            "duration_us": area.duration_us(),
            "track_ids": area.track_ids,
        })
    });

    json!({
        "compositions": compositions,
        "selected_clip_ids": selected_clip_ids,
        "selected_track_id": editor.selected_track_id,
        "tracks": tracks,
        "work_area": work_area,
        "loaded": editor.loaded(),
        "loading": editor.loading,
        "load_failed": editor.load_failed,
        "dirty": editor.dirty,
        "saving": editor.saving,
        "media_import_pending": editor.media_import_pending(),
        "snap_enabled": editor.snap_enabled(),
        "main_track_magnet_enabled": editor.main_track_magnet_enabled(),
        "can_undo": editor.can_undo(),
        "can_redo": editor.can_redo(),
        "recording_active": editor.recording_active(),
        "error": editor.error,
        "notice": editor.notice,
    })
}

pub(super) fn studio_state(app: &TrackContentApp) -> Value {
    let editor_ui = &app.workspaces.editing_studio_ui;
    let workspace = &app.workspaces.editing_studio;
    let (broll_error, broll_notice) = editor_ui.broll_assembly.agent_feedback();
    let (recap_error, recap_notice) = editor_ui.recap.agent_feedback();
    let visible_views = super::editing_studio_editor_ui::visible_studio_views(workspace, editor_ui)
        .into_iter()
        .map(studio_view_key)
        .collect::<Vec<_>>();
    let view_visibility_overrides = editor_ui
        .studio_view_visibility_overrides
        .get(&workspace.project_id)
        .map(|overrides| {
            overrides
                .iter()
                .map(|(view, visible)| (studio_view_key(*view).to_owned(), json!(visible)))
                .collect::<serde_json::Map<String, Value>>()
        })
        .unwrap_or_default();

    json!({
        "composition_panel": format!("{:?}", editor_ui.composition_panel).to_lowercase(),
        "timeline_sidebar": {
            "workspace_panel_open": editor_ui.timeline_workspace_panel_open,
            "inspector_panel_open": editor_ui.timeline_inspector_panel_open,
        },
        "rhythm_tool": format!("{:?}", editor_ui.rhythm_tool).to_lowercase(),
        "visible_views": visible_views,
        "view_visibility_overrides": view_visibility_overrides,
        "modals_open": {
            "project_creation": app.project_catalog.creation_open,
            "chronology_rename": workspace.composition.chronology_rename_target.is_some(),
            "track_rename": workspace.composition.track_rename_target.is_some(),
            "skill_manager": editor_ui.skill_manager_modal.is_some(),
            "recap_generator": editor_ui.recap.open,
            "audio_voice_generator": editor_ui.audio_voice_generator.open,
        },
        "audio_tts": audio_tts_state(editor_ui),
        "audio_gemini": audio_gemini_state(editor_ui),
        "project_audio_results": project_audio_results_state(editor_ui),
        "skills": skills_state(editor_ui),
        "capcut_caption": capcut_caption_state(editor_ui),
        "composition_render": composition_render_state(workspace),
        "subrender_preview": subrender_preview_state(workspace),
        "composition_silence": composition_silence_state(
            &workspace.composition_silence,
            &workspace.composition,
            &workspace.project_id,
        ),
        "composition_speech": composition_speech_state(
            &workspace.composition_speech,
            &workspace.composition,
            &workspace.project_id,
        ),
        "comparison": comparison_state(
            workspace,
            editor_ui.reference_comparison.mute_montage_on_example_audio,
        ),
        "video_review": video_review_state(workspace),
        "design_review": design_review_state(workspace),
        "video_capture": video_capture_state(workspace),
        "local_feedback": {
            "design": {"error": workspace.design.error, "notice": Value::Null},
            "broll_assembly": {"error": broll_error, "notice": broll_notice},
            "recap": {"error": recap_error, "notice": recap_notice},
            "code_artefacts": {
                "error": editor_ui.code_artefacts.error,
                "notice": editor_ui.code_artefacts.notice,
            },
            "script_visuals": {
                "error": editor_ui.script_visuals.error,
                "notice": editor_ui.script_visuals.notice,
            },
        },
    })
}

/// Read-only Google Gemini voice panel: no request is launched here.
fn audio_gemini_state(editor: &super::app_state::EditingStudioUiState) -> Value {
    let state = &editor.gemini_voiceover;
    json!({
        "open": editor.audio_voice_generator.open
            && editor.audio_voice_generator.provider
                == super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::Gemini,
        "status": format!("{:?}", state.status).to_lowercase(),
        "phase": format!("{:?}", state.phase).to_lowercase(),
        "project_id": if state.project_id.is_empty() { None } else { Some(&state.project_id) },
        "composition_id": if state.composition_id.is_empty() { None } else { Some(&state.composition_id) },
        "voice": state.voice,
        "model": state.model,
        "style": state.style,
        "max_chars_per_chunk": state.max_chars_per_chunk,
        "test_approved": editor.gemini_voiceover_ui.test_is_approved(),
        "narration_approved": editor.gemini_voiceover_ui.narration_is_approved(),
        "result_purpose": state.result_purpose.map(|purpose| match purpose {
            super::editing_studio_ui::gemini_voiceover_bridge::GeminiVoiceoverPurpose::Test => "audition",
            super::editing_studio_ui::gemini_voiceover_bridge::GeminiVoiceoverPurpose::Narration => "narration",
        }),
        "result_path": state.result_path.as_ref().map(|path| path.display().to_string()),
        "dry_run_chunks": state.dry_run_chunks,
        "error": state.error,
        "notice": state.notice,
    })
}

/// Read-only list of the project audio renders awaiting a Studio review.
fn project_audio_results_state(editor: &super::app_state::EditingStudioUiState) -> Value {
    let state = &editor.project_audio_results;
    json!({
        "loading": state.loading,
        "error": state.error,
        "count": state.results.len(),
        "items": state.results.iter().take(50).map(|result| json!({
            "request_id": result.request_id,
            "review_status": result.review_status,
            "review_composition_id": result.review_composition_id,
            "provider": result.engine,
            "audio_path": result.audio_absolute_path.display().to_string(),
            "duration_seconds": result.audio.duration_seconds,
        })).collect::<Vec<_>>(),
    })
}

fn skills_state(editor: &super::app_state::EditingStudioUiState) -> Value {
    let catalogs = &editor.skill_catalogs;
    let custom_count = |section| {
        catalogs.section(section).custom.len() + catalogs.section(section).overrides.len()
    };
    json!({
        "loaded": editor.skill_catalogs_loaded,
        "error": editor.skill_catalogs_load_error,
        "text_motion_deleted": editor.text_motion_skills_deleted,
        "video_montage_deleted": editor.video_montage_skills_deleted,
        "audio_deleted": editor.audio_skills_deleted,
        "visual_research_deleted": editor.visual_research_skills_deleted,
        "guide_open": {
            "text_motion": editor.text_motion_skill_guide_open,
            "video_montage": editor.video_montage_skill_guide_open,
            "audio": editor.audio_skill_guide_open,
            "visual_research": editor.visual_research_skill_guide_open,
        },
        "manager_modal_open": editor.skill_manager_modal.is_some(),
        "custom_counts": {
            "text_motion": custom_count(crate::editing_studio::SkillSection::TextMotion),
            "video_montage": custom_count(crate::editing_studio::SkillSection::VideoMontage),
            "audio": custom_count(crate::editing_studio::SkillSection::Audio),
            "visual_research": custom_count(crate::editing_studio::SkillSection::VisualResearch),
        },
    })
}

/// Read-only CapCut caption panel; writing the external draft stays human.
fn capcut_caption_state(editor: &super::app_state::EditingStudioUiState) -> Value {
    let state = &editor.capcut_caption;
    json!({
        "linked_draft_id": state.linked_draft_id,
        "linked_capcut_title": state.linked_capcut_title,
        "preflight_ready": state.preflight_result.is_some()
            && state.preflight_project_id == state.active_project_id,
        "already_converted": state.conversion_result.is_some(),
        "flow": format!("{:?}", state.flow).to_lowercase(),
        "loading": state.loading,
        "transition_workspace_open": state.transition_workspace_open,
        "has_report_path": state.report_path.is_some(),
        "has_backup_path": state.backup_path.is_some(),
        "notice": state.notice,
        "error": state.result_error,
    })
}

fn audio_tts_state(editor: &super::app_state::EditingStudioUiState) -> Value {
    json!({
        "modal_open": editor.audio_voice_generator.open
            && editor.audio_voice_generator.provider
                == super::editing_studio_audio_ui::AudioVoiceGeneratorProvider::EdgeTts,
        "status": format!("{:?}", editor.audio_tts_status).to_lowercase(),
        "purpose": editor.audio_tts_purpose,
        "voice": editor.audio_tts_voice,
        "language": editor.audio_tts_language,
        "profile": editor.audio_tts_profile,
        "project_id": if editor.audio_tts_project_id.is_empty() { None } else { Some(&editor.audio_tts_project_id) },
        "result_path": editor.audio_tts_result_path,
        "result_approved": editor.audio_tts_result_approved,
        "preview_completed": editor.audio_tts_preview_completed,
        "inserted_clip_id": editor.audio_tts_inserted_clip_id,
        "error": editor.audio_tts_error,
    })
}

/// Read-only status of the full render that publishes a version to
/// Bibliothèque → Rendus for the project currently open in the Studio.
fn composition_render_state(workspace: &crate::editing_studio::Workspace) -> Value {
    let status = workspace
        .composition_render
        .status_for_project(&workspace.project_id);
    json!({
        "run_id": status.map(|status| status.run_id.as_str()),
        "running": status.is_some_and(|status| status.running),
        "cancel_requested": status.is_some_and(|status| status.cancel_requested()),
        "pending": workspace.composition_render.has_pending_full_render(),
        "progress": status.map_or(0.0, |status| status.progress),
        "message": status.map(|status| status.message.as_str()),
        "error": status.and_then(|status| status.error.clone()),
        "completed_version": status
            .and_then(|status| status.completed_version.as_ref().map(|version| (status, version)))
            .map(|(status, version)| json!({
                "version_id": version.version_id,
                "render_id": version.render_id,
                "version_number": version.version_number,
                "file_name": status.completed_file_name(),
                "path": version.storage_path,
            })),
    })
}

/// Read-only status of the bounded work-area sub-render played in the Studio.
fn subrender_preview_state(workspace: &crate::editing_studio::Workspace) -> Value {
    let asset = workspace.subrender_preview.as_ref();
    json!({
        "pending": workspace.subrender_preview_pending,
        "active": asset.is_some(),
        "asset": asset.map(|asset| json!({
            "run_id": asset.run_id,
            "composition_id": asset.composition_id,
            "revision": asset.revision,
            "start_us": asset.start_us,
            "end_us": asset.end_us,
            "duration_us": asset.duration_us(),
            "path": asset.path.to_string_lossy(),
        })),
    })
}

fn composition_silence_state(
    silence: &crate::editing_studio::CompositionSilenceState,
    composition: &crate::editing_studio::CompositionEditorState,
    project_id: &str,
) -> Value {
    let ranges = silence
        .review()
        .map(|review| {
            review
                .ranges
                .iter()
                .enumerate()
                .map(|(index, (start_us, end_us))| {
                    json!({
                        "index": index,
                        "start_us": start_us,
                        "end_us": end_us,
                        "duration_us": end_us.saturating_sub(*start_us),
                        "included": silence.range_is_included(index),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    json!({
        "running": silence.is_running(),
        "cancelling": silence.is_cancelling(),
        "progress": silence.progress,
        "error": silence.error,
        "threshold_db": silence.threshold_db,
        "minimum_silence_seconds": silence.minimum_silence_seconds,
        "edge_padding_seconds": silence.edge_padding_seconds,
        "linked_clip_id": silence.binding_clip_id(),
        "result_current": silence.review().is_some()
            && silence.result_is_current(composition, project_id),
        "full_clip_removal_confirmed": silence.full_clip_removal_confirmed(),
        "selection_covers_entire_clip": silence.selection_covers_entire_clip(),
        "selected_total_us": silence.selected_total_us(),
        "ranges": ranges,
    })
}

fn speech_category_key(category: crate::editing_studio::SpeechTrackCategory) -> &'static str {
    match category {
        crate::editing_studio::SpeechTrackCategory::SpeechHumanVisible => "spoken_visible",
        crate::editing_studio::SpeechTrackCategory::SpeechNoHumanDetected => "spoken_hidden",
        crate::editing_studio::SpeechTrackCategory::Rest => "non_spoken",
    }
}

fn composition_speech_state(
    speech: &crate::editing_studio::CompositionSpeechState,
    composition: &crate::editing_studio::CompositionEditorState,
    project_id: &str,
) -> Value {
    let state = format!("{:?}", speech.state()).to_lowercase();
    let segments = speech
        .review()
        .map(|review| {
            review
                .segments
                .iter()
                .enumerate()
                .map(|(index, segment)| {
                    json!({
                        "index": index,
                        "start_us": segment.start_us,
                        "end_us": segment.end_us,
                        "category": segment.category.map(speech_category_key),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    json!({
        "state": state,
        "active": speech.state() != crate::editing_studio::CompositionSpeechJobState::Idle,
        "running": speech.is_running(),
        "progress": speech.progress,
        "sensitivity": speech.sensitivity,
        "linked_clip_id": speech.binding_clip_id(),
        "result_current": speech.result_is_current(composition, project_id),
        "source_current": speech.binding_clip_id().is_some_and(|_| speech.source_is_current(composition, project_id)),
        "already_applied": speech.already_applied(composition),
        "segments": segments,
        "error": speech.error,
    })
}

fn comparison_state(
    workspace: &crate::editing_studio::Workspace,
    mute_montage_on_example_audio: bool,
) -> Value {
    json!({
        "visible_slots": workspace.reference_players.visible_count,
        "focused_slot": workspace.reference_players.focused_slot.map(|slot| slot + 1),
        "montage_armed": workspace.reference_players.montage_armed,
        "mute_montage_on_example_audio": mute_montage_on_example_audio,
        "catalog_loading": workspace.reference_players.catalog_loading,
        "catalog_error": workspace.reference_players.catalog_error,
        "catalog": workspace.reference_players.catalog.iter().take(200).map(|candidate| json!({
            "id": candidate.id,
            "label": candidate.label,
            "origin": format!("{:?}", candidate.origin),
            "duration_us": candidate.duration_us,
            "width": candidate.width,
            "height": candidate.height,
            "fps_num": candidate.fps_num,
            "fps_den": candidate.fps_den,
        })).collect::<Vec<_>>(),
        "slots": workspace.reference_players.visible_slots().map(|slot| json!({
            "slot_number": slot.slot_index + 1,
            "label": slot.source.as_ref().map(|source| &source.label),
            "source_path": slot.source.as_ref().map(|source| source.path.to_string_lossy().into_owned()),
            "playhead_us": slot.playhead_us,
            "playing": slot.playing,
            "armed": slot.armed_for_group,
            "muted": slot.muted,
            "loop_in_us": slot.loop_in_us,
            "loop_out_us": slot.loop_out_us,
            "loop_enabled": slot.loop_enabled,
            "error": slot.error,
        })).collect::<Vec<_>>(),
    })
}

fn video_review_state(workspace: &crate::editing_studio::Workspace) -> Value {
    json!({
        "render_id": workspace.render_id,
        "version_id": workspace.version_id,
        "render_count": workspace.renders.len(),
        "version_count": workspace.versions.len(),
        "playing": workspace.is_playing,
        "time_seconds": workspace.current_time_seconds,
        "frame_index": workspace.current_frame_index,
    })
}

fn video_capture_state(workspace: &crate::editing_studio::Workspace) -> Value {
    let capture = &workspace.video_capture;
    json!({
        "selected_video_path": capture.selected_video_path.as_ref().map(|path| path.to_string_lossy().into_owned()),
        "selected_video_name": capture.selected_video_name,
        "mode": match capture.mode {
            crate::editing_studio::VideoCaptureMode::Intelligent => "intelligent",
            crate::editing_studio::VideoCaptureMode::EverySecond => "every_second",
        },
        "is_extracting": capture.is_extracting,
        "total_cache_bytes": capture.total_cache_bytes,
        "selected_frame_index": capture.selected_frame_index,
        "frames_count": capture.frames.len(),
        "status": capture.status,
        "error": capture.error,
        "available_videos": super::editing_studio_video_capture_ui::discover_project_videos(workspace)
            .into_iter()
            .map(|(name, path)| json!({"name": name, "path": path.to_string_lossy()}))
            .collect::<Vec<_>>(),
    })
}

fn design_review_state(workspace: &crate::editing_studio::Workspace) -> Value {
    json!({
        "revision_id": if workspace.design.selected_revision_id.is_empty() { None } else { Some(&workspace.design.selected_revision_id) },
        "anchor": format!("{:?}", workspace.design.anchor).to_lowercase(),
        "anchor_mode": format!("{:?}", workspace.design.anchor_tool).to_lowercase(),
        "zoom": workspace.design.zoom,
        "pan": {"x": workspace.design.pan.x, "y": workspace.design.pan.y},
        "compare": workspace.design.compare,
        "board_revision": workspace.design.board.as_ref().map(|board| board.revision),
        "draft_dirty": workspace.design.draft_dirty,
        "loading": workspace.design.loading,
        "stale_cache": workspace.design.stale_cache,
        "error": workspace.design.error,
    })
}

/// Read-only view of the Dossier dock: which canonical folder is loaded and
/// which document the agent selected. No file is read or written here.
fn dossier_state(app: &TrackContentApp) -> Value {
    let dossier = &app.dossier;
    let (documents, prompt_documents) = dossier
        .view
        .as_ref()
        .map(|view| {
            (
                view.documents.keys().cloned().collect::<Vec<_>>(),
                view.prompt_files
                    .iter()
                    .map(|file| format!("prompt:{}", file.file_name))
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap_or_default();
    json!({
        "selected_folder_id": if dossier.selected_id.is_empty() {
            None
        } else {
            Some(dossier.selected_id.as_str())
        },
        "active_document": dossier.active_document,
        "documents": documents,
        "prompt_documents": prompt_documents,
        "loaded": dossier.view.is_some(),
        "conflict": dossier.conflict.is_some(),
        "error": dossier.error,
        "notice": dossier.notice,
    })
}

pub(super) fn work_panel_state(app: &TrackContentApp) -> Value {
    let (terminal_open, active_session_id, sessions) = app.workspaces.panel.terminal.agent_snapshot();
    let ports = app.workspaces.panel.utility_views.agent_ports_snapshot();
    json!({
        "terminal": {
            "open": terminal_open,
            "active_session_id": active_session_id,
            "sessions": sessions
                .into_iter()
                .map(|session| json!({
                    "id": session.id,
                    "shell": session.shell,
                    "running": session.running,
                    "stopping": session.stopping,
                    "managed": session.managed,
                    "title": session.shell,
                    "active": session.active,
                }))
                .collect::<Vec<_>>(),
        },
        "ports": {
            "loading": ports.loading,
            "error": ports.error,
            "count": ports.entries.len(),
            "entries": ports
                .entries
                .into_iter()
                .map(|entry| json!({
                    "protocol": entry.protocol,
                    "address": entry.address,
                    "port": entry.port,
                    "pid": entry.pid,
                }))
                .collect::<Vec<_>>(),
        },
        "dossier": dossier_state(app),
        "media_viewer": {
            "open": app.media_viewer.open,
            "path": app.media_viewer.path.as_ref().map(|path| path.display().to_string()),
            "video_duration_ms": app.media_viewer.video_duration_ms,
            "error": app.media_viewer.error,
        },
        "project_media_gallery": {
            "open": !app.project_catalog.gallery_project_id.is_empty(),
            "project_id": if app.project_catalog.gallery_project_id.is_empty() {
                None
            } else {
                Some(app.project_catalog.gallery_project_id.as_str())
            },
            "operation_id": app.project_catalog.gallery_operation_id,
            "loading": app.project_catalog.gallery_rx.is_some()
                || app.project_catalog.gallery_pending_request.is_some(),
            "entry_count": app.project_catalog.gallery_entries.len(),
            "error": app.project_catalog.gallery_error,
            "action_error": app.project_catalog.gallery_action_error,
        },
        "artifact_preview": app.artifact_preview_state(),
    })
}

/// Adds the nested sections while preserving every field already published.
pub(super) fn extend_window_state(state: &mut Value, app: &TrackContentApp) {
    for (section, value) in [
        ("timeline", timeline_state(&app.workspaces.editing_studio.composition)),
        ("studio", studio_state(app)),
    ] {
        let Value::Object(extra) = value else {
            continue;
        };
        if let Some(Value::Object(existing)) = state.get_mut(section) {
            existing.extend(extra);
        }
    }
    for (section, value) in [
        ("shell_preferences", shell_preferences_state(app)),
        ("work_panel", work_panel_state(app)),
        (
            "browser",
            app.workspaces.sites_workspace.agent_browser_pages_state(),
        ),
    ] {
        if let Value::Object(target) = state {
            target.insert(section.to_owned(), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        audio_tts_state, comparison_state, composition_speech_state, design_review_state,
        panel_tab_key, timeline_state, video_review_state,
    };
    use crate::bottom_panel::UtilityViews;
    use crate::editing_studio::{Composition, CompositionEditorState, Workspace};
    use crate::terminal::Workspace as TerminalWorkspace;
    use crate::work_panel::Tab;
    use serde_json::{Value, json};

    #[test]
    fn panel_tab_keys_match_live_contract_kebab_case() {
        assert_eq!(panel_tab_key(Tab::ArtifactPreview), "artifact-preview");
        assert_eq!(panel_tab_key(Tab::MediaViewer), "media-viewer");
        assert_eq!(panel_tab_key(Tab::Dossier), "dossier");
        assert_eq!(panel_tab_key(Tab::Terminal), "terminal");
    }

    #[test]
    fn work_panel_read_only_snapshots_report_state_without_side_effects() {
        let mut terminal = TerminalWorkspace::default();
        let (open, active_id, sessions) = terminal.agent_snapshot();
        assert!(!open);
        assert_eq!(active_id, None);
        assert!(sessions.is_empty());
        let session_id = terminal.insert_stopped_session_for_test();
        let (open, active_id, sessions) = terminal.agent_snapshot();
        assert!(!open);
        assert_eq!(active_id, Some(session_id));
        assert_eq!(sessions.len(), 1);
        assert!(sessions[0].active);
        assert!(!sessions[0].running);

        let utility_views = UtilityViews::default();
        let ports = utility_views.agent_ports_snapshot();
        assert!(!ports.loading);
        assert!(ports.error.is_none());
        assert!(ports.entries.is_empty());
    }

    #[test]
    fn specialized_studio_snapshots_are_read_only_and_expose_live_state() {
        let editor = super::super::app_state::EditingStudioUiState::default();
        let audio_before = format!("{:?}", editor.audio_tts_status);
        let audio = audio_tts_state(&editor);
        assert_eq!(audio["modal_open"], false);
        assert_eq!(audio["status"], "idle");
        assert_eq!(audio["result_path"], Value::Null);
        assert_eq!(format!("{:?}", editor.audio_tts_status), audio_before);

        let mut workspace = Workspace::default();
        workspace.project_id = "project-1".into();
        let composition = CompositionEditorState::default();
        let speech = composition_speech_state(
            &workspace.composition_speech,
            &composition,
            &workspace.project_id,
        );
        assert_eq!(speech["running"], false);
        assert_eq!(speech["active"], false);
        assert_eq!(speech["linked_clip_id"], Value::Null);
        assert_eq!(comparison_state(&workspace, false)["montage_armed"], false);
        assert!(comparison_state(&workspace, false)["slots"][0].get("label").is_some());
        assert!(comparison_state(&workspace, false)["slots"][0].get("loop_enabled").is_some());
        assert!(comparison_state(&workspace, false)["slots"][0].get("loop_in_us").is_some());
        assert!(comparison_state(&workspace, false)["slots"][0].get("loop_out_us").is_some());
        assert_eq!(video_review_state(&workspace)["playing"], false);
        let design = design_review_state(&workspace);
        assert_eq!(design["zoom"], 1.0);
        assert_eq!(design["draft_dirty"], false);
        assert_eq!(workspace.design.zoom, 1.0);
        assert!(!workspace.design.draft_dirty);
    }

    #[test]
    fn timeline_state_publishes_the_extended_status_contract() {
        let mut editor = CompositionEditorState::default();
        let composition = Composition::blank("project-1", "Montage principal");
        editor.active = Some(composition.clone());
        editor.compositions = vec![composition];
        editor.selected_clip_ids.insert("clip-b".to_owned());
        editor.selected_clip_ids.insert("clip-a".to_owned());

        let state = timeline_state(&editor);

        for key in [
            "compositions",
            "selected_clip_ids",
            "selected_track_id",
            "tracks",
            "work_area",
            "loaded",
            "loading",
            "load_failed",
            "dirty",
            "saving",
            "media_import_pending",
            "snap_enabled",
            "main_track_magnet_enabled",
            "can_undo",
            "can_redo",
            "recording_active",
            "error",
            "notice",
        ] {
            assert!(state.get(key).is_some(), "missing timeline.{key}");
        }
        assert_eq!(state["compositions"][0]["is_primary"], true);
        assert_eq!(state["compositions"][0]["is_active"], true);
        assert_eq!(state["compositions"][0]["render_engine"], "pixi_webcodecs");
        assert_eq!(state["selected_clip_ids"], json!(["clip-a", "clip-b"]));
        assert!(state["tracks"].is_array());
        assert_eq!(state["work_area"], Value::Null);
        assert_eq!(state["snap_enabled"], true);
        assert_eq!(state["selected_track_id"], Value::Null);
    }
}
