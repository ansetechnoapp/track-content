//! Review and application UI for native local speech classification.

use super::editing_studio_theme::*;
use super::egui;
use crate::editing_studio::{CompositionSpeechJobState, SpeechTrackCategory, Workspace};

const SPEECH_REVIEW_PAGE_SIZE: usize = 25;

pub(super) fn running_status_ui(ui: &mut egui::Ui, workspace: &mut Workspace) {
    if !workspace.composition_speech.is_running() {
        return;
    }
    let cancel_label =
        if workspace.composition_speech.state() == CompositionSpeechJobState::VerifyingSource {
            "Annuler la vérification"
        } else {
            "Annuler l’analyse"
        };
    egui::Frame::new()
        .fill(PANEL())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(7))
        .inner_margin(egui::Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(
                    egui::RichText::new(format!(
                        "Analyse locale du clip sélectionné · {}",
                        workspace.composition_speech.progress
                    ))
                    .color(TEXT()),
                );
                if ui.small_button(cancel_label).clicked() {
                    workspace.composition_speech.cancel();
                }
            });
            ui.small(
                "Le résultat restera lié au clip analysé; ouvre Montage vidéo pour le vérifier.",
            );
        });
}

pub(super) fn classification_panel(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    in_montage_video: bool,
) {
    if !in_montage_video {
        return;
    }

    ui.add_space(10.0);
    egui::Frame::new()
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.label(
                egui::RichText::new("PAROLES ET TRANSCRIPTION")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("Classer les paroles du clip")
                    .size(TEXT_BODY)
                    .strong()
                    .color(TEXT()),
            );
            ui.add_space(3.0);
            ui.label(
                egui::RichText::new(
                    "L’analyse locale repère les passages parlés et cherche une personne visible. Après vérification, le Studio crée trois pistes natives : parole avec personne visible, parole sans personne détectée, et reste.",
                )
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
            );
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(
                    "Le clip original et son audio restent en place. Pour isoler les catégories à l’image, masque la piste source puis affiche les pistes voulues. Cette visibilité s’applique aussi aux autres clips sur cette piste; l’audio du clip source reste disponible. Les nouvelles pistes sont masquées au départ.",
                )
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
            );
            ui.add_space(8.0);

            let running = workspace.composition_speech.is_running();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Sensibilité").size(TEXT_SMALL).color(TEXT_MUTED()));
                egui::ComboBox::from_id_salt("composition-speech-sensitivity")
                    .selected_text(sensitivity_label(&workspace.composition_speech.sensitivity))
                    .width((ui.available_width() - 8.0).max(110.0))
                    .show_ui(ui, |ui| {
                        ui.add_enabled_ui(!running, |ui| {
                            ui.selectable_value(
                                &mut workspace.composition_speech.sensitivity,
                                "prudent".into(),
                                "Prudente · moins de passages classés parole",
                            );
                            ui.selectable_value(
                                &mut workspace.composition_speech.sensitivity,
                                "normal".into(),
                                "Normale",
                            );
                            ui.selectable_value(
                                &mut workspace.composition_speech.sensitivity,
                                "agressif".into(),
                                "Élevée · détecte davantage",
                            );
                        });
                    });
            });
            ui.add_space(5.0);
            ui.add_enabled_ui(!running, |ui| {
                ui.checkbox(
                    &mut workspace.composition_speech.keep_ambiguous,
                    "Protéger les passages ambigus",
                )
                .on_hover_text(
                    "Exige davantage de certitude avant de classer un passage comme parole; les cas ambigus restent dans Reste.",
                );
                ui.checkbox(
                    &mut workspace.composition_speech.merge_short_gaps,
                    "Fusionner les micro-coupures (≤ 0,35 s)",
                )
                .on_hover_text(
                    "Regroupe deux passages parlés proches pour éviter de fragmenter les mots ou les syllabes.",
                );
            });
            ui.add_space(5.0);

            let mut start = false;
            let button = ui.add_enabled(
                !running,
                egui::Button::new("Analyser la vidéo sélectionnée")
                    .min_size(egui::vec2(ui.available_width(), 28.0))
                    .fill(PANEL_HEADER())
                    .stroke(egui::Stroke::new(1.0, SEPARATOR())),
            );
            if button
                .on_hover_text("Analyse uniquement la portion source correspondant à ce clip, en local.")
                .clicked()
            {
                start = true;
            }
            if start {
                let sensitivity = workspace.composition_speech.sensitivity.clone();
                let keep_ambiguous = workspace.composition_speech.keep_ambiguous;
                let merge_short_gaps = workspace.composition_speech.merge_short_gaps;
                if let Err(error) = workspace.composition_speech.start_analysis(
                    &workspace.composition,
                    &workspace.project_id,
                    &sensitivity,
                    keep_ambiguous,
                    merge_short_gaps,
                ) {
                    workspace.composition_speech.error = Some(error);
                }
            }

            if running {
                if let Some(target_clip_id) = workspace.composition_speech.binding_clip_id()
                    && workspace.composition.selected_clip_id.as_deref() != Some(target_clip_id)
                {
                    ui.add_space(6.0);
                    ui.small(
                        "La sélection a changé. L’analyse restera liée à la vidéo de départ; reviens à ce clip pour utiliser le résultat.",
                    );
                }
            }

            if let Some(error) = workspace.composition_speech.error.clone() {
                ui.add_space(6.0);
                ui.colored_label(egui::Color32::from_rgb(210, 83, 83), error);
            }

            let Some(review) = workspace.composition_speech.review().cloned() else {
                return;
            };
            ui.add_space(8.0);
            let current = workspace
                .composition_speech
                .result_is_current(&workspace.composition, &workspace.project_id);
            let navigation_current = workspace
                .composition_speech
                .source_is_current(&workspace.composition, &workspace.project_id);
            if !current {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Le clip ou un réglage a changé. Relance l’analyse pour créer les pistes avec les paramètres actuels.",
                );
            }
            let existing_track_count = workspace
                .composition_speech
                .existing_classification_track_count(&workspace.composition);
            let already_applied = workspace
                .composition_speech
                .already_applied(&workspace.composition);
            if already_applied {
                ui.colored_label(
                    egui::Color32::from_rgb(82, 164, 115),
                    "Les pistes ont été créées. Annuler restaure le montage précédent.",
                );
            } else if existing_track_count > 0 {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "Une partie des pistes de ce classement existe déjà. Supprime les pistes restantes ou annule jusqu’à l’état précédent avant de recommencer.",
                );
            }
            if review.segments.is_empty() {
                ui.label(
                    egui::RichText::new(
                        "Aucune parole n’a été confirmée dans le clip. Si tu appliques le résultat, toute sa durée ira dans la piste Reste.",
                    )
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
                );
            }
            if review.visual_status != "used" && !review.segments.is_empty() {
                ui.colored_label(
                    egui::Color32::from_rgb(204, 145, 55),
                    "La détection de personne n’a pas abouti. Vérifie et classe manuellement chaque passage parlé.",
                );
            }
            for warning in &review.warnings {
                ui.small(warning);
            }
            if !review.engine.is_empty() {
                ui.small(format!("Moteur : {}", review.engine));
            }
            ui.small(format!(
                "{} passages parlés · {:.1} s analysées",
                review.segments.len(),
                review.duration_seconds
            ));
            ui.add_space(5.0);

            if !review.segments.is_empty() {
                let page_id = egui::Id::new((
                    "composition-speech-review-page",
                    workspace.composition_speech.binding_clip_id().unwrap_or_default(),
                ));
                let max_page = review.segments.len().div_ceil(SPEECH_REVIEW_PAGE_SIZE).max(1) - 1;
                let mut page = ui
                    .data_mut(|data| data.get_temp::<usize>(page_id))
                    .unwrap_or(0)
                    .min(max_page);
                ui.horizontal(|ui| {
                    if ui.add_enabled(page > 0, egui::Button::new("‹").small()).clicked() {
                        page = page.saturating_sub(1);
                    }
                    let first = page * SPEECH_REVIEW_PAGE_SIZE + 1;
                    let last = ((page + 1) * SPEECH_REVIEW_PAGE_SIZE).min(review.segments.len());
                    ui.small(format!(
                        "Passages {first}–{last} sur {}",
                        review.segments.len()
                    ));
                    if ui
                        .add_enabled(page < max_page, egui::Button::new("›").small())
                        .clicked()
                    {
                        page = (page + 1).min(max_page);
                    }
                });
                ui.data_mut(|data| data.insert_temp(page_id, page));
                let start_index = page * SPEECH_REVIEW_PAGE_SIZE;
                let end_index = ((page + 1) * SPEECH_REVIEW_PAGE_SIZE).min(review.segments.len());
                for index in start_index..end_index {
                    let segment = &review.segments[index];
                    egui::Frame::new()
                        .fill(PANEL_HEADER())
                        .stroke(egui::Stroke::new(1.0, SEPARATOR()))
                        .corner_radius(egui::CornerRadius::same(RADIUS_CONTROL))
                        .inner_margin(egui::Margin::same(7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} – {}",
                                        timestamp(segment.start_us),
                                        timestamp(segment.end_us)
                                    ))
                                    .strong()
                                    .size(TEXT_SMALL)
                                    .color(TEXT()),
                                );
                                if let Some(confidence) = segment.confidence {
                                    ui.small(format!("{:.0} %", confidence.clamp(0.0, 1.0) * 100.0));
                                }
                                if ui
                                    .add_enabled(navigation_current, egui::Button::new("Voir").small())
                                    .on_hover_text(if navigation_current {
                                        "Aller à ce passage sur la timeline."
                                    } else {
                                        "Le clip ou ses bornes ont changé; relance l’analyse pour naviguer vers ce passage."
                                    })
                                    .clicked()
                                    && let Some(time_us) = workspace.composition_speech.timeline_position_for(
                                        &workspace.composition,
                                        &workspace.project_id,
                                        segment,
                                    )
                                {
                                    super::editing_studio_rush_ui::seek(
                                        workspace,
                                        time_us as f64 / 1_000_000.0,
                                    );
                                }
                            });
                            if !segment.text.trim().is_empty() {
                                ui.label(
                                    egui::RichText::new(&segment.text)
                                        .size(TEXT_SMALL)
                                        .color(TEXT_MUTED()),
                                );
                            }
                            if !segment.reason.trim().is_empty() {
                                ui.small(segment.reason.clone());
                            }
                            let mut category = segment.category;
                            egui::ComboBox::from_id_salt(("composition-speech-category", index))
                                .selected_text(category_label(category))
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut category,
                                        Some(SpeechTrackCategory::SpeechHumanVisible),
                                        "Parole · personne visible",
                                    );
                                    ui.selectable_value(
                                        &mut category,
                                        Some(SpeechTrackCategory::SpeechNoHumanDetected),
                                        "Parole · aucune personne détectée",
                                    );
                                    ui.selectable_value(
                                        &mut category,
                                        Some(SpeechTrackCategory::Rest),
                                        "Reste · faux positif ou bruit",
                                    );
                                });
                            if category != segment.category
                                && let Some(category) = category
                            {
                                workspace
                                    .composition_speech
                                    .set_category(index, category);
                            }
                        });
                    ui.add_space(4.0);
                }
            }

            let reviewed = workspace.composition_speech.reviewed_intervals();
            let can_apply = current
                && existing_track_count == 0
                && reviewed.is_some()
                && !workspace.composition_speech.is_running()
                && !workspace.composition.read_only()
                && !workspace.composition.media_import_pending();
            ui.add_space(4.0);
            let apply = ui.add_enabled(
                can_apply,
                egui::Button::new("Créer les trois pistes classées")
                    .min_size(egui::vec2(ui.available_width(), 30.0))
                    .fill(if can_apply { ACCENT() } else { PANEL_HEADER() })
                    .stroke(egui::Stroke::new(1.0, SEPARATOR())),
            );
            if apply
                .on_hover_text("Vérifie à nouveau l’empreinte source puis ajoute une modification annulable au montage.")
                .clicked()
            {
                if let Err(error) = workspace.composition_speech.request_apply(
                    &workspace.composition,
                    &workspace.project_id,
                ) {
                    workspace.composition_speech.error = Some(error);
                }
            }
            if !can_apply
                && current
                && existing_track_count == 0
                && !workspace.composition_speech.is_running()
            {
                ui.small("Vérifie chaque passage avant de créer les pistes.");
            }
        });
}

fn sensitivity_label(value: &str) -> &'static str {
    match value {
        "normal" => "Normale",
        "agressif" => "Élevée",
        _ => "Prudente",
    }
}

fn category_label(category: Option<SpeechTrackCategory>) -> &'static str {
    match category {
        Some(SpeechTrackCategory::SpeechHumanVisible) => "Parole · personne visible",
        Some(SpeechTrackCategory::SpeechNoHumanDetected) => "Parole · aucune personne détectée",
        Some(SpeechTrackCategory::Rest) => "Reste · faux positif ou bruit",
        None => "À vérifier · choisir une catégorie",
    }
}

fn timestamp(time_us: i64) -> String {
    let milliseconds = (time_us.max(0) as u64) / 1_000;
    let hours = milliseconds / 3_600_000;
    let minutes = milliseconds / 60_000;
    let seconds = (milliseconds / 1_000) % 60;
    let millis = milliseconds % 1_000;
    if hours > 0 {
        format!("{hours:02}:{:02}:{seconds:02}.{millis:03}", minutes % 60)
    } else {
        format!("{minutes:02}:{seconds:02}.{millis:03}")
    }
}
