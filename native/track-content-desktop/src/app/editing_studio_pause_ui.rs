use super::editing_studio_theme::*;
use super::egui;
use crate::editing_studio::Workspace;

pub(super) fn pause_review_panel(ui: &mut egui::Ui, workspace: &mut Workspace) {
    let Some(clip_id) = workspace.composition.selected_clip_id.clone() else {
        return;
    };
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let selected = composition
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == clip_id)
        .map(|clip| {
            (
                clip.asset_id.as_str(),
                clip.track_id.as_str(),
                "AUDIO",
                clip.gain <= 0.0,
            )
        })
        .or_else(|| {
            composition
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == clip_id)
                .map(|clip| {
                    (
                        clip.asset_id.as_str(),
                        clip.track_id.as_str(),
                        "VIDÉO",
                        composition
                            .source_audio_muted_clip_ids
                            .contains(&clip.clip_id),
                    )
                })
        });
    let Some((asset_id, track_id, media_label, source_muted)) = selected else {
        return;
    };
    let asset_name = composition.asset(asset_id).map_or_else(
        || "Média source introuvable".to_owned(),
        |asset| asset.name.clone(),
    );
    let track_locked = composition.track_is_locked(track_id);
    let track_muted = composition
        .tracks
        .iter()
        .find(|track| track.track_id == track_id)
        .is_some_and(|track| track.muted);
    let mut seek_to_seconds = None;

    ui.add_space(10.0);
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("PAUSES DU CLIP")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(3.0);
            ui.label(
                egui::RichText::new(format!("{media_label} · {asset_name}"))
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
            );
            ui.add_space(6.0);
            let state = &mut workspace.composition_silence;
            ui.add_enabled_ui(!state.is_running(), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new("Seuil").size(TEXT_SMALL).color(TEXT_MUTED()));
                        ui.add(
                            egui::DragValue::new(&mut state.threshold_db)
                                .speed(0.5)
                                .range(-60.0..=-6.0)
                                .min_decimals(0)
                                .max_decimals(1)
                                .suffix(" dB"),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Durée min.")
                                .size(TEXT_SMALL)
                                .color(TEXT_MUTED()),
                        );
                        ui.add(
                            egui::DragValue::new(&mut state.minimum_silence_seconds)
                                .speed(0.05)
                                .range(0.20..=5.0)
                                .min_decimals(2)
                                .max_decimals(2)
                                .suffix(" s"),
                        );
                    });
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new("Garder au bord")
                                .size(TEXT_SMALL)
                                .color(TEXT_MUTED()),
                        );
                        ui.add(
                            egui::DragValue::new(&mut state.edge_padding_seconds)
                                .speed(0.01)
                                .range(0.0..=0.50)
                                .min_decimals(2)
                                .max_decimals(2)
                                .suffix(" s"),
                        );
                    });
                });
            });
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Détecte le niveau du fichier source avant le gain et la sourdine. Seule la première piste audio de la source est analysée.",
                )
                .size(TEXT_BODY)
                .color(TEXT_MUTED()),
            );
            ui.label(
                egui::RichText::new(
                    "C’est une détection de niveau sonore : les mots parlés comme « euh » ne sont pas des silences.",
                )
                .size(TEXT_BODY)
                .color(TEXT_MUTED()),
            );
            if source_muted || track_muted {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Le son est muet dans le montage; l’analyse porte quand même sur le fichier source.",
                );
            }
            ui.add_space(6.0);

            let running = state.is_running();
            let analyze = ui.add_enabled(
                !running
                    && !workspace.composition.read_only()
                    && !workspace.composition.media_import_pending(),
                egui::Button::new("Analyser les pauses")
                    .min_size(egui::vec2(ui.available_width(), 28.0))
                    .fill(PANEL_HEADER())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR())),
            );
            if analyze.clicked() {
                if let Err(error) = state.start_analysis(
                    &workspace.composition,
                    &workspace.project_id,
                ) {
                    state.error = Some(error);
                }
            }
            if running {
                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(
                        egui::RichText::new(&state.progress)
                            .size(TEXT_SMALL)
                            .color(TEXT_MUTED()),
                    );
                    if !state.is_cancelling()
                        && ui.small_button("Annuler").on_hover_text(
                            "Arrêter l’analyse locale ou la vérification du fichier source.",
                        ).clicked()
                    {
                        state.cancel_operation();
                    }
                });
            } else if !state.progress.is_empty() {
                ui.add_space(4.0);
                ui.small(&state.progress);
            }
            if let Some(error) = state.error.clone() {
                ui.add_space(5.0);
                ui.colored_label(egui::Color32::from_rgb(210, 83, 83), error);
            }

            let Some(review) = state.review().cloned() else {
                if track_locked {
                    ui.add_space(4.0);
                    ui.small("La piste est verrouillée; l’analyse reste possible, mais pas la coupe.");
                }
                return;
            };
            let current = state.result_is_current(&workspace.composition, &workspace.project_id);
            if !current {
                ui.add_space(5.0);
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Le clip, la composition ou les réglages ont changé. Relance l’analyse.",
                );
            }
            ui.add_space(7.0);
            if review.ranges.is_empty() {
                ui.label("Aucune pause assez longue détectée avec ces réglages.");
                return;
            }
            let selected_count = state.selected_ranges().len();
            let selected_total = state.selected_total_us();
            let total_detected_text = format_decimal(
                review.total_removed_us as f64 / 1_000_000.0,
                " s",
            );
            let total_selected_text =
                format_decimal(selected_total as f64 / 1_000_000.0, " s");
            ui.label(
                egui::RichText::new(format!(
                    "{} plages détectées · {total_detected_text} au total · {total_selected_text} sélectionnées",
                    review.ranges.len(),
                ))
                .strong()
                .color(TEXT()),
            );
            ui.add_enabled_ui(!running, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.small_button("Tout cocher").clicked() {
                        state.set_all_ranges_included(true);
                    }
                    if ui.small_button("Tout décocher").clicked() {
                        state.set_all_ranges_included(false);
                    }
                    ui.small("Les plages cochées seront retirées.");
                });
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .id_salt(("studio-pause-review", clip_id.as_str()))
                .max_height(150.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for (index, (start_us, end_us)) in review.ranges.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.add_enabled_ui(!running, |ui| {
                                let mut included = state.range_is_included(index);
                                if ui.checkbox(&mut included, "").changed() {
                                    state.set_range_included(index, included);
                                }
                            });
                            let seek = ui
                                .small_button(format!(
                                    "{} – {}",
                                    timestamp(*start_us),
                                    timestamp(*end_us)
                                ))
                                .on_hover_text("Placer le curseur au début de cette plage pour l’écouter.")
                                .clicked();
                            if seek {
                                seek_to_seconds = Some(*start_us as f64 / 1_000_000.0);
                            }
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.small(format_decimal(
                                        end_us.saturating_sub(*start_us) as f64 / 1_000_000.0,
                                        " s",
                                    ));
                                },
                            );
                        });
                    }
                });

            let ranges = state.selected_ranges();
            let locked_tracks = locked_tracks_affected(composition, &ranges);
            let sequence_conflict = ranges_touch_sequence(composition, &ranges);
            let audio_treatment_conflict =
                composition.ripple_would_disrupt_audio_treatment(&ranges);
            let full_clip_removal = state.selection_covers_entire_clip();
            if full_clip_removal {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Les plages cochées retireraient tout le clip sélectionné.",
                );
                let mut confirmed = state.full_clip_removal_confirmed();
                if ui
                    .add_enabled(
                        !running,
                        egui::Checkbox::new(&mut confirmed, "Confirmer le retrait complet du clip"),
                    )
                    .changed()
                {
                    state.set_full_clip_removal_confirmed(confirmed);
                }
            }
            if sequence_conflict {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Une plage traverse une séquence narrative. Le ripple est bloqué; ajuste d’abord la séquence, puis relance l’analyse.",
                );
            } else if !locked_tracks.is_empty() {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    format!(
                        "Ripple bloqué par une piste verrouillée : {}.",
                        locked_tracks.join(", ")
                    ),
                );
            } else if audio_treatment_conflict {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Le ripple toucherait un clip avec ancrage, enveloppe ou ducking audio. Désactive ce traitement avant de couper.",
                );
            } else {
                ui.add_space(3.0);
                ui.label(
                    egui::RichText::new(
                        "Le ripple coupe aussi les éléments qui traversent ces plages et décale les suivants sur les pistes concernées.",
                    )
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
                );
            }
            let can_apply = current
                && !track_locked
                && !ranges.is_empty()
                && selected_count > 0
                && !sequence_conflict
                && locked_tracks.is_empty()
                && !audio_treatment_conflict
                && !workspace.composition.read_only()
                && !workspace.composition.media_import_pending()
                && !running
                && (!full_clip_removal || state.full_clip_removal_confirmed());
            ui.add_space(6.0);
            let apply = ui.add_enabled(
                can_apply,
                egui::Button::new(format!("Appliquer {selected_count} coupes"))
                    .min_size(egui::vec2(ui.available_width(), 30.0))
                    .fill(if can_apply { ACCENT() } else { PANEL_HEADER() })
                    .stroke(egui::Stroke::new(1.0, SEPARATOR())),
            );
            if apply.clicked() {
                if let Err(error) = state.request_apply(
                    &workspace.composition,
                    &workspace.project_id,
                ) {
                    state.error = Some(error);
                }
            }
            if full_clip_removal && !state.full_clip_removal_confirmed() {
                ui.small("Confirme le retrait complet avant d’appliquer ces coupes.");
            } else if !can_apply
                && current
                && !track_locked
                && !sequence_conflict
                && locked_tracks.is_empty()
                && !audio_treatment_conflict
                && !running
            {
                ui.small("Choisis au moins une plage et vérifie qu’aucune importation n’est en cours.");
            }
        });
    if let Some(seconds) = seek_to_seconds {
        super::editing_studio_rush_ui::seek(workspace, seconds);
    }
}

fn locked_tracks_affected(
    composition: &crate::editing_studio::Composition,
    ranges: &[(i64, i64)],
) -> Vec<String> {
    let Some(first_start_us) = ranges.iter().map(|range| range.0).min() else {
        return Vec::new();
    };
    composition
        .tracks
        .iter()
        .filter(|track| {
            composition.track_is_locked(&track.track_id)
                && (composition.video_clips.iter().any(|clip| {
                    clip.track_id == track.track_id
                        && clip.start_us.saturating_add(clip.duration_us) > first_start_us
                }) || composition.image_clips.iter().any(|clip| {
                    clip.track_id == track.track_id
                        && clip.start_us.saturating_add(clip.duration_us) > first_start_us
                }) || composition.audio_clips.iter().any(|clip| {
                    clip.track_id == track.track_id
                        && clip.start_us.saturating_add(clip.duration_us) > first_start_us
                }) || composition.text_clips.iter().any(|clip| {
                    clip.track_id == track.track_id
                        && clip.start_us.saturating_add(clip.duration_us) > first_start_us
                }))
        })
        .map(|track| track.name.clone())
        .collect()
}

fn ranges_touch_sequence(
    composition: &crate::editing_studio::Composition,
    ranges: &[(i64, i64)],
) -> bool {
    composition.sequences.iter().any(|sequence| {
        let span = sequence
            .clip_ids
            .iter()
            .filter_map(|clip_id| composition.clip_timing_on_track(clip_id))
            .fold(None, |span: Option<(i64, i64)>, (start, duration, _)| {
                let end = start.saturating_add(duration);
                Some(span.map_or((start, end), |(min_start, max_end)| {
                    (min_start.min(start), max_end.max(end))
                }))
            });
        span.is_some_and(|(sequence_start, sequence_end)| {
            ranges
                .iter()
                .any(|(start, end)| *start < sequence_end && *end > sequence_start)
        })
    })
}

fn timestamp(time_us: i64) -> String {
    let milliseconds = time_us.max(0) as u64 / 1_000;
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds / 60_000) % 60;
    let seconds = (milliseconds / 1_000) % 60;
    let millis = milliseconds % 1_000;
    if hours > 0 {
        format!("{hours:02}:{minutes:02}:{seconds:02}.{millis:03}")
    } else {
        format!("{minutes:02}:{seconds:02}.{millis:03}")
    }
}

fn format_decimal(value: f64, suffix: &str) -> String {
    format!("{value:.2}{suffix}").replace('.', ",")
}
