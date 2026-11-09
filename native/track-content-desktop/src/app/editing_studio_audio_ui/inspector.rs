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

fn find_selected_clip(
    workspace: &StudioWorkspace,
) -> Option<crate::editing_studio::AudioClip> {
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

fn find_treatment(workspace: &StudioWorkspace, clip_id: &str) -> AudioTreatment {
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

fn update_clip_mut<F>(workspace: &mut StudioWorkspace, clip_id: &str, undo_label: &str, f: F)
where
    F: FnOnce(&mut crate::editing_studio::AudioClip),
{
    workspace
        .composition
        .snapshot_undo_coalesced(undo_label);
    if let Some(c) = workspace
        .composition
        .active
        .as_mut()
        .and_then(|comp| comp.audio_clips.iter_mut().find(|item| item.clip_id == clip_id))
    {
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
                        let clip = find_selected_clip(workspace);

                        if let Some(ref c) = clip {
                            clip_summary_card(ui, c, workspace);
                            ui.add_space(3.0);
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
    let section_id = "mixing";
    let is_open = section_is_open(ui, section_id, true);

    let header_clicked = ui
        .add(
            egui::Button::new(
                egui::RichText::new(format!(
                    "{}  Mixage & Dynamique",
                    if is_open { "\u{25bc}" } else { "\u{25b6}" }
                ))
                .small()
                .strong()
                .color(TEXT),
            )
            .frame(false),
        )
        .clicked();
    if header_clicked {
        set_section_open(ui, section_id, !is_open);
    }

    if !is_open {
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
        widgets::labeled_slider(
            ui,
            "Fondu entr\u{00e9}e",
            &mut fade_in,
            0.0..=max_fade,
            "s",
        );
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
        widgets::labeled_slider(
            ui,
            "Fondu sortie",
            &mut fade_out,
            0.0..=max_fade,
            "s",
        );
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
                    target_gain: 0.28,
                    attack_us: 120_000,
                    release_us: 300_000,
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
                .map_or(0.28, |d| d.target_gain);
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
                    _ => 0.28,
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
                    attack_us: 120_000,
                    release_us: 300_000,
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
        let effective_start =
            workspace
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
    let section_id = "anchor";
    let is_open = section_is_open(ui, section_id, true);

    let header_clicked = ui
        .add(
            egui::Button::new(
                egui::RichText::new(format!(
                    "{}  Ancrage temporel & Script",
                    if is_open { "\u{25bc}" } else { "\u{25b6}" }
                ))
                .small()
                .strong()
                .color(TEXT),
            )
            .frame(false),
        )
        .clicked();
    if header_clicked {
        set_section_open(ui, section_id, !is_open);
    }

    if !is_open {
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
            widgets::labeled_slider(
                ui,
                "D\u{00e9}calage",
                &mut offset_s,
                -1.5..=1.5,
                "s",
            );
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
    let section_id = "pauses";
    let is_open = section_is_open(ui, section_id, false);

    let header_clicked = ui
        .add(
            egui::Button::new(
                egui::RichText::new(format!(
                    "{}  Pauses, Silences & Rythme vocal",
                    if is_open { "\u{25bc}" } else { "\u{25b6}" }
                ))
                .small()
                .strong()
                .color(TEXT),
            )
            .frame(false),
        )
        .clicked();
    if header_clicked {
        set_section_open(ui, section_id, !is_open);
    }

    if !is_open {
        return;
    }

    ui.add_space(2.0);
    super::super::editing_studio_pause_ui::pause_review_panel(ui, workspace);
}
