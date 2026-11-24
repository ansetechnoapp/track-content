//! Workbench that groups the timeline's rhythm and image-generation tools.

use crate::editing_studio::{
    CompositionAssetKind, Workspace as StudioWorkspace,
    image_sequencer::{
        DEFAULT_SEQUENCER_CADENCE_US, MAX_SEQUENCER_CADENCE_US, MIN_SEQUENCER_CADENCE_US,
        SequencerLayout,
    },
};

use super::{
    app_state::{EditingStudioUiState, RhythmToolChoice},
    editing_studio_theme as theme, egui,
};

pub(super) fn generator_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let panel_width = ui.available_width().max(0.0);
    ui.vertical(|ui| {
        ui.label(
            egui::RichText::new("RYTHME & DYNAMIQUE")
                .small()
                .strong()
                .color(theme::TEXT_MUTED()),
        );
        #[cfg(windows)]
        ui.label(
            egui::RichText::new("Rythme & dynamique · B-roll, teaser animé et séquenceur d'images")
                .small()
                .color(theme::TEXT_MUTED()),
        );
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let tabs = [
                (
                    RhythmToolChoice::Broll,
                    "Habillage\nB-roll",
                    "Habillage B-roll",
                ),
                (
                    RhythmToolChoice::Recap,
                    "Teaser /\nRécapitulatif",
                    "Teaser / Récapitulatif",
                ),
                (
                    RhythmToolChoice::Sequencer,
                    "Séquenceur\nd'images",
                    "Séquenceur d'images",
                ),
            ];
            let tab_width = ((panel_width - 8.0) / 3.0).max(0.0);
            for (tool, label, tooltip) in tabs {
                let response = ui
                    .add_sized(
                        egui::vec2(tab_width, 40.0),
                        egui::Button::selectable(editor_ui.rhythm_tool == tool, label),
                    )
                    .on_hover_text(tooltip);
                if response.clicked() {
                    editor_ui.rhythm_tool = tool;
                    if tool == RhythmToolChoice::Recap {
                        editor_ui.recap.open = true;
                    }
                    ctx.request_repaint();
                }
            }
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(6.0);
        match editor_ui.rhythm_tool {
            RhythmToolChoice::Broll => super::editing_studio_broll_ui::rhythm_panel_ui(
                ui,
                ctx,
                &mut workspace.composition,
                &mut editor_ui.broll_assembly,
            ),
            RhythmToolChoice::Recap => super::editing_studio_recap_ui::recap_panel_ui(
                ui,
                ctx,
                &mut workspace.composition,
                &mut editor_ui.recap,
            ),
            RhythmToolChoice::Sequencer => {
                sequencer_panel_ui(ui, workspace, editor_ui);
            }
        }
    });
}

fn sequencer_panel_ui(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    let selected_sequence = workspace
        .composition
        .active
        .as_ref()
        .and_then(|composition| {
            workspace
                .composition
                .selected_clip_id
                .as_deref()
                .filter(|selected| {
                    composition
                        .image_sequencers
                        .iter()
                        .any(|instance| instance.instance_id == **selected)
                })
                .map(str::to_owned)
        });

    if selected_sequence.is_some() && !editor_ui.rhythm_sequencer_new_open {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("SÉQUENCEUR SÉLECTIONNÉ")
                    .small()
                    .strong()
                    .color(theme::TEXT_MUTED()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Nouvelle séquence").clicked() {
                    editor_ui.rhythm_sequencer_new_open = true;
                }
            });
        });
        egui::ScrollArea::vertical()
            .id_salt("studio-rhythm-selected-sequencer")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                super::editing_studio_sequencer_ui::sequencer_inspector(ui, workspace);
            });
        return;
    }

    if selected_sequence.is_some() {
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new("CRÉER UNE AUTRE SÉQUENCE")
                    .small()
                    .strong()
                    .color(theme::TEXT_MUTED()),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Paramètres sélectionnés").clicked() {
                    editor_ui.rhythm_sequencer_new_open = false;
                }
            });
        });
    } else {
        ui.label(
            egui::RichText::new("CRÉER UN SÉQUENCEUR D'IMAGES")
                .small()
                .strong()
                .color(theme::TEXT_MUTED()),
        );
    }

    egui::ScrollArea::vertical()
        .id_salt("studio-rhythm-create-sequencer")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let Some(composition) = workspace.composition.active.as_ref() else {
                ui.add_space(8.0);
                ui.label("Charge une composition pour choisir des images.");
                return;
            };

            let image_assets = composition
                .assets
                .iter()
                .filter(|asset| asset.kind == CompositionAssetKind::Image)
                .map(|asset| (asset.asset_id.clone(), asset.name.clone()))
                .collect::<Vec<_>>();
            let track_id = workspace
                .composition
                .selected_track_id
                .as_deref()
                .unwrap_or("track-v1");
            let track_locked = composition.track_is_locked(track_id);
            let mut selected_timeline_ids = selected_timeline_image_ids(workspace);
            if ui
                .button(format!(
                    "Reprendre la sélection de la timeline ({})",
                    selected_timeline_ids.len()
                ))
                .clicked()
                && !selected_timeline_ids.is_empty()
            {
                workspace.composition.selected_media_asset_ids.clear();
                workspace
                    .composition
                    .selected_media_asset_ids
                    .extend(selected_timeline_ids.drain(..));
            }
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("IMAGES DU MONTAGE")
                    .small()
                    .strong()
                    .color(theme::TEXT()),
            );
            if image_assets.is_empty() {
                ui.label(
                    egui::RichText::new("Aucune image importée dans cette composition.")
                        .small()
                        .color(theme::TEXT_MUTED()),
                );
            } else {
                for (asset_id, name) in &image_assets {
                    let mut selected = workspace
                        .composition
                        .selected_media_asset_ids
                        .contains(asset_id);
                    if ui.checkbox(&mut selected, name).changed() {
                        workspace
                            .composition
                            .toggle_media_asset_selection(asset_id, true);
                    }
                }
            }

            let selected_ids = image_assets
                .iter()
                .filter(|(asset_id, _)| {
                    workspace
                        .composition
                        .selected_media_asset_ids
                        .contains(asset_id)
                })
                .map(|(asset_id, _)| asset_id.clone())
                .collect::<Vec<_>>();
            ui.label(
                egui::RichText::new(format!(
                    "{} image(s) dans la nouvelle séquence",
                    selected_ids.len()
                ))
                .small()
                .color(theme::TEXT_MUTED()),
            );

            ui.add_space(8.0);
            ui.label(
                egui::RichText::new("MISE EN PAGE")
                    .small()
                    .strong()
                    .color(theme::TEXT()),
            );
            let layouts = [
                (SequencerLayout::FullBleed, "Plein écran", true),
                (SequencerLayout::DetailPair, "Hero + détails", true),
                (SequencerLayout::CollageThree, "Mosaïque 3", true),
                (SequencerLayout::SplitCompare, "Split A/B", true),
                (SequencerLayout::Filmstrip, "Pellicule", true),
                (SequencerLayout::AnnotatedCard, "Carte annotée", true),
                (SequencerLayout::TimelineAxis, "Chronologie", true),
                (SequencerLayout::ProofStats, "Preuve chiffrée", false),
                (SequencerLayout::RevealCta, "Révélation CTA", false),
            ];
            egui::Grid::new("studio-rhythm-sequencer-layouts")
                .num_columns(2)
                .spacing([6.0, 6.0])
                .show(ui, |ui| {
                    for (index, (layout, label, supported)) in layouts.iter().enumerate() {
                        let response = ui
                            .add_enabled(
                                *supported,
                                egui::Button::selectable(
                                    editor_ui.rhythm_sequencer_layout == *layout,
                                    *label,
                                )
                                .min_size(egui::vec2(112.0, 34.0)),
                            )
                            .on_disabled_hover_text(
                                "Ce layout attend les champs de contenu dédiés du modèle.",
                            );
                        if response.clicked() {
                            editor_ui.rhythm_sequencer_layout = *layout;
                        }
                        if index % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });

            let mut cadence_seconds = editor_ui
                .rhythm_sequencer_cadence_us
                .unwrap_or(DEFAULT_SEQUENCER_CADENCE_US)
                as f64
                / 1_000_000.0;
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Cadence par image");
                ui.add(
                    egui::Slider::new(
                        &mut cadence_seconds,
                        MIN_SEQUENCER_CADENCE_US as f64 / 1_000_000.0
                            ..=MAX_SEQUENCER_CADENCE_US as f64 / 1_000_000.0,
                    )
                    .step_by(0.05)
                    .suffix(" s"),
                );
            });
            editor_ui.rhythm_sequencer_cadence_us =
                Some((cadence_seconds * 1_000_000.0).round() as i64);

            let can_create = !workspace.composition.read_only()
                && !workspace.composition.media_import_pending()
                && !track_locked;
            ui.add_space(8.0);
            let create = ui
                .add_enabled(
                    can_create,
                    egui::Button::new(if selected_ids.is_empty() {
                        "Créer un séquenceur vide"
                    } else {
                        "Créer le séquenceur d'images"
                    })
                    .fill(theme::ACCENT())
                    .stroke(egui::Stroke::NONE),
                )
                .on_disabled_hover_text(if workspace.composition.read_only() {
                    "Le montage est en lecture seule."
                } else if workspace.composition.media_import_pending() {
                    "Attends la fin de l’import média en cours."
                } else {
                    "Déverrouille la piste sélectionnée pour créer le séquenceur."
                });
            if can_create && create.clicked() {
                let cadence_us = editor_ui
                    .rhythm_sequencer_cadence_us
                    .unwrap_or(DEFAULT_SEQUENCER_CADENCE_US);
                let created = workspace.composition.create_image_sequencer_with_config(
                    &selected_ids,
                    editor_ui.rhythm_sequencer_layout,
                    cadence_us,
                );
                if created {
                    editor_ui.rhythm_sequencer_new_open = false;
                }
            }
            if let Some(error) = workspace.composition.error.as_deref() {
                ui.colored_label(theme::ERROR(), error);
            }
            if let Some(notice) = workspace.composition.notice.as_deref() {
                ui.colored_label(theme::ACCENT(), notice);
            }
        });
}

fn selected_timeline_image_ids(workspace: &StudioWorkspace) -> Vec<String> {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return Vec::new();
    };
    let selected = &workspace.composition.selected_clip_ids;
    let mut clips = composition
        .image_clips
        .iter()
        .filter(|clip| selected.contains(&clip.clip_id))
        .collect::<Vec<_>>();
    if clips.is_empty() {
        if let Some(primary) = workspace.composition.selected_clip_id.as_deref() {
            clips.extend(
                composition
                    .image_clips
                    .iter()
                    .filter(|clip| clip.clip_id == primary),
            );
        }
    }
    clips.sort_by_key(|clip| (clip.start_us, clip.clip_id.as_str()));
    clips
        .into_iter()
        .map(|clip| clip.asset_id.clone())
        .fold(Vec::new(), |mut ids, asset_id| {
            if !ids.contains(&asset_id) {
                ids.push(asset_id);
            }
            ids
        })
}
