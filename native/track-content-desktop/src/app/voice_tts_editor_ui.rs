use super::{TrackContentApp, VOICE_TTS_DEFAULT_VOICE, Value, egui, voice_tts_profile_settings};

impl TrackContentApp {
    pub(super) fn render_voice_tts_editor(&mut self, outer: &mut egui::Ui) {
        crate::ui_theme::workspace_panel(outer, |ui| {
            ui.heading("Narration Edge TTS");
            ui.label("Le texte reste local jusqu’à la génération confirmée; prépare une demande, vérifie les dépendances puis lance un profil à la fois.");
            let mut purpose_changed = false;
            ui.horizontal(|ui| {
                ui.label("Étape");
                let audition =
                    ui.selectable_label(self.voice.tts_purpose == "audition", "Audition courte");
                if audition.clicked() && self.voice.tts_purpose != "audition" {
                    self.voice.tts_purpose = "audition".to_owned();
                    purpose_changed = true;
                }
                let narration = ui
                    .selectable_label(self.voice.tts_purpose == "narration", "Narration complète");
                if narration.clicked() && self.voice.tts_purpose != "narration" {
                    self.voice.tts_purpose = "narration".to_owned();
                    purpose_changed = true;
                }
                let transition = ui.ctx().animate_bool_with_time_and_easing(
                    egui::Id::new("voice-tts-purpose-indicator"),
                    self.voice.tts_purpose == "narration",
                    0.16,
                    egui::emath::easing::quadratic_out,
                );
                let x = egui::lerp(audition.rect.left()..=narration.rect.left(), transition);
                let width = egui::lerp(audition.rect.width()..=narration.rect.width(), transition);
                let y = audition.rect.bottom() - 2.0;
                ui.painter().line_segment(
                    [egui::pos2(x + 4.0, y), egui::pos2(x + width - 4.0, y)],
                    egui::Stroke::new(2.0, ui.visuals().selection.stroke.color),
                );
            });
            let audition_mode = self.voice.tts_purpose == "audition";
            let mut batch_mode_changed = false;
            if audition_mode {
                batch_mode_changed = ui
                    .checkbox(
                        &mut self.voice.tts_batch_mode,
                        "Comparer les quatre profils en une seule audition batch",
                    )
                    .changed();
                if self.voice.tts_batch_mode {
                    ui.small("Les quatre profils sont générés séquentiellement avec le même extrait, la même langue et la même voix. Si un profil échoue, les précédents restent disponibles et les suivants ne sont pas lancés.");
                }
            } else if self.voice.tts_batch_mode {
                self.voice.tts_batch_mode = false;
                batch_mode_changed = true;
            }
            let max_characters = if audition_mode { 1_500 } else { 20_000 };
            let available_width = ui.available_width();
            let settings_width = (available_width * 0.36).clamp(520.0, 680.0);
            let gap = ui.spacing().item_spacing.x;
            let mut text_changed = false;
            let mut character_count = 0;
            let mut controls_changed = false;
            if available_width >= 1_280.0 {
                let text_width = (available_width - settings_width - gap).max(0.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(text_width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            let (changed, count) =
                                self.render_voice_tts_text_input(ui, audition_mode, max_characters);
                            text_changed = changed;
                            character_count = count;
                        },
                    );
                    ui.allocate_ui_with_layout(
                        egui::vec2(settings_width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            crate::ui_theme::workspace_panel(ui, |ui| {
                                controls_changed =
                                    self.render_voice_tts_voice_settings(ui, audition_mode);
                            });
                        },
                    );
                });
            } else {
                (text_changed, character_count) =
                    self.render_voice_tts_text_input(ui, audition_mode, max_characters);
                ui.add_space(8.0);
                crate::ui_theme::workspace_panel(ui, |ui| {
                    controls_changed = self.render_voice_tts_voice_settings(ui, audition_mode);
                });
            }
            if controls_changed {
                self.voice.tts_approved_signature = None;
                self.voice.tts_approved_audition_request_id = None;
            }
            if batch_mode_changed || text_changed || controls_changed || purpose_changed {
                self.voice.tts_request_stale = true;
                self.voice.tts_preflight = None;
                self.scripts.plan = None;
                self.voice.tts_notice = Some(
                    "Les réglages ont changé. Crée une nouvelle demande avant le prochain précontrôle."
                        .to_owned(),
                );
            }
            let voice_run_active = self.scripts.run.as_ref().is_some_and(|run| {
                matches!(
                    run.get("scriptId").and_then(Value::as_str),
                    Some(
                        "audio.tts-preflight"
                            | "audio.tts-generate"
                            | "audio.capcut-sync-preflight"
                            | "audio.capcut-sync-apply"
                    )
                ) && run
                    .get("status")
                    .and_then(Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            });
            let can_prepare = !self.shell.project_id.is_empty()
                && character_count > 0
                && character_count <= max_characters
                && !voice_run_active;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(
                        can_prepare,
                        egui::Button::new(if audition_mode {
                            "Préparer l’audition et le précontrôle"
                        } else {
                            "Préparer la narration et le précontrôle"
                        }),
                    )
                    .clicked()
                {
                    self.prepare_voice_tts_request();
                }
                let ready = self.voice_tts_generation_allowed();
                if ui
                    .add_enabled(
                        ready,
                        egui::Button::new("Passer à la génération Edge TTS >"),
                    )
                    .clicked()
                {
                    self.prepare_voice_tts_generation();
                }
            });
            if let Some(preflight) = &self.voice.tts_preflight {
                crate::ui_theme::workspace_panel(ui, |ui| {
                    ui.label(egui::RichText::new("Précontrôle Edge TTS prêt").strong());
                    ui.label(format!(
                        "Moteur {} · voix {} · {}",
                        preflight
                            .get("engine")
                            .and_then(Value::as_str)
                            .unwrap_or("Edge TTS"),
                        preflight
                            .get("voiceId")
                            .and_then(Value::as_str)
                            .unwrap_or("—"),
                        if preflight.get("format").and_then(Value::as_str)
                            == Some("track-content-voice-tts-batch-preflight-v1")
                        {
                            "4 profils · natural / warm / clear / dynamic"
                        } else {
                            preflight
                                .get("profile")
                                .and_then(Value::as_str)
                                .unwrap_or("profil inconnu")
                        }
                    ));
                    ui.label(format!(
                        "Étape : {}",
                        if preflight.get("purpose").and_then(Value::as_str) == Some("narration") {
                            "narration complète"
                        } else {
                            "audition"
                        }
                    ));
                    ui.label(format!(
                        "Espace estimé : {} Mio requis · {} Mio disponibles",
                        preflight
                            .pointer("/disk/requiredFreeMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or(0),
                        preflight
                            .pointer("/disk/availableMiB")
                            .and_then(Value::as_u64)
                            .unwrap_or(0)
                    ));
                });
            }
            if let Some(error) = &self.voice.tts_error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(notice) = &self.voice.tts_notice {
                ui.colored_label(crate::ui_theme::success(ui), notice);
            }
            if self.voice.tts_request_stale && !self.voice.tts_request_id.is_empty() {
                ui.colored_label(crate::ui_theme::warning(ui), "La demande chargée ne correspond plus aux champs visibles. Génération désactivée jusqu’à sa recréation et un nouveau précontrôle.");
            }
            if self.voice.tts_purpose == "narration" {
                if self.voice.tts_approved_signature.is_none() {
                    ui.colored_label(crate::ui_theme::warning(ui), "L’audition doit être générée, écoutée et validée avant de créer une narration complète.");
                } else if self.voice.tts_preflight.is_some() && !self.voice_tts_generation_allowed()
                {
                    ui.colored_label(crate::ui_theme::warning(ui), "Le contrôle détecte une autre voix ou langue effective que l’audition validée. Prépare et valide une nouvelle audition pour cette narration.");
                }
            }
        });
    }

    fn render_voice_tts_text_input(
        &mut self,
        ui: &mut egui::Ui,
        audition_mode: bool,
        max_characters: usize,
    ) -> (bool, usize) {
        ui.label(
            egui::RichText::new(if audition_mode {
                "Texte d’audition représentatif"
            } else {
                "Texte de narration complète"
            })
            .strong(),
        );
        if audition_mode {
            ui.small("Colle une ouverture et un passage chiffré représentatifs. L’extrait est limité à 1 500 caractères; écoute-le puis valide la voix avant de préparer la narration complète.");
        } else {
            ui.small("La narration complète reste verrouillée tant qu’une audition de cette voix, langue, profil et réglages n’a pas été écoutée et validée.");
        }
        let text_changed = ui
            .add(
                egui::TextEdit::multiline(&mut self.voice.tts_text)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY)
                    .hint_text(if audition_mode {
                        "Ouverture + passage chiffré à écouter…"
                    } else {
                        "Texte complet à faire lire…"
                    }),
            )
            .changed();
        let character_count = self.voice.tts_text.chars().count();
        let word_count = self.voice.tts_text.split_whitespace().count();
        ui.small(format!("{character_count} / {max_characters} caractères · {word_count} mots · le texte est conservé dans la demande Desktop locale."));
        (text_changed, character_count)
    }

    fn render_voice_tts_voice_settings(&mut self, ui: &mut egui::Ui, audition_mode: bool) -> bool {
        let mut controls_changed = false;
        let mut profile_changed = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Langue");
            egui::ComboBox::from_id_salt("voice-tts-language")
                .selected_text(self.voice.tts_language.clone())
                .show_ui(ui, |ui| {
                    for value in ["auto", "fr", "en", "es", "it", "de", "pt"] {
                        controls_changed |= ui
                            .selectable_value(&mut self.voice.tts_language, value.to_owned(), value)
                            .changed();
                    }
                });
            ui.label("Voix");
            let show_french_only = matches!(self.voice.tts_language.as_str(), "auto" | "fr");
            egui::ComboBox::from_id_salt("voice-tts-voice")
                .selected_text(self.voice.tts_voice.clone())
                .show_ui(ui, |ui| {
                    for (value, label) in [
                        ("male", "Masculine"),
                        ("female", "Feminine"),
                        ("denise", "Denise · posee"),
                        ("ariane", "Ariane · suisse"),
                        ("charline", "Charline · belgique"),
                    ]
                    .into_iter()
                    .filter(|(value, _)| !matches!(*value, "denise" | "ariane" | "charline") || show_french_only)
                    {
                        controls_changed |= ui
                            .selectable_value(&mut self.voice.tts_voice, value.to_owned(), label)
                            .changed();
                    }
                });
            if !self.voice.tts_batch_mode {
                ui.label("Profil");
                egui::ComboBox::from_id_salt("voice-tts-profile")
                    .selected_text(self.voice.tts_profile.clone())
                    .show_ui(ui, |ui| {
                        for (value, label) in [
                            ("natural", "Naturelle"),
                            ("warm", "Chaleureuse"),
                            ("clear", "Claire"),
                            ("dynamic", "Dynamique"),
                        ] {
                            profile_changed |= ui
                                .selectable_value(
                                    &mut self.voice.tts_profile,
                                    value.to_owned(),
                                    label,
                                )
                                .changed();
                        }
                    });
            }
        });
        if profile_changed {
            self.voice.tts_settings = voice_tts_profile_settings(&self.voice.tts_profile);
        }
        controls_changed |= profile_changed;
        if !matches!(self.voice.tts_language.as_str(), "auto" | "fr")
            && matches!(self.voice.tts_voice.as_str(), "denise" | "ariane" | "charline")
        {
            self.voice.tts_voice = VOICE_TTS_DEFAULT_VOICE.to_owned();
            controls_changed = true;
        }
        if matches!(self.voice.tts_voice.as_str(), "denise" | "ariane" | "charline") && self.voice.tts_language == "auto" {
            ui.small("Cette voix n’est disponible que si la détection confirme le français.");
        }
        ui.label(
            egui::RichText::new(if self.voice.tts_batch_mode {
                "Réglages par profil"
            } else {
                "Réglages vocaux"
            })
            .strong(),
        );
        let setting_controls = [
            ("rate", "Cadence", -30, 30, "%"),
            ("pitch", "Tonalité", -40, 40, "Hz"),
            ("volume", "Volume", -20, 20, "%"),
            ("bass", "Graves", -6, 6, "dB"),
            ("presence", "Présence", -6, 6, "dB"),
            ("brilliance", "Brillance", -6, 6, "dB"),
        ];
        if self.voice.tts_batch_mode && audition_mode {
            for (profile, label) in [
                ("natural", "Naturelle"),
                ("warm", "Chaleureuse"),
                ("clear", "Claire"),
                ("dynamic", "Dynamique"),
            ] {
                egui::CollapsingHeader::new(format!("{label} · {profile}"))
                    .default_open(profile == "natural")
                    .show(ui, |ui| {
                        let settings = self
                            .voice
                            .tts_batch_settings
                            .entry(profile.to_owned())
                            .or_insert_with(|| voice_tts_profile_settings(profile));
                        for (key, setting_label, min, max, unit) in setting_controls {
                            let value = settings.entry(key.to_owned()).or_default();
                            ui.horizontal(|ui| {
                                ui.label(format!("{setting_label} · {value} {unit}"));
                                controls_changed |= ui
                                    .add(egui::DragValue::new(value).range(min..=max).speed(1))
                                    .changed();
                            });
                        }
                    });
            }
        } else {
            let settings = &mut self.voice.tts_settings;
            ui.columns(2, |columns| {
                for (index, (key, label, min, max, unit)) in
                    setting_controls.into_iter().enumerate()
                {
                    let value = settings.entry(key.to_owned()).or_default();
                    columns[index % 2].horizontal(|ui| {
                        ui.label(format!("{label} · {value} {unit}"));
                        controls_changed |= ui
                            .add(egui::DragValue::new(value).range(min..=max).speed(1))
                            .changed();
                    });
                }
            });
        }
        controls_changed
    }
}
