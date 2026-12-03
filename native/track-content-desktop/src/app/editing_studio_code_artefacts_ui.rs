use std::{
    fs,
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use crate::editing_studio::{
    ArtifactCreativeRole, ArtifactLifecycleStatus, CodeArtifactCategoryFilter, Composition,
    ScannedProjectArtifact, TimelineArtifactUsage,
};

use super::editing_studio_theme::*;
use super::{
    app_state::{CodeArtefactsUiState, EditingStudioUiState},
    egui,
};
use crate::editing_studio::Workspace as StudioWorkspace;

const SCAN_INTERVAL: Duration = Duration::from_secs(30);
const CODE_PREVIEW_LIMIT: u64 = 512 * 1024;
const HEAVY_UNUSED_THRESHOLD_BYTES: u64 = 1024 * 1024;
const TIMELINE_HEIGHT_MIN: f32 = 190.0;
const TIMELINE_HEIGHT_MAX: f32 = 340.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ArtifactSortOrder {
    #[default]
    SizeDesc,
    ActionableFirst,
    PathAsc,
}

impl ArtifactSortOrder {
    const ALL: [Self; 3] = [Self::SizeDesc, Self::ActionableFirst, Self::PathAsc];

    const fn label(self) -> &'static str {
        match self {
            Self::SizeDesc => "Taille décroissante",
            Self::ActionableFirst => "Actionnables d’abord",
            Self::PathAsc => "Chemin (A–Z)",
        }
    }

    const fn short_label(self) -> &'static str {
        match self {
            Self::SizeDesc => "Taille ↓",
            Self::ActionableFirst => "Actionnables",
            Self::PathAsc => "Chemin A–Z",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArtifactStorageZone {
    TemporaryPurgeable,
    ProductionAndRenders,
    WorkAndCache,
    MediaGenerations,
    MediaSources,
}

impl ArtifactStorageZone {
    const fn label(self) -> &'static str {
        match self {
            Self::TemporaryPurgeable => "Temporaires libérables",
            Self::ProductionAndRenders => "Production & rendus",
            Self::WorkAndCache => "Travail & caches",
            Self::MediaGenerations => "Générations",
            Self::MediaSources => "Sources brutes",
        }
    }

    const fn short_label(self) -> &'static str {
        match self {
            Self::TemporaryPurgeable => "Temporaires",
            Self::ProductionAndRenders => "Production",
            Self::WorkAndCache => "Travail",
            Self::MediaGenerations => "Générations",
            Self::MediaSources => "Sources",
        }
    }

    fn color(self) -> egui::Color32 {
        match self {
            Self::TemporaryPurgeable => ACCENT(),
            Self::ProductionAndRenders => CLIP_IMAGE_HEAD(),
            Self::WorkAndCache => WARNING(),
            Self::MediaGenerations => CLIP_VIDEO_HEAD(),
            Self::MediaSources => TEXT_MUTED(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ArtifactKindFilter {
    #[default]
    All,
    Directories,
    Code,
    Audio,
    Visuals,
    Other,
}

impl ArtifactKindFilter {
    const ALL: [Self; 6] = [
        Self::All,
        Self::Directories,
        Self::Code,
        Self::Audio,
        Self::Visuals,
        Self::Other,
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::All => "Tous les types",
            Self::Directories => "Dossiers",
            Self::Code => "Code",
            Self::Audio => "Audio",
            Self::Visuals => "Visuels",
            Self::Other => "Autres",
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct ViewPreferences {
    sort_order: ArtifactSortOrder,
    hide_protected: bool,
    show_timeline: bool,
    only_unused_on_timeline: bool,
    zone_filter: Option<ArtifactStorageZone>,
    kind_filter: ArtifactKindFilter,
}

impl Default for ViewPreferences {
    fn default() -> Self {
        Self {
            sort_order: ArtifactSortOrder::SizeDesc,
            hide_protected: false,
            show_timeline: false,
            only_unused_on_timeline: false,
            zone_filter: None,
            kind_filter: ArtifactKindFilter::All,
        }
    }
}

fn load_view_preferences(ctx: &egui::Context) -> ViewPreferences {
    ctx.data(|data| {
        data.get_temp::<ViewPreferences>(egui::Id::new("studio-code-artefacts-view-prefs"))
            .unwrap_or_default()
    })
}

fn save_view_preferences(ctx: &egui::Context, prefs: ViewPreferences) {
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::new("studio-code-artefacts-view-prefs"), prefs);
    });
}

fn is_render_media_path(lower_path: &str) -> bool {
    lower_path.contains("/04_rendus")
        || lower_path.contains("/rendus/")
        || lower_path.ends_with("/rendus")
        || lower_path.contains("/exports/")
        || lower_path.ends_with("/exports")
        || lower_path.contains("/renders/")
        || lower_path.ends_with("/renders")
}

fn classify_storage_zone(artifact: &ScannedProjectArtifact) -> ArtifactStorageZone {
    let lower = artifact.relative_project_path.to_lowercase();
    if artifact.purgeable {
        ArtifactStorageZone::TemporaryPurgeable
    } else if lower.starts_with("production/") || is_render_media_path(&lower) {
        ArtifactStorageZone::ProductionAndRenders
    } else if lower.starts_with("work/") || lower.starts_with(".cache/motion/") {
        ArtifactStorageZone::WorkAndCache
    } else if lower.contains("/02_generations/") || lower.ends_with("/02_generations") {
        ArtifactStorageZone::MediaGenerations
    } else {
        ArtifactStorageZone::MediaSources
    }
}

fn classify_artifact_kind(artifact: &ScannedProjectArtifact) -> ArtifactKindFilter {
    if artifact.is_directory {
        ArtifactKindFilter::Directories
    } else if artifact.is_code {
        ArtifactKindFilter::Code
    } else if matches!(
        artifact.extension.as_str(),
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "opus"
    ) {
        ArtifactKindFilter::Audio
    } else if matches!(
        artifact.extension.as_str(),
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    ) {
        ArtifactKindFilter::Visuals
    } else {
        ArtifactKindFilter::Other
    }
}

fn artifact_kind_badge(artifact: &ScannedProjectArtifact) -> (&'static str, egui::Color32) {
    if artifact.is_directory {
        ("DIR", WARNING())
    } else if artifact.is_code {
        ("CODE", CLIP_IMAGE_HEAD())
    } else {
        match artifact.extension.as_str() {
            "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "opus" => ("AUD", CLIP_VIDEO_HEAD()),
            "mp4" | "mov" | "mkv" | "webm" | "avi" => ("VID", ACCENT()),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => ("IMG", CLIP_IMAGE_HEAD()),
            "json" | "md" | "txt" | "csv" | "srt" | "vtt" => ("DOC", TEXT_MUTED()),
            _ => ("FILE", TEXT_MUTED()),
        }
    }
}

fn zone_totals(artifacts: &[ScannedProjectArtifact]) -> [(ArtifactStorageZone, usize, u64); 5] {
    let mut totals = [
        (ArtifactStorageZone::TemporaryPurgeable, 0usize, 0u64),
        (ArtifactStorageZone::ProductionAndRenders, 0usize, 0u64),
        (ArtifactStorageZone::WorkAndCache, 0usize, 0u64),
        (ArtifactStorageZone::MediaGenerations, 0usize, 0u64),
        (ArtifactStorageZone::MediaSources, 0usize, 0u64),
    ];
    for artifact in artifacts {
        let idx = match classify_storage_zone(artifact) {
            ArtifactStorageZone::TemporaryPurgeable => 0,
            ArtifactStorageZone::ProductionAndRenders => 1,
            ArtifactStorageZone::WorkAndCache => 2,
            ArtifactStorageZone::MediaGenerations => 3,
            ArtifactStorageZone::MediaSources => 4,
        };
        totals[idx].1 += 1;
        totals[idx].2 = totals[idx].2.saturating_add(artifact.size_bytes);
    }
    totals
}

fn kind_counts(artifacts: &[ScannedProjectArtifact]) -> [usize; 6] {
    let mut counts = [0usize; 6];
    counts[0] = artifacts.len();
    for artifact in artifacts {
        let idx = match classify_artifact_kind(artifact) {
            ArtifactKindFilter::All => 0,
            ArtifactKindFilter::Directories => 1,
            ArtifactKindFilter::Code => 2,
            ArtifactKindFilter::Audio => 3,
            ArtifactKindFilter::Visuals => 4,
            ArtifactKindFilter::Other => 5,
        };
        counts[idx] += 1;
    }
    counts
}

fn heavy_unused_summary(artifacts: &[ScannedProjectArtifact]) -> (usize, u64) {
    let mut count = 0usize;
    let mut bytes = 0u64;
    for artifact in artifacts {
        if artifact.timeline_usages.is_empty()
            && !artifact.is_code
            && !artifact.purgeable
            && artifact.size_bytes >= HEAVY_UNUSED_THRESHOLD_BYTES
        {
            count += 1;
            bytes = bytes.saturating_add(artifact.size_bytes);
        }
    }
    (count, bytes)
}

pub(super) fn code_artefacts_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> Option<egui::Rect> {
    let project_id = workspace.project_id.clone();
    let mut prefs = load_view_preferences(ctx);

    let timeline_height = {
        let state = &mut editor_ui.code_artefacts;
        reset_for_project(state, &project_id);
        request_scan_if_due(state, workspace, project_title, ctx);

        render_header(ui, state, workspace, &project_id, &mut prefs);
        let width = ui.available_width().max(360.0);
        let column_height = if prefs.show_timeline {
            (ui.available_height() * 0.56).clamp(260.0, 480.0)
        } else {
            ui.available_height().max(280.0)
        };
        if width < 780.0 {
            render_stacked_columns(
                ui,
                ctx,
                workspace,
                project_title,
                state,
                &mut prefs,
                column_height,
            );
        } else {
            render_three_columns(
                ui,
                ctx,
                workspace,
                project_title,
                state,
                &mut prefs,
                width,
                column_height,
            );
        }
        if prefs.show_timeline {
            (ui.available_height() * 0.72)
                .clamp(TIMELINE_HEIGHT_MIN, TIMELINE_HEIGHT_MAX)
                .min(ui.available_height().max(TIMELINE_HEIGHT_MIN))
        } else {
            0.0
        }
    };

    save_view_preferences(ctx, prefs);

    if prefs.show_timeline && timeline_height > 0.0 {
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), timeline_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                if editor_ui.code_artefacts.purge_receiver.is_some() {
                    ui.add_enabled_ui(false, |ui| {
                        super::editing_studio_composition_ui::embedded_timeline_panel_ui(
                            ui,
                            ctx,
                            workspace,
                            editor_ui,
                            timeline_height,
                            project_title,
                        );
                    });
                } else {
                    super::editing_studio_composition_ui::embedded_timeline_panel_ui(
                        ui,
                        ctx,
                        workspace,
                        editor_ui,
                        timeline_height,
                        project_title,
                    );
                }
            },
        );
    }

    let state = &mut editor_ui.code_artefacts;
    render_delete_confirmation(ctx, state, workspace, project_title);
    if state.is_scanning
        || state.classification_receiver.is_some()
        || state.purge_receiver.is_some()
    {
        ctx.request_repaint_after(Duration::from_millis(250));
    } else {
        ctx.request_repaint_after(Duration::from_secs(5));
    }
    None
}

fn reset_for_project(state: &mut CodeArtefactsUiState, project_id: &str) {
    if state.scan_project_id == project_id {
        return;
    }
    state.scan_project_id = project_id.to_owned();
    state.scan_snapshot = None;
    state.selected_artifact_id = None;
    state.scan_receiver = None;
    state.last_scan_instant = None;
    state.is_scanning = false;
    state.pending_delete_paths.clear();
    state.preview_path = None;
    state.preview_contents = None;
    state.error = None;
    state.notice = None;
}

pub(super) fn poll_operations(state: &mut CodeArtefactsUiState, workspace: &mut StudioWorkspace) {
    if let Some(receiver) = &state.scan_receiver {
        match receiver.try_recv() {
            Ok(result) => {
                state.scan_receiver = None;
                state.is_scanning = false;
                match result {
                    Ok(snapshot) => {
                        if state.selected_artifact_id.as_ref().is_some_and(|selected| {
                            !snapshot
                                .artifacts
                                .iter()
                                .any(|artifact| &artifact.id == selected)
                        }) {
                            state.selected_artifact_id = None;
                            state.preview_path = None;
                            state.preview_contents = None;
                        }
                        state.scan_snapshot = Some(snapshot);
                        state.error = None;
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                state.scan_receiver = None;
                state.is_scanning = false;
                state.error = Some("Le scan des artefacts s’est interrompu.".to_owned());
            }
        }
    }
    if let Some(receiver) = &state.classification_receiver {
        match receiver.try_recv() {
            Ok(result) => {
                state.classification_receiver = None;
                match result {
                    Ok(()) => {
                        state.notice =
                            Some("Rôle créatif enregistré dans le journal du projet.".to_owned());
                        state.last_scan_instant = None;
                    }
                    Err(error) => state.error = Some(error),
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                state.classification_receiver = None;
                state.error = Some("La classification du rôle s’est interrompue.".to_owned());
            }
        }
    }
    if let Some(receiver) = &state.purge_receiver {
        match receiver.try_recv() {
            Ok(result) => {
                state.purge_receiver = None;
                workspace.composition.artifact_purge_in_progress = false;
                match result {
                    Ok(outcomes) => {
                        let count = outcomes.len();
                        let freed = outcomes
                            .iter()
                            .map(|outcome| outcome.bytes_freed)
                            .sum::<u64>();
                        state.notice = Some(format!(
                            "{} artefact(s) supprimé(s) · {} libérés.",
                            count,
                            format_bytes(freed)
                        ));
                        state.pending_delete_paths.clear();
                        state.last_scan_instant = None;
                    }
                    Err(error) => {
                        state.error = Some(error);
                        state.pending_delete_paths.clear();
                        state.last_scan_instant = None;
                    }
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                state.purge_receiver = None;
                workspace.composition.artifact_purge_in_progress = false;
                state.error = Some("La purge des artefacts s’est interrompue.".to_owned());
            }
        }
    }
}

fn request_scan_if_due(
    state: &mut CodeArtefactsUiState,
    workspace: &StudioWorkspace,
    project_title: &str,
    ctx: &egui::Context,
) {
    if workspace.project_id.trim().is_empty() || state.scan_receiver.is_some() {
        return;
    }
    let due = state
        .last_scan_instant
        .is_none_or(|last| last.elapsed() >= SCAN_INTERVAL);
    if !due {
        return;
    }
    let project_id = workspace.project_id.clone();
    let title = project_title.to_owned();
    let mut compositions = workspace.composition.compositions.clone();
    if let Some(active) = &workspace.composition.active {
        merge_active_composition(&mut compositions, active);
    }
    let timeline_verified = workspace.composition.loaded_for(&project_id)
        && !workspace.composition.loading
        && !workspace.composition.load_failed
        && !workspace.composition.media_import_pending();
    let local_render_active = workspace.composition_render.running();
    let (sender, receiver) = mpsc::channel();
    state.scan_receiver = Some(receiver);
    state.last_scan_instant = Some(Instant::now());
    state.is_scanning = true;
    thread::spawn(move || {
        let result = crate::editing_studio::scan_project_code_artifacts(
            &project_id,
            &title,
            &compositions,
            timeline_verified,
            local_render_active,
        );
        let _ = sender.send(result);
    });
    ctx.request_repaint_after(Duration::from_millis(150));
}

fn render_header(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &StudioWorkspace,
    project_id: &str,
    prefs: &mut ViewPreferences,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.label(
            egui::RichText::new("Stockage & cycle de vie")
                .strong()
                .color(TEXT()),
        );

        if let Some(snapshot) = &state.scan_snapshot {
            let (timeline_status, timeline_color) = if !snapshot.timeline_verified {
                ("● Timeline non vérifiée · purge bloquée", WARNING())
            } else if workspace.composition.dirty
                || workspace.composition.saving
                || workspace.composition.media_import_pending()
            {
                (
                    "● Timeline modifiée · enregistrez avant de purger",
                    WARNING(),
                )
            } else {
                ("● Timeline synchronisée", TEXT_MUTED())
            };
            ui.label(
                egui::RichText::new(timeline_status)
                    .small()
                    .color(timeline_color),
            );

            let (render_status, render_color) = if snapshot.render_state_verified {
                if snapshot.render_lock_files.is_empty() && !workspace.composition_render.running() {
                    ("Aucun rendu actif", TEXT_MUTED())
                } else {
                    ("Rendu actif · purge bloquée", WARNING())
                }
            } else {
                ("État des rendus non vérifié · purge bloquée", WARNING())
            };
            ui.small(egui::RichText::new("·").color(TEXT_MUTED()));
            ui.label(
                egui::RichText::new(render_status)
                    .small()
                    .color(render_color),
            );

            if !snapshot.warnings.is_empty() {
                ui.small(egui::RichText::new("·").color(TEXT_MUTED()));
                ui.label(
                    egui::RichText::new(format!("{} alerte(s)", snapshot.warnings.len()))
                        .small()
                        .color(WARNING()),
                )
                .on_hover_text(snapshot.warnings.join("\n"));
            }
        } else if project_id.trim().is_empty() {
            ui.label(
                egui::RichText::new("Sélectionnez un projet pour inventorier son stockage.")
                    .small()
                    .color(TEXT_MUTED()),
            );
        }

        if state.is_scanning {
            ui.spinner();
            ui.small(egui::RichText::new("Analyse…").color(TEXT_MUTED()));
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let timeline_label = if prefs.show_timeline {
                "Masquer la timeline"
            } else {
                "Afficher la timeline"
            };
            if ui.button(timeline_label).clicked() {
                prefs.show_timeline = !prefs.show_timeline;
            }
            if ui
                .button("Actualiser")
                .on_hover_text("Actualisation automatique toutes les 30 s")
                .clicked()
            {
                state.last_scan_instant = None;
            }
            if state.selected_artifact_id.is_some()
                && ui
                    .button("Maintenance")
                    .on_hover_text("Revenir au tableau de santé et aux actions de maintenance")
                    .clicked()
            {
                state.selected_artifact_id = None;
                state.preview_path = None;
                state.preview_contents = None;
            }
        });
    });

    let mut clear_error = false;
    if let Some(error) = &state.error {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.colored_label(ERROR(), error);
            if ui.small_button("×").clicked() {
                clear_error = true;
            }
        });
    }
    if clear_error {
        state.error = None;
    }

    let mut clear_notice = false;
    if let Some(notice) = &state.notice {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(notice).small().color(ACCENT()));
            if ui.small_button("×").clicked() {
                clear_notice = true;
            }
        });
    }
    if clear_notice {
        state.notice = None;
    }

    ui.add_space(6.0);
}

#[allow(clippy::too_many_arguments)]
fn render_three_columns(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    state: &mut CodeArtefactsUiState,
    prefs: &mut ViewPreferences,
    width: f32,
    height: f32,
) {
    let gap = 10.0;
    let left_width = (width * 0.19).clamp(195.0, 260.0);
    let right_width = (width * 0.32).clamp(290.0, 420.0);
    let middle_width = (width - left_width - right_width - gap * 2.0).max(260.0);
    ui.horizontal_top(|ui| {
        artifact_panel(ui, egui::vec2(left_width, height), |ui| {
            render_filters(ui, state, prefs);
        });
        ui.add_space(gap);
        artifact_panel(ui, egui::vec2(middle_width, height), |ui| {
            render_artifact_list(ui, state, workspace, prefs, ctx);
        });
        ui.add_space(gap);
        artifact_panel(ui, egui::vec2(right_width, height), |ui| {
            render_inspector(ui, state, workspace, prefs, project_title, ctx);
        });
    });
}

fn render_stacked_columns(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    state: &mut CodeArtefactsUiState,
    prefs: &mut ViewPreferences,
    _height: f32,
) {
    let panel_height = (ui.available_height() * 0.28).clamp(140.0, 220.0);
    artifact_panel(ui, egui::vec2(ui.available_width(), panel_height), |ui| {
        render_filters(ui, state, prefs);
    });
    ui.add_space(8.0);
    artifact_panel(ui, egui::vec2(ui.available_width(), panel_height), |ui| {
        render_artifact_list(ui, state, workspace, prefs, ctx);
    });
    ui.add_space(8.0);
    artifact_panel(ui, egui::vec2(ui.available_width(), panel_height), |ui| {
        render_inspector(ui, state, workspace, prefs, project_title, ctx);
    });
}

fn artifact_panel(ui: &mut egui::Ui, size: egui::Vec2, add_contents: impl FnOnce(&mut egui::Ui)) {
    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
        egui::Frame::new()
            .fill(PANEL())
            .stroke(egui::Stroke::new(1.0, SEPARATOR()))
            .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
            .inner_margin(egui::Margin::same(10))
            .show(ui, |ui| {
                let inner_w = (size.x - 20.0).max(0.0);
                let inner_h = (size.y - 20.0).max(0.0);
                ui.set_width(inner_w);
                ui.set_min_height(inner_h);
                add_contents(ui);
            });
    });
}

fn filter_nav_row(
    ui: &mut egui::Ui,
    label: &str,
    count_text: &str,
    selected: bool,
    accent_color: Option<egui::Color32>,
) -> egui::Response {
    let width = ui.available_width().max(80.0);
    let height = 26.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let bg = if selected {
        STATUS_ACCENT_BG()
    } else if response.hovered() {
        HOVER()
    } else {
        egui::Color32::TRANSPARENT
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(RADIUS_CONTROL), bg);
    if selected {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CONTROL),
            egui::Stroke::new(1.0, ACCENT().gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }

    let font_label = ui_font(ui.ctx(), 12.0);
    let font_count = ui_font(ui.ctx(), 11.0);
    let count_color = if selected {
        ACCENT()
    } else {
        accent_color.unwrap_or_else(TEXT_MUTED)
    };
    let count_galley =
        ui.painter()
            .layout_no_wrap(count_text.to_owned(), font_count, count_color);
    let count_x = (rect.right() - 8.0 - count_galley.size().x).max(rect.left() + 8.0);
    let text_color = if selected {
        TEXT()
    } else {
        accent_color.unwrap_or_else(TEXT)
    };
    let max_label_w = (count_x - rect.left() - 14.0).max(16.0);
    let label_galley = truncate_single_line(ui.painter(), label, font_label, text_color, max_label_w);
    ui.painter().galley(
        egui::pos2(rect.left() + 8.0, rect.center().y - label_galley.size().y / 2.0),
        label_galley,
        text_color,
    );
    ui.painter().galley(
        egui::pos2(count_x, rect.center().y - count_galley.size().y / 2.0),
        count_galley,
        count_color,
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn render_filters(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    prefs: &mut ViewPreferences,
) {
    let Some(snapshot) = &state.scan_snapshot else {
        let message = if state.is_scanning {
            "Analyse de l’espace disque en cours…"
        } else {
            "L’inventaire du projet apparaîtra ici."
        };
        ui.label(egui::RichText::new(message).color(TEXT_MUTED()));
        return;
    };

    let counts = category_counts(&snapshot.artifacts);
    let kinds = kind_counts(&snapshot.artifacts);
    let unused_count = counts.0.saturating_sub(counts.4);
    let protected_count = snapshot
        .artifacts
        .iter()
        .filter(|artifact| is_protected_file(artifact))
        .count();
    let actionable_and_active = counts.0.saturating_sub(protected_count);

    egui::ScrollArea::vertical()
        .id_salt("code-artifacts-filters-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            ui.label(
                egui::RichText::new("CYCLE DE VIE")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(2.0);

            let (all_label, all_count) = if prefs.hide_protected && prefs.zone_filter.is_none() {
                (
                    "Actifs & code",
                    format!("{actionable_and_active}/{}", counts.0),
                )
            } else {
                ("Tous les éléments", counts.0.to_string())
            };
            if filter_nav_row(
                ui,
                all_label,
                &all_count,
                state.filter_category == CodeArtifactCategoryFilter::All
                    && !prefs.only_unused_on_timeline,
                None,
            )
            .clicked()
            {
                state.filter_category = CodeArtifactCategoryFilter::All;
                prefs.only_unused_on_timeline = false;
            }
            if filter_nav_row(
                ui,
                "Sur timeline",
                &counts.4.to_string(),
                state.filter_category == CodeArtifactCategoryFilter::ActiveTimeline,
                (counts.4 > 0).then(CLIP_VIDEO_HEAD),
            )
            .clicked()
            {
                state.filter_category = CodeArtifactCategoryFilter::ActiveTimeline;
                prefs.only_unused_on_timeline = false;
            }
            if filter_nav_row(
                ui,
                "Hors timeline",
                &unused_count.to_string(),
                prefs.only_unused_on_timeline,
                (unused_count > 0 && prefs.only_unused_on_timeline).then(WARNING),
            )
            .clicked()
            {
                state.filter_category = CodeArtifactCategoryFilter::All;
                prefs.only_unused_on_timeline = true;
                prefs.hide_protected = false;
            }
            if filter_nav_row(
                ui,
                "Code de fabrication",
                &counts.1.to_string(),
                state.filter_category == CodeArtifactCategoryFilter::Code,
                (counts.1 > 0).then(CLIP_IMAGE_HEAD),
            )
            .clicked()
            {
                state.filter_category = CodeArtifactCategoryFilter::Code;
                prefs.only_unused_on_timeline = false;
            }
            if filter_nav_row(
                ui,
                "Temporaires",
                &counts.2.to_string(),
                state.filter_category == CodeArtifactCategoryFilter::PurgeableTemp,
                (counts.2 > 0).then(ACCENT),
            )
            .clicked()
            {
                state.filter_category = CodeArtifactCategoryFilter::PurgeableTemp;
                prefs.only_unused_on_timeline = false;
            }
            if filter_nav_row(
                ui,
                "Orphelins",
                &counts.3.to_string(),
                state.filter_category == CodeArtifactCategoryFilter::Orphans,
                (counts.3 > 0).then(ACCENT),
            )
            .clicked()
            {
                state.filter_category = CodeArtifactCategoryFilter::Orphans;
                prefs.only_unused_on_timeline = false;
            }

            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("TYPE D’ÉLÉMENT")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(2.0);
            for (idx, kind) in ArtifactKindFilter::ALL.into_iter().enumerate() {
                let count = kinds[idx];
                if idx > 0 && count == 0 && prefs.kind_filter != kind {
                    continue;
                }
                if filter_nav_row(
                    ui,
                    kind.label(),
                    &count.to_string(),
                    prefs.kind_filter == kind,
                    None,
                )
                .clicked()
                {
                    prefs.kind_filter = kind;
                }
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(6.0);

            ui.checkbox(
                &mut prefs.hide_protected,
                format!("Masquer les protégés ({protected_count})"),
            )
            .on_hover_text(
                "Cache les fichiers protégés non référencés sur la timeline pour se concentrer sur le code et les éléments actionnables.",
            );

            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("RÔLE CRÉATIF")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(2.0);
            egui::ComboBox::from_id_salt("code-artifact-role-filter")
                .width(ui.available_width().max(120.0))
                .selected_text(
                    state
                        .filter_role
                        .map(ArtifactCreativeRole::label)
                        .unwrap_or("Tous les rôles"),
                )
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut state.filter_role, None, "Tous les rôles");
                    for role in ArtifactCreativeRole::ALL {
                        ui.selectable_value(&mut state.filter_role, Some(role), role.label());
                    }
                });

            ui.add_space(12.0);
            ui.label(
                egui::RichText::new(
                    "Sources : Médias · Runners : Scripts agents. Cliquez sur une zone à droite pour filtrer.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
        });
}

fn render_artifact_list(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &mut StudioWorkspace,
    prefs: &mut ViewPreferences,
    ctx: &egui::Context,
) {
    let total_project_bytes = state
        .scan_snapshot
        .as_ref()
        .map_or(0, |snap| snap.metrics.total_project_bytes);
    let effective_hide_protected = prefs.hide_protected
        && state.filter_category == CodeArtifactCategoryFilter::All
        && !prefs.only_unused_on_timeline
        && prefs.zone_filter.is_none();
    let visible = filtered_and_sorted_artifacts(
        state,
        prefs.sort_order,
        effective_hide_protected,
        prefs.zone_filter,
        prefs.kind_filter,
        prefs.only_unused_on_timeline,
    );
    let visible_bytes: u64 = visible.iter().map(|item| item.size_bytes).sum();
    let (hidden_protected_count, hidden_protected_bytes) = if effective_hide_protected {
        let all_without_hide = filtered_and_sorted_artifacts(
            state,
            prefs.sort_order,
            false,
            prefs.zone_filter,
            prefs.kind_filter,
            prefs.only_unused_on_timeline,
        );
        let hidden_count = all_without_hide.len().saturating_sub(visible.len());
        let hidden_bytes = all_without_hide
            .iter()
            .map(|item| item.size_bytes)
            .sum::<u64>()
            .saturating_sub(visible_bytes);
        (hidden_count, hidden_bytes)
    } else {
        (0, 0)
    };

    ui.horizontal(|ui| {
        let scope_title = if let Some(zone) = prefs.zone_filter {
            format!(
                "{} · {} ({})",
                zone.label().to_uppercase(),
                visible.len(),
                format_bytes(visible_bytes)
            )
        } else if prefs.only_unused_on_timeline {
            format!(
                "HORS TIMELINE · {} ({})",
                visible.len(),
                format_bytes(visible_bytes)
            )
        } else {
            format!(
                "INVENTAIRE · {} ({})",
                visible.len(),
                format_bytes(visible_bytes)
            )
        };
        ui.label(
            egui::RichText::new(scope_title)
                .size(11.0)
                .strong()
                .color(TEXT_MUTED()),
        );

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let purgeable_paths = purgeable_artifact_paths(state);
            if purgeable_paths.is_empty() {
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                    .inner_margin(egui::Margin::symmetric(8, 3))
                    .show(ui, |ui| {
                        ui.label(
                            egui::RichText::new("● Stockage propre")
                                .small()
                                .color(TEXT_MUTED()),
                        );
                    });
            } else {
                let purgeable_bytes = state
                    .scan_snapshot
                    .as_ref()
                    .map_or(0, |snap| snap.metrics.total_purgeable_bytes);
                let ready = can_execute_purge(state, workspace);
                let button = ui.add_enabled(
                    ready,
                    egui::Button::new(format!(
                        "Purger {} temporaire(s) · {}",
                        purgeable_paths.len(),
                        format_bytes(purgeable_bytes)
                    ))
                    .fill(STATUS_ACCENT_BG())
                    .stroke(egui::Stroke::new(1.0, ACCENT())),
                );
                if button.clicked() {
                    state.pending_delete_paths = purgeable_paths;
                }
            }
        });
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let has_query = !state.search_query.is_empty();
        let sort_width = 114.0;
        let clear_width = if has_query { 24.0 } else { 0.0 };
        let search_width = (ui.available_width() - sort_width - clear_width - 12.0).max(100.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .hint_text("Rechercher un fichier, chemin, zone ou rôle")
                .desired_width(search_width),
        );
        if has_query
            && ui
                .small_button("×")
                .on_hover_text("Effacer la recherche")
                .clicked()
        {
            state.search_query.clear();
        }
        egui::ComboBox::from_id_salt("code-artifact-sort-order")
            .width(sort_width)
            .selected_text(prefs.sort_order.short_label())
            .show_ui(ui, |ui| {
                for order in ArtifactSortOrder::ALL {
                    ui.selectable_value(&mut prefs.sort_order, order, order.label());
                }
            });
    });

    let has_active_filters = prefs.zone_filter.is_some()
        || prefs.kind_filter != ArtifactKindFilter::All
        || prefs.only_unused_on_timeline
        || state.filter_category != CodeArtifactCategoryFilter::All
        || state.filter_role.is_some()
        || prefs.hide_protected;
    if has_active_filters {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 4.0);
            if let Some(zone) = prefs.zone_filter
                && ui
                    .small_button(format!("Zone : {} ×", zone.short_label()))
                    .clicked()
            {
                prefs.zone_filter = None;
            }
            if prefs.only_unused_on_timeline
                && ui.small_button("Hors timeline ×").clicked()
            {
                prefs.only_unused_on_timeline = false;
            }
            if state.filter_category != CodeArtifactCategoryFilter::All {
                let label = match state.filter_category {
                    CodeArtifactCategoryFilter::All => "",
                    CodeArtifactCategoryFilter::Code => "Code",
                    CodeArtifactCategoryFilter::PurgeableTemp => "Temporaires",
                    CodeArtifactCategoryFilter::Orphans => "Orphelins",
                    CodeArtifactCategoryFilter::ActiveTimeline => "Sur timeline",
                };
                if ui.small_button(format!("Statut : {label} ×")).clicked() {
                    state.filter_category = CodeArtifactCategoryFilter::All;
                }
            }
            if prefs.kind_filter != ArtifactKindFilter::All
                && ui
                    .small_button(format!("Type : {} ×", prefs.kind_filter.label()))
                    .clicked()
            {
                prefs.kind_filter = ArtifactKindFilter::All;
            }
            if let Some(role) = state.filter_role
                && ui
                    .small_button(format!("Rôle : {} ×", role.label()))
                    .clicked()
            {
                state.filter_role = None;
            }
            if prefs.hide_protected
                && ui.small_button("Protégés masqués ×").clicked()
            {
                prefs.hide_protected = false;
            }
            if ui
                .small_button(egui::RichText::new("Tout réinitialiser").color(TEXT_MUTED()))
                .clicked()
            {
                prefs.zone_filter = None;
                prefs.kind_filter = ArtifactKindFilter::All;
                prefs.hide_protected = false;
                prefs.only_unused_on_timeline = false;
                state.filter_category = CodeArtifactCategoryFilter::All;
                state.filter_role = None;
                state.search_query.clear();
            }
        });
    }

    ui.add_space(6.0);

    if visible.is_empty() && hidden_protected_count == 0 {
        ui.label(
            egui::RichText::new("Aucun artefact ne correspond aux filtres actifs.")
                .color(TEXT_MUTED()),
        );
        return;
    }

    egui::ScrollArea::vertical()
        .id_salt("code-artifacts-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for artifact in visible {
                let selected = state.selected_artifact_id.as_deref() == Some(artifact.id.as_str());
                let response =
                    paint_artifact_list_row(ui, &artifact, selected, total_project_bytes);
                if response.clicked() {
                    state.selected_artifact_id = Some(artifact.id.clone());
                    state.preview_path = None;
                    state.preview_contents = None;
                    if prefs.show_timeline
                        && let Some(usage) = artifact.timeline_usages.first()
                    {
                        focus_timeline_usage(workspace, usage, &artifact.timeline_usages, ctx);
                    }
                }
            }

            if hidden_protected_count > 0 {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                    .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{hidden_protected_count} élément(s) protégé(s) masqué(s) ({})",
                                    format_bytes(hidden_protected_bytes)
                                ))
                                .small()
                                .color(TEXT_MUTED()),
                            );
                            if ui.small_button("Tout afficher").clicked() {
                                prefs.hide_protected = false;
                            }
                        });
                    });
            }
        });
}

fn paint_artifact_list_row(
    ui: &mut egui::Ui,
    artifact: &ScannedProjectArtifact,
    selected: bool,
    total_project_bytes: u64,
) -> egui::Response {
    let width = ui.available_width().max(180.0);
    let height = 48.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let painter = ui.painter();

    let zone = classify_storage_zone(artifact);
    let zone_color = zone.color();
    let status_clr = status_color(artifact);
    let (kind_tag, kind_color) = artifact_kind_badge(artifact);

    let bg = if selected {
        STATUS_ACCENT_BG()
    } else if response.hovered() {
        HOVER()
    } else {
        PANEL_RAISED().gamma_multiply(0.55)
    };
    painter.rect_filled(rect, egui::CornerRadius::same(RADIUS_CONTROL), bg);
    if selected {
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CONTROL),
            egui::Stroke::new(1.0, ACCENT().gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
        let stripe = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + 5.0),
            egui::pos2(rect.left() + 3.0, rect.bottom() - 5.0),
        );
        painter.rect_filled(stripe, egui::CornerRadius::same(2), ACCENT());
    }

    // Compact kind pill on top-left
    let pill_w = 36.0;
    let pill_h = 16.0;
    let pill_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 10.0, rect.top() + 7.0),
        egui::vec2(pill_w, pill_h),
    );
    painter.rect_filled(
        pill_rect,
        egui::CornerRadius::same(3),
        kind_color.gamma_multiply(0.18),
    );
    painter.rect_stroke(
        pill_rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, kind_color.gamma_multiply(0.45)),
        egui::StrokeKind::Inside,
    );
    let tag_galley = painter.layout_no_wrap(kind_tag.to_owned(), bold_font(ui.ctx(), 9.0), kind_color);
    painter.galley(
        egui::pos2(
            pill_rect.center().x - tag_galley.size().x / 2.0,
            pill_rect.center().y - tag_galley.size().y / 2.0,
        ),
        tag_galley,
        kind_color,
    );

    // Right-aligned size + percentage
    let share = if total_project_bytes > 0 {
        (artifact.size_bytes as f32 / total_project_bytes as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let size_text = format_bytes(artifact.size_bytes);
    let size_galley =
        painter.layout_no_wrap(size_text, bold_font(ui.ctx(), 12.0), TEXT());
    let size_x = (rect.right() - 10.0 - size_galley.size().x).max(pill_rect.right() + 30.0);
    painter.galley(
        egui::pos2(size_x, rect.top() + 7.0),
        size_galley,
        TEXT(),
    );

    // Filename truncated cleanly between badge and size
    let name_x = pill_rect.right() + 8.0;
    let max_name_w = (size_x - name_x - 10.0).max(24.0);
    let name_galley = truncate_single_line(
        painter,
        &artifact.file_name,
        bold_font(ui.ctx(), 12.5),
        TEXT(),
        max_name_w,
    );
    painter.galley(egui::pos2(name_x, rect.top() + 7.0), name_galley, TEXT());

    // Bottom right proportional weight bar (56 px)
    let bar_w = 56.0;
    let bar_h = 4.0;
    let bar_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - 10.0 - bar_w, rect.bottom() - 13.0),
        egui::vec2(bar_w, bar_h),
    );
    painter.rect_filled(bar_rect, egui::CornerRadius::same(2), PANEL());
    if artifact.size_bytes > 0 {
        let fill_w = (bar_w * share).clamp(2.0, bar_w);
        let fill_rect = egui::Rect::from_min_size(bar_rect.min, egui::vec2(fill_w, bar_h));
        painter.rect_filled(fill_rect, egui::CornerRadius::same(2), zone_color);
    }

    // Bottom left: status + clip count + zone + relative path
    let status_text = if !artifact.timeline_usages.is_empty() {
        format!(
            "{} ({} clip(s))",
            artifact.status.label(),
            artifact.timeline_usages.len()
        )
    } else {
        artifact.status.label().to_owned()
    };
    let max_status_w = (bar_rect.left() - rect.left() - 20.0).max(24.0);
    let status_galley = truncate_single_line(
        painter,
        &status_text,
        ui_font(ui.ctx(), 10.5),
        status_clr,
        max_status_w,
    );
    let status_pos = egui::pos2(rect.left() + 10.0, rect.bottom() - 18.0);
    let meta_x = status_pos.x + status_galley.size().x + 6.0;
    painter.galley(status_pos, status_galley, status_clr);

    let max_meta_w = (bar_rect.left() - meta_x - 10.0).max(0.0);
    if max_meta_w > 24.0 {
        let meta_text = format!("· {} · {}", zone.short_label(), artifact.relative_project_path);
        let meta_galley = truncate_single_line(
            painter,
            &meta_text,
            ui_font(ui.ctx(), 10.5),
            TEXT_MUTED(),
            max_meta_w,
        );
        painter.galley(egui::pos2(meta_x, rect.bottom() - 18.0), meta_galley, TEXT_MUTED());
    }

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{}\nZone : {} · Rôle : {}",
            artifact.relative_project_path,
            zone.label(),
            artifact.creative_role.label()
        ))
}

fn render_inspector(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &mut StudioWorkspace,
    prefs: &mut ViewPreferences,
    project_title: &str,
    ctx: &egui::Context,
) {
    let selected = state
        .scan_snapshot
        .as_ref()
        .and_then(|snapshot| {
            snapshot.artifacts.iter().find(|artifact| {
                state.selected_artifact_id.as_deref() == Some(artifact.id.as_str())
            })
        })
        .cloned();

    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(if selected.is_some() {
                "INSPECTEUR & ACTIONS"
            } else {
                "SANTÉ & MAINTENANCE"
            })
            .size(11.0)
            .strong()
            .color(TEXT_MUTED()),
        );
        if selected.is_some() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("< Vue globale").clicked() {
                    state.selected_artifact_id = None;
                    state.preview_path = None;
                    state.preview_contents = None;
                }
            });
        }
    });

    let Some(artifact) = selected else {
        render_storage_health_overview(ui, state, workspace, prefs);
        return;
    };

    egui::ScrollArea::vertical()
        .id_salt("code-artifact-inspector-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let zone = classify_storage_zone(&artifact);
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(&artifact.file_name)
                    .size(15.0)
                    .strong()
                    .color(TEXT()),
            );
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    egui::RichText::new(artifact.status.label())
                        .small()
                        .strong()
                        .color(status_color(&artifact)),
                );
                ui.small(
                    egui::RichText::new(format!(
                        "· {} · {}",
                        zone.label(),
                        artifact.creative_role.label()
                    ))
                    .color(TEXT_MUTED()),
                );
            });
            ui.small(
                egui::RichText::new(&artifact.relative_project_path).color(TEXT_MUTED()),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui
                    .small_button("Ouvrir dans l’Explorateur")
                    .on_hover_text("Révèle cet élément dans l’Explorateur de fichiers local")
                    .clicked()
                {
                    match reveal_in_explorer(&artifact.absolute_path) {
                        Ok(()) => {
                            state.notice = Some(format!(
                                "Ouvert dans l’Explorateur : {}",
                                artifact.file_name
                            ));
                        }
                        Err(error) => {
                            state.error = Some(error);
                        }
                    }
                }
                if ui
                    .small_button("Copier chemin relatif")
                    .on_hover_text("Copie le chemin relatif pour la CLI ou un agent")
                    .clicked()
                {
                    ctx.copy_text(artifact.relative_project_path.clone());
                    state.notice = Some(format!(
                        "Chemin copié : {}",
                        artifact.relative_project_path
                    ));
                }
            });

            ui.separator();
            egui::Grid::new("code-artifact-inspector-meta")
                .num_columns(2)
                .spacing([8.0, 4.0])
                .show(ui, |ui| {
                    ui.label(egui::RichText::new("Type").small().color(TEXT_MUTED()));
                    ui.label(format!(
                        "{}{}",
                        if artifact.is_code {
                            "Code / "
                        } else if artifact.is_directory {
                            "Dossier · "
                        } else {
                            ""
                        },
                        artifact.extension
                    ));
                    ui.end_row();

                    ui.label(egui::RichText::new("Taille").small().color(TEXT_MUTED()));
                    ui.label(format_inspector_size(artifact.size_bytes));
                    ui.end_row();

                    ui.label(egui::RichText::new("Modifié").small().color(TEXT_MUTED()));
                    ui.label(format_unix_ms(artifact.modified_ms));
                    ui.end_row();

                    if let Some(sha) = &artifact.sha256 {
                        ui.label(egui::RichText::new("SHA-256").small().color(TEXT_MUTED()));
                        let short_sha = if sha.len() > 16 {
                            format!("{}…", &sha[..16])
                        } else {
                            sha.clone()
                        };
                        if ui
                            .small_button(short_sha)
                            .on_hover_text(format!("{sha}\nCliquer pour copier"))
                            .clicked()
                        {
                            ctx.copy_text(sha.clone());
                            state.notice = Some("Empreinte SHA-256 copiée.".to_owned());
                        }
                        ui.end_row();
                    }
                });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Rôle").small().color(TEXT_MUTED()));
                let mut selected_role = artifact.creative_role;
                egui::ComboBox::from_id_salt("code-artifact-role")
                    .selected_text(artifact.creative_role.label())
                    .show_ui(ui, |ui| {
                        for role in ArtifactCreativeRole::ALL {
                            ui.selectable_value(&mut selected_role, role, role.label());
                        }
                    });
                if selected_role != artifact.creative_role {
                    start_classification(state, workspace, &artifact, selected_role, project_title);
                }
            });

            if !artifact.timeline_usages.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    egui::RichText::new(format!(
                        "UTILISATION SUR LA TIMELINE ({})",
                        artifact.timeline_usages.len()
                    ))
                    .size(10.5)
                    .strong()
                    .color(CLIP_VIDEO_HEAD()),
                );
                ui.add_space(2.0);
                egui::ScrollArea::vertical()
                    .id_salt("code-artifact-timeline-usages")
                    .max_height(130.0)
                    .show(ui, |ui| {
                        for usage in &artifact.timeline_usages {
                            let label = format!(
                                "{} · {} · {}",
                                usage.chronology_name,
                                usage.track_name,
                                format_timecode(usage.time_us)
                            );
                            if ui.small_button(label).clicked() {
                                prefs.show_timeline = true;
                                focus_timeline_usage(
                                    workspace,
                                    usage,
                                    &artifact.timeline_usages,
                                    ctx,
                                );
                            }
                        }
                    });
            }

            if let Some(reason) = &artifact.purge_block_reason {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(PANEL_RAISED())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                    .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new(reason).small().color(WARNING()));
                    });
            }

            if let Some(source_path) = &artifact.produced_by_code {
                ui.add_space(6.0);
                ui.label(egui::RichText::new("PRODUIT PAR").size(10.5).strong());
                let linked_id = state.scan_snapshot.as_ref().and_then(|snap| {
                    snap.artifacts
                        .iter()
                        .find(|item| &item.absolute_path == source_path)
                        .map(|item| (item.id.clone(), item.relative_project_path.clone()))
                });
                if let Some((id, rel)) = linked_id {
                    if ui.small_button(rel).clicked() {
                        state.selected_artifact_id = Some(id);
                        state.preview_path = None;
                        state.preview_contents = None;
                    }
                } else {
                    ui.small(source_path.to_string_lossy().into_owned());
                }
            }

            if !artifact.generated_outputs.is_empty() {
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!(
                        "SORTIES ASSOCIÉES ({})",
                        artifact.generated_outputs.len()
                    ))
                    .size(10.5)
                    .strong(),
                );
                for output in &artifact.generated_outputs {
                    let linked_id = state.scan_snapshot.as_ref().and_then(|snap| {
                        snap.artifacts
                            .iter()
                            .find(|item| &item.absolute_path == output)
                            .map(|item| (item.id.clone(), item.relative_project_path.clone()))
                    });
                    if let Some((id, rel)) = linked_id {
                        if ui.small_button(rel).clicked() {
                            state.selected_artifact_id = Some(id);
                            state.preview_path = None;
                            state.preview_contents = None;
                        }
                    } else {
                        ui.small(output.to_string_lossy().into_owned());
                    }
                }
            }

            if artifact.is_code {
                render_source_preview(ui, state, &artifact);
            }

            let can_purge = can_execute_purge(state, workspace);
            if artifact.purgeable {
                ui.add_space(10.0);
                let label = format!(
                    "Supprimer définitivement · libère {}",
                    format_bytes(artifact.size_bytes)
                );
                if ui
                    .add_enabled(can_purge, egui::Button::new(label))
                    .clicked()
                {
                    state.pending_delete_paths = vec![artifact.relative_project_path.clone()];
                }
            } else if artifact.is_code && !artifact.generated_outputs.is_empty() {
                let purgeable_outputs = state
                    .scan_snapshot
                    .as_ref()
                    .map(|snapshot| {
                        snapshot
                            .artifacts
                            .iter()
                            .filter(|item| {
                                item.purgeable
                                    && artifact.generated_outputs.contains(&item.absolute_path)
                            })
                            .map(|item| item.relative_project_path.clone())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                if !purgeable_outputs.is_empty() {
                    ui.add_space(10.0);
                    if ui
                        .add_enabled(
                            can_purge,
                            egui::Button::new(format!(
                                "Purger {} sortie(s) temporaire(s) liée(s)",
                                purgeable_outputs.len()
                            )),
                        )
                        .clicked()
                    {
                        state.pending_delete_paths = purgeable_outputs;
                    }
                }
            }
        });
}

fn render_storage_health_overview(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &StudioWorkspace,
    prefs: &mut ViewPreferences,
) {
    let Some(snapshot) = state.scan_snapshot.clone() else {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("Sélectionnez un élément pour afficher son cycle de vie.")
                .color(TEXT_MUTED()),
        );
        return;
    };

    let zones = zone_totals(&snapshot.artifacts);
    let total_bytes = snapshot.metrics.total_project_bytes;
    let total_f32 = total_bytes.max(1) as f32;
    let active_bytes = snapshot.metrics.active_timeline_bytes;
    let purgeable_bytes = snapshot.metrics.total_purgeable_bytes;
    let (heavy_unused_count, heavy_unused_bytes) = heavy_unused_summary(&snapshot.artifacts);

    egui::ScrollArea::vertical()
        .id_salt("code-artifact-health-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(format_bytes(total_bytes))
                        .size(20.0)
                        .strong()
                        .color(TEXT()),
                );
                ui.label(
                    egui::RichText::new(format!("· {} éléments", snapshot.artifacts.len()))
                        .small()
                        .color(TEXT_MUTED()),
                );
            });

            ui.add_space(6.0);
            let kpi_gap = 6.0;
            let kpi_w = ((ui.available_width() - kpi_gap) / 2.0).max(90.0);
            let active_kpi_label = if snapshot.timeline_verified {
                format_bytes(active_bytes)
            } else {
                "Calcul…".to_owned()
            };
            let purgeable_kpi_label = format_bytes(purgeable_bytes);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = kpi_gap;
                paint_kpi_card(
                    ui,
                    kpi_w,
                    "Sur timeline",
                    &active_kpi_label,
                    if active_bytes > 0 {
                        CLIP_VIDEO_HEAD()
                    } else {
                        TEXT_MUTED()
                    },
                );
                paint_kpi_card(
                    ui,
                    kpi_w,
                    "Libérable",
                    &purgeable_kpi_label,
                    if purgeable_bytes > 0 {
                        ACCENT()
                    } else {
                        TEXT_MUTED()
                    },
                );
            });

            ui.add_space(8.0);
            let (bar_rect, _) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(bar_rect, egui::CornerRadius::same(5), PANEL_RAISED());
            let mut cursor_x = bar_rect.left();
            for (zone, _count, bytes) in zones {
                if bytes == 0 {
                    continue;
                }
                let seg_w = ((bytes as f32 / total_f32) * bar_rect.width()).max(3.0);
                let right = (cursor_x + seg_w).min(bar_rect.right());
                if right > cursor_x {
                    let seg = egui::Rect::from_min_max(
                        egui::pos2(cursor_x, bar_rect.top()),
                        egui::pos2(right, bar_rect.bottom()),
                    );
                    painter.rect_filled(seg, egui::CornerRadius::same(2), zone.color());
                    cursor_x = right;
                }
            }

            ui.add_space(10.0);
            ui.label(
                egui::RichText::new("RÉPARTITION PAR ZONE")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(4.0);
            for (zone, count, bytes) in zones {
                let pct = if total_bytes > 0 {
                    (bytes as f64 / total_bytes as f64 * 100.0).round() as u64
                } else {
                    0
                };
                let selected = prefs.zone_filter == Some(zone);
                if paint_zone_breakdown_row(ui, zone, count, bytes, pct, selected).clicked() {
                    prefs.zone_filter = if selected { None } else { Some(zone) };
                    prefs.only_unused_on_timeline = false;
                    state.filter_category = CodeArtifactCategoryFilter::All;
                }
            }

            let mut heaviest = snapshot.artifacts.clone();
            heaviest.sort_by(|left, right| right.size_bytes.cmp(&left.size_bytes));
            heaviest.truncate(5);
            if !heaviest.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    egui::RichText::new("PLUS VOLUMINEUX")
                        .size(10.5)
                        .strong()
                        .color(TEXT_MUTED()),
                );
                ui.add_space(4.0);
                for artifact in heaviest {
                    if paint_heaviest_row(ui, &artifact, total_bytes).clicked() {
                        state.selected_artifact_id = Some(artifact.id);
                        state.preview_path = None;
                        state.preview_contents = None;
                    }
                }
            }

            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("MAINTENANCE & NETTOYAGE")
                    .size(10.5)
                    .strong()
                    .color(TEXT_MUTED()),
            );
            ui.add_space(4.0);
            render_maintenance_card(
                ui,
                state,
                workspace,
                prefs,
                &snapshot,
                purgeable_bytes,
                heavy_unused_count,
                heavy_unused_bytes,
            );
        });
}

#[allow(clippy::too_many_arguments)]
fn render_maintenance_card(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &StudioWorkspace,
    prefs: &mut ViewPreferences,
    snapshot: &crate::editing_studio::ProjectCodeArtifactsSnapshot,
    purgeable_bytes: u64,
    heavy_unused_count: usize,
    heavy_unused_bytes: u64,
) {
    let ready = can_execute_purge(state, workspace);
    let purgeable_paths = purgeable_artifact_paths(state);
    let orphan_paths: Vec<String> = snapshot
        .artifacts
        .iter()
        .filter(|artifact| {
            artifact.purgeable
                && matches!(
                    artifact.status,
                    ArtifactLifecycleStatus::OrphanUnreferenced
                )
        })
        .map(|artifact| artifact.relative_project_path.clone())
        .collect();

    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(egui::Margin::symmetric(10, 9))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;

            let (safety_text, safety_color) = if ready {
                ("● Garde-fous vérifiés · nettoyage autorisé", ACCENT())
            } else if workspace.composition.dirty || workspace.composition.saving {
                ("● Enregistrez la timeline avant toute purge", WARNING())
            } else if workspace.composition_render.running()
                || !snapshot.render_lock_files.is_empty()
            {
                ("● Rendu actif · purge suspendue", WARNING())
            } else {
                ("● Vérification requise avant purge", WARNING())
            };
            ui.label(egui::RichText::new(safety_text).small().color(safety_color));

            if !purgeable_paths.is_empty() {
                let total_purgeable_count = purgeable_paths.len();
                let label = format!(
                    "Nettoyer {total_purgeable_count} temporaire(s) · {}",
                    format_bytes(purgeable_bytes)
                );
                if ui
                    .add_enabled(
                        ready,
                        egui::Button::new(label)
                            .fill(STATUS_ACCENT_BG())
                            .stroke(egui::Stroke::new(1.0, ACCENT())),
                    )
                    .on_hover_text(
                        "Ouvre la liste détaillée des fichiers temporaires/orphelins à confirmer avant suppression.",
                    )
                    .clicked()
                {
                    state.pending_delete_paths = purgeable_paths;
                }
                if !orphan_paths.is_empty() && orphan_paths.len() < total_purgeable_count {
                    let orphan_bytes = snapshot.metrics.purgeable_orphan_bytes;
                    if ui
                        .add_enabled(
                            ready,
                            egui::Button::new(format!(
                                "Purger uniquement {} orphelin(s) · {}",
                                orphan_paths.len(),
                                format_bytes(orphan_bytes)
                            )),
                        )
                        .clicked()
                    {
                        state.pending_delete_paths = orphan_paths;
                    }
                }
            } else {
                ui.label(
                    egui::RichText::new(
                        "Temporaires & caches automatiques : 0 o (propre). Les sources, générations, recettes de code et médias sur timeline restent protégés.",
                    )
                    .small()
                    .color(TEXT_MUTED()),
                );
            }

            ui.separator();

            if heavy_unused_count > 0 {
                ui.label(
                    egui::RichText::new(format!(
                        "Allègement manuel : {heavy_unused_count} élément(s) >= 1 Mo hors timeline ({})",
                        format_bytes(heavy_unused_bytes)
                    ))
                    .small()
                    .color(TEXT()),
                );
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .small_button("Auditer hors timeline")
                        .on_hover_text(
                            "Affiche tous les éléments non utilisés sur la timeline, du plus lourd au plus léger, pour les inspecter ou les ouvrir dans l’Explorateur.",
                        )
                        .clicked()
                    {
                        prefs.only_unused_on_timeline = true;
                        prefs.hide_protected = false;
                        prefs.zone_filter = None;
                        prefs.kind_filter = ArtifactKindFilter::All;
                        prefs.sort_order = ArtifactSortOrder::SizeDesc;
                        state.filter_category = CodeArtifactCategoryFilter::All;
                        state.filter_role = None;
                    }
                    if ui
                        .small_button("Vérifier le disque")
                        .on_hover_text("Relance immédiatement un inventaire complet du projet")
                        .clicked()
                    {
                        state.last_scan_instant = None;
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        egui::RichText::new("Aucun gros élément hors timeline.")
                            .small()
                            .color(TEXT_MUTED()),
                    );
                    if ui
                        .small_button("Vérifier le disque")
                        .on_hover_text("Relance immédiatement un inventaire complet du projet")
                        .clicked()
                    {
                        state.last_scan_instant = None;
                    }
                });
            }
        });
}

fn paint_kpi_card(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    value: &str,
    value_color: egui::Color32,
) {
    let height = 44.0;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, egui::CornerRadius::same(RADIUS_CONTROL), PANEL_RAISED());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(RADIUS_CONTROL),
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    let lbl = painter.layout_no_wrap(label.to_owned(), ui_font(ui.ctx(), 10.5), TEXT_MUTED());
    let val = painter.layout_no_wrap(value.to_owned(), bold_font(ui.ctx(), 13.5), value_color);
    painter.galley(egui::pos2(rect.left() + 9.0, rect.top() + 6.0), lbl, TEXT_MUTED());
    painter.galley(egui::pos2(rect.left() + 9.0, rect.bottom() - 20.0), val, value_color);
}

fn paint_zone_breakdown_row(
    ui: &mut egui::Ui,
    zone: ArtifactStorageZone,
    count: usize,
    bytes: u64,
    pct: u64,
    selected: bool,
) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let height = 26.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let painter = ui.painter();

    let bg = if selected {
        STATUS_ACCENT_BG()
    } else if response.hovered() {
        HOVER()
    } else {
        egui::Color32::TRANSPARENT
    };
    painter.rect_filled(rect, egui::CornerRadius::same(RADIUS_CONTROL), bg);
    if selected {
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(RADIUS_CONTROL),
            egui::Stroke::new(1.0, ACCENT().gamma_multiply(0.55)),
            egui::StrokeKind::Inside,
        );
    }

    let dot_color = if bytes > 0 { zone.color() } else { TEXT_MUTED() };
    let dot_center = egui::pos2(rect.left() + 11.0, rect.center().y);
    painter.circle_filled(dot_center, 3.5, dot_color);

    let right_text = format!("{} · {pct}%", format_bytes(bytes));
    let right_color = if bytes > 0 { TEXT() } else { TEXT_MUTED() };
    let right_galley =
        painter.layout_no_wrap(right_text, ui_font(ui.ctx(), 11.0), right_color);
    let right_x = (rect.right() - 8.0 - right_galley.size().x).max(rect.left() + 24.0);

    let left_text = format!("{} ({count})", zone.label());
    let left_color = if selected || bytes > 0 {
        TEXT()
    } else {
        TEXT_MUTED()
    };
    let max_left_w = (right_x - (rect.left() + 22.0) - 8.0).max(20.0);
    let left_galley = truncate_single_line(
        painter,
        &left_text,
        ui_font(ui.ctx(), 11.5),
        left_color,
        max_left_w,
    );
    painter.galley(
        egui::pos2(rect.left() + 21.0, rect.center().y - left_galley.size().y / 2.0),
        left_galley,
        left_color,
    );
    painter.galley(
        egui::pos2(right_x, rect.center().y - right_galley.size().y / 2.0),
        right_galley,
        right_color,
    );

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text("Cliquer pour filtrer l’inventaire sur cette zone")
}

fn paint_heaviest_row(
    ui: &mut egui::Ui,
    artifact: &ScannedProjectArtifact,
    total_bytes: u64,
) -> egui::Response {
    let width = ui.available_width().max(120.0);
    let height = 30.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    let painter = ui.painter();

    let zone = classify_storage_zone(artifact);
    let (kind_tag, kind_color) = artifact_kind_badge(artifact);
    let bg = if response.hovered() {
        HOVER()
    } else {
        PANEL_RAISED().gamma_multiply(0.55)
    };
    painter.rect_filled(rect, egui::CornerRadius::same(RADIUS_CONTROL), bg);

    // Subtle bottom proportion line
    if total_bytes > 0 && artifact.size_bytes > 0 {
        let share = (artifact.size_bytes as f32 / total_bytes as f32).clamp(0.0, 1.0);
        let bar_w = ((rect.width() - 12.0) * share).max(3.0);
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 6.0, rect.bottom() - 3.0),
            egui::vec2(bar_w, 2.0),
        );
        painter.rect_filled(bar, egui::CornerRadius::same(1), zone.color().gamma_multiply(0.75));
    }

    let badge_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.top() + 6.0),
        egui::vec2(34.0, 15.0),
    );
    painter.rect_filled(
        badge_rect,
        egui::CornerRadius::same(3),
        kind_color.gamma_multiply(0.18),
    );
    let tag_galley = painter.layout_no_wrap(kind_tag.to_owned(), bold_font(ui.ctx(), 8.5), kind_color);
    painter.galley(
        egui::pos2(
            badge_rect.center().x - tag_galley.size().x / 2.0,
            badge_rect.center().y - tag_galley.size().y / 2.0,
        ),
        tag_galley,
        kind_color,
    );

    let size_galley = painter.layout_no_wrap(
        format_bytes(artifact.size_bytes),
        bold_font(ui.ctx(), 11.0),
        TEXT(),
    );
    let size_x = (rect.right() - 8.0 - size_galley.size().x).max(badge_rect.right() + 24.0);
    painter.galley(
        egui::pos2(size_x, rect.top() + 7.0),
        size_galley,
        TEXT(),
    );

    let name_x = badge_rect.right() + 6.0;
    let max_name_w = (size_x - name_x - 8.0).max(20.0);
    let name_galley = truncate_single_line(
        painter,
        &artifact.file_name,
        ui_font(ui.ctx(), 11.5),
        TEXT(),
        max_name_w,
    );
    painter.galley(egui::pos2(name_x, rect.top() + 7.0), name_galley, TEXT());

    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!(
            "{}\n{} · {}",
            artifact.relative_project_path,
            zone.label(),
            artifact.status.label()
        ))
}

#[cfg(any(windows, test))]
fn strip_windows_verbatim_prefix(raw: &str) -> String {
    if let Some(rest) = raw
        .strip_prefix(r"\\?\UNC\")
        .or_else(|| raw.strip_prefix(r"\\?\unc\"))
    {
        format!(r"\\{rest}")
    } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        raw.to_owned()
    }
}

fn reveal_in_explorer(path: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|error| format!("Élément introuvable sur le disque : {error}"))?;
    if metadata.file_type().is_symlink() {
        return Err("Impossible d’ouvrir un lien symbolique dans l’Explorateur.".to_owned());
    }
    let canonical = path
        .canonicalize()
        .map_err(|error| format!("Chemin inaccessible : {error}"))?;
    #[cfg(windows)]
    {
        let display = strip_windows_verbatim_prefix(&canonical.to_string_lossy());
        let mut command = std::process::Command::new("explorer.exe");
        if metadata.is_dir() {
            command.arg(&display);
        } else {
            command.arg(format!("/select,{display}"));
        }
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Impossible d’ouvrir l’Explorateur Windows : {error}"))
    }
    #[cfg(not(windows))]
    {
        let _ = canonical;
        Err("L’ouverture directe dans l’Explorateur est disponible sous Windows.".to_owned())
    }
}

fn truncate_single_line(
    painter: &egui::Painter,
    text: &str,
    font_id: egui::FontId,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let full = painter.layout_no_wrap(text.to_owned(), font_id.clone(), color);
    if full.size().x <= max_width {
        return full;
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    let mut best = painter.layout_no_wrap("…".to_owned(), font_id.clone(), color);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        let galley = painter.layout_no_wrap(candidate, font_id.clone(), color);
        if galley.size().x <= max_width {
            best = galley;
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    best
}

fn render_source_preview(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    artifact: &ScannedProjectArtifact,
) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new("APERÇU DU CODE SOURCE")
            .size(10.5)
            .strong(),
    );
    if state.preview_path.as_ref() != Some(&artifact.absolute_path) {
        state.preview_path = Some(artifact.absolute_path.clone());
        state.preview_contents = Some(match fs::metadata(&artifact.absolute_path) {
            Ok(metadata) if metadata.len() <= CODE_PREVIEW_LIMIT => {
                fs::read_to_string(&artifact.absolute_path)
                    .unwrap_or_else(|error| format!("Aperçu texte indisponible : {error}"))
            }
            Ok(_) => "Le fichier dépasse la limite de prévisualisation (512 Kio).".to_owned(),
            Err(error) => format!("Lecture du code impossible : {error}"),
        });
    }
    if let Some(contents) = &state.preview_contents {
        egui::ScrollArea::vertical()
            .id_salt("code-artifact-source-preview")
            .max_height(180.0)
            .show(ui, |ui| {
                ui.label(egui::RichText::new(contents).monospace());
            });
    }
}

fn render_delete_confirmation(
    ctx: &egui::Context,
    state: &mut CodeArtefactsUiState,
    workspace: &mut StudioWorkspace,
    project_title: &str,
) {
    if state.pending_delete_paths.is_empty() {
        return;
    }
    let paths = state.pending_delete_paths.clone();
    let entries: Vec<(String, u64)> = paths
        .iter()
        .map(|path| {
            let size = state
                .scan_snapshot
                .as_ref()
                .and_then(|snapshot| {
                    snapshot
                        .artifacts
                        .iter()
                        .find(|artifact| &artifact.relative_project_path == path)
                        .map(|artifact| artifact.size_bytes)
                })
                .unwrap_or_default();
            (path.clone(), size)
        })
        .collect();
    let bytes: u64 = entries.iter().map(|(_, size)| *size).sum();

    let mut confirm = false;
    let mut cancel = false;
    let mut remove_path: Option<String> = None;

    egui::Window::new("Confirmer le nettoyage")
        .collapsible(false)
        .resizable(false)
        .min_width(420.0)
        .max_width(540.0)
        .show(ctx, |ui| {
            ui.label(format!(
                "Supprimer {} élément(s) temporaire(s) du disque et libérer {} ?",
                entries.len(),
                format_bytes(bytes)
            ));
            ui.label(
                egui::RichText::new(
                    "Vérification automatique avant suppression : timeline enregistrée, aucun rendu actif, empreintes SHA-256 contrôlées.",
                )
                .small()
                .color(TEXT_MUTED()),
            );
            ui.add_space(6.0);
            egui::Frame::new()
                .fill(PANEL_RAISED())
                .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("code-artifact-purge-preview-list")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            for (path, size) in &entries {
                                ui.horizontal(|ui| {
                                    if entries.len() > 1
                                        && ui
                                            .small_button("×")
                                            .on_hover_text("Retirer cet élément du lot à purger")
                                            .clicked()
                                    {
                                        remove_path = Some(path.clone());
                                    }
                                    ui.small(egui::RichText::new(path).color(TEXT()));
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.small(
                                                egui::RichText::new(format_bytes(*size))
                                                    .color(TEXT_MUTED()),
                                            );
                                        },
                                    );
                                });
                            }
                        });
                });
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("Cette suppression est définitive.")
                    .small()
                    .color(WARNING()),
            );
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                confirm = ui
                    .add(
                        egui::Button::new("Confirmer la suppression")
                            .fill(STATUS_ACCENT_BG())
                            .stroke(egui::Stroke::new(1.0, ACCENT())),
                    )
                    .clicked();
                cancel = ui.button("Annuler").clicked();
            });
        });

    if let Some(excluded) = remove_path {
        state
            .pending_delete_paths
            .retain(|candidate| candidate != &excluded);
        return;
    }

    if cancel {
        state.pending_delete_paths.clear();
    } else if confirm {
        let project_id = workspace.project_id.clone();
        let mut compositions = workspace.composition.compositions.clone();
        if let Some(active) = &workspace.composition.active {
            merge_active_composition(&mut compositions, active);
        }
        let timeline_verified = workspace.composition.loaded_for(&project_id)
            && !workspace.composition.loading
            && !workspace.composition.load_failed
            && !workspace.composition.dirty
            && !workspace.composition.saving
            && !workspace.composition.media_import_pending();
        let local_render_active = workspace.composition_render.running();
        if !timeline_verified {
            state.error =
                Some("La timeline doit être vérifiée et enregistrée avant la purge.".to_owned());
            state.pending_delete_paths.clear();
            return;
        }
        if local_render_active {
            state.error =
                Some("Un rendu est actif; attendez son achèvement avant la purge.".to_owned());
            state.pending_delete_paths.clear();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        state.purge_receiver = Some(receiver);
        workspace.composition.artifact_purge_in_progress = true;
        let project_title = project_title.to_owned();
        let repaint_context = ctx.clone();
        thread::spawn(move || {
            let result = (|| {
                let mut outcomes = Vec::new();
                for path in paths {
                    let result = crate::editing_studio::delete_artifact_direct(
                        &project_id,
                        &path,
                        &project_title,
                        &compositions,
                        timeline_verified,
                        local_render_active,
                        "user_ui",
                        None,
                        false,
                    );
                    match result {
                        Ok(outcome) => outcomes.push(outcome),
                        Err(error) if outcomes.is_empty() => return Err(error),
                        Err(error) => {
                            let completed_paths = outcomes
                                .iter()
                                .map(|outcome: &crate::editing_studio::ArtifactPurgeOutcome| {
                                    outcome.relative_path.as_str()
                                })
                                .collect::<Vec<_>>()
                                .join(", ");
                            let bytes_freed = outcomes
                                .iter()
                                .map(|outcome| outcome.bytes_freed)
                                .sum::<u64>();
                            return Err(format!(
                                "Purge partielle : {} artefact(s) supprimé(s) ({}) · {} libérés. Arrêt : {error}",
                                outcomes.len(),
                                completed_paths,
                                format_bytes(bytes_freed)
                            ));
                        }
                    }
                }
                Ok(outcomes)
            })();
            let _ = sender.send(result);
            repaint_context.request_repaint();
        });
        state.pending_delete_paths.clear();
    }
}

fn start_classification(
    state: &mut CodeArtefactsUiState,
    workspace: &StudioWorkspace,
    artifact: &ScannedProjectArtifact,
    role: ArtifactCreativeRole,
    project_title: &str,
) {
    if state.classification_receiver.is_some() || state.purge_receiver.is_some() {
        return;
    }
    let project_id = workspace.project_id.clone();
    let relative_path = artifact.relative_project_path.clone();
    let title = project_title.to_owned();
    let mut compositions = workspace.composition.compositions.clone();
    if let Some(active) = &workspace.composition.active {
        merge_active_composition(&mut compositions, active);
    }
    let timeline_verified = workspace.composition.loaded_for(&project_id)
        && !workspace.composition.loading
        && !workspace.composition.load_failed;
    let (sender, receiver) = mpsc::channel();
    state.classification_receiver = Some(receiver);
    thread::spawn(move || {
        let result = crate::editing_studio::classify_project_artifact(
            &project_id,
            &relative_path,
            role,
            "user_ui",
            &compositions,
            timeline_verified,
            &title,
        );
        let _ = sender.send(result);
    });
}

fn merge_active_composition(compositions: &mut Vec<Composition>, active: &Composition) {
    if let Some(existing) = compositions
        .iter_mut()
        .find(|composition| composition.composition_id == active.composition_id)
    {
        *existing = active.clone();
    } else {
        compositions.push(active.clone());
    }
}

fn focus_timeline_usage(
    workspace: &mut StudioWorkspace,
    usage: &TimelineArtifactUsage,
    all_usages: &[TimelineArtifactUsage],
    ctx: &egui::Context,
) {
    if workspace.composition.dirty || workspace.composition.saving {
        workspace.composition.notice = Some(
            "Enregistrez la chronologie avant de changer de vue pour sélectionner ce média."
                .to_owned(),
        );
        return;
    }
    let current_id = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| composition.composition_id.as_str());
    if current_id != Some(usage.composition_id.as_str())
        && !workspace
            .composition
            .select_composition(&usage.composition_id)
    {
        return;
    }
    let composition_id = usage.composition_id.as_str();
    let clip_ids = all_usages
        .iter()
        .filter(|entry| entry.composition_id == composition_id)
        .map(|entry| entry.clip_id.clone())
        .collect::<std::collections::HashSet<_>>();
    workspace.composition.selected_clip_ids = clip_ids;
    workspace.composition.selected_clip_id = Some(usage.clip_id.clone());
    workspace.composition.playhead_us = usage.time_us.max(0);
    ctx.request_repaint();
}

fn can_execute_purge(state: &CodeArtefactsUiState, workspace: &StudioWorkspace) -> bool {
    state
        .scan_snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.timeline_verified && snapshot.render_state_verified)
        && !workspace.composition.dirty
        && !workspace.composition.saving
        && !workspace.composition_render.running()
        && state.purge_receiver.is_none()
}

fn purgeable_artifact_paths(state: &CodeArtefactsUiState) -> Vec<String> {
    state
        .scan_snapshot
        .as_ref()
        .map(|snapshot| {
            snapshot
                .artifacts
                .iter()
                .filter(|artifact| artifact.purgeable)
                .map(|artifact| artifact.relative_project_path.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn is_protected_file(artifact: &ScannedProjectArtifact) -> bool {
    matches!(
        artifact.status,
        ArtifactLifecycleStatus::ProtectedProjectFile { .. }
    )
}

fn status_color(artifact: &ScannedProjectArtifact) -> egui::Color32 {
    if artifact.purgeable {
        return ACCENT();
    }
    match artifact.status {
        ArtifactLifecycleStatus::ActiveInTimeline => CLIP_VIDEO_HEAD(),
        ArtifactLifecycleStatus::SourceRecipe { .. } => CLIP_IMAGE_HEAD(),
        ArtifactLifecycleStatus::SupersededDraft { .. }
        | ArtifactLifecycleStatus::IntermediateStaging
        | ArtifactLifecycleStatus::OrphanUnreferenced => ACCENT(),
        ArtifactLifecycleStatus::ActiveJobRunning { .. }
        | ArtifactLifecycleStatus::ExecutionStateUnknown { .. } => WARNING(),
        ArtifactLifecycleStatus::ProtectedProjectFile { .. } => TEXT_MUTED(),
    }
}

fn actionability_rank(artifact: &ScannedProjectArtifact) -> u8 {
    if artifact.purgeable {
        0
    } else if artifact.is_code {
        1
    } else if !artifact.timeline_usages.is_empty() {
        2
    } else if is_protected_file(artifact) {
        4
    } else {
        3
    }
}

#[cfg(test)]
fn filtered_artifacts(state: &CodeArtefactsUiState) -> Vec<ScannedProjectArtifact> {
    filtered_and_sorted_artifacts(
        state,
        ArtifactSortOrder::PathAsc,
        false,
        None,
        ArtifactKindFilter::All,
        false,
    )
}

fn filtered_and_sorted_artifacts(
    state: &CodeArtefactsUiState,
    sort_order: ArtifactSortOrder,
    hide_protected: bool,
    zone_filter: Option<ArtifactStorageZone>,
    kind_filter: ArtifactKindFilter,
    only_unused_on_timeline: bool,
) -> Vec<ScannedProjectArtifact> {
    let Some(snapshot) = &state.scan_snapshot else {
        return Vec::new();
    };
    let query = state.search_query.trim().to_lowercase();
    let mut items: Vec<ScannedProjectArtifact> = snapshot
        .artifacts
        .iter()
        .filter(|artifact| !(hide_protected && is_protected_file(artifact)))
        .filter(|artifact| !(only_unused_on_timeline && !artifact.timeline_usages.is_empty()))
        .filter(|artifact| zone_filter.is_none_or(|zone| classify_storage_zone(artifact) == zone))
        .filter(|artifact| {
            kind_filter == ArtifactKindFilter::All || classify_artifact_kind(artifact) == kind_filter
        })
        .filter(|artifact| match state.filter_category {
            CodeArtifactCategoryFilter::All => true,
            CodeArtifactCategoryFilter::Code => artifact.is_code,
            CodeArtifactCategoryFilter::PurgeableTemp => artifact.purgeable,
            CodeArtifactCategoryFilter::Orphans => {
                matches!(
                    artifact.status,
                    ArtifactLifecycleStatus::OrphanUnreferenced
                )
            }
            CodeArtifactCategoryFilter::ActiveTimeline => !artifact.timeline_usages.is_empty(),
        })
        .filter(|artifact| {
            state
                .filter_role
                .is_none_or(|role| artifact.creative_role == role)
        })
        .filter(|artifact| {
            query.is_empty()
                || artifact
                    .relative_project_path
                    .to_lowercase()
                    .contains(&query)
                || artifact.file_name.to_lowercase().contains(&query)
                || artifact.status.label().to_lowercase().contains(&query)
                || classify_storage_zone(artifact)
                    .label()
                    .to_lowercase()
                    .contains(&query)
                || artifact
                    .creative_role
                    .label()
                    .to_lowercase()
                    .contains(&query)
        })
        .cloned()
        .collect();

    match sort_order {
        ArtifactSortOrder::SizeDesc => {
            items.sort_by(|left, right| {
                right
                    .size_bytes
                    .cmp(&left.size_bytes)
                    .then_with(|| {
                        left.relative_project_path
                            .to_lowercase()
                            .cmp(&right.relative_project_path.to_lowercase())
                    })
            });
        }
        ArtifactSortOrder::ActionableFirst => {
            items.sort_by(|left, right| {
                actionability_rank(left)
                    .cmp(&actionability_rank(right))
                    .then_with(|| right.size_bytes.cmp(&left.size_bytes))
                    .then_with(|| {
                        left.relative_project_path
                            .to_lowercase()
                            .cmp(&right.relative_project_path.to_lowercase())
                    })
            });
        }
        ArtifactSortOrder::PathAsc => {
            items.sort_by(|left, right| {
                left.relative_project_path
                    .to_lowercase()
                    .cmp(&right.relative_project_path.to_lowercase())
            });
        }
    }
    items
}

fn category_counts(artifacts: &[ScannedProjectArtifact]) -> (usize, usize, usize, usize, usize) {
    let all = artifacts.len();
    let code = artifacts.iter().filter(|artifact| artifact.is_code).count();
    let temp = artifacts
        .iter()
        .filter(|artifact| artifact.purgeable)
        .count();
    let orphans = artifacts
        .iter()
        .filter(|artifact| {
            matches!(
                artifact.status,
                ArtifactLifecycleStatus::OrphanUnreferenced
            )
        })
        .count();
    let active = artifacts
        .iter()
        .filter(|artifact| !artifact.timeline_usages.is_empty())
        .count();
    (all, code, temp, orphans, active)
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    let value = bytes as f64;
    if value >= KIB * KIB * KIB {
        format!("{:.2} Go", value / (KIB * KIB * KIB))
    } else if value >= KIB * KIB {
        format!("{:.1} Mo", value / (KIB * KIB))
    } else if value >= KIB {
        format!("{:.1} Kio", value / KIB)
    } else {
        format!("{bytes} o")
    }
}

fn format_inspector_size(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} o")
    } else {
        format!("{} ({bytes} o)", format_bytes(bytes))
    }
}

fn format_timecode(time_us: i64) -> String {
    let milliseconds = time_us.max(0) / 1_000;
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds / 60_000) % 60;
    let seconds = (milliseconds / 1_000) % 60;
    let fraction = milliseconds % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{fraction:03}")
}

/// Formats a Unix timestamp in milliseconds as a human-readable UTC date (`YYYY-MM-DD HH:MM UTC`).
fn format_unix_ms(timestamp_ms: i64) -> String {
    if timestamp_ms <= 0 {
        return "Inconnue".to_owned();
    }
    let total_secs = timestamp_ms / 1_000;
    let days = total_secs.div_euclid(86_400);
    let secs_of_day = total_secs.rem_euclid(86_400);
    let hours = secs_of_day / 3_600;
    let minutes = (secs_of_day % 3_600) / 60;

    // Howard Hinnant's civil_from_days algorithm (days since 1970-01-01).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };

    format!("{year:04}-{month:02}-{day:02} {hours:02}:{minutes:02} UTC")
}

#[cfg(test)]
mod tests {
    use super::{
        ArtifactKindFilter, ArtifactSortOrder, ArtifactStorageZone, ViewPreferences,
        category_counts, classify_artifact_kind, classify_storage_zone,
        filtered_and_sorted_artifacts, filtered_artifacts, format_inspector_size, format_unix_ms,
        heavy_unused_summary, merge_active_composition, strip_windows_verbatim_prefix, zone_totals,
    };
    use crate::app::app_state::CodeArtefactsUiState;
    use crate::editing_studio::{
        ArtifactCreativeRole, ArtifactLifecycleStatus, CodeArtifactCategoryFilter, Composition,
        ProjectCodeArtifactsSnapshot, ProjectStorageMetrics, ScannedProjectArtifact,
        TimelineArtifactUsage,
    };
    use std::path::PathBuf;

    fn artifact(
        is_code: bool,
        purgeable: bool,
        status: ArtifactLifecycleStatus,
    ) -> ScannedProjectArtifact {
        ScannedProjectArtifact {
            id: if is_code { "code" } else { "temp" }.to_owned(),
            absolute_path: PathBuf::from("fixture"),
            relative_project_path: if is_code {
                "production/scene.mjs"
            } else {
                "work/scene-temp"
            }
            .to_owned(),
            file_name: if is_code { "scene.mjs" } else { "scene-temp" }.to_owned(),
            extension: if is_code { "mjs" } else { "dossier" }.to_owned(),
            size_bytes: 12,
            modified_ms: 0,
            sha256: None,
            is_code,
            is_directory: !is_code,
            creative_role: ArtifactCreativeRole::ToolingUtility,
            status,
            timeline_usages: Vec::new(),
            generated_outputs: Vec::new(),
            produced_by_code: None,
            purgeable,
            purge_block_reason: None,
        }
    }

    #[test]
    fn category_filters_keep_code_and_temporary_artifacts_distinct() {
        let code = artifact(
            false,
            false,
            ArtifactLifecycleStatus::SourceRecipe {
                engine: "pixijs".to_owned(),
            },
        );
        let temp = artifact(false, true, ArtifactLifecycleStatus::IntermediateStaging);
        let snapshot = ProjectCodeArtifactsSnapshot {
            project_id: "p".to_owned(),
            scanned_at_ms: 0,
            timeline_verified: true,
            render_state_verified: true,
            render_lock_files: Vec::new(),
            metrics: ProjectStorageMetrics::default(),
            artifacts: vec![code, temp],
            warnings: Vec::new(),
        };
        let state = CodeArtefactsUiState {
            scan_snapshot: Some(snapshot),
            filter_category: CodeArtifactCategoryFilter::PurgeableTemp,
            ..Default::default()
        };
        assert_eq!(filtered_artifacts(&state).len(), 1);
        assert_eq!(
            category_counts(&state.scan_snapshot.unwrap().artifacts).2,
            1
        );
    }

    #[test]
    fn sort_and_hide_protected_prioritizes_large_and_actionable_artifacts() {
        let mut protected = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "protected".to_owned(),
            },
        );
        protected.id = "prot".to_owned();
        protected.relative_project_path = "medias/00000016/01_sources".to_owned();
        protected.size_bytes = 50_000_000;

        let mut code = artifact(
            true,
            false,
            ArtifactLifecycleStatus::SourceRecipe {
                engine: "pixijs".to_owned(),
            },
        );
        code.id = "code".to_owned();
        code.size_bytes = 1_500;

        let mut temp = artifact(false, true, ArtifactLifecycleStatus::IntermediateStaging);
        temp.id = "temp".to_owned();
        temp.size_bytes = 2_000_000;

        let snapshot = ProjectCodeArtifactsSnapshot {
            project_id: "p".to_owned(),
            scanned_at_ms: 0,
            timeline_verified: true,
            render_state_verified: true,
            render_lock_files: Vec::new(),
            metrics: ProjectStorageMetrics::default(),
            artifacts: vec![protected, code, temp],
            warnings: Vec::new(),
        };
        let state = CodeArtefactsUiState {
            scan_snapshot: Some(snapshot),
            ..Default::default()
        };

        let hidden = filtered_and_sorted_artifacts(
            &state,
            ArtifactSortOrder::SizeDesc,
            true,
            None,
            ArtifactKindFilter::All,
            false,
        );
        assert_eq!(hidden.len(), 2);
        assert_eq!(hidden[0].id, "temp");
        assert_eq!(hidden[1].id, "code");

        let actionable = filtered_and_sorted_artifacts(
            &state,
            ArtifactSortOrder::ActionableFirst,
            false,
            None,
            ArtifactKindFilter::All,
            false,
        );
        assert_eq!(actionable.len(), 3);
        assert_eq!(actionable[0].id, "temp");
        assert_eq!(actionable[1].id, "code");
        assert_eq!(actionable[2].id, "prot");

        let sources_only = filtered_and_sorted_artifacts(
            &state,
            ArtifactSortOrder::SizeDesc,
            false,
            Some(ArtifactStorageZone::MediaSources),
            ArtifactKindFilter::All,
            false,
        );
        assert_eq!(sources_only.len(), 1);
        assert_eq!(sources_only[0].id, "prot");

        let code_only = filtered_and_sorted_artifacts(
            &state,
            ArtifactSortOrder::SizeDesc,
            false,
            None,
            ArtifactKindFilter::Code,
            false,
        );
        assert_eq!(code_only.len(), 1);
        assert_eq!(code_only[0].id, "code");
    }

    #[test]
    fn heavy_unused_summary_and_unused_filter_exclude_active_timeline_items() {
        let mut active = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ActiveInTimeline,
        );
        active.id = "active".to_owned();
        active.size_bytes = 48_000_000;
        active.timeline_usages.push(TimelineArtifactUsage {
            composition_id: "c1".to_owned(),
            chronology_name: "Chronologie 01".to_owned(),
            clip_id: "clip-1".to_owned(),
            track_id: "t1".to_owned(),
            track_name: "B-roll".to_owned(),
            time_us: 0,
            duration_us: 1_000_000,
        });

        let mut heavy_unused = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "work".to_owned(),
            },
        );
        heavy_unused.id = "heavy".to_owned();
        heavy_unused.size_bytes = 68_000_000;

        let mut small_unused = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "small".to_owned(),
            },
        );
        small_unused.id = "small".to_owned();
        small_unused.size_bytes = 93;

        let all = vec![active, heavy_unused, small_unused];
        assert_eq!(heavy_unused_summary(&all), (1, 68_000_000));

        let snapshot = ProjectCodeArtifactsSnapshot {
            project_id: "p".to_owned(),
            scanned_at_ms: 0,
            timeline_verified: true,
            render_state_verified: true,
            render_lock_files: Vec::new(),
            metrics: ProjectStorageMetrics::default(),
            artifacts: all,
            warnings: Vec::new(),
        };
        let state = CodeArtefactsUiState {
            scan_snapshot: Some(snapshot),
            ..Default::default()
        };
        let unused = filtered_and_sorted_artifacts(
            &state,
            ArtifactSortOrder::SizeDesc,
            false,
            None,
            ArtifactKindFilter::All,
            true,
        );
        assert_eq!(unused.len(), 2);
        assert_eq!(unused[0].id, "heavy");
        assert_eq!(unused[1].id, "small");
    }

    #[test]
    fn storage_zones_partition_all_artifacts_including_renders_without_overlap() {
        let mut work = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "title".to_owned(),
            },
        );
        work.relative_project_path = "work/chevaline-media".to_owned();
        work.size_bytes = 68_000_000;

        let mut sources = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "sources".to_owned(),
            },
        );
        sources.relative_project_path = "medias/00000016/01_sources".to_owned();
        sources.size_bytes = 48_000_000;

        let mut renders = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "renders".to_owned(),
            },
        );
        renders.relative_project_path = "medias/00000016/04_rendus".to_owned();
        renders.size_bytes = 13_700_000;

        let mut gen_audio = artifact(
            false,
            false,
            ArtifactLifecycleStatus::ProtectedProjectFile {
                reason: "gen".to_owned(),
            },
        );
        gen_audio.is_directory = false;
        gen_audio.extension = "mp3".to_owned();
        gen_audio.relative_project_path =
            "medias/00000016/02_generations/voix/narration.mp3".to_owned();
        gen_audio.size_bytes = 20_000_000;

        let mut code = artifact(
            true,
            false,
            ArtifactLifecycleStatus::SourceRecipe {
                engine: "hyperframes".to_owned(),
            },
        );
        code.relative_project_path = "production/hyperframes/index.html".to_owned();
        code.size_bytes = 1_300;

        let mut temp = artifact(false, true, ArtifactLifecycleStatus::IntermediateStaging);
        temp.relative_project_path = "medias/00000016/.staging/preview.mp4".to_owned();
        temp.size_bytes = 5_000_000;

        assert_eq!(classify_storage_zone(&work), ArtifactStorageZone::WorkAndCache);
        assert_eq!(classify_storage_zone(&sources), ArtifactStorageZone::MediaSources);
        assert_eq!(
            classify_storage_zone(&renders),
            ArtifactStorageZone::ProductionAndRenders
        );
        assert_eq!(
            classify_storage_zone(&gen_audio),
            ArtifactStorageZone::MediaGenerations
        );
        assert_eq!(classify_artifact_kind(&gen_audio), ArtifactKindFilter::Audio);
        assert_eq!(
            classify_storage_zone(&code),
            ArtifactStorageZone::ProductionAndRenders
        );
        assert_eq!(
            classify_storage_zone(&temp),
            ArtifactStorageZone::TemporaryPurgeable
        );

        let all = [work, sources, renders, gen_audio, code, temp];
        let totals = zone_totals(&all);
        let summed_bytes: u64 = totals.iter().map(|(_, _, bytes)| *bytes).sum();
        let summed_count: usize = totals.iter().map(|(_, count, _)| *count).sum();
        assert_eq!(summed_count, all.len());
        assert_eq!(summed_bytes, 154_701_300);
    }

    #[test]
    fn default_preferences_show_full_storage_inventory_with_collapsed_timeline() {
        let prefs = ViewPreferences::default();
        assert!(!prefs.show_timeline);
        assert!(!prefs.hide_protected);
        assert!(!prefs.only_unused_on_timeline);
        assert!(prefs.zone_filter.is_none());
        assert_eq!(prefs.kind_filter, ArtifactKindFilter::All);
    }

    #[test]
    fn format_inspector_size_omits_duplicate_byte_suffix_under_one_kib() {
        assert_eq!(format_inspector_size(0), "0 o");
        assert_eq!(format_inspector_size(93), "93 o");
        assert_eq!(format_inspector_size(1023), "1023 o");
        assert_eq!(format_inspector_size(1024), "1.0 Kio (1024 o)");
        assert_eq!(format_inspector_size(1340), "1.3 Kio (1340 o)");
    }

    #[test]
    fn strip_windows_verbatim_prefix_cleans_local_and_unc_paths() {
        assert_eq!(
            strip_windows_verbatim_prefix(r"\\?\C:\Users\kevin\project"),
            r"C:\Users\kevin\project"
        );
        assert_eq!(
            strip_windows_verbatim_prefix(r"\\?\UNC\server\share\file.mp4"),
            r"\\server\share\file.mp4"
        );
        assert_eq!(
            strip_windows_verbatim_prefix(r"C:\plain\path"),
            r"C:\plain\path"
        );
    }

    #[test]
    fn format_unix_ms_renders_readable_utc_timestamp() {
        assert_eq!(format_unix_ms(0), "Inconnue");
        assert_eq!(format_unix_ms(1_700_000_000_000), "2023-11-14 22:13 UTC");
    }

    #[test]
    fn active_timeline_replaces_its_stale_saved_snapshot_for_reconciliation() {
        let saved = Composition::blank("project", "Chronologie 01");
        let mut active = saved.clone();
        active.name = "Chronologie modifiée".to_owned();
        let mut compositions = vec![saved];

        merge_active_composition(&mut compositions, &active);

        assert_eq!(compositions.len(), 1);
        assert_eq!(compositions[0].name, "Chronologie modifiée");
    }
}
