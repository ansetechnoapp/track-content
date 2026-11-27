use std::{
    fs,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use crate::editing_studio::{
    ArtifactCreativeRole, CodeArtifactCategoryFilter, Composition, ScannedProjectArtifact,
    TimelineArtifactUsage,
};

use super::editing_studio_theme::*;
use super::{
    app_state::{CodeArtefactsUiState, EditingStudioUiState},
    egui,
};
use crate::editing_studio::Workspace as StudioWorkspace;

const SCAN_INTERVAL: Duration = Duration::from_secs(3);
const CODE_PREVIEW_LIMIT: u64 = 512 * 1024;
const TIMELINE_HEIGHT_MIN: f32 = 190.0;
const TIMELINE_HEIGHT_MAX: f32 = 340.0;

pub(super) fn code_artefacts_workbench_ui(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    project_title: &str,
) -> Option<egui::Rect> {
    let project_id = workspace.project_id.clone();
    let timeline_height = {
        let state = &mut editor_ui.code_artefacts;
        reset_for_project(state, &project_id);
        request_scan_if_due(state, workspace, project_title, ctx);

        render_header(ui, state, workspace, &project_id);
        let width = ui.available_width().max(360.0);
        let column_height = (ui.available_height() * 0.54).clamp(260.0, 450.0);
        if width < 780.0 {
            render_stacked_columns(ui, ctx, workspace, project_title, state, column_height);
        } else {
            render_three_columns(
                ui,
                ctx,
                workspace,
                project_title,
                state,
                width,
                column_height,
            );
        }
        (ui.available_height() * 0.70)
            .clamp(TIMELINE_HEIGHT_MIN, TIMELINE_HEIGHT_MAX)
            .min(ui.available_height().max(TIMELINE_HEIGHT_MIN))
    };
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

    let state = &mut editor_ui.code_artefacts;
    render_delete_confirmation(ctx, state, workspace, project_title);
    if state.is_scanning
        || state.classification_receiver.is_some()
        || state.purge_receiver.is_some()
    {
        ctx.request_repaint_after(Duration::from_millis(250));
    } else {
        ctx.request_repaint_after(Duration::from_millis(900));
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
) {
    ui.horizontal(|ui| {
        #[cfg(not(windows))]
        ui.heading(egui::RichText::new("Code & Artefacts").color(TEXT()));
        ui.label(
            egui::RichText::new("Code de fabrication · rendus temporaires · cycle de vie")
                .small()
                .color(TEXT_MUTED()),
        );
        ui.small("Surveillance automatique · 3 s");
        if ui.button("Actualiser").clicked() {
            state.last_scan_instant = None;
        }
        if state.is_scanning {
            ui.spinner();
            ui.small("Rapprochement en cours…");
        }
    });
    if let Some(error) = &state.error {
        ui.colored_label(ERROR(), error);
    }
    if let Some(notice) = &state.notice {
        ui.label(egui::RichText::new(notice).color(ACCENT()));
    }
    if let Some(snapshot) = &state.scan_snapshot {
        let timeline_status = if !snapshot.timeline_verified {
            "timeline non vérifiée · purge bloquée"
        } else if workspace.composition.dirty
            || workspace.composition.saving
            || workspace.composition.media_import_pending()
        {
            "timeline modifiée · sauvegarde requise avant purge"
        } else {
            "timeline vérifiée"
        };
        let render_status = if snapshot.render_state_verified {
            if snapshot.render_lock_files.is_empty() && !workspace.composition_render.running() {
                "aucun bail de rendu actif"
            } else {
                "calcul actif · purge bloquée"
            }
        } else {
            "baux de rendu non vérifiés · purge bloquée"
        };
        ui.horizontal_wrapped(|ui| {
            ui.small(format!("Projet {project_id}"));
            ui.small("·");
            ui.small(timeline_status);
            ui.small("·");
            ui.small(render_status);
            if let Some(warning) = snapshot.warnings.first() {
                ui.small("·");
                ui.small(warning);
            }
        });
    } else if project_id.trim().is_empty() {
        ui.label(
            egui::RichText::new("Sélectionnez un projet pour inventorier ses artefacts.")
                .color(TEXT_MUTED()),
        );
    }
    ui.add_space(6.0);
}

fn render_three_columns(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    state: &mut CodeArtefactsUiState,
    width: f32,
    height: f32,
) {
    let gap = 10.0;
    let left_width = (width * 0.22).clamp(205.0, 320.0);
    let right_width = (width * 0.29).clamp(250.0, 410.0);
    let middle_width = (width - left_width - right_width - gap * 2.0).max(230.0);
    ui.horizontal(|ui| {
        artifact_panel(ui, egui::vec2(left_width, height), |ui| {
            render_filters(ui, state);
        });
        ui.add_space(gap);
        artifact_panel(ui, egui::vec2(middle_width, height), |ui| {
            render_artifact_list(ui, state, workspace, ctx);
        });
        ui.add_space(gap);
        artifact_panel(ui, egui::vec2(right_width, height), |ui| {
            render_inspector(ui, state, workspace, project_title, ctx);
        });
    });
}

fn render_stacked_columns(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    state: &mut CodeArtefactsUiState,
    _height: f32,
) {
    let panel_height = (ui.available_height() * 0.20).clamp(110.0, 180.0);
    artifact_panel(ui, egui::vec2(ui.available_width(), panel_height), |ui| {
        render_filters(ui, state);
    });
    ui.add_space(8.0);
    artifact_panel(ui, egui::vec2(ui.available_width(), panel_height), |ui| {
        render_artifact_list(ui, state, workspace, ctx);
    });
    ui.add_space(8.0);
    artifact_panel(ui, egui::vec2(ui.available_width(), panel_height), |ui| {
        render_inspector(ui, state, workspace, project_title, ctx);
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
                ui.set_width(ui.available_width());
                add_contents(ui);
            });
    });
}

fn render_filters(ui: &mut egui::Ui, state: &mut CodeArtefactsUiState) {
    ui.label(
        egui::RichText::new("ESPACE ANALYSÉ")
            .size(11.0)
            .strong()
            .color(TEXT_MUTED()),
    );
    let Some(snapshot) = &state.scan_snapshot else {
        ui.label("Le scan apparaîtra ici.");
        return;
    };
    let metrics = &snapshot.metrics;
    egui::Grid::new("code-artifact-metrics")
        .num_columns(2)
        .spacing([8.0, 5.0])
        .show(ui, |ui| {
            ui.label("Inventorié");
            ui.strong(format_bytes(metrics.total_project_bytes));
            ui.end_row();
            ui.label("Code");
            ui.strong(format!(
                "{} · {}",
                metrics.code_files_count,
                format_bytes(metrics.code_total_bytes)
            ));
            ui.end_row();
            ui.label("Sur timeline");
            ui.strong(format_bytes(metrics.active_timeline_bytes));
            ui.end_row();
            ui.label("Libérable");
            ui.strong(
                egui::RichText::new(format_bytes(metrics.total_purgeable_bytes)).color(ACCENT()),
            );
            ui.end_row();
        });
    ui.add_space(10.0);
    ui.label(
        egui::RichText::new("FILTRES")
            .size(11.0)
            .strong()
            .color(TEXT_MUTED()),
    );
    let counts = category_counts(&snapshot.artifacts);
    ui.selectable_value(
        &mut state.filter_category,
        CodeArtifactCategoryFilter::All,
        format!("Tous · {}", counts.0),
    );
    ui.selectable_value(
        &mut state.filter_category,
        CodeArtifactCategoryFilter::Code,
        format!("Code seul · {}", counts.1),
    );
    ui.selectable_value(
        &mut state.filter_category,
        CodeArtifactCategoryFilter::PurgeableTemp,
        format!("Temporaires · {}", counts.2),
    );
    ui.selectable_value(
        &mut state.filter_category,
        CodeArtifactCategoryFilter::Orphans,
        format!("Orphelins · {}", counts.3),
    );
    ui.selectable_value(
        &mut state.filter_category,
        CodeArtifactCategoryFilter::ActiveTimeline,
        format!("Sur timeline · {}", counts.4),
    );
    ui.add_space(8.0);
    egui::ComboBox::from_id_salt("code-artifact-role-filter")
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
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(
            "Les sources brutes restent dans Médias. Les runners restent dans Scripts agents.",
        )
        .small()
        .color(TEXT_MUTED()),
    );
}

fn render_artifact_list(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &mut StudioWorkspace,
    ctx: &egui::Context,
) {
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new("CODE & ARTEFACTS DU PROJET")
                .size(11.0)
                .strong()
                .color(TEXT_MUTED()),
        );
        let purgeable_paths = state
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
            .unwrap_or_default();
        let ready =
            state.scan_snapshot.as_ref().is_some_and(|snapshot| {
                snapshot.timeline_verified && snapshot.render_state_verified
            }) && !workspace.composition.dirty
                && !workspace.composition.saving
                && !workspace.composition_render.running()
                && state.purge_receiver.is_none();
        let button = ui.add_enabled(
            ready && !purgeable_paths.is_empty(),
            egui::Button::new(format!("Purger {} temporaire(s)", purgeable_paths.len())),
        );
        if button.clicked() {
            state.pending_delete_paths = purgeable_paths;
        }
    });
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut state.search_query)
                .hint_text("Rechercher un fichier, chemin ou rôle")
                .desired_width(ui.available_width()),
        );
    });
    ui.add_space(6.0);
    let visible = filtered_artifacts(state);
    if visible.is_empty() {
        ui.label(
            egui::RichText::new("Aucun artefact ne correspond aux filtres.").color(TEXT_MUTED()),
        );
        return;
    }
    egui::ScrollArea::vertical()
        .id_salt("code-artifacts-list")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for artifact in visible {
                let selected = state.selected_artifact_id.as_deref() == Some(artifact.id.as_str());
                let label = format!(
                    "{}  ·  {}  ·  {}",
                    if artifact.is_code {
                        "</>"
                    } else if artifact.is_directory {
                        "▰"
                    } else {
                        "◦"
                    },
                    artifact.file_name,
                    format_bytes(artifact.size_bytes)
                );
                let response = ui.selectable_label(selected, label);
                ui.small(
                    egui::RichText::new(format!(
                        "{} · {} · {}",
                        artifact.relative_project_path,
                        artifact.status.label(),
                        artifact.creative_role.label()
                    ))
                    .color(TEXT_MUTED()),
                );
                if response.clicked() {
                    state.selected_artifact_id = Some(artifact.id.clone());
                    state.preview_path = None;
                    state.preview_contents = None;
                    if let Some(usage) = artifact.timeline_usages.first() {
                        focus_timeline_usage(workspace, usage, &artifact.timeline_usages, ctx);
                    }
                }
                ui.separator();
            }
        });
}

fn render_inspector(
    ui: &mut egui::Ui,
    state: &mut CodeArtefactsUiState,
    workspace: &mut StudioWorkspace,
    project_title: &str,
    ctx: &egui::Context,
) {
    ui.label(
        egui::RichText::new("INSPECTEUR & ACTIONS")
            .size(11.0)
            .strong()
            .color(TEXT_MUTED()),
    );
    let selected = state
        .scan_snapshot
        .as_ref()
        .and_then(|snapshot| {
            snapshot.artifacts.iter().find(|artifact| {
                state.selected_artifact_id.as_deref() == Some(artifact.id.as_str())
            })
        })
        .cloned();
    let Some(artifact) = selected else {
        ui.label(
            egui::RichText::new("Sélectionnez un fichier pour afficher son cycle de vie.")
                .color(TEXT_MUTED()),
        );
        return;
    };

    ui.heading(egui::RichText::new(&artifact.file_name).color(TEXT()));
    ui.label(format!(
        "{} · {}",
        artifact.status.label(),
        artifact.creative_role.label()
    ));
    ui.small(&artifact.relative_project_path);
    ui.separator();
    ui.label(format!(
        "Type : {}{}",
        if artifact.is_code { "Code / " } else { "" },
        artifact.extension
    ));
    ui.label(format!(
        "Taille : {} ({} octets)",
        format_bytes(artifact.size_bytes),
        artifact.size_bytes
    ));
    ui.label(format!("Modifié : {} ms", artifact.modified_ms));
    if let Some(sha) = &artifact.sha256 {
        ui.small(format!("SHA-256 : {sha}"));
    }

    ui.add_space(7.0);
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

    if !artifact.timeline_usages.is_empty() {
        ui.add_space(6.0);
        ui.label(
            egui::RichText::new("UTILISATION SUR LA TIMELINE")
                .size(10.5)
                .strong(),
        );
        for usage in &artifact.timeline_usages {
            let label = format!(
                "{} · {} · {}",
                usage.chronology_name,
                usage.track_name,
                format_timecode(usage.time_us)
            );
            if ui.small_button(label).clicked() {
                focus_timeline_usage(workspace, usage, &artifact.timeline_usages, ctx);
            }
        }
    }
    if let Some(reason) = &artifact.purge_block_reason {
        ui.add_space(4.0);
        ui.colored_label(WARNING(), reason);
    }

    if !artifact.generated_outputs.is_empty() {
        ui.add_space(6.0);
        ui.label(egui::RichText::new("SORTIES ASSOCIÉES").size(10.5).strong());
        for output in &artifact.generated_outputs {
            ui.small(output.to_string_lossy().into_owned());
        }
    }

    if artifact.is_code {
        render_source_preview(ui, state, &artifact);
    }

    let can_purge = state
        .scan_snapshot
        .as_ref()
        .is_some_and(|snapshot| snapshot.timeline_verified && snapshot.render_state_verified)
        && !workspace.composition.dirty
        && !workspace.composition.saving
        && !workspace.composition_render.running()
        && state.purge_receiver.is_none();
    if artifact.purgeable {
        ui.add_space(8.0);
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
                        item.purgeable && artifact.generated_outputs.contains(&item.absolute_path)
                    })
                    .map(|item| item.relative_project_path.clone())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if ui
            .add_enabled(
                can_purge && !purgeable_outputs.is_empty(),
                egui::Button::new("Purger les sorties temporaires liées"),
            )
            .clicked()
        {
            state.pending_delete_paths = purgeable_outputs;
        }
    }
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
    let bytes = state
        .scan_snapshot
        .as_ref()
        .map(|snapshot| {
            snapshot
                .artifacts
                .iter()
                .filter(|artifact| paths.contains(&artifact.relative_project_path))
                .map(|artifact| artifact.size_bytes)
                .sum::<u64>()
        })
        .unwrap_or_default();
    let mut confirm = false;
    let mut cancel = false;
    egui::Window::new("Confirmer la purge")
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(format!(
                "Supprimer {} élément(s) du disque et libérer environ {} ?",
                paths.len(),
                format_bytes(bytes)
            ));
            ui.label(egui::RichText::new("Cette suppression est définitive.").color(TEXT_MUTED()));
            ui.horizontal(|ui| {
                confirm = ui.button("Confirmer la suppression").clicked();
                cancel = ui.button("Annuler").clicked();
            });
        });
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
        let paths = paths;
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

fn filtered_artifacts(state: &CodeArtefactsUiState) -> Vec<ScannedProjectArtifact> {
    let Some(snapshot) = &state.scan_snapshot else {
        return Vec::new();
    };
    let query = state.search_query.trim().to_lowercase();
    snapshot
        .artifacts
        .iter()
        .filter(|artifact| match state.filter_category {
            CodeArtifactCategoryFilter::All => true,
            CodeArtifactCategoryFilter::Code => artifact.is_code,
            CodeArtifactCategoryFilter::PurgeableTemp => artifact.purgeable,
            CodeArtifactCategoryFilter::Orphans => {
                matches!(
                    artifact.status,
                    crate::editing_studio::ArtifactLifecycleStatus::OrphanUnreferenced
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
                || artifact
                    .creative_role
                    .label()
                    .to_lowercase()
                    .contains(&query)
        })
        .cloned()
        .collect()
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
                crate::editing_studio::ArtifactLifecycleStatus::OrphanUnreferenced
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

fn format_timecode(time_us: i64) -> String {
    let milliseconds = (time_us.max(0) / 1_000).min(i64::MAX);
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds / 60_000) % 60;
    let seconds = (milliseconds / 1_000) % 60;
    let fraction = milliseconds % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02}.{fraction:03}")
}

#[cfg(test)]
mod tests {
    use super::{category_counts, filtered_artifacts, merge_active_composition};
    use crate::app::app_state::CodeArtefactsUiState;
    use crate::editing_studio::{
        ArtifactCreativeRole, ArtifactLifecycleStatus, CodeArtifactCategoryFilter, Composition,
        ProjectCodeArtifactsSnapshot, ProjectStorageMetrics, ScannedProjectArtifact,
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
        let mut state = CodeArtefactsUiState::default();
        state.scan_snapshot = Some(snapshot);
        state.filter_category = CodeArtifactCategoryFilter::PurgeableTemp;
        assert_eq!(filtered_artifacts(&state).len(), 1);
        assert_eq!(
            category_counts(&state.scan_snapshot.unwrap().artifacts).2,
            1
        );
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
