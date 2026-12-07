#[path = "editing_studio_audio_ui/gemini_generation.rs"]
mod gemini_generation;
#[path = "editing_studio_audio_ui/gemini_preview.rs"]
mod gemini_preview;
#[path = "editing_studio_audio_ui/inspector.rs"]
mod inspector;
#[path = "editing_studio_audio_ui/mixer_console.rs"]
mod mixer_console;
#[path = "editing_studio_audio_ui/project_results.rs"]
mod project_results;
#[path = "editing_studio_audio_ui/sources.rs"]
mod sources;
#[path = "editing_studio_audio_ui/timeline.rs"]
mod timeline;
#[path = "editing_studio_audio_ui/timeline_clips.rs"]
mod timeline_clips;
#[path = "editing_studio_audio_ui/timeline_headers.rs"]
mod timeline_headers;
#[path = "editing_studio_audio_ui/timeline_toolbar.rs"]
mod timeline_toolbar;
#[path = "editing_studio_audio_ui/tts_generation.rs"]
mod tts_generation;
pub(in crate::app) use tts_generation::start_edge_tts_generation;
#[path = "editing_studio_audio_ui/tts_settings.rs"]
mod tts_settings;
#[path = "editing_studio_audio_ui/voice_generator_modal.rs"]
mod voice_generator_modal;
#[path = "editing_studio_audio_ui/widgets.rs"]
mod widgets;

use super::{
    app_state::{AudacityUiState, EditingStudioUiState, ScriptUiState},
    editing_studio_composition_ui, egui, panel_resize,
};
use crate::editing_studio::{AudioClipKind, Workspace as StudioWorkspace};

use super::editing_studio_theme::*;

pub(super) use gemini_generation::{
    GeminiPanelState, approve_narration_result, approve_test_result,
};
use inspector::audio_inspector_panel;
pub(super) use inspector::voiceover_candidate_actions;
pub(super) use project_results::ProjectAudioResultsState;
use sources::audio_sources_panel;
pub(super) use sources::{AudacitySourcesRequest, take_audacity_sources_request};
use timeline::{AUDIO_PANEL_DEFAULT_HEIGHT, AUDIO_PANEL_MIN_HEIGHT, audio_timeline_panel};
pub(super) use voice_generator_modal::{AudioVoiceGeneratorProvider, AudioVoiceGeneratorState};

pub(super) fn project_audio_clip_id(
    composition: &crate::editing_studio::Composition,
    audio_sha256: &str,
) -> Option<String> {
    let matching_audio_assets = composition
        .assets
        .iter()
        .filter(|asset| {
            asset.kind == crate::editing_studio::CompositionAssetKind::Audio
                && asset.sha256.eq_ignore_ascii_case(audio_sha256)
        })
        .map(|asset| asset.asset_id.as_str())
        .collect::<std::collections::HashSet<_>>();
    composition.audio_clips.iter().find_map(|clip| {
        matching_audio_assets
            .contains(clip.asset_id.as_str())
            .then(|| clip.clip_id.clone())
    })
}

pub(super) fn open_audio_voice_generator(
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    provider: AudioVoiceGeneratorProvider,
) {
    editor_ui.audio_tts_candidate_replace_clip_id = None;
    voice_generator_modal::open(ctx, editor_ui, provider);
}

pub(super) fn open_tts_generation_modal(ctx: &egui::Context, editor_ui: &mut EditingStudioUiState) {
    open_audio_voice_generator(ctx, editor_ui, AudioVoiceGeneratorProvider::EdgeTts);
}

pub(super) fn close_audio_voice_generator(editor_ui: &mut EditingStudioUiState) {
    voice_generator_modal::close(editor_ui);
}

pub(super) fn render_audio_voice_generator(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    studio_bounds: egui::Rect,
) {
    if editor_ui.audio_voice_generator.open {
        render_audio_voice_generator(ctx, workspace, editor_ui, studio_bounds);
    }
}

pub(super) fn start_voiceover_regeneration(
    workspace: &StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    clip_id: &str,
    ctx: &egui::Context,
) {
    let Some(clip) = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition.audio_clips.iter().find(|clip| {
                clip.clip_id == clip_id
                    && clip.kind == crate::editing_studio::AudioClipKind::Voiceover
                    && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                        metadata.status
                            == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                    })
            })
        })
        .cloned()
    else {
        return;
    };
    let Some(metadata) = clip.voiceover_generation.clone() else {
        return;
    };
    let target_composition_id = workspace
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == workspace.project_id)
        .map(|composition| composition.composition_id.clone());
    let Some(target_composition_id) = target_composition_id else {
        editor_ui.audio_tts_error = Some("Le montage de cette prise n’est plus actif.".into());
        return;
    };
    let candidate_draft = editor_ui
        .voiceover_candidate_drafts
        .get(&clip.clip_id)
        .filter(|draft| draft.generation_id == metadata.generation_id);
    let source_text = candidate_draft.map_or_else(
        || metadata.source_text.clone(),
        |draft| draft.source_text.clone(),
    );
    let edge_rate = candidate_draft.map(|draft| draft.edge_rate);
    if matches!(
        editor_ui.audio_tts_status,
        super::app_state::AudioTtsStatus::Preflight | super::app_state::AudioTtsStatus::Generating
    ) || gemini_voiceover_is_busy(editor_ui)
        || workspace.composition.media_import_pending()
    {
        editor_ui.audio_tts_error = Some("Une synthèse vocale est déjà en cours.".into());
        return;
    }
    editor_ui.audio_tts_candidate_mode = true;
    editor_ui.audio_tts_candidate_replace_clip_id = Some(clip.clip_id.clone());
    editor_ui.audio_tts_project_result = None;
    editor_ui.audio_tts_project_id = workspace.project_id.clone();
    editor_ui.audio_tts_composition_id = target_composition_id;
    editor_ui.audio_tts_result_path = None;
    editor_ui.audio_tts_result_text = None;
    editor_ui.audio_tts_result_request_id = None;
    editor_ui.audio_tts_result_approved = false;
    editor_ui.audio_tts_insert_requested = false;
    editor_ui.audio_tts_status = super::app_state::AudioTtsStatus::Idle;
    editor_ui.audio_tts_error = None;
    editor_ui.audio_tts_notice = None;

    match metadata.provider {
        crate::editing_studio::VoiceoverProvider::EdgeTts => {
            editor_ui.audio_tts_text = source_text.clone();
            editor_ui.audio_tts_voice = metadata.voice.clone();
            if !metadata.language.trim().is_empty() {
                editor_ui.audio_tts_language = metadata.language.clone();
            }
            if let Some(profile) = metadata
                .settings
                .get("profile")
                .and_then(serde_json::Value::as_str)
            {
                editor_ui.audio_tts_profile = profile.to_owned();
            }
            if let Some(values) = metadata
                .settings
                .get("values")
                .and_then(serde_json::Value::as_object)
            {
                editor_ui.audio_tts_settings = values
                    .iter()
                    .filter_map(|(key, value)| {
                        value.as_i64().map(|value| (key.clone(), value as i32))
                    })
                    .collect();
            }
            if let Some(edge_rate) = edge_rate {
                editor_ui
                    .audio_tts_settings
                    .insert("rate".to_owned(), edge_rate);
            }
            voice_generator_modal::open(ctx, editor_ui, AudioVoiceGeneratorProvider::EdgeTts);
        }
        crate::editing_studio::VoiceoverProvider::Gemini => {
            let state = &mut editor_ui.gemini_voiceover;
            *state = Default::default();
            state.text = source_text;
            state.voice = metadata.voice.clone();
            state.project_id = workspace.project_id.clone();
            state.composition_id = workspace
                .composition
                .active
                .as_ref()
                .map_or_else(String::new, |composition| {
                    composition.composition_id.clone()
                });
            if let Some(value) = metadata
                .settings
                .get("style")
                .and_then(serde_json::Value::as_str)
            {
                state.style = value.to_owned();
            }
            if let Some(value) = metadata
                .settings
                .get("model")
                .and_then(serde_json::Value::as_str)
            {
                state.model = value.to_owned();
            }
            if let Some(value) = metadata
                .settings
                .get("maxCharsPerChunk")
                .and_then(serde_json::Value::as_u64)
            {
                state.max_chars_per_chunk = value as usize;
            }
            state.authorization = "demande-explicite".into();
            editor_ui.gemini_voiceover_ui = Default::default();
            voice_generator_modal::open(ctx, editor_ui, AudioVoiceGeneratorProvider::Gemini);
        }
    }
}

pub(super) fn gemini_voiceover_is_busy(editor_ui: &EditingStudioUiState) -> bool {
    voice_generator_modal::provider_is_busy(AudioVoiceGeneratorProvider::Gemini, editor_ui)
}

pub(super) fn effective_tts_settings(
    editor_ui: &EditingStudioUiState,
) -> std::collections::BTreeMap<String, i32> {
    tts_settings::effective_settings(editor_ui)
}

pub(super) fn invalidate_tts_result(editor_ui: &mut EditingStudioUiState, forget_preview: bool) {
    tts_generation::invalidate_tts_result(editor_ui, forget_preview);
}

pub(super) fn refresh_project_audio_results(
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
    project_id: &str,
) {
    project_results::request_refresh(ctx, editor_ui, project_id);
}

pub(super) fn update_project_audio_result_review(
    editor_ui: &mut EditingStudioUiState,
    request_id: &str,
    review_status: &str,
    composition_id: &str,
) -> bool {
    project_results::update_project_audio_result_review(
        editor_ui,
        request_id,
        review_status,
        composition_id,
    )
}

pub(super) fn is_voice_track_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("voix") || lower.contains("voice")
}

#[allow(clippy::too_many_arguments)]
pub(super) fn audio_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    studio_bounds: egui::Rect,
    audacity: &mut AudacityUiState,
    scripts: &mut ScriptUiState,
) -> Option<egui::Rect> {
    handle_audio_workbench_shortcuts(ctx, workspace);

    if editor_ui.text_audio_ui_project_id != workspace.project_id {
        editor_ui.text_audio_ui_project_id = workspace.project_id.clone();
        editor_ui.text_audio_compact_panel = None;
        editor_ui.audio_timeline_zoom = None;
    }

    // Sous Windows, la barre de titre porte le titre, l'état, la disposition et l'export ;
    // la sidebar porte les vues ; Annuler/Rétablir et le sélecteur de chronologie vivent dans
    // la barre d'outils de la timeline Audio (comme dans Montage vidéo et Texte).
    #[cfg(not(windows))]
    {
        let inline_navigation = false;
        let navigation_header_in_previous_row = false;
        let views_in_sidebar = false;
        let titlebar_carries_header = cfg!(windows);
        let band_bounds = ui.available_rect_before_wrap();
        let band_shape = ui.painter().add(egui::Shape::Noop);
        let band = ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.horizontal_wrapped(|ui| {
                if !inline_navigation && !navigation_header_in_previous_row {
                    ui.heading(egui::RichText::new("Audio").color(TEXT()));
                }
                let selector_in_this_row = inline_navigation || navigation_header_in_previous_row;
                if selector_in_this_row
                    && (!titlebar_carries_header || workspace.composition.compositions.len() > 1)
                {
                    super::editing_studio_composition_ui::composition_selector(
                        ui,
                        &mut workspace.composition,
                    );
                } else if !titlebar_carries_header {
                    if let Some(composition) = &workspace.composition.active {
                        ui.label(
                            egui::RichText::new(&composition.name)
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    }
                }
                if ui
                    .add_enabled(
                        workspace.composition.can_undo(),
                        egui::Button::new("Annuler"),
                    )
                    .clicked()
                {
                    workspace.composition.undo();
                }
                if ui
                    .add_enabled(
                        workspace.composition.can_redo(),
                        egui::Button::new("Rétablir"),
                    )
                    .clicked()
                {
                    workspace.composition.redo();
                }
                if !titlebar_carries_header {
                    let (status_icon, status_text, status_color, can_click) =
                        if workspace.composition.loading {
                            ("⏳", "Chargement…", TEXT_MUTED(), false)
                        } else if workspace.composition.saving {
                            ("⏳", "Sauvegarde…", TEXT_MUTED(), false)
                        } else if workspace.composition.dirty {
                            ("●", "Modifié", WARNING(), true)
                        } else if workspace.composition.active.is_some() {
                            ("✓", "Enregistré", COMMENT_RESOLVED(), false)
                        } else {
                            ("", "Aucune composition", TEXT_DISABLED(), false)
                        };
                    let status_resp = ui.add_enabled(
                        can_click,
                        egui::Button::new(
                            egui::RichText::new(format!("{status_icon} {status_text}"))
                                .small()
                                .color(status_color),
                        )
                        .frame(false),
                    );
                    if status_resp.clicked() {
                        workspace.composition.retry_save();
                    }
                }
                let _ = views_in_sidebar;
                let _ = project_title;
            });
        });
        let band_rect = egui::Rect::from_min_max(
            egui::pos2(band_bounds.left() - 10.0, band.response.rect.top() - 2.0),
            egui::pos2(
                band_bounds.right() + 10.0,
                band.response.rect.bottom() + 4.0,
            ),
        );
        ui.painter().set(
            band_shape,
            egui::Shape::rect_filled(band_rect, egui::CornerRadius::same(RADIUS_PANEL), STRIP()),
        );
        ui.painter().line_segment(
            [band_rect.left_bottom(), band_rect.right_bottom()],
            egui::Stroke::new(1.0, SEPARATOR()),
        );
    }

    if !editor_ui.design_board_open {
        super::editing_studio_ui::composition_render_status_ui(ui, workspace);
    }

    let available_width = ui.available_width();
    if available_width < 1000.0 {
        audio_workbench_compact(
            ui,
            ctx,
            workspace,
            editor_ui,
            project_title,
            studio_bounds,
            audacity,
            scripts,
        )
    } else {
        audio_workbench_full(
            ui,
            ctx,
            workspace,
            editor_ui,
            project_title,
            studio_bounds,
            audacity,
            scripts,
        )
    }
}

fn handle_audio_workbench_shortcuts(ctx: &egui::Context, workspace: &mut StudioWorkspace) {
    if ctx.wants_keyboard_input() {
        return;
    }

    let (undo, redo, space, validate, reject) = ctx.input(|input| {
        (
            input.modifiers.command && input.key_pressed(egui::Key::Z) && !input.modifiers.shift,
            input.modifiers.command
                && (input.key_pressed(egui::Key::Y)
                    || (input.key_pressed(egui::Key::Z) && input.modifiers.shift)),
            input.key_pressed(egui::Key::Space),
            input.key_pressed(egui::Key::Enter),
            input.key_pressed(egui::Key::Delete) || input.key_pressed(egui::Key::Backspace),
        )
    });

    if undo {
        workspace.composition.undo();
        ctx.request_repaint();
        return;
    }
    if redo {
        workspace.composition.redo();
        ctx.request_repaint();
        return;
    }

    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let is_candidate = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            composition
                .audio_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
        })
        .is_some_and(|clip| {
            clip.kind == AudioClipKind::Voiceover
                && clip.voiceover_generation.as_ref().is_some_and(|metadata| {
                    metadata.status == crate::editing_studio::VoiceoverCandidateStatus::Candidate
                })
        });
    if !is_candidate {
        return;
    }

    if validate {
        workspace.composition.validate_voiceover_candidate(&clip_id);
    } else if reject {
        workspace.composition.select_clip(Some(clip_id));
        workspace.composition.remove_selected();
    } else if space {
        workspace.is_playing = !workspace.is_playing;
    } else {
        return;
    }
    ctx.request_repaint();
}

fn native_preview_rect(
    editor_ui: &EditingStudioUiState,
    preview_rect: Option<egui::Rect>,
) -> Option<egui::Rect> {
    // The reader is a native child window and can paint above egui modals.
    if editor_ui.audio_skill_guide_open.is_some() || editor_ui.audio_voice_generator.open {
        None
    } else {
        preview_rect
    }
}

#[allow(clippy::too_many_arguments)]
fn audio_workbench_full(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    studio_bounds: egui::Rect,
    audacity: &mut AudacityUiState,
    scripts: &mut ScriptUiState,
) -> Option<egui::Rect> {
    const PANEL_EDGE_INSET: f32 = 6.0;
    const SOURCE_FRAME_SIDE_MARGIN: f32 = 9.0;

    let script_override = if editor_ui.audio_skills_open {
        editor_ui.audio_skills_width_override
    } else {
        editor_ui.text_audio_script_width_override
    };
    let inspector_override = editor_ui.text_audio_inspector_width_override;
    let available_height = ui.available_height().max(0.0);
    let timeline_min_height = AUDIO_PANEL_MIN_HEIGHT;
    let body_min_height = 200.0;
    let timeline_reserve = 16.0;
    let timeline_max_height =
        (available_height - body_min_height - timeline_reserve).max(timeline_min_height);
    let timeline_height = editor_ui
        .text_audio_timeline_height
        .unwrap_or(AUDIO_PANEL_DEFAULT_HEIGHT)
        .clamp(timeline_min_height, timeline_max_height);
    let body_height = (available_height - timeline_height - timeline_reserve).max(body_min_height);

    let body_size = egui::vec2(ui.available_width(), body_height);
    let (body_rect, _) = ui.allocate_exact_size(body_size, egui::Sense::hover());
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-workbench-body")
            .max_rect(body_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    body.spacing_mut().item_spacing.x = 0.0;
    let body_width = body_rect.width();

    let widths = panel_resize::resolve_text_audio_widths(
        body_width,
        false,
        None,
        script_override,
        inspector_override,
    );
    let (script_width, center_width, inspector_width) =
        (widths.script, widths.preview, widths.inspector);

    let rect = egui::Rect::from_min_size(body.cursor().min, egui::vec2(script_width, body_height));
    let source_panel_rect = rect.shrink2(egui::vec2(PANEL_EDGE_INSET, 0.0));
    let mut child = body.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-sources-panel")
            .max_rect(source_panel_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    // The source panel's frame adds 9 points per side (8 inner margin + 1 stroke).
    // Pass its inner width so the visible frame stays inside the inset slot.
    audio_sources_panel(
        &mut child,
        ctx,
        workspace,
        editor_ui,
        project_title,
        audacity,
        scripts,
        (source_panel_rect.width() - SOURCE_FRAME_SIDE_MARGIN * 2.0).max(100.0),
        true,
    );
    body.advance_cursor_after_rect(rect);

    let script_resize_delta = panel_resize::vertical_panel_resize_handle(
        &mut body,
        ctx,
        "audio-script-width-resize-handle",
        "Redimensionner la largeur des Sources Audio",
        "Glisser vers la droite élargit Sources; vers la gauche, le réduit.",
    );

    let center_rect =
        egui::Rect::from_min_size(body.cursor().min, egui::vec2(center_width, body_height));
    let center_panel_rect = center_rect.shrink2(egui::vec2(PANEL_EDGE_INSET, 0.0));
    let mut center = body.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-preview")
            .max_rect(center_panel_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let preview_panel_rect = super::editing_studio_composition_ui::preview_panel(
        &mut center,
        ctx,
        workspace,
        editor_ui,
        project_title,
        false,
        body_height,
    );
    let preview_rect = preview_panel_rect
        .map(|r| r.intersect(center_panel_rect))
        .filter(|r| r.is_positive() && r.width() >= 40.0 && r.height() >= 40.0);
    body.advance_cursor_after_rect(center_rect);

    let inspector_resize_delta = panel_resize::vertical_panel_resize_handle(
        &mut body,
        ctx,
        "audio-inspector-width-resize-handle",
        "Redimensionner la largeur de l'Inspecteur Audio",
        "Glisser vers la droite réduit l'Inspecteur; vers la gauche, l'élargit.",
    );

    let rect =
        egui::Rect::from_min_size(body.cursor().min, egui::vec2(inspector_width, body_height));
    let inspector_panel_rect = rect.shrink2(egui::vec2(PANEL_EDGE_INSET, 0.0));
    let mut child = body.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-inspector")
            .max_rect(inspector_panel_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    audio_inspector_panel(
        &mut child,
        workspace,
        editor_ui,
        inspector_panel_rect.width(),
    );
    body.advance_cursor_after_rect(rect);

    if let Some(delta) = script_resize_delta {
        let script_min = panel_resize::TEXT_AUDIO_SCRIPT_MIN_WIDTH;
        let script_max = panel_resize::TEXT_AUDIO_SKILLS_MAX_WIDTH;
        let max_w = panel_resize::maximum_panel_width(
            body_width,
            inspector_width,
            2,
            panel_resize::TEXT_AUDIO_PREVIEW_MIN_WIDTH,
            script_min,
            script_max,
        );
        let new_w = (script_width + delta).clamp(script_min, max_w);
        if (new_w - script_width).abs() > f32::EPSILON {
            if editor_ui.audio_skills_open {
                editor_ui.audio_skills_width_override = Some(new_w);
            } else {
                editor_ui.text_audio_script_width_override = Some(new_w);
            }
            ctx.request_repaint();
        }
    }
    if let Some(delta) = inspector_resize_delta {
        let max_w = panel_resize::maximum_panel_width(
            body_width,
            script_width,
            2,
            panel_resize::TEXT_AUDIO_PREVIEW_MIN_WIDTH,
            panel_resize::TEXT_AUDIO_INSPECTOR_MIN_WIDTH,
            panel_resize::TEXT_AUDIO_INSPECTOR_MAX_WIDTH,
        );
        let new_w =
            (inspector_width - delta).clamp(panel_resize::TEXT_AUDIO_INSPECTOR_MIN_WIDTH, max_w);
        if (new_w - inspector_width).abs() > f32::EPSILON {
            editor_ui.text_audio_inspector_width_override = Some(new_w);
            ctx.request_repaint();
        }
    }

    let (splitter_rect, splitter) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), egui::Sense::drag());
    let y = splitter_rect.center().y;
    ui.painter().line_segment(
        [
            egui::pos2(splitter_rect.left(), y),
            egui::pos2(splitter_rect.right(), y),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let grip_color = if splitter.dragged() {
        ACCENT_HOVER()
    } else if splitter.hovered() {
        ACCENT()
    } else {
        TEXT_MUTED()
    };
    ui.painter().rect_filled(
        egui::Rect::from_center_size(splitter_rect.center(), egui::vec2(48.0, 3.0)),
        egui::CornerRadius::same(RADIUS_PANEL),
        grip_color,
    );
    if splitter.dragged() {
        let current = editor_ui
            .text_audio_timeline_height
            .unwrap_or(timeline_height);
        editor_ui.text_audio_timeline_height = Some(
            (current - ctx.input(|input| input.pointer.delta().y))
                .clamp(timeline_min_height, timeline_max_height.min(520.0)),
        );
        ctx.request_repaint();
    }

    audio_timeline_panel(ui, ctx, workspace, editor_ui, timeline_height);

    if editor_ui.audio_skill_guide_open.is_some() {
        super::editing_studio_skills_ui::audio_skill_guide_modal(ui, ctx, workspace, editor_ui);
    }
    if editor_ui.audio_voice_generator.open {
        render_audio_voice_generator(ctx, workspace, editor_ui, studio_bounds);
    }
    native_preview_rect(editor_ui, preview_rect)
}

#[allow(clippy::too_many_arguments)]
fn audio_workbench_compact(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
    studio_bounds: egui::Rect,
    audacity: &mut AudacityUiState,
    scripts: &mut ScriptUiState,
) -> Option<egui::Rect> {
    let available_height = ui.available_height().max(0.0);
    let timeline_min_height = AUDIO_PANEL_MIN_HEIGHT;
    let body_min_height = 200.0;
    let timeline_reserve = 16.0;
    let timeline_max_height =
        (available_height - body_min_height - timeline_reserve).max(timeline_min_height);
    let timeline_height = editor_ui
        .text_audio_timeline_height
        .unwrap_or(AUDIO_PANEL_DEFAULT_HEIGHT)
        .clamp(timeline_min_height, timeline_max_height);
    let body_height = (available_height - timeline_height - timeline_reserve).max(body_min_height);
    let body_size = egui::vec2(ui.available_width(), body_height);
    let (body_rect, _) = ui.allocate_exact_size(body_size, egui::Sense::hover());
    let mut body = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-workbench-compact-body")
            .max_rect(body_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );

    let compact_panel = editor_ui
        .text_audio_compact_panel
        .unwrap_or(super::app_state::TextAudioCompactPanel::Preview);
    body.horizontal(|ui| {
        for (panel, label) in [
            (
                super::app_state::TextAudioCompactPanel::Script,
                "Sources & Skills",
            ),
            (
                super::app_state::TextAudioCompactPanel::Preview,
                "Aper\u{00e7}u",
            ),
            (super::app_state::TextAudioCompactPanel::Inspector, "Mixage"),
        ] {
            let selected = compact_panel == panel;
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(label).small().color(if selected {
                        ACCENT()
                    } else {
                        TEXT_MUTED()
                    }))
                    .frame(false),
                )
                .clicked()
            {
                editor_ui.text_audio_compact_panel = Some(panel);
            }
        }
    });
    body.add_space(4.0);
    let panel_width = body.available_width();
    let panel_height = body.available_height();
    let mut preview_rect = None;
    match compact_panel {
        super::app_state::TextAudioCompactPanel::Script => {
            audio_sources_panel(
                &mut body,
                ctx,
                workspace,
                editor_ui,
                project_title,
                audacity,
                scripts,
                panel_width,
                false,
            );
        }
        super::app_state::TextAudioCompactPanel::Preview => {
            preview_rect = editing_studio_composition_ui::preview_panel(
                &mut body,
                ctx,
                workspace,
                editor_ui,
                project_title,
                true,
                panel_height,
            );
        }
        super::app_state::TextAudioCompactPanel::Inspector => {
            audio_inspector_panel(&mut body, workspace, editor_ui, panel_width);
        }
    }

    preview_rect = preview_rect
        .map(|rect| rect.intersect(body_rect))
        .filter(|rect| rect.is_positive() && rect.width() >= 40.0 && rect.height() >= 40.0);

    let (splitter_rect, splitter) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 8.0), egui::Sense::drag());
    let y = splitter_rect.center().y;
    ui.painter().line_segment(
        [
            egui::pos2(splitter_rect.left(), y),
            egui::pos2(splitter_rect.right(), y),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
    let grip_color = if splitter.dragged() {
        ACCENT_HOVER()
    } else if splitter.hovered() {
        ACCENT()
    } else {
        TEXT_MUTED()
    };
    ui.painter().rect_filled(
        egui::Rect::from_center_size(splitter_rect.center(), egui::vec2(48.0, 3.0)),
        egui::CornerRadius::same(RADIUS_PANEL),
        grip_color,
    );
    let splitter = splitter
        .on_hover_cursor(egui::CursorIcon::ResizeVertical)
        .on_hover_text("Faire glisser pour redimensionner la timeline");
    if splitter.dragged() {
        let current = editor_ui
            .text_audio_timeline_height
            .unwrap_or(timeline_height);
        editor_ui.text_audio_timeline_height = Some(
            (current - ctx.input(|input| input.pointer.delta().y))
                .clamp(timeline_min_height, timeline_max_height.min(520.0)),
        );
        ctx.request_repaint();
    }

    audio_timeline_panel(ui, ctx, workspace, editor_ui, timeline_height);

    if editor_ui.audio_skill_guide_open.is_some() {
        super::editing_studio_skills_ui::audio_skill_guide_modal(ui, ctx, workspace, editor_ui);
    }
    if editor_ui.audio_voice_generator.open {
        voice_generator_modal::render(ctx, workspace, editor_ui, studio_bounds);
    }
    native_preview_rect(editor_ui, preview_rect)
}

#[cfg(test)]
mod native_preview_tests {
    use super::*;

    #[test]
    fn tts_modal_suppresses_the_native_preview_rect() {
        let mut editor_ui = EditingStudioUiState::default();
        let preview_rect = Some(egui::Rect::from_min_size(
            egui::pos2(12.0, 34.0),
            egui::vec2(640.0, 360.0),
        ));

        assert_eq!(native_preview_rect(&editor_ui, preview_rect), preview_rect);
        editor_ui.audio_voice_generator.open = true;
        assert_eq!(native_preview_rect(&editor_ui, preview_rect), None);
    }

    #[cfg(windows)]
    #[test]
    fn audio_workbench_starts_directly_at_top_without_header_band_on_windows() {
        let ctx = egui::Context::default();
        let mut workspace = StudioWorkspace::default();
        workspace.project_id = "project-a".into();
        let comp_a = crate::editing_studio::Composition::blank("project-a", "Chronologie 01");
        let comp_b = crate::editing_studio::Composition::blank("project-a", "Chronologie 02");
        workspace.composition.compositions = vec![comp_a.clone(), comp_b];
        workspace.composition.active = Some(comp_a);

        let mut editor_ui = EditingStudioUiState::default();
        let mut audacity = AudacityUiState {
            io: Default::default(),
            loaded_project_id: String::new(),
            project_path: String::new(),
            app_version: "3.7.x".to_owned(),
            project_info: None,
            link_preflight: None,
            link_status: None,
            watch_status: None,
            run_files_result: None,
            capcut_preflight: None,
            selected_track_id: String::new(),
            selected_run_id: String::new(),
            variant_profile: String::new(),
            approved_variant_profile: String::new(),
            audio_approved: false,
            transcription_approved: false,
            review: super::super::app_state::AudacityReviewState::default(),
            replace_existing: false,
            last_workflow_run_signature: String::new(),
            watch_poll_plan_pending: None,
            next_watch_poll: std::time::Instant::now(),
        };
        let mut scripts = ScriptUiState {
            artifact_io: Default::default(),
            bridge: None,
            catalog: Vec::new(),
            history: Vec::new(),
            stage: 0,
            selected_id: String::new(),
            inputs: Default::default(),
            plan: None,
            plan_pending: false,
            plan_project_id: String::new(),
            run: None,
            pending_approval: None,
            approval_sequence: 0,
            pending_approval_request_id: None,
            write_confirmed: false,
            catalog_requested: false,
            next_status_poll: std::time::Instant::now(),
        };
        let screen_rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 720.0));

        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(screen_rect),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE.inner_margin(egui::Margin::ZERO))
                    .show(ctx, |ui| {
                        audio_workbench_ui(
                            ui,
                            ctx,
                            &mut workspace,
                            &mut editor_ui,
                            "Projet test",
                            screen_rect,
                            &mut audacity,
                            &mut scripts,
                        );
                    });
            },
        );

        let mut texts: Vec<(String, egui::Pos2)> = Vec::new();
        fn walk_shapes(shape: &egui::epaint::Shape, out: &mut Vec<(String, egui::Pos2)>) {
            match shape {
                egui::epaint::Shape::Text(text) => {
                    out.push((text.galley.text().to_owned(), text.pos));
                }
                egui::epaint::Shape::Vec(vec) => {
                    for inner in vec {
                        walk_shapes(inner, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk_shapes(&clipped.shape, &mut texts);
        }

        let sources_tab = texts
            .iter()
            .find(|(text, _)| text == "Sources")
            .map(|(_, pos)| *pos)
            .expect("Sources tab should render in Audio workbench");
        assert!(
            sources_tab.y < 36.0,
            "Sources panel should start near y=0 without a top header band (got y={})",
            sources_tab.y
        );

        assert!(
            !texts
                .iter()
                .any(|(text, pos)| pos.y < 40.0 && (text == "Annuler" || text == "Rétablir")),
            "Annuler/Rétablir buttons must not be rendered in a top header band on Windows"
        );
        assert!(
            texts
                .iter()
                .any(|(text, pos)| pos.y > 300.0 && text.contains("Chronologie 01")),
            "Chronologie 01 selector should live in the Audio timeline toolbar on Windows"
        );
    }
}
