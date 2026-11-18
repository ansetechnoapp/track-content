use std::{
    collections::BTreeSet,
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};

use crate::editing_studio::{
    BrollPacingStrategy, BrollPlanOptions, BrollSource,
    BrollUnderSupply, CompositionEditorState, PreparedBrollAssembly, VideoScalingMode,
    build_broll_plan, detect_voice_pause_ends, discover_broll_sources,
    prepare_broll_assembly,
};

use super::{editing_studio_theme as theme, egui};

pub(super) struct BrollAssemblyUiState {
    pub(super) open: bool,
    project_id: String,
    composition_id: String,
    edit_revision: u64,
    strategy: BrollPacingStrategy,
    target_track_id: String,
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
}

impl Default for BrollAssemblyUiState {
    fn default() -> Self {
        Self {
            open: false,
            project_id: String::new(),
            composition_id: String::new(),
            edit_revision: 0,
            strategy: BrollPacingStrategy::VoiceSync,
            target_track_id: String::new(),
            start_us: 0,
            duration_seconds: 30.0,
            cadence_seconds: 1.5,
            scaling_mode: VideoScalingMode::CenterCrop,
            under_supply: BrollUnderSupply::Loop,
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
        }
    }
}

pub(super) fn open_broll_assembly(
    state: &mut BrollAssemblyUiState,
    editor: &CompositionEditorState,
    ctx: &egui::Context,
) {
    let Some(composition) = editor.active.as_ref() else {
        return;
    };
    let ui = state;
    let was_open = ui.open;
    let context_changed = ui.project_id != composition.project_id
        || ui.composition_id != composition.composition_id;
    if context_changed {
        *ui = BrollAssemblyUiState::default();
        ui.project_id.clone_from(&composition.project_id);
        ui.composition_id.clone_from(&composition.composition_id);
        ui.edit_revision = editor.edit_revision();
        ui.start_us = editor.playhead_us.max(0);
        let remaining = composition
            .duration_us()
            .saturating_sub(ui.start_us)
            .max(0) as f64
            / 1_000_000.0;
        ui.duration_seconds = if remaining > 0.0 {
            remaining.min(30.0).max(1.0)
        } else {
            30.0
        };
        ui.target_track_id = composition
            .tracks
            .iter()
            .find(|track| {
                !track.locked
                    && ["b-roll", "broll", "habillage", "overlay", "v2"]
                        .iter()
                        .any(|needle| track.name.to_ascii_lowercase().contains(needle))
            })
            .or_else(|| composition.tracks.iter().find(|track| !track.locked))
            .map(|track| track.track_id.clone())
            .unwrap_or_default();
    }
    ui.edit_revision = editor.edit_revision();
    ui.start_us = editor.playhead_us.max(0);
    ui.open = true;
    ui.error = None;
    if (context_changed || !was_open) && ui.source_receiver.is_none() {
        let project_id = ui.project_id.clone();
        start_source_discovery(ui, composition.clone(), project_id, ctx);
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
    state.start_us = editor.playhead_us.max(0);
    let remaining = composition
        .duration_us()
        .saturating_sub(state.start_us)
        .max(0) as f64
        / 1_000_000.0;
    state.duration_seconds = if remaining > 0.0 {
        remaining.min(30.0).max(1.0)
    } else {
        30.0
    };
    state.target_track_id = composition
        .tracks
        .iter()
        .find(|track| {
            !track.locked
                && ["b-roll", "broll", "habillage", "overlay", "v2"]
                    .iter()
                    .any(|needle| track.name.to_ascii_lowercase().contains(needle))
        })
        .or_else(|| composition.tracks.iter().find(|track| !track.locked))
        .map(|track| track.track_id.clone())
        .unwrap_or_default();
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
    state.source_warnings = vec![
        "son-temoin.mp4 · source illisible (fixture synthétique : aucune piste vidéo)".into(),
    ];
    state.selected_source_ids = state
        .sources
        .iter()
        .map(|source| source.asset.asset_id.clone())
        .collect();
    state.source_selection_initialized = true;
    state.voice_analysis_complete = true;
    state.voice_analysis_revision = Some(editor.edit_revision());
    state.voice_range = Some((
        state.start_us,
        state
            .start_us
            .saturating_add((state.duration_seconds * 1_000_000.0).round() as i64),
    ));
    state.open = true;
}

pub(super) fn show_broll_assembly_modal(
    ctx: &egui::Context,
    editor: &mut CompositionEditorState,
    state: &mut BrollAssemblyUiState,
) {
    poll_broll_workers(editor, state, ctx);
    if !state.open {
        return;
    }
    let Some(composition) = editor.active.as_ref().cloned() else {
        state.error = Some("Aucune composition active ne peut recevoir les B-rolls.".into());
        return;
    };
    if composition.project_id != state.project_id
        || composition.composition_id != state.composition_id
    {
        state.error = Some("Le projet ou le montage actif a changé. Ferme la fenêtre puis rouvre-la depuis la composition voulue.".into());
    }
    ensure_voice_analysis(state, &composition, editor.edit_revision(), ctx);
    let selected_sources = state
        .sources
        .iter()
        .filter(|source| state.selected_source_ids.contains(&source.asset.asset_id))
        .cloned()
        .collect::<Vec<_>>();
    let options = plan_options(state, editor);
    let mut planning_warnings = state.source_warnings.clone();
    if let Some(error) = state.voice_error.as_ref() {
        planning_warnings.push(format!("Analyse voix indisponible : {error}"));
    }
    let preview = if selected_sources.is_empty() {
        Err("Sélectionne au moins une source vidéo valide.".to_owned())
    } else {
        build_broll_plan(
            &composition,
            &selected_sources,
            &options,
            &state.voice_pause_ends_us,
            &planning_warnings,
        )
    };
    let viewport = ctx.content_rect().size();
    let modal_width = (viewport.x - 48.0).clamp(720.0, 1072.0);
    let modal_height = (viewport.y - 48.0).clamp(520.0, 698.0);
    egui::Modal::new(egui::Id::new("studio-broll-assembly-modal"))
        .backdrop_color(theme::BACKDROP)
        .frame(
            egui::Frame::new()
                .fill(theme::PANEL)
                .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
                .corner_radius(egui::CornerRadius::same(10))
                .inner_margin(egui::Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(modal_width);
            ui.set_max_height(modal_height);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.heading(
                            egui::RichText::new("HABILLAGE B-ROLL RAPIDE")
                                .size(18.0)
                                .strong()
                                .color(theme::TEXT),
                        );
                        ui.label(
                            egui::RichText::new("Studio de montage · Composition active")
                                .small()
                                .color(theme::TEXT_MUTED),
                        );
                    });
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            if ui
                                .add_enabled(
                                    state.apply_receiver.is_none(),
                                    egui::Button::new("Fermer"),
                                )
                                .clicked()
                            {
                                state.open = false;
                            }
                        },
                    );
                });
                ui.add_space(8.0);
                project_summary(ui, &composition, state);
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .id_salt("studio-broll-modal-scroll")
                    .auto_shrink([false, false])
                    .max_height((modal_height - 146.0).max(320.0))
                    .show(ui, |ui| {
                        source_section(ui, state, &composition, ctx);
                        ui.add_space(10.0);
                        strategy_section(ui, state, &options);
                        ui.add_space(10.0);
                        destination_section(ui, state, &composition);
                        ui.add_space(10.0);
                        preview_section(ui, state, preview.as_ref());
                    });
                ui.add_space(7.0);
                if let Some(error) = state.error.as_deref() {
                    ui.colored_label(theme::ERROR, error);
                }
                if let Some(notice) = state.notice.as_deref() {
                    ui.colored_label(theme::ACCENT, notice);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Application en une opération · Annuler avec Ctrl+Z")
                            .small()
                            .color(theme::TEXT_MUTED),
                    );
                    ui.with_layout(
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            let valid_context = editor.edit_revision() == state.edit_revision
                                && composition.project_id == state.project_id
                                && composition.composition_id == state.composition_id;
                            let can_apply = valid_context
                                && state.apply_receiver.is_none()
                                && !state.source_loading
                                && !state.voice_analyzing
                                && !state.file_dialog_pending
                                && preview.is_ok();
                            let label = if state.apply_receiver.is_some() {
                                "Analyse et préparation…"
                            } else {
                                "APPLIQUER"
                            };
                            let apply = ui.add_enabled(
                                can_apply,
                                egui::Button::new(egui::RichText::new(label).strong().color(theme::ON_ACCENT))
                                    .fill(theme::ACCENT)
                                    .stroke(egui::Stroke::NONE),
                            );
                            let apply = if let Ok(plan) = preview.as_ref() {
                                apply.on_hover_text(format!(
                                    "Insérer {} clips · {:.1} s couvertes",
                                    plan.clips.len(),
                                    plan.coverage_us as f64 / 1_000_000.0,
                                ))
                            } else {
                                apply
                            };
                            if can_apply && apply.clicked() {
                                start_apply(state, editor, &composition, ctx);
                            }
                            if ui
                                .add_enabled(
                                    state.apply_receiver.is_none(),
                                    egui::Button::new("Annuler"),
                                )
                                .clicked()
                            {
                                state.open = false;
                            }
                        },
                    );
                });
            });
        });
}

fn project_summary(
    ui: &mut egui::Ui,
    composition: &crate::editing_studio::Composition,
    state: &BrollAssemblyUiState,
) {
    egui::Frame::new()
        .fill(theme::INPUT_BG)
        .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.vertical(|ui| {
                    section_label(ui, "COMPOSITION ACTIVE");
                    ui.label(egui::RichText::new(&composition.name).color(theme::TEXT));
                });
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    section_label(ui, "COUVERTURE DEMANDÉE");
                    let start = if matches!(&state.strategy, BrollPacingStrategy::FillSelection) {
                        ui.label(
                            state
                                .open
                                .then_some("Plage In/Out de la timeline")
                                .unwrap_or_default(),
                        );
                        return;
                    } else {
                        state.start_us
                    };
                    ui.label(format!(
                        "{} → {} · {:.1} s",
                        format_time(start),
                        format_time(start.saturating_add((state.duration_seconds * 1_000_000.0).round() as i64)),
                        state.duration_seconds,
                    ));
                });
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    section_label(ui, "FORMAT");
                    ui.label(format!("{} × {}", composition.width, composition.height));
                });
            });
        });
}

fn source_section(
    ui: &mut egui::Ui,
    state: &mut BrollAssemblyUiState,
    composition: &crate::editing_studio::Composition,
    ctx: &egui::Context,
) {
    ui.horizontal(|ui| {
        section_label(ui, "01  SOURCES VIDÉO");
        ui.label(
            egui::RichText::new(format!(
                "{} sélectionnées / {} disponibles",
                state.selected_source_ids.len(),
                state.sources.len()
            ))
            .small()
            .color(theme::TEXT_MUTED),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let add = ui.add_enabled(
                !state.file_dialog_pending && state.apply_receiver.is_none(),
                egui::Button::new("＋ Ajouter des fichiers…"),
            );
            if add.clicked() {
                start_file_dialog(state, ctx);
            }
        });
    });
    ui.add_space(5.0);
    if state.source_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Analyse des sources vidéo et des changements de scène…");
        });
    }
    if let Some(error) = state.source_error.as_deref() {
        ui.colored_label(theme::ERROR, error);
    }
    if state.sources.is_empty() && !state.source_loading && state.source_error.is_none() {
        ui.label("Aucune vidéo disponible. Ajoute un fichier ou importe d’abord des rushes dans Médias.");
    }
    let available_width = ui.available_width();
    let columns = if available_width >= 960.0 { 3 } else if available_width >= 620.0 { 2 } else { 1 };
    egui::Grid::new("studio-broll-source-grid")
        .num_columns(columns)
        .spacing(egui::vec2(8.0, 7.0))
        .show(ui, |ui| {
            for (index, source) in state.sources.iter().enumerate() {
                let selected = state.selected_source_ids.contains(&source.asset.asset_id);
                let mut next_selected = selected;
                egui::Frame::new()
                    .fill(if selected { theme::PANEL_RAISED } else { theme::INPUT_BG })
                    .stroke(egui::Stroke::new(
                        1.0,
                        if selected { theme::ACCENT } else { theme::SEPARATOR },
                    ))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(7))
                    .show(ui, |ui| {
                        ui.set_min_width(((available_width - 16.0) / columns as f32).max(190.0));
                        ui.horizontal(|ui| {
                            source_thumbnail(ui, source);
                            ui.vertical(|ui| {
                                ui.checkbox(&mut next_selected, &source.asset.name);
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} × {} · {:.1} s",
                                        source.asset.width,
                                        source.asset.height,
                                        source.asset.duration_us as f64 / 1_000_000.0,
                                    ))
                                    .small()
                                    .color(theme::TEXT_MUTED),
                                );
                                let source_root = source.asset.path.contains("01_sources")
                                    && source.asset.path.contains("b-roll");
                                ui.label(
                                    egui::RichText::new(if source_root {
                                        "Hub média · prêt"
                                    } else {
                                        "Studio · prêt"
                                    })
                                    .small()
                                    .color(theme::ACCENT),
                                );
                            });
                        });
                    });
                if next_selected != selected {
                    if next_selected {
                        state.selected_source_ids.insert(source.asset.asset_id.clone());
                    } else {
                        state.selected_source_ids.remove(&source.asset.asset_id);
                    }
                }
                if index % columns == columns - 1 {
                    ui.end_row();
                }
            }
        });
    if !state.source_warnings.is_empty() {
        for warning in state.source_warnings.iter().take(3) {
            ui.horizontal_wrapped(|ui| {
                if is_non_exploitable_source_warning(warning) {
                    ui.label(
                        egui::RichText::new("[Non exploitable]")
                            .small()
                            .strong()
                            .color(theme::ERROR),
                    );
                    ui.colored_label(theme::ERROR, warning);
                } else {
                    ui.colored_label(theme::WARNING, warning);
                }
            });
        }
        if state.source_warnings.len() > 3 {
            ui.small(format!("{} avertissements au total.", state.source_warnings.len()));
        }
    }
    let _ = composition;
}

fn is_non_exploitable_source_warning(warning: &str) -> bool {
    [
        "source inaccessible",
        "format vidéo non pris en charge",
        "taille ou type de fichier invalide",
        "source illisible",
        "empreinte impossible",
        "le média a changé depuis son ajout",
        "trop court après exclusion des marges",
        "non exploitable",
    ]
    .iter()
    .any(|marker| warning.contains(marker))
}

fn source_thumbnail(ui: &mut egui::Ui, source: &BrollSource) {
    let rect_size = egui::vec2(70.0, 56.0);
    let (rect, _) = ui.allocate_exact_size(rect_size, egui::Sense::hover());
    let color = if source.asset.width >= source.asset.height {
        egui::Color32::from_rgb(58, 82, 71)
    } else {
        egui::Color32::from_rgb(54, 68, 81)
    };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(4), color);
    let ground = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.center().y),
        egui::pos2(rect.right(), rect.bottom()),
    );
    ui.painter().rect_filled(
        ground,
        egui::CornerRadius::same(4),
        egui::Color32::from_rgb(36, 55, 49),
    );
    ui.painter().circle_filled(rect.center(), 8.0, theme::BACKDROP);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "▶",
        egui::FontId::proportional(10.0),
        theme::TEXT,
    );
}

fn strategy_section(
    ui: &mut egui::Ui,
    state: &mut BrollAssemblyUiState,
    options: &BrollPlanOptions,
) {
    section_label(ui, "02  STRATÉGIE DE CADENCE");
    ui.add_space(5.0);
    let widths = ui.available_width();
    let cols = if widths < 760.0 { 1 } else { 3 };
    ui.columns(cols, |columns| {
        let definitions = [
            ("Voix off / pauses", "Suit la narration et les respirations", BrollPacingStrategy::VoiceSync),
            ("Cadence dynamique", "Tempo alterné avec accélération", BrollPacingStrategy::CadenceUs { cadence_us: 1_500_000 }),
            ("Remplir la sélection", "Reste strictement entre In et Out", BrollPacingStrategy::FillSelection),
        ];
        for (index, column) in columns.iter_mut().enumerate() {
            let (title, detail, strategy) = &definitions[index];
            let selected = matches!(
                (&state.strategy, strategy),
                (BrollPacingStrategy::VoiceSync, BrollPacingStrategy::VoiceSync)
                    | (BrollPacingStrategy::CadenceUs { .. }, BrollPacingStrategy::CadenceUs { .. })
                    | (BrollPacingStrategy::FillSelection, BrollPacingStrategy::FillSelection)
            );
            let frame = egui::Frame::new()
                .fill(if selected {
                    egui::Color32::from_rgb(32, 56, 58)
                } else {
                    theme::PANEL_RAISED
                })
                .stroke(egui::Stroke::new(
                    1.0,
                    if selected { theme::ACCENT } else { theme::SEPARATOR },
                ))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::same(9));
            frame.show(column, |ui| {
                let response = ui.add_sized(
                    [ui.available_width(), 24.0],
                    egui::Button::new(egui::RichText::new(*title).strong().color(theme::TEXT))
                        .fill(egui::Color32::TRANSPARENT)
                        .stroke(egui::Stroke::NONE),
                );
                if response.clicked() {
                    state.strategy = strategy.clone();
                    if let BrollPacingStrategy::CadenceUs { .. } = strategy {
                        state.strategy = BrollPacingStrategy::CadenceUs {
                            cadence_us: (state.cadence_seconds * 1_000_000.0).round() as i64,
                        };
                    }
                }
                ui.label(egui::RichText::new(*detail).small().color(theme::TEXT_MUTED));
                if index == 1 {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Cible").small().color(theme::TEXT_MUTED));
                        let changed = ui
                            .add(egui::DragValue::new(&mut state.cadence_seconds).range(0.6..=5.0).speed(0.1).suffix(" s"))
                            .changed();
                        if changed
                            && matches!(&state.strategy, BrollPacingStrategy::CadenceUs { .. })
                        {
                            state.strategy = BrollPacingStrategy::CadenceUs {
                                cadence_us: (state.cadence_seconds * 1_000_000.0).round() as i64,
                            };
                        }
                    });
                } else if index == 0 {
                    ui.label(egui::RichText::new(if state.voice_analyzing {
                        "Analyse des respirations…"
                    } else if state.voice_pause_ends_us.is_empty() {
                        "Cadence de secours si aucune pause"
                    } else {
                        "Pauses détectées · seuil −36 dB"
                    }).small().color(theme::TEXT_MUTED));
                } else {
                    let selection_ready = options.fill_selection.is_some();
                    ui.label(egui::RichText::new(if selection_ready {
                        "Plage In/Out prête"
                    } else {
                        "Marque In et Out sur la timeline"
                    }).small().color(if selection_ready { theme::ACCENT } else { theme::WARNING }));
                }
            });
        }
    });
    if matches!(&state.strategy, BrollPacingStrategy::VoiceSync)
        && let Some(error) = state.voice_error.as_deref()
    {
        ui.colored_label(theme::WARNING, format!("La voix ne peut pas être analysée : {error}"));
    }
}

fn destination_section(
    ui: &mut egui::Ui,
    state: &mut BrollAssemblyUiState,
    composition: &crate::editing_studio::Composition,
) {
    section_label(ui, "03  DESTINATION ET CADRAGE");
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("PISTE CIBLE").small().color(theme::TEXT_MUTED));
        egui::ComboBox::from_id_salt("broll-target-track")
            .selected_text(
                composition
                    .tracks
                    .iter()
                    .find(|track| track.track_id == state.target_track_id)
                    .map(|track| track.name.as_str())
                    .unwrap_or("Choisir une piste"),
            )
            .show_ui(ui, |ui| {
                for track in composition.tracks.iter().filter(|track| !track.locked) {
                    ui.selectable_value(
                        &mut state.target_track_id,
                        track.track_id.clone(),
                        &track.name,
                    );
                }
            });
        if !matches!(&state.strategy, BrollPacingStrategy::FillSelection) {
            ui.label(egui::RichText::new("DÉBUT").small().color(theme::TEXT_MUTED));
            ui.add(
                egui::DragValue::new(&mut state.start_us)
                    .range(0..=crate::editing_studio::MAX_COMPOSITION_DURATION_US)
                    .speed(250_000)
                    .custom_formatter(|value, _| format!("{:.2} s", value / 1_000_000.0))
                    .custom_parser(|value| value.trim_end_matches(" s").parse::<f64>().ok().map(|seconds| seconds * 1_000_000.0)),
            );
            ui.label(egui::RichText::new("DURÉE").small().color(theme::TEXT_MUTED));
            ui.add(
                egui::DragValue::new(&mut state.duration_seconds)
                    .range(0.1..=21_600.0)
                    .speed(0.1)
                    .suffix(" s"),
            );
        }
        ui.label(egui::RichText::new("MISE À L’ÉCHELLE").small().color(theme::TEXT_MUTED));
        egui::ComboBox::from_id_salt("broll-scaling-mode")
            .selected_text(match state.scaling_mode {
                VideoScalingMode::CenterCrop => "Recadrage centré",
                VideoScalingMode::FitBlurBackdrop => "Ajuster avec fond flou",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut state.scaling_mode,
                    VideoScalingMode::CenterCrop,
                    "Recadrage centré",
                );
                ui.selectable_value(
                    &mut state.scaling_mode,
                    VideoScalingMode::FitBlurBackdrop,
                    "Ajuster avec fond flou",
                );
            });
        ui.label(egui::RichText::new("SOURCES COURTES").small().color(theme::TEXT_MUTED));
        egui::ComboBox::from_id_salt("broll-under-supply")
            .selected_text(match state.under_supply {
                BrollUnderSupply::Loop => "Boucler",
                BrollUnderSupply::Partial => "Couverture partielle",
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut state.under_supply, BrollUnderSupply::Loop, "Boucler");
                ui.selectable_value(&mut state.under_supply, BrollUnderSupply::Partial, "Couverture partielle");
            });
    });
}

fn preview_section(
    ui: &mut egui::Ui,
    state: &BrollAssemblyUiState,
    preview: Result<&crate::editing_studio::BrollPlan, &String>,
) {
    ui.horizontal(|ui| {
        section_label(ui, "APERÇU D’IMPLANTATION");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if matches!(&state.strategy, BrollPacingStrategy::VoiceSync) {
                ui.label(egui::RichText::new(if state.voice_analyzing {
                    "Analyse des pauses en cours"
                } else if state.voice_pause_ends_us.is_empty() {
                    "Voix non analysée · cadence de secours"
                } else {
                    "Pauses de voix détectées · −36 dB"
                }).small().color(theme::TEXT_MUTED));
            }
        });
    });
    ui.add_space(5.0);
    egui::Frame::new()
        .fill(theme::INPUT_BG)
        .stroke(egui::Stroke::new(1.0, theme::SEPARATOR))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| match preview {
            Ok(plan) => {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format_time(plan.start_us)).small().color(theme::TEXT_MUTED));
                    ui.add_space(6.0);
                    let strip_width = (ui.available_width() - 44.0).max(0.0);
                    let strip_height = 28.0;
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(strip_width, strip_height),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(rect, egui::CornerRadius::same(4), theme::CANVAS);
                    let total_us = plan.requested_duration_us.max(1) as f32;
                    for clip in &plan.clips {
                        let x0 = ((clip.start_us - plan.start_us) as f32 / total_us) * rect.width();
                        let x1 = (((clip.start_us - plan.start_us + clip.duration_us) as f32 / total_us)
                            * rect.width()).min(rect.width());
                        let clip_rect = egui::Rect::from_min_max(
                            egui::pos2(rect.left() + x0, rect.top()),
                            egui::pos2(rect.left() + x1, rect.bottom()),
                        );
                        let color = if plan.clips.iter().position(|item| item.clip_id == clip.clip_id).unwrap_or(0) % 2 == 0 {
                            egui::Color32::from_rgb(9, 102, 109)
                        } else {
                            egui::Color32::from_rgb(38, 90, 69)
                        };
                        ui.painter().rect_filled(clip_rect.shrink(1.0), egui::CornerRadius::same(3), color);
                        if clip_rect.width() > 52.0 {
                            ui.painter().text(
                                clip_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                short_name(&clip.source_name),
                                egui::FontId::proportional(10.0),
                                theme::TEXT,
                            );
                        }
                    }
                    ui.add_space(6.0);
                    ui.label(egui::RichText::new(format_time(plan.requested_end_us)).small().color(theme::TEXT_MUTED));
                });
                ui.add_space(5.0);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        theme::ACCENT,
                        format!(
                            "Couverture calculée : {:.1} s / {:.1} s",
                            plan.coverage_us as f64 / 1_000_000.0,
                            plan.requested_duration_us as f64 / 1_000_000.0
                        ),
                    );
                    ui.add_space(10.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "{} plans · durée variable · rotation équilibrée · marges source 0,5 s",
                            plan.clips.len()
                        ))
                        .small()
                        .color(theme::TEXT_MUTED),
                    );
                });
                for warning in plan
                    .warnings
                    .iter()
                    .filter(|warning| !is_non_exploitable_source_warning(warning))
                    .take(2)
                {
                    ui.colored_label(theme::WARNING, warning);
                }
            }
            Err(error) => {
                ui.colored_label(theme::WARNING, error);
            }
        });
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
                    state.selected_source_ids.retain(|id| {
                        sources.iter().any(|source| source.asset.asset_id == *id)
                    });
                    for extra in &state.extra_paths {
                        if let Ok(canonical) = extra.canonicalize()
                            && let Some(source) = sources.iter().find(|source| {
                                PathBuf::from(&source.asset.path)
                                    .canonicalize()
                                    .is_ok_and(|path| path == canonical)
                            })
                        {
                            state.selected_source_ids.insert(source.asset.asset_id.clone());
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
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
        }
    }
    if let Some(receiver) = state.voice_receiver.as_ref() {
        let current_range = (
            state.start_us.max(0),
            state.start_us.max(0)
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
                    state.voice_error = Some("L’analyse des pauses vocales s’est interrompue.".into());
                } else {
                    clear_stale_voice_analysis(state);
                }
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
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
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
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
                        state.open = false;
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
                state.error = Some("La préparation de l’assemblage B-roll s’est interrompue.".into());
                ctx.request_repaint();
            }
            Err(TryRecvError::Empty) => ctx.request_repaint_after(std::time::Duration::from_millis(120)),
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
        state.source_error = Some(format!("Impossible de démarrer l’analyse des sources : {error}"));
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
        state.start_us.max(0)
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
        state.voice_error = Some(format!("Impossible de démarrer l’analyse de la voix : {error}"));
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
        state.error = Some(format!("Impossible d’ouvrir le sélecteur de fichiers : {error}"));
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
        state.error = Some(format!("Impossible de démarrer l’assemblage B-roll : {error}"));
    }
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
            .color(theme::TEXT),
    );
}

fn format_time(time_us: i64) -> String {
    let seconds = (time_us.max(0) / 1_000_000) as u64;
    let frames = ((time_us.max(0) % 1_000_000) / 10_000) as u64;
    format!("{:02}:{:02}:{:02}.{:02}", seconds / 3600, (seconds / 60) % 60, seconds % 60, frames)
}

fn short_name(name: &str) -> String {
    let path = PathBuf::from(name);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(name);
    stem.chars().take(12).collect()
}

#[cfg(test)]
mod tests {
    use super::is_non_exploitable_source_warning;

    #[test]
    fn unusable_broll_sources_get_a_rejection_badge_but_analysis_warnings_do_not() {
        assert!(is_non_exploitable_source_warning(
            "plan.mp4 · source illisible (aucun flux vidéo)"
        ));
        assert!(is_non_exploitable_source_warning(
            "plan.mp4 · format vidéo non pris en charge"
        ));
        assert!(!is_non_exploitable_source_warning(
            "plan.mp4 · détection de scène indisponible"
        ));
    }
}
