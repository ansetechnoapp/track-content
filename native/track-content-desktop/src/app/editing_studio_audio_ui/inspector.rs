use super::super::{
    app_state::EditingStudioUiState,
    editing_studio_text_audio_ui::{apply_edit, selected_passage, set_playhead},
    editing_studio_theme::*,
    egui,
};
use crate::editing_studio::{
    AudioAnchor, AudioAnchorKind, AudioClipKind, AudioTreatment, DuckingSettings, GainPoint,
    TextAudioEdit, Workspace as StudioWorkspace,
};

use super::widgets;

// ── Helpers ──────────────────────────────────────────────────────────────────

fn page_id(passage: crate::editing_studio::TextPassage) -> String {
    passage.passage_id
}

fn default_treatment(clip_id: &str) -> AudioTreatment {
    AudioTreatment {
        clip_id: clip_id.to_owned(),
        envelope: Vec::new(),
        anchor: None,
        ducking: None,
        muted: false,
        solo: false,
        locked: false,
    }
}

fn find_selected_clip(workspace: &StudioWorkspace) -> Option<crate::editing_studio::AudioClip> {
    let id = workspace.composition.selected_clip_id.as_deref()?;
    workspace
        .composition
        .active
        .as_ref()?
        .audio_clips
        .iter()
        .find(|clip| clip.clip_id == id)
        .cloned()
}

pub(super) fn find_treatment(workspace: &StudioWorkspace, clip_id: &str) -> AudioTreatment {
    workspace
        .composition
        .active
        .as_ref()
        .and_then(|c| {
            c.text_audio
                .audio
                .iter()
                .find(|t| t.clip_id == clip_id)
                .cloned()
        })
        .unwrap_or_else(|| default_treatment(clip_id))
}

/// Règle unique du ducking : la musique s'efface à −11 dB sous la voix, en
/// 120 ms d'attaque et 350 ms de relâchement. La pilule de piste, la barre
/// d'outils et l'inspecteur écrivent tous ces trois nombres.
pub(super) const DUCK_TARGET_GAIN: f32 = 0.28;
pub(super) const DUCK_ATTACK_US: i64 = 120_000;
pub(super) const DUCK_RELEASE_US: i64 = 350_000;

/// Une piste est « en ducking » quand tous ses clips le sont ; `None` quand
/// elle est vide et que la commande n'a rien à régler.
pub(super) fn track_ducking_active(
    workspace: &StudioWorkspace,
    kind: AudioClipKind,
) -> Option<bool> {
    let clips: Vec<String> = workspace
        .composition
        .active
        .as_ref()?
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == kind)
        .map(|clip| clip.clip_id.clone())
        .collect();
    if clips.is_empty() {
        return None;
    }
    Some(clips.iter().all(|clip_id| {
        find_treatment(workspace, clip_id)
            .ducking
            .as_ref()
            .is_some_and(|ducking| !ducking.voice_clip_ids.is_empty())
    }))
}

/// Active ou coupe l'auto-ducking de chaque clip d'une piste. Une piste sans
/// voix à se mettre sous la dent ne peut rien promettre : elle reste inchangée.
pub(super) fn set_track_ducking(
    workspace: &mut StudioWorkspace,
    kind: AudioClipKind,
    enabled: bool,
) {
    set_track_ducking_at_level(workspace, kind, enabled, DUCK_TARGET_GAIN);
}

/// Même commande avec un niveau d'atténuation choisi par l'appelant, pour que
/// les paliers « Discret / Standard / Fort » de la console écrivent le gain
/// qu'ils affichent plutôt que celui par défaut.
pub(super) fn set_track_ducking_at_level(
    workspace: &mut StudioWorkspace,
    kind: AudioClipKind,
    enabled: bool,
    target_gain: f32,
) {
    let (clip_ids, voice_clip_ids) = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            (
                composition
                    .audio_clips
                    .iter()
                    .filter(|clip| clip.kind == kind)
                    .map(|clip| clip.clip_id.clone())
                    .collect::<Vec<_>>(),
                composition
                    .audio_clips
                    .iter()
                    .filter(|clip| clip.kind == AudioClipKind::Voiceover)
                    .map(|clip| clip.clip_id.clone())
                    .collect::<Vec<_>>(),
            )
        })
        .unwrap_or_default();
    for clip_id in clip_ids {
        let mut treatment = find_treatment(workspace, &clip_id);
        treatment.ducking = (enabled && !voice_clip_ids.is_empty()).then_some(DuckingSettings {
            voice_clip_ids: voice_clip_ids.clone(),
            target_gain,
            attack_us: DUCK_ATTACK_US,
            release_us: DUCK_RELEASE_US,
        });
        apply_edit(workspace, TextAudioEdit::SetAudioTreatment { treatment });
    }
}

fn update_clip_mut<F>(workspace: &mut StudioWorkspace, clip_id: &str, undo_label: &str, f: F)
where
    F: FnOnce(&mut crate::editing_studio::AudioClip),
{
    workspace.composition.snapshot_undo_coalesced(undo_label);
    if let Some(c) = workspace.composition.active.as_mut().and_then(|comp| {
        comp.audio_clips
            .iter_mut()
            .find(|item| item.clip_id == clip_id)
    }) {
        f(c);
    }
    workspace.composition.mark_changed();
}

fn kind_badge_color(kind: AudioClipKind) -> egui::Color32 {
    match kind {
        AudioClipKind::Voiceover => egui::Color32::from_rgb(80, 200, 180),
        AudioClipKind::Music => egui::Color32::from_rgb(140, 120, 220),
        AudioClipKind::Effect => egui::Color32::from_rgb(220, 160, 60),
    }
}

pub(in crate::app) fn voiceover_candidate_actions(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    clip: &crate::editing_studio::AudioClip,
) {
    let Some(metadata) = clip.voiceover_generation.as_ref().filter(|metadata| {
        metadata.status == crate::editing_studio::VoiceoverCandidateStatus::Candidate
    }) else {
        return;
    };
    let original_edge_rate = metadata
        .settings
        .get("values")
        .and_then(|values| values.get("rate"))
        .and_then(serde_json::Value::as_i64)
        .unwrap_or(0)
        .clamp(-30, 30) as i32;
    {
        let draft = editor_ui
            .voiceover_candidate_drafts
            .entry(clip.clip_id.clone())
            .or_default();
        if draft.generation_id != metadata.generation_id {
            draft.generation_id = metadata.generation_id.clone();
            draft.source_text = metadata.source_text.clone();
            draft.edge_rate = original_edge_rate;
        }
    }
    let amber = egui::Color32::from_rgb(236, 181, 91);
    egui::Frame::new()
        .fill(egui::Color32::from_rgb(49, 39, 25))
        .stroke(egui::Stroke::new(1.0, amber))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(7, 6))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("À VALIDER").strong().color(amber));
                ui.add_space(6.0);
                ui.label(
                    egui::RichText::new(format!("Prise {}", metadata.take))
                        .small()
                        .color(TEXT_MUTED),
                );
            });
            let mut validate = false;
            let mut regenerate = false;
            let mut reject = false;
            let mut solo = false;
            ui.horizontal_wrapped(|ui| {
                validate = ui
                    .button(egui::RichText::new("Valider la prise").color(amber))
                    .clicked();
                regenerate = ui.button("Régénérer…").clicked();
                reject = ui
                    .button(egui::RichText::new("Rejeter").color(ERROR))
                    .clicked();
                solo = ui
                    .button(
                        if workspace.composition.temporary_solo_track_id()
                            == Some(clip.track_id.as_str())
                        {
                            "Arrêter solo Voix"
                        } else {
                            "Solo piste Voix"
                        },
                    )
                    .clicked();
            });
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(format!(
                    "{} · {}",
                    match metadata.provider {
                        crate::editing_studio::VoiceoverProvider::EdgeTts => "Edge TTS",
                        crate::editing_studio::VoiceoverProvider::Gemini => "Google Gemini",
                    },
                    metadata.voice
                ))
                .small()
                .color(TEXT),
            );

            ui.small("La prise actuelle garde ses réglages d’origine. Ces retouches s’appliqueront à la prochaine génération.");
            let mut source_text = editor_ui
                .voiceover_candidate_drafts
                .get(&clip.clip_id)
                .map_or_else(String::new, |draft| draft.source_text.clone());
            let changed = ui
                .add(
                    egui::TextEdit::multiline(&mut source_text)
                        .desired_rows(3)
                        .hint_text("Texte à utiliser pour la prochaine prise"),
                )
                .changed();
            if changed {
                if let Some(draft) = editor_ui.voiceover_candidate_drafts.get_mut(&clip.clip_id) {
                    draft.source_text = source_text;
                }
            }

            if metadata.provider == crate::editing_studio::VoiceoverProvider::EdgeTts {
                let mut rate = editor_ui
                    .voiceover_candidate_drafts
                    .get(&clip.clip_id)
                    .map_or(original_edge_rate, |draft| draft.edge_rate);
                if ui
                    .add(
                        egui::Slider::new(&mut rate, -30..=30)
                            .text("Cadence Edge")
                            .suffix("%"),
                    )
                    .changed()
                {
                    if let Some(draft) = editor_ui.voiceover_candidate_drafts.get_mut(&clip.clip_id) {
                        draft.edge_rate = rate;
                    }
                }
            }
            let draft_text_differs = editor_ui
                .voiceover_candidate_drafts
                .get(&clip.clip_id)
                .is_some_and(|draft| draft.source_text != metadata.source_text);
            let draft_rate_differs = metadata.provider
                == crate::editing_studio::VoiceoverProvider::EdgeTts
                && editor_ui
                    .voiceover_candidate_drafts
                    .get(&clip.clip_id)
                    .is_some_and(|draft| draft.edge_rate != original_edge_rate);
            if draft_text_differs || draft_rate_differs {
                ui.small("Retouches prêtes · Régénérer crée la prise correspondante ; Valider conserve le son actuel.");
            }

            if validate {
                workspace
                    .composition
                    .validate_voiceover_candidate(&clip.clip_id);
            } else if regenerate {
                super::start_voiceover_regeneration(workspace, editor_ui, &clip.clip_id, ui.ctx());
            } else if reject {
                workspace
                    .composition
                    .select_clip(Some(clip.clip_id.clone()));
                workspace.composition.remove_selected();
            } else if solo {
                workspace
                    .composition
                    .toggle_temporary_voiceover_solo(&clip.clip_id);
            }
        });
    ui.add_space(5.0);
}

fn reset_button(ui: &mut egui::Ui) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new("\u{21ba}").small().color(TEXT_MUTED))
            .frame(false)
            .min_size(egui::vec2(24.0, 18.0)),
    )
    .clicked()
}

fn section_is_open(ui: &mut egui::Ui, id: &str, default: bool) -> bool {
    let key = egui::Id::new(("inspector-section", id));
    ui.data_mut(|d| d.get_temp::<bool>(key).unwrap_or(default))
}

fn set_section_open(ui: &mut egui::Ui, id: &str, open: bool) {
    let key = egui::Id::new(("inspector-section", id));
    ui.data_mut(|d| d.insert_temp(key, open));
}

/// En-tête repliable d'une section. Le chevron est dessiné, pas composé : la
/// police embarquée du logiciel ne garantit pas les glyphes « ▼ » et « ▶ », et
/// un triangle réduit à un carré de tofu ne dit plus si la section est ouverte.
fn collapsible_section_header(ui: &mut egui::Ui, id: &str, title: &str, default: bool) -> bool {
    let is_open = section_is_open(ui, id, default);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 18.0), egui::Sense::click());
    let painter = ui.painter_at(rect.expand(2.0));
    if response.hovered() {
        painter.rect_filled(
            rect,
            egui::CornerRadius::same(3),
            egui::Color32::from_rgba_unmultiplied(HOVER.r(), HOVER.g(), HOVER.b(), 120),
        );
    }
    let tip = egui::pos2(rect.left() + 6.0, rect.center().y);
    let points = if is_open {
        vec![
            tip + egui::vec2(-3.5, -2.0),
            tip + egui::vec2(3.5, -2.0),
            tip + egui::vec2(0.0, 2.5),
        ]
    } else {
        vec![
            tip + egui::vec2(-2.0, -3.5),
            tip + egui::vec2(-2.0, 3.5),
            tip + egui::vec2(2.5, 0.0),
        ]
    };
    painter.add(egui::Shape::convex_polygon(
        points,
        TEXT,
        egui::Stroke::NONE,
    ));
    painter.text(
        egui::pos2(rect.left() + 14.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        bold_font(ui.ctx(), TEXT_SMALL),
        TEXT,
    );
    if response.clicked() {
        set_section_open(ui, id, !is_open);
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    is_open
}

// ── Clip summary card ────────────────────────────────────────────────────────

fn clip_summary_card(
    ui: &mut egui::Ui,
    clip: &crate::editing_studio::AudioClip,
    workspace: &mut StudioWorkspace,
) {
    let badge_color = kind_badge_color(clip.kind);
    let duration_s = clip.duration_us as f64 / 1_000_000.0;
    let effective_start = workspace
        .composition
        .active
        .as_ref()
        .map_or(clip.start_us, |c| {
            c.effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
        });
    let start_s = effective_start as f64 / 1_000_000.0;
    let asset_name = workspace
        .composition
        .active
        .as_ref()
        .and_then(|c| c.asset(&clip.asset_id))
        .map(|a| a.name.clone())
        .unwrap_or_else(|| "?".to_owned());

    egui::Frame::new()
        .fill(PANEL_HEADER)
        .stroke(egui::Stroke::new(1.0, SEPARATOR))
        .corner_radius(egui::CornerRadius::same(RADIUS_PANEL))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // Clickable start time → jump playhead
                    let start_label = egui::RichText::new(format!("{start_s:.2} s"))
                        .small()
                        .color(TEXT_MUTED);
                    let start_resp = ui
                        .add(egui::Label::new(start_label).sense(egui::Sense::click()))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                    if start_resp.clicked() {
                        set_playhead(workspace, effective_start);
                    }

                    ui.label(egui::RichText::new(" \u{00b7} ").small().color(TEXT_MUTED));

                    ui.label(
                        egui::RichText::new(format!("{duration_s:.1} s"))
                            .small()
                            .color(TEXT_MUTED),
                    );

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        // Kind badge
                        egui::Frame::new()
                            .fill(egui::Color32::from_rgba_unmultiplied(
                                badge_color.r(),
                                badge_color.g(),
                                badge_color.b(),
                                40,
                            ))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(6, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    egui::RichText::new(clip.kind.label())
                                        .small()
                                        .strong()
                                        .color(badge_color),
                                );
                            });

                        ui.add_space(6.0);
                        ui.add(
                            egui::Label::new(egui::RichText::new(asset_name).small().color(TEXT))
                                .truncate(),
                        );
                    });
                });
            });
        });
}

// ── Main inspector panel ─────────────────────────────────────────────────────

pub(super) fn audio_inspector_panel(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    width: f32,
) {
    ui.allocate_ui(egui::vec2(width, ui.available_height()), |ui| {
        egui::Frame::group(ui.style())
            .fill(PANEL)
            .stroke(egui::Stroke::new(1.0, SEPARATOR))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("audio-inspector-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // La console et ses mesures parlent du mix entier, pas de
                        // la sélection : elles restent en tête du panneau.
                        if collapsible_section_header(
                            ui,
                            "console",
                            "Console & Mesures (Bus Audio)",
                            true,
                        ) {
                            let ctx = ui.ctx().clone();
                            super::mixer_console::mixer_console_panel(ui, &ctx, workspace);
                        }
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(6.0);

                        let clip = find_selected_clip(workspace);

                        if let Some(ref c) = clip {
                            clip_summary_card(ui, c, workspace);
                            ui.add_space(3.0);
                            voiceover_candidate_actions(ui, workspace, editor_ui, c);
                        }

                        audio_mixing_section(ui, workspace);
                        ui.add_space(3.0);
                        audio_anchor_section(ui, workspace, editor_ui);
                        ui.add_space(3.0);
                        audio_pauses_section(ui, workspace);
                    });
            });
    });
}

// ── Mixing section ───────────────────────────────────────────────────────────

fn audio_mixing_section(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    if !collapsible_section_header(ui, "mixing", "Mixage & Dynamique", true) {
        return;
    }

    ui.add_space(2.0);

    let clip = match find_selected_clip(workspace) {
        Some(c) => c,
        None => {
            ui.label(
                egui::RichText::new(
                    "S\u{00e9}lectionne un clip audio pour r\u{00e9}gler le mixage.",
                )
                .small()
                .color(TEXT_MUTED),
            );
            return;
        }
    };

    // ── Gain (dB) with reset ─────────────────────────────────────────────
    let mut gain = clip.gain;
    ui.horizontal(|ui| {
        widgets::db_slider(ui, "Gain", &mut gain);
        if reset_button(ui) {
            gain = 1.0;
        }
    });
    if (gain - clip.gain).abs() > f32::EPSILON {
        update_clip_mut(workspace, &clip.clip_id, "audio-gain", |c| {
            c.gain = gain;
        });
    }

    // ── Fade in with reset ───────────────────────────────────────────────
    let max_fade = (clip.duration_us as f64 / 1_000_000.0).max(0.01);
    let mut fade_in = clip.fade_in_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        widgets::labeled_slider(ui, "Fondu entr\u{00e9}e", &mut fade_in, 0.0..=max_fade, "s");
        if reset_button(ui) {
            fade_in = 0.0;
        }
    });
    let fade_in_us_new = (fade_in * 1_000_000.0).round() as i64;
    if fade_in_us_new != clip.fade_in_us {
        update_clip_mut(workspace, &clip.clip_id, "audio-fade-in", |c| {
            c.fade_in_us = fade_in_us_new;
        });
    }

    // ── Fade out with reset ──────────────────────────────────────────────
    let mut fade_out = clip.fade_out_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        widgets::labeled_slider(ui, "Fondu sortie", &mut fade_out, 0.0..=max_fade, "s");
        if reset_button(ui) {
            fade_out = 0.0;
        }
    });
    let fade_out_us_new = (fade_out * 1_000_000.0).round() as i64;
    if fade_out_us_new != clip.fade_out_us {
        update_clip_mut(workspace, &clip.clip_id, "audio-fade-out", |c| {
            c.fade_out_us = fade_out_us_new;
        });
    }

    // ── Ducking with presets ─────────────────────────────────────────────
    let treatment = find_treatment(workspace, &clip.clip_id);
    if clip.kind == AudioClipKind::Music || clip.kind == AudioClipKind::Effect {
        let mut duck = treatment.ducking.is_some();
        if ui
            .checkbox(&mut duck, "Att\u{00e9}nuer sous la voix")
            .changed()
        {
            let mut updated = treatment.clone();
            updated.ducking = if duck {
                let voices = workspace
                    .composition
                    .active
                    .as_ref()
                    .unwrap()
                    .audio_clips
                    .iter()
                    .filter(|c| c.kind == AudioClipKind::Voiceover)
                    .map(|c| c.clip_id.clone())
                    .collect::<Vec<_>>();
                Some(DuckingSettings {
                    voice_clip_ids: voices,
                    target_gain: DUCK_TARGET_GAIN,
                    attack_us: DUCK_ATTACK_US,
                    release_us: DUCK_RELEASE_US,
                })
            } else {
                None
            };
            apply_edit(
                workspace,
                TextAudioEdit::SetAudioTreatment { treatment: updated },
            );
        }

        // Show presets when ducking is active
        if duck {
            let current_target = treatment
                .ducking
                .as_ref()
                .map_or(DUCK_TARGET_GAIN, |d| d.target_gain);
            let mut preset_idx: i32 = if (current_target - 0.5).abs() < 0.01 {
                0
            } else if (current_target - 0.15).abs() < 0.01 {
                2
            } else {
                1
            };
            if widgets::segmented(
                ui,
                &mut preset_idx,
                &[(0, "Discret"), (1, "Standard"), (2, "Fort")],
            ) {
                let target_gain = match preset_idx {
                    0 => 0.5,
                    2 => 0.15,
                    _ => DUCK_TARGET_GAIN,
                };
                let voices = workspace
                    .composition
                    .active
                    .as_ref()
                    .unwrap()
                    .audio_clips
                    .iter()
                    .filter(|c| c.kind == AudioClipKind::Voiceover)
                    .map(|c| c.clip_id.clone())
                    .collect::<Vec<_>>();
                let mut updated = treatment.clone();
                updated.ducking = Some(DuckingSettings {
                    voice_clip_ids: voices,
                    target_gain,
                    attack_us: DUCK_ATTACK_US,
                    release_us: DUCK_RELEASE_US,
                });
                apply_edit(
                    workspace,
                    TextAudioEdit::SetAudioTreatment { treatment: updated },
                );
            }
        }
    }

    // ── Envelope points ──────────────────────────────────────────────────
    ui.add_space(4.0);
    ui.label(
        egui::RichText::new(format!("Enveloppe : {} point(s)", treatment.envelope.len()))
            .small()
            .color(TEXT_MUTED),
    );
    if ui.button("+ Point au curseur").clicked() {
        let mut updated = treatment.clone();
        let effective_start = workspace
            .composition
            .active
            .as_ref()
            .map_or(clip.start_us, |c| {
                c.effective_audio_clip_start_us(&clip.clip_id, clip.start_us)
            });
        let last_active_us = effective_start
            .saturating_add(clip.duration_us)
            .saturating_sub(1)
            .max(effective_start);
        updated.envelope.push(GainPoint {
            time_us: workspace
                .composition
                .playhead_us
                .clamp(effective_start, last_active_us),
            gain,
        });
        updated.envelope.sort_by_key(|p| p.time_us);
        apply_edit(
            workspace,
            TextAudioEdit::SetAudioTreatment { treatment: updated },
        );
    }
}

// ── Anchor section ───────────────────────────────────────────────────────────

fn audio_anchor_section(
    ui: &mut egui::Ui,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
) {
    if !collapsible_section_header(ui, "anchor", "Ancrage temporel & Script", true) {
        return;
    }

    ui.add_space(2.0);

    let clip = match find_selected_clip(workspace) {
        Some(c) => c,
        None => {
            ui.label(
                egui::RichText::new(
                    "S\u{00e9}lectionne un clip audio pour configurer l\u{2019}ancrage.",
                )
                .small()
                .color(TEXT_MUTED),
            );
            return;
        }
    };

    let treatment = find_treatment(workspace, &clip.clip_id);
    let current_kind = treatment
        .anchor
        .as_ref()
        .map_or(AudioAnchorKind::Time, |a| a.kind);

    // ── Anchor kind selector ─────────────────────────────────────────────
    let mut kind = current_kind;
    if widgets::segmented(
        ui,
        &mut kind,
        &[
            (AudioAnchorKind::Time, "Libre"),
            (AudioAnchorKind::Passage, "Passage"),
            (AudioAnchorKind::Token, "Mot"),
        ],
    ) {
        let passage = selected_passage(workspace, editor_ui);
        let token_id = editor_ui.text_audio_selected_token.clone();
        let new_anchor = match kind {
            AudioAnchorKind::Token => {
                if let (Some(p), Some(tid)) = (&passage, &token_id) {
                    Some(AudioAnchor {
                        kind: AudioAnchorKind::Token,
                        passage_id: Some(p.passage_id.clone()),
                        token_id: Some(tid.clone()),
                        event: None,
                        time_us: None,
                        offset_us: 0,
                    })
                } else {
                    None
                }
            }
            AudioAnchorKind::Passage => passage.map(|p| AudioAnchor {
                kind: AudioAnchorKind::Passage,
                passage_id: Some(page_id(p)),
                token_id: None,
                event: None,
                time_us: None,
                offset_us: 0,
            }),
            AudioAnchorKind::Time => Some(AudioAnchor {
                kind: AudioAnchorKind::Time,
                passage_id: None,
                token_id: None,
                event: Some("playhead".into()),
                time_us: Some(workspace.composition.playhead_us),
                offset_us: 0,
            }),
        };
        if let Some(anchor) = new_anchor {
            let mut updated = treatment.clone();
            updated.anchor = Some(anchor);
            apply_edit(
                workspace,
                TextAudioEdit::SetAudioTreatment { treatment: updated },
            );
        }
    }

    // ── Offset slider with reset ─────────────────────────────────────────
    if let Some(ref anchor) = treatment.anchor {
        let mut offset_s = anchor.offset_us as f64 / 1_000_000.0;
        ui.horizontal(|ui| {
            widgets::labeled_slider(ui, "D\u{00e9}calage", &mut offset_s, -1.5..=1.5, "s");
            if reset_button(ui) {
                offset_s = 0.0;
            }
        });
        let offset_us_new = (offset_s * 1_000_000.0).round() as i64;
        if offset_us_new != anchor.offset_us {
            let mut updated = treatment.clone();
            if let Some(ref mut a) = updated.anchor {
                a.offset_us = offset_us_new;
            }
            apply_edit(
                workspace,
                TextAudioEdit::SetAudioTreatment { treatment: updated },
            );
        }

        let anchor_label = match anchor.kind {
            AudioAnchorKind::Passage => format!(
                "Ancr\u{00e9} au passage {}",
                anchor.passage_id.as_deref().unwrap_or("?")
            ),
            AudioAnchorKind::Token => format!(
                "Ancr\u{00e9} au mot {} (passage {})",
                anchor.token_id.as_deref().unwrap_or("?"),
                anchor.passage_id.as_deref().unwrap_or("?")
            ),
            AudioAnchorKind::Time => format!(
                "Ancrage libre \u{00e0} {:.2}s",
                anchor.time_us.unwrap_or(0) as f64 / 1_000_000.0
            ),
        };
        ui.label(egui::RichText::new(anchor_label).small().color(TEXT_MUTED));
    } else {
        ui.label(
            egui::RichText::new("Aucun ancrage configur\u{00e9}.")
                .small()
                .color(TEXT_MUTED),
        );
    }
}

// ── Pauses section ───────────────────────────────────────────────────────────

fn audio_pauses_section(ui: &mut egui::Ui, workspace: &mut StudioWorkspace) {
    if !collapsible_section_header(ui, "pauses", "Pauses, Silences & Rythme vocal", false) {
        return;
    }

    ui.add_space(2.0);
    super::super::editing_studio_pause_ui::pause_review_panel(ui, workspace);
}
