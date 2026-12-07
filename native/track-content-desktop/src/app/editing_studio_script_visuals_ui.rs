use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::{Duration, Instant},
};

use super::{
    app_state::{
        EditingStudioView, ScriptVisualCandidateImportMessage, ScriptVisualExternalRevisionMessage,
        ScriptVisualFileStatusMessage, ScriptVisualPreviewKey, ScriptVisualPreviewMessage,
        ScriptVisualPreviewPixels, ScriptVisualTransferActionMessage, ScriptVisualTransferMessage,
        ScriptVisualTransferTargetKey, ScriptVisualsCompactPanel, ScriptVisualsLoadMessage,
        ScriptVisualsSection, ScriptVisualsUiState,
    },
    editing_studio_theme::*,
    egui, panel_resize,
};
use crate::editing_studio::{
    AudioClipKind, Composition, CompositionAsset, CompositionAssetKind, CompositionTrack,
    ImageClip, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
    ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    ScriptVisualRecommendationRole, ScriptVisualSource, ScriptVisualToken,
    ScriptVisualTransferProvenance, ScriptVisualTransferReconciliation,
    ScriptVisualTransferRequest, ScriptVisualVoiceReference, StudioStore, TextAlignment, TextClip,
    TextClipBoxStyle, VideoClip, VisualCandidateKind, VisualDecision, VisualTimingBasis,
    Workspace as StudioWorkspace, cancel_script_visual_transfer_operation, char_slice, hash_file,
    reconcile_script_visual_transfer_operation, resume_script_visual_transfer_operation,
    script_sha256, snap_script_visual_time_to_frame, tokenize_script,
    transfer_script_visual_placement, undo_script_visual_transfer,
};

#[path = "editing_studio_script_visuals_ui/candidate_video_preview.rs"]
pub(super) mod candidate_video_preview;
#[path = "editing_studio_script_visuals_ui/gallery.rs"]
pub(super) mod gallery;
#[path = "editing_studio_script_visuals_ui/local_sources.rs"]
pub(super) mod local_sources;
#[path = "editing_studio_script_visuals_ui/script_sync.rs"]
mod script_sync;
#[path = "editing_studio_script_visuals_ui/timeline.rs"]
pub(super) mod timeline;
#[path = "editing_studio_script_visuals_ui/timeline_headers.rs"]
pub(super) mod timeline_headers;
#[path = "editing_studio_script_visuals_ui/timeline_toolbar.rs"]
pub(super) mod timeline_toolbar;
#[path = "editing_studio_script_visuals_ui/timeline_tracks.rs"]
pub(super) mod timeline_tracks;

const SCRIPT_PREVIEW_HEIGHT: f32 = 220.0;
const PANEL_EDGE_INSET: f32 = 6.0;
const EXTERNAL_REVISION_CONFLICT_ERROR: &str =
    "Une révision externe est disponible; le brouillon local est conservé.";

#[derive(Debug, PartialEq, Eq)]
enum ExternalRevisionAction {
    Reload,
    Wait,
    PreserveLocalDraft,
}

fn external_revision_action(
    state: &ScriptVisualsUiState,
    keyboard_input_active: bool,
) -> ExternalRevisionAction {
    if state.dirty {
        return ExternalRevisionAction::PreserveLocalDraft;
    }

    if busy_state(state)
        || state.loading
        || state.timeline_drag.is_some()
        || state.dragging_candidate_id.is_some()
        || state.candidate_video_preview.is_active()
        || state.transfer_journal_refresh_required
        || has_prepared_transfer_operation(state)
        || has_reconcile_transfer_operation(state)
        || keyboard_input_active
    {
        ExternalRevisionAction::Wait
    } else {
        ExternalRevisionAction::Reload
    }
}

fn retained_placement_selection(
    placements: &[ScriptVisualPlacement],
    selected_placement_id: Option<&str>,
) -> Option<String> {
    placements
        .iter()
        .find(|placement| Some(placement.placement_id.as_str()) == selected_placement_id)
        .map(|placement| placement.placement_id.clone())
}

pub(super) fn script_visuals_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    _sites_workspace: &mut crate::sites::Workspace,
    project_title: &str,
) -> Option<egui::Rect> {
    let project_id = workspace.project_id.clone();
    if project_id.trim().is_empty() {
        empty_project_ui(ui);
        return None;
    }
    {
        let state = &mut editor_ui.script_visuals;
        if state.project_id != project_id {
            local_sources::cancel_scan(state);
            state.gallery.cancel_downloads();
            if let Some(cancelled) = &state.candidate_import_cancel
                && !cancelled.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    state.candidate_import_generation =
                        state.candidate_import_generation.saturating_add(1);
                }
            if !state.project_id.is_empty() && (state.dirty || busy_state(state)) {
                let previous_project_id = state.project_id.clone();
                if busy_state(state) {
                    let _ = poll_io(&previous_project_id, state, ctx);
                    gallery::poll_downloads(&previous_project_id, state, ctx);
                }
                if state.dirty || busy_state(state) {
                    render_project_switch_guard(ui, state, &project_id, ctx);
                    return None;
                }
            }
            *state = ScriptVisualsUiState::default();
            state.project_id = project_id.clone();
        }
        if state.loaded_composition_id.is_none()
            && let Some(active_id) = workspace
                .composition
                .active
                .as_ref()
                .filter(|composition| composition.project_id == project_id)
                .map(|composition| composition.composition_id.clone())
        {
            state.loaded_composition_id = Some(active_id);
        }
        if !state.loaded && !state.loading && state.load_rx.is_none() {
            start_load(&project_id, state, ctx);
        }
        let reload_workspace_compositions = poll_io(&project_id, state, ctx);
        if reload_workspace_compositions {
            workspace.composition.request_reload(ctx);
        }
        poll_research_transfer(&project_id, state, workspace, ctx);
        sync_workspace_compositions(state, workspace);
        sync_chronology_document(&project_id, state, workspace, ctx);
        local_sources::poll_scan(&project_id, state, ctx);
        poll_candidate_file_status(state, ctx);
        poll_candidate_preview(state, ctx);
        poll_external_document_identity(&project_id, state, ctx);
        advance_batch_transfer(&project_id, state, ctx);
        gallery::poll_downloads(&project_id, state, ctx);

        if let Some(script) = state
            .document
            .as_ref()
            .map(|document| document.script_text())
        {
            let hash = script_sha256(script);
            if state.cached_script_sha256 != hash {
                refresh_word_cache_fields(
                    &mut state.cached_script_sha256,
                    &mut state.script_tokens,
                    script,
                    &mut state.word_range_start,
                    &mut state.word_range_end,
                );
            }
        }
    }

    if editor_ui.view != EditingStudioView::ScriptVisuals {
        return None;
    }

    let mut state = std::mem::take(&mut editor_ui.script_visuals);
    let mut view = editor_ui.view;
    let mut pending_open_composition_id =
        editor_ui.script_visuals_pending_open_composition_id.clone();

    let available_rect = ui.available_rect_before_wrap();
    let visible_bounds = ui.clip_rect().intersect(ctx.viewport_rect());
    let content_min = egui::pos2(
        available_rect.left().max(visible_bounds.left()),
        available_rect.top().max(visible_bounds.top()),
    );
    let content_size = egui::vec2(
        super::editing_studio_editor_ui::studio_content_width(ui, ctx),
        super::editing_studio_editor_ui::studio_content_height(ui, ctx),
    );
    let mut content_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(egui::Rect::from_min_size(content_min, content_size))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    let reader_rect = render_script_visuals_body(
        &mut content_ui,
        workspace,
        editor_ui,
        &mut state,
        &mut view,
        &mut pending_open_composition_id,
        &project_id,
        project_title,
        ctx,
    );

    editor_ui.script_visuals = state;
    editor_ui.view = view;
    editor_ui.script_visuals_pending_open_composition_id = pending_open_composition_id;
    reader_rect
}

#[allow(clippy::too_many_arguments)]
fn render_script_visuals_body(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    state: &mut ScriptVisualsUiState,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    project_id: &str,
    project_title: &str,
    ctx: &egui::Context,
) -> Option<egui::Rect> {
    let save_shortcut =
        ctx.input_mut(|input| input.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
    if save_shortcut
        && state.dirty
        && state.save_rx.is_none()
        && !busy_state(state)
        && !has_prepared_transfer_operation(state)
        && !state.external_revision_pending
    {
        start_save(project_id, state, ctx);
    }
    render_dirty_save_error(ui, state, project_id, ctx);
    if !state.dirty
        && let Some(error) = state.error.as_deref()
    {
        ui.colored_label(ERROR(), error);
    }
    if let Some(notice) = state.notice.as_deref() {
        ui.label(egui::RichText::new(notice).color(ACCENT()));
    }
    if state.loading {
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement du document indépendant et des montages disponibles…");
        });
        ctx.request_repaint_after(Duration::from_millis(150));
        return None;
    }
    if !state.loaded {
        ui.add_space(12.0);
        if ui.button("Réessayer le chargement").clicked() {
            state.error = None;
            start_load(project_id, state, ctx);
        }
        return None;
    }
    if state.transfer_journal_refresh_required {
        render_transfer_journal_refresh_guard(ui, state, ctx);
        return None;
    }
    if state.document.is_none() {
        let mut document = ScriptVisualDocument::new_for_composition(
            project_id,
            state.loaded_composition_id.as_deref(),
        );
        document.draft_text = Some(String::new());
        state.document = Some(document);
    }

    render_pending_transfer_recovery(ui, state, view, pending_open_composition_id, ctx);

    let busy = state.save_rx.is_some()
        || state.candidate_import_rx.is_some()
        || state.transfer_rx.is_some()
        || state.transfer_action_rx.is_some()
        || state.file_picker_rx.is_some()
        || state.batch_transfer_running
        || state.gallery.is_downloading();
    let transfer_pins_document = has_prepared_transfer_operation(state)
        || has_reconcile_transfer_operation(state)
        || state.transfer_journal_refresh_required;
    render_pending_source_import_confirmation(ctx, state, project_id);
    let import_sources = state
        .compositions
        .iter()
        .filter(|composition| {
            !composition.text_audio.script.trim().is_empty()
                || !composition.text_audio.passages.is_empty()
        })
        .cloned()
        .collect::<Vec<_>>();
    ui.horizontal_wrapped(|ui| {
        for (section, label) in [
            (ScriptVisualsSection::Visuals, "Visuels"),
            (ScriptVisualsSection::ScriptPassages, "Script & Passages"),
            (ScriptVisualsSection::Skills, "Skills"),
        ] {
            if ui
                .selectable_label(state.section == section, label)
                .clicked()
            {
                state.section = section;
            }
        }
        ui.label(
            egui::RichText::new(format!(
                "{} propositions · {} placements · {} à illustrer",
                state
                    .document
                    .as_ref()
                    .map_or(0, |document| document.candidates.len()),
                state
                    .document
                    .as_ref()
                    .map_or(0, |document| document.placements.len()),
                state.document.as_ref().map_or(0, |document| {
                    document
                        .passages
                        .iter()
                        .filter(|passage| passage.start_us.is_some())
                        .filter(|passage| {
                            !document.placements.iter().any(|placement| {
                                placement.review_state != ScriptVisualPlacementReviewState::Reserved
                                    && placement.passage_ids.contains(&passage.passage_id)
                            })
                        })
                        .count()
                })
            ))
            .small()
            .color(TEXT_MUTED()),
        );
        if let Some(document) = state.document.as_ref() {
            let active_comp = workspace
                .composition
                .active
                .as_ref()
                .filter(|comp| comp.project_id == project_id)
                .or_else(|| {
                    document.source.as_ref().and_then(|source| {
                        state
                            .compositions
                            .iter()
                            .find(|comp| comp.composition_id == source.composition_id)
                    })
                })
                .or_else(|| state.compositions.first());
            let receipts = state
                .transfer_receipts
                .values()
                .cloned()
                .collect::<Vec<_>>();
            let quality = crate::editing_studio::evaluate_script_visuals(
                document,
                active_comp,
                &receipts,
                None,
                false,
            );
            let is_free_mode = document.passages.is_empty() && document.voice_reference.is_none();
            let (badge_text, badge_color) = if is_free_mode && quality.passed {
                (
                    format!(
                        "Mode libre · {:.1} actifs/min · {} image(s) fixe(s)",
                        quality.metrics.distinct_assets_per_min,
                        quality.metrics.static_image_clips
                    ),
                    TEXT_MUTED(),
                )
            } else if quality.passed {
                (
                    format!(
                        "Qualité OK · {:.1} actifs/min · {} image(s) fixe(s)",
                        quality.metrics.distinct_assets_per_min,
                        quality.metrics.static_image_clips
                    ),
                    STATUS_SUCCESS(),
                )
            } else {
                let first_code = quality
                    .errors
                    .first()
                    .map_or("QUALITÉ", |err| err.code.as_str());
                (
                    format!(
                        "Contrôle qualité : {} erreur(s) ({first_code}) · {:.1} actifs/min",
                        quality.errors.len(),
                        quality.metrics.distinct_assets_per_min
                    ),
                    ERROR(),
                )
            };
            ui.label(egui::RichText::new(badge_text).small().color(badge_color));
        }
        ui.add_enabled_ui(
            !busy && !transfer_pins_document && !state.dirty && state.save_rx.is_none(),
            |ui| {
                ui.menu_button("Importer depuis un montage…", |ui| {
                    if import_sources.is_empty() {
                        ui.label(
                            egui::RichText::new(
                                "Aucun montage avec un script ou des passages à importer.",
                            )
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    } else {
                        for source in &import_sources {
                            if ui
                                .button(format!("{} · rév. {}", source.name, source.revision))
                                .clicked()
                            {
                                if script_visual_document_has_content(state.document.as_ref()) {
                                    state.pending_source_import = Some(source.clone());
                                } else {
                                    import_script_visual_copy(state, source, project_id, ctx);
                                }
                                ui.close();
                            }
                        }
                    }
                });
            },
        );
    });
    let mut reader_rect = None;
    ui.add_enabled_ui(!busy && !transfer_pins_document, |ui| {
        if !ctx.wants_keyboard_input()
            && let Some(mut document) = state.document.take()
        {
            let (undo_pressed, redo_pressed, split_pressed, delete_pressed) = ctx.input_mut(|i| {
                let undo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z);
                let redo = i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)
                    || i.consume_key(
                        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                        egui::Key::Z,
                    );
                let split = i.consume_key(egui::Modifiers::COMMAND, egui::Key::B);
                let delete = i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
                (undo, redo, split, delete)
            });
            let comp_selected = workspace.composition.selected_clip_id.is_some();
            if undo_pressed {
                let prefer_comp = comp_selected
                    || (state.undo_stack.is_empty() && workspace.composition.can_undo());
                if prefer_comp && workspace.composition.can_undo() {
                    workspace.composition.undo();
                    ctx.request_repaint();
                } else if undo_document(state, &mut document) {
                    ctx.request_repaint();
                } else if workspace.composition.can_undo() {
                    workspace.composition.undo();
                    ctx.request_repaint();
                }
            } else if redo_pressed {
                let prefer_comp = comp_selected
                    || (state.redo_stack.is_empty() && workspace.composition.can_redo());
                if prefer_comp && workspace.composition.can_redo() {
                    workspace.composition.redo();
                    ctx.request_repaint();
                } else if redo_document(state, &mut document) {
                    ctx.request_repaint();
                } else if workspace.composition.can_redo() {
                    workspace.composition.redo();
                    ctx.request_repaint();
                }
            } else if split_pressed {
                let handled = if comp_selected {
                    workspace.composition.split_selected()
                } else if !state.research_track_locked {
                    timeline_toolbar::split_selected_placement(
                        &mut document,
                        state,
                        workspace.composition.playhead_us.max(0),
                    )
                } else {
                    false
                };
                if handled {
                    ctx.request_repaint();
                }
            } else if delete_pressed {
                let handled = if comp_selected {
                    workspace.composition.remove_selected()
                } else if !state.research_track_locked {
                    timeline_toolbar::delete_selected_placement(&mut document, state)
                } else {
                    false
                };
                if handled {
                    ctx.request_repaint();
                }
            }
            state.document = Some(document);
        }

        let total_height = super::editing_studio_editor_ui::studio_content_height(ui, ctx);
        let available_width = super::editing_studio_editor_ui::studio_content_width(ui, ctx);
        ui.set_max_width(available_width);
        ui.set_max_height(total_height);
        let splitter_reserve = 8.0 + ui.spacing().item_spacing.y * 2.0;
        let minimum_timeline_height = 190.0;
        let maximum_timeline_height =
            (total_height - 200.0 - splitter_reserve).max(minimum_timeline_height);
        let timeline_h = state
            .timeline_height
            .clamp(minimum_timeline_height, maximum_timeline_height);
        state.timeline_height = timeline_h;
        let top_height = (total_height - timeline_h - splitter_reserve).max(160.0);
        let (top_rect, _) = ui.allocate_exact_size(
            egui::vec2(available_width, top_height),
            egui::Sense::hover(),
        );
        let mut top_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("script-visuals-top-section", state.section))
                .max_rect(top_rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        top_ui.set_clip_rect(ui.clip_rect().intersect(top_rect));

        if state.section == ScriptVisualsSection::ScriptPassages {
            egui::ScrollArea::vertical()
                .id_salt("script-visuals-script-panel")
                .auto_shrink([false, false])
                .max_height(top_height)
                .show(&mut top_ui, |ui| {
                    render_script_panel(ui, ctx, state, workspace, view)
                });
        } else if state.section == ScriptVisualsSection::Skills {
            egui::Frame::group(top_ui.style())
                .fill(PANEL())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .inner_margin(egui::Margin::same(12))
                .show(&mut top_ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    super::editing_studio_skills_ui::visual_research_skills_panel_contents(
                        ui, ctx, workspace, editor_ui, state,
                    );
                });
        } else {
            let widths = panel_resize::resolve_script_visuals_widths(
                available_width,
                state.gallery_width_override,
                state.inspector_width_override,
            );
            if !widths.columns_fit {
                reader_rect = render_script_visuals_compact(
                    &mut top_ui,
                    ctx,
                    state,
                    workspace,
                    project_id,
                    editor_ui,
                    project_title,
                    view,
                    pending_open_composition_id,
                    top_height,
                );
            } else {
                let mut body = top_ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(("script-visuals-columns", state.section))
                        .max_rect(top_rect)
                        .layout(egui::Layout::left_to_right(egui::Align::Min)),
                );
                body.spacing_mut().item_spacing.x = 0.0;

                // Colonne 1 — Galerie visuelle.
                let gallery_rect = egui::Rect::from_min_size(
                    body.cursor().min,
                    egui::vec2(widths.gallery, top_height),
                );
                let gallery_panel_rect = gallery_rect.shrink2(egui::vec2(PANEL_EDGE_INSET, 0.0));
                let mut gallery_ui = body.new_child(
                    egui::UiBuilder::new()
                        .id_salt("script-visuals-gallery-column")
                        .max_rect(gallery_panel_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                gallery_ui.set_clip_rect(
                    gallery_ui.clip_rect().intersect(gallery_panel_rect),
                );
                render_gallery_panel(&mut gallery_ui, state, workspace, project_id, ctx);
                body.advance_cursor_after_rect(gallery_rect);

                let gallery_resize_delta = panel_resize::vertical_panel_resize_handle(
                    &mut body,
                    ctx,
                    "script-visuals-gallery-width-resize-handle",
                    "Redimensionner la largeur de la Galerie visuelle",
                    "Glisser vers la droite élargit la Galerie; vers la gauche, la réduit.",
                );

                // Colonne 2 — Lecteur vidéo partagé, pleine hauteur.
                let center_rect = egui::Rect::from_min_size(
                    body.cursor().min,
                    egui::vec2(widths.preview, top_height),
                );
                let center_panel_rect = center_rect.shrink2(egui::vec2(PANEL_EDGE_INSET, 0.0));
                let mut center_ui = body.new_child(
                    egui::UiBuilder::new()
                        .id_salt("script-visuals-preview-column")
                        .max_rect(center_panel_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                reader_rect = super::editing_studio_composition_ui::preview_panel(
                    &mut center_ui,
                    ctx,
                    workspace,
                    editor_ui,
                    project_title,
                    center_panel_rect.width() < 460.0,
                    top_height,
                )
                .map(|rect| rect.intersect(center_panel_rect))
                .filter(|rect| {
                    rect.is_positive() && rect.width() >= 40.0 && rect.height() >= 40.0
                });
                body.advance_cursor_after_rect(center_rect);

                let inspector_resize_delta = panel_resize::vertical_panel_resize_handle(
                    &mut body,
                    ctx,
                    "script-visuals-inspector-width-resize-handle",
                    "Redimensionner la largeur de l'Inspecteur",
                    "Glisser vers la droite réduit l'Inspecteur; vers la gauche, l'élargit.",
                );

                // Colonne 3 — Inspecteur narratif, fiche et transfert.
                let inspector_rect = egui::Rect::from_min_size(
                    body.cursor().min,
                    egui::vec2(widths.inspector, top_height),
                );
                let inspector_panel_rect =
                    inspector_rect.shrink2(egui::vec2(PANEL_EDGE_INSET, 0.0));
                let mut inspector_ui = body.new_child(
                    egui::UiBuilder::new()
                        .id_salt("script-visuals-inspector-column")
                        .max_rect(inspector_panel_rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                inspector_ui.set_clip_rect(
                    inspector_ui.clip_rect().intersect(inspector_panel_rect),
                );
                render_narrative_inspector(
                    &mut inspector_ui,
                    state,
                    workspace,
                    view,
                    pending_open_composition_id,
                    ctx,
                );
                body.advance_cursor_after_rect(inspector_rect);

                if let Some(delta) = gallery_resize_delta {
                    let max_width = panel_resize::maximum_panel_width(
                        available_width,
                        widths.inspector,
                        2,
                        panel_resize::SCRIPT_VISUALS_PREVIEW_MIN_WIDTH,
                        panel_resize::SCRIPT_VISUALS_GALLERY_MIN_WIDTH,
                        panel_resize::SCRIPT_VISUALS_GALLERY_MAX_WIDTH,
                    );
                    let new_width = (widths.gallery + delta).clamp(
                        panel_resize::SCRIPT_VISUALS_GALLERY_MIN_WIDTH,
                        max_width,
                    );
                    if (new_width - widths.gallery).abs() > f32::EPSILON {
                        state.gallery_width_override = Some(new_width);
                        ctx.request_repaint();
                    }
                }
                if let Some(delta) = inspector_resize_delta {
                    let max_width = panel_resize::maximum_panel_width(
                        available_width,
                        widths.gallery,
                        2,
                        panel_resize::SCRIPT_VISUALS_PREVIEW_MIN_WIDTH,
                        panel_resize::SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH,
                        panel_resize::SCRIPT_VISUALS_INSPECTOR_MAX_WIDTH,
                    );
                    let new_width = (widths.inspector - delta).clamp(
                        panel_resize::SCRIPT_VISUALS_INSPECTOR_MIN_WIDTH,
                        max_width,
                    );
                    if (new_width - widths.inspector).abs() > f32::EPSILON {
                        state.inspector_width_override = Some(new_width);
                        ctx.request_repaint();
                    }
                }
            }
        }

        if let Some(mut document) = state.document.take() {
            let _ = timeline::render(
                ui,
                state,
                editor_ui,
                &mut document,
                workspace,
                ctx,
                maximum_timeline_height,
                project_title,
            );
            state.document = Some(document);
        }
    });
    if editor_ui.visual_research_skill_guide_open.is_some() {
        super::editing_studio_skills_ui::visual_research_skill_guide_modal(
            ui, ctx, workspace, editor_ui, state,
        );
        reader_rect = None;
    }
    if state.dirty
        && state.error.is_none()
        && state.save_rx.is_none()
        && !busy_state(state)
        && !state.external_revision_pending
        && !has_prepared_transfer_operation(state)
        && state.save_due.is_some_and(|due| due <= Instant::now())
    {
        start_save(project_id, state, ctx);
    }
    if busy {
        ctx.request_repaint_after(Duration::from_millis(150));
    }
    if state.dirty && state.save_due.is_some() {
        ctx.request_repaint_after(Duration::from_millis(150));
    }
    reader_rect
}

fn empty_project_ui(ui: &mut egui::Ui) {
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.heading("Aucun projet actif");
            ui.label("Sélectionne un projet pour créer son document de recherche visuelle.");
        });
}

fn render_gallery_panel(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    project_id: &str,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            gallery::render(ui, state, &mut document, workspace, project_id, ctx)
        });
    state.document = Some(document);
}

#[allow(clippy::too_many_arguments)]
fn render_script_visuals_compact(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    project_id: &str,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    project_title: &str,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    top_height: f32,
) -> Option<egui::Rect> {
    ui.horizontal(|ui| {
        for (panel, label) in [
            (ScriptVisualsCompactPanel::Gallery, "Galerie"),
            (ScriptVisualsCompactPanel::Preview, "Lecteur"),
            (ScriptVisualsCompactPanel::Inspector, "Inspecteur"),
        ] {
            let selected = state.compact_panel == panel;
            if ui
                .selectable_label(
                    selected,
                    egui::RichText::new(label).small().color(if selected {
                        ACCENT()
                    } else {
                        TEXT_MUTED()
                    }),
                )
                .clicked()
            {
                state.compact_panel = panel;
            }
        }
    });
    ui.add_space(4.0);

    let panel_width = ui.available_width();
    let panel_height = (top_height - 30.0).max(100.0);
    let (panel_rect, _) = ui.allocate_exact_size(
        egui::vec2(panel_width, panel_height),
        egui::Sense::hover(),
    );
    let mut panel_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("script-visuals-compact-panel", state.compact_panel))
            .max_rect(panel_rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    panel_ui.set_clip_rect(panel_ui.clip_rect().intersect(panel_rect));

    let mut reader_rect = None;
    match state.compact_panel {
        ScriptVisualsCompactPanel::Gallery => {
            render_gallery_panel(&mut panel_ui, state, workspace, project_id, ctx)
        }
        ScriptVisualsCompactPanel::Preview => {
            reader_rect = super::editing_studio_composition_ui::preview_panel(
                &mut panel_ui,
                ctx,
                workspace,
                editor_ui,
                project_title,
                panel_rect.width() < 460.0,
                panel_height,
            );
        }
        ScriptVisualsCompactPanel::Inspector => render_narrative_inspector(
            &mut panel_ui,
            state,
            workspace,
            view,
            pending_open_composition_id,
            ctx,
        ),
    }

    reader_rect
        .map(|rect| rect.intersect(panel_rect))
        .filter(|rect| rect.is_positive() && rect.width() >= 40.0 && rect.height() >= 40.0)
}

pub(crate) fn place_candidate_on_timeline(
    workspace: &mut StudioWorkspace,
    candidate: &ScriptVisualCandidate,
    document: &ScriptVisualDocument,
) {
    place_candidate_on_track(workspace, candidate, document, None);
}

pub(super) fn ensure_candidate_in_document(
    document: &mut ScriptVisualDocument,
    state: &ScriptVisualsUiState,
    candidate_id: &str,
) -> Option<ScriptVisualCandidate> {
    if let Some(existing) = document.candidate(candidate_id).cloned() {
        return Some(existing);
    }
    let shared = state
        .project_candidates
        .iter()
        .find(|candidate| candidate.candidate_id == candidate_id)?
        .clone();
    document.candidates.push(shared.clone());
    Some(shared)
}

pub(crate) fn place_candidate_on_track(
    workspace: &mut StudioWorkspace,
    candidate: &ScriptVisualCandidate,
    document: &ScriptVisualDocument,
    requested_track_id: Option<&str>,
) {
    place_candidate_on_track_at(workspace, candidate, document, requested_track_id, None);
}

pub(crate) fn place_candidate_on_track_at(
    workspace: &mut StudioWorkspace,
    candidate: &ScriptVisualCandidate,
    document: &ScriptVisualDocument,
    requested_track_id: Option<&str>,
    requested_start_us: Option<i64>,
) {
    if workspace.composition.read_only() {
        return;
    }
    let selected_track_id = workspace.composition.selected_track_id.clone();
    let Some(active) = workspace.composition.active.as_ref() else {
        return;
    };
    let resolved_track_id = requested_track_id
        .filter(|id| active.tracks.iter().any(|t| t.track_id == *id && !t.locked))
        .or_else(|| {
            selected_track_id
                .as_deref()
                .filter(|id| active.tracks.iter().any(|t| t.track_id == *id && !t.locked))
        })
        .or_else(|| {
            active
                .tracks
                .iter()
                .find(|t| !t.locked)
                .map(|t| t.track_id.as_str())
        })
        .map(str::to_owned);

    workspace.composition.snapshot_undo();
    let Some(composition) = workspace.composition.active.as_mut() else {
        return;
    };
    let track_id = if let Some(existing) = resolved_track_id {
        existing
    } else {
        let new_track_id = format!("track-{}", uuid::Uuid::new_v4());
        composition.tracks.push(CompositionTrack {
            track_id: new_track_id.clone(),
            name: format!("Piste {}", composition.tracks.len() + 1),
            locked: false,
            visible: true,
            muted: false,
        });
        new_track_id
    };

    let (start_us, duration_us) = if let Some(drop_start) = requested_start_us {
        let duration = candidate
            .passage_ids
            .first()
            .and_then(|passage_id| {
                document
                    .passages
                    .iter()
                    .find(|p| &p.passage_id == passage_id)
            })
            .and_then(|p| match (p.start_us, p.end_us) {
                (Some(s), Some(e)) if e > s => Some((e - s).max(1_000_000)),
                _ => None,
            })
            .or(candidate.display_duration_us)
            .unwrap_or(5_000_000);
        (drop_start.max(0), duration)
    } else {
        candidate
            .passage_ids
            .first()
            .and_then(|passage_id| {
                document
                    .passages
                    .iter()
                    .find(|p| &p.passage_id == passage_id)
            })
            .and_then(|p| match (p.start_us, p.end_us) {
                (Some(s), Some(e)) if e > s => Some((s, (e - s).max(1_000_000))),
                (Some(s), _) => Some((s, candidate.display_duration_us.unwrap_or(5_000_000))),
                _ => None,
            })
            .unwrap_or_else(|| {
                let start = (workspace.current_time_seconds.max(0.0) * 1_000_000.0).round() as i64;
                let duration = candidate.display_duration_us.unwrap_or(5_000_000);
                (start, duration)
            })
    };

    if !candidate.media_path.is_empty() {
        let asset_id = if let Some(existing) = composition
            .assets
            .iter()
            .find(|a| a.path == candidate.media_path)
        {
            existing.asset_id.clone()
        } else {
            let new_asset_id = format!("asset-{}", uuid::Uuid::new_v4());
            let kind = if candidate.kind == VisualCandidateKind::Video {
                CompositionAssetKind::Video
            } else {
                CompositionAssetKind::Image
            };
            composition.assets.push(CompositionAsset {
                asset_id: new_asset_id.clone(),
                kind,
                name: candidate.title.clone(),
                path: candidate.media_path.clone(),
                sha256: candidate.media_sha256.clone(),
                duration_us,
                width: candidate.media_width,
                height: candidate.media_height,
                fps_num: candidate.media_fps_num,
                fps_den: candidate.media_fps_den.max(1),
                waveform_path: None,
            });
            new_asset_id
        };

        if candidate.kind == VisualCandidateKind::Video {
            composition.video_clips.push(VideoClip {
                clip_id: format!("clip-{}", uuid::Uuid::new_v4()),
                asset_id,
                track_id,
                start_us,
                source_in_us: 0,
                duration_us,
            });
        } else {
            composition.image_clips.push(ImageClip {
                clip_id: format!("clip-{}", uuid::Uuid::new_v4()),
                asset_id,
                track_id,
                start_us,
                duration_us,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
    } else {
        composition.text_clips.push(TextClip {
            clip_id: format!("clip-{}", uuid::Uuid::new_v4()),
            track_id,
            start_us,
            duration_us,
            text: format!("💡 {}", candidate.title),
            font_size_px: 32.0,
            color_hex: "#ffffff".into(),
            x_percent: 0.5,
            y_percent: 0.5,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: Some(TextClipBoxStyle {
                background_color_hex: Some("#1e293b".into()),
                border_color_hex: Some("#00f0ff".into()),
                border_width_px: Some(2.0),
                corner_radius_px: Some(8.0),
                padding_x_px: Some(16.0),
                padding_y_px: Some(8.0),
                ..Default::default()
            }),
        });
    }

    composition.revision = composition.revision.saturating_add(1);
    workspace.composition.bump_edit_revision();
    workspace.composition.dirty = true;
    timeline::seek_playhead(workspace, start_us);
}

fn render_narrative_inspector(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("script-visuals-narrative-inspector")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let selected_candidate = state
                        .selected_candidate_id
                        .as_deref()
                        .and_then(|candidate_id| document.candidate(candidate_id))
                        .cloned();
                    let candidate_locked = selected_candidate.as_ref().is_some_and(|candidate| {
                        candidate_is_locked(state, &document, &candidate.candidate_id)
                    });
                    if let Some(candidate) = selected_candidate.as_ref() {
                        ui.horizontal_wrapped(|ui| {
                            ui.heading("Détails du visuel");
                            ui.label(
                                egui::RichText::new(candidate.kind.label())
                                    .small()
                                    .color(ACCENT()),
                            );
                            if candidate_locked {
                                ui.label(
                                    egui::RichText::new("transfert reçu · fiche figée")
                                        .small()
                                        .color(ACCENT()),
                                );
                            }
                        });
                        ui.label(egui::RichText::new(&candidate.title).strong());
                        let origin = match candidate.origin {
                            ScriptVisualOrigin::Agent => "Agent",
                            ScriptVisualOrigin::UserSubmitted => "Soumis par vous",
                            ScriptVisualOrigin::Unknown => "Origine inconnue",
                        };
                        let role = match candidate.recommendation_role {
                            ScriptVisualRecommendationRole::Recommended => "Recommandé",
                            ScriptVisualRecommendationRole::Alternative => "Alternative",
                            ScriptVisualRecommendationRole::Unspecified => "Rôle non spécifié",
                        };
                        let mut badge = format!("{origin} · {role}");
                        if let Some(duration) = candidate.display_duration_us {
                            badge.push_str(&format!(
                                " · Durée suggérée · {:.3} s",
                                duration as f64 / 1_000_000.0
                            ));
                        }
                        ui.label(egui::RichText::new(badge).small().color(ACCENT()));
                        ui.add_space(6.0);
                        if ui
                            .button(
                                egui::RichText::new("Placer sur la piste active de la timeline")
                                    .strong()
                                    .color(ACCENT()),
                            )
                            .clicked()
                        {
                            place_candidate_on_timeline(workspace, candidate, &document);
                            sync_workspace_compositions(state, workspace);
                            state.notice = Some(format!(
                                "Visuel '{}' placé sur la piste active de la timeline.",
                                candidate.title
                            ));
                        }
                        ui.add_space(6.0);
                    }
                    let placement = state
                        .selected_placement_id
                        .as_deref()
                        .and_then(|selected| {
                            document
                                .placements
                                .iter()
                                .find(|placement| placement.placement_id == selected)
                        })
                        .cloned();
                    if let Some(placement) = placement.as_ref() {
                        ui.horizontal_wrapped(|ui| {
                            ui.heading("Inspecteur narratif");
                            let state_label = match placement.review_state {
                                ScriptVisualPlacementReviewState::Proposed => "À valider",
                                ScriptVisualPlacementReviewState::Approved => "Plan validé",
                                ScriptVisualPlacementReviewState::Reserved => "En réserve",
                            };
                            ui.label(egui::RichText::new(state_label).small().color(ACCENT()));
                        });
                        if let Some(candidate_id) = state.selected_candidate_id.as_deref()
                            && candidate_id != placement.candidate_id
                        {
                            let target_title = document
                                .candidate(&placement.candidate_id)
                                .map_or("Visuel actuel", |candidate| candidate.title.as_str());
                            let replacement_title = document
                                .candidate(candidate_id)
                                .map_or("sélection", |candidate| candidate.title.as_str());
                            ui.label(
                                egui::RichText::new(format!(
                                    "Cible du remplacement · {target_title} → {replacement_title}"
                                ))
                                .small()
                                .color(ACCENT()),
                            );
                        }
                        ui.label(format!(
                            "Plan · {:.3}–{:.3} s · {}",
                            placement.start_us as f64 / 1_000_000.0,
                            placement.end_us as f64 / 1_000_000.0,
                            placement.timing_basis.label(),
                        ));
                        if placement.timing_needs_review {
                            ui.colored_label(WARNING(), "Minutage à vérifier avant validation ou transfert.");
                        }
                        ui.horizontal_wrapped(|ui| {
                            if placement.review_state != ScriptVisualPlacementReviewState::Approved
                                && ui.button("Valider ce plan").clicked()
                                && crate::editing_studio::apply_script_visual_edit(
                                    &mut document,
                                    &crate::editing_studio::ScriptVisualEdit::SetPlacementReviewState {
                                        placement_id: placement.placement_id.clone(),
                                        review_state: ScriptVisualPlacementReviewState::Approved,
                                    },
                                    None,
                                )
                                .is_ok()
                                {
                                    mark_dirty(state);
                                }
                            if placement.review_state != ScriptVisualPlacementReviewState::Reserved
                                && ui.button("Réserver").clicked()
                                && crate::editing_studio::apply_script_visual_edit(
                                    &mut document,
                                    &crate::editing_studio::ScriptVisualEdit::SetPlacementReviewState {
                                        placement_id: placement.placement_id.clone(),
                                        review_state: ScriptVisualPlacementReviewState::Reserved,
                                    },
                                    None,
                                )
                                .is_ok()
                                {
                                    mark_dirty(state);
                                }
                            if placement.review_state == ScriptVisualPlacementReviewState::Reserved
                                && ui.button("Remettre dans les plans actifs").clicked()
                                && crate::editing_studio::apply_script_visual_edit(
                                    &mut document,
                                    &crate::editing_studio::ScriptVisualEdit::SetPlacementReviewState {
                                        placement_id: placement.placement_id.clone(),
                                        review_state: ScriptVisualPlacementReviewState::Proposed,
                                    },
                                    None,
                                )
                                .is_ok()
                                {
                                    mark_dirty(state);
                                }
                            if let Some(candidate_id) = state.selected_candidate_id.clone()
                                && candidate_id != placement.candidate_id
                                && ui.button("Remplacer avec la sélection").clicked()
                            {
                                timeline::replace_placement_candidate(
                                    &mut document,
                                    state,
                                    &placement.placement_id,
                                    &candidate_id,
                                );
                            }
                        });
                        if let Some(passage) = placement
                            .passage_ids
                            .first()
                            .and_then(|passage_id| document.passage(passage_id))
                        {
                            render_inspector_passage(ui, passage, workspace.composition.playhead_us);
                        }
                    } else {
                        ui.heading("Inspecteur narratif");
                        if state.selected_candidate_id.is_none() {
                            ui.label(
                                "Sélectionne un visuel pour lire son passage, sa source et son rôle.",
                            );
                        }
                    }

                    if let Some(candidate) = selected_candidate.as_ref() {
                        if placement.is_none()
                            && let Some(passage) = candidate
                                .passage_ids
                                .first()
                                .and_then(|passage_id| document.passage(passage_id))
                            {
                                render_inspector_passage(
                                    ui,
                                    passage,
                                    workspace.composition.playhead_us,
                                );
                            }
                        if let Some(rationale) = candidate
                            .rationale
                            .as_deref()
                            .filter(|value| !value.trim().is_empty())
                        {
                            ui.label(egui::RichText::new("Pourquoi ce visuel").strong());
                            ui.label(rationale);
                        }
                        if !candidate.source_url.trim().is_empty() {
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!(
                                        "Source · {}",
                                        candidate.source_url
                                    ))
                                    .small()
                                    .color(TEXT_MUTED()),
                                )
                                .truncate(),
                            )
                            .on_hover_text(&candidate.source_url);
                        }
                        if placement.is_none() {
                            let candidate_id = candidate.candidate_id.clone();
                            let candidate_passage_id = candidate.passage_ids.first().cloned();
                            let timed_passage = candidate
                                .passage_ids
                                .first()
                                .and_then(|id| document.passage(id))
                                .and_then(|passage| Some((passage.start_us?, passage.end_us?)));
                            if let Some((start, end)) = timed_passage
                                && ui.button("Créer un plan depuis ce passage").clicked()
                                && let Some(passage_id) = candidate_passage_id
                            {
                                timeline::add_candidate_to_passage(
                                    &mut document,
                                    state,
                                    &candidate_id,
                                    &passage_id,
                                    start,
                                    end,
                                    workspace,
                                );
                            }
                        }
                        ui.add_space(4.0);
                        if candidate.kind == VisualCandidateKind::Video {
                            candidate_video_preview::render(ui, state, candidate, ctx);
                        } else {
                            render_candidate_media_preview(
                                ui,
                                state,
                                candidate,
                                !candidate_locked,
                                ctx,
                            );
                        }
                        render_candidate_metadata(ui, state, &mut document, ctx);
                    }
                    render_placement_and_transfer(
                        ui,
                        state,
                        &mut document,
                        workspace,
                        view,
                        pending_open_composition_id,
                        ctx,
                    );
                });
        });
    state.document = Some(document);
}

fn render_inspector_passage(ui: &mut egui::Ui, passage: &ScriptVisualPassage, playhead_us: i64) {
    ui.label(egui::RichText::new("Passage lié").strong());
    ui.label(
        egui::RichText::new(format!(
            "{} · {}–{} · {}",
            passage
                .timing_basis
                .map_or("temps inconnus", VisualTimingBasis::label),
            passage.start_us.map_or_else(
                || "—".into(),
                |value| format!("{:.3} s", value as f64 / 1_000_000.0)
            ),
            passage.end_us.map_or_else(
                || "—".into(),
                |value| format!("{:.3} s", value as f64 / 1_000_000.0)
            ),
            if passage.timing_needs_review
                || passage.timing_basis == Some(VisualTimingBasis::Estimated)
            {
                "à vérifier"
            } else {
                "confirmé"
            },
        ))
        .small()
        .color(
            if passage.timing_needs_review
                || passage.timing_basis == Some(VisualTimingBasis::Estimated)
            {
                WARNING()
            } else {
                TEXT_MUTED()
            },
        ),
    );
    if !passage.meaning.trim().is_empty() {
        ui.label(egui::RichText::new("Sens éditorial").strong());
        ui.label(&passage.meaning);
    }
    if !passage.intent.trim().is_empty() {
        ui.label(egui::RichText::new("Intention").strong());
        ui.label(&passage.intent);
    }
    let chars = passage.text.chars().collect::<Vec<_>>();
    ui.horizontal_wrapped(|ui| {
        let mut cursor = 0usize;
        for cue in &passage.word_cues {
            let start = cue
                .start_char
                .saturating_sub(passage.start_char)
                .min(chars.len());
            let end = cue
                .end_char
                .saturating_sub(passage.start_char)
                .min(chars.len());
            if cursor < start {
                ui.label(chars[cursor..start].iter().collect::<String>());
            }
            let timed = cue
                .start_us
                .zip(cue.end_us)
                .is_some_and(|(start_us, end_us)| {
                    !passage.needs_review
                        && !passage.timing_needs_review
                        && start_us >= passage.start_us.unwrap_or(0)
                        && end_us <= passage.end_us.unwrap_or(i64::MAX)
                });
            let active = timed
                && cue
                    .start_us
                    .zip(cue.end_us)
                    .is_some_and(|(start_us, end_us)| (start_us..end_us).contains(&playhead_us));
            ui.label(
                egui::RichText::new(chars[start..end].iter().collect::<String>())
                    .strong()
                    .background_color(if active {
                        TIMELINE_HIGHLIGHT_BG()
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .color(if active {
                        TIMELINE_HIGHLIGHT_TEXT()
                    } else if cue.key {
                        ACCENT()
                    } else {
                        ui.visuals().text_color()
                    }),
            );
            cursor = end.max(cursor);
        }
        if cursor < chars.len() {
            ui.label(chars[cursor..].iter().collect::<String>());
        }
    });
}

pub(super) fn render_global_transfer_controls(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
    ctx: &egui::Context,
) {
    if state.batch_transfer_running {
        let completed = state
            .batch_transfer_total
            .saturating_sub(state.batch_transfer_queue.len())
            .saturating_sub(usize::from(state.batch_transfer_current.is_some()));
        ui.label(
            egui::RichText::new(format!(
                "Transferts séquentiels · {completed}/{} · {} échec(s)",
                state.batch_transfer_total,
                state.batch_transfer_failures.len()
            ))
            .small()
            .color(ACCENT()),
        );
        return;
    }
    if !state.batch_transfer_failures.is_empty() {
        ui.collapsing(
            format!(
                "{} échec(s) du dernier transfert global",
                state.batch_transfer_failures.len()
            ),
            |ui| {
                for (placement_id, error) in &state.batch_transfer_failures {
                    ui.colored_label(
                        WARNING(),
                        format!("{} · {error}", &placement_id[..8.min(placement_id.len())]),
                    );
                }
            },
        );
    }
    let eligible = eligible_batch_transfer_ids(state, document);
    if eligible.is_empty() {
        ui.label(
            egui::RichText::new("0 plan validé éligible")
                .small()
                .color(TEXT_MUTED()),
        );
        return;
    }
    ui.checkbox(
        &mut state.batch_transfer_mapping_confirmed,
        "Reprendre ces bornes dans le montage cible",
    );
    if ui
        .add_enabled(
            state.batch_transfer_mapping_confirmed
                && !state.dirty
                && state.transfer_rx.is_none()
                && !state.loading
                && !state.transfer_journal_refresh_required,
            egui::Button::new(format!("Tout transférer · {}", eligible.len())),
        )
        .clicked()
    {
        state.batch_transfer_queue = eligible.into();
        state.batch_transfer_total = state.batch_transfer_queue.len();
        state.batch_transfer_failures.clear();
        state.batch_transfer_current = None;
        state.batch_transfer_running = true;
        state.batch_transfer_mapping_confirmed = false;
        state.notice = Some(
            "Les plans validés seront transférés un par un; chaque reçu ou échec restera visible."
                .into(),
        );
        advance_batch_transfer(&document.project_id, state, ctx);
    }
}

fn eligible_batch_transfer_ids(
    state: &ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) -> Vec<String> {
    if state.dirty
        || state.transfer_rx.is_some()
        || state.transfer_action_rx.is_some()
        || state.loading
        || state.transfer_journal_refresh_required
        || has_prepared_transfer_operation(state)
        || has_reconcile_transfer_operation(state)
    {
        return Vec::new();
    }
    let Some(composition) = state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id)
    else {
        return Vec::new();
    };
    if !composition
        .tracks
        .iter()
        .any(|track| track.track_id == state.destination_track_id && track.visible && !track.locked)
    {
        return Vec::new();
    }
    document
        .placements
        .iter()
        .filter(|placement| placement.review_state == ScriptVisualPlacementReviewState::Approved)
        .filter(|placement| {
            receipt_for_placement(state, &placement.placement_id).is_none()
                && operation_for_placement(state, &placement.placement_id).is_none()
                && !placement.timing_needs_review
                && !placement_has_stale_voice_timing(document, placement, &state.compositions)
                && !placement.passage_ids.iter().any(|id| {
                    document.passage(id).is_some_and(|passage| {
                        passage.needs_review
                            || passage.timing_needs_review
                            || passage.decision != VisualDecision::Unresolved
                    })
                })
                && document
                    .candidate(&placement.candidate_id)
                    .is_some_and(|candidate| {
                        candidate.kind.can_transfer()
                            && candidate.rights_declared()
                            && candidate.media_is_fingerprintable()
                            && (candidate.kind != VisualCandidateKind::Video
                                || candidate.media_duration_us
                                    >= placement
                                        .source_in_us
                                        .saturating_add(placement.end_us - placement.start_us))
                    })
        })
        .map(|placement| placement.placement_id.clone())
        .collect()
}

fn advance_batch_transfer(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    if !state.batch_transfer_running
        || state.batch_transfer_current.is_some()
        || state.transfer_rx.is_some()
        || state.transfer_action_rx.is_some()
        || state.loading
        || state.transfer_journal_refresh_required
    {
        return;
    }
    let Some(placement_id) = state.batch_transfer_queue.pop_front() else {
        state.batch_transfer_running = false;
        state.batch_transfer_mapping_confirmed = false;
        let succeeded = state
            .batch_transfer_total
            .saturating_sub(state.batch_transfer_failures.len());
        state.notice = Some(format!(
            "Transfert global terminé · {succeeded}/{} plan(s) confirmé(s) · {} échec(s). Les reçus restent associés à leurs placements.",
            state.batch_transfer_total,
            state.batch_transfer_failures.len()
        ));
        return;
    };
    state.batch_transfer_current = Some(placement_id.clone());
    let request = state
        .document
        .as_ref()
        .ok_or_else(|| "Le document Visuels a disparu.".to_owned())
        .and_then(|document| batch_transfer_request(project_id, state, document, &placement_id));
    match request {
        Ok(request) => {
            start_transfer(request, state, ctx);
            if state.transfer_rx.is_none() {
                let error = state
                    .error
                    .clone()
                    .unwrap_or_else(|| "Le worker de transfert n’a pas démarré.".into());
                state.batch_transfer_failures.push((placement_id, error));
                state.batch_transfer_current = None;
            }
        }
        Err(error) => {
            state.batch_transfer_failures.push((placement_id, error));
            state.batch_transfer_current = None;
        }
    }
}

fn batch_transfer_request(
    project_id: &str,
    state: &ScriptVisualsUiState,
    document: &ScriptVisualDocument,
    placement_id: &str,
) -> Result<ScriptVisualTransferRequest, String> {
    if document.project_id != project_id {
        return Err("Le document Visuels ne correspond plus au projet actif.".into());
    }
    let placement = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == placement_id)
        .ok_or_else(|| "Le placement a changé depuis le début du transfert global.".to_owned())?;
    if placement.review_state != ScriptVisualPlacementReviewState::Approved {
        return Err("Le placement n’est pas approuvé.".into());
    }
    let candidate = document
        .candidate(&placement.candidate_id)
        .ok_or_else(|| "Le candidat du placement est absent.".to_owned())?;
    if !candidate.kind.can_transfer()
        || !candidate.rights_declared()
        || !candidate.media_is_fingerprintable()
    {
        return Err(
            "Le type, les droits ou la source locale ne permettent pas le transfert.".into(),
        );
    }
    if placement.timing_needs_review
        || placement_has_stale_voice_timing(document, placement, &state.compositions)
        || placement.passage_ids.iter().any(|id| {
            document.passage(id).is_some_and(|passage| {
                passage.needs_review
                    || passage.timing_needs_review
                    || passage.decision != VisualDecision::Unresolved
            })
        })
    {
        return Err("Le minutage ou le passage associé doit être revu avant le transfert.".into());
    }
    if receipt_for_placement(state, placement_id).is_some()
        || operation_for_placement(state, placement_id).is_some()
    {
        return Err("Ce placement possède déjà un reçu ou une opération en cours.".into());
    }
    let composition = state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id)
        .ok_or_else(|| "Choisis un montage de destination avant le transfert global.".to_owned())?;
    let track = composition
        .tracks
        .iter()
        .find(|track| {
            track.track_id == state.destination_track_id && track.visible && !track.locked
        })
        .ok_or_else(|| "La piste de destination doit être visible et déverrouillée.".to_owned())?;
    let target_fps =
        crate::editing_studio::composition_frame_rate(composition.fps_num, composition.fps_den);
    let source_fps = crate::editing_studio::composition_frame_rate(
        candidate.media_fps_num,
        candidate.media_fps_den,
    );
    let target_start =
        snap_script_visual_time_to_frame(placement.start_us, target_fps.0, target_fps.1);
    let target_end = snap_script_visual_time_to_frame(placement.end_us, target_fps.0, target_fps.1);
    let target_source_in = if candidate.kind == VisualCandidateKind::Video {
        snap_script_visual_time_to_frame(placement.source_in_us, source_fps.0, source_fps.1)
    } else {
        0
    };
    if target_start < 0 || target_end <= target_start {
        return Err(
            "La plage de transfert devient invalide après calage à la cadence du montage.".into(),
        );
    }
    if candidate.kind == VisualCandidateKind::Video
        && target_source_in
            .checked_add(target_end - target_start)
            .is_none_or(|end| end > candidate.media_duration_us)
    {
        return Err("La plage dépasse la durée disponible dans la vidéo source.".into());
    }
    if candidate.kind == VisualCandidateKind::Video
        && composition.video_clips.iter().any(|clip| {
            clip.track_id == track.track_id
                && target_start < clip.start_us.saturating_add(clip.duration_us)
                && clip.start_us < target_end
        })
    {
        return Err("Un clip occupe déjà cette plage sur la piste vidéo choisie.".into());
    }
    Ok(ScriptVisualTransferRequest {
        project_id: document.project_id.clone(),
        document_id: document.document_id.clone(),
        document_revision: document.revision,
        placement_id: placement.placement_id.clone(),
        candidate_id: candidate.candidate_id.clone(),
        source_sha256: candidate.media_sha256.clone(),
        placement_start_us: placement.start_us,
        placement_end_us: placement.end_us,
        source_in_us: placement.source_in_us,
        target_start_us: target_start,
        target_end_us: target_end,
        target_source_in_us: target_source_in,
        timing_basis: placement.timing_basis,
        composition_id: composition.composition_id.clone(),
        composition_revision: composition.revision,
        track_id: track.track_id.clone(),
    })
}

fn script_visual_document_has_content(document: Option<&ScriptVisualDocument>) -> bool {
    document.is_some_and(|document| {
        !document.script_text().trim().is_empty()
            || document.source.is_some()
            || document.voice_reference.is_some()
            || !document.passages.is_empty()
            || !document.candidates.is_empty()
            || !document.placements.is_empty()
    })
}

fn import_script_visual_copy(
    state: &mut ScriptVisualsUiState,
    source: &Composition,
    project_id: &str,
    ctx: &egui::Context,
) {
    let mut document = ScriptVisualDocument::new_for_composition(
        project_id,
        state.loaded_composition_id.as_deref(),
    );
    crate::editing_studio::sync_script_visual_document_with_composition(&mut document, source);
    state.document = Some(document);
    state.pending_source_import = None;
    mark_dirty(state);
    state.notice = Some(format!("Copie du montage « {} » importée dans Visuels.", source.name));
    start_save(project_id, state, ctx);
}

fn render_pending_source_import_confirmation(
    ctx: &egui::Context,
    state: &mut ScriptVisualsUiState,
    project_id: &str,
) {
    let Some(source) = state.pending_source_import.clone() else {
        return;
    };
    let mut open = true;
    let mut confirm = false;
    let mut cancel = false;
    egui::Window::new("Remplacer le document Visuels ?")
        .id(egui::Id::new("script-visuals-source-import-confirmation"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(format!(
                "Le document contient déjà du texte, des passages ou des visuels. Remplacer son contenu par la copie figée « {} » ?",
                source.name
            ));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new("Remplacer le document").fill(ACCENT()))
                    .clicked()
                {
                    confirm = true;
                }
                if ui.button("Annuler").clicked() {
                    cancel = true;
                }
            });
        });
    if confirm {
        import_script_visual_copy(state, &source, project_id, ctx);
    } else if cancel || !open {
        state.pending_source_import = None;
    }
}

fn render_project_switch_guard(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    next_project_id: &str,
    ctx: &egui::Context,
) {
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.heading("Changement de projet en attente");
            ui.label("Le document et les actions en cours restent liés au projet précédent. Enregistre ou copie le brouillon avant d’ouvrir le projet sélectionné.");
            if busy_state(state) {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Une opération se termine. Le brouillon est conservé pendant son achèvement.");
                });
            } else if state.dirty {
                if state.external_revision_pending {
                    ui.colored_label(WARNING(), EXTERNAL_REVISION_CONFLICT_ERROR);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !state.external_revision_pending,
                            egui::Button::new("Enregistrer puis ouvrir le projet sélectionné"),
                        )
                        .on_hover_text(if state.external_revision_pending {
                            "Une révision externe doit être résolue avant la sauvegarde."
                        } else {
                            "Enregistre le document avant de changer de projet."
                        })
                        .clicked()
                    {
                        let previous_project_id = state.project_id.clone();
                        start_save(&previous_project_id, state, ctx);
                    }
                    if ui.button("Copier le brouillon et ouvrir").clicked() {
                        let Some(snapshot) = state
                            .document
                            .as_ref()
                            .and_then(|document| serde_json::to_string_pretty(document).ok())
                        else {
                            state.error = Some(
                                "Impossible de copier le brouillon; le changement de projet a été annulé."
                                    .into(),
                            );
                            return;
                        };
                        ctx.copy_text(snapshot);
                        *state = ScriptVisualsUiState::default();
                        state.project_id = next_project_id.to_owned();
                        state.notice = Some("Le brouillon précédent a été copié dans le presse-papiers avant le changement de projet.".into());
                    }
                });
                if let Some(error) = state.error.as_deref() {
                    ui.colored_label(ERROR(), error);
                }
            }
        });
    ctx.request_repaint_after(Duration::from_millis(150));
}

fn render_dirty_save_error(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    project_id: &str,
    ctx: &egui::Context,
) {
    if !state.dirty {
        return;
    }
    let Some(error) = state.error.clone() else {
        return;
    };

    egui::Frame::group(ui.style())
        .fill(if state.external_revision_pending {
            STATUS_WARNING_BG()
        } else {
            STATUS_ERROR_BG()
        })
        .stroke(egui::Stroke::new(1.0, WARNING()))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(if state.external_revision_pending {
                        "Une révision externe est disponible; le brouillon local est conservé."
                    } else {
                        "Le brouillon local n’a pas pu être synchronisé."
                    })
                    .strong(),
                );
                ui.label(egui::RichText::new(error).color(ERROR()));
                if state.save_rx.is_some() {
                    ui.spinner();
                    ui.label("Vérification de la sauvegarde en cours…");
                } else if state.reload_confirmation {
                    ui.label("Copie le brouillon avant de remplacer les changements locaux.");
                    if ui.button("Copier le brouillon et recharger").clicked() {
                        let Some(snapshot) = state
                            .document
                            .as_ref()
                            .and_then(|document| serde_json::to_string_pretty(document).ok())
                        else {
                            state.error = Some(
                                "Impossible de copier le brouillon; le rechargement a été annulé."
                                    .into(),
                            );
                            return;
                        };
                        ctx.copy_text(snapshot);
                        state.document = None;
                        state.dirty = false;
                        state.save_due = None;
                        state.reload_confirmation = false;
                        state.external_revision_pending = false;
                        state.external_revision_generation =
                            state.external_revision_generation.wrapping_add(1);
                        state.loaded = false;
                        state.error = None;
                        state.notice = Some(
                            "Le brouillon local a été copié dans le presse-papiers avant le rechargement."
                                .into(),
                        );
                        start_load(project_id, state, ctx);
                    }
                    if ui.small_button("Annuler").clicked() {
                        state.reload_confirmation = false;
                    }
                } else if ui.small_button("Résoudre le conflit…").clicked() {
                    state.reload_confirmation = true;
                }
            });
        });
}

fn render_voice_source_selector(ui: &mut egui::Ui, state: &mut ScriptVisualsUiState) {
    let Some(source) = state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.selected_source_composition_id)
    else {
        return;
    };
    let voice_clips = source
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == AudioClipKind::Voiceover)
        .collect::<Vec<_>>();
    if voice_clips.is_empty() {
        ui.label(
            egui::RichText::new("Voix repère facultative · aucune piste voix off dans ce montage.")
                .small()
                .color(TEXT_MUTED()),
        );
        state.selected_voice_clip_id.clear();
        return;
    }
    let selected = voice_clips
        .iter()
        .find(|clip| clip.clip_id == state.selected_voice_clip_id)
        .copied()
        .unwrap_or(voice_clips[0]);
    if state.selected_voice_clip_id != selected.clip_id {
        state.selected_voice_clip_id.clone_from(&selected.clip_id);
    }
    egui::ComboBox::from_id_salt("script-visuals-voice-source")
        .selected_text(format!(
            "Voix repère · {}",
            audio_clip_label(source, selected)
        ))
        .show_ui(ui, |ui| {
            for clip in voice_clips {
                ui.selectable_value(
                    &mut state.selected_voice_clip_id,
                    clip.clip_id.clone(),
                    audio_clip_label(source, clip),
                );
            }
        });
}

fn audio_clip_label(composition: &Composition, clip: &crate::editing_studio::AudioClip) -> String {
    if !clip.narration_text.trim().is_empty() {
        let preview = clip.narration_text.chars().take(64).collect::<String>();
        return preview;
    }
    composition
        .assets
        .iter()
        .find(|asset| asset.asset_id == clip.asset_id)
        .map(|asset| asset.name.clone())
        .unwrap_or_else(|| {
            format!(
                "Voix off · {}",
                clip.clip_id.chars().take(8).collect::<String>()
            )
        })
}

fn voice_reference(
    composition: &Composition,
    clip: &crate::editing_studio::AudioClip,
) -> ScriptVisualVoiceReference {
    let asset = composition
        .assets
        .iter()
        .find(|asset| asset.asset_id == clip.asset_id);
    ScriptVisualVoiceReference {
        composition_id: composition.composition_id.clone(),
        composition_revision: composition.revision,
        audio_clip_id: clip.clip_id.clone(),
        label: audio_clip_label(composition, clip),
        asset_id: clip.asset_id.clone(),
        asset_sha256: asset.map(|asset| asset.sha256.clone()).unwrap_or_default(),
        track_id: clip.track_id.clone(),
        source_in_us: clip.source_in_us,
        start_us: clip.start_us,
        end_us: clip.start_us.saturating_add(clip.duration_us),
    }
}

fn voice_reference_is_current(
    reference: &ScriptVisualVoiceReference,
    compositions: &[Composition],
) -> bool {
    let Some(composition) = compositions
        .iter()
        .find(|composition| composition.composition_id == reference.composition_id)
    else {
        return false;
    };
    let Some(clip) = composition.audio_clips.iter().find(|clip| {
        clip.clip_id == reference.audio_clip_id && clip.kind == AudioClipKind::Voiceover
    }) else {
        return false;
    };
    let asset_matches = composition.assets.iter().any(|asset| {
        asset.asset_id == clip.asset_id
            && asset.asset_id == reference.asset_id
            && asset.sha256.eq_ignore_ascii_case(&reference.asset_sha256)
    });
    asset_matches
        && clip.track_id == reference.track_id
        && clip.source_in_us == reference.source_in_us
        && clip.start_us == reference.start_us
        && clip.start_us.saturating_add(clip.duration_us) == reference.end_us
}

fn voice_timing_changed(
    previous: Option<&ScriptVisualVoiceReference>,
    next: Option<&ScriptVisualVoiceReference>,
) -> bool {
    match (previous, next) {
        (None, None) => false,
        (Some(previous), Some(next)) => {
            previous.composition_id != next.composition_id
                || previous.audio_clip_id != next.audio_clip_id
                || previous.asset_id != next.asset_id
                || !previous
                    .asset_sha256
                    .eq_ignore_ascii_case(&next.asset_sha256)
                || previous.track_id != next.track_id
                || previous.source_in_us != next.source_in_us
                || previous.start_us != next.start_us
                || previous.end_us != next.end_us
        }
        _ => true,
    }
}

fn mark_voice_dependent_timings_for_review(document: &mut ScriptVisualDocument) -> usize {
    let mut review_count = 0;
    for passage in &mut document.passages {
        if passage.start_us.is_some()
            && passage
                .timing_basis
                .is_some_and(|basis| basis != VisualTimingBasis::Manual)
            && !passage.timing_needs_review
        {
            passage.timing_needs_review = true;
            review_count += 1;
        }
    }
    for placement in &mut document.placements {
        if placement.timing_basis != VisualTimingBasis::Manual && !placement.timing_needs_review {
            placement.timing_needs_review = true;
            review_count += 1;
        }
    }
    review_count
}

fn placement_uses_nonmanual_timing(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
) -> bool {
    placement.timing_basis != VisualTimingBasis::Manual
        || placement.passage_ids.iter().any(|passage_id| {
            document.passage(passage_id).is_some_and(|passage| {
                passage.start_us.is_some()
                    && passage.end_us.is_some()
                    && passage
                        .timing_basis
                        .is_some_and(|basis| basis != VisualTimingBasis::Manual)
            })
        })
}

fn placement_has_stale_voice_timing(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
    compositions: &[Composition],
) -> bool {
    placement_uses_nonmanual_timing(document, placement)
        && document
            .voice_reference
            .as_ref()
            .is_some_and(|voice| !voice_reference_is_current(voice, compositions))
}

fn render_script_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    state: &mut ScriptVisualsUiState,
    workspace: &mut StudioWorkspace,
    view: &mut EditingStudioView,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.heading("Script et passages");
            let source_comp_id = document.source.as_ref().map(|s| s.composition_id.clone());
            if let Some(source_comp_id) = source_comp_id {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("✓ Synchronisé avec l'atelier Texte")
                            .color(ACCENT())
                            .small()
                            .strong(),
                    );
                    if let Some(composition) = state
                        .compositions
                        .iter()
                        .find(|c| c.composition_id == source_comp_id)
                        && ui.small_button("🔄 Réaligner les passages").clicked()
                            && crate::editing_studio::apply_script_visual_edit(
                                &mut document,
                                &crate::editing_studio::ScriptVisualEdit::SyncPassagesWithComposition {
                                    composition_id: composition.composition_id.clone(),
                                },
                                Some(composition),
                            )
                            .is_ok()
                            {
                                mark_dirty(state);
                                state.notice = Some("Passages et repères synchronisés avec l'atelier Texte.".into());
                            }
                });
                ui.add_space(2.0);
            }
            if let Some(voice) = document.voice_reference.clone() {
                let current = voice_reference_is_current(&voice, &state.compositions);
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new(if current {
                        format!("Voix repère à jour · {}", voice.label)
                    } else {
                        format!("Voix repère à actualiser · {}", voice.label)
                    }).color(if current { ACCENT() } else { WARNING() }));
                    if !current {
                        render_voice_source_selector(ui, state);
                        let replacement = state.compositions.iter()
                            .find(|composition| composition.composition_id == state.selected_source_composition_id)
                            .and_then(|source| source.audio_clips.iter().find(|clip| {
                                clip.clip_id == state.selected_voice_clip_id && clip.kind == AudioClipKind::Voiceover
                            }).map(|clip| voice_reference(source, clip)));
                        if replacement.is_some() && ui.button("Actualiser le repère voix").clicked() {
                            let timing_review_count = if voice_timing_changed(
                                document.voice_reference.as_ref(),
                                replacement.as_ref(),
                            ) {
                                mark_voice_dependent_timings_for_review(&mut document)
                            } else {
                                0
                            };
                            document.voice_reference = replacement;
                            mark_dirty(state);
                            state.notice = Some(if timing_review_count > 0 {
                                format!("Repère voix actualisé. {timing_review_count} plage(s) estimée(s) ou importée(s) attendent ta vérification.")
                            } else {
                                "Repère voix actualisé depuis le montage source.".into()
                            });
                        }
                    }
                    if ui.small_button("Détacher").clicked() {
                        let timing_review_count = mark_voice_dependent_timings_for_review(&mut document);
                        document.voice_reference = None;
                        mark_dirty(state);
                        if timing_review_count > 0 {
                            state.notice = Some(format!("Voix repère détachée. Vérifie {timing_review_count} plage(s) estimée(s) ou importée(s) avant transfert."));
                        }
                    }
                });
                if !current {
                    ui.label(egui::RichText::new("Les anciens temps restent visibles dans la timeline dédiée jusqu’à actualisation ou détachement.").small().color(TEXT_MUTED()));
                }
            }
            if document.is_source_read_only() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("Copie source figée · les modifications du montage ne s’appliquent pas automatiquement.").small().color(TEXT_MUTED()));
                    if ui.small_button("Créer une copie modifiable").clicked() {
                        document.draft_text = Some(document.script_text().to_owned());
                        mark_dirty(state);
                        refresh_word_cache(state, document.script_text());
                    }
                    if ui.small_button("Actualiser cette copie depuis le montage source").clicked()
                        && let Some(source) = state.compositions.iter().find(|composition| {
                            composition.composition_id == state.selected_source_composition_id
                        }) {
                            let next_script_hash = script_sha256(&source.text_audio.script);
                            let script_changed = script_sha256(document.script_text()) != next_script_hash;
                            let previous_voice = document.voice_reference.clone();
                            let next_voice = source.audio_clips.iter().find(|clip| {
                                clip.clip_id == state.selected_voice_clip_id
                                    && clip.kind == AudioClipKind::Voiceover
                            }).map(|clip| voice_reference(source, clip));
                            let voice_changed = voice_timing_changed(
                                previous_voice.as_ref(),
                                next_voice.as_ref(),
                            );
                            document.source = Some(ScriptVisualSource {
                                composition_id: source.composition_id.clone(),
                                composition_revision: source.revision,
                                script_revision: source.text_audio.script_revision,
                                script_sha256: next_script_hash,
                                text: source.text_audio.script.clone(),
                            });
                            if script_changed {
                                for passage in &mut document.passages {
                                    passage.needs_review = true;
                                }
                            }
                            let timing_review_count = if voice_changed {
                                mark_voice_dependent_timings_for_review(&mut document)
                            } else {
                                0
                            };
                            document.voice_reference = next_voice;
                            mark_dirty(state);
                            state.notice = Some(match (script_changed, timing_review_count > 0) {
                                (true, true) => format!("Copie source actualisée. Recale les passages modifiés et vérifie les {timing_review_count} plage(s) liées à l’ancienne voix avant transfert."),
                                (true, false) => "Copie source actualisée. Recale chaque passage marqué avant son transfert.".into(),
                                (false, true) => format!("Texte inchangé. Vérifie les {timing_review_count} plage(s) liées au changement de voix avant transfert."),
                                (false, false) => "Copie source actualisée; le texte et la voix repère n’ont pas changé.".into(),
                            });
                            refresh_word_cache(state, document.script_text());
                        }
                });
            }

            let is_read_only = document.is_source_read_only();
            let mut script_changed = false;
            let mut readonly_buffer = if is_read_only {
                document.script_text().to_owned()
            } else {
                String::new()
            };
            let text_edit_output = egui::ScrollArea::vertical()
                .id_salt("script-visuals-script-editor")
                .max_height(SCRIPT_PREVIEW_HEIGHT)
                .show(ui, |ui| {
                    if is_read_only {
                        
                        egui::TextEdit::multiline(&mut readonly_buffer)
                            .id_salt("script-visuals-script-input")
                            .desired_rows(9)
                            .desired_width(f32::INFINITY)
                            .hint_text("Aucun script dans la copie source…")
                            .show(ui)
                    } else if let Some(script) = document.draft_text.as_mut() {
                        let output = egui::TextEdit::multiline(script)
                            .id_salt("script-visuals-script-input")
                            .desired_rows(9)
                            .desired_width(f32::INFINITY)
                            .hint_text("Colle ici le script à illustrer, ou modifie la copie locale…")
                            .show(ui);
                        script_changed = output.response.changed();
                        output
                    } else {
                        egui::TextEdit::multiline(&mut readonly_buffer)
                            .id_salt("script-visuals-script-input")
                            .desired_rows(9)
                            .desired_width(f32::INFINITY)
                            .show(ui)
                    }
                })
                .inner;

            if script_changed && !is_read_only {
                let new_hash = script_sha256(document.script_text());
                if !state.cached_script_sha256.is_empty()
                    && state.cached_script_sha256 != new_hash
                {
                    for passage in &mut document.passages {
                        passage.needs_review = true;
                    }
                }
                mark_dirty(state);
                refresh_word_cache(state, document.script_text());
            }

            let text_response = text_edit_output.response.clone().on_hover_text(
                "Clique un mot pour déplacer la tête de lecture sur la timeline. Sélectionne un extrait à la souris pour créer un plan visuel automatiquement synchronisé.",
            );

            // Descript-style direct word click -> immediate timeline seek.
            if text_response.clicked()
                && let Some(pointer) = ctx.input(|input| input.pointer.interact_pos())
                && text_response.rect.contains(pointer)
            {
                let cursor = text_edit_output
                    .galley
                    .cursor_from_pos(pointer - text_edit_output.galley_pos);
                let target = script_sync::resolve_script_char_target(
                    &document,
                    &state.script_tokens,
                    workspace.composition.active.as_ref(),
                    cursor.index,
                );
                if let Some(target) = target {
                    state.word_range_start = target.word_index_one_based;
                    state.word_range_end = target.word_index_one_based;
                    timeline::seek_playhead(workspace, target.time_us);
                    if let Some(passage_id) = target.passage_id
                        && let Some(passage) = document
                            .passages
                            .iter()
                            .find(|p| p.passage_id == passage_id)
                        {
                            state.selected_passage_id = Some(passage.passage_id.clone());
                            state.passage_start_seconds =
                                passage.start_us.unwrap_or(0) as f64 / 1_000_000.0;
                            state.passage_end_seconds =
                                passage.end_us.unwrap_or(3_000_000) as f64 / 1_000_000.0;
                            if let Some(basis) = passage.timing_basis {
                                state.passage_timing_basis = basis;
                            }
                        }
                }
            }

            // Read live mouse selection / caret from the Script field.
            let script_empty = document.script_text().trim().is_empty();
            let cursor_char_range = text_edit_output.cursor_range.map(|range| {
                let [min_c, max_c] = range.sorted_cursors();
                (min_c.index, max_c.index)
            });
            let drag_selection = cursor_char_range
                .filter(|(min_c, max_c)| min_c < max_c)
                .and_then(|(min_c, max_c)| {
                    script_sync::word_range_for_char_selection(&state.script_tokens, min_c, max_c)
                });
            if let Some((start_w, end_w)) = drag_selection {
                state.word_range_start = start_w;
                state.word_range_end = end_w;
            }

            // Compact Descript status & contextual action strip directly below the Script.
            let active_word = script_sync::active_word_at_playhead(
                &document,
                &state.script_tokens,
                workspace.composition.active.as_ref(),
                workspace.composition.playhead_us,
            );
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(format!("{} mots", state.script_tokens.len()))
                        .small()
                        .color(TEXT_MUTED()),
                );
                if let Some(active) = &active_word {
                    ui.label(
                        egui::RichText::new(format!(
                            "▶ {:.2}s · « {} »",
                            workspace.composition.playhead_us.max(0) as f64 / 1_000_000.0,
                            active.text
                        ))
                        .small()
                        .strong()
                        .color(ACCENT()),
                    );
                }
                ui.label(
                    egui::RichText::new(if script_empty {
                        "Ajoute un script pour naviguer et découper tes plans visuels."
                    } else {
                        "Clique un mot pour synchroniser la timeline · sélectionne un extrait pour créer un plan visuel."
                    })
                    .small()
                    .color(TEXT_MUTED()),
                );
            });

            if let Some((start_w, end_w)) = drag_selection
                && !script_empty
            {
                let preview_text = state
                    .script_tokens
                    .get((start_w as usize).saturating_sub(1))
                    .zip(state.script_tokens.get((end_w as usize).saturating_sub(1)))
                    .and_then(|(first, last)| {
                        char_slice(document.script_text(), first.start_char, last.end_char)
                    })
                    .unwrap_or_default();
                let preview_short: String = preview_text.chars().take(48).collect();
                let ellipsis = if preview_text.chars().count() > 48 { "…" } else { "" };
                let timing_preview = script_sync::resolve_word_range_timing(
                    &document,
                    &state.script_tokens,
                    workspace.composition.active.as_ref(),
                    start_w,
                    end_w,
                );
                let timing_badge = timing_preview
                    .map(|(s, e, _)| format!(" · {:.2}–{:.2}s", s as f64 / 1_000_000.0, e as f64 / 1_000_000.0))
                    .unwrap_or_default();
                ui.add_space(2.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(
                            egui::RichText::new("+ Plan visuel sur la sélection")
                                .color(ACCENT())
                                .strong(),
                        )
                        .clicked()
                        && let Some(passage) = script_sync::build_timed_passage_from_word_range(
                            &document,
                            &state.script_tokens,
                            workspace.composition.active.as_ref(),
                            start_w,
                            end_w,
                        ) {
                            let start_us = passage.start_us.unwrap_or(0);
                            let end_us = passage.end_us.unwrap_or(start_us + 3_000_000);
                            state.selected_passage_id = Some(passage.passage_id.clone());
                            state.passage_start_seconds = start_us as f64 / 1_000_000.0;
                            state.passage_end_seconds = end_us as f64 / 1_000_000.0;
                            if let Some(basis) = passage.timing_basis {
                                state.passage_timing_basis = basis;
                            }
                            push_undo_snapshot(state, &document);
                            document.passages.push(passage);
                            document.passages.sort_by_key(|p| (p.start_us.unwrap_or(i64::MAX), p.start_char));
                            timeline::seek_playhead(workspace, start_us);
                            mark_dirty(state);
                        }
                    ui.label(
                        egui::RichText::new(format!(
                            "« {preview_short}{ellipsis} » ({} mot{}{timing_badge})",
                            end_w - start_w + 1,
                            if end_w > start_w { "s" } else { "" }
                        ))
                        .small()
                        .color(TEXT_MUTED()),
                    );
                });
            } else if let Some((caret_char, max_c)) = cursor_char_range
                && caret_char == max_c
                && !script_empty
            {
                let splittable_passage_id = document.passages.iter().find_map(|passage| {
                    if caret_char > passage.start_char && caret_char < passage.end_char {
                        let covered = state
                            .script_tokens
                            .iter()
                            .filter(|t| t.start_char >= passage.start_char && t.end_char <= passage.end_char)
                            .count();
                        (covered >= 2).then(|| passage.passage_id.clone())
                    } else {
                        None
                    }
                });
                if let Some(passage_id) = splittable_passage_id {
                    ui.add_space(2.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .small_button("✂ Scinder le passage au curseur")
                            .on_hover_text("Découpe ce passage en deux plans visuels consécutifs à la position du curseur")
                            .clicked()
                        {
                            let before_split = document.clone();
                            if let Some(new_id) = script_sync::split_passage_at_char(
                                &mut document,
                                &state.script_tokens,
                                workspace.composition.active.as_ref(),
                                &passage_id,
                                caret_char,
                            ) {
                                push_undo_snapshot(state, &before_split);
                                state.selected_passage_id = Some(new_id.clone());
                                if let Some(new_passage) = document
                                    .passages
                                    .iter()
                                    .find(|p| p.passage_id == new_id)
                                {
                                    let start_us = new_passage.start_us.unwrap_or(0);
                                    let end_us = new_passage.end_us.unwrap_or(start_us + 3_000_000);
                                    state.passage_start_seconds = start_us as f64 / 1_000_000.0;
                                    state.passage_end_seconds = end_us as f64 / 1_000_000.0;
                                    timeline::seek_playhead(workspace, start_us);
                                }
                                mark_dirty(state);
                            }
                        }
                    });
                }
            }

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.heading("Passages");
                ui.label(egui::RichText::new("plans visuels synchronisés · sens · intention").small().color(TEXT_MUTED()));
            });
            if document.passages.is_empty() {
                ui.label(egui::RichText::new("Aucun passage. Sélectionne une phrase directement dans le script ci-dessus pour créer un plan visuel.").color(TEXT_MUTED()));
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("script-visuals-passages")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        let playhead_us = workspace.composition.playhead_us;
                        for passage in &document.passages {
                            let is_selected = state.selected_passage_id.as_deref()
                                == Some(passage.passage_id.as_str());
                            let is_playing_now = passage
                                .start_us
                                .zip(passage.end_us)
                                .is_some_and(|(s, e)| playhead_us >= s && playhead_us < e);
                            let prefix = if is_playing_now { "▶ " } else { "" };
                            let timing = passage
                                .start_us
                                .zip(passage.end_us)
                                .map(|(s, e)| format!("[{:.1}–{:.1}s] ", s as f64 / 1_000_000.0, e as f64 / 1_000_000.0))
                                .unwrap_or_default();
                            let text = passage.text.chars().take(64).collect::<String>();
                            let status = if passage.needs_review {
                                " · script à recaler"
                            } else if passage.timing_needs_review {
                                " · temps à vérifier"
                            } else {
                                ""
                            };
                            if ui
                                .selectable_label(is_selected, format!("{prefix}{timing}{text}{status}"))
                                .clicked()
                            {
                                state.selected_passage_id = Some(passage.passage_id.clone());
                                state.passage_start_seconds = passage.start_us.unwrap_or(0) as f64 / 1_000_000.0;
                                state.passage_end_seconds = passage.end_us.unwrap_or(3_000_000) as f64 / 1_000_000.0;
                                if let Some(basis) = passage.timing_basis {
                                    state.passage_timing_basis = basis;
                                }
                                if let Some(start_us) = passage.start_us {
                                    timeline::seek_playhead(workspace, start_us);
                                }
                            }
                        }
                    });
            }
            render_passage_inspector(ui, state, &mut document, view);
        });
    state.document = Some(document);
}

fn passage_from_word_range(
    document: &ScriptVisualDocument,
    tokens: &[ScriptVisualToken],
    start_one_based: u32,
    end_one_based: u32,
) -> Option<ScriptVisualPassage> {
    let first = usize::try_from(start_one_based.checked_sub(1)?).ok()?;
    let last = usize::try_from(end_one_based.checked_sub(1)?).ok()?;
    let start_char = tokens.get(first)?.start_char;
    let end_char = tokens.get(last)?.end_char;
    let text = char_slice(document.script_text(), start_char, end_char)?;
    let word_cues = tokens[first..=last]
        .iter()
        .map(|token| crate::editing_studio::ScriptVisualWordCue {
            start_char: token.start_char,
            end_char: token.end_char,
            text: token.text.clone(),
            start_us: None,
            end_us: None,
            key: false,
        })
        .collect();
    Some(ScriptVisualPassage {
        passage_id: uuid::Uuid::new_v4().to_string(),
        start_char,
        end_char,
        text,
        meaning: String::new(),
        intent: String::new(),
        act_id: String::new(),
        act_label: String::new(),
        visual_role: Default::default(),
        target_medium: Default::default(),
        recommended_skill: String::new(),
        visual_brief: String::new(),
        script_sha256: script_sha256(document.script_text()),
        word_cues,
        start_us: None,
        end_us: None,
        timing_basis: None,
        decision: VisualDecision::Unresolved,
        needs_review: false,
        timing_needs_review: false,
        linked_text_passage_id: None,
    })
}

fn exact_phrase_occurrences(script: &str, phrase: &str) -> Vec<(usize, usize)> {
    if phrase.is_empty() {
        return Vec::new();
    }
    let mut occurrences = Vec::new();
    let mut search_from = 0;
    while search_from < script.len() {
        let Some(relative_start) = script[search_from..].find(phrase) else {
            break;
        };
        let start_byte = search_from + relative_start;
        let start_char = script[..start_byte].chars().count();
        let end_char = start_char + phrase.chars().count();
        occurrences.push((start_char, end_char));
        let Some(next_char_width) = script[start_byte..].chars().next().map(char::len_utf8) else {
            break;
        };
        search_from = start_byte + next_char_width;
    }
    occurrences
}

fn render_passage_inspector(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    view: &mut EditingStudioView,
) {
    let Some(selected_id) = state.selected_passage_id.clone() else {
        return;
    };
    let Some(index) = document
        .passages
        .iter()
        .position(|passage| passage.passage_id == selected_id)
    else {
        state.selected_passage_id = None;
        return;
    };
    ui.add_space(6.0);
    ui.separator();
    let mut changed = false;
    let mut needs_reanchor = false;
    let mut reanchor_to_occurrence: Option<(u32, u32)> = None;
    let mut confirm_passage_id: Option<String> = None;
    let passage_text = document.passages[index].text.clone();
    let current_script = document.script_text().to_owned();
    let exact_occurrences = exact_phrase_occurrences(&current_script, &passage_text);
    {
        let passage = &mut document.passages[index];
        ui.horizontal_wrapped(|ui| {
            ui.heading("Inspecteur du passage");
            if passage.needs_review {
                ui.colored_label(
                    ERROR(),
                    "Le script a changé · recale ce passage avant transfert.",
                );
            }
            if passage.timing_needs_review {
                ui.colored_label(
                    WARNING(),
                    "La voix source a changé · revois cette plage temporelle.",
                );
            }
        });

        // Cross-navigation button to edit in Texte workshop
        if ui
            .button("✍ Éditer le titre / cinétique dans Texte")
            .clicked()
        {
            *view = EditingStudioView::TextAudioWorkshop;
        }

        ui.label(egui::RichText::new(&passage.text).strong().color(TEXT()));
        ui.label(egui::RichText::new("Mots clés").small().color(TEXT_MUTED()));
        ui.horizontal_wrapped(|ui| {
            for cue in &mut passage.word_cues {
                let response = ui.selectable_label(cue.key, &cue.text);
                if response.clicked() {
                    cue.key = !cue.key;
                    changed = true;
                }
            }
        });
        ui.label("Sens dans la phrase");
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut passage.meaning)
                    .hint_text("Pourquoi ce passage compte…"),
            )
            .changed();
        ui.label("Intention visuelle");
        changed |= ui
            .add(
                egui::TextEdit::singleline(&mut passage.intent)
                    .hint_text("Ce que l’image doit faire ressentir ou expliquer…"),
            )
            .changed();
        ui.horizontal_wrapped(|ui| {
            ui.label("Décision");
            for (decision, label) in [
                (VisualDecision::Unresolved, "À décider"),
                (VisualDecision::KeepCurrent, "Garder l’image actuelle"),
                (VisualDecision::NoVisual, "Aucun visuel"),
            ] {
                if ui
                    .selectable_label(passage.decision == decision, label)
                    .clicked()
                    && passage.decision != decision
                {
                    passage.decision = decision;
                    changed = true;
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Début (s)");
            ui.add(
                egui::DragValue::new(&mut state.passage_start_seconds)
                    .speed(0.05)
                    .range(0.0..=21_600.0),
            );
            ui.label("Fin (s)");
            ui.add(
                egui::DragValue::new(&mut state.passage_end_seconds)
                    .speed(0.05)
                    .range(0.01..=21_600.0),
            );
            egui::ComboBox::from_id_salt("script-visuals-passage-timing-basis")
                .selected_text(format!("Temps {}", state.passage_timing_basis.label()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut state.passage_timing_basis,
                        VisualTimingBasis::Manual,
                        "Manuel",
                    );
                    ui.selectable_value(
                        &mut state.passage_timing_basis,
                        VisualTimingBasis::Estimated,
                        "Estimé",
                    );
                    ui.selectable_value(
                        &mut state.passage_timing_basis,
                        VisualTimingBasis::Imported,
                        "Importé",
                    );
                });
            if ui.button("Appliquer le temps").clicked()
                && state.passage_end_seconds > state.passage_start_seconds
            {
                let start = (state.passage_start_seconds * 1_000_000.0).round() as i64;
                let end = (state.passage_end_seconds * 1_000_000.0).round() as i64;
                if start >= 0 && end > start && end <= 21_600_000_000 {
                    passage.start_us = Some(start);
                    passage.end_us = Some(end);
                    passage.timing_basis = Some(state.passage_timing_basis);
                    passage.timing_needs_review = false;
                    changed = true;
                }
            }
        });
        if passage.timing_needs_review
            && passage.start_us.is_some()
            && ui
                .button("Confirmer cette plage après vérification")
                .clicked()
        {
            confirm_passage_id = Some(passage.passage_id.clone());
        }
        if passage.needs_review && !exact_occurrences.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "{} occurrence(s) exacte(s) du passage dans la copie actuelle :",
                    exact_occurrences.len()
                ))
                .small()
                .color(TEXT_MUTED()),
            );
            egui::ScrollArea::horizontal()
                .id_salt(("script-visual-passage-occurrences", &passage.passage_id))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for (index, (start_char, end_char)) in
                            exact_occurrences.iter().copied().enumerate()
                        {
                            let token_range = state
                                .script_tokens
                                .iter()
                                .enumerate()
                                .filter(|(_, token)| {
                                    token.start_char < end_char && token.end_char > start_char
                                })
                                .map(|(token_index, _)| token_index)
                                .collect::<Vec<_>>();
                            let Some(first) = token_range.first().copied() else {
                                continue;
                            };
                            let Some(last) = token_range.last().copied() else {
                                continue;
                            };
                            if ui
                                .small_button(format!(
                                    "Occurrence {} · mots {}–{}",
                                    index + 1,
                                    first + 1,
                                    last + 1
                                ))
                                .on_hover_text(format!(
                                    "Caractères Unicode {start_char}–{end_char}"
                                ))
                                .clicked()
                            {
                                let start_word = first as u32 + 1;
                                let end_word = last as u32 + 1;
                                state.word_range_start = start_word;
                                state.word_range_end = end_word;
                                reanchor_to_occurrence = Some((start_word, end_word));
                            }
                        }
                    });
                });
        } else if passage.needs_review {
            ui.label(
                egui::RichText::new(
                    "Aucune occurrence exacte : sélectionne manuellement les mots dans le script, puis recale ce passage.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
        }
        ui.horizontal_wrapped(|ui| {
            if passage.needs_review && ui.button("Recaler sur la sélection de mots").clicked() {
                needs_reanchor = true;
            }
            ui.label(
                egui::RichText::new(format!(
                    "Mots {}–{} · offsets Unicode",
                    passage.start_char, passage.end_char
                ))
                .small()
                .color(TEXT_MUTED()),
            );
        });
    }
    if let Some(passage_id) = confirm_passage_id
        && crate::editing_studio::apply_script_visual_edit(
            document,
            &crate::editing_studio::ScriptVisualEdit::ConfirmPassageTiming { passage_id },
            None,
        )
        .is_ok()
    {
        changed = true;
    }
    if let Some((start, end)) = reanchor_to_occurrence
        && let Some(reanchored) =
            passage_from_word_range(document, &state.script_tokens, start, end)
        {
            let old = &mut document.passages[index];
            old.start_char = reanchored.start_char;
            old.end_char = reanchored.end_char;
            old.text = reanchored.text;
            old.word_cues = reanchored.word_cues;
            old.script_sha256 = reanchored.script_sha256;
            old.needs_review = false;
            changed = true;
        }
    if needs_reanchor
        && let Some(reanchored) = passage_from_word_range(
            document,
            &state.script_tokens,
            state.word_range_start,
            state.word_range_end,
        ) {
            let old = &mut document.passages[index];
            old.start_char = reanchored.start_char;
            old.end_char = reanchored.end_char;
            old.text = reanchored.text;
            old.word_cues = reanchored.word_cues;
            old.script_sha256 = reanchored.script_sha256;
            old.needs_review = false;
            changed = true;
        }
    if changed {
        mark_dirty(state);
    }
}

fn candidate_is_locked(
    state: &ScriptVisualsUiState,
    document: &ScriptVisualDocument,
    candidate_id: &str,
) -> bool {
    document.placements.iter().any(|placement| {
        placement.candidate_id == candidate_id
            && (receipt_for_placement(state, &placement.placement_id).is_some()
                || operation_for_placement(state, &placement.placement_id).is_some_and(
                    |operation| {
                        matches!(
                            operation.status,
                            crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                                | crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
                        )
                    },
                ))
    })
}

/// Bloc secondaire repliable regroupant l'édition et les droits du candidat.
fn render_candidate_metadata(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    ctx: &egui::Context,
) {
    let Some(candidate_id) = state.selected_candidate_id.clone() else {
        return;
    };
    let rights_block_transfer = document
        .candidates
        .iter()
        .find(|candidate| candidate.candidate_id == candidate_id)
        .is_some_and(|candidate| candidate.declared_use.trim().is_empty())
        && document.placements.iter().any(|placement| {
            placement.candidate_id == candidate_id
                && placement.review_state == ScriptVisualPlacementReviewState::Approved
        });
    if rights_block_transfer
        && state.inspector_rights_auto_expanded_candidate_id.as_deref()
            != Some(candidate_id.as_str())
    {
        state.inspector_metadata_expanded = true;
        state.inspector_rights_auto_expanded_candidate_id = Some(candidate_id.clone());
    } else if !rights_block_transfer
        && state.inspector_rights_auto_expanded_candidate_id.as_deref()
            == Some(candidate_id.as_str())
    {
        state.inspector_rights_auto_expanded_candidate_id = None;
    }
    ui.separator();
    let expanded = state.inspector_metadata_expanded;
    let label = if expanded {
        "▾ Fiche détaillée & droits"
    } else {
        "▸ Fiche détaillée & droits"
    };
    ui.horizontal_wrapped(|ui| {
        if ui
            .add(egui::Button::new(egui::RichText::new(label).strong()).frame(false))
            .clicked()
        {
            state.inspector_metadata_expanded = !expanded;
        }
        if rights_block_transfer {
            ui.label(
                egui::RichText::new("Droits à vérifier")
                    .small()
                    .color(WARNING()),
            );
        }
    });
    if expanded {
        render_candidate_inspector(ui, state, document, ctx);
    }
}

fn render_candidate_inspector(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    _ctx: &egui::Context,
) {
    let Some(candidate_id) = state.selected_candidate_id.clone() else {
        return;
    };
    let Some(index) = document
        .candidates
        .iter()
        .position(|candidate| candidate.candidate_id == candidate_id)
    else {
        state.selected_candidate_id = None;
        return;
    };
    let locked = document.placements.iter().any(|placement| {
        placement.candidate_id == candidate_id
            && (receipt_for_placement(state, &placement.placement_id).is_some()
                || operation_for_placement(state, &placement.placement_id).is_some_and(
                    |operation| {
                        matches!(
                            operation.status,
                            crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                                | crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
                        )
                    },
                ))
    });
    let mut changed = false;
    {
        let candidate = &mut document.candidates[index];
        ui.add_enabled_ui(!locked, |ui| {
            ui.label("Titre du candidat");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut candidate.title).hint_text("Titre"))
                .changed();
            ui.label("Requête de recherche");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut candidate.query)
                        .hint_text("Requête de recherche"),
                )
                .changed();
            ui.label("URL source ou résultat");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut candidate.source_url)
                        .hint_text("URL source ou résultat"),
                )
                .changed();
            ui.horizontal(|ui| {
                ui.label("Fournisseur");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut candidate.provider)
                            .hint_text("Pexels, Pixabay, fichier local…"),
                    )
                    .changed();
            });
            ui.label("Correspondance avec les mots et l’intention");
            changed |= ui
                .add(
                    egui::TextEdit::multiline(&mut candidate.description)
                        .desired_rows(2)
                        .hint_text("Correspondance avec les mots et l’intention"),
                )
                .changed();
            ui.horizontal_wrapped(|ui| {
                ui.label("Auteur");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut candidate.creator).desired_width(120.0))
                    .changed();
                ui.label("Licence");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut candidate.license).desired_width(120.0))
                    .changed();
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Crédit");
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut candidate.credit).desired_width(200.0))
                    .changed();
            });
            egui::ComboBox::from_id_salt("script-visuals-rights-declaration")
                .selected_text(rights_label(&candidate.declared_use))
                .show_ui(ui, |ui| {
                    changed |= ui
                        .selectable_value(
                            &mut candidate.declared_use,
                            String::new(),
                            "À vérifier · transfert bloqué",
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut candidate.declared_use,
                            "own_or_licensed".to_owned(),
                            "Droits propres ou licence vérifiée",
                        )
                        .changed();
                    changed |= ui
                        .selectable_value(
                            &mut candidate.declared_use,
                            "permission_confirmed".to_owned(),
                            "Autorisation confirmée",
                        )
                        .changed();
                });
        });
        if !candidate.media_path.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "Fichier local · SHA-256 {}…",
                    candidate.media_sha256.chars().take(12).collect::<String>()
                ))
                .small()
                .color(TEXT_MUTED()),
            );
        }
    }
    let passage_options = document
        .passages
        .iter()
        .enumerate()
        .map(|(index, passage)| {
            let occurrence = match (passage.start_us, passage.end_us) {
                (Some(start), Some(end)) => format!(
                    "Passage {} · {}–{}",
                    index + 1,
                    format_time(start / 1_000_000),
                    format_time(end / 1_000_000)
                ),
                _ => format!("Passage {}", index + 1),
            };
            (
                passage.passage_id.clone(),
                passage.text.clone(),
                format!("{occurrence} · {}", passage.text),
            )
        })
        .collect::<Vec<_>>();
    changed |= render_passage_link_editor(
        ui,
        "Passages associés au candidat",
        &passage_options,
        &mut document.candidates[index].passage_ids,
        state.selected_passage_id.as_deref(),
        !locked,
        "script-visual-candidate-passage-links",
    );
    ui.label(egui::RichText::new("La déclaration est enregistrée comme décision utilisateur; elle ne certifie pas juridiquement la licence.").small().color(TEXT_MUTED()));
    let can_remove = !locked
        && !document
            .placements
            .iter()
            .any(|placement| placement.candidate_id == candidate_id);
    if can_remove && ui.small_button("Supprimer ce candidat").clicked() {
        document.candidates.remove(index);
        state.selected_candidate_id = None;
        mark_dirty(state);
    }
    if changed {
        mark_dirty(state);
    }
}

fn render_passage_link_editor(
    ui: &mut egui::Ui,
    heading: &str,
    passages: &[(String, String, String)],
    passage_ids: &mut Vec<String>,
    selected_passage_id: Option<&str>,
    enabled: bool,
    id_salt: &str,
) -> bool {
    ui.separator();
    ui.label(egui::RichText::new(heading).strong());
    if passages.is_empty() {
        ui.label(
            egui::RichText::new("Crée d’abord un passage dans l’onglet Script.")
                .small()
                .color(TEXT_MUTED()),
        );
        return false;
    }

    let mut changed = false;
    let mut remove_ids = Vec::new();
    if passage_ids.is_empty() {
        ui.label(
            egui::RichText::new("Aucun passage associé.")
                .small()
                .color(TEXT_MUTED()),
        );
    } else {
        egui::ScrollArea::vertical()
            .id_salt(id_salt)
            .max_height(100.0)
            .show(ui, |ui| {
                for passage_id in passage_ids.iter() {
                    let (passage_text, passage_label) = passages
                        .iter()
                        .find(|(id, _, _)| id == passage_id)
                        .map(|(_, text, label)| (text.as_str(), label.as_str()))
                        .unwrap_or((
                            "Passage absent du script courant",
                            "Passage absent du script courant",
                        ));
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            egui::Label::new(egui::RichText::new(passage_label).small()).truncate(),
                        )
                        .on_hover_text(format!("{passage_label}\n{passage_text}"));
                        if ui
                            .add_enabled(enabled, egui::Button::new("Dissocier"))
                            .clicked()
                        {
                            remove_ids.push(passage_id.clone());
                        }
                    });
                }
            });
    }

    if !remove_ids.is_empty() {
        passage_ids.retain(|passage_id| !remove_ids.contains(passage_id));
        changed = true;
    }

    match selected_passage_id {
        Some(selected_id) => match passages.iter().find(|(id, _, _)| id == selected_id) {
            Some((_, _, _)) if passage_ids.iter().any(|id| id == selected_id) => {
                ui.label(
                    egui::RichText::new("Le passage sélectionné est déjà associé.")
                        .small()
                        .color(TEXT_MUTED()),
                );
            }
            Some((_, text, label)) => {
                ui.add(
                    egui::Label::new(egui::RichText::new(format!("À associer : {label}")).small())
                        .truncate(),
                )
                .on_hover_text(format!("{label}\n{text}"));
                if ui
                    .add_enabled(
                        enabled,
                        egui::Button::new("Associer le passage sélectionné"),
                    )
                    .clicked()
                {
                    passage_ids.push(selected_id.to_owned());
                    changed = true;
                }
            }
            None => {
                ui.label(
                    egui::RichText::new("Le passage sélectionné n’existe plus dans le script.")
                        .small()
                        .color(WARNING()),
                );
            }
        },
        None => {
            ui.label(
                egui::RichText::new("Sélectionne un passage dans Script pour l’associer.")
                    .small()
                    .color(TEXT_MUTED()),
            );
        }
    }
    changed
}

fn render_candidate_media_preview(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    candidate: &ScriptVisualCandidate,
    allow_relink: bool,
    ctx: &egui::Context,
) {
    ui.separator();
    ui.heading("Aperçu du média");
    if candidate.media_path.trim().is_empty() {
        ui.label(
            egui::RichText::new("Aucun fichier local · candidat conservé comme idée ou référence.")
                .small()
                .color(TEXT_MUTED()),
        );
        return;
    }
    let key = ScriptVisualPreviewKey {
        candidate_id: candidate.candidate_id.clone(),
        media_path: candidate.media_path.clone(),
        media_sha256: candidate.media_sha256.clone(),
    };
    ensure_candidate_file_status(key.clone(), state, ctx);
    match state
        .file_status
        .as_ref()
        .filter(|(status_key, _)| status_key == &key)
    {
        Some((_, Err(error))) => {
            ui.colored_label(
                ERROR(),
                format!("Média local indisponible ou modifié : {error}"),
            );
            ui.label(egui::RichText::new("Retrouver le fichier permet de revérifier son contenu. Les droits sont redemandés si son empreinte change.").small().color(TEXT_MUTED()));
            ui.label(
                egui::RichText::new(&candidate.media_path)
                    .small()
                    .monospace()
                    .color(TEXT_MUTED()),
            );
            if allow_relink && ui.button("Retrouver ou remplacer ce fichier…").clicked() {
                start_file_picker_for_candidate(candidate.candidate_id.clone(), state, ctx);
            }
            return;
        }
        Some((_, Ok(()))) => {}
        None => {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Vérification du fichier local en arrière-plan…");
            });
            ui.label(
                egui::RichText::new(&candidate.media_path)
                    .small()
                    .monospace()
                    .color(TEXT_MUTED()),
            );
            return;
        }
    }
    if !candidate.kind.can_transfer() {
        ui.label(egui::RichText::new("SVG présent · conservé comme référence; aucun rendu vectoriel ou transfert n’est activé.").small().color(TEXT_MUTED()));
        ui.label(
            egui::RichText::new(&candidate.media_path)
                .small()
                .monospace()
                .color(TEXT_MUTED()),
        );
        return;
    }

    ensure_candidate_preview(key.clone(), candidate.kind, state, ctx);
    if let Some((texture_key, texture)) = &state.preview_texture
        && texture_key == &key
    {
        let source_size = texture.size_vec2();
        let scale = (ui.available_width().max(1.0) / source_size.x)
            .min(240.0 / source_size.y)
            .min(1.0);
        ui.vertical_centered(|ui| {
            ui.add(
                egui::Image::new((texture.id(), source_size))
                    .fit_to_exact_size(source_size * scale),
            );
        });
        if candidate.kind == VisualCandidateKind::Video {
            ui.label(
                egui::RichText::new(
                    "Vignette de la première image · lecture vidéo non disponible dans cette vue.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
        }
    } else if let Some((error_key, error)) = &state.preview_error
        && error_key == &key
    {
        ui.colored_label(ERROR(), error);
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Réessayer l’aperçu").clicked() {
                state.preview_key = None;
                state.preview_error = None;
            }
            if allow_relink && ui.small_button("Remplacer ce fichier…").clicked() {
                start_file_picker_for_candidate(candidate.candidate_id.clone(), state, ctx);
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Vérification de l’empreinte et préparation de la vignette…");
        });
    }
    ui.label(
        egui::RichText::new(&candidate.media_path)
            .small()
            .monospace()
            .color(TEXT_MUTED()),
    );
}

fn ensure_candidate_file_status(
    key: ScriptVisualPreviewKey,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if state.file_status_key.as_ref() == Some(&key)
        && (state.file_status_rx.is_some()
            || state
                .file_status
                .as_ref()
                .is_some_and(|(stored, _)| stored == &key))
    {
        return;
    }
    state.file_status_key = Some(key.clone());
    state.file_status = None;
    let (tx, rx) = mpsc::channel();
    state.file_status_rx = Some(rx);
    let worker_key = key.clone();
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-file-status".into())
        .spawn(move || {
            let path = Path::new(&worker_key.media_path);
            let result = std::fs::metadata(path)
                .map_err(|error| format!("le fichier n’est plus accessible : {error}"))
                .and_then(|metadata| {
                    if !metadata.is_file() {
                        return Err("le chemin ne désigne pas un fichier régulier".into());
                    }
                    if !hash_file(path)?.eq_ignore_ascii_case(&worker_key.media_sha256) {
                        return Err("son empreinte SHA-256 ne correspond plus".into());
                    }
                    Ok(())
                });
            let _ = tx.send(ScriptVisualFileStatusMessage {
                key: worker_key,
                result,
            });
        });
    if let Err(error) = spawn {
        state.file_status_rx = None;
        state.file_status = Some((
            key,
            Err(format!("Impossible de vérifier le fichier local : {error}")),
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(120));
}

fn poll_candidate_file_status(state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    let result = match state.file_status_rx.as_ref() {
        Some(receiver) => match receiver.try_recv() {
            Ok(message) => Some(Ok(message)),
            Err(TryRecvError::Disconnected) => Some(Err(
                "La vérification du média s’est arrêtée sans résultat.".to_owned(),
            )),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
                None
            }
        },
        None => None,
    };
    let Some(result) = result else {
        return;
    };
    state.file_status_rx = None;
    match result {
        Ok(message) if state.file_status_key.as_ref() == Some(&message.key) => {
            state.file_status = Some((message.key, message.result));
        }
        Err(error) => {
            if let Some(key) = state.file_status_key.clone() {
                state.file_status = Some((key, Err(error)));
            }
        }
        Ok(_) => {}
    }
    ctx.request_repaint();
}

fn ensure_candidate_preview(
    key: ScriptVisualPreviewKey,
    kind: VisualCandidateKind,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if state.preview_key.as_ref() == Some(&key)
        && (state.preview_rx.is_some()
            || state
                .preview_texture
                .as_ref()
                .is_some_and(|(stored, _)| stored == &key)
            || state
                .preview_error
                .as_ref()
                .is_some_and(|(stored, _)| stored == &key))
    {
        return;
    }
    state.preview_key = Some(key.clone());
    state.preview_texture = None;
    state.preview_error = None;
    let (tx, rx) = mpsc::channel();
    state.preview_rx = Some(rx);
    let worker_key = key.clone();
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-preview".into())
        .spawn(move || {
            let result = decode_candidate_preview(&worker_key, kind);
            let _ = tx.send(ScriptVisualPreviewMessage {
                key: worker_key,
                result,
            });
        });
    if let Err(error) = spawn {
        state.preview_rx = None;
        state.preview_error = Some((
            state.preview_key.clone().unwrap_or(key),
            format!("Impossible de lancer l’aperçu média : {error}"),
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(120));
}

fn decode_candidate_preview(
    key: &ScriptVisualPreviewKey,
    kind: VisualCandidateKind,
) -> Result<ScriptVisualPreviewPixels, String> {
    const MAX_VIDEO_PREVIEW_BYTES: usize = 8 * 1024 * 1024;
    let path = Path::new(&key.media_path);
    let metadata = std::fs::metadata(path)
        .map_err(|error| format!("Le fichier média n’est plus accessible : {error}"))?;
    if !metadata.is_file() {
        return Err("Le chemin du média ne désigne pas un fichier.".into());
    }
    if kind == VisualCandidateKind::Image && metadata.len() > local_sources::MAX_LOCAL_IMAGE_BYTES {
        return Err("L’image dépasse la limite d’aperçu de 32 Mio.".into());
    }
    if !hash_file(path)?.eq_ignore_ascii_case(&key.media_sha256) {
        return Err(
            "Le fichier a changé depuis son repérage; son empreinte ne correspond plus.".into(),
        );
    }
    let bytes = match kind {
        VisualCandidateKind::Image => {
            let dimensions = image::ImageReader::open(path)
                .map_err(|error| format!("Impossible d’ouvrir l’image : {error}"))?
                .into_dimensions()
                .map_err(|error| format!("Les dimensions de l’image sont illisibles : {error}"))?;
            if u64::from(dimensions.0).saturating_mul(u64::from(dimensions.1))
                > local_sources::MAX_LOCAL_IMAGE_PIXELS
            {
                return Err("L’image dépasse la limite d’aperçu de 24 millions de pixels.".into());
            }
            std::fs::read(path).map_err(|error| format!("Impossible de lire l’image : {error}"))?
        }
        VisualCandidateKind::Video => {
            let args = vec![
                "-hide_banner".to_owned(),
                "-loglevel".to_owned(),
                "error".to_owned(),
                "-ss".to_owned(),
                "0".to_owned(),
                "-i".to_owned(),
                key.media_path.clone(),
                "-frames:v".to_owned(),
                "1".to_owned(),
                "-vf".to_owned(),
                "scale=640:360:force_original_aspect_ratio=decrease".to_owned(),
                "-f".to_owned(),
                "image2pipe".to_owned(),
                "-vcodec".to_owned(),
                "png".to_owned(),
                "pipe:1".to_owned(),
            ];
            let output = crate::worker::run_scheduled_media_command(
                "ffmpeg",
                &args,
                MAX_VIDEO_PREVIEW_BYTES,
            )?;
            if output.status != 0 {
                return Err(format!(
                    "FFmpeg n’a pas pu extraire une vignette : {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                ));
            }
            output.stdout
        }
        VisualCandidateKind::Idea | VisualCandidateKind::Reference => {
            return Err("Ce candidat ne contient pas de média décodable.".into());
        }
    };
    let decoded = image::load_from_memory(&bytes)
        .map_err(|error| format!("La vignette média est illisible : {error}"))?
        .thumbnail(640, 360)
        .to_rgba8();
    if !hash_file(path)?.eq_ignore_ascii_case(&key.media_sha256) {
        return Err("Le fichier a changé pendant la préparation de l’aperçu.".into());
    }
    let width = decoded.width() as usize;
    let height = decoded.height() as usize;
    Ok(ScriptVisualPreviewPixels {
        width,
        height,
        rgba: decoded.into_raw(),
    })
}

fn poll_candidate_preview(state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    let result = match state.preview_rx.as_ref() {
        Some(receiver) => match receiver.try_recv() {
            Ok(message) => Some(Ok(message)),
            Err(TryRecvError::Disconnected) => Some(Err(
                "La préparation de l’aperçu s’est arrêtée sans résultat.".to_owned(),
            )),
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
                None
            }
        },
        None => None,
    };
    let Some(result) = result else {
        return;
    };
    state.preview_rx = None;
    match result {
        Ok(message) if state.preview_key.as_ref() == Some(&message.key) => match message.result {
            Ok(pixels) => {
                let image = egui::ColorImage::from_rgba_unmultiplied(
                    [pixels.width, pixels.height],
                    &pixels.rgba,
                );
                let texture = ctx.load_texture(
                    format!("script-visual-preview-{}", message.key.candidate_id),
                    image,
                    egui::TextureOptions::LINEAR,
                );
                state.preview_texture = Some((message.key, texture));
                state.preview_error = None;
            }
            Err(error) => state.preview_error = Some((message.key, error)),
        },
        Ok(_) => {}
        Err(error) => {
            if let Some(key) = state.preview_key.clone() {
                state.preview_error = Some((key, error));
            }
        }
    }
    ctx.request_repaint();
}


include!("editing_studio_script_visuals_ui/panels_part2.rs");
