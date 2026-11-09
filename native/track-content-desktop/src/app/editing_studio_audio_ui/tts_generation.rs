use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::Duration,
};

use super::super::{
    app_state::{AudioTtsStatus, EditingStudioUiState},
    editing_studio_theme::*,
    egui, TrackContentApp,
};
use crate::editing_studio::{
    TtsVoiceEntry, Workspace as StudioWorkspace, is_forbidden_voice, tts_voices,
    tts_voices_for_language,
};

pub(super) fn render_tts_generation_modal(
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if editor_ui.audio_tts_purpose.is_empty() {
        editor_ui.audio_tts_purpose = "audition".to_owned();
    }

    let result_path = editor_ui.audio_tts_result_path.clone();
    if editor_ui.audio_tts_status == AudioTtsStatus::Ready
        && let Some(path) = result_path.as_deref()
        && editor_ui.audio_tts_preview_source_path.as_deref() != Some(path)
    {
        start_tts_audio_preview(ctx, path.to_owned(), editor_ui);
    }
    poll_tts_audio_preview(ctx, editor_ui);

    let busy = matches!(
        editor_ui.audio_tts_status,
        AudioTtsStatus::Preflight | AudioTtsStatus::Generating
    );
    let mut modal_open = editor_ui.audio_tts_modal_open;
    let mut should_close = false;
    let mut should_generate = false;
    let mut should_insert = false;
    let mut request_changed = false;

    egui::Window::new("Générer une voix TTS")
        .id(egui::Id::new("audio-tts-generation"))
        .open(&mut modal_open)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .frame(
            egui::Frame::new()
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, SEPARATOR))
                .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
                .inner_margin(egui::Margin::same(16)),
        )
        .default_width(560.0)
        .show(ctx, |ui| {
            super::super::editing_studio_editor_ui::apply_studio_theme(ui);
            let max_modal_height = (ctx.content_rect().height() - 100.0).clamp(320.0, 680.0);
            let scroll_max_height = (max_modal_height - 130.0).max(200.0);
            ui.set_max_height(max_modal_height);
            let voice_approved = current_voice_is_approved(&workspace.project_id, editor_ui);

            egui::ScrollArea::vertical()
                .id_salt("audio-tts-scroll")
                .max_height(scroll_max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    request_changed |= render_purpose_section(ui, editor_ui, busy, voice_approved);
                    ui.add_space(10.0);
                    request_changed |= render_text_section(ui, editor_ui, busy);
                    ui.add_space(12.0);
                    let (voice_changed, quick_audition) = render_voice_section(
                        ui,
                        &workspace.project_id,
                        editor_ui,
                        busy,
                    );
                    request_changed |= voice_changed;
                    if let Some(audition_voice_key) = quick_audition {
                        editor_ui.audio_tts_voice = audition_voice_key;
                        editor_ui.audio_tts_purpose = "audition".to_owned();
                        should_generate = true;
                    }
                    ui.add_space(12.0);
                    request_changed |= render_profile_section(ui, editor_ui, busy);
                    ui.add_space(12.0);
                    render_status_section(ui, ctx, &workspace.project_id, editor_ui);
                });

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);

            let purpose_is_audition = editor_ui.audio_tts_purpose == "audition";
            let count = editor_ui.audio_tts_text.trim().chars().count();
            let max_chars = if purpose_is_audition { 1_500 } else { 20_000 };
            let audition_shape_valid = !purpose_is_audition || audition_text_is_valid(&editor_ui.audio_tts_text);
            let narration_voice_valid = purpose_is_audition || voice_approved;
            let project_ready = !workspace.project_id.is_empty()
                && workspace.project_id != "desktop-global";
            let can_generate = !busy
                && !request_changed
                && project_ready
                && count > 0
                && count <= max_chars
                && audition_shape_valid
                && narration_voice_valid;

            // Target track verification
            let (target_track_valid, _target_track_locked, track_reason) = match &workspace.composition.active {
                Some(comp) => {
                    let track = comp.tracks.iter().find(|t| {
                        let lower = t.name.to_lowercase();
                        lower == "voix" || lower == "voice" || lower == "voix off"
                    }).or_else(|| comp.tracks.first());
                    match track {
                        Some(t) if t.locked => (false, true, Some("La piste Voix est verrouillée. Déverrouille-la pour insérer.")),
                        Some(_) => (true, false, None),
                        None => (false, false, Some("La composition ne possède aucune piste.")),
                    }
                }
                None => (false, false, Some("Aucune composition active pour insérer l’audio.")),
            };

            let already_inserted = editor_ui.audio_tts_inserted_clip_id.as_ref().is_some_and(|inserted_id| {
                workspace.composition.active.as_ref().is_some_and(|comp| {
                    comp.audio_clips.iter().any(|c| &c.clip_id == inserted_id)
                })
            });

            let can_insert = editor_ui.audio_tts_status == AudioTtsStatus::Ready
                && editor_ui.audio_tts_result_path.is_some()
                && editor_ui.audio_tts_result_approved
                && editor_ui.audio_tts_result_request_id.is_some()
                && !already_inserted
                && target_track_valid
                && editor_ui.audio_tts_project_id == workspace.project_id
                && workspace.composition.active.as_ref().is_some_and(|composition| {
                    composition.project_id == workspace.project_id
                });

            ui.horizontal(|ui| {
                if ui.button("Fermer").clicked() {
                    should_close = true;
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            can_insert,
                            egui::Button::new(
                                egui::RichText::new("Insérer dans la timeline").strong(),
                            ),
                        )
                        .clicked()
                    {
                        should_insert = true;
                    }

                    let button_label = if purpose_is_audition {
                        "Générer l’audition"
                    } else {
                        "Générer la narration"
                    };
                    if ui
                        .add_enabled(
                            can_generate,
                            egui::Button::new(egui::RichText::new(button_label).strong().color(ACCENT)),
                        )
                        .clicked()
                    {
                        should_generate = true;
                    }
                });
            });

            if !project_ready {
                ui.colored_label(WARNING, "Sélectionne un projet Desktop avant de générer une voix.");
            }
            if purpose_is_audition && count > 0 && !audition_shape_valid {
                ui.colored_label(
                    WARNING,
                    "Pour valider une voix, l’audition doit contenir deux paragraphes; le second doit inclure un nombre écrit en chiffres.",
                );
            }
            if !purpose_is_audition && !voice_approved {
                ui.colored_label(
                    WARNING,
                    "Valide d’abord une audition écoutée avec la même voix, la même langue et le même profil.",
                );
            }
            if editor_ui.audio_tts_status == AudioTtsStatus::Ready && !can_insert && !already_inserted {
                if let Some(reason) = track_reason {
                    ui.colored_label(WARNING, format!("Insertion désactivée : {reason}"));
                }
            }
        });

    if request_changed && editor_ui.audio_tts_status == AudioTtsStatus::Ready {
        invalidate_tts_result(editor_ui, true);
    }
    if should_close || !modal_open {
        editor_ui.audio_tts_modal_open = false;
        close_tts_audio_preview(editor_ui, false);
    }
    if should_generate {
        close_tts_audio_preview(editor_ui, true);
        editor_ui.audio_tts_project_id = workspace.project_id.clone();
        editor_ui.audio_tts_request_text = editor_ui.audio_tts_text.clone();
        editor_ui.audio_tts_request_path = None;
        editor_ui.audio_tts_request_id = None;
        editor_ui.audio_tts_request_sha256.clear();
        editor_ui.audio_tts_status = AudioTtsStatus::Preflight;
        editor_ui.audio_tts_error = None;
        editor_ui.audio_tts_notice = None;
        editor_ui.audio_tts_result_path = None;
        editor_ui.audio_tts_result_duration_us = None;
        editor_ui.audio_tts_result_text = None;
        editor_ui.audio_tts_result_request_id = None;
        editor_ui.audio_tts_result_approved = false;
        editor_ui.audio_tts_inserted_clip_id = None;
        editor_ui.audio_tts_preview_source_path = None;
        editor_ui.audio_tts_prepare_requested = true;
    }
    if should_insert {
        editor_ui.audio_tts_insert_requested = true;
    }
}

fn render_purpose_section(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
    voice_approved: bool,
) -> bool {
    let mut changed = false;
    ui.label(
        egui::RichText::new("Étape vocale")
            .strong()
            .size(TEXT_PANEL_TITLE)
            .color(TEXT),
    );
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!busy, |ui| {
            changed |= ui
                .selectable_value(
                    &mut editor_ui.audio_tts_purpose,
                    "audition".to_owned(),
                    "1 · Audition de voix",
                )
                .changed();
            let response = ui.add_enabled(
                voice_approved,
                egui::Button::new("2 · Narration complète")
                    .selected(editor_ui.audio_tts_purpose == "narration"),
            );
            if response.clicked() && editor_ui.audio_tts_purpose != "narration" {
                editor_ui.audio_tts_purpose = "narration".to_owned();
                changed = true;
            }
        });
    });
    ui.label(
        egui::RichText::new(if editor_ui.audio_tts_purpose == "audition" {
            "L’audition vérifie la diction avec un extrait court avant la narration."
        } else {
            "La narration complète reprend la voix validée; son écoute complète reste requise avant insertion."
        })
        .small()
        .color(TEXT_MUTED),
    );
    changed
}

fn render_text_section(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> bool {
    let audition = editor_ui.audio_tts_purpose == "audition";
    let max_chars = if audition { 1_500 } else { 20_000 };
    ui.label(
        egui::RichText::new(if audition { "Texte d’audition" } else { "Texte de narration" })
            .strong()
            .size(TEXT_PANEL_TITLE)
            .color(TEXT),
    );
    ui.label(
        egui::RichText::new(if audition {
            "Ouvre avec un premier paragraphe, puis ajoute un nombre en chiffres dans le second (max 1 500 caractères)."
        } else {
            "Saisis le texte complet à lire (max 20 000 caractères)."
        })
        .small()
        .color(TEXT_MUTED),
    );
    ui.add_space(4.0);
    let response = ui.add_enabled(
        !busy,
        egui::TextEdit::multiline(&mut editor_ui.audio_tts_text)
            .desired_rows(5)
            .desired_width(f32::INFINITY)
            .hint_text(if audition {
                "Premier paragraphe…\nDeuxième paragraphe avec un nombre, par exemple 2026…"
            } else {
                "Texte complet à faire lire…"
            }),
    );
    let count = editor_ui.audio_tts_text.trim().chars().count();
    ui.label(
        egui::RichText::new(format!("{count} / {max_chars} caractères"))
            .small()
            .color(if count > max_chars { ERROR } else { TEXT_MUTED }),
    );
    response.changed()
}

fn render_voice_section(
    ui: &mut egui::Ui,
    project_id: &str,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> (bool, Option<String>) {
    let mut changed = false;
    let mut quick_audition = None;
    ui.label(
        egui::RichText::new("Langue et voix")
            .strong()
            .size(TEXT_PANEL_TITLE)
            .color(TEXT),
    );
    ui.add_space(4.0);

    let lang_labels: &[(&str, &str)] = &[
        ("auto", "Auto · selon le texte"),
        ("fr", "Français"),
        ("en", "English"),
        ("es", "Español"),
        ("it", "Italiano"),
        ("de", "Deutsch"),
        ("pt", "Português"),
    ];
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Langue :").color(TEXT_MUTED));
        ui.add_enabled_ui(!busy, |ui| {
            egui::ComboBox::from_id_salt("audio-tts-language")
                .selected_text(
                    lang_labels
                        .iter()
                        .find(|(value, _)| *value == editor_ui.audio_tts_language.as_str())
                        .map(|(_, label)| *label)
                        .unwrap_or("Auto · selon le texte"),
                )
                .show_ui(ui, |ui| {
                    for (value, label) in lang_labels {
                        changed |= ui
                            .selectable_value(
                                &mut editor_ui.audio_tts_language,
                                value.to_string(),
                                *label,
                            )
                            .changed();
                    }
                });
        });
    });

    if !matches!(
        editor_ui.audio_tts_language.as_str(),
        "auto" | "fr" | "en" | "es" | "it" | "de" | "pt"
    ) {
        editor_ui.audio_tts_language = "auto".to_owned();
        changed = true;
    }

    ui.add_space(6.0);
    ui.horizontal_wrapped(|ui| {
        ui.label(egui::RichText::new("Rechercher une voix :").color(TEXT_MUTED));
        ui.add_enabled(
            !busy,
            egui::TextEdit::singleline(&mut editor_ui.audio_tts_voice_query)
                .desired_width(180.0)
                .hint_text("Nom, région, genre"),
        );
    });

    let query = editor_ui.audio_tts_voice_query.trim().to_lowercase();
    let entries: Vec<&'static TtsVoiceEntry> = if query.is_empty() {
        tts_voices_for_language(&editor_ui.audio_tts_language)
    } else {
        tts_voices()
            .iter()
            .filter(|entry| {
                !is_forbidden_voice(&entry.key, &entry.id)
                    && format!(
                        "{} {} {} {} {}",
                        entry.name, entry.region, entry.gender, entry.locale, entry.language_label
                    )
                    .to_lowercase()
                    .contains(&query)
            })
            .collect()
    };

    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!(
            "Voix disponibles · {} choix (sur 15 autorisées)",
            entries.len()
        ))
        .small()
        .color(TEXT_MUTED),
    );

    let can_quick_audition = !busy && !editor_ui.audio_tts_text.trim().is_empty();

    egui::ScrollArea::vertical()
        .id_salt("audio-tts-voice-list")
        .max_height(135.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            if entries.is_empty() {
                ui.label(egui::RichText::new("Aucune voix trouvée.").small().color(TEXT_MUTED));
            }
            for entry in &entries {
                let selected = entry.key == editor_ui.audio_tts_voice
                    && (editor_ui.audio_tts_language == "auto"
                        || editor_ui.audio_tts_language == entry.language);
                ui.horizontal(|ui| {
                    let label = if entry.is_default {
                        format!("{} · défaut", entry.name)
                    } else {
                        entry.name.clone()
                    };
                    let response = ui.add_enabled(
                        !busy,
                        egui::Button::new(label).selected(selected),
                    );
                    if response.clicked() && !selected {
                        editor_ui.audio_tts_voice = entry.key.clone();
                        if matches!(entry.key.as_str(), "denise" | "ariane" | "charline") {
                            editor_ui.audio_tts_language = "fr".to_owned();
                        } else if matches!(entry.key.as_str(), "male" | "female") {
                            if editor_ui.audio_tts_language != "auto"
                                && editor_ui.audio_tts_language != entry.language
                            {
                                editor_ui.audio_tts_language = entry.language.clone();
                            }
                        }
                        changed = true;
                    }
                    ui.weak(format!(
                        "{} · {} · {}",
                        entry.region, entry.gender, entry.locale
                    ));

                    // Bouton d'audition rapide avec le texte utilisateur
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let audition_btn = ui.add_enabled(
                            can_quick_audition,
                            egui::Button::new(egui::RichText::new("▶ Audition").small().color(ACCENT)),
                        );
                        if audition_btn.clicked() {
                            quick_audition = Some(entry.key.clone());
                            if matches!(entry.key.as_str(), "denise" | "ariane" | "charline") {
                                editor_ui.audio_tts_language = "fr".to_owned();
                            } else if editor_ui.audio_tts_language != "auto"
                                && editor_ui.audio_tts_language != entry.language
                            {
                                editor_ui.audio_tts_language = entry.language.clone();
                            }
                            changed = true;
                        }
                    });
                });
            }
        });

    let available_for_language = tts_voices_for_language(&editor_ui.audio_tts_language);
    if !available_for_language
        .iter()
        .any(|entry| entry.key == editor_ui.audio_tts_voice)
    {
        editor_ui.audio_tts_voice = "female".to_owned();
        changed = true;
    }
    if editor_ui.audio_tts_language == "auto"
        && matches!(editor_ui.audio_tts_voice.as_str(), "denise" | "ariane" | "charline")
    {
        ui.colored_label(
            WARNING,
            "Cette voix demande un texte détecté en français. Choisis Français pour verrouiller la langue.",
        );
    }
    if let Some(approval) = &editor_ui.audio_tts_approved_voice
        && !approval.matches(
            project_id,
            &editor_ui.audio_tts_voice,
            &editor_ui.audio_tts_language,
            &editor_ui.audio_tts_profile,
            &effective_tts_settings(editor_ui),
        )
    {
        ui.colored_label(
            WARNING,
            "Le choix actuel diffère de l’audition validée. Génère et valide une nouvelle audition pour utiliser cette voix.",
        );
    }
    (changed, quick_audition)
}

fn render_profile_section(
    ui: &mut egui::Ui,
    editor_ui: &mut EditingStudioUiState,
    busy: bool,
) -> bool {
    let mut changed = false;
    ui.label(
        egui::RichText::new("Profil de rendu")
            .strong()
            .size(TEXT_PANEL_TITLE)
            .color(TEXT),
    );
    ui.add_space(4.0);
    let profiles: &[(&str, &str)] = &[
        ("natural", "Naturelle"),
        ("warm", "Chaleureuse"),
        ("clear", "Claire"),
        ("dynamic", "Dynamique"),
    ];
    ui.horizontal_wrapped(|ui| {
        for (value, label) in profiles {
            let selected = editor_ui.audio_tts_profile == *value;
            let response = ui.add_enabled(
                !busy,
                egui::Button::new(
                    egui::RichText::new(*label)
                        .small()
                        .color(if selected { ACCENT } else { TEXT_MUTED }),
                )
                .fill(if selected { PANEL_HEADER } else { PANEL_RAISED })
                .stroke(egui::Stroke::new(1.0, if selected { ACCENT } else { SEPARATOR })),
            );
            if response.clicked() {
                editor_ui.audio_tts_profile = value.to_string();
                changed = true;
            }
        }
    });
    changed
}

fn render_status_section(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    project_id: &str,
    editor_ui: &mut EditingStudioUiState,
) {
    match editor_ui.audio_tts_status {
        AudioTtsStatus::Idle => {}
        AudioTtsStatus::Preflight => {
            ui.colored_label(
                TEXT_MUTED,
                "Préparation en cours… vérification du projet, d’Edge TTS, de FFmpeg et de l’espace disque.",
            );
        }
        AudioTtsStatus::Generating => {
            ui.colored_label(ACCENT, "Génération et vérification de l’audio en cours…");
        }
        AudioTtsStatus::Ready => {
            ui.colored_label(COMMENT_RESOLVED, "Audio généré et résultat vérifié. Écoute-le en entier avant validation.");
            if editor_ui.audio_tts_project_id != project_id {
                ui.colored_label(
                    WARNING,
                    format!("Ce résultat appartient au projet {}. Reviens à ce projet pour l’insérer.", editor_ui.audio_tts_project_id),
                );
            }
            if let Some(duration_us) = editor_ui.audio_tts_result_duration_us {
                ui.label(
                    egui::RichText::new(format!("Durée : {:.1} s", duration_us as f64 / 1_000_000.0))
                        .small()
                        .color(TEXT_MUTED),
                );
            }
            render_preview_controls(ui, ctx, editor_ui);
            if editor_ui.audio_tts_result_approved {
                ui.colored_label(COMMENT_RESOLVED, "Écoute complète validée. L’insertion est disponible.");
            } else {
                let mut approval_requested = false;
                if ui
                    .add_enabled(
                        editor_ui.audio_tts_preview_completed,
                        egui::Button::new("J’ai écouté et je valide cet audio"),
                    )
                    .clicked()
                {
                    approval_requested = true;
                }
                if approval_requested {
                    editor_ui.audio_tts_approve_requested = true;
                }
                if !editor_ui.audio_tts_preview_completed {
                    ui.label(egui::RichText::new("Le bouton de validation s’active à la fin de la lecture.").small().color(TEXT_MUTED));
                }
            }
            if editor_ui.audio_tts_inserted_clip_id.is_some() {
                ui.colored_label(COMMENT_RESOLVED, "Ce résultat a déjà été inséré dans la timeline.");
            }
        }
        AudioTtsStatus::Error => {
            if let Some(error) = &editor_ui.audio_tts_error {
                ui.colored_label(ERROR, error);
            }
        }
    }
    if let Some(notice) = &editor_ui.audio_tts_notice {
        ui.colored_label(COMMENT_RESOLVED, notice);
    }
    if let Some(error) = &editor_ui.audio_tts_preview_error {
        ui.colored_label(ERROR, error);
        if !editor_ui.audio_tts_preview_loading && ui.button("Réessayer la préparation audio").clicked() {
            editor_ui.audio_tts_preview_source_path = None;
        }
    }
}

fn render_preview_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    editor_ui: &mut EditingStudioUiState,
) {
    if editor_ui.audio_tts_preview_loading {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label("Préparation de l’écoute audio…");
        });
    }
    if !editor_ui.audio_tts_preview_player.is_open() {
        if !editor_ui.audio_tts_preview_loading
            && editor_ui.audio_tts_preview_error.is_none()
            && ui.button("Préparer l’écoute").clicked()
        {
            editor_ui.audio_tts_preview_source_path = None;
        }
        return;
    }

    ui.horizontal_wrapped(|ui| {
        if editor_ui.audio_tts_preview_player.is_playing() {
            if ui.button("Pause").clicked() {
                if let Err(error) = editor_ui.audio_tts_preview_player.pause() {
                    editor_ui.audio_tts_preview_error = Some(error);
                }
            }
        } else {
            let label = if editor_ui.audio_tts_preview_player.is_paused() { "Reprendre" } else { "Lire" };
            if ui.button(label).clicked() {
                editor_ui.audio_tts_preview_completed = false;
                if let Err(error) = editor_ui.audio_tts_preview_player.play() {
                    editor_ui.audio_tts_preview_error = Some(error);
                }
            }
        }
        if ui.button("Recommencer").clicked() {
            if let Err(error) = editor_ui.audio_tts_preview_player.stop() {
                editor_ui.audio_tts_preview_error = Some(error);
            } else if let Err(error) = editor_ui.audio_tts_preview_player.play() {
                editor_ui.audio_tts_preview_error = Some(error);
            }
            editor_ui.audio_tts_preview_completed = false;
        }
        if ui.button("Fermer l’écoute").clicked() {
            close_tts_audio_preview(editor_ui, false);
        }
    });
    let duration_ms = editor_ui.audio_tts_preview_player.duration_ms();
    let mut volume = editor_ui.audio_tts_preview_player.volume_percent();
    if ui.add(egui::Slider::new(&mut volume, 0..=100).text("Volume")).changed()
        && let Err(error) = editor_ui.audio_tts_preview_player.set_volume_percent(volume)
    {
        editor_ui.audio_tts_preview_error = Some(error);
    }
    let mut position = editor_ui.audio_tts_preview_player.position_ms();
    let seek = ui.add_enabled(
        !editor_ui.audio_tts_preview_player.is_playing(),
        egui::Slider::new(&mut position, 0..=duration_ms)
            .text("Position")
            .custom_formatter(|value, _| format!("{:.2} s", value / 1000.0)),
    );
    if seek.changed() {
        editor_ui.audio_tts_preview_completed = false;
        if let Err(error) = editor_ui.audio_tts_preview_player.seek(position) {
            editor_ui.audio_tts_preview_error = Some(error);
        }
    }
    ui.small(format!(
        "{:.2} s / {:.2} s · lecture audio Desktop",
        editor_ui.audio_tts_preview_player.position_ms() as f64 / 1000.0,
        duration_ms as f64 / 1000.0,
    ));
    if editor_ui.audio_tts_preview_player.is_playing() {
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn audition_text_is_valid(text: &str) -> bool {
    let paragraphs = text
        .lines()
        .map(str::trim)
        .filter(|paragraph| !paragraph.is_empty())
        .collect::<Vec<_>>();
    paragraphs.len() >= 2 && paragraphs[1].chars().any(char::is_numeric)
}

fn effective_tts_settings(editor_ui: &EditingStudioUiState) -> std::collections::BTreeMap<String, i32> {
    if editor_ui.audio_tts_settings.is_empty() {
        super::super::voice_tts_profile_settings(&editor_ui.audio_tts_profile)
    } else {
        editor_ui.audio_tts_settings.clone()
    }
}

fn current_voice_is_approved(project_id: &str, editor_ui: &EditingStudioUiState) -> bool {
    editor_ui.audio_tts_approved_voice.as_ref().is_some_and(|approval| {
        approval.matches(
            project_id,
            &editor_ui.audio_tts_voice,
            &editor_ui.audio_tts_language,
            &editor_ui.audio_tts_profile,
            &effective_tts_settings(editor_ui),
        )
    })
}

fn invalidate_tts_result(editor_ui: &mut EditingStudioUiState, forget_preview: bool) {
    close_tts_audio_preview(editor_ui, forget_preview);
    editor_ui.audio_tts_status = AudioTtsStatus::Idle;
    editor_ui.audio_tts_result_path = None;
    editor_ui.audio_tts_result_duration_us = None;
    editor_ui.audio_tts_result_text = None;
    editor_ui.audio_tts_result_request_id = None;
    editor_ui.audio_tts_result_approved = false;
    editor_ui.audio_tts_inserted_clip_id = None;
    editor_ui.audio_tts_error = None;
    editor_ui.audio_tts_notice = Some("La demande a changé. Génère un nouvel audio pour continuer.".to_owned());
}

fn start_tts_audio_preview(ctx: &egui::Context, source_path: String, editor_ui: &mut EditingStudioUiState) {
    close_tts_audio_preview(editor_ui, false);
    editor_ui.audio_tts_preview_source_path = Some(source_path.clone());
    editor_ui.audio_tts_preview_error = None;
    editor_ui.audio_tts_preview_loading = true;
    let (sender, receiver) = mpsc::channel();
    editor_ui.audio_tts_preview_receiver = Some(receiver);
    let repaint = ctx.clone();
    let spawn = std::thread::Builder::new()
        .name("audio-tts-preview-preparation".to_owned())
        .spawn(move || {
            let result = (|| {
                let source = PathBuf::from(&source_path);
                let sha256 = crate::editing_studio::hash_file(&source)?;
                let ffmpeg = TrackContentApp::ffmpeg_executable()?;
                let wave_path = crate::audio_preview::prepare_preview(&source, &sha256, &ffmpeg)?;
                match crate::audio_preview::prepare_audio_preview_wave(&wave_path) {
                    Ok(prepared) => Ok((wave_path, prepared)),
                    Err(error) => {
                        let _ = std::fs::remove_file(&wave_path);
                        Err(error)
                    }
                }
            })();
            if let Err(std::sync::mpsc::SendError(Ok((path, _)))) = sender.send(result) {
                let _ = std::fs::remove_file(path);
            }
            repaint.request_repaint();
        });
    if let Err(error) = spawn {
        editor_ui.audio_tts_preview_receiver = None;
        editor_ui.audio_tts_preview_loading = false;
        editor_ui.audio_tts_preview_error = Some(format!(
            "Impossible de démarrer la préparation de l’écoute audio : {error}"
        ));
    }
    ctx.request_repaint();
}

fn poll_tts_audio_preview(ctx: &egui::Context, editor_ui: &mut EditingStudioUiState) {
    if editor_ui.audio_tts_preview_loading {
        let received = editor_ui
            .audio_tts_preview_receiver
            .as_ref()
            .map(Receiver::try_recv);
        match received {
            Some(Ok(Ok((path, prepared)))) => {
                editor_ui.audio_tts_preview_receiver = None;
                editor_ui.audio_tts_preview_loading = false;
                let open_result = editor_ui.audio_tts_preview_player.open_prepared(prepared);
                let _ = std::fs::remove_file(&path);
                match open_result {
                    Ok(_) => {
                        editor_ui.audio_tts_preview_error = None;
                        editor_ui.audio_tts_preview_completed = false;
                    }
                    Err(error) => editor_ui.audio_tts_preview_error = Some(error),
                }
            }
            Some(Ok(Err(error))) => {
                editor_ui.audio_tts_preview_receiver = None;
                editor_ui.audio_tts_preview_loading = false;
                editor_ui.audio_tts_preview_error = Some(error);
            }
            Some(Err(TryRecvError::Disconnected)) => {
                editor_ui.audio_tts_preview_receiver = None;
                editor_ui.audio_tts_preview_loading = false;
                editor_ui.audio_tts_preview_error = Some(
                    "La préparation de l’écoute audio s’est arrêtée sans résultat.".to_owned(),
                );
            }
            Some(Err(TryRecvError::Empty)) => ctx.request_repaint_after(Duration::from_millis(80)),
            None => {
                editor_ui.audio_tts_preview_loading = false;
                editor_ui.audio_tts_preview_error = Some("Le canal de préparation audio est indisponible.".to_owned());
            }
        }
    }
    if editor_ui.audio_tts_preview_player.is_open() {
        if let Err(error) = editor_ui.audio_tts_preview_player.refresh() {
            let close_error = editor_ui.audio_tts_preview_player.close().err();
            editor_ui.audio_tts_preview_error = Some(match close_error {
                Some(close_error) => format!("{error} Fermeture du lecteur : {close_error}"),
                None => error,
            });
        }
        let duration_ms = editor_ui.audio_tts_preview_player.duration_ms();
        if duration_ms > 0
            && editor_ui.audio_tts_preview_player.position_ms() >= duration_ms
            && !editor_ui.audio_tts_preview_player.is_playing()
        {
            editor_ui.audio_tts_preview_completed = true;
        }
        if editor_ui.audio_tts_preview_player.is_playing() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

fn close_tts_audio_preview(editor_ui: &mut EditingStudioUiState, forget_source: bool) {
    if let Err(error) = editor_ui.audio_tts_preview_player.close() {
        editor_ui.audio_tts_preview_error = Some(error);
    }
    editor_ui.audio_tts_preview_receiver = None;
    editor_ui.audio_tts_preview_loading = false;
    editor_ui.audio_tts_preview_completed = false;
    if forget_source {
        editor_ui.audio_tts_preview_source_path = None;
    }
}
