use sha2::{Digest, Sha256};
use std::{
    io::Read,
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
        ScriptVisualTransferTargetKey, ScriptVisualsLoadMessage, ScriptVisualsSection,
        ScriptVisualsUiState,
    },
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{
    AudioClipKind, Composition, ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualOrigin,
    ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    ScriptVisualRecommendationRole, ScriptVisualSource, ScriptVisualToken,
    ScriptVisualTransferProvenance, ScriptVisualTransferReconciliation,
    ScriptVisualTransferRequest, ScriptVisualVoiceReference, StudioStore, VisualCandidateKind,
    VisualDecision, VisualTimingBasis, Workspace as StudioWorkspace,
    cancel_script_visual_transfer_operation, char_slice, hash_file,
    reconcile_script_visual_transfer_operation, resume_script_visual_transfer_operation,
    script_sha256, snap_script_visual_time_to_frame, sync_script_visual_document_with_composition,
    tokenize_script, transfer_script_visual_placement, undo_script_visual_transfer,
};

#[path = "editing_studio_script_visuals_ui/candidate_video_preview.rs"]
pub(super) mod candidate_video_preview;
#[path = "editing_studio_script_visuals_ui/gallery.rs"]
pub(super) mod gallery;
#[path = "editing_studio_script_visuals_ui/timeline.rs"]
pub(super) mod timeline;

const WORDS_PER_PAGE: usize = 90;
const SCRIPT_PREVIEW_HEIGHT: f32 = 220.0;
const MAX_LOCAL_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_LOCAL_IMAGE_PIXELS: u64 = 24_000_000;
const MAX_LOCAL_VIDEO_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_LOCAL_REFERENCE_BYTES: u64 = 32 * 1024 * 1024;
const MIN_SCRIPT_VISUALS_TIMELINE_ZOOM: f32 = 0.1;
const MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND: f32 = 180.0;

fn independent_timeline_min_scale(end_seconds: f32, visible_plot_width: f32) -> f32 {
    (visible_plot_width.max(1.0) / end_seconds.max(10.0) * MIN_SCRIPT_VISUALS_TIMELINE_ZOOM).clamp(
        f32::MIN_POSITIVE,
        MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND,
    )
}

fn independent_timeline_needs_horizontal_scroll(
    end_seconds: f32,
    pixels_per_second: f32,
    visible_plot_width: f32,
) -> bool {
    end_seconds.max(10.0)
        * pixels_per_second.clamp(
            independent_timeline_min_scale(end_seconds, visible_plot_width),
            MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND,
        )
        > visible_plot_width
}

fn independent_timeline_ruler_end_seconds(
    end_seconds: f32,
    pixels_per_second: f32,
    visible_plot_width: f32,
) -> f32 {
    end_seconds.max(visible_plot_width.max(1.0) / pixels_per_second.max(f32::MIN_POSITIVE))
}

fn independent_timeline_tick_step(pixels_per_second: f32) -> i64 {
    let desired_step_seconds = 60.0 / pixels_per_second.max(f32::MIN_POSITIVE);
    [
        1_i64, 2, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1_800, 3_600, 7_200, 14_400, 28_800,
    ]
    .into_iter()
    .find(|step| *step as f32 >= desired_step_seconds)
    .unwrap_or_else(|| {
        let magnitude = 10.0_f32.powf(desired_step_seconds.log10().floor());
        [1.0, 2.0, 5.0, 10.0]
            .into_iter()
            .map(|factor| factor * magnitude)
            .find(|step| *step >= desired_step_seconds)
            .unwrap_or(desired_step_seconds)
            .ceil() as i64
    })
}

fn independent_timeline_end_seconds(
    document: &ScriptVisualDocument,
    compositions: &[Composition],
) -> f32 {
    let mut end_us = 10_000_000_i64;
    for passage in &document.passages {
        if let Some(end) = passage.end_us {
            end_us = end_us.max(end);
        }
    }
    if let Some(voice) = &document.voice_reference {
        end_us = end_us.max(voice.end_us);
    }
    for placement in &document.placements {
        end_us = end_us.max(placement.end_us);
    }
    for comp in compositions {
        let comp_dur = comp.duration_us();
        if comp_dur > 0 {
            end_us = end_us.max(comp_dur);
        }
    }
    (end_us as f32 / 1_000_000.0).max(10.0)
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

#[cfg(test)]
mod script_visuals_ui_tests {
    use super::*;

    #[test]
    fn minimum_zoom_shows_ten_times_the_full_duration_without_scrolling() {
        let duration_seconds = 600.0;
        let visible_plot_width = 1_200.0;
        let minimum_scale = independent_timeline_min_scale(duration_seconds, visible_plot_width);

        assert!((minimum_scale - 0.2).abs() < f32::EPSILON);
        assert!(!independent_timeline_needs_horizontal_scroll(
            duration_seconds,
            minimum_scale,
            visible_plot_width,
        ));
        assert!(independent_timeline_needs_horizontal_scroll(
            duration_seconds,
            72.0,
            visible_plot_width,
        ));
        assert_eq!(
            independent_timeline_ruler_end_seconds(
                duration_seconds,
                minimum_scale,
                visible_plot_width,
            ),
            6_000.0,
        );
        assert_eq!(independent_timeline_tick_step(minimum_scale), 300);
        assert_eq!(independent_timeline_tick_step(0.00001), 10_000_000);
    }

    #[test]
    fn independent_timeline_end_seconds_respects_compositions_and_passages() {
        let mut document = ScriptVisualDocument::new("proj1");
        assert_eq!(independent_timeline_end_seconds(&document, &[]), 10.0);

        let mut comp = Composition::blank("proj1", "Montage 1");
        comp.video_clips.push(crate::editing_studio::VideoClip {
            clip_id: "clip1".into(),
            asset_id: "asset1".into(),
            track_id: "track1".into(),
            start_us: 0,
            source_in_us: 0,
            duration_us: 480_000_000,
        });
        assert_eq!(independent_timeline_end_seconds(&document, &[comp]), 480.0);

        document.passages.push(ScriptVisualPassage {
            passage_id: "pass1".into(),
            start_char: 0,
            end_char: 5,
            text: "Hello".into(),
            meaning: String::new(),
            intent: String::new(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(0),
            end_us: Some(600_000_000),
            timing_basis: None,
            decision: VisualDecision::Unresolved,
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
        });
        assert_eq!(independent_timeline_end_seconds(&document, &[]), 600.0);
    }

    #[test]
    fn loading_a_document_does_not_choose_an_implicit_replacement_target() {
        let placements = [ScriptVisualPlacement {
            placement_id: "placement-1".into(),
            candidate_id: "candidate-1".into(),
            review_state: ScriptVisualPlacementReviewState::Proposed,
            passage_ids: vec!["passage-1".into()],
            start_us: 1_000_000,
            end_us: 2_000_000,
            timing_basis: VisualTimingBasis::Estimated,
            source_in_us: 0,
            timing_needs_review: true,
        }];

        assert_eq!(retained_placement_selection(&placements, None), None);
        assert_eq!(
            retained_placement_selection(&placements, Some("placement-1")),
            Some("placement-1".into())
        );
        assert_eq!(
            retained_placement_selection(&placements, Some("removed")),
            None
        );
    }

    #[test]
    fn candidate_import_result_requires_the_current_project_and_generation() {
        assert!(candidate_import_result_is_current(
            "project-a",
            9,
            "project-a",
            9
        ));
        assert!(!candidate_import_result_is_current(
            "project-a",
            11,
            "project-a",
            9
        ));
        assert!(!candidate_import_result_is_current(
            "project-a",
            9,
            "project-b",
            9
        ));
    }

    #[test]
    fn candidate_import_checks_cancellation_before_touching_the_path() {
        let cancelled = std::sync::atomic::AtomicBool::new(true);
        let error = build_local_candidate_cancellable(
            Path::new("missing-media.mp4"),
            Vec::new(),
            &cancelled,
        )
        .err()
        .expect("cancellation should stop candidate inspection");
        assert!(error.contains("annulée"));
    }

    #[test]
    fn local_image_import_stores_its_dimensions_and_hash() {
        let path = std::env::temp_dir().join(format!(
            "track-content-script-visual-image-{}.png",
            uuid::Uuid::new_v4()
        ));
        let image = image::RgbaImage::from_pixel(7, 5, image::Rgba([12, 34, 56, 255]));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        std::fs::write(&path, encoded.into_inner()).unwrap();

        let cancelled = std::sync::atomic::AtomicBool::new(false);
        let candidate = build_local_candidate_cancellable(&path, Vec::new(), &cancelled).unwrap();

        assert_eq!(candidate.media_width, 7);
        assert_eq!(candidate.media_height, 5);
        assert_eq!(
            candidate.media_sha256,
            crate::editing_studio::hash_file(&path).unwrap()
        );
        let _ = std::fs::remove_file(path);
    }
}

pub(super) fn script_visuals_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &StudioWorkspace,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    _sites_workspace: &mut crate::sites::Workspace,
    project_title: &str,
) {
    let project_id = workspace.project_id.clone();
    if project_id.trim().is_empty() {
        empty_project_ui(ui);
        return;
    }
    {
        let state = &mut editor_ui.script_visuals;
        if state.project_id != project_id {
            if let Some(cancelled) = &state.candidate_import_cancel {
                if !cancelled.swap(true, std::sync::atomic::Ordering::AcqRel) {
                    state.candidate_import_generation =
                        state.candidate_import_generation.saturating_add(1);
                }
            }
            if !state.project_id.is_empty() && (state.dirty || busy_state(state)) {
                let previous_project_id = state.project_id.clone();
                if busy_state(state) {
                    poll_io(&previous_project_id, state, ctx);
                }
                if state.dirty || busy_state(state) {
                    render_project_switch_guard(ui, state, &project_id, ctx);
                    return;
                }
            }
            *state = ScriptVisualsUiState::default();
            state.project_id = project_id.clone();
        }
        if !state.loaded && !state.loading && state.load_rx.is_none() {
            start_load(&project_id, state, ctx);
        }
        poll_io(&project_id, state, ctx);
        poll_candidate_file_status(state, ctx);
        poll_candidate_preview(state, ctx);
        poll_external_document_identity(&project_id, state, ctx);
        advance_batch_transfer(&project_id, state, ctx);

        // Auto-hydrate from composition if document is none or empty but composition has script or passages
        if state.loaded {
            let doc_is_empty = state
                .document
                .as_ref()
                .map(|d| d.script_text().trim().is_empty() && d.passages.is_empty())
                .unwrap_or(true);
            if doc_is_empty {
                if let Some(composition) = workspace.composition.active.as_ref() {
                    if !composition.text_audio.script.trim().is_empty()
                        || !composition.text_audio.passages.is_empty()
                    {
                        if state.document.is_none() {
                            state.document = Some(ScriptVisualDocument::new(&project_id));
                        }
                        if let Some(doc) = state.document.as_mut() {
                            crate::editing_studio::sync_script_visual_document_with_composition(
                                doc,
                                composition,
                            );
                            state.dirty = true;
                            start_save(&project_id, state, ctx);
                        }
                    }
                }
            }
        }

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

    render_header(ui, workspace, editor_ui, project_title, ctx);
    if editor_ui.view != EditingStudioView::ScriptVisuals {
        return;
    }

    let state = &mut editor_ui.script_visuals;
    let view = &mut editor_ui.view;
    let pending_open_composition_id = &mut editor_ui.script_visuals_pending_open_composition_id;

    if let Some(error) = state.error.as_deref() {
        ui.colored_label(ERROR, error);
    }
    if let Some(notice) = state.notice.as_deref() {
        ui.label(egui::RichText::new(notice).color(ACCENT));
    }
    if state.loading {
        ui.add_space(22.0);
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Chargement du document indépendant et des montages disponibles…");
        });
        ctx.request_repaint_after(Duration::from_millis(150));
        return;
    }
    if !state.loaded {
        ui.add_space(12.0);
        if ui.button("Réessayer le chargement").clicked() {
            state.error = None;
            start_load(&project_id, state, ctx);
        }
        return;
    }
    if state.transfer_journal_refresh_required {
        render_transfer_journal_refresh_guard(ui, state, ctx);
        return;
    }
    if state.document.is_none() {
        render_first_document_ui(ui, state, &project_id, ctx);
        render_empty_independent_timeline(ui);
        return;
    }

    render_pending_transfer_recovery(ui, state, view, pending_open_composition_id, ctx);

    let busy = state.save_rx.is_some()
        || state.candidate_import_rx.is_some()
        || state.transfer_rx.is_some()
        || state.transfer_action_rx.is_some()
        || state.file_picker_rx.is_some()
        || state.batch_transfer_running;
    let transfer_pins_document = has_prepared_transfer_operation(state)
        || has_reconcile_transfer_operation(state)
        || state.transfer_journal_refresh_required;
    render_external_revision_conflict(ui, state, &project_id, ctx);
    ui.horizontal_wrapped(|ui| {
        for (section, label) in [
            (ScriptVisualsSection::Visuals, "Visuels"),
            (ScriptVisualsSection::ScriptPassages, "Script & Passages"),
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
            .color(TEXT_MUTED),
        );
    });
    ui.add_enabled_ui(!busy && !transfer_pins_document, |ui| {
        let section_height = (ui.available_height() - 214.0).max(220.0);
        let available_width = ui.available_width();
        if state.section == ScriptVisualsSection::ScriptPassages {
            ui.allocate_ui_with_layout(
                egui::vec2(available_width, section_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| render_script_panel(ui, state, view),
            );
        // The three-column gallery needs about 1,200 px; keep the inspector
        // stacked until both it and the 314 px inspector can fit without overflow.
        } else if available_width < 1_600.0 {
            let inspector_height = ((section_height - 8.0) * 0.42).clamp(96.0, 220.0);
            let gallery_height = (section_height - inspector_height - 8.0).max(112.0);
            ui.vertical(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(available_width, gallery_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| render_gallery_panel(ui, state, &project_id, ctx),
                );
                ui.add_space(8.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(available_width, inspector_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        render_narrative_inspector(
                            ui,
                            state,
                            view,
                            pending_open_composition_id,
                            ctx,
                        )
                    },
                );
            });
        } else {
            let inspector_width = 314.0_f32.min(available_width * 0.42);
            let gallery_width = (available_width - inspector_width - 12.0).max(280.0);
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(gallery_width, section_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| render_gallery_panel(ui, state, &project_id, ctx),
                );
                ui.separator();
                ui.allocate_ui_with_layout(
                    egui::vec2(inspector_width, section_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        render_narrative_inspector(
                            ui,
                            state,
                            view,
                            pending_open_composition_id,
                            ctx,
                        )
                    },
                );
            });
        }
        if let Some(mut document) = state.document.take() {
            timeline::render(ui, state, &mut document, ctx);
            state.document = Some(document);
        }
    });
    if state.dirty
        && state.error.is_none()
        && state.save_rx.is_none()
        && !busy_state(state)
        && !has_prepared_transfer_operation(state)
        && state.save_due.is_some_and(|due| due <= Instant::now())
    {
        start_save(&project_id, state, ctx);
    }
    if busy {
        ctx.request_repaint_after(Duration::from_millis(150));
    }
    if state.dirty && state.save_due.is_some() {
        ctx.request_repaint_after(Duration::from_millis(150));
    }
}

fn empty_project_ui(ui: &mut egui::Ui) {
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.heading("Visuels");
            ui.label("Sélectionne un projet pour créer son document de recherche visuelle.");
        });
}

fn render_gallery_panel(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    project_id: &str,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            gallery::render(ui, state, &mut document, project_id, ctx)
        });
    state.document = Some(document);
}

fn render_narrative_inspector(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("script-visuals-narrative-inspector")
                .auto_shrink([false, false])
                .show(ui, |ui| {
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
                            ui.label(egui::RichText::new(state_label).small().color(ACCENT));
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
                                .color(ACCENT),
                            );
                        }
                        ui.label(format!(
                            "Plan · {:.3}–{:.3} s · {}",
                            placement.start_us as f64 / 1_000_000.0,
                            placement.end_us as f64 / 1_000_000.0,
                            placement.timing_basis.label(),
                        ));
                        if placement.timing_needs_review {
                            ui.colored_label(WARNING, "Minutage à vérifier avant validation ou transfert.");
                        }
                        ui.horizontal_wrapped(|ui| {
                            if placement.review_state != ScriptVisualPlacementReviewState::Approved
                                && ui.button("Valider ce plan").clicked()
                            {
                                if let Some(current) = document
                                    .placements
                                    .iter_mut()
                                    .find(|current| current.placement_id == placement.placement_id)
                                {
                                    current.review_state = ScriptVisualPlacementReviewState::Approved;
                                    mark_dirty(state);
                                }
                            }
                            if placement.review_state != ScriptVisualPlacementReviewState::Reserved
                                && ui.button("Réserver").clicked()
                            {
                                if let Some(current) = document
                                    .placements
                                    .iter_mut()
                                    .find(|current| current.placement_id == placement.placement_id)
                                {
                                    current.review_state = ScriptVisualPlacementReviewState::Reserved;
                                    mark_dirty(state);
                                }
                            }
                            if placement.review_state == ScriptVisualPlacementReviewState::Reserved
                                && ui.button("Remettre dans les plans actifs").clicked()
                            {
                                if let Some(current) = document
                                    .placements
                                    .iter_mut()
                                    .find(|current| current.placement_id == placement.placement_id)
                                {
                                    current.review_state = ScriptVisualPlacementReviewState::Proposed;
                                    mark_dirty(state);
                                }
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
                            render_inspector_passage(ui, passage, state.timeline_playhead_us);
                        }
                    } else {
                        ui.heading("Inspecteur narratif");
                        if let Some(candidate) = state
                            .selected_candidate_id
                            .as_deref()
                            .and_then(|id| document.candidate(id))
                        {
                            if let Some(passage) = candidate
                                .passage_ids
                                .first()
                                .and_then(|passage_id| document.passage(passage_id))
                            {
                                render_inspector_passage(ui, passage, state.timeline_playhead_us);
                            }
                            if !candidate.rationale.as_deref().unwrap_or_default().trim().is_empty() {
                                ui.label(egui::RichText::new("Pourquoi ce visuel").strong());
                                ui.label(candidate.rationale.as_deref().unwrap_or_default());
                            }
                            let candidate_id = candidate.candidate_id.clone();
                            let candidate_passage_id = candidate.passage_ids.first().cloned();
                            let timed_passage = candidate
                                .passage_ids
                                .first()
                                .and_then(|id| document.passage(id))
                                .and_then(|passage| Some((passage.start_us?, passage.end_us?)));
                            if let Some((start, end)) = timed_passage
                                && ui.button("Créer un plan depuis ce passage").clicked()
                            {
                                let Some(passage_id) = candidate_passage_id else {
                                    return;
                                };
                                timeline::add_candidate_to_passage(
                                    &mut document,
                                    state,
                                    &candidate_id,
                                    &passage_id,
                                    start,
                                    end,
                                );
                            }
                        } else {
                            ui.label("Sélectionne un visuel pour lire son passage, sa source et son rôle.");
                        }
                    }

                    if state.selected_candidate_id.is_some() {
                        render_candidate_inspector(ui, state, &mut document, ctx);
                    }
                    render_placement_and_transfer(
                        ui,
                        state,
                        &mut document,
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
                WARNING
            } else {
                TEXT_MUTED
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
                        egui::Color32::from_rgb(173, 125, 35)
                    } else {
                        egui::Color32::TRANSPARENT
                    })
                    .color(if active {
                        egui::Color32::WHITE
                    } else if cue.key {
                        ACCENT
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
            .color(ACCENT),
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
                        WARNING,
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
                .color(TEXT_MUTED),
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
            .map_or(true, |end| end > candidate.media_duration_us)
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

fn render_empty_independent_timeline(ui: &mut egui::Ui) {
    ui.add_space(8.0);
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::symmetric(18, 14))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("TIMELINE DÉDIÉE (BAC À SABLE)")
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    egui::RichText::new(
                        "· Indépendante : aucun impact sur le montage officiel avant validation",
                    )
                    .small()
                    .color(TEXT_MUTED),
                );
            });
            ui.add_space(8.0);

            let tracks = [
                (
                    "1 · Passages",
                    "Sera actif dès la création de votre premier passage de texte",
                ),
                (
                    "2 · Voix repère",
                    "Calé sur la piste voix importée ou temps personnalisés",
                ),
                (
                    "3 · Visuels",
                    "Affiche vos médias associés et leur plage temporelle",
                ),
                (
                    "4 · À explorer",
                    "Conserve vos idées conceptuelles et références en attente",
                ),
            ];

            for (index, (label, desc)) in tracks.iter().enumerate() {
                egui::Frame::NONE
                    .fill(if index % 2 == 0 {
                        egui::Color32::from_rgb(28, 34, 44)
                    } else {
                        egui::Color32::from_rgb(24, 30, 39)
                    })
                    .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 46, 58)))
                    .inner_margin(egui::Margin::symmetric(12, 6))
                    .corner_radius(egui::CornerRadius::same(4))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(*label).color(TEXT).strong().small());
                            ui.label(
                                egui::RichText::new(format!("— {desc}"))
                                    .small()
                                    .color(TEXT_MUTED),
                            );
                        });
                    });
                ui.add_space(3.0);
            }
        });
}

fn render_project_switch_guard(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    next_project_id: &str,
    ctx: &egui::Context,
) {
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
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
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Enregistrer puis ouvrir le projet sélectionné").clicked() {
                        let previous_project_id = state.project_id.clone();
                        start_save(&previous_project_id, state, ctx);
                    }
                    if ui.button("Copier le brouillon et ouvrir").clicked() {
                        if let Some(document) = &state.document {
                            if let Ok(snapshot) = serde_json::to_string_pretty(document) {
                                ctx.copy_text(snapshot);
                            }
                        }
                        *state = ScriptVisualsUiState::default();
                        state.project_id = next_project_id.to_owned();
                        state.notice = Some("Le brouillon précédent a été copié dans le presse-papiers avant le changement de projet.".into());
                    }
                });
            }
        });
    ctx.request_repaint_after(Duration::from_millis(150));
}

fn render_header(
    ui: &mut egui::Ui,
    workspace: &StudioWorkspace,
    editor_ui: &mut super::app_state::EditingStudioUiState,
    project_title: &str,
    ctx: &egui::Context,
) {
    let project_id = workspace.project_id.clone();
    #[cfg(windows)]
    let inline_navigation =
        super::editing_studio_ui::studio_navigation_is_inline(ui, workspace, editor_ui);
    #[cfg(not(windows))]
    let inline_navigation = false;

    egui::Frame::group(ui.style())
        .fill(STRIP)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    ui.heading(egui::RichText::new("Visuels").color(TEXT));
                    ui.label(
                        egui::RichText::new(format!(
                            "{project_title} · recherche, correspondance et synchronisation"
                        ))
                        .small()
                        .color(TEXT_MUTED),
                    );
                });
                #[cfg(windows)]
                if inline_navigation {
                    ui.separator();
                    super::editing_studio_editor_ui::render_studio_view_navigation_inline(
                        ui, workspace, editor_ui,
                    );
                }
                ui.with_layout(
                    egui::Layout::right_to_left(egui::Align::Center).with_main_align(egui::Align::Max),
                    |ui| {
                        super::editing_studio_editor_ui::studio_view_visibility_control(
                            ui, ctx, workspace, editor_ui,
                        );
                        let state = &mut editor_ui.script_visuals;
                        let can_save = state.dirty
                            && state.document.is_some()
                            && state.save_rx.is_none()
                            && state.transfer_rx.is_none();
                        if ui
                            .add_enabled(can_save, egui::Button::new("Enregistrer"))
                            .clicked()
                        {
                            start_save(&project_id, state, ctx);
                        }
                        if state.dirty && state.error.is_some() {
                            if state.reload_confirmation {
                                ui.label(
                                    egui::RichText::new(
                                        "Copier le brouillon puis remplacer les changements locaux ?",
                                    )
                                    .small()
                                    .color(ERROR),
                                );
                                if ui.small_button("Copier et recharger").clicked() {
                                    if let Some(document) = &state.document {
                                        if let Ok(snapshot) = serde_json::to_string_pretty(document) {
                                            ctx.copy_text(snapshot);
                                        }
                                    }
                                    state.document = None;
                                    state.dirty = false;
                                    state.save_due = None;
                                    state.reload_confirmation = false;
                                    state.loaded = false;
                                    state.error = None;
                                    state.notice = Some(
                                        "Le brouillon local a été copié dans le presse-papiers avant le rechargement.".into(),
                                    );
                                    start_load(&project_id, state, ctx);
                                }
                                if ui.small_button("Annuler").clicked() {
                                    state.reload_confirmation = false;
                                }
                            } else if ui.small_button("Résoudre le conflit…").clicked() {
                                state.reload_confirmation = true;
                            }
                        } else {
                            let can_reload = state.loaded
                                && !state.dirty
                                && !state.loading
                                && state.save_rx.is_none()
                                && state.candidate_import_rx.is_none()
                                && state.transfer_rx.is_none()
                                && state.transfer_action_rx.is_none()
                                && state.file_picker_rx.is_none();
                            if ui
                                .add_enabled(can_reload, egui::Button::new("Recharger"))
                                .clicked()
                            {
                                state.loaded = false;
                                state.error = None;
                                state.notice = None;
                                start_load(&project_id, state, ctx);
                            }
                        }
                        let status = if state.save_rx.is_some() {
                            "Enregistrement…".to_owned()
                        } else if state.dirty {
                            "Modifications locales à enregistrer".to_owned()
                        } else if let Some(document) = &state.document {
                            format!("Enregistré · rév. {}", document.revision)
                        } else if state.loading {
                            "Chargement…".to_owned()
                        } else {
                            "Aucun document".to_owned()
                        };
                        ui.label(egui::RichText::new(status).small().color(TEXT_MUTED));
                    },
                );
            });
        });
}

fn render_first_document_ui(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    project_id: &str,
    ctx: &egui::Context,
) {
    ui.add_space(8.0);
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::symmetric(24, 20))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .show(ui, |ui| {
            ui.heading(
                    egui::RichText::new("Visuels — Recherche et arbitrage éditorial")
                    .color(TEXT)
                    .strong(),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Préparez vos idées, recherchez des médias (Sites B-roll / Pexels / Pixabay) et synchronisez vos visuels avec le script avant de les transférer dans votre montage officiel.",
                )
                .color(TEXT_MUTED),
            );

            ui.add_space(14.0);

            // 3-step pill flow
            ui.horizontal_wrapped(|ui| {
                for (step_num, title, subtitle) in [
                    ("1", "Script & Passages", "Découpez des phrases en repères visuels"),
                    ("2", "Recherche & Aperçu", "Associez des fichiers locaux ou des idées B-roll"),
                    ("3", "Validation & Transfert", "Vérifiez les collisions et injectez dans le montage"),
                ] {
                    egui::Frame::NONE
                        .fill(STRIP)
                        .stroke(egui::Stroke::new(1.0, SEPARATOR))
                        .inner_margin(egui::Margin::symmetric(12, 8))
                        .corner_radius(egui::CornerRadius::same(6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(step_num).color(ACCENT).strong());
                                ui.vertical(|ui| {
                                    ui.label(egui::RichText::new(title).color(TEXT).strong().small());
                                    ui.label(egui::RichText::new(subtitle).color(TEXT_MUTED).small());
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            });

            ui.add_space(18.0);

            // 2 main cards side by side
            let available_w = ui.available_width();
            let card_w = ((available_w - 20.0) / 2.0).max(280.0);

            ui.horizontal_top(|ui| {
                // Card 1: Script de travail libre
                egui::Frame::NONE
                    .fill(STRIP)
                    .stroke(egui::Stroke::new(1.0, SEPARATOR))
                    .inner_margin(egui::Margin::same(16))
                    .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                    .show(ui, |ui| {
                        // `show` inherits the surrounding `horizontal_top`
                        // layout. Reset each card so its copy and action stay
                        // stacked inside the visible card bounds.
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(card_w);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Option A").color(ACCENT).small().strong());
                            ui.label(egui::RichText::new("· Brouillon indépendant").color(TEXT_MUTED).small());
                        });
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("Script de travail libre").color(TEXT).strong());
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Rédigez ou collez librement votre texte dans cet espace sans affecter vos montages existants. Idéal pour explorer des concepts ou débuter un script.",
                            )
                            .small()
                            .color(TEXT_MUTED),
                        );
                        ui.add_space(14.0);
                        if ui.button("+ Créer un script de travail libre").clicked() {
                            let mut document = ScriptVisualDocument::new(project_id);
                            document.draft_text = Some(String::new());
                            state.document = Some(document);
                            mark_dirty(state);
                            start_save(project_id, state, ctx);
                        }
                    });
                    });

                ui.add_space(12.0);

                // Card 2: Importer la copie figée d'un montage existant
                egui::Frame::NONE
                    .fill(STRIP)
                    .stroke(egui::Stroke::new(1.0, SEPARATOR))
                    .inner_margin(egui::Margin::same(16))
                    .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                    .show(ui, |ui| {
                        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(card_w);
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("Option B").color(ACCENT).small().strong());
                            ui.label(egui::RichText::new("· Synchronisé avec le projet").color(TEXT_MUTED).small());
                        });
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("Importer la copie figée d'un montage").color(TEXT).strong());
                        ui.add_space(6.0);
                        ui.label(
                            egui::RichText::new(
                                "Importe le texte et la piste voix d'un montage déjà existant. Les modifications faites ici restent isolées jusqu'au transfert final.",
                            )
                            .small()
                            .color(TEXT_MUTED),
                        );
                        ui.add_space(12.0);

                        if state.compositions.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "ℹ Aucun montage n'est disponible dans ce projet. Commencez avec un script libre (Option A) ou créez d'abord un montage dans l'onglet Montage vidéo.",
                                )
                                .small()
                                .color(TEXT_MUTED),
                            );
                        } else {
                            let choices = state
                                .compositions
                                .iter()
                                .filter(|composition| !composition.text_audio.script.trim().is_empty())
                                .cloned()
                                .collect::<Vec<_>>();
                            if choices.is_empty() {
                                ui.label(
                                    egui::RichText::new(
                                        "ℹ Des montages existent dans ce projet, mais aucun ne contient de texte de script pour le moment.",
                                    )
                                    .small()
                                    .color(TEXT_MUTED),
                                );
                            } else {
                                if !choices.iter().any(|composition| {
                                    composition.composition_id == state.selected_source_composition_id
                                }) {
                                    state.selected_source_composition_id = choices[0].composition_id.clone();
                                }
                                ui.horizontal(|ui| {
                                    ui.label("Montage source :");
                                    egui::ComboBox::from_id_salt("script-visuals-source-composition")
                                        .selected_text(
                                            choices
                                                .iter()
                                                .find(|composition| {
                                                    composition.composition_id
                                                        == state.selected_source_composition_id
                                                })
                                                .map(|composition| composition.name.as_str())
                                                .unwrap_or("Choisir un montage"),
                                        )
                                        .show_ui(ui, |ui| {
                                            for composition in &choices {
                                                ui.selectable_value(
                                                    &mut state.selected_source_composition_id,
                                                    composition.composition_id.clone(),
                                                    format!("{} · rév. {}", composition.name, composition.revision),
                                                );
                                            }
                                        });
                                });
                                render_voice_source_selector(ui, state);
                                ui.add_space(6.0);
                                let can_import = choices.iter().any(|composition| {
                                    composition.composition_id == state.selected_source_composition_id
                                });
                                if ui
                                    .add_enabled(can_import, egui::Button::new("📥 Importer cette copie de script"))
                                    .clicked()
                                {
                                    if let Some(source) = choices
                                        .iter()
                                        .find(|composition| composition.composition_id == state.selected_source_composition_id)
                                    {
                                        let mut document = ScriptVisualDocument::new(project_id);
                                        crate::editing_studio::sync_script_visual_document_with_composition(
                                            &mut document,
                                            source,
                                        );
                                        state.document = Some(document);
                                        mark_dirty(state);
                                        start_save(project_id, state, ctx);
                                    }
                                }
                            }
                        }
                    });
                    });
            });

            ui.add_space(14.0);
            ui.label(
                egui::RichText::new("🔒 Garantie d'isolation totale : Tant que vous ne cliquez pas sur « Transférer », rien n'est écrit dans vos pistes de montage.")
                    .small()
                    .color(TEXT_MUTED),
            );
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
                .color(TEXT_MUTED),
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
    state: &mut ScriptVisualsUiState,
    view: &mut EditingStudioView,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.heading("Script et passages");
            let source_comp_id = document.source.as_ref().map(|s| s.composition_id.clone());
            if let Some(source_comp_id) = source_comp_id {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("✓ Synchronisé avec l'atelier Texte")
                            .color(ACCENT)
                            .small()
                            .strong(),
                    );
                    if let Some(composition) = state
                        .compositions
                        .iter()
                        .find(|c| c.composition_id == source_comp_id)
                    {
                        if ui.small_button("🔄 Réaligner les passages").clicked() {
                            crate::editing_studio::sync_script_visual_document_with_composition(
                                &mut document,
                                composition,
                            );
                            mark_dirty(state);
                            state.notice = Some("Passages et repères synchronisés avec l'atelier Texte.".into());
                        }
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
                    }).color(if current { ACCENT } else { WARNING }));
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
                    ui.label(egui::RichText::new("Les anciens temps restent visibles dans la timeline dédiée jusqu’à actualisation ou détachement.").small().color(TEXT_MUTED));
                }
            }
            if document.is_source_read_only() {
                ui.label(egui::RichText::new("Copie source figée · les modifications du montage ne s’appliquent pas automatiquement.").small().color(TEXT_MUTED));
                if ui.button("Créer une copie modifiable").clicked() {
                    document.draft_text = Some(document.script_text().to_owned());
                    mark_dirty(state);
                    refresh_word_cache(state, document.script_text());
                }
                if ui.button("Actualiser cette copie depuis le montage source").clicked() {
                    if let Some(source) = state.compositions.iter().find(|composition| {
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
                }
            } else {
                let mut script_changed = false;
                if let Some(script) = document.draft_text.as_mut() {
                    script_changed = ui
                        .add_sized(
                            [ui.available_width(), SCRIPT_PREVIEW_HEIGHT],
                            egui::TextEdit::multiline(script)
                                .desired_rows(9)
                                .hint_text("Colle ici le script à illustrer, ou modifie la copie locale…"),
                        )
                        .changed();
                }
                if script_changed {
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
            }
            let script_empty = document.script_text().trim().is_empty();
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} mots repérés", state.script_tokens.len()));
                if state.script_tokens.len() > WORDS_PER_PAGE {
                    let last_start = state.script_tokens.len().saturating_sub(WORDS_PER_PAGE);
                    if ui.small_button("‹ mots").clicked() {
                        state.word_range_start = state
                            .word_range_start
                            .saturating_sub(WORDS_PER_PAGE as u32)
                            .max(1);
                    }
                    if ui.small_button("mots ›").clicked() {
                        state.word_range_start = (state.word_range_start as usize
                            + WORDS_PER_PAGE)
                            .min(last_start + 1) as u32;
                    }
                    ui.label(egui::RichText::new("sélection et regroupement manuels").small().color(TEXT_MUTED));
                }
            });
            ui.horizontal_wrapped(|ui| {
                let token_count = state.script_tokens.len().max(1) as u32;
                ui.label("Début du groupe");
                ui.add(egui::DragValue::new(&mut state.word_range_start).range(1..=token_count));
                ui.label("fin comprise");
                ui.add(egui::DragValue::new(&mut state.word_range_end).range(1..=token_count));
                if state.word_range_end < state.word_range_start {
                    state.word_range_end = state.word_range_start;
                }
            });
            egui::ScrollArea::vertical()
                .id_salt("script-visuals-word-explorer")
                .max_height(108.0)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let start = (state.word_range_start as usize)
                            .saturating_sub(1)
                            .min(state.script_tokens.len());
                        let start = if state.script_tokens.len() > WORDS_PER_PAGE
                            && start >= WORDS_PER_PAGE
                        {
                            start.min(state.script_tokens.len() - WORDS_PER_PAGE)
                        } else {
                            0
                        };
                        for (index, token) in state
                            .script_tokens
                            .iter()
                            .enumerate()
                            .skip(start)
                            .take(WORDS_PER_PAGE)
                        {
                            let selected = (index as u32 + 1) >= state.word_range_start
                                && (index as u32 + 1) <= state.word_range_end;
                            if ui
                                .selectable_label(selected, format!("{} {}", index + 1, token.text))
                                .clicked()
                            {
                                state.word_range_start = index as u32 + 1;
                                state.word_range_end = index as u32 + 1;
                            }
                        }
                    });
                });
            ui.horizontal_wrapped(|ui| {
                let valid_range = !script_empty
                    && state.word_range_start > 0
                    && state.word_range_end >= state.word_range_start
                    && state.word_range_end as usize <= state.script_tokens.len();
                if ui
                    .add_enabled(valid_range, egui::Button::new("Créer ce passage"))
                    .clicked()
                {
                    if let Some(passage) = passage_from_word_range(
                        &document,
                        &state.script_tokens,
                        state.word_range_start,
                        state.word_range_end,
                    ) {
                        state.selected_passage_id = Some(passage.passage_id.clone());
                        state.passage_start_seconds = 0.0;
                        state.passage_end_seconds = 3.0;
                        document.passages.push(passage);
                        mark_dirty(state);
                    }
                }
                if script_empty {
                    ui.label(egui::RichText::new("Ajoute un script pour créer des passages.").small().color(TEXT_MUTED));
                }
            });

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.heading("Passages");
                ui.label(egui::RichText::new("groupes de mots · sens · intention visuelle").small().color(TEXT_MUTED));
            });
            if document.passages.is_empty() {
                ui.label(egui::RichText::new("Aucun passage. Choisis un mot ou une plage de mots, puis crée un groupe.").color(TEXT_MUTED));
            } else {
                egui::ScrollArea::vertical()
                    .id_salt("script-visuals-passages")
                    .max_height(140.0)
                    .show(ui, |ui| {
                        for passage in &document.passages {
                            let is_selected = state.selected_passage_id.as_deref()
                                == Some(passage.passage_id.as_str());
                            let text = passage.text.chars().take(64).collect::<String>();
                            let status = if passage.needs_review {
                                " · script à recaler"
                            } else if passage.timing_needs_review {
                                " · temps à vérifier"
                            } else {
                                ""
                            };
                            if ui.selectable_label(is_selected, format!("{text}{status}")).clicked() {
                                state.selected_passage_id = Some(passage.passage_id.clone());
                                state.passage_start_seconds = passage.start_us.unwrap_or(0) as f64 / 1_000_000.0;
                                state.passage_end_seconds = passage.end_us.unwrap_or(3_000_000) as f64 / 1_000_000.0;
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
    let passage_text = document.passages[index].text.clone();
    let current_script = document.script_text().to_owned();
    let exact_occurrences = exact_phrase_occurrences(&current_script, &passage_text);
    {
        let passage = &mut document.passages[index];
        ui.horizontal_wrapped(|ui| {
            ui.heading("Inspecteur du passage");
            if passage.needs_review {
                ui.colored_label(
                    ERROR,
                    "Le script a changé · recale ce passage avant transfert.",
                );
            }
            if passage.timing_needs_review {
                ui.colored_label(
                    WARNING,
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

        ui.label(egui::RichText::new(&passage.text).strong().color(TEXT));
        ui.label(egui::RichText::new("Mots clés").small().color(TEXT_MUTED));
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
            passage.timing_needs_review = false;
            changed = true;
        }
        if passage.needs_review && !exact_occurrences.is_empty() {
            ui.label(
                egui::RichText::new(format!(
                    "{} occurrence(s) exacte(s) du passage dans la copie actuelle :",
                    exact_occurrences.len()
                ))
                .small()
                .color(TEXT_MUTED),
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
                .color(TEXT_MUTED),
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
                .color(TEXT_MUTED),
            );
        });
    }
    if let Some((start, end)) = reanchor_to_occurrence {
        if let Some(reanchored) =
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
    }
    if needs_reanchor {
        if let Some(reanchored) = passage_from_word_range(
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
    }
    if changed {
        mark_dirty(state);
    }
}

fn render_research_panel(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    sites_workspace: &mut crate::sites::Workspace,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("Recherche et correspondance");
                ui.label(
                    egui::RichText::new("images · SVG de référence · vidéos locales · idées")
                        .small()
                        .color(TEXT_MUTED),
                );
            });
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut state.candidate_kind, VisualCandidateKind::Idea, "Idée");
                ui.selectable_value(
                    &mut state.candidate_kind,
                    VisualCandidateKind::Reference,
                    "Référence",
                );
            });
            ui.label("Titre du candidat");
            ui.add(
                egui::TextEdit::singleline(&mut state.candidate_title)
                    .hint_text("Titre ou description courte"),
            );
            ui.label("Requête de recherche");
            ui.add(
                egui::TextEdit::singleline(&mut state.candidate_query)
                    .hint_text("Requête (passage si vide)"),
            );
            let query = normalized_media_search_query(&state.candidate_query);
            let query = if query.is_empty() {
                state
                    .selected_passage_id
                    .as_deref()
                    .and_then(|id| document.passage(id))
                    .map(|passage| normalized_media_search_query(&passage.text))
                    .unwrap_or_default()
            } else {
                query
            };
            let query_is_valid = !query.is_empty()
                && query.len() <= crate::sites::MEDIA_SEARCH_QUERY_MAX_BYTES;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        query_is_valid,
                        egui::Button::new("Préparer une recherche d’images dans Sites"),
                    )
                    .clicked()
                {
                    sites_workspace.prepare_media_search(
                        query.clone(),
                        crate::sites::MediaSearchType::Images,
                    );
                }
                if ui
                    .add_enabled(
                        query_is_valid,
                        egui::Button::new("Préparer une recherche vidéo dans Sites"),
                    )
                    .clicked()
                {
                    sites_workspace.prepare_media_search(
                        query.clone(),
                        crate::sites::MediaSearchType::Videos,
                    );
                }
            });
            let query_hint = if query.is_empty() {
                "Saisis une requête ou sélectionne un passage."
            } else if query.len() > crate::sites::MEDIA_SEARCH_QUERY_MAX_BYTES {
                "La requête dépasse la limite de Sites (200 octets UTF-8). Raccourcis-la dans le champ."
            } else {
                "Sites s’ouvre prérempli, sans lancer la recherche. Vérifie la source et les droits avant usage."
            };
            ui.small(query_hint);
            ui.label("Correspondance visuelle");
            ui.add(
                egui::TextEdit::multiline(&mut state.candidate_description)
                    .desired_rows(2)
                    .hint_text("Pourquoi cette image correspond au passage"),
            );
            ui.label("URL source");
            ui.add(
                egui::TextEdit::singleline(&mut state.candidate_source_url)
                    .hint_text("Facultative"),
            );
            ui.label("Fournisseur ou collection");
            ui.add(
                egui::TextEdit::singleline(&mut state.candidate_provider).hint_text("Facultatif"),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ajouter un fichier local").clicked() {
                    start_file_picker(state, ctx);
                }
                if ui
                    .add_enabled(
                        !state.candidate_title.trim().is_empty()
                            && matches!(
                                state.candidate_kind,
                                VisualCandidateKind::Idea | VisualCandidateKind::Reference
                            ),
                        egui::Button::new("Ajouter l’idée / référence"),
                    )
                    .clicked()
                {
                    let candidate = ScriptVisualCandidate {
                        candidate_id: uuid::Uuid::new_v4().to_string(),
                        kind: state.candidate_kind,
                        title: std::mem::take(&mut state.candidate_title),
                        description: std::mem::take(&mut state.candidate_description),
                        rationale: None,
                        origin: ScriptVisualOrigin::default(),
                        recommendation_role: ScriptVisualRecommendationRole::default(),
                        display_duration_us: None,
                        query: std::mem::take(&mut state.candidate_query),
                        source_url: std::mem::take(&mut state.candidate_source_url),
                        provider: std::mem::take(&mut state.candidate_provider),
                        creator: String::new(),
                        license: String::new(),
                        credit: String::new(),
                        declared_use: String::new(),
                        media_path: String::new(),
                        media_sha256: String::new(),
                        media_duration_us: 0,
                        media_width: 0,
                        media_height: 0,
                        media_fps_num: 0,
                        media_fps_den: 1,
                        passage_ids: state.selected_passage_id.iter().cloned().collect(),
                    };
                    state.selected_candidate_id = Some(candidate.candidate_id.clone());
                    document.candidates.push(candidate);
                    mark_dirty(state);
                }
            });
            if let Some(passage) = state
                .selected_passage_id
                .as_deref()
                .and_then(|id| document.passage(id))
            {
                ui.label(
                    egui::RichText::new(format!(
                        "Passage sélectionné : {}",
                        passage.text.chars().take(70).collect::<String>()
                    ))
                    .small()
                    .color(TEXT_MUTED),
                );
            }
            ui.separator();
            ui.label(
                egui::RichText::new(format!("{} candidats", document.candidates.len()))
                    .small()
                    .color(TEXT_MUTED),
            );
            egui::ScrollArea::vertical()
                .id_salt("script-visuals-candidates")
                .max_height(130.0)
                .show(ui, |ui| {
                    for candidate in &document.candidates {
                        let placed = document
                            .placements
                            .iter()
                            .any(|placement| placement.candidate_id == candidate.candidate_id);
                        let suffix = if placed {
                            " · synchronisé"
                        } else {
                            " · à explorer"
                        };
                        if ui
                            .selectable_label(
                                state.selected_candidate_id.as_deref()
                                    == Some(candidate.candidate_id.as_str()),
                                format!(
                                    "{} · {}{}",
                                    candidate.kind.label(),
                                    candidate.title,
                                    suffix
                                ),
                            )
                            .clicked()
                        {
                            state.selected_candidate_id = Some(candidate.candidate_id.clone());
                            state.selected_placement_id = document
                                .placements
                                .iter()
                                .find(|placement| placement.candidate_id == candidate.candidate_id)
                                .map(|placement| placement.placement_id.clone());
                        }
                    }
                });
            render_candidate_inspector(ui, state, &mut document, ctx);
        });
    state.document = Some(document);
}

fn normalized_media_search_query(value: &str) -> String {
    let without_controls = value
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect::<String>();
    without_controls
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn render_candidate_inspector(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    ctx: &egui::Context,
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
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.heading("Fiche du candidat");
        ui.label(
            egui::RichText::new(document.candidates[index].kind.label())
                .small()
                .color(TEXT_MUTED),
        );
        if locked {
            ui.label(
                egui::RichText::new("transfert reçu · fiche figée")
                    .small()
                    .color(ACCENT),
            );
        }
    });
    {
        let candidate = &document.candidates[index];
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
        ui.label(
            egui::RichText::new(format!("{origin} · {role}"))
                .small()
                .color(ACCENT),
        );
        if let Some(duration) = candidate.display_duration_us {
            ui.label(
                egui::RichText::new(format!(
                    "Durée suggérée · {:.3} s",
                    duration as f64 / 1_000_000.0
                ))
                .small()
                .color(TEXT_MUTED),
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
            ui.label(
                egui::RichText::new(format!("Source · {}", candidate.source_url))
                    .small()
                    .color(TEXT_MUTED),
            );
        }
    }
    if document.candidates[index].kind == VisualCandidateKind::Video {
        candidate_video_preview::render(ui, state, &document.candidates[index], ctx);
    } else {
        render_candidate_media_preview(ui, state, &document.candidates[index], !locked, ctx);
    }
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
                .color(TEXT_MUTED),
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
    ui.label(egui::RichText::new("La déclaration est enregistrée comme décision utilisateur; elle ne certifie pas juridiquement la licence.").small().color(TEXT_MUTED));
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
                .color(TEXT_MUTED),
        );
        return false;
    }

    let mut changed = false;
    let mut remove_ids = Vec::new();
    if passage_ids.is_empty() {
        ui.label(
            egui::RichText::new("Aucun passage associé.")
                .small()
                .color(TEXT_MUTED),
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
                        .color(TEXT_MUTED),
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
                        .color(WARNING),
                );
            }
        },
        None => {
            ui.label(
                egui::RichText::new("Sélectionne un passage dans Script pour l’associer.")
                    .small()
                    .color(TEXT_MUTED),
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
                .color(TEXT_MUTED),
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
                ERROR,
                format!("Média local indisponible ou modifié : {error}"),
            );
            ui.label(egui::RichText::new("Retrouver le fichier permet de revérifier son contenu. Les droits sont redemandés si son empreinte change.").small().color(TEXT_MUTED));
            ui.label(
                egui::RichText::new(&candidate.media_path)
                    .small()
                    .monospace()
                    .color(TEXT_MUTED),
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
                    .color(TEXT_MUTED),
            );
            return;
        }
    }
    if !candidate.kind.can_transfer() {
        ui.label(egui::RichText::new("SVG présent · conservé comme référence; aucun rendu vectoriel ou transfert n’est activé.").small().color(TEXT_MUTED));
        ui.label(
            egui::RichText::new(&candidate.media_path)
                .small()
                .monospace()
                .color(TEXT_MUTED),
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
                .color(TEXT_MUTED),
            );
        }
    } else if let Some((error_key, error)) = &state.preview_error
        && error_key == &key
    {
        ui.colored_label(ERROR, error);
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
            .color(TEXT_MUTED),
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
    if kind == VisualCandidateKind::Image && metadata.len() > MAX_LOCAL_IMAGE_BYTES {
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
                > MAX_LOCAL_IMAGE_PIXELS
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

fn rights_label(value: &str) -> &'static str {
    match value {
        "own_or_licensed" => "Droits propres ou licence vérifiée",
        "permission_confirmed" => "Autorisation confirmée",
        _ => "À vérifier · transfert bloqué",
    }
}

fn render_timeline_and_transfer(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };
    ui.add_space(6.0);
    let end_seconds = independent_timeline_end_seconds(&document, &state.compositions);
    let visible_plot_width = (ui.available_width() - 122.0 - 28.0).max(1.0);
    let minimum_scale = independent_timeline_min_scale(end_seconds, visible_plot_width);
    state.timeline_pixels_per_second = state
        .timeline_pixels_per_second
        .clamp(minimum_scale, MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND);
    ui.horizontal_wrapped(|ui| {
        ui.heading("Timeline dédiée");
        ui.label(egui::RichText::new("Cette timeline reste séparée du Montage vidéo, de Timeline et de Frames de conception.").small().color(TEXT_MUTED));
        ui.label("Zoom");
        ui.add(
            egui::Slider::new(
                &mut state.timeline_pixels_per_second,
                minimum_scale..=MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND,
            )
            .logarithmic(true)
            .show_value(false),
        );
        if ui
            .small_button("Tout voir")
            .on_hover_text("Ajuster le zoom pour afficher toute la durée du projet")
            .clicked()
        {
            let fit_scale = (visible_plot_width / end_seconds.max(1.0))
                .clamp(minimum_scale, MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND);
            state.timeline_pixels_per_second = fit_scale;
        }
    });
    draw_independent_timeline(ui, &document, state);
    render_placement_and_transfer(
        ui,
        state,
        &mut document,
        view,
        pending_open_composition_id,
        ctx,
    );
    state.document = Some(document);
}

fn render_compact_timeline_overview(ui: &mut egui::Ui, state: &mut ScriptVisualsUiState) {
    let Some(document) = state.document.take() else {
        return;
    };
    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.heading("Repère temporel indépendant");
        ui.label(egui::RichText::new("La timeline reste visible pendant la préparation; ouvre son onglet pour le transfert.").small().color(TEXT_MUTED));
    });
    draw_independent_timeline(ui, &document, state);
    state.document = Some(document);
}

fn render_workbench_3columns(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    sites_workspace: &mut crate::sites::Workspace,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let Some(mut document) = state.document.take() else {
        return;
    };

    let total_h = ui.available_height();
    let needed_timeline_h = 272.0_f32;
    let workbench_h = (total_h - needed_timeline_h - 14.0).max(250.0);

    let col_spacing = 6.0;

    egui::ScrollArea::vertical()
        .id_salt("workbench-3col-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // A vertical ScrollArea can reserve width for its scrollbar. Measure
            // the viewport here so the last column and timeline frame stay inside it.
            let total_w = ui.available_width();
            let total_spacing = col_spacing * 2.0;
            let col1_w = (total_w * 0.28).clamp(280.0, 420.0);
            let col3_w = (total_w * 0.28).clamp(280.0, 420.0);
            let col2_w = (total_w - col1_w - col3_w - total_spacing).max(280.0);

            ui.allocate_ui_with_layout(
                egui::vec2(total_w, workbench_h),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(col1_w, workbench_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            render_col1_script_passages(
                                ui,
                                state,
                                &mut document,
                                view,
                                col1_w,
                                workbench_h,
                            );
                        },
                    );
                    ui.add_space(col_spacing);
                    ui.allocate_ui_with_layout(
                        egui::vec2(col2_w, workbench_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            render_col2_research_preview(
                                ui,
                                state,
                                &mut document,
                                sites_workspace,
                                col2_w,
                                workbench_h,
                                ctx,
                            );
                        },
                    );
                    ui.add_space(col_spacing);
                    ui.allocate_ui_with_layout(
                        egui::vec2(col3_w, workbench_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            render_col3_inspector_transfer(
                                ui,
                                state,
                                &mut document,
                                col3_w,
                                workbench_h,
                                view,
                                pending_open_composition_id,
                                ctx,
                            );
                        },
                    );
                },
            );

            ui.add_space(8.0);
            render_workbench_bottom_timeline(ui, state, &document);
        });

    state.document = Some(document);
}

fn render_workbench_bottom_timeline(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &ScriptVisualDocument,
) {
    let end_seconds = independent_timeline_end_seconds(document, &state.compositions);
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("TIMELINE DÉDIÉE (BAC À SABLE)")
                        .strong()
                        .color(TEXT),
                );
                let badge = if ui.available_width() > 460.0 {
                    "✓ Indépendante : aucun impact sur le montage avant transfert"
                } else {
                    "✓ Indépendante (bac à sable)"
                };
                ui.label(
                    egui::RichText::new(badge)
                        .small()
                        .color(egui::Color32::from_rgb(52, 211, 153)),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let visible_plot_width = (ui.available_width() - 170.0).max(1.0);
                    let minimum_scale =
                        independent_timeline_min_scale(end_seconds, visible_plot_width);
                    state.timeline_pixels_per_second = state
                        .timeline_pixels_per_second
                        .clamp(minimum_scale, MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND);
                    ui.add(
                        egui::Slider::new(
                            &mut state.timeline_pixels_per_second,
                            minimum_scale..=MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND,
                        )
                        .logarithmic(true)
                        .show_value(false),
                    );
                    ui.label(egui::RichText::new("Zoom").small().color(TEXT_MUTED));
                    if ui
                        .small_button("Tout voir")
                        .on_hover_text("Ajuster le zoom pour afficher toute la durée du projet")
                        .clicked()
                    {
                        let fit_scale = (visible_plot_width / end_seconds.max(1.0))
                            .clamp(minimum_scale, MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND);
                        state.timeline_pixels_per_second = fit_scale;
                    }
                });
            });
            ui.add_space(4.0);
            draw_independent_timeline(ui, document, state);
        });
}

fn render_col1_script_passages(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    view: &mut EditingStudioView,
    col_width: f32,
    col_height: f32,
) {
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(10))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .show(ui, |ui| {
            ui.set_width((col_width - 20.0).max(100.0));
            ui.set_height((col_height - 20.0).max(100.0));
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("1 · SCRIPT & PASSAGES").strong().color(TEXT));
                let badge_text = if document.is_source_read_only() {
                    "Source figée"
                } else if document.source.is_some() {
                    "Copie modifiable"
                } else {
                    "Brouillon libre"
                };
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(badge_text).small().color(TEXT_MUTED));
                });
            });
            ui.separator();

            // Sync status with Texte workshop
            let selected_comp_id = state.selected_source_composition_id.clone();
            if !selected_comp_id.is_empty() {
                let linked_passage_count = document.passages.iter()
                    .filter(|p| p.linked_text_passage_id.is_some())
                    .count();
                let total_passages = document.passages.len();

                ui.horizontal_wrapped(|ui| {
                    if linked_passage_count == total_passages && total_passages > 0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "✓ Synchronisé avec l'atelier Texte ({} passage(s))",
                                total_passages
                            ))
                            .small()
                            .color(ACCENT),
                        );
                    } else if total_passages > 0 {
                        ui.label(
                            egui::RichText::new(format!(
                                "⚠ {}/{} passage(s) lié(s) à Texte",
                                linked_passage_count, total_passages
                            ))
                            .small()
                            .color(WARNING),
                        );
                        if ui.small_button("🔄 Synchroniser").clicked() {
                            if let Some(composition) = state.compositions.iter_mut().find(|c| c.composition_id == selected_comp_id) {
                                sync_script_visual_document_with_composition(document, composition);
                                mark_dirty(state);
                                state.notice = Some(format!(
                                    "{} passage(s) synchronisé(s) depuis l'atelier Texte.",
                                    document.passages.len()
                                ));
                            }
                        }
                    } else {
                        ui.label(
                            egui::RichText::new("Aucun passage · liez depuis l'atelier Texte")
                                .small()
                                .color(TEXT_MUTED),
                        );
                    }
                });
            }

            egui::ScrollArea::vertical()
                .id_salt("col1-script-passages-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(voice) = document.voice_reference.clone() {
                        let current = voice_reference_is_current(&voice, &state.compositions);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(if current {
                                format!("✓ Voix : {}", voice.label)
                            } else {
                                format!("⚠ Voix à actualiser : {}", voice.label)
                            }).small().color(if current { ACCENT } else { WARNING }));
                            if ui.small_button("Détacher").clicked() {
                                let timing_review_count = mark_voice_dependent_timings_for_review(document);
                                document.voice_reference = None;
                                mark_dirty(state);
                                if timing_review_count > 0 {
                                    state.notice = Some(format!("Voix repère détachée. Vérifie {timing_review_count} plage(s) avant transfert."));
                                }
                            }
                        });
                    }

                    if document.is_source_read_only() {
                        ui.label(egui::RichText::new("Copie source figée · modifications isolées.").small().color(TEXT_MUTED));
                        if ui.small_button("Rendre modifiable localement").clicked() {
                            document.draft_text = Some(document.script_text().to_owned());
                            mark_dirty(state);
                            refresh_word_cache(state, document.script_text());
                        }
                    } else {
                        let mut script_changed = false;
                        if let Some(script) = document.draft_text.as_mut() {
                            script_changed = ui
                                .add_sized(
                                    [ui.available_width(), 95.0],
                                    egui::TextEdit::multiline(script)
                                        .desired_rows(5)
                                        .hint_text("Colle ou écris ici le script à illustrer…"),
                                )
                                .changed();
                        }
                        if script_changed {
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
                    }

                    let script_empty = document.script_text().trim().is_empty();

                    if script_empty {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("ℹ Saisissez un texte de script ci-dessus pour découper vos passages.")
                                .small()
                                .color(TEXT_MUTED),
                        );
                    } else {
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(egui::RichText::new(format!("{} mots", state.script_tokens.len())).small().color(TEXT_MUTED));
                            if state.script_tokens.len() > WORDS_PER_PAGE {
                                let last_start = state.script_tokens.len().saturating_sub(WORDS_PER_PAGE);
                                if ui.small_button("‹").clicked() {
                                    state.word_range_start = state.word_range_start.saturating_sub(WORDS_PER_PAGE as u32).max(1);
                                }
                                if ui.small_button("›").clicked() {
                                    state.word_range_start = (state.word_range_start as usize + WORDS_PER_PAGE).min(last_start + 1) as u32;
                                }
                            }
                        });

                        egui::ScrollArea::vertical()
                            .id_salt("col1-word-chips-scroll")
                            .max_height(55.0)
                            .show(ui, |ui| {
                                ui.horizontal_wrapped(|ui| {
                                    let start = (state.word_range_start as usize).saturating_sub(1).min(state.script_tokens.len());
                                    let start = if state.script_tokens.len() > WORDS_PER_PAGE && start >= WORDS_PER_PAGE {
                                        start.min(state.script_tokens.len() - WORDS_PER_PAGE)
                                    } else {
                                        0
                                    };
                                    for (index, token) in state.script_tokens.iter().enumerate().skip(start).take(WORDS_PER_PAGE) {
                                        let selected = (index as u32 + 1) >= state.word_range_start
                                            && (index as u32 + 1) <= state.word_range_end;
                                        if ui.selectable_label(selected, &token.text).clicked() {
                                            state.word_range_start = index as u32 + 1;
                                            state.word_range_end = index as u32 + 1;
                                        }
                                    }
                                });
                            });

                        ui.horizontal_wrapped(|ui| {
                            let token_count = state.script_tokens.len().max(1) as u32;
                            ui.label(egui::RichText::new("De").small());
                            ui.add(egui::DragValue::new(&mut state.word_range_start).range(1..=token_count));
                            ui.label(egui::RichText::new("à").small());
                            ui.add(egui::DragValue::new(&mut state.word_range_end).range(1..=token_count));
                            if state.word_range_end < state.word_range_start {
                                state.word_range_end = state.word_range_start;
                            }

                            let valid_range = !script_empty
                                && state.word_range_start > 0
                                && state.word_range_end >= state.word_range_start
                                && state.word_range_end as usize <= state.script_tokens.len();
                            if ui.add_enabled(valid_range, egui::Button::new("+ Créer ce passage")).clicked() {
                                if let Some(passage) = passage_from_word_range(
                                    document,
                                    &state.script_tokens,
                                    state.word_range_start,
                                    state.word_range_end,
                                ) {
                                    state.selected_passage_id = Some(passage.passage_id.clone());
                                    state.passage_start_seconds = 0.0;
                                    state.passage_end_seconds = 3.0;
                                    document.passages.push(passage);
                                    mark_dirty(state);
                                }
                            }
                        });
                    }

                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Passages du script ({})", document.passages.len())).strong());
                    });

                    if document.passages.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Aucun passage. Sélectionnez des mots ci-dessus et cliquez sur « + Créer ce passage ».")
                                .small()
                                .color(TEXT_MUTED),
                        );
                    } else {
                        for passage in &document.passages {
                            let is_selected = state.selected_passage_id.as_deref() == Some(passage.passage_id.as_str());
                            let snippet = passage.text.chars().take(44).collect::<String>();

                            let has_candidate = document.candidates.iter().any(|c| c.passage_ids.contains(&passage.passage_id));
                            let has_transferred = document.placements.iter().any(|p| {
                                p.passage_ids.contains(&passage.passage_id)
                                    && receipt_for_placement(state, &p.placement_id).is_some()
                            });

                            let (status_badge, badge_color) = if has_transferred {
                                ("✓ Transféré", egui::Color32::from_rgb(52, 211, 153))
                            } else if has_candidate {
                                ("1 visuel prêt", ACCENT)
                            } else {
                                ("À explorer", WARNING)
                            };

                            let timing_label = match (passage.start_us, passage.end_us) {
                                (Some(s), Some(e)) => format!("{:.1}s - {:.1}s", s as f64 / 1_000_000.0, e as f64 / 1_000_000.0),
                                _ => "Non calé".to_owned(),
                            };

                            egui::Frame::NONE
                                .fill(if is_selected {
                                    egui::Color32::from_rgb(34, 42, 56)
                                } else {
                                    STRIP
                                })
                                .stroke(egui::Stroke::new(1.0, if is_selected { ACCENT } else { SEPARATOR }))
                                .inner_margin(egui::Margin::symmetric(8, 6))
                                .corner_radius(egui::CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new(status_badge).small().color(badge_color));
                                        ui.label(egui::RichText::new(timing_label).small().color(TEXT_MUTED));
                                    });
                                    if ui.selectable_label(is_selected, egui::RichText::new(format!("« {snippet} »")).small()).clicked() {
                                        state.selected_passage_id = Some(passage.passage_id.clone());
                                        state.passage_start_seconds = passage.start_us.unwrap_or(0) as f64 / 1_000_000.0;
                                        state.passage_end_seconds = passage.end_us.unwrap_or(3_000_000) as f64 / 1_000_000.0;
                                    }
                                });
                            ui.add_space(3.0);
                        }
                    }

                    if state.selected_passage_id.is_some() {
                        render_passage_inspector(ui, state, document, view);
                    }
                });
        });
}

fn render_col2_research_preview(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    sites_workspace: &mut crate::sites::Workspace,
    col_width: f32,
    col_height: f32,
    ctx: &egui::Context,
) {
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(10))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .show(ui, |ui| {
            ui.set_width((col_width - 20.0).max(100.0));
            ui.set_height((col_height - 20.0).max(100.0));

            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("2 · RECHERCHE & APERÇU DU VISUEL").strong().color(TEXT));
                if let Some(passage) = state.selected_passage_id.as_deref().and_then(|id| document.passage(id)) {
                    let snippet = passage.text.chars().take(22).collect::<String>();
                    ui.label(egui::RichText::new(format!("· « {snippet} »")).small().color(TEXT_MUTED));
                } else {
                    ui.label(egui::RichText::new("· Aucun passage sélectionné").small().color(TEXT_MUTED));
                }
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("col2-research-preview-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new("Requête de recherche (Sites : Pexels / Pixabay)").small().color(TEXT_MUTED));
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.candidate_query)
                                .desired_width(ui.available_width() - 8.0)
                                .hint_text("Mots-clés ou description de la scène…"),
                        );
                    });

                    let query = normalized_media_search_query(&state.candidate_query);
                    let query = if query.is_empty() {
                        state
                            .selected_passage_id
                            .as_deref()
                            .and_then(|id| document.passage(id))
                            .map(|passage| normalized_media_search_query(&passage.text))
                            .unwrap_or_default()
                    } else {
                        query
                    };
                    let query_is_valid = !query.is_empty()
                        && query.len() <= crate::sites::MEDIA_SEARCH_QUERY_MAX_BYTES;

                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .add_enabled(
                                query_is_valid,
                                egui::Button::new("🔍 Rechercher images (Sites)"),
                            )
                            .clicked()
                        {
                            sites_workspace.prepare_media_search(
                                query.clone(),
                                crate::sites::MediaSearchType::Images,
                            );
                        }
                        if ui
                            .add_enabled(
                                query_is_valid,
                                egui::Button::new("🎬 Rechercher vidéos (Sites)"),
                            )
                            .clicked()
                        {
                            sites_workspace.prepare_media_search(
                                query.clone(),
                                crate::sites::MediaSearchType::Videos,
                            );
                        }
                    });

                    ui.label(
                        egui::RichText::new("Sites s'ouvre prérempli sans lancer la recherche. Vérifiez la source et les droits avant usage.")
                            .small()
                            .color(TEXT_MUTED),
                    );

                    ui.add_space(6.0);

                    // 16:9 GRAND APERÇU
                    let preview_w = (ui.available_width() - 8.0).max(180.0);
                    let preview_h = (preview_w * 9.0 / 16.0).clamp(110.0, 230.0);

                    let selected_candidate = state
                        .selected_candidate_id
                        .as_deref()
                        .and_then(|id| document.candidate(id))
                        .cloned();

                    egui::Frame::NONE
                        .fill(egui::Color32::from_rgb(15, 18, 24))
                        .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 46, 58)))
                        .corner_radius(egui::CornerRadius::same(6))
                        .show(ui, |ui| {
                            ui.set_width(preview_w);
                            ui.set_height(preview_h);

                            if let Some(candidate) = &selected_candidate {
                                if !candidate.media_path.trim().is_empty() {
                                    let key = ScriptVisualPreviewKey {
                                        candidate_id: candidate.candidate_id.clone(),
                                        media_path: candidate.media_path.clone(),
                                        media_sha256: candidate.media_sha256.clone(),
                                    };
                                    ensure_candidate_file_status(key.clone(), state, ctx);
                                    ensure_candidate_preview(key.clone(), candidate.kind, state, ctx);

                                    let preview_err = state
                                        .preview_error
                                        .as_ref()
                                        .filter(|(k, _)| k == &key)
                                        .map(|(_, err)| err.clone());
                                    let preview_texture = state
                                        .preview_texture
                                        .as_ref()
                                        .filter(|(k, _)| k == &key)
                                        .map(|(_, tex)| (tex.id(), tex.size_vec2()));

                                    if let Some((tex_id, source_size)) = preview_texture {
                                        let scale = (preview_w / source_size.x).min(preview_h / source_size.y).min(1.0);
                                        ui.vertical_centered(|ui| {
                                            ui.add(egui::Image::new((tex_id, source_size)).fit_to_exact_size(source_size * scale));
                                        });
                                    } else if let Some(error) = preview_err {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(20.0);
                                            ui.colored_label(ERROR, format!("Erreur d'aperçu : {error}"));
                                            if ui.small_button("Retrouver le fichier...").clicked() {
                                                start_file_picker_for_candidate(candidate.candidate_id.clone(), state, ctx);
                                            }
                                        });
                                    } else {
                                        ui.vertical_centered(|ui| {
                                            ui.add_space(35.0);
                                            ui.spinner();
                                            ui.label(egui::RichText::new("Chargement de l'aperçu...").small().color(TEXT_MUTED));
                                        });
                                    }
                                } else {
                                    ui.vertical_centered(|ui| {
                                        ui.add_space(20.0);
                                        ui.label(egui::RichText::new("💡 Idée / Référence conceptuelle").strong().color(ACCENT));
                                        ui.add_space(4.0);
                                        ui.label(
                                            egui::RichText::new("Ce candidat est une note conceptuelle sans fichier local.")
                                                .small()
                                                .color(TEXT_MUTED),
                                        );
                                        ui.label(
                                            egui::RichText::new("Associez un fichier média pour prévisualiser et permettre le transfert.")
                                                .small()
                                                .color(TEXT_MUTED),
                                        );
                                        ui.add_space(6.0);
                                        if ui.button("+ Associer un fichier local...").clicked() {
                                            start_file_picker_for_candidate(candidate.candidate_id.clone(), state, ctx);
                                        }
                                    });
                                }
                            } else {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(24.0);
                                    ui.label(egui::RichText::new("🖼 Aucun visuel sélectionné").strong().color(TEXT_MUTED));
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new("Sélectionnez un candidat ci-dessous ou préparez une recherche dans Sites.")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.add_space(6.0);
                                    ui.horizontal_centered(|ui| {
                                        if ui.small_button("+ Ajouter fichier local").clicked() {
                                            start_file_picker(state, ctx);
                                        }
                                        if ui.small_button("+ Ajouter idée / réf.").clicked() {
                                            state.candidate_kind = VisualCandidateKind::Idea;
                                        }
                                    });
                                });
                            }
                        });

                    if let Some(candidate) = &selected_candidate {
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new(&candidate.title).strong());
                            ui.label(egui::RichText::new(format!("({})", candidate.kind.label())).small().color(TEXT_MUTED));
                            let rights_str = rights_label(&candidate.declared_use);
                            let rights_color = if candidate.rights_declared() {
                                egui::Color32::from_rgb(52, 211, 153)
                            } else {
                                WARNING
                            };
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(egui::RichText::new(rights_str).small().color(rights_color));
                            });
                        });
                    }

                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(format!("Candidats visuels ({})", document.candidates.len())).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("+ Idée / Réf.").clicked() {
                                let candidate = ScriptVisualCandidate {
                                    candidate_id: uuid::Uuid::new_v4().to_string(),
                                    kind: VisualCandidateKind::Idea,
                                    title: if state.candidate_title.trim().is_empty() { "Nouvelle idée".into() } else { std::mem::take(&mut state.candidate_title) },
                                    description: std::mem::take(&mut state.candidate_description),
                                    rationale: None,
                                    origin: ScriptVisualOrigin::default(),
                                    recommendation_role: ScriptVisualRecommendationRole::default(),
                                    display_duration_us: None,
                                    query: std::mem::take(&mut state.candidate_query),
                                    source_url: std::mem::take(&mut state.candidate_source_url),
                                    provider: std::mem::take(&mut state.candidate_provider),
                                    creator: String::new(),
                                    license: String::new(),
                                    credit: String::new(),
                                    declared_use: String::new(),
                                    media_path: String::new(),
                                    media_sha256: String::new(),
                                    media_duration_us: 0,
                                    media_width: 0,
                                    media_height: 0,
                                    media_fps_num: 0,
                                    media_fps_den: 1,
                                    passage_ids: state.selected_passage_id.iter().cloned().collect(),
                                };
                                state.selected_candidate_id = Some(candidate.candidate_id.clone());
                                document.candidates.push(candidate);
                                mark_dirty(state);
                            }
                            if ui.small_button("+ Fichier local").clicked() {
                                start_file_picker(state, ctx);
                            }
                        });
                    });

                    if document.candidates.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            egui::RichText::new("Aucun candidat visuel enregistré. Cliquez sur « + Fichier local » ou « + Idée / Réf. » ci-dessus.")
                                .small()
                                .color(TEXT_MUTED),
                        );
                    } else {
                        for candidate in &document.candidates {
                            let is_selected = state.selected_candidate_id.as_deref() == Some(candidate.candidate_id.as_str());
                            let has_file = !candidate.media_path.is_empty();
                            let is_placed = document.placements.iter().any(|p| p.candidate_id == candidate.candidate_id);

                            egui::Frame::NONE
                                .fill(if is_selected {
                                    egui::Color32::from_rgb(34, 42, 56)
                                } else {
                                    STRIP
                                })
                                .stroke(egui::Stroke::new(1.0, if is_selected { ACCENT } else { SEPARATOR }))
                                .inner_margin(egui::Margin::symmetric(8, 6))
                                .corner_radius(egui::CornerRadius::same(4))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let icon = if candidate.kind == VisualCandidateKind::Video {
                                            "🎬"
                                        } else if has_file {
                                            "🖼"
                                        } else {
                                            "💡"
                                        };
                                        ui.label(icon);
                                        if ui.selectable_label(is_selected, &candidate.title).clicked() {
                                            state.selected_candidate_id = Some(candidate.candidate_id.clone());
                                            state.selected_placement_id = document
                                                .placements
                                                .iter()
                                                .find(|p| p.candidate_id == candidate.candidate_id)
                                                .map(|p| p.placement_id.clone());
                                        }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            ui.label(
                                                egui::RichText::new(if is_placed { "Sur timeline" } else { "À placer" })
                                                    .small()
                                                    .color(TEXT_MUTED),
                                            );
                                        });
                                    });
                                });
                            ui.add_space(3.0);
                        }
                    }

                    if state.selected_candidate_id.is_some() {
                        render_candidate_inspector(ui, state, document, ctx);
                    }
                });
        });
}

fn render_col3_inspector_transfer(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    col_width: f32,
    col_height: f32,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(10))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .show(ui, |ui| {
            ui.set_width((col_width - 20.0).max(100.0));
            ui.set_height((col_height - 20.0).max(100.0));

            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("3 · INSPECTEUR & TRANSFERT").strong().color(TEXT));
            });
            ui.separator();

            egui::ScrollArea::vertical()
                .id_salt("col3-inspector-transfer-scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let selected_placement_id = state.selected_placement_id.clone();
                    let selected_index = selected_placement_id.as_deref().and_then(|id| {
                        document.placements.iter().position(|p| p.placement_id == id)
                    });

                    if let Some(index) = selected_index {
                        render_selected_placement(ui, state, document, index, view, pending_open_composition_id, ctx);
                    } else {
                        if let Some(candidate_id) = state.selected_candidate_id.clone() {
                            if let Some(candidate) = document.candidate(&candidate_id).cloned() {
                                ui.label(egui::RichText::new("SYNCHRONISER VERS LE MONTAGE").strong());
                                ui.add_space(4.0);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "Candidat : {} ({})",
                                        candidate.title,
                                        candidate.kind.label()
                                    ))
                                    .small()
                                    .color(TEXT_MUTED),
                                );
                                ui.add_space(8.0);

                                ui.horizontal_wrapped(|ui| {
                                    ui.label("Début (s)");
                                    ui.add(egui::DragValue::new(&mut state.placement_start_seconds).speed(0.05).range(0.0..=21_600.0));
                                    ui.label("Fin (s)");
                                    ui.add(egui::DragValue::new(&mut state.placement_end_seconds).speed(0.05).range(0.01..=21_600.0));
                                    ui.label("Entrée source (s)");
                                    ui.add(egui::DragValue::new(&mut state.placement_source_in_seconds).speed(0.05).range(0.0..=21_600.0));
                                });
                                ui.add_space(8.0);

                                if ui.button("+ Ajouter ce visuel à la timeline dédiée").clicked() {
                                    let placement = ScriptVisualPlacement {
                                        placement_id: uuid::Uuid::new_v4().to_string(),
                                        candidate_id: candidate.candidate_id.clone(),
                                        review_state: ScriptVisualPlacementReviewState::default(),
                                        passage_ids: candidate.passage_ids.clone(),
                                        start_us: (state.placement_start_seconds * 1_000_000.0).round() as i64,
                                        end_us: (state.placement_end_seconds * 1_000_000.0).round() as i64,
                                        timing_basis: VisualTimingBasis::Manual,
                                        source_in_us: (state.placement_source_in_seconds * 1_000_000.0).round() as i64,
                                        timing_needs_review: false,
                                    };
                                    state.selected_placement_id = Some(placement.placement_id.clone());
                                    document.placements.push(placement);
                                    mark_dirty(state);
                                }
                            }
                        } else {
                            ui.add_space(8.0);
                            egui::Frame::NONE
                                .fill(egui::Color32::from_rgb(20, 25, 34))
                                .stroke(egui::Stroke::new(1.0, egui::Color32::from_rgb(38, 46, 58)))
                                .inner_margin(egui::Margin::same(12))
                                .corner_radius(egui::CornerRadius::same(6))
                                .show(ui, |ui| {
                                    ui.label(
                                        egui::RichText::new("🎯 Inspecteur & Transfert")
                                            .strong()
                                            .color(TEXT),
                                    );
                                    ui.add_space(4.0);
                                    ui.label(
                                        egui::RichText::new("Cet inspecteur permet d'ajuster le minutage et de transférer des visuels vers le montage officiel dès qu'un élément est sélectionné.")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.add_space(10.0);
                                    ui.label(
                                        egui::RichText::new("Pour commencer :")
                                            .small()
                                            .strong()
                                            .color(ACCENT),
                                    );
                                    ui.add_space(3.0);
                                    ui.label(
                                        egui::RichText::new("1. Découpez un passage dans le script (colonne 1).")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.label(
                                        egui::RichText::new("2. Associez un média ou une idée visuelle (colonne 2).")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                    ui.label(
                                        egui::RichText::new("3. Cliquez sur un visuel candidat ou un segment sur la timeline pour le caler et le transférer.")
                                            .small()
                                            .color(TEXT_MUTED),
                                    );
                                });
                        }
                    }
                });
        });
}

struct ScriptVisualReceiptUiState {
    label: String,
    detail: Option<String>,
    color: egui::Color32,
    exact: bool,
    evidence: Vec<String>,
}

fn receipt_evidence(
    receipt: &crate::editing_studio::ScriptVisualTransferReceipt,
    composition: Option<&Composition>,
) -> Vec<String> {
    let request_hash = if receipt.request_sha256.is_empty() {
        "indisponible pour ce reçu historique".to_owned()
    } else {
        receipt.request_sha256.clone()
    };
    let provenance = receipt
        .provenance
        .as_ref()
        .map(|provenance| {
            format!(
                "{} · licence déclarée : {} · usage déclaré : {}",
                if provenance.provider.is_empty() {
                    "fichier local"
                } else {
                    provenance.provider.as_str()
                },
                if provenance.license.is_empty() {
                    "non renseignée"
                } else {
                    provenance.license.as_str()
                },
                if provenance.declared_use.is_empty() {
                    "non renseigné"
                } else {
                    provenance.declared_use.as_str()
                },
            )
        })
        .unwrap_or_else(|| "Provenance détaillée absente du reçu historique.".into());
    let expected_duration = receipt
        .placement_end_us
        .saturating_sub(receipt.placement_start_us);
    let mut evidence = vec![
        format!(
            "Opération {} · demande SHA-256 {}",
            receipt.operation_id, request_hash
        ),
        format!(
            "Asset attendu {} · média SHA-256 {}",
            receipt.asset_id, receipt.source_sha256
        ),
        format!(
            "Cible reçue · piste {} · {:.3}–{:.3} s · entrée source {:.3} s · durée {:.3} s",
            receipt.track_id,
            receipt.placement_start_us as f64 / 1_000_000.0,
            receipt.placement_end_us as f64 / 1_000_000.0,
            receipt.source_in_us as f64 / 1_000_000.0,
            expected_duration as f64 / 1_000_000.0,
        ),
        format!("Provenance enregistrée · {provenance}"),
    ];
    if let Some(composition) = composition {
        let video = composition
            .video_clips
            .iter()
            .find(|clip| clip.clip_id == receipt.clip_id)
            .map(|clip| {
                format!(
                    "Clip cible actuel {} · piste {} · {:.3}–{:.3} s · entrée source {:.3} s · asset {}",
                    clip.clip_id,
                    clip.track_id,
                    clip.start_us as f64 / 1_000_000.0,
                    clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0,
                    clip.source_in_us as f64 / 1_000_000.0,
                    clip.asset_id,
                )
            });
        let image = composition
            .image_clips
            .iter()
            .find(|clip| clip.clip_id == receipt.clip_id)
            .map(|clip| {
                format!(
                    "Clip cible actuel {} · piste {} · {:.3}–{:.3} s · asset {}",
                    clip.clip_id,
                    clip.track_id,
                    clip.start_us as f64 / 1_000_000.0,
                    clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0,
                    clip.asset_id,
                )
            });
        if let Some(current_clip) = video.or(image) {
            evidence.push(current_clip);
        } else {
            evidence.push(format!(
                "Clip cible actuel {} · absent de la composition révision {}",
                receipt.clip_id, composition.revision
            ));
        }
        if let Some(asset) = composition
            .assets
            .iter()
            .find(|asset| asset.asset_id == receipt.asset_id)
        {
            evidence.push(format!(
                "Asset actuel {} · SHA-256 {}",
                asset.asset_id, asset.sha256
            ));
        } else {
            evidence.push(format!(
                "Asset actuel {} · absent de la composition",
                receipt.asset_id
            ));
        }
    } else {
        evidence.push(
            "Composition actuelle indisponible; le reçu et son intention restent conservés.".into(),
        );
    }
    evidence
}

fn format_transfer_provenance(provenance: &ScriptVisualTransferProvenance) -> String {
    let value_or_unknown = |value: &str| -> String {
        if value.trim().is_empty() {
            "non indiqué".to_owned()
        } else {
            value.to_owned()
        }
    };
    format!(
        "Provenance figée · fournisseur {} · auteur {} · droits {} · usage {}",
        value_or_unknown(&provenance.provider),
        value_or_unknown(&provenance.creator),
        value_or_unknown(&provenance.license),
        value_or_unknown(&provenance.declared_use),
    )
}

fn transfer_receipt_state(
    receipt: &crate::editing_studio::ScriptVisualTransferReceipt,
    compositions: &[Composition],
) -> ScriptVisualReceiptUiState {
    let Some(composition) = compositions
        .iter()
        .find(|composition| composition.composition_id == receipt.composition_id)
    else {
        return ScriptVisualReceiptUiState {
            label: "Montage cible introuvable".into(),
            detail: Some("Le reçu est conservé; vérifie le projet et son stockage local.".into()),
            color: WARNING,
            exact: false,
            evidence: receipt_evidence(receipt, None),
        };
    };
    let expected_duration = receipt.placement_end_us - receipt.placement_start_us;
    let video = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == receipt.clip_id);
    let image = composition
        .image_clips
        .iter()
        .find(|clip| clip.clip_id == receipt.clip_id);
    let Some((asset_id, track_id, start_us, duration_us, source_in_us)) = video
        .map(|clip| {
            (
                clip.asset_id.as_str(),
                clip.track_id.as_str(),
                clip.start_us,
                clip.duration_us,
                Some(clip.source_in_us),
            )
        })
        .or_else(|| {
            image.map(|clip| {
                (
                    clip.asset_id.as_str(),
                    clip.track_id.as_str(),
                    clip.start_us,
                    clip.duration_us,
                    None,
                )
            })
        })
    else {
        return ScriptVisualReceiptUiState {
            label: "Transféré puis retiré du montage".into(),
            detail: Some(format!(
                "Le reçu {} est conservé. Aucun clip portant son identifiant n’est présent.",
                &receipt.clip_id[..8.min(receipt.clip_id.len())]
            )),
            color: WARNING,
            exact: false,
            evidence: receipt_evidence(receipt, Some(composition)),
        };
    };
    let asset_matches = composition.assets.iter().any(|asset| {
        asset.asset_id == receipt.asset_id
            && asset.sha256.eq_ignore_ascii_case(&receipt.source_sha256)
    });
    let exact = asset_id == receipt.asset_id
        && track_id == receipt.track_id
        && start_us == receipt.placement_start_us
        && duration_us == expected_duration
        && source_in_us.is_none_or(|source_in| source_in == receipt.source_in_us)
        && asset_matches;
    if exact {
        ScriptVisualReceiptUiState {
            label: "Clip présent · transfert inchangé".into(),
            detail: Some(format!(
                "Montage révision {} · piste {} · clip {}",
                composition.revision,
                receipt.track_id,
                &receipt.clip_id[..8.min(receipt.clip_id.len())]
            )),
            color: ACCENT,
            exact: true,
            evidence: receipt_evidence(receipt, Some(composition)),
        }
    } else {
        ScriptVisualReceiptUiState {
            label: "Transféré puis modifié dans le montage".into(),
            detail: Some(
                "Le reçu reste historique; son contenu ne sera pas rejoué ni écrasé.".into(),
            ),
            color: WARNING,
            exact: false,
            evidence: receipt_evidence(receipt, Some(composition)),
        }
    }
}

fn render_placement_and_transfer(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let busy = state.save_rx.is_some()
        || state.candidate_import_rx.is_some()
        || state.transfer_rx.is_some()
        || state.file_picker_rx.is_some();
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.heading("Synchroniser et transférer");
            ui.label(egui::RichText::new("Le placement est d’abord enregistré dans cette timeline. Le transfert crée ensuite un clip dans un montage du même projet.").small().color(TEXT_MUTED));
            ui.label(egui::RichText::new("À la création, le placement reprend les passages du candidat; ses associations restent ensuite modifiables séparément.").small().color(TEXT_MUTED));
            ui.horizontal_wrapped(|ui| {
                ui.label("Candidat");
                if document.candidates.is_empty() {
                    ui.label("Ajoute une idée, une référence ou un média local.");
                } else {
                    if state.selected_candidate_id.as_deref().is_none_or(|selected| {
                        !document.candidates.iter().any(|candidate| candidate.candidate_id == selected)
                    }) {
                        state.selected_candidate_id = Some(document.candidates[0].candidate_id.clone());
                    }
                    egui::ComboBox::from_id_salt("script-visuals-placement-candidate")
                        .selected_text(
                            state.selected_candidate_id.as_deref()
                                .and_then(|id| document.candidate(id))
                                .map(|candidate| candidate.title.as_str())
                                .unwrap_or("Choisir un candidat"),
                        )
                        .show_ui(ui, |ui| {
                            for candidate in &document.candidates {
                                ui.selectable_value(
                                    &mut state.selected_candidate_id,
                                    Some(candidate.candidate_id.clone()),
                                    format!("{} · {}", candidate.kind.label(), candidate.title),
                                );
                            }
                        });
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Début (s)");
                ui.add(egui::DragValue::new(&mut state.placement_start_seconds).speed(0.05).range(0.0..=21_600.0));
                ui.label("Fin (s)");
                ui.add(egui::DragValue::new(&mut state.placement_end_seconds).speed(0.05).range(0.01..=21_600.0));
                ui.label("Entrée source (s)");
                ui.add(egui::DragValue::new(&mut state.placement_source_in_seconds).speed(0.05).range(0.0..=21_600.0));
                if ui
                    .add_enabled(
                        !busy
                            && !state.dirty
                            && state.selected_candidate_id.as_deref()
                                .is_some_and(|id| document.candidate(id).is_some())
                            && state.placement_end_seconds > state.placement_start_seconds,
                        egui::Button::new("Ajouter à la timeline dédiée"),
                    )
                    .clicked()
                {
                    if let Some(candidate_id) = state.selected_candidate_id.clone() {
                        let passage_ids = document
                            .candidate(&candidate_id)
                            .map(|candidate| candidate.passage_ids.clone())
                            .unwrap_or_default();
                        let placement = ScriptVisualPlacement {
                            placement_id: uuid::Uuid::new_v4().to_string(),
                            candidate_id,
                            review_state: ScriptVisualPlacementReviewState::default(),
                            passage_ids,
                            start_us: (state.placement_start_seconds * 1_000_000.0).round() as i64,
                            end_us: (state.placement_end_seconds * 1_000_000.0).round() as i64,
                            timing_basis: VisualTimingBasis::Manual,
                            source_in_us: (state.placement_source_in_seconds * 1_000_000.0).round() as i64,
                            timing_needs_review: false,
                        };
                        state.selected_placement_id = Some(placement.placement_id.clone());
                        document.placements.push(placement);
                        mark_dirty(state);
                    }
                }
            });
            ui.separator();
            let selected_placement_id = state.selected_placement_id.clone();
            let selected_index = selected_placement_id.as_deref().and_then(|id| {
                document.placements.iter().position(|placement| placement.placement_id == id)
            });
            if let Some(index) = selected_index {
                render_selected_placement(ui, state, document, index, view, pending_open_composition_id, ctx);
            } else {
                ui.label(egui::RichText::new("Sélectionne un segment de la ligne Visuels pour voir son état et sa destination.").color(TEXT_MUTED));
            }
        });
}

fn has_prepared_transfer_operation(state: &ScriptVisualsUiState) -> bool {
    state.transfer_operations.values().any(|operation| {
        operation.status == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
    })
}

fn has_reconcile_transfer_operation(state: &ScriptVisualsUiState) -> bool {
    state.transfer_operations.values().any(|operation| {
        operation.status == crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
    })
}

fn receipt_for_placement(
    state: &ScriptVisualsUiState,
    placement_id: &str,
) -> Option<crate::editing_studio::ScriptVisualTransferReceipt> {
    receipts_for_placement(state, placement_id)
        .into_iter()
        .last()
}

fn receipts_for_placement(
    state: &ScriptVisualsUiState,
    placement_id: &str,
) -> Vec<crate::editing_studio::ScriptVisualTransferReceipt> {
    let mut receipts = state
        .transfer_receipts
        .values()
        .filter(|receipt| receipt.placement_id == placement_id)
        .cloned()
        .collect::<Vec<_>>();
    receipts.sort_by_key(|receipt| (receipt.committed_at_ms, receipt.operation_id.clone()));
    receipts
}

fn operation_for_placement(
    state: &ScriptVisualsUiState,
    placement_id: &str,
) -> Option<crate::editing_studio::ScriptVisualTransferOperation> {
    state
        .transfer_operations
        .values()
        .filter(|operation| operation.placement_id == placement_id)
        .max_by_key(|operation| {
            let priority = match operation.status {
                crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared => 5,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile => 4,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Committed => 3,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Cancelled => 2,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Undone => 1,
            };
            (
                priority,
                operation.updated_at_ms,
                operation.operation_id.clone(),
            )
        })
        .cloned()
}

fn render_pending_transfer_recovery(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let mut unresolved = state
        .transfer_operations
        .values()
        .filter(|operation| {
            matches!(
                operation.status,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                    | crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
            )
        })
        .cloned()
        .collect::<Vec<_>>();
    unresolved.sort_by_key(|operation| (operation.updated_at_ms, operation.operation_id.clone()));
    if unresolved.is_empty() {
        return;
    }

    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, WARNING))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.heading("Transferts à reprendre ou à vérifier");
            ui.label(
                egui::RichText::new(
                    "Chaque envoi conserve sa destination et son intention. Une reprise ne crée pas un second clip; une opération ambiguë reste bloquée jusqu’à vérification.",
                )
                .small()
                .color(TEXT_MUTED),
            );
            for operation in unresolved {
                ui.separator();
                let target_name = state
                    .compositions
                    .iter()
                    .find(|composition| {
                        composition.composition_id == operation.request.composition_id
                    })
                    .map(|composition| composition.name.as_str())
                    .unwrap_or("Montage cible indisponible");
                let candidate_title = operation
                    .candidate_snapshot
                    .as_ref()
                    .map(|candidate| candidate.title.as_str())
                    .unwrap_or("Candidat figé");
                ui.horizontal_wrapped(|ui| {
                    ui.strong(candidate_title);
                    ui.label(format!("→ {target_name}"));
                    ui.label(format!(
                        "opération {} · placement {}",
                        &operation.operation_id[..8.min(operation.operation_id.len())],
                        &operation.placement_id[..8.min(operation.placement_id.len())]
                    ));
                });
                match operation.status {
                    crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared => {
                        let worker_alive = operation.worker_is_alive();
                        ui.label(if worker_alive {
                            egui::RichText::new(
                                "Le transfert tourne dans une autre fenêtre; attends son reçu ou recharge son état.",
                            )
                            .color(WARNING)
                        } else {
                            egui::RichText::new(
                                "Aucun commit confirmé. La reprise revérifie les révisions et l’empreinte avant d’insérer le clip réservé.",
                            )
                            .color(WARNING)
                        });
                        ui.horizontal_wrapped(|ui| {
                            if !state.loading && ui.button("Recharger l’état").clicked()
                            {
                                state.transfer_journal_refresh_required = true;
                                let project_id = state.project_id.clone();
                                start_load(&project_id, state, ctx);
                            }
                            if ui
                                .add_enabled(
                                    !worker_alive
                                        && !busy_state(state)
                                        && !state.dirty
                                        && !state.transfer_journal_refresh_required,
                                    egui::Button::new("Reprendre cet envoi"),
                                )
                                .clicked()
                            {
                                start_resume_transfer(
                                    operation.operation_id.clone(),
                                    state,
                                    ctx,
                                );
                            }
                            let cancel_label = if state.dirty {
                                "Copier le brouillon puis annuler sans insertion"
                            } else {
                                "Annuler sans insertion"
                            };
                            if ui
                                .add_enabled(
                                    !worker_alive
                                        && !busy_state(state)
                                        && !state.transfer_journal_refresh_required,
                                    egui::Button::new(cancel_label),
                                )
                                .clicked()
                            {
                                if state.dirty {
                                    if let Some(document) = &state.document {
                                        if let Ok(snapshot) = serde_json::to_string_pretty(document) {
                                            ctx.copy_text(snapshot);
                                        }
                                    }
                                }
                                start_transfer_action(
                                    operation.project_id.clone(),
                                    operation.document_id.clone(),
                                    operation.operation_id.clone(),
                                    false,
                                    state,
                                    ctx,
                                );
                            }
                        });
                    }
                    crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile => {
                        ui.colored_label(
                            ERROR,
                            "Le reçu, le clip ou l’asset réservé ne concorde pas. Ne relance pas cet envoi avant vérification.",
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    !busy_state(state)
                                        && !state.dirty
                                        && !state.transfer_journal_refresh_required
                                        && !operation.worker_is_alive(),
                                    egui::Button::new("Vérifier reçu, clip et asset"),
                                )
                                .on_hover_text(
                                    "Relit le reçu, le montage et l’asset réservé. N’insère jamais de clip; le fichier réservé n’est nettoyé qu’après preuve qu’il n’est référencé par aucun montage.",
                                )
                                .clicked()
                            {
                                start_transfer_reconciliation(
                                    operation.operation_id.clone(),
                                    state,
                                    ctx,
                                );
                            }
                            if state.compositions.iter().any(|composition| {
                                composition.composition_id == operation.request.composition_id
                            }) && ui.button("Ouvrir le montage cible").clicked()
                            {
                                state.destination_composition_id =
                                    operation.request.composition_id.clone();
                                state.selected_placement_id =
                                    Some(operation.placement_id.clone());
                                *pending_open_composition_id =
                                    Some(operation.request.composition_id.clone());
                                *view = EditingStudioView::MontageVideo;
                            }
                            ui.label("Le brouillon reste conservé; cette opération est bloquée.");
                        });
                    }
                    _ => {}
                }
            }
            if has_prepared_transfer_operation(state) || has_reconcile_transfer_operation(state) {
                ui.label(
                    egui::RichText::new(
                        "Le document est figé jusqu’à la reprise, l’annulation ou la vérification du transfert, car l’opération conserve sa révision source.",
                    )
                    .small()
                    .color(TEXT_MUTED),
                );
            }
        });
}

fn render_transfer_journal_refresh_guard(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if !state.transfer_journal_refresh_required {
        return;
    }
    egui::Frame::group(ui.style())
        .fill(PANEL)
        .stroke(egui::Stroke::new(1.0, WARNING))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.colored_label(
                WARNING,
                "L’état du dernier transfert n’est pas encore confirmé. Le document et les nouveaux envois restent bloqués jusqu’au rechargement du journal.",
            );
            ui.horizontal(|ui| {
                if state.loading {
                    ui.spinner();
                    ui.label("Relecture du journal…");
                } else if ui.button("Recharger le journal des transferts").clicked() {
                    let project_id = state.project_id.clone();
                    start_load(&project_id, state, ctx);
                }
            });
        });
}

fn render_selected_placement(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    document: &mut ScriptVisualDocument,
    index: usize,
    view: &mut EditingStudioView,
    pending_open_composition_id: &mut Option<String>,
    ctx: &egui::Context,
) {
    let mut placement = document.placements[index].clone();
    let stale_voice_timing =
        placement_has_stale_voice_timing(document, &placement, &state.compositions);
    let candidate = document.candidate(&placement.candidate_id).cloned();
    if let Some(candidate) = candidate
        .as_ref()
        .filter(|candidate| !candidate.media_path.trim().is_empty())
    {
        ensure_candidate_file_status(
            ScriptVisualPreviewKey {
                candidate_id: candidate.candidate_id.clone(),
                media_path: candidate.media_path.clone(),
                media_sha256: candidate.media_sha256.clone(),
            },
            state,
            ctx,
        );
    }
    let receipt = receipt_for_placement(state, &placement.placement_id);
    let placement_receipts = receipts_for_placement(state, &placement.placement_id);
    let operation = operation_for_placement(state, &placement.placement_id);
    if placement_receipts.len() > 1 {
        ui.colored_label(
            WARNING,
            format!(
                "{} reçus distincts existent pour ce placement. Aucun autre transfert ne sera autorisé; vérifie chaque destination ci-dessous.",
                placement_receipts.len()
            ),
        );
        for historical_receipt in &placement_receipts {
            let target_name = state
                .compositions
                .iter()
                .find(|composition| composition.composition_id == historical_receipt.composition_id)
                .map(|composition| composition.name.as_str())
                .unwrap_or("Montage cible indisponible");
            let reconciliation = transfer_receipt_state(historical_receipt, &state.compositions);
            ui.collapsing(
                format!(
                    "{} · {} · opération {}",
                    reconciliation.label, target_name, historical_receipt.operation_id,
                ),
                |ui| {
                    for line in &reconciliation.evidence {
                        ui.label(egui::RichText::new(line).small().color(TEXT_MUTED));
                    }
                    ui.horizontal_wrapped(|ui| {
                        if state.compositions.iter().any(|composition| {
                            composition.composition_id == historical_receipt.composition_id
                        }) && ui.button("Ouvrir cette cible dans Montage vidéo").clicked()
                        {
                            state.destination_composition_id =
                                historical_receipt.composition_id.clone();
                            state.selected_placement_id =
                                Some(historical_receipt.placement_id.clone());
                            *pending_open_composition_id =
                                Some(historical_receipt.composition_id.clone());
                            *view = EditingStudioView::MontageVideo;
                        }
                    });
                },
            );
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(
                candidate
                    .as_ref()
                    .map(|candidate| candidate.title.as_str())
                    .unwrap_or("Candidat absent"),
            )
            .strong(),
        );
        ui.label(format!(
            "{}–{} s",
            placement.start_us / 1_000_000,
            placement.end_us / 1_000_000
        ));
        if let Some(receipt) = receipt.as_ref() {
            ui.label(
                egui::RichText::new(format!(
                    "Transféré · rév. {} → {}",
                    receipt.composition_revision_before, receipt.composition_revision_after
                ))
                .color(ACCENT),
            );
        } else if let Some(operation) = &operation {
            let label = if operation.status
                == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                && operation.worker_is_alive()
            {
                "envoi en cours dans une autre fenêtre"
            } else {
                operation.status.label()
            };
            ui.label(egui::RichText::new(label).color(
                if operation.status
                    == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
                {
                    WARNING
                } else {
                    TEXT_MUTED
                },
            ));
        } else {
            ui.label(egui::RichText::new("Pas encore transféré").color(TEXT_MUTED));
        }
    });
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
    if render_passage_link_editor(
        ui,
        "Passages concernés par ce placement",
        &passage_options,
        &mut document.placements[index].passage_ids,
        state.selected_passage_id.as_deref(),
        receipt.is_none() && operation.is_none(),
        "script-visual-placement-passage-links",
    ) {
        placement.passage_ids = document.placements[index].passage_ids.clone();
        mark_dirty(state);
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            operation.status == crate::editing_studio::ScriptVisualTransferOperationStatus::Prepared
        })
    {
        ui.label(
            egui::RichText::new(
                "Cette opération est affichée dans le panneau de reprise ci-dessus.",
            )
            .small()
            .color(WARNING),
        );
        return;
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            operation.status
                == crate::editing_studio::ScriptVisualTransferOperationStatus::Cancelled
        })
    {
        if ui
            .button("Créer un nouveau placement pour réessayer")
            .clicked()
        {
            let mut replacement = placement.clone();
            replacement.placement_id = uuid::Uuid::new_v4().to_string();
            document.placements.push(replacement.clone());
            state.selected_placement_id = Some(replacement.placement_id);
            mark_dirty(state);
        }
        ui.label(egui::RichText::new("L’intention annulée reste conservée dans l’historique. Le nouveau placement aura son propre identifiant.").small().color(TEXT_MUTED));
        return;
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            operation.status
                == crate::editing_studio::ScriptVisualTransferOperationStatus::Reconcile
        })
    {
        ui.colored_label(
            ERROR,
            "L’envoi contient un état ambigu. Il est bloqué jusqu’à vérification du montage cible.",
        );
        return;
    }
    if receipt.is_none()
        && operation.as_ref().is_some_and(|operation| {
            matches!(
                operation.status,
                crate::editing_studio::ScriptVisualTransferOperationStatus::Committed
                    | crate::editing_studio::ScriptVisualTransferOperationStatus::Undone
            )
        })
    {
        ui.colored_label(
            ERROR,
            "Le journal indique un transfert terminal mais son reçu est absent. Recharge le document et vérifie le montage cible avant toute nouvelle insertion.",
        );
        return;
    }
    if receipt.is_none() && operation.is_none() {
        let mut start_seconds = placement.start_us as f64 / 1_000_000.0;
        let mut end_seconds = placement.end_us as f64 / 1_000_000.0;
        let mut source_in_seconds = placement.source_in_us as f64 / 1_000_000.0;
        let mut timing_basis = placement.timing_basis;
        let mut remove_placement = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Ajuster le segment");
            ui.add(
                egui::DragValue::new(&mut start_seconds)
                    .speed(0.05)
                    .range(0.0..=21_600.0),
            );
            ui.label("à");
            ui.add(
                egui::DragValue::new(&mut end_seconds)
                    .speed(0.05)
                    .range(0.01..=21_600.0),
            );
            ui.label("Entrée source");
            ui.add(
                egui::DragValue::new(&mut source_in_seconds)
                    .speed(0.05)
                    .range(0.0..=21_600.0),
            );
            egui::ComboBox::from_id_salt((
                "script-visual-placement-basis",
                &placement.placement_id,
            ))
            .selected_text(timing_basis.label())
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut timing_basis, VisualTimingBasis::Manual, "Manuel");
                ui.selectable_value(&mut timing_basis, VisualTimingBasis::Estimated, "Estimé");
                ui.selectable_value(&mut timing_basis, VisualTimingBasis::Imported, "Importé");
            });
            remove_placement = ui.small_button("Retirer de cette timeline").clicked();
        });
        let start_us = (start_seconds.max(0.0) * 1_000_000.0).round() as i64;
        let end_us = (end_seconds.max(0.0) * 1_000_000.0).round() as i64;
        let source_in_us = (source_in_seconds.max(0.0) * 1_000_000.0).round() as i64;
        if end_us > start_us
            && end_us <= 21_600_000_000
            && source_in_us <= 21_600_000_000
            && (start_us != placement.start_us
                || end_us != placement.end_us
                || source_in_us != placement.source_in_us
                || timing_basis != placement.timing_basis)
        {
            let updated = &mut document.placements[index];
            updated.start_us = start_us;
            updated.end_us = end_us;
            updated.source_in_us = source_in_us;
            updated.timing_basis = timing_basis;
            updated.timing_needs_review = false;
            mark_dirty(state);
        }
        if remove_placement {
            document.placements.remove(index);
            state.selected_placement_id = None;
            mark_dirty(state);
            return;
        }
    }
    if placement.timing_needs_review
        && receipt.is_none()
        && operation.is_none()
        && ui
            .button("Confirmer ces temps après vérification")
            .clicked()
    {
        document.placements[index].timing_needs_review = false;
        mark_dirty(state);
    }
    let linked_passage_needs_review = placement.passage_ids.iter().any(|id| {
        document.passage(id).is_some_and(|passage| {
            passage.needs_review
                || passage.timing_needs_review
                || passage.decision != VisualDecision::Unresolved
        })
    });
    if placement.timing_needs_review {
        ui.colored_label(
            WARNING,
            "La voix repère a changé. Vérifie cette plage puis modifie ses temps ou confirme-les explicitement.",
        );
    }
    if stale_voice_timing && !placement.timing_needs_review {
        ui.colored_label(
            WARNING,
            "Le repère voix a changé depuis ces temps estimés/importés. Actualise la référence et vérifie les temps, ou passe ce placement à un timing manuel explicite.",
        );
    }
    if linked_passage_needs_review {
        ui.colored_label(ERROR, "Un passage lié a changé ou porte une décision explicite. Mets-le à jour avant le transfert.");
    }
    if placement.review_state != ScriptVisualPlacementReviewState::Approved {
        ui.colored_label(
            WARNING,
            "Valide ce plan dans l’inspecteur narratif avant de le transférer.",
        );
    }
    if let Some(receipt) = receipt.as_ref() {
        let reconciliation = transfer_receipt_state(receipt, &state.compositions);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new(reconciliation.label.clone())
                    .strong()
                    .color(reconciliation.color),
            );
            if let Some(detail) = reconciliation.detail.as_deref() {
                ui.label(egui::RichText::new(detail).small().color(TEXT_MUTED));
            }
        });
        ui.collapsing("Détails vérifiables du reçu", |ui| {
            for line in &reconciliation.evidence {
                ui.label(egui::RichText::new(line).small().color(TEXT_MUTED));
            }
            if let Some(provenance) = receipt.provenance.as_ref() {
                ui.label(
                    egui::RichText::new(format_transfer_provenance(provenance))
                        .small()
                        .color(TEXT_MUTED),
                );
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Afficher dans Montage vidéo").clicked() {
                state.destination_composition_id = receipt.composition_id.clone();
                state.selected_placement_id = Some(receipt.placement_id.clone());
                *pending_open_composition_id = Some(receipt.composition_id.clone());
                *view = EditingStudioView::MontageVideo;
            }
            if ui.button("Afficher dans Timeline").clicked() {
                state.destination_composition_id = receipt.composition_id.clone();
                state.selected_placement_id = Some(receipt.placement_id.clone());
                *pending_open_composition_id = Some(receipt.composition_id.clone());
                *view = EditingStudioView::Timeline;
            }
            ui.label(
                egui::RichText::new(format!(
                    "Piste {} · clip {}",
                    receipt.track_id,
                    &receipt.clip_id[..8.min(receipt.clip_id.len())]
                ))
                .small()
                .color(TEXT_MUTED),
            );
            let target_is_unchanged = state.compositions.iter().any(|composition| {
                composition.composition_id == receipt.composition_id
                    && composition.revision == receipt.composition_revision_after
            });
            if reconciliation.exact
                && target_is_unchanged
                && state
                    .immediate_undo_available
                    .contains(&receipt.operation_id)
                && ui.button("Annuler ce transfert immédiatement").clicked()
            {
                start_transfer_action(
                    receipt.project_id.clone(),
                    receipt.document_id.clone(),
                    receipt.placement_id.clone(),
                    true,
                    state,
                    ctx,
                );
            }
        });
        if reconciliation.label == "Transféré puis retiré du montage"
            && ui.button("Préparer une nouvelle copie…").clicked()
        {
            let mut replacement = placement.clone();
            replacement.placement_id = uuid::Uuid::new_v4().to_string();
            document.placements.push(replacement.clone());
            state.selected_placement_id = Some(replacement.placement_id);
            mark_dirty(state);
            state.notice = Some(
                "Nouveau placement créé. Le reçu antérieur reste terminal; le prochain envoi aura son propre identifiant.".into(),
            );
        }
        return;
    }

    let Some(candidate) = candidate else {
        ui.label(
            egui::RichText::new(
                "Choisis un candidat transférable avant de sélectionner une composition cible.",
            )
            .small()
            .color(TEXT_MUTED),
        );
        return;
    };
    if !candidate.kind.can_transfer() {
        ui.label(egui::RichText::new("Les idées, liens et SVG restent ici comme références; aucun transfert de fichier n’est disponible pour ce type.").small().color(TEXT_MUTED));
        return;
    }
    render_destination_selector(ui, state);
    if !candidate.rights_declared() {
        ui.colored_label(ERROR, "Déclare des droits ou une autorisation vérifiée avant le transfert. « À vérifier » bloque cette action.");
    }
    let candidate_preview_key = ScriptVisualPreviewKey {
        candidate_id: candidate.candidate_id.clone(),
        media_path: candidate.media_path.clone(),
        media_sha256: candidate.media_sha256.clone(),
    };
    let candidate_file_status = state
        .file_status
        .as_ref()
        .filter(|(key, _)| key == &candidate_preview_key);
    let preview_file_unavailable = state.preview_error.as_ref().is_some_and(|(key, error)| {
        key == &candidate_preview_key
            && (error.contains("n’est plus accessible")
                || error.contains("ne désigne pas un fichier"))
    });
    let candidate_file_available =
        matches!(candidate_file_status, Some((_, Ok(())))) && !preview_file_unavailable;
    if !candidate_file_available {
        match candidate_file_status {
            Some((_, Err(error))) => {
                ui.colored_label(ERROR, format!("Fichier local indisponible : {error}"));
            }
            Some((_, Ok(()))) if preview_file_unavailable => {
                ui.colored_label(
                    ERROR,
                    "Le fichier local n’est plus accessible. Retrouve-le avant transfert.",
                );
            }
            _ if candidate.media_path.trim().is_empty() => {
                ui.colored_label(ERROR, "Aucun fichier local n’est associé à ce candidat.");
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Vérification du fichier local et de son empreinte…");
                });
            }
        }
    }
    let candidate_fingerprint_mismatch =
        state.preview_error.as_ref().is_some_and(|(key, error)| {
            key == &candidate_preview_key
                && (error.contains("empreinte ne correspond plus")
                    || error.contains("changé pendant la préparation"))
        });
    if candidate_fingerprint_mismatch {
        ui.colored_label(ERROR, "L’empreinte du fichier diffère de celle du candidat. Remplace ou réimporte le média avant transfert.");
    }
    let target = state
        .compositions
        .iter()
        .find(|composition| composition.composition_id == state.destination_composition_id);
    let target_fps = target
        .map(|composition| {
            crate::editing_studio::composition_frame_rate(composition.fps_num, composition.fps_den)
        })
        .unwrap_or((30, 1));
    let source_fps = crate::editing_studio::composition_frame_rate(
        candidate.media_fps_num,
        candidate.media_fps_den,
    );
    if let Some(target) = target {
        let target_key = ScriptVisualTransferTargetKey {
            placement_id: placement.placement_id.clone(),
            composition_id: target.composition_id.clone(),
            placement_start_us: placement.start_us,
            placement_end_us: placement.end_us,
            source_in_us: placement.source_in_us,
            candidate_id: candidate.candidate_id.clone(),
            candidate_kind: candidate.kind,
            candidate_sha256: candidate.media_sha256.clone(),
            candidate_fps_num: candidate.media_fps_num,
            candidate_fps_den: candidate.media_fps_den,
            candidate_duration_us: candidate.media_duration_us,
            composition_fps_num: target_fps.0,
            composition_fps_den: target_fps.1,
        };
        if state.transfer_target_key.as_ref() != Some(&target_key) {
            state.transfer_target_key = Some(target_key);
            state.transfer_target_start_seconds = placement.start_us as f64 / 1_000_000.0;
            state.transfer_target_end_seconds = placement.end_us as f64 / 1_000_000.0;
            state.transfer_target_source_in_seconds = placement.source_in_us as f64 / 1_000_000.0;
            state.transfer_target_mapping_confirmed = false;
        }
    } else {
        state.transfer_target_key = None;
        state.transfer_target_mapping_confirmed = false;
    }
    let target_inputs_valid = state.transfer_target_start_seconds.is_finite()
        && state.transfer_target_end_seconds.is_finite()
        && state.transfer_target_source_in_seconds.is_finite()
        && (0.0..=21_600.0).contains(&state.transfer_target_start_seconds)
        && (0.0..=21_600.0).contains(&state.transfer_target_end_seconds)
        && (0.0..=21_600.0).contains(&state.transfer_target_source_in_seconds);
    let target_input_start_us =
        (state.transfer_target_start_seconds.clamp(0.0, 21_600.0) * 1_000_000.0).round() as i64;
    let target_input_end_us =
        (state.transfer_target_end_seconds.clamp(0.0, 21_600.0) * 1_000_000.0).round() as i64;
    let target_input_source_in_us =
        (state.transfer_target_source_in_seconds.clamp(0.0, 21_600.0) * 1_000_000.0).round() as i64;
    let (target_start_us, target_end_us, target_source_in_us) = target
        .map(|_| {
            (
                snap_script_visual_time_to_frame(target_input_start_us, target_fps.0, target_fps.1),
                snap_script_visual_time_to_frame(target_input_end_us, target_fps.0, target_fps.1),
                if candidate.kind == VisualCandidateKind::Video {
                    snap_script_visual_time_to_frame(
                        target_input_source_in_us,
                        source_fps.0,
                        source_fps.1,
                    )
                } else {
                    0
                },
            )
        })
        .unwrap_or((placement.start_us, placement.end_us, placement.source_in_us));
    if target.is_some() {
        let mut target_timing_changed = false;
        ui.group(|ui| {
            ui.label(egui::RichText::new("Correspondance des temps").strong());
            ui.label(
                egui::RichText::new(format!(
                    "Timeline Visuels du script : {:.2}–{:.2} s. Le temps du montage cible reste indépendant.",
                    placement.start_us as f64 / 1_000_000.0,
                    placement.end_us as f64 / 1_000_000.0
                ))
                .small()
                .color(TEXT_MUTED),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label("Montage · début");
                target_timing_changed |= ui.add(
                    egui::DragValue::new(&mut state.transfer_target_start_seconds)
                        .speed(0.05)
                        .range(0.0..=21_600.0),
                ).changed();
                ui.label("fin");
                target_timing_changed |= ui.add(
                    egui::DragValue::new(&mut state.transfer_target_end_seconds)
                        .speed(0.05)
                        .range(0.01..=21_600.0),
                ).changed();
                if candidate.kind == VisualCandidateKind::Video {
                    ui.label("entrée vidéo");
                    target_timing_changed |= ui.add(
                        egui::DragValue::new(&mut state.transfer_target_source_in_seconds)
                            .speed(0.05)
                            .range(0.0..=21_600.0),
                    ).changed();
                }
            });
            ui.checkbox(
                &mut state.transfer_target_mapping_confirmed,
                "Confirmer cette correspondance dans le montage choisi",
            );
        });
        if target_timing_changed {
            state.transfer_target_mapping_confirmed = false;
        }
        ui.label(
            egui::RichText::new(format!(
                "Insertion prévue : {} fps · {:.3}–{:.3} s{}",
                target_fps.0 as f64 / target_fps.1 as f64,
                target_start_us as f64 / 1_000_000.0,
                target_end_us as f64 / 1_000_000.0,
                if candidate.kind == VisualCandidateKind::Video {
                    format!(
                        " · entrée source {} s",
                        target_source_in_us as f64 / 1_000_000.0
                    )
                } else {
                    String::new()
                }
            ))
            .small()
            .color(TEXT_MUTED),
        );
        if candidate.kind == VisualCandidateKind::Video {
            ui.label(
                egui::RichText::new(
                    "Le son incorporé à cette vidéo sera coupé dans le montage; la voix garde sa piste dédiée.",
                )
                .small()
                .color(TEXT_MUTED),
            );
        }
    }
    if !target_inputs_valid {
        ui.colored_label(
            ERROR,
            "Les temps cibles doivent être finis et rester entre 0 et 6 heures.",
        );
    }
    if target.is_some() && !state.transfer_target_mapping_confirmed {
        ui.colored_label(
            WARNING,
            "Confirme explicitement les temps proposés avant d’insérer dans la timeline du montage.",
        );
    }
    let snapped_interval_valid = target_inputs_valid && target_end_us > target_start_us;
    if !snapped_interval_valid {
        ui.colored_label(
            ERROR,
            "La plage cible est invalide ou devient nulle après calage sur la grille du montage. Ajuste ses bornes.",
        );
    }
    let target_source_range_valid = candidate.kind != VisualCandidateKind::Video
        || target.is_some_and(|_| {
            candidate.media_duration_us > 0
                && target_source_in_us >= 0
                && target_source_in_us
                    .checked_add(target_end_us.saturating_sub(target_start_us))
                    .is_some_and(|end| end <= candidate.media_duration_us)
        });
    if !target_source_range_valid {
        ui.colored_label(
            ERROR,
            "L’entrée et la durée prévues dépassent la durée du fichier vidéo.",
        );
    }
    let conflicting_video_clip = (candidate.kind == VisualCandidateKind::Video)
        .then(|| {
            target.and_then(|composition| {
                composition.video_clips.iter().find(|clip| {
                    clip.track_id == state.destination_track_id
                        && target_start_us < clip.start_us.saturating_add(clip.duration_us)
                        && clip.start_us < target_end_us
                })
            })
        })
        .flatten();
    let video_track_overlap = conflicting_video_clip.is_some();
    if let Some(clip) = conflicting_video_clip {
        ui.group(|ui| {
            ui.colored_label(ERROR, "Collision sur la piste vidéo choisie");
            ui.label(format!(
                "Clip existant {} · {:.3}–{:.3} s sur la cible",
                &clip.clip_id[..8.min(clip.clip_id.len())],
                clip.start_us as f64 / 1_000_000.0,
                clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0,
            ));
            ui.label(format!(
                "Nouveau visuel · cible {:.3}–{:.3} s · source {:.3} s · ajuste la plage ou choisis une autre piste.",
                target_start_us as f64 / 1_000_000.0,
                target_end_us as f64 / 1_000_000.0,
                target_source_in_us as f64 / 1_000_000.0,
            ));
        });
    }
    let track_valid = target.is_some_and(|composition| {
        composition.tracks.iter().any(|track| {
            track.track_id == state.destination_track_id && !track.locked && track.visible
        })
    });
    if !video_track_overlap && target.is_some() && track_valid {
        ui.label(
            egui::RichText::new(format!(
                "✓ Aucun chevauchement vidéo sur la piste {}",
                state.destination_track_id
            ))
            .small()
            .color(egui::Color32::from_rgb(52, 211, 153)),
        );
    }
    let can_transfer = !state.dirty
        && !busy_state(state)
        && !state.transfer_journal_refresh_required
        && !has_prepared_transfer_operation(state)
        && !has_reconcile_transfer_operation(state)
        && receipt.is_none()
        && operation.is_none()
        && placement_receipts.len() <= 1
        && candidate.rights_declared()
        && placement.review_state == ScriptVisualPlacementReviewState::Approved
        && state.transfer_target_mapping_confirmed
        && target.is_some()
        && track_valid
        && snapped_interval_valid
        && target_source_range_valid
        && !video_track_overlap
        && !placement.timing_needs_review
        && !stale_voice_timing
        && !linked_passage_needs_review
        && candidate_file_available
        && !candidate_fingerprint_mismatch
        && candidate.media_is_fingerprintable();
    if target.is_none() {
        ui.label(
            "Aucun montage de destination. Crée d’abord un montage dans l’onglet Montage vidéo.",
        );
    }
    if state.dirty {
        ui.label(
            egui::RichText::new(
                "Enregistre les changements de Visuels du script avant le transfert.",
            )
            .small()
            .color(TEXT_MUTED),
        );
    }
    if ui
        .add_enabled(
            can_transfer,
            egui::Button::new(
                egui::RichText::new("✓ Transférer ce visuel dans le montage").strong(),
            ),
        )
        .clicked()
    {
        if let Some(composition) = state
            .compositions
            .iter()
            .find(|composition| composition.composition_id == state.destination_composition_id)
        {
            let request = ScriptVisualTransferRequest {
                project_id: document.project_id.clone(),
                document_id: document.document_id.clone(),
                document_revision: document.revision,
                placement_id: placement.placement_id.clone(),
                candidate_id: candidate.candidate_id.clone(),
                source_sha256: candidate.media_sha256.clone(),
                placement_start_us: placement.start_us,
                placement_end_us: placement.end_us,
                source_in_us: placement.source_in_us,
                target_start_us,
                target_end_us,
                target_source_in_us,
                timing_basis: placement.timing_basis,
                composition_id: composition.composition_id.clone(),
                composition_revision: composition.revision,
                track_id: state.destination_track_id.clone(),
            };
            start_transfer(request, state, ctx);
        }
    }
}

fn destination_composition_label(composition: &crate::editing_studio::Composition) -> String {
    let short_id = composition
        .composition_id
        .chars()
        .take(8)
        .collect::<String>();
    format!(
        "{} · rév. {} · {}",
        composition.name, composition.revision, short_id
    )
}

fn render_destination_selector(ui: &mut egui::Ui, state: &mut ScriptVisualsUiState) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Montage cible");
        if state.compositions.is_empty() {
            ui.label("Aucun montage");
            return;
        }
        if !state
            .compositions
            .iter()
            .any(|composition| composition.composition_id == state.destination_composition_id)
        {
            state.destination_composition_id.clear();
            state.destination_track_id.clear();
        }
        let selected = state
            .compositions
            .iter()
            .find(|composition| composition.composition_id == state.destination_composition_id);
        egui::ComboBox::from_id_salt("script-visuals-transfer-composition")
            .selected_text(
                selected
                    .map(destination_composition_label)
                    .unwrap_or_else(|| "Choisir un montage".to_owned()),
            )
            .show_ui(ui, |ui| {
                for composition in &state.compositions {
                    if ui
                        .selectable_label(
                            state.destination_composition_id == composition.composition_id,
                            destination_composition_label(composition),
                        )
                        .clicked()
                    {
                        state.destination_composition_id = composition.composition_id.clone();
                        state.destination_track_id.clear();
                    }
                }
            });
        if let Some(composition) = state
            .compositions
            .iter()
            .find(|composition| composition.composition_id == state.destination_composition_id)
        {
            let eligible_tracks = composition
                .tracks
                .iter()
                .filter(|track| track.visible && !track.locked)
                .collect::<Vec<_>>();
            if !eligible_tracks
                .iter()
                .any(|track| track.track_id == state.destination_track_id)
            {
                state.destination_track_id.clear();
            }
            if eligible_tracks.is_empty() {
                ui.colored_label(
                    WARNING,
                    "Aucune piste visible et déverrouillée dans ce montage. Rends une piste disponible dans Montage vidéo, puis recharge Visuels du script.",
                );
            } else {
                egui::ComboBox::from_id_salt("script-visuals-transfer-track")
                    .selected_text(
                        eligible_tracks
                            .iter()
                            .find(|track| track.track_id == state.destination_track_id)
                            .map(|track| track.name.as_str())
                            .unwrap_or("Choisir une piste"),
                    )
                    .show_ui(ui, |ui| {
                        for track in eligible_tracks {
                            ui.selectable_value(
                                &mut state.destination_track_id,
                                track.track_id.clone(),
                                &track.name,
                            );
                        }
                    });
            }
        }
    });
}

fn draw_independent_timeline(
    ui: &mut egui::Ui,
    document: &ScriptVisualDocument,
    state: &mut ScriptVisualsUiState,
) {
    let voice_reference_stale = document
        .voice_reference
        .as_ref()
        .is_some_and(|voice| !voice_reference_is_current(voice, &state.compositions));
    let placed_candidates = document
        .placements
        .iter()
        .map(|placement| placement.candidate_id.as_str())
        .collect::<std::collections::HashSet<_>>();
    let untimed_candidates = document
        .candidates
        .iter()
        .filter(|candidate| !placed_candidates.contains(candidate.candidate_id.as_str()))
        .filter(|candidate| {
            !candidate.passage_ids.iter().any(|id| {
                document
                    .passage(id)
                    .is_some_and(|passage| passage.start_us.is_some() && passage.end_us.is_some())
            })
        })
        .collect::<Vec<_>>();
    let end_seconds = independent_timeline_end_seconds(document, &state.compositions);
    let row_height = 42.0;
    let label_width = 122.0;
    let visible_plot_width = (ui.available_width() - label_width - 28.0).max(0.0);
    let minimum_scale = independent_timeline_min_scale(end_seconds, visible_plot_width);
    let scale = state
        .timeline_pixels_per_second
        .clamp(minimum_scale, MAX_SCRIPT_VISUALS_TIMELINE_PIXELS_PER_SECOND);
    let needs_horizontal_scroll =
        independent_timeline_needs_horizontal_scroll(end_seconds, scale, visible_plot_width);
    let ruler_end_seconds =
        independent_timeline_ruler_end_seconds(end_seconds, scale, visible_plot_width);
    let time_width = (ruler_end_seconds * scale)
        .max(ui.available_width() - label_width)
        .max(380.0);
    let content_width = label_width + time_width + 8.0;
    if needs_horizontal_scroll {
        ui.label(
            egui::RichText::new("Fais défiler horizontalement pour voir toute la plage.")
                .small()
                .color(TEXT_MUTED),
        );
    }
    egui::Frame::group(ui.style())
        .fill(egui::Color32::from_rgb(22, 27, 36))
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .show(ui, |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("script-visuals-independent-timeline-scroll")
                .scroll_bar_visibility(if needs_horizontal_scroll {
                    egui::containers::scroll_area::ScrollBarVisibility::AlwaysVisible
                } else {
                    egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded
                })
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.set_min_width(content_width);
                    let height = 28.0 + row_height * 4.0 + 8.0;
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(content_width, height),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter_at(rect);
                    let plot_left = rect.left() + label_width;
                    let plot_right = rect.right() - 8.0;
                    let plot_width = plot_right - plot_left;
                    let tick_step = independent_timeline_tick_step(scale);
                    let mut tick = 0_i64;
                    while (tick as f32) < ruler_end_seconds + 0.5 {
                        let x = plot_left + tick as f32 * scale;
                        painter.line_segment(
                            [
                                egui::pos2(x, rect.top() + 22.0),
                                egui::pos2(x, rect.bottom() - 4.0),
                            ],
                            egui::Stroke::new(1.0, egui::Color32::from_rgb(47, 56, 70)),
                        );
                        painter.text(
                            egui::pos2(x + 3.0, rect.top() + 7.0),
                            egui::Align2::LEFT_CENTER,
                            format_time(tick),
                            egui::FontId::proportional(11.0),
                            TEXT_MUTED,
                        );
                        tick += tick_step;
                    }
                    let voice_label = if voice_reference_stale {
                        "Voix repère · à actualiser"
                    } else {
                        "Voix repère"
                    };
                    let row_names = ["Passages", voice_label, "Visuels", "À explorer"];
                    for (index, label) in row_names.iter().enumerate() {
                        let top = rect.top() + 26.0 + row_height * index as f32;
                        let row_rect = egui::Rect::from_min_size(
                            egui::pos2(rect.left() + 4.0, top),
                            egui::vec2(content_width - 12.0, row_height - 2.0),
                        );
                        painter.rect_filled(
                            row_rect,
                            4.0,
                            if index % 2 == 0 {
                                egui::Color32::from_rgb(28, 34, 44)
                            } else {
                                egui::Color32::from_rgb(24, 30, 39)
                            },
                        );
                        painter.text(
                            egui::pos2(rect.left() + 12.0, top + 18.0),
                            egui::Align2::LEFT_CENTER,
                            *label,
                            egui::FontId::proportional(12.0),
                            if index == 1 && voice_reference_stale {
                                WARNING
                            } else {
                                TEXT_MUTED
                            },
                        );
                    }
                    for passage in &document.passages {
                        let (Some(start), Some(end)) = (passage.start_us, passage.end_us) else {
                            continue;
                        };
                        let row_top = rect.top() + 26.0;
                        let segment = segment_rect(
                            plot_left, row_top, plot_width, scale, start, end, row_height,
                        );
                        let selected = state.selected_passage_id.as_deref()
                            == Some(passage.passage_id.as_str());
                        painter.rect_filled(
                            segment,
                            4.0,
                            if selected {
                                ACCENT
                            } else {
                                egui::Color32::from_rgb(74, 105, 156)
                            },
                        );
                        let font_id = egui::FontId::proportional(11.0);
                        let label = fit_timeline_label(
                            &painter,
                            &passage.text,
                            segment.width() - 12.0,
                            font_id.clone(),
                            egui::Color32::WHITE,
                        );
                        painter.text(
                            segment.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            font_id,
                            egui::Color32::WHITE,
                        );
                        let response = ui
                            .interact(
                                segment,
                                egui::Id::new(("script-visual-passage", &passage.passage_id)),
                                egui::Sense::click(),
                            )
                            .on_hover_text(format!(
                                "{} · {:.3}–{:.3} s",
                                passage.text,
                                start as f64 / 1_000_000.0,
                                end as f64 / 1_000_000.0,
                            ));
                        if response.clicked() {
                            state.selected_passage_id = Some(passage.passage_id.clone());
                        }
                    }
                    if let Some(voice) = &document.voice_reference {
                        let top = rect.top() + 26.0 + row_height;
                        let segment = segment_rect(
                            plot_left,
                            top,
                            plot_width,
                            scale,
                            voice.start_us,
                            voice.end_us,
                            row_height,
                        );
                        painter.rect_filled(segment, 4.0, egui::Color32::from_rgb(65, 126, 112));
                        let font_id = egui::FontId::proportional(11.0);
                        let label = fit_timeline_label(
                            &painter,
                            &voice.label,
                            segment.width() - 12.0,
                            font_id.clone(),
                            egui::Color32::WHITE,
                        );
                        painter.text(
                            segment.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            font_id,
                            egui::Color32::WHITE,
                        );
                        let _ = ui
                            .interact(
                                segment,
                                egui::Id::new("script-visual-voice-reference"),
                                egui::Sense::hover(),
                            )
                            .on_hover_text(format!(
                                "{} · {:.3}–{:.3} s",
                                voice.label,
                                voice.start_us as f64 / 1_000_000.0,
                                voice.end_us as f64 / 1_000_000.0,
                            ));
                    }
                    for placement in &document.placements {
                        let top = rect.top() + 26.0 + row_height * 2.0;
                        let segment = segment_rect(
                            plot_left,
                            top,
                            plot_width,
                            scale,
                            placement.start_us,
                            placement.end_us,
                            row_height,
                        );
                        let selected = state.selected_placement_id.as_deref()
                            == Some(placement.placement_id.as_str());
                        painter.rect_filled(
                            segment,
                            4.0,
                            if selected {
                                ACCENT
                            } else {
                                egui::Color32::from_rgb(128, 86, 153)
                            },
                        );
                        let label = document
                            .candidate(&placement.candidate_id)
                            .map(|candidate| candidate.title.as_str())
                            .unwrap_or("Candidat absent");
                        let font_id = egui::FontId::proportional(11.0);
                        let fitted_label = fit_timeline_label(
                            &painter,
                            label,
                            segment.width() - 12.0,
                            font_id.clone(),
                            egui::Color32::WHITE,
                        );
                        painter.text(
                            segment.center(),
                            egui::Align2::CENTER_CENTER,
                            fitted_label,
                            font_id,
                            egui::Color32::WHITE,
                        );
                        let response = ui
                            .interact(
                                segment,
                                egui::Id::new(("script-visual-placement", &placement.placement_id)),
                                egui::Sense::click(),
                            )
                            .on_hover_text(format!(
                                "{} · {:.3}–{:.3} s",
                                label,
                                placement.start_us as f64 / 1_000_000.0,
                                placement.end_us as f64 / 1_000_000.0,
                            ));
                        if response.clicked() {
                            state.selected_placement_id = Some(placement.placement_id.clone());
                            state.selected_candidate_id = Some(placement.candidate_id.clone());
                        }
                    }
                    let top = rect.top() + 26.0 + row_height * 3.0;
                    for candidate in document.candidates.iter().filter(|candidate| {
                        !placed_candidates.contains(candidate.candidate_id.as_str())
                    }) {
                        let Some((start_us, end_us)) = candidate
                            .passage_ids
                            .iter()
                            .filter_map(|id| document.passage(id))
                            .find_map(|passage| Some((passage.start_us?, passage.end_us?)))
                        else {
                            continue;
                        };
                        let segment = segment_rect(
                            plot_left, top, plot_width, scale, start_us, end_us, row_height,
                        );
                        let segment = if segment.width() < 52.0 {
                            egui::Rect::from_min_max(
                                segment.min,
                                egui::pos2(segment.left() + 52.0, segment.bottom()),
                            )
                        } else {
                            segment
                        };
                        let selected = state.selected_candidate_id.as_deref()
                            == Some(candidate.candidate_id.as_str());
                        painter.rect_filled(
                            segment,
                            4.0,
                            if selected {
                                ACCENT
                            } else {
                                egui::Color32::from_rgb(77, 83, 94)
                            },
                        );
                        let font_id = egui::FontId::proportional(11.0);
                        let label = fit_timeline_label(
                            &painter,
                            &candidate.title,
                            segment.width() - 12.0,
                            font_id.clone(),
                            egui::Color32::WHITE,
                        );
                        painter.text(
                            segment.center(),
                            egui::Align2::CENTER_CENTER,
                            label,
                            font_id,
                            egui::Color32::WHITE,
                        );
                        let response = ui
                            .interact(
                                segment,
                                egui::Id::new(("script-visual-candidate", &candidate.candidate_id)),
                                egui::Sense::click(),
                            )
                            .on_hover_text(format!(
                                "{} · {:.3}–{:.3} s",
                                candidate.title,
                                start_us as f64 / 1_000_000.0,
                                end_us as f64 / 1_000_000.0,
                            ));
                        if response.clicked() {
                            state.selected_candidate_id = Some(candidate.candidate_id.clone());
                        }
                    }
                });
        });
    if !untimed_candidates.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                egui::RichText::new("À explorer sans repère temporel")
                    .small()
                    .color(TEXT_MUTED),
            );
            for candidate in untimed_candidates {
                if ui
                    .selectable_label(
                        state.selected_candidate_id.as_deref()
                            == Some(candidate.candidate_id.as_str()),
                        &candidate.title,
                    )
                    .clicked()
                {
                    state.selected_candidate_id = Some(candidate.candidate_id.clone());
                }
            }
        });
    }
}

fn fit_timeline_label(
    painter: &egui::Painter,
    text: &str,
    max_width: f32,
    font_id: egui::FontId,
    color: egui::Color32,
) -> String {
    let normalized = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() || max_width <= 0.0 {
        return String::new();
    }

    let width = |value: String| {
        painter
            .layout_no_wrap(value, font_id.clone(), color)
            .size()
            .x
    };
    if width(normalized.clone()) <= max_width {
        return normalized;
    }
    if width("…".to_owned()) > max_width {
        return String::new();
    }

    let characters = normalized.chars().collect::<Vec<_>>();
    let (mut low, mut high) = (0, characters.len());
    while low < high {
        let middle = (low + high + 1) / 2;
        let prefix = characters[..middle].iter().collect::<String>();
        if width(format!("{prefix}…")) <= max_width {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    let prefix = characters[..low].iter().collect::<String>();
    format!("{prefix}…")
}

fn segment_rect(
    plot_left: f32,
    row_top: f32,
    plot_width: f32,
    scale: f32,
    start_us: i64,
    end_us: i64,
    row_height: f32,
) -> egui::Rect {
    let start = (start_us.max(0) as f32 / 1_000_000.0 * scale).clamp(0.0, plot_width);
    let end = (end_us.max(start_us + 1) as f32 / 1_000_000.0 * scale)
        .clamp(start + 24.0, plot_width.max(start + 24.0));
    egui::Rect::from_min_max(
        egui::pos2(plot_left + start, row_top + 5.0),
        egui::pos2(plot_left + end, row_top + row_height - 7.0),
    )
}

fn format_time(seconds: i64) -> String {
    let seconds = seconds.max(0);
    if seconds >= 3600 {
        format!(
            "{:02}:{:02}:{:02}",
            seconds / 3600,
            (seconds / 60) % 60,
            seconds % 60
        )
    } else {
        format!("{:02}:{:02}", seconds / 60, seconds % 60)
    }
}

fn busy_state(state: &ScriptVisualsUiState) -> bool {
    state.save_rx.is_some()
        || state.candidate_import_rx.is_some()
        || state.transfer_rx.is_some()
        || state.transfer_action_rx.is_some()
        || state.file_picker_rx.is_some()
        || state.batch_transfer_running
}

fn refresh_word_cache(state: &mut ScriptVisualsUiState, script: &str) {
    let next_hash = script_sha256(script);
    if state.cached_script_sha256 != next_hash {
        refresh_word_cache_fields(
            &mut state.cached_script_sha256,
            &mut state.script_tokens,
            script,
            &mut state.word_range_start,
            &mut state.word_range_end,
        );
    }
}

fn refresh_word_cache_fields(
    cached_hash: &mut String,
    cached_tokens: &mut Vec<ScriptVisualToken>,
    script: &str,
    word_range_start: &mut u32,
    word_range_end: &mut u32,
) {
    *cached_tokens = tokenize_script(script);
    *cached_hash = script_sha256(script);
    let max = cached_tokens.len().max(1) as u32;
    *word_range_start = (*word_range_start).clamp(1, max);
    *word_range_end = (*word_range_end).clamp(*word_range_start, max);
}

fn start_load(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    let project_id = project_id.to_owned();
    let (tx, rx) = mpsc::channel();
    state.loading = true;
    state.load_rx = Some(rx);
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-load".into())
        .spawn(move || {
            let result = (|| {
                let store = StudioStore::open()?;
                let document = store.load_script_visual_document(&project_id)?;
                let compositions = store.list_compositions(&project_id)?;
                let receipts = if let Some(document) = &document {
                    store
                        .list_script_visual_transfer_receipts(&project_id, &document.document_id)?
                } else {
                    Vec::new()
                };
                let operations = if let Some(document) = &document {
                    store.list_script_visual_transfer_operations(
                        &project_id,
                        &document.document_id,
                    )?
                } else {
                    Vec::new()
                };
                Ok((document, compositions, receipts, operations))
            })();
            let _ = tx.send(ScriptVisualsLoadMessage { project_id, result });
        });
    if let Err(error) = spawn {
        state.loading = false;
        state.load_rx = None;
        state.error = Some(format!(
            "Impossible de lancer le chargement de Visuels du script : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_save(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    let Some(document) = state.document.clone() else {
        return;
    };
    let (tx, rx) = mpsc::channel();
    state.save_rx = Some(rx);
    state.save_due = None;
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-save".into())
        .spawn(move || {
            let result = StudioStore::open()
                .and_then(|mut store| store.save_script_visual_document(&document));
            let _ = tx.send(result);
        });
    if let Err(error) = spawn {
        state.save_rx = None;
        state.error = Some(format!("Impossible de lancer la sauvegarde : {error}"));
    }
    let _ = project_id;
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn mark_dirty(state: &mut ScriptVisualsUiState) {
    state.dirty = true;
    state.error = None;
    state.save_due = Some(Instant::now() + Duration::from_millis(900));
}

fn poll_external_document_identity(
    project_id: &str,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if let Some(result) = poll_receiver(&state.external_revision_rx) {
        state.external_revision_rx = None;
        match result {
            Ok(message)
                if message.project_id == project_id
                    && message.generation == state.external_revision_generation
                    && state.loaded =>
            {
                match message.identity {
                    Ok(identity) if identity != state.observed_document_identity => {
                        state.observed_document_identity = identity;
                        if state.dirty
                            || busy_state(state)
                            || state.loading
                            || state.timeline_drag.is_some()
                            || state.dragging_candidate_id.is_some()
                            || state.candidate_video_preview.is_active()
                            || ctx.wants_keyboard_input()
                        {
                            state.external_revision_pending = true;
                        } else {
                            state.external_revision_pending = false;
                            state.external_revision_generation =
                                state.external_revision_generation.wrapping_add(1);
                            state.loaded = false;
                            state.notice = Some(
                                "Une nouvelle révision Visuels a été détectée; rechargement…"
                                    .into(),
                            );
                            start_load(project_id, state, ctx);
                        }
                    }
                    Ok(_) => {}
                    Err(error) => {
                        state.notice = Some(format!(
                            "Vérification de la révision externe indisponible : {error}"
                        ));
                    }
                }
            }
            Ok(_) => {}
            Err(error) => {
                state.notice = Some(format!("Le watcher de révision s’est arrêté : {error}"));
            }
        }
        ctx.request_repaint();
    }

    let due = state
        .external_revision_due
        .map_or(true, |due| due <= Instant::now());
    if state.loaded && state.external_revision_rx.is_none() && due {
        let (tx, rx) = mpsc::channel();
        let worker_project_id = project_id.to_owned();
        let generation = state.external_revision_generation;
        state.external_revision_rx = Some(rx);
        state.external_revision_due = Some(Instant::now() + Duration::from_secs(2));
        let repaint = ctx.clone();
        let spawn = thread::Builder::new()
            .name("studio-script-visuals-revision-watch".into())
            .spawn(move || {
                let identity = StudioStore::open()
                    .and_then(|store| store.script_visual_document_identity(&worker_project_id));
                let _ = tx.send(ScriptVisualExternalRevisionMessage {
                    project_id: worker_project_id,
                    generation,
                    identity,
                });
                repaint.request_repaint();
            });
        if let Err(error) = spawn {
            state.external_revision_rx = None;
            state.notice = Some(format!(
                "Impossible de lancer la vérification des révisions : {error}"
            ));
        }
    }
    if state.external_revision_rx.is_some() {
        ctx.request_repaint_after(Duration::from_millis(300));
    }
}

fn render_external_revision_conflict(
    ui: &mut egui::Ui,
    state: &mut ScriptVisualsUiState,
    project_id: &str,
    ctx: &egui::Context,
) {
    if !state.external_revision_pending {
        return;
    }
    egui::Frame::group(ui.style())
        .fill(egui::Color32::from_rgb(63, 49, 31))
        .stroke(egui::Stroke::new(1.0, WARNING))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("Une révision externe est disponible.").strong());
                if state.dirty {
                    ui.label("Le brouillon local est conservé.");
                    if ui.button("Copier le brouillon et recharger").clicked() {
                        if let Some(document) = &state.document
                            && let Ok(snapshot) = serde_json::to_string_pretty(document)
                        {
                            ctx.copy_text(snapshot);
                        }
                        state.dirty = false;
                        state.save_due = None;
                        state.external_revision_pending = false;
                        state.external_revision_generation =
                            state.external_revision_generation.wrapping_add(1);
                        state.loaded = false;
                        start_load(project_id, state, ctx);
                    }
                } else if ui.button("Recharger la nouvelle révision").clicked() {
                    state.external_revision_pending = false;
                    state.external_revision_generation =
                        state.external_revision_generation.wrapping_add(1);
                    state.loaded = false;
                    start_load(project_id, state, ctx);
                }
            });
        });
}

fn start_file_picker(state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    start_file_picker_for_candidate(String::new(), state, ctx);
}

fn start_file_picker_for_candidate(
    replace_candidate_id: String,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    if busy_state(state) {
        return;
    }
    let (tx, rx) = mpsc::channel();
    state.file_picker_rx = Some(rx);
    state.file_picker_relink_candidate_id =
        (!replace_candidate_id.is_empty()).then_some(replace_candidate_id);
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-file-picker".into())
        .spawn(move || {
            let path = rfd::FileDialog::new()
                .add_filter(
                    "Médias visuels",
                    &["mp4", "jpg", "jpeg", "png", "webp", "svg"],
                )
                .pick_file();
            let _ = tx.send(path);
        });
    if let Err(error) = spawn {
        state.file_picker_rx = None;
        state.file_picker_relink_candidate_id = None;
        state.error = Some(format!(
            "Impossible d’ouvrir le sélecteur de média : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_candidate_import(
    project_id: &str,
    path: PathBuf,
    passage_ids: Vec<String>,
    replace_candidate_id: Option<String>,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let Some(generation) = state.candidate_import_generation.checked_add(1) else {
        state.error = Some(
            "Le compteur de vérifications médias a atteint sa limite; redémarre l’application pour continuer."
                .to_owned(),
        );
        return;
    };
    state.candidate_import_generation = generation;
    let project_id = project_id.to_owned();
    let expected_kind = replace_candidate_id.as_deref().and_then(|candidate_id| {
        state
            .document
            .as_ref()
            .and_then(|document| document.candidate(candidate_id))
            .map(|candidate| candidate.kind)
    });
    let (tx, rx) = mpsc::channel();
    let cancelled = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker_cancelled = std::sync::Arc::clone(&cancelled);
    state.candidate_import_rx = Some(rx);
    state.candidate_import_cancel = Some(cancelled);
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-candidate".into())
        .spawn(move || {
            let result = build_local_candidate_cancellable(&path, passage_ids, &worker_cancelled)
                .and_then(|candidate| {
                    if expected_kind.is_some_and(|expected| expected != candidate.kind) {
                        return Err(
                            "Choisis un média du même type que le fichier à remplacer.".into()
                        );
                    }
                    Ok(candidate)
                });
            let _ = tx.send(ScriptVisualCandidateImportMessage {
                project_id,
                generation,
                replace_candidate_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.candidate_import_rx = None;
        state.candidate_import_cancel = None;
        state.error = Some(format!(
            "Impossible de vérifier le fichier candidat : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn build_local_candidate_cancellable(
    path: &Path,
    passage_ids: Vec<String>,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<ScriptVisualCandidate, String> {
    if cancelled.load(std::sync::atomic::Ordering::Acquire) {
        return Err("La vérification du média a été annulée.".to_owned());
    }
    let path = path
        .canonicalize()
        .map_err(|error| format!("Le fichier sélectionné est inaccessible : {error}"))?;
    if !path.is_file() {
        return Err("Le fichier sélectionné n’est pas un média local.".into());
    }
    let metadata = std::fs::metadata(&path)
        .map_err(|error| format!("Impossible de lire le média sélectionné : {error}"))?;
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let maximum_bytes = match extension.as_str() {
        "jpg" | "jpeg" | "png" | "webp" => MAX_LOCAL_IMAGE_BYTES,
        "mp4" => MAX_LOCAL_VIDEO_BYTES,
        "svg" => MAX_LOCAL_REFERENCE_BYTES,
        _ => {
            return Err(
                "Formats acceptés ici : MP4 H.264, JPG, PNG, WEBP et SVG de référence.".into(),
            );
        }
    };
    if metadata.len() == 0 || metadata.len() > maximum_bytes {
        return Err(format!(
            "Le média doit peser entre 1 octet et {} Mio.",
            maximum_bytes / (1024 * 1024)
        ));
    }
    let (media_sha256, image_width, image_height) = match extension.as_str() {
        "jpg" | "jpeg" | "png" | "webp" => inspect_local_image_cancellable(&path, cancelled)?,
        _ => (
            crate::editing_studio::hash_file_cancellable(&path, cancelled)?,
            0,
            0,
        ),
    };
    let (kind, duration_us, width, height, fps_num, fps_den, description) = match extension.as_str()
    {
        "jpg" | "jpeg" | "png" | "webp" => (
            VisualCandidateKind::Image,
            0,
            image_width,
            image_height,
            0,
            1,
            String::new(),
        ),
        "mp4" => {
            let (info, _) = crate::editing_studio::inspect_media_cancellable(&path, cancelled)?;
            (
                VisualCandidateKind::Video,
                (info.duration_seconds * 1_000_000.0)
                    .round()
                    .clamp(0.0, i64::MAX as f64) as i64,
                info.width,
                info.height,
                info.fps_num,
                info.fps_den,
                String::new(),
            )
        }
        "svg" => (
            VisualCandidateKind::Reference,
            0,
            0,
            0,
            0,
            1,
            "SVG conservé comme référence; transfert vers un clip désactivé dans cette version."
                .into(),
        ),
        _ => unreachable!("extension is restricted above"),
    };
    let title = path
        .file_stem()
        .and_then(|name| name.to_str())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("Média local")
        .to_owned();
    Ok(ScriptVisualCandidate {
        candidate_id: uuid::Uuid::new_v4().to_string(),
        kind,
        title,
        description,
        rationale: None,
        origin: ScriptVisualOrigin::UserSubmitted,
        recommendation_role: ScriptVisualRecommendationRole::default(),
        display_duration_us: None,
        query: String::new(),
        source_url: String::new(),
        provider: if extension == "svg" {
            "Fichier local · SVG"
        } else {
            "Fichier local"
        }
        .to_owned(),
        creator: String::new(),
        license: String::new(),
        credit: String::new(),
        declared_use: String::new(),
        media_path: path.to_string_lossy().into_owned(),
        media_sha256,
        media_duration_us: duration_us,
        media_width: width,
        media_height: height,
        media_fps_num: fps_num,
        media_fps_den: fps_den,
        passage_ids,
    })
}

fn inspect_local_image_cancellable(
    path: &Path,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<(String, u32, u32), String> {
    let mut file = std::fs::File::open(path)
        .map_err(|error| format!("Impossible d’ouvrir l’image sélectionnée : {error}"))?;
    let metadata = file
        .metadata()
        .map_err(|error| format!("Impossible de vérifier l’image sélectionnée : {error}"))?;
    if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_LOCAL_IMAGE_BYTES {
        return Err("L’image doit être un fichier régulier de 1 octet à 32 Mio.".into());
    }

    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        if cancelled.load(std::sync::atomic::Ordering::Acquire) {
            return Err("La vérification du média a été annulée.".into());
        }
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Impossible de lire l’image sélectionnée : {error}"))?;
        if count == 0 {
            break;
        }
        if bytes.len().saturating_add(count) as u64 > MAX_LOCAL_IMAGE_BYTES {
            return Err("L’image dépasse la limite de 32 Mio.".into());
        }
        bytes.extend_from_slice(&buffer[..count]);
    }
    if bytes.is_empty() {
        return Err("L’image sélectionnée est vide.".into());
    }

    let reader = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|error| format!("Le format de l’image est illisible : {error}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|error| format!("Les dimensions de l’image sont illisibles : {error}"))?;
    if width == 0
        || height == 0
        || u64::from(width).saturating_mul(u64::from(height)) > MAX_LOCAL_IMAGE_PIXELS
    {
        return Err("L’image dépasse la limite d’aperçu de 24 millions de pixels.".into());
    }
    if cancelled.load(std::sync::atomic::Ordering::Acquire) {
        return Err("La vérification du média a été annulée.".into());
    }
    let media_sha256 = format!("{:x}", Sha256::digest(&bytes));
    Ok((media_sha256, width, height))
}

fn candidate_import_result_is_current(
    active_project_id: &str,
    active_generation: u64,
    reply_project_id: &str,
    reply_generation: u64,
) -> bool {
    active_project_id == reply_project_id && active_generation == reply_generation
}

fn start_transfer(
    request: ScriptVisualTransferRequest,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let project_id = request.project_id.clone();
    state.transfer_rx = Some(rx);
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-transfer".into())
        .spawn(move || {
            let result = transfer_script_visual_placement(&request);
            let _ = tx.send(ScriptVisualTransferMessage { project_id, result });
        });
    if let Err(error) = spawn {
        state.transfer_rx = None;
        state.error = Some(format!("Impossible de lancer le transfert : {error}"));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_resume_transfer(
    operation_id: String,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let project_id = state.project_id.clone();
    let worker_project_id = project_id.clone();
    state.transfer_rx = Some(rx);
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-transfer-resume".into())
        .spawn(move || {
            let result = resume_script_visual_transfer_operation(&operation_id);
            let _ = tx.send(ScriptVisualTransferMessage {
                project_id: worker_project_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.transfer_rx = None;
        state.error = Some(format!("Impossible de reprendre l’envoi : {error}"));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_transfer_action(
    project_id: String,
    document_id: String,
    identifier: String,
    undo: bool,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let worker_project_id = project_id.clone();
    state.transfer_action_rx = Some(rx);
    state.error = None;
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-transfer-action".into())
        .spawn(move || {
            let result = if undo {
                undo_script_visual_transfer(&project_id, &document_id, &identifier)
            } else {
                cancel_script_visual_transfer_operation(&identifier)
                    .map(|_| "Envoi annulé sans insertion dans le montage.".to_owned())
            };
            let _ = tx.send(ScriptVisualTransferActionMessage {
                project_id: worker_project_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.transfer_action_rx = None;
        state.error = Some(format!(
            "Impossible de lancer l’action de transfert : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn start_transfer_reconciliation(
    operation_id: String,
    state: &mut ScriptVisualsUiState,
    ctx: &egui::Context,
) {
    let (tx, rx) = mpsc::channel();
    let project_id = state.project_id.clone();
    state.transfer_action_rx = Some(rx);
    state.error = None;
    let worker_project_id = project_id.clone();
    let spawn = thread::Builder::new()
        .name("studio-script-visuals-reconcile".into())
        .spawn(move || {
            let reconciliation: Result<ScriptVisualTransferReconciliation, String> =
                reconcile_script_visual_transfer_operation(&operation_id);
            let result = reconciliation.map(|result| {
                let mut notice = format!(
                    "Vérification terminée · {} · opération {}.",
                    result.operation.status.label(),
                    result.operation.operation_id
                );
                if let Some(message) = result.message {
                    notice.push(' ');
                    notice.push_str(&message);
                }
                notice
            });
            let _ = tx.send(ScriptVisualTransferActionMessage {
                project_id: worker_project_id,
                result,
            });
        });
    if let Err(error) = spawn {
        state.transfer_action_rx = None;
        state.error = Some(format!(
            "Impossible de lancer la vérification du transfert : {error}"
        ));
    }
    ctx.request_repaint_after(Duration::from_millis(100));
}

fn poll_io(project_id: &str, state: &mut ScriptVisualsUiState, ctx: &egui::Context) {
    if let Some(result) = poll_receiver(&state.load_rx) {
        state.load_rx = None;
        state.loading = false;
        match result {
            Ok(message) if message.project_id == project_id => match message.result {
                Ok((document, compositions, receipts, operations)) => {
                    state.document = document;
                    state.observed_document_identity = state
                        .document
                        .as_ref()
                        .map(|document| (document.document_id.clone(), document.revision));
                    state.external_revision_pending = false;
                    state.compositions = compositions;
                    state.transfer_receipts = receipts
                        .into_iter()
                        .map(|receipt| {
                            let key = if receipt.operation_id.is_empty() {
                                format!(
                                    "legacy:{}:{}",
                                    receipt.placement_id, receipt.committed_at_ms
                                )
                            } else {
                                receipt.operation_id.clone()
                            };
                            (key, receipt)
                        })
                        .collect();
                    state.transfer_operations = operations
                        .into_iter()
                        .map(|operation| (operation.operation_id.clone(), operation))
                        .collect();
                    if !state.compositions.iter().any(|composition| {
                        composition.composition_id == state.destination_composition_id
                    }) {
                        state.destination_composition_id.clear();
                        state.destination_track_id.clear();
                    }
                    if let Some(document) = &state.document {
                        if !state.selected_passage_id.as_ref().is_some_and(|selected| {
                            document
                                .passages
                                .iter()
                                .any(|passage| &passage.passage_id == selected)
                        }) {
                            state.selected_passage_id = document
                                .passages
                                .first()
                                .map(|passage| passage.passage_id.clone());
                        }
                        if !state
                            .selected_candidate_id
                            .as_ref()
                            .is_some_and(|selected| {
                                document
                                    .candidates
                                    .iter()
                                    .any(|candidate| &candidate.candidate_id == selected)
                            })
                        {
                            state.selected_candidate_id = document
                                .candidates
                                .first()
                                .map(|candidate| candidate.candidate_id.clone());
                        }
                        state.selected_placement_id = retained_placement_selection(
                            &document.placements,
                            state.selected_placement_id.as_deref(),
                        );
                        if let Some(source) = &document.source {
                            state.selected_source_composition_id = source.composition_id.clone();
                        }
                        if let Some(voice) = &document.voice_reference {
                            state.selected_voice_clip_id = voice.audio_clip_id.clone();
                        }
                    }
                    state.loaded = true;
                    state.transfer_journal_refresh_required = false;
                    state.error = None;
                }
                Err(error) => state.error = Some(error),
            },
            Ok(_) => {}
            Err(error) => {
                state.error = Some(format!(
                    "Le chargement de Visuels du script a échoué : {error}"
                ))
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.save_rx) {
        state.save_rx = None;
        match result {
            Ok(Ok(document)) => {
                state.observed_document_identity =
                    Some((document.document_id.clone(), document.revision));
                state.document = Some(document);
                state.dirty = false;
                state.save_due = None;
                state.error = None;
                state.notice = Some("Document Visuels du script enregistré.".into());
            }
            Ok(Err(error)) => {
                state.save_due = None;
                state.error = Some(error);
            }
            Err(error) => {
                state.save_due = None;
                state.error = Some(format!(
                    "La sauvegarde n’a pas renvoyé de résultat : {error}"
                ))
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.file_picker_rx) {
        state.file_picker_rx = None;
        let replace_candidate_id = state.file_picker_relink_candidate_id.take();
        match result {
            Ok(Some(path)) => {
                let passage_ids = state.selected_passage_id.iter().cloned().collect();
                start_candidate_import(
                    project_id,
                    path,
                    passage_ids,
                    replace_candidate_id,
                    state,
                    ctx,
                );
            }
            Ok(None) => {}
            Err(error) => state.error = Some(format!("Le sélecteur de fichier a échoué : {error}")),
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.candidate_import_rx) {
        state.candidate_import_rx = None;
        state.candidate_import_cancel = None;
        match result {
            Ok(message)
                if candidate_import_result_is_current(
                    &project_id,
                    state.candidate_import_generation,
                    &message.project_id,
                    message.generation,
                ) =>
            {
                match message.result {
                    Ok(mut candidate) => {
                        if let Some(document) = state.document.as_mut() {
                            if let Some(replace_candidate_id) = message.replace_candidate_id {
                                if let Some(index) =
                                    document.candidates.iter().position(|existing| {
                                        existing.candidate_id == replace_candidate_id
                                    })
                                {
                                    let previous = document.candidates[index].clone();
                                    let unchanged_content = previous
                                        .media_sha256
                                        .eq_ignore_ascii_case(&candidate.media_sha256);
                                    candidate.candidate_id = previous.candidate_id.clone();
                                    candidate.passage_ids = previous.passage_ids.clone();
                                    candidate.query = previous.query.clone();
                                    candidate.title = previous.title.clone();
                                    candidate.description = previous.description.clone();
                                    if unchanged_content {
                                        candidate.source_url = previous.source_url;
                                        candidate.provider = previous.provider;
                                        candidate.creator = previous.creator;
                                        candidate.license = previous.license;
                                        candidate.credit = previous.credit;
                                        candidate.declared_use = previous.declared_use;
                                    }
                                    document.candidates[index] = candidate.clone();
                                    state.notice = Some(if unchanged_content {
                                        "Le fichier a été retrouvé; son empreinte et son aperçu ont été revérifiés.".into()
                                    } else {
                                        "Le média a été remplacé. Le titre et les notes sont conservés; vérifie la correspondance et redéclare les droits avant transfert.".into()
                                    });
                                } else {
                                    state.error = Some(
                                        "Le candidat à remplacer n’existe plus dans ce document."
                                            .into(),
                                    );
                                    return;
                                }
                            } else {
                                document.candidates.push(candidate.clone());
                                state.notice = Some("Le média local a été fingerprinté. Complète sa licence et son usage avant le transfert.".into());
                            }
                            state.selected_candidate_id = Some(candidate.candidate_id.clone());
                            mark_dirty(state);
                            state.error = None;
                        }
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Ok(_) => {}
            Err(error) => {
                state.error = Some(format!(
                    "La vérification du média n’a pas renvoyé de résultat : {error}"
                ))
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.transfer_rx) {
        state.transfer_rx = None;
        match result {
            Ok(message) if message.project_id == project_id => match message.result {
                Ok(receipt) => {
                    state.batch_transfer_current = None;
                    state
                        .immediate_undo_available
                        .insert(receipt.operation_id.clone());
                    state
                        .transfer_receipts
                        .insert(receipt.operation_id.clone(), receipt.clone());
                    state.notice = Some(format!(
                        "Transfert reçu · le montage {} est passé à la révision {}.",
                        receipt.composition_id, receipt.composition_revision_after
                    ));
                    state.error = None;
                    state.transfer_journal_refresh_required = true;
                    start_load(project_id, state, ctx);
                }
                Err(error) => {
                    if let Some(placement_id) = state.batch_transfer_current.take() {
                        state
                            .batch_transfer_failures
                            .push((placement_id, error.clone()));
                    }
                    state.notice = Some(format!(
                        "Le transfert n’a pas abouti; son journal est rechargé pour déterminer s’il faut reprendre ou corriger la demande : {error}"
                    ));
                    state.transfer_journal_refresh_required = true;
                    start_load(project_id, state, ctx);
                }
            },
            Ok(_) => {}
            Err(error) => {
                if let Some(placement_id) = state.batch_transfer_current.take() {
                    state
                        .batch_transfer_failures
                        .push((placement_id, error.clone()));
                }
                state.notice = Some(format!(
                    "Le transfert n’a pas renvoyé de résultat; son journal est rechargé : {error}"
                ));
                state.transfer_journal_refresh_required = true;
                start_load(project_id, state, ctx);
            }
        }
        ctx.request_repaint();
    }
    if let Some(result) = poll_receiver(&state.transfer_action_rx) {
        state.transfer_action_rx = None;
        match result {
            Ok(message) if message.project_id == project_id => match message.result {
                Ok(notice) => {
                    state.notice = Some(notice);
                    state.error = None;
                    state.transfer_journal_refresh_required = true;
                    start_load(project_id, state, ctx);
                }
                Err(error) => {
                    state.notice = Some(format!(
                        "L’action n’a pas été confirmée; l’état du journal est rechargé : {error}"
                    ));
                    state.error = None;
                    state.transfer_journal_refresh_required = true;
                    start_load(project_id, state, ctx);
                }
            },
            Ok(_) => {}
            Err(error) => {
                state.notice = Some(format!(
                    "L’action de transfert n’a pas renvoyé de résultat; l’état du journal est rechargé : {error}"
                ));
                state.transfer_journal_refresh_required = true;
                start_load(project_id, state, ctx);
            }
        }
        ctx.request_repaint();
    }
}

fn poll_receiver<T>(receiver: &Option<Receiver<T>>) -> Option<Result<T, String>> {
    match receiver.as_ref()?.try_recv() {
        Ok(value) => Some(Ok(value)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("le worker est arrêté".into())),
    }
}
