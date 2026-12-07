use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use crate::editing_studio::{
    BrollPacingStrategy, BrollPlan, BrollPlanOptions, BrollSource, BrollUnderSupply,
    CompositionEditorState, PreparedBrollAssembly, VideoScalingMode, build_broll_plan,
    detect_voice_pause_ends, discover_broll_sources, prepare_broll_assembly,
};

use super::{editing_studio_theme as theme, egui};

pub(super) struct BrollAssemblyUiState {
    pub(super) active: bool,
    project_id: String,
    composition_id: String,
    edit_revision: u64,
    strategy: BrollPacingStrategy,
    pub(super) target_track_id: String,
    start_us: i64,
    duration_seconds: f64,
    cadence_seconds: f64,
    scaling_mode: VideoScalingMode,
    under_supply: BrollUnderSupply,
    sources: Vec<BrollSource>,
    selected_source_ids: BTreeSet<String>,
    source_selection_initialized: bool,
    extra_paths: Vec<PathBuf>,
    source_warnings: Vec<String>,
    source_error: Option<String>,
    source_loading: bool,
    #[allow(clippy::type_complexity)]
    source_receiver: Option<Receiver<Result<(Vec<BrollSource>, Vec<String>), String>>>,
    voice_pause_ends_us: Vec<i64>,
    voice_error: Option<String>,
    voice_analyzing: bool,
    voice_analysis_complete: bool,
    voice_analysis_revision: Option<u64>,
    voice_range: Option<(i64, i64)>,
    voice_receiver: Option<Receiver<Result<Vec<i64>, String>>>,
    file_dialog_pending: bool,
    file_dialog_receiver: Option<Receiver<Option<Vec<PathBuf>>>>,
    apply_receiver: Option<Receiver<Result<PreparedBrollAssembly, String>>>,
    error: Option<String>,
    notice: Option<String>,
    pub(super) preview_plan: Option<BrollPlan>,
    preview_error: Option<String>,
}

impl BrollAssemblyUiState {
    /// Feedback surfaced to `desktop status` without exposing the whole UI state.
    pub(super) fn agent_feedback(&self) -> (Option<&str>, Option<&str>) {
        (self.error.as_deref(), self.notice.as_deref())
    }
}

impl Default for BrollAssemblyUiState {
    fn default() -> Self {
        Self {
            active: false,
            project_id: String::new(),
            composition_id: String::new(),
            edit_revision: 0,
            strategy: BrollPacingStrategy::VoiceSync,
            target_track_id: String::new(),
            start_us: 0,
            duration_seconds: 30.0,
            cadence_seconds: 1.5,
            scaling_mode: VideoScalingMode::CenterCrop,
            under_supply: BrollUnderSupply::Partial,
            sources: Vec::new(),
            selected_source_ids: BTreeSet::new(),
            source_selection_initialized: false,
            extra_paths: Vec::new(),
            source_warnings: Vec::new(),
            source_error: None,
            source_loading: false,
            source_receiver: None,
            voice_pause_ends_us: Vec::new(),
            voice_error: None,
            voice_analyzing: false,
            voice_analysis_complete: false,
            voice_analysis_revision: None,
            voice_range: None,
            voice_receiver: None,
            file_dialog_pending: false,
            file_dialog_receiver: None,
            apply_receiver: None,
            error: None,
            notice: None,
            preview_plan: None,
            preview_error: None,
        }
    }
}

pub(super) fn begin_broll_assembly(
    state: &mut BrollAssemblyUiState,
    editor: &CompositionEditorState,
    ctx: &egui::Context,
) {
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    let context_changed = state.project_id != composition.project_id
        || state.composition_id != composition.composition_id;
    if state.active && !context_changed {
        state.reset();
        return;
    }
    state.reset();
    let (start_us, end_us) = active_range(editor, composition);
    state.project_id.clone_from(&composition.project_id);
    state.composition_id.clone_from(&composition.composition_id);
    state.edit_revision = editor.edit_revision();
    state.start_us = start_us;
    state.duration_seconds = end_us.saturating_sub(start_us).max(0) as f64 / 1_000_000.0;
    state.target_track_id = choose_target_track(composition, start_us, end_us);
    state.active = true;
    state.error = None;
    state.preview_plan = None;
    state.preview_error = None;
    let project_id = state.project_id.clone();
    start_source_discovery(state, composition.clone(), project_id, ctx);
}

pub(super) fn rhythm_panel_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    state: &mut BrollAssemblyUiState,
) {
    if state.apply_receiver.is_some() {
        state.active = true;
    }
    if editor.active.is_none() {
        ui.label(
            egui::RichText::new("Charge une composition pour préparer le B-roll.")
                .color(theme::TEXT_MUTED()),
        );
        return;
    }
    if !state.active {
        egui::Frame::new()
            .fill(theme::PANEL_RAISED())
            .stroke(egui::Stroke::new(1.0, theme::SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(8))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("HABILLAGE B-ROLL")
                        .small()
                        .strong()
                        .color(theme::ACCENT()),
                );
                ui.add_space(6.0);
                ui.label(
                    "Remplis une plage avec des plans de couverture et prévisualise leur répartition sur la timeline.",
                );
                ui.add_space(10.0);
                let can_begin = !editor.read_only() && !editor.media_import_pending();
                let response = ui
                    .add_enabled(
                        can_begin,
                        egui::Button::new("Configurer l’habillage B-roll")
                            .fill(theme::ACCENT())
                            .stroke(egui::Stroke::NONE),
                    )
                    .on_disabled_hover_text(if editor.read_only() {
                        "Le montage est en lecture seule."
                    } else {
                        "Attends la fin de l’import média en cours."
                    });
                if response.clicked() {
                    begin_broll_assembly(state, editor, ctx);
                }
                if let Some(notice) = state.notice.as_deref() {
                    ui.add_space(8.0);
                    ui.colored_label(theme::ACCENT(), notice);
                }
                if let Some(error) = state.error.as_deref() {
                    ui.add_space(6.0);
                    ui.colored_label(theme::ERROR(), error);
                }
            });
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("studio-rhythm-broll-panel")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("RÉPARTITION ET SOURCES")
                    .small()
                    .strong()
                    .color(theme::TEXT_MUTED()),
            );
            ui.add_space(6.0);
            draw_timeline_controls(ui, ctx, editor, state);
            ui.add_space(8.0);
            for message in [
                state.source_error.as_deref(),
                state.preview_error.as_deref(),
                state.error.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                ui.colored_label(theme::ERROR(), message);
            }
            if let Some(notice) = state.notice.as_deref() {
                ui.colored_label(theme::ACCENT(), notice);
            }
        });
}

impl BrollAssemblyUiState {
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    fn range_end_us(&self) -> i64 {
        self.start_us
            .saturating_add((self.duration_seconds.max(0.0) * 1_000_000.0).round() as i64)
    }
}

#[cfg(feature = "gui-diagnostics")]
pub(super) fn open_diagnostic_broll_assembly(
    state: &mut BrollAssemblyUiState,
    editor: &CompositionEditorState,
) {
    if !state.project_id.is_empty() {
        return;
    }
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    *state = BrollAssemblyUiState::default();
    state.project_id.clone_from(&composition.project_id);
    state.composition_id.clone_from(&composition.composition_id);
    state.edit_revision = editor.edit_revision();
    let (start_us, end_us) = active_range(editor, composition);
    state.start_us = start_us;
    state.duration_seconds = end_us.saturating_sub(start_us).max(0) as f64 / 1_000_000.0;
    state.target_track_id = choose_target_track(composition, start_us, end_us);
    state.sources = composition
        .assets
        .iter()
        .filter(|asset| asset.kind == crate::editing_studio::CompositionAssetKind::Video)
        .take(3)
        .cloned()
        .map(|asset| BrollSource {
            asset,
            scene_change_times_us: Vec::new(),
            warning: None,
        })
        .collect();
    let empty_fixture =
        std::env::var("TRACK_GUI_BROLL_TIMELINE_EMPTY_FIXTURE").as_deref() == Ok("1");
    if state.sources.is_empty() && !empty_fixture {
        state.sources = ["Lac.mp4", "Route.mp4", "Mer.mp4"]
            .into_iter()
            .enumerate()
            .map(|(index, name)| BrollSource {
                asset: crate::editing_studio::CompositionAsset {
                    asset_id: format!("diagnostic-broll-{index}"),
                    kind: crate::editing_studio::CompositionAssetKind::Video,
                    name: name.to_owned(),
                    path: String::new(),
                    sha256: "0".repeat(64),
                    duration_us: 12_000_000,
                    width: 1920,
                    height: 1080,
                    fps_num: 30,
                    fps_den: 1,
                    waveform_path: None,
                },
                scene_change_times_us: Vec::new(),
                warning: None,
            })
            .collect();
    }
    if empty_fixture {
        state.sources.clear();
    }
    state.source_warnings.clear();
    state.selected_source_ids = state
        .sources
        .iter()
        .map(|source| source.asset.asset_id.clone())
        .collect();
    state.source_selection_initialized = true;
    state.voice_analysis_complete = true;
    state.voice_analysis_revision = Some(editor.edit_revision());
    state.voice_range = Some((start_us, end_us));
    state.voice_pause_ends_us = (1..)
        .map(|step| start_us.saturating_add(step * 2_100_000))
        .take_while(|pause_us| *pause_us < end_us)
        .collect();
    state.active = true;
}

pub(super) fn update_broll_mode(
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    is_playing: bool,
    state: &mut BrollAssemblyUiState,
) {
    poll_broll_workers(editor, state, ctx);
    if !state.active {
        return;
    }
    let Some(composition) = editor.active.as_ref().cloned() else {
        state.reset();
        return;
    };
    if composition.project_id != state.project_id
        || composition.composition_id != state.composition_id
    {
        state.reset();
        ctx.request_repaint();
        return;
    }

    let revision = editor.edit_revision();
    let has_explicit_range = editor
        .work_area
        .as_ref()
        .and_then(|area| area.bounds())
        .is_some();
    let (start_us, end_us) = if should_follow_playhead(is_playing, has_explicit_range) {
        active_range(editor, &composition)
    } else {
        (state.start_us, state.range_end_us())
    };
    if state.edit_revision != revision
        || state.start_us != start_us
        || state.range_end_us() != end_us
    {
        state.edit_revision = revision;
        state.start_us = start_us;
        state.duration_seconds = end_us.saturating_sub(start_us).max(0) as f64 / 1_000_000.0;
        if matches!(&state.strategy, BrollPacingStrategy::FillSelection)
            && editor
                .work_area
                .as_ref()
                .and_then(|area| area.bounds())
                .is_none()
        {
            state.strategy = BrollPacingStrategy::VoiceSync;
        }
        clear_stale_voice_analysis(state);
    }

    ensure_voice_analysis(state, &composition, revision, ctx);
    refresh_preview(state, editor, &composition);

    if ctx.wants_keyboard_input() {
        return;
    }
    let (escape, enter) = ctx.input(|input| {
        (
            input.key_pressed(egui::Key::Escape),
            input.key_pressed(egui::Key::Enter),
        )
    });
    if escape {
        state.reset();
        ctx.request_repaint();
    } else if enter
        && state.preview_plan.is_some()
        && state.apply_receiver.is_none()
        && !editor.read_only()
    {
        start_apply(state, editor, &composition, ctx);
    }
}

pub(super) fn draw_timeline_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    state: &mut BrollAssemblyUiState,
) {
    if !state.active {
        return;
    }
    let Some(composition) = editor.active.as_ref().cloned() else {
        return;
    };
    refresh_preview(state, editor, &composition);

    let mut add_files = false;
    let mut apply = false;
    let mut close = false;
    egui::Frame::new()
        .fill(theme::PANEL())
        .stroke(egui::Stroke::new(1.0, theme::SEPARATOR()))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.set_min_height(39.0);
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new("HABILLAGE B-ROLL")
                        .small()
                        .strong()
                        .color(theme::TEXT()),
                );
                status_badge(ui, state);
                ui.separator();

                let strategy = &state.strategy;
                let voice_active = matches!(strategy, BrollPacingStrategy::VoiceSync);
                let cadence_active = matches!(strategy, BrollPacingStrategy::CadenceUs { .. });
                let fill_active = matches!(strategy, BrollPacingStrategy::FillSelection);
                if super::editing_studio_rush_ui::timeline_toggle_icon_button(
                    ui,
                    "broll-strategy-voice",
                    "Caler les coupes sur les pauses de la voix",
                    super::editing_studio_rush_ui::TimelineIcon::Microphone,
                    true,
                    voice_active,
                    theme::ACCENT(),
                ) {
                    state.strategy = BrollPacingStrategy::VoiceSync;
                }
                if super::editing_studio_rush_ui::timeline_toggle_icon_button(
                    ui,
                    "broll-strategy-cadence",
                    "Placer les coupes à cadence régulière",
                    super::editing_studio_rush_ui::TimelineIcon::Clock,
                    true,
                    cadence_active,
                    theme::ACCENT(),
                ) {
                    state.strategy = BrollPacingStrategy::CadenceUs {
                        cadence_us: (state.cadence_seconds * 1_000_000.0).round() as i64,
                    };
                }
                let has_selection = editor
                    .work_area
                    .as_ref()
                    .and_then(|area| area.bounds())
                    .is_some();
                if super::editing_studio_rush_ui::timeline_toggle_icon_button(
                    ui,
                    "broll-strategy-fill-selection",
                    "Remplir la plage In/Out",
                    super::editing_studio_rush_ui::TimelineIcon::InOut,
                    has_selection,
                    fill_active,
                    theme::ACCENT(),
                ) {
                    state.strategy = BrollPacingStrategy::FillSelection;
                }

                if cadence_active {
                    ui.separator();
                    ui.label(
                        egui::RichText::new("TEMPO")
                            .small()
                            .color(theme::TEXT_MUTED()),
                    );
                    let response = ui.add(
                        egui::Slider::new(&mut state.cadence_seconds, 0.6..=5.0)
                            .step_by(0.1)
                            .show_value(false)
                            .clamping(egui::SliderClamping::Always),
                    );
                    response.on_hover_text("Cadence des coupes : 0,6 à 5 s");
                    ui.label(
                        egui::RichText::new(format!("{:.1} s", state.cadence_seconds))
                            .small()
                            .color(theme::TEXT()),
                    );
                    state.strategy = BrollPacingStrategy::CadenceUs {
                        cadence_us: (state.cadence_seconds * 1_000_000.0).round() as i64,
                    };
                }

                ui.separator();
                egui::ScrollArea::horizontal()
                    .id_salt("studio-broll-source-carousel")
                    .max_width(350.0)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let sources = state.sources.clone();
                            for source in sources {
                                let selected =
                                    state.selected_source_ids.contains(&source.asset.asset_id);
                                if source_thumbnail_button(ui, ctx, editor, &source, selected) {
                                    if selected {
                                        state.selected_source_ids.remove(&source.asset.asset_id);
                                    } else {
                                        state.selected_source_ids.insert(source.asset.asset_id);
                                    }
                                }
                            }
                            if ui
                                .add_enabled(
                                    !state.file_dialog_pending,
                                    egui::Button::new("+")
                                        .min_size(egui::vec2(31.0, 31.0))
                                        .small(),
                                )
                                .on_hover_text("Ajouter des rushs vidéo")
                                .clicked()
                            {
                                add_files = true;
                            }
                        });
                    });

                let can_apply = state.preview_plan.is_some()
                    && state.apply_receiver.is_none()
                    && !editor.read_only();
                let mut apply_button = egui::Button::new(
                    egui::RichText::new("✓  Habiller")
                        .small()
                        .strong()
                        .color(if can_apply { theme::ON_ACCENT() } else { theme::TEXT_DISABLED() }),
                )
                .min_size(egui::vec2(136.0, 31.0));
                if can_apply {
                    apply_button = apply_button.fill(theme::ACCENT());
                } else {
                    apply_button = apply_button
                        .fill(theme::PANEL_RAISED())
                        .stroke(egui::Stroke::new(1.0, theme::SEPARATOR()));
                }
                let mut response = ui.add_enabled(can_apply, apply_button);
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::WidgetType::Button,
                        can_apply,
                        "Appliquer l’assemblage B-roll · Entrée",
                    )
                });
                if let Some(error) = state.preview_error.as_deref().or(state.error.as_deref()) {
                    response = response.on_hover_text(error);
                }
                apply = response.clicked();

                close = ui
                    .add_sized(
                        egui::vec2(31.0, 31.0),
                        egui::Button::new("×").small().frame(false),
                    )
                    .on_hover_text("Fermer le mode B-roll · Échap")
                    .clicked();
            });
        });

    if close {
        state.reset();
        ctx.request_repaint();
        return;
    }
    if add_files {
        start_file_dialog(state, ctx);
    }
    refresh_preview(state, editor, &composition);
    if apply
        && state.preview_plan.is_some()
        && state.apply_receiver.is_none()
        && !editor.read_only()
    {
        start_apply(state, editor, &composition, ctx);
    }
}

pub(super) fn draw_inspector_panel(
    ui: &mut egui::Ui,
    editor: &CompositionEditorState,
    state: &mut BrollAssemblyUiState,
) {
    if !state.active {
        return;
    }
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    egui::Frame::new()
        .fill(theme::PANEL())
        .stroke(egui::Stroke::new(1.0, theme::SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(5))
        .inner_margin(egui::Margin::symmetric(9, 8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 7.0;
            section_label(ui, "CADRAGE");
            ui.horizontal(|ui| {
                let crop = matches!(state.scaling_mode, VideoScalingMode::CenterCrop);
                if ui
                    .add(egui::Button::selectable(crop, "⛶ Remplir").small())
                    .clicked()
                {
                    state.scaling_mode = VideoScalingMode::CenterCrop;
                }
                let fit = matches!(state.scaling_mode, VideoScalingMode::FitBlurBackdrop);
                if ui
                    .add(egui::Button::selectable(fit, "▣ Adapter").small())
                    .clicked()
                {
                    state.scaling_mode = VideoScalingMode::FitBlurBackdrop;
                }
            });

            section_label(ui, "RUSH COURT");
            ui.horizontal(|ui| {
                let loop_source = matches!(state.under_supply, BrollUnderSupply::Loop);
                if ui
                    .add(egui::Button::selectable(loop_source, "↻ Boucler").small())
                    .clicked()
                {
                    state.under_supply = BrollUnderSupply::Loop;
                }
                let partial = matches!(state.under_supply, BrollUnderSupply::Partial);
                if ui
                    .add(egui::Button::selectable(partial, "◼ Partielle").small())
                    .clicked()
                {
                    state.under_supply = BrollUnderSupply::Partial;
                }
            });

            section_label(ui, "PISTE CIBLE");
            let selected_track_name = composition
                .tracks
                .iter()
                .find(|track| track.track_id == state.target_track_id)
                .map(|track| track.name.as_str())
                .unwrap_or("—");
            egui::ComboBox::from_id_salt("studio-broll-target-track")
                .selected_text(selected_track_name)
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for track in composition
                        .tracks
                        .iter()
                        .filter(|track| !track.locked && !is_audio_track(composition, track))
                    {
                        ui.selectable_value(
                            &mut state.target_track_id,
                            track.track_id.clone(),
                            track.name.as_str(),
                        );
                    }
                });

            ui.separator();
            let requested_seconds = state.duration_seconds.max(0.0);
            let (covered_seconds, clip_count) =
                state.preview_plan.as_ref().map_or((0.0, 0usize), |plan| {
                    (plan.coverage_us as f64 / 1_000_000.0, plan.clips.len())
                });
            section_label(ui, "COUVERTURE");
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format!(
                        "{:.1} s / {:.1} s",
                        covered_seconds, requested_seconds
                    ))
                    .small()
                    .color(theme::TEXT()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{clip_count}"))
                            .small()
                            .color(theme::TEXT_MUTED()),
                    );
                });
            });
            let fraction = if requested_seconds > 0.0 {
                (covered_seconds / requested_seconds).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            ui.add(
                egui::ProgressBar::new(fraction)
                    .desired_height(5.0)
                    .fill(theme::ACCENT()),
            );
            if state.preview_error.is_some() || state.voice_error.is_some() || state.error.is_some()
            {
                let color = if state.voice_error.is_some() || state.error.is_some() {
                    theme::WARNING()
                } else {
                    theme::TEXT_MUTED()
                };
                ui.horizontal(|ui| {
                    ui.colored_label(color, "●")
                        .on_hover_text(status_tooltip(state));
                });
            }
        });
}

fn refresh_preview(
    state: &mut BrollAssemblyUiState,
    editor: &CompositionEditorState,
    composition: &crate::editing_studio::Composition,
) {
    state.preview_plan = None;
    state.preview_error = None;
    if state.source_loading || state.file_dialog_pending {
        return;
    }
    let selected_sources = state
        .sources
        .iter()
        .filter(|source| state.selected_source_ids.contains(&source.asset.asset_id))
        .cloned()
        .collect::<Vec<_>>();
    if selected_sources.is_empty() {
        state.preview_error = Some("Sélectionne au moins une source vidéo valide.".into());
        return;
    }
    if matches!(&state.strategy, BrollPacingStrategy::VoiceSync) && !state.voice_analysis_complete {
        return;
    }
    let mut warnings = state.source_warnings.clone();
    if let Some(error) = state.voice_error.as_ref() {
        warnings.push(format!("Analyse voix indisponible : {error}"));
    }
    match build_broll_plan(
        composition,
        &selected_sources,
        &plan_options(state, editor),
        &state.voice_pause_ends_us,
        &warnings,
    ) {
        Ok(plan) => state.preview_plan = Some(plan),
        Err(error) => state.preview_error = Some(error),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_ghost_preview(
    painter: &egui::Painter,
    clip_rect: egui::Rect,
    target_top: f32,
    row_height: f32,
    timeline_left: f32,
    timeline_right: f32,
    visible_start_seconds: f64,
    px_per_second: f64,
    voice_row_center: Option<f32>,
    state: &BrollAssemblyUiState,
) {
    if !state.active {
        return;
    }
    let Some(plan) = state.preview_plan.as_ref() else {
        return;
    };
    let ghost_color = theme::ACCENT();
    let ghost_fill = accent_with_alpha(40);
    let row = egui::Rect::from_min_max(
        egui::pos2(timeline_left, target_top),
        egui::pos2(timeline_right, target_top + row_height),
    );
    let row = row.intersect(clip_rect);
    if !row.is_positive() {
        return;
    }
    if let Some(voice_y) = voice_row_center {
        for clip in plan.clips.iter().skip(1) {
            let seconds = clip.start_us as f64 / 1_000_000.0;
            let x = timeline_left + ((seconds - visible_start_seconds) * px_per_second) as f32;
            if x >= timeline_left && x <= timeline_right {
                painter.line_segment(
                    [
                        egui::pos2(x, target_top + row_height * 0.5),
                        egui::pos2(x, voice_y),
                    ],
                    egui::Stroke::new(1.0, accent_with_alpha(115)),
                );
            }
        }
    }
    for clip in &plan.clips {
        let start_seconds = clip.start_us as f64 / 1_000_000.0;
        let end_seconds = clip.start_us.saturating_add(clip.duration_us) as f64 / 1_000_000.0;
        let left = timeline_left + ((start_seconds - visible_start_seconds) * px_per_second) as f32;
        let right = timeline_left + ((end_seconds - visible_start_seconds) * px_per_second) as f32;
        let ghost = egui::Rect::from_min_max(
            egui::pos2(left, target_top + 1.0),
            egui::pos2(right, target_top + row_height - 1.0),
        )
        .intersect(row);
        if !ghost.is_positive() || ghost.width() < 1.0 {
            continue;
        }
        painter.rect_filled(ghost, egui::CornerRadius::same(2), ghost_fill);
        let hatch_painter = painter.with_clip_rect(ghost.shrink(1.0));
        let spacing = 9.0;
        let mut offset = -ghost.height();
        while offset < ghost.width() {
            let start = egui::pos2(ghost.left() + offset, ghost.bottom());
            let end = egui::pos2(ghost.left() + offset + ghost.height(), ghost.top());
            hatch_painter.line_segment(
                [start, end],
                egui::Stroke::new(1.0, accent_with_alpha(184)),
            );
            offset += spacing;
        }
        paint_ghost_dashed_outline(painter, ghost, ghost_color);
        if ghost.width() >= 66.0 {
            painter.text(
                egui::pos2(ghost.left() + 4.0, ghost.center().y),
                egui::Align2::LEFT_CENTER,
                format!(
                    "{} · {:.1}s",
                    short_name(&clip.source_name),
                    clip.duration_us as f64 / 1_000_000.0
                ),
                egui::FontId::proportional(9.0),
                theme::TEXT(),
            );
        }
    }
}

fn paint_ghost_dashed_outline(painter: &egui::Painter, rect: egui::Rect, color: egui::Color32) {
    for (start, end) in [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ] {
        let edge = end - start;
        let edge_length = edge.length();
        if edge_length <= 0.0 {
            continue;
        }
        let direction = edge / edge_length;
        let mut offset = 0.0;
        while offset < edge_length {
            let dash_end = (offset + 5.0).min(edge_length);
            painter.line_segment(
                [start + direction * offset, start + direction * dash_end],
                egui::Stroke::new(1.0, color),
            );
            offset += 8.0;
        }
    }
}

fn source_thumbnail_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    source: &BrollSource,
    selected: bool,
) -> bool {
    let asset = &source.asset;
    let response = ui
        .add_sized(egui::vec2(34.0, 34.0), egui::Button::new(" ").frame(false))
        .on_hover_text({
            let mut tooltip = asset.name.clone();
            if let Some(warning) = source.warning.as_ref() {
                tooltip.push('\n');
                tooltip.push_str(warning);
            }
            tooltip
        });
    if response.rect.intersects(ui.clip_rect())
        && PathBuf::from(&asset.path).is_file()
        && editor.video_preview_texture(&asset.asset_id).is_none()
    {
        editor.request_video_preview(&asset.asset_id, &asset.path, 0, ctx);
    }
    let rect = response.rect.shrink(2.0);
    if let Some(texture) = editor.video_preview_texture(&asset.asset_id) {
        ui.painter().image(
            texture.id(),
            rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            egui::Color32::WHITE,
        );
    } else {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(3),
            theme::PANEL_RAISED(),
        );
        let initial = asset
            .name
            .chars()
            .find(char::is_ascii_alphanumeric)
            .map(|value| value.to_ascii_uppercase().to_string())
            .unwrap_or_else(|| "▶".to_owned());
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            initial,
            egui::FontId::proportional(12.0),
            theme::TEXT(),
        );
    }
    if selected {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.5, theme::ACCENT()),
            egui::StrokeKind::Inside,
        );
    } else {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.0, theme::SEPARATOR()),
            egui::StrokeKind::Inside,
        );
    }
    response.clicked()
}

fn accent_with_alpha(alpha: u8) -> egui::Color32 {
    let accent = theme::ACCENT();
    egui::Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), alpha)
}

fn status_badge(ui: &mut egui::Ui, state: &BrollAssemblyUiState) {
    let analyzing = state.source_loading
        || state.file_dialog_pending
        || state.apply_receiver.is_some()
        || (matches!(&state.strategy, BrollPacingStrategy::VoiceSync) && state.voice_analyzing);
    let selected = state
        .selected_source_ids
        .iter()
        .filter(|asset_id| {
            state
                .sources
                .iter()
                .any(|source| &source.asset.asset_id == *asset_id)
        })
        .count();
    let (label, color) = if analyzing {
        ("ANALYSE…", theme::ACCENT())
    } else if state.preview_plan.is_some() {
        ("PRÊT", theme::STATUS_SUCCESS())
    } else {
        ("ATTENTE RUSH", theme::WARNING())
    };
    ui.horizontal(|ui| {
        let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 12.0), egui::Sense::hover());
        ui.painter().circle_filled(dot_rect.center(), 3.5, color);
        let response = ui.label(egui::RichText::new(label).small().strong().color(color));
        response.on_hover_text(status_tooltip(state));
        if selected > 0 {
            ui.label(
                egui::RichText::new(format!("{selected}/{}", state.sources.len()))
                    .small()
                    .color(theme::TEXT_MUTED()),
            );
        }
    });
}

fn status_tooltip(state: &BrollAssemblyUiState) -> String {
    let mut messages = [
        state.source_error.as_deref(),
        state.voice_error.as_deref(),
        state.error.as_deref(),
        state.preview_error.as_deref(),
        state.notice.as_deref(),
    ]
    .into_iter()
    .flatten()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    messages.extend(state.source_warnings.iter().map(|warning| {
        if is_non_exploitable_source_warning(warning) {
            format!("⛔ {warning}")
        } else {
            warning.clone()
        }
    }));
    messages.push(format!(
        "{} → {}",
        format_time(state.start_us),
        format_time(state.range_end_us())
    ));
    messages.join("\n")
}

fn is_non_exploitable_source_warning(warning: &str) -> bool {
    let warning = warning.to_ascii_lowercase();
    warning.contains("source illisible")
        || warning.contains("aucun flux vidéo")
        || warning.contains("format vidéo non pris en charge")
}

fn active_range(
    editor: &CompositionEditorState,
    composition: &crate::editing_studio::Composition,
) -> (i64, i64) {
    let duration_us = composition.duration_us().max(0);
    if let Some((start_us, end_us)) = editor.work_area.as_ref().and_then(|area| area.bounds()) {
        let start_us = start_us.clamp(0, duration_us);
        let end_us = end_us.clamp(start_us, duration_us);
        if end_us > start_us {
            return (start_us, end_us);
        }
    }
    let start_us = editor.playhead_us.clamp(0, duration_us);
    (start_us, duration_us)
}

fn should_follow_playhead(is_playing: bool, has_explicit_range: bool) -> bool {
    !is_playing || has_explicit_range
}

fn choose_target_track(
    composition: &crate::editing_studio::Composition,
    start_us: i64,
    end_us: i64,
) -> String {
    let is_free = |track_id: &str| {
        composition
            .video_clips
            .iter()
            .filter(|clip| clip.track_id == track_id)
            .all(|clip| {
                let clip_end_us = clip.start_us.saturating_add(clip.duration_us);
                clip_end_us <= start_us || clip.start_us >= end_us
            })
    };
    let mut candidates = composition
        .tracks
        .iter()
        .filter(|track| !track.locked && !is_audio_track(composition, track))
        .collect::<Vec<_>>();
    candidates.sort_by_key(|track| {
        let name = track.name.to_ascii_lowercase();
        if ["b-roll", "broll", "habillage", "overlay"]
            .iter()
            .any(|needle| name.contains(needle))
        {
            0
        } else if name.contains("v2") || name.starts_with('v') {
            1
        } else {
            2
        }
    });
    candidates
        .iter()
        .find(|track| is_free(&track.track_id))
        .or_else(|| candidates.first())
        .map(|track| track.track_id.clone())
        .unwrap_or_default()
}

fn is_audio_track(
    composition: &crate::editing_studio::Composition,
    track: &crate::editing_studio::CompositionTrack,
) -> bool {
    if composition
        .video_clips
        .iter()
        .any(|clip| clip.track_id == track.track_id)
    {
        return false;
    }
    let name = track.name.to_ascii_lowercase();
    let audio_named = [
        "audio", "voice", "voix", "narrat", "musique", "music", "effet", "sfx",
    ]
    .iter()
    .any(|needle| name.contains(needle))
        || (name.starts_with('a')
            && name
                .chars()
                .nth(1)
                .is_some_and(|character| character.is_ascii_digit()));
    audio_named
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.track_id == track.track_id)
}

fn plan_options(state: &BrollAssemblyUiState, editor: &CompositionEditorState) -> BrollPlanOptions {
    let strategy = match &state.strategy {
        BrollPacingStrategy::CadenceUs { .. } => BrollPacingStrategy::CadenceUs {
            cadence_us: (state.cadence_seconds * 1_000_000.0).round() as i64,
        },
        _ => state.strategy.clone(),
    };
    BrollPlanOptions {
        target_track_id: state.target_track_id.clone(),
        start_us: state.start_us.max(0),
        duration_us: (state.duration_seconds * 1_000_000.0).round() as i64,
        strategy,
        under_supply: state.under_supply,
        fill_selection: editor.work_area.as_ref().and_then(|area| area.bounds()),
    }
}

fn section_label(ui: &mut egui::Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .small()
            .strong()
            .color(theme::TEXT()),
    );
}

fn format_time(time_us: i64) -> String {
    let seconds = (time_us.max(0) / 1_000_000) as u64;
    let frames = ((time_us.max(0) % 1_000_000) / 10_000) as u64;
    format!(
        "{:02}:{:02}:{:02}.{:02}",
        seconds / 3600,
        (seconds / 60) % 60,
        seconds % 60,
        frames
    )
}

fn short_name(name: &str) -> String {
    let path = PathBuf::from(name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name);
    stem.chars().take(12).collect()
}
fn poll_broll_workers(
    editor: &mut CompositionEditorState,
    state: &mut BrollAssemblyUiState,
    ctx: &egui::Context,
) {
    if let Some(receiver) = state.source_receiver.as_ref() {
        match receiver.try_recv() {
            Ok(Ok((sources, warnings))) => {
                state.source_receiver = None;
                state.source_loading = false;
                if !state.source_selection_initialized {
                    state.selected_source_ids = sources
                        .iter()
                        .map(|source| source.asset.asset_id.clone())
                        .collect();
                    state.source_selection_initialized = true;
                } else {
                    state
                        .selected_source_ids
                        .retain(|id| sources.iter().any(|source| source.asset.asset_id == *id));
                    for extra in &state.extra_paths {
                        if let Ok(canonical) = extra.canonicalize()
                            && let Some(source) = sources.iter().find(|source| {
                                PathBuf::from(&source.asset.path)
                                    .canonicalize()
                                    .is_ok_and(|path| path == canonical)
                            })
                        {
                            state
                                .selected_source_ids
                                .insert(source.asset.asset_id.clone());
                        }
                    }
                }
                state.sources = sources;
                state.source_warnings = warnings;
                state.source_error = None;
                ctx.request_repaint();
            }
            Ok(Err(error)) => {
                state.source_receiver = None;
                state.source_loading = false;
                state.source_error = Some(error);
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                state.source_receiver = None;
                state.source_loading = false;
                state.source_error = Some("L’analyse des sources B-roll s’est interrompue.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120))
            }
        }
    }
    if let Some(receiver) = state.voice_receiver.as_ref() {
        let current_range = (
            state.start_us.max(0),
            state
                .start_us
                .max(0)
                .saturating_add((state.duration_seconds * 1_000_000.0).round() as i64),
        );
        let result_is_current = state.voice_analysis_revision == Some(editor.edit_revision())
            && state.voice_range == Some(current_range)
            && editor.active.as_ref().is_some_and(|composition| {
                composition.project_id == state.project_id
                    && composition.composition_id == state.composition_id
            });
        match receiver.try_recv() {
            Ok(Ok(ends)) => {
                if result_is_current {
                    state.voice_receiver = None;
                    state.voice_analyzing = false;
                    state.voice_analysis_complete = true;
                    state.voice_pause_ends_us = ends;
                    state.voice_error = None;
                } else {
                    clear_stale_voice_analysis(state);
                }
                ctx.request_repaint();
            }
            Ok(Err(error)) => {
                if result_is_current {
                    state.voice_receiver = None;
                    state.voice_analyzing = false;
                    state.voice_analysis_complete = true;
                    state.voice_pause_ends_us.clear();
                    state.voice_error = Some(error);
                } else {
                    clear_stale_voice_analysis(state);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                if result_is_current {
                    state.voice_receiver = None;
                    state.voice_analyzing = false;
                    state.voice_analysis_complete = true;
                    state.voice_error =
                        Some("L’analyse des pauses vocales s’est interrompue.".into());
                } else {
                    clear_stale_voice_analysis(state);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120))
            }
        }
    }
    if let Some(receiver) = state.file_dialog_receiver.as_ref() {
        match receiver.try_recv() {
            Ok(files) => {
                state.file_dialog_receiver = None;
                state.file_dialog_pending = false;
                if let Some(files) = files {
                    for file in files {
                        if !state.extra_paths.contains(&file) {
                            state.extra_paths.push(file);
                        }
                    }
                    if let Some(composition) = editor.active.as_ref() {
                        start_source_discovery(
                            state,
                            composition.clone(),
                            composition.project_id.clone(),
                            ctx,
                        );
                    }
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                state.file_dialog_receiver = None;
                state.file_dialog_pending = false;
                state.error = Some("Le sélecteur de fichiers s’est interrompu.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120))
            }
        }
    }
    if let Some(receiver) = state.apply_receiver.as_ref() {
        match receiver.try_recv() {
            Ok(Ok(prepared)) => {
                state.apply_receiver = None;
                match editor.apply_broll_assembly(prepared, state.scaling_mode) {
                    Ok(receipt) => {
                        state.notice = Some(format!(
                            "{} clips insérés · {} s couvertes · annulation disponible.",
                            receipt.inserted_clip_count,
                            receipt.coverage_us as f64 / 1_000_000.0,
                        ));
                        state.active = false;
                        state.preview_plan = None;
                        state.error = None;
                    }
                    Err(error) => state.error = Some(error),
                }
                ctx.request_repaint();
            }
            Ok(Err(error)) => {
                state.apply_receiver = None;
                state.error = Some(error);
                ctx.request_repaint();
            }
            Err(TryRecvError::Disconnected) => {
                state.apply_receiver = None;
                state.error =
                    Some("La préparation de l’assemblage B-roll s’est interrompue.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => {
                ctx.request_repaint_after(std::time::Duration::from_millis(120))
            }
        }
    }
}

fn clear_stale_voice_analysis(state: &mut BrollAssemblyUiState) {
    state.voice_receiver = None;
    state.voice_analyzing = false;
    state.voice_analysis_complete = false;
    state.voice_analysis_revision = None;
    state.voice_range = None;
    state.voice_pause_ends_us.clear();
    state.voice_error = None;
    state.preview_plan = None;
    state.preview_error = None;
}

fn start_source_discovery(
    state: &mut BrollAssemblyUiState,
    composition: crate::editing_studio::Composition,
    project_id: String,
    ctx: &egui::Context,
) {
    let paths = state.extra_paths.clone();
    let (sender, receiver) = mpsc::channel();
    state.source_receiver = Some(receiver);
    state.source_loading = true;
    state.source_error = None;
    let ctx = ctx.clone();
    let spawned = thread::Builder::new()
        .name("studio-broll-source-discovery".into())
        .spawn(move || {
            let _ = sender.send(discover_broll_sources(&project_id, &composition, &paths));
            ctx.request_repaint();
        });
    if let Err(error) = spawned {
        state.source_receiver = None;
        state.source_loading = false;
        state.source_error = Some(format!(
            "Impossible de démarrer l’analyse des sources : {error}"
        ));
    }
}

fn ensure_voice_analysis(
    state: &mut BrollAssemblyUiState,
    composition: &crate::editing_studio::Composition,
    edit_revision: u64,
    ctx: &egui::Context,
) {
    if !matches!(&state.strategy, BrollPacingStrategy::VoiceSync)
        || state.voice_analyzing
        || state.voice_receiver.is_some()
    {
        return;
    }
    let range = Some((
        state.start_us.max(0),
        state
            .start_us
            .max(0)
            .saturating_add((state.duration_seconds * 1_000_000.0).round() as i64),
    ));
    let Some((start_us, end_us)) = range else {
        state.voice_pause_ends_us.clear();
        state.voice_error = Some("Aucune plage In/Out n’est définie.".into());
        return;
    };
    if state.voice_range == Some((start_us, end_us))
        && state.voice_analysis_revision == Some(edit_revision)
        && state.voice_analysis_complete
    {
        return;
    }
    state.voice_range = Some((start_us, end_us));
    state.voice_analysis_revision = Some(edit_revision);
    state.voice_analyzing = true;
    state.voice_analysis_complete = false;
    state.voice_pause_ends_us.clear();
    state.voice_error = None;
    let composition = composition.clone();
    let (sender, receiver) = mpsc::channel();
    state.voice_receiver = Some(receiver);
    let ctx = ctx.clone();
    let spawned = thread::Builder::new()
        .name("studio-broll-voice-analysis".into())
        .spawn(move || {
            let _ = sender.send(detect_voice_pause_ends(&composition, start_us, end_us));
            ctx.request_repaint();
        });
    if let Err(error) = spawned {
        state.voice_receiver = None;
        state.voice_analyzing = false;
        state.voice_analysis_complete = true;
        state.voice_error = Some(format!(
            "Impossible de démarrer l’analyse de la voix : {error}"
        ));
    }
}

fn start_file_dialog(state: &mut BrollAssemblyUiState, ctx: &egui::Context) {
    let (sender, receiver) = mpsc::channel();
    state.file_dialog_receiver = Some(receiver);
    state.file_dialog_pending = true;
    let ctx = ctx.clone();
    let spawned = thread::Builder::new()
        .name("studio-broll-file-dialog".into())
        .spawn(move || {
            let result = rfd::FileDialog::new()
                .set_title("Ajouter des vidéos B-roll")
                .add_filter("Vidéos MP4 H.264 et WebM VP9", &["mp4", "webm"])
                .pick_files();
            let _ = sender.send(result);
            ctx.request_repaint();
        });
    if let Err(error) = spawned {
        state.file_dialog_receiver = None;
        state.file_dialog_pending = false;
        state.error = Some(format!(
            "Impossible d’ouvrir le sélecteur de fichiers : {error}"
        ));
    }
}

fn start_apply(
    state: &mut BrollAssemblyUiState,
    editor: &CompositionEditorState,
    composition: &crate::editing_studio::Composition,
    ctx: &egui::Context,
) {
    let sources = state
        .sources
        .iter()
        .filter(|source| state.selected_source_ids.contains(&source.asset.asset_id))
        .cloned()
        .collect::<Vec<_>>();
    let options = plan_options(state, editor);
    let pause_ends = state.voice_pause_ends_us.clone();
    let warnings = state.source_warnings.clone();
    let project_id = state.project_id.clone();
    let revision = editor.edit_revision();
    let composition = composition.clone();
    let (sender, receiver) = mpsc::channel();
    state.apply_receiver = Some(receiver);
    state.error = None;
    state.notice = None;
    let ctx = ctx.clone();
    let spawned = thread::Builder::new()
        .name("studio-broll-prepare-assembly".into())
        .spawn(move || {
            let result = prepare_broll_assembly(
                &project_id,
                &composition,
                revision,
                sources,
                options,
                &pause_ends,
                warnings,
            );
            match sender.send(result) {
                Ok(()) => {}
                Err(mpsc::SendError(Ok(prepared))) => prepared.discard_uncommitted_copies(),
                Err(mpsc::SendError(Err(_))) => {}
            }
            ctx.request_repaint();
        });
    if let Err(error) = spawned {
        state.apply_receiver = None;
        state.error = Some(format!(
            "Impossible de démarrer l’assemblage B-roll : {error}"
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::should_follow_playhead;

    #[test]
    fn broll_range_stays_stable_during_playback_without_in_out() {
        assert!(!should_follow_playhead(true, false));
    }

    #[test]
    fn explicit_in_out_range_remains_authoritative_during_playback() {
        assert!(should_follow_playhead(true, true));
    }

    #[test]
    fn paused_broll_mode_follows_a_manual_playhead_seek() {
        assert!(should_follow_playhead(false, false));
    }
}
