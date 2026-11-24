//! Precise source bounds and navigation for the native rush editor.
use std::path::PathBuf;

use super::app_state::EditingStudioUiState;
use super::editing_studio_theme::*;
use super::egui;
use crate::editing_studio::{
    AnimationProperty, CompositionRenderEngine, TimelineEdit, Workspace, evaluate_property,
    scale_video_time_us,
};

pub(super) const MIN_TIMELINE_ZOOM: f32 = 0.1;

#[derive(Clone)]
struct VideoBoundsDraft {
    original: (i64, i64, i64),
    values: (i64, i64, i64),
}

#[derive(Clone)]
struct VideoPlaybackRateDraft {
    original: f64,
    value: f64,
}

struct VideoInspectorSnapshot {
    composition_id: String,
    clip_id: String,
    bounds: (i64, i64, i64),
    playback_rate: f64,
    render_engine: CompositionRenderEngine,
    track_locked: bool,
    asset_name: String,
    asset_tooltip: String,
    track_name: String,
    scale_x: f64,
    pos_x: f64,
    pos_y: f64,
    opacity: f64,
    composition_size: (u32, u32),
    frame: u32,
    playhead_inside_clip: bool,
}

fn video_inspector_snapshot(workspace: &Workspace) -> Option<VideoInspectorSnapshot> {
    let composition = workspace.composition.active.as_ref()?;
    let selected_clip_id = workspace.composition.selected_clip_id.as_deref()?;
    let clip = composition
        .video_clips
        .iter()
        .find(|clip| clip.clip_id == selected_clip_id)?;
    let asset = composition.asset(&clip.asset_id)?;
    let local_time_us = workspace
        .composition
        .playhead_us
        .saturating_sub(clip.start_us);
    let playhead_inside_clip = (0..clip.duration_us).contains(&local_time_us);
    let property_time_us = local_time_us.clamp(0, clip.duration_us.saturating_sub(1).max(0));
    let frame = crate::editing_studio::us_to_frame(composition, property_time_us).min(
        crate::editing_studio::max_keyframe_frame(composition, clip.duration_us),
    );

    Some(VideoInspectorSnapshot {
        composition_id: composition.composition_id.clone(),
        clip_id: clip.clip_id.clone(),
        bounds: (clip.start_us, clip.source_in_us, clip.duration_us),
        playback_rate: composition.video_playback_rate(&clip.clip_id),
        render_engine: composition.render_engine,
        track_locked: composition.track_is_locked(&clip.track_id),
        asset_name: asset.name.clone(),
        asset_tooltip: format!(
            "CLIP VIDÉO · {} × {} · {:.3} i/s\nSource disponible : {:.3} s\n{}",
            asset.width,
            asset.height,
            asset.fps_num as f64 / asset.fps_den.max(1) as f64,
            asset.duration_us as f64 / 1_000_000.0,
            asset.path
        ),
        track_name: composition
            .tracks
            .iter()
            .find(|track| track.track_id == clip.track_id)
            .map_or_else(|| "Piste".to_owned(), |track| track.name.clone()),
        scale_x: evaluate_property(
            composition,
            &clip.clip_id,
            AnimationProperty::ScaleX,
            property_time_us,
        ),
        pos_x: evaluate_property(
            composition,
            &clip.clip_id,
            AnimationProperty::PositionX,
            property_time_us,
        ),
        pos_y: evaluate_property(
            composition,
            &clip.clip_id,
            AnimationProperty::PositionY,
            property_time_us,
        ),
        opacity: evaluate_property(
            composition,
            &clip.clip_id,
            AnimationProperty::Opacity,
            property_time_us,
        ),
        composition_size: (composition.width, composition.height),
        frame,
        playhead_inside_clip,
    })
}

fn preview_mode_id(workspace: &Workspace) -> egui::Id {
    egui::Id::new((
        "studio-expanded-preview",
        &workspace.project_id,
        workspace
            .composition
            .active
            .as_ref()
            .map(|c| &c.composition_id),
    ))
}

pub(super) fn preview_expanded(ctx: &egui::Context, workspace: &Workspace) -> bool {
    ctx.data(|data| data.get_temp::<bool>(preview_mode_id(workspace)))
        .unwrap_or(false)
}

pub(super) fn set_preview_expanded(ctx: &egui::Context, workspace: &Workspace, expanded: bool) {
    ctx.data_mut(|data| data.insert_temp(preview_mode_id(workspace), expanded));
}

pub(super) fn expanded_preview_controls(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut Workspace,
) {
    ui.horizontal_wrapped(|ui| {
        if ui.button("Retour au montage").clicked() {
            set_preview_expanded(ctx, workspace, false);
        }
        let seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
        let (frame, duration) =
            workspace
                .composition
                .active
                .as_ref()
                .map_or((1.0 / 30.0, 0.0), |c| {
                    (
                        c.fps_den.max(1) as f64 / c.fps_num.max(1) as f64,
                        c.duration_us() as f64 / 1_000_000.0,
                    )
                });
        if ui.small_button("−1 image").clicked() {
            seek(workspace, seconds - frame);
        }
        if ui.small_button("+1 image").clicked() {
            seek(workspace, seconds + frame);
        }
        let mut entry = seconds;
        if ui
            .add(
                egui::DragValue::new(&mut entry)
                    .range(0.0..=duration)
                    .speed(frame)
                    .min_decimals(3)
                    .max_decimals(6)
                    .suffix(" s"),
            )
            .changed()
        {
            seek(workspace, entry);
        }
        if ui
            .add_enabled(
                workspace.composition.can_split_selected(),
                egui::Button::new("Couper au curseur"),
            )
            .clicked()
        {
            workspace.composition.split_selected();
        }
        if ui
            .add_enabled(
                workspace.composition.can_undo(),
                egui::Button::new("Annuler"),
            )
            .clicked()
        {
            workspace.composition.undo();
        }
    });
}

pub(super) fn video_inspector(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    in_montage_video: bool,
    show_pause_panel: bool,
    active_tab: usize,
) {
    let Some(snapshot) = video_inspector_snapshot(workspace) else {
        return;
    };
    let VideoInspectorSnapshot {
        composition_id,
        clip_id,
        bounds: original,
        playback_rate,
        render_engine,
        track_locked,
        asset_name,
        asset_tooltip,
        track_name,
        scale_x,
        pos_x,
        pos_y,
        opacity,
        composition_size: (comp_width, comp_height),
        frame,
        playhead_inside_clip,
    } = snapshot;
    let id = egui::Id::new(("studio-video-bounds", &composition_id, &clip_id));
    let mut draft = ui
        .data_mut(|data| data.get_temp::<VideoBoundsDraft>(id))
        .filter(|draft| draft.original == original)
        .unwrap_or(VideoBoundsDraft {
            original,
            values: original,
        });
    let track_sub = format!("Clip sélectionné · {track_name}");

            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("▶").size(11.0).color(ACCENT()));
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(&asset_name)
                            .strong()
                            .color(TEXT())
                            .size(TEXT_BODY),
                    )
                    .truncate(),
                )
                .on_hover_text(&asset_tooltip);
            });
            ui.add_space(2.0);
            ui.label(
                egui::RichText::new(track_sub)
                    .size(TEXT_SMALL)
                    .color(TEXT_MUTED()),
            );


    let can_apply = !track_locked && draft.values != original;
    let mut apply = false;

    // Rendu selon l'onglet de domaine actif (Parité CapCut: Vidéo, Audio, Vitesse, Animation)
    match active_tab {
        0 => {
            // ── Onglet 0: Vidéo (Cadrage & Transformation) ──
            super::editing_studio_composition_ui::inspector_visual_framing_selector(ui, workspace);
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("CADRAGE & TRANSFORMATION")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(6.0);

            let can_edit_transform = !track_locked && playhead_inside_clip;
            ui.add_enabled_ui(can_edit_transform, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Échelle")
                            .color(TEXT_MUTED())
                            .size(TEXT_BODY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut val = (scale_x * 100.0).round();
                        if ui
                            .add_sized(
                                egui::vec2(96.0, 24.0),
                                egui::DragValue::new(&mut val)
                                    .speed(1.0)
                                    .range(0.0..=1000.0)
                                    .min_decimals(0)
                                    .max_decimals(0)
                                    .suffix(" %"),
                            )
                            .changed()
                        {
                            let factor = val / 100.0;
                            workspace.composition.apply_edit(TimelineEdit::SetKeyframe {
                                clip_id: clip_id.clone(),
                                property: AnimationProperty::ScaleX,
                                frame,
                                value: factor,
                                interpolation: crate::editing_studio::KeyframeInterpolation::Linear,
                            });
                            workspace.composition.apply_edit(TimelineEdit::SetKeyframe {
                                clip_id: clip_id.clone(),
                                property: AnimationProperty::ScaleY,
                                frame,
                                value: factor,
                                interpolation: crate::editing_studio::KeyframeInterpolation::Linear,
                            });
                        }
                    });
                });

                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Position X / Y")
                            .color(TEXT_MUTED())
                            .size(TEXT_BODY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut y_val = pos_y.round();
                        let mut x_val = pos_x.round();
                        let y_changed = ui
                            .add_sized(
                                egui::vec2(44.0, 24.0),
                                egui::DragValue::new(&mut y_val)
                                    .speed(1.0)
                                    .range(-(comp_height as f64) * 8.0..=(comp_height as f64) * 8.0)
                                    .min_decimals(0)
                                    .max_decimals(0)
                                    .suffix(" px"),
                            )
                            .changed();
                        let x_changed = ui
                            .add_sized(
                                egui::vec2(44.0, 24.0),
                                egui::DragValue::new(&mut x_val)
                                    .speed(1.0)
                                    .range(-(comp_width as f64) * 8.0..=(comp_width as f64) * 8.0)
                                    .min_decimals(0)
                                    .max_decimals(0)
                                    .suffix(" px"),
                            )
                            .changed();

                        if x_changed {
                            workspace.composition.apply_edit(TimelineEdit::SetKeyframe {
                                clip_id: clip_id.clone(),
                                property: AnimationProperty::PositionX,
                                frame,
                                value: x_val,
                                interpolation: crate::editing_studio::KeyframeInterpolation::Linear,
                            });
                        }
                        if y_changed {
                            workspace.composition.apply_edit(TimelineEdit::SetKeyframe {
                                clip_id: clip_id.clone(),
                                property: AnimationProperty::PositionY,
                                frame,
                                value: y_val,
                                interpolation: crate::editing_studio::KeyframeInterpolation::Linear,
                            });
                        }
                    });
                });

                ui.add_space(4.0);

                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new("Opacité")
                            .color(TEXT_MUTED())
                            .size(TEXT_BODY),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let mut val = (opacity * 100.0).round();
                        if ui
                            .add_sized(
                                egui::vec2(96.0, 24.0),
                                egui::DragValue::new(&mut val)
                                    .speed(1.0)
                                    .range(0.0..=100.0)
                                    .min_decimals(0)
                                    .max_decimals(0)
                                    .suffix(" %"),
                            )
                            .changed()
                        {
                            let factor = (val / 100.0).clamp(0.0, 1.0);
                            workspace.composition.apply_edit(TimelineEdit::SetKeyframe {
                                clip_id: clip_id.clone(),
                                property: AnimationProperty::Opacity,
                                frame,
                                value: factor,
                                interpolation: crate::editing_studio::KeyframeInterpolation::Linear,
                            });
                        }
                    });
                });
            });
            if track_locked {
                ui.small("Piste verrouillée : déverrouille-la pour modifier ce clip.");
            } else if !playhead_inside_clip {
                ui.small("Place le curseur dans le clip sélectionné pour modifier son cadrage.");
            }
            if show_pause_panel {
                super::editing_studio_pause_ui::pause_review_panel(ui, workspace);
            }
            super::editing_studio_speech_ui::classification_panel(ui, workspace, in_montage_video);
        }
        1 => {
            // ── Onglet 1: Audio ──
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("FLUX AUDIO ASSOCIÉ")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("Piste").color(TEXT_MUTED()).size(TEXT_BODY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new(&track_name).color(TEXT()).size(TEXT_BODY));
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("État de la piste").color(TEXT_MUTED()).size(TEXT_BODY));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let status = if track_locked { "Verrouillée" } else { "Active" };
                    ui.label(egui::RichText::new(status).color(if track_locked { TEXT_MUTED() } else { ACCENT() }).size(TEXT_BODY));
                });
            });
            ui.add_space(6.0);
            ui.small("Le flux audio de ce rush est synchronisé nativement avec le flux vidéo.");
        }
        2 => {
            // ── Onglet 2: Vitesse ──
            let read_only = workspace.composition.read_only();
            let playback_rate_applied = video_playback_rate_panel(
                ui,
                workspace,
                &composition_id,
                &clip_id,
                original.2,
                playback_rate,
                render_engine,
                track_locked,
                read_only,
            );
            if playback_rate_applied
                && let Some(bounds) = workspace
                    .composition
                    .active
                    .as_ref()
                    .and_then(|composition| {
                        composition
                            .video_clips
                            .iter()
                            .find(|clip| clip.clip_id == clip_id)
                    })
                    .map(|clip| (clip.start_us, clip.source_in_us, clip.duration_us))
            {
                if draft.values.0 == original.0 {
                    draft.values.0 = bounds.0;
                }
                if draft.values.1 == original.1 {
                    draft.values.1 = bounds.1;
                }
                if draft.values.2 == original.2 {
                    draft.values.2 = bounds.2;
                }
                draft.original = bounds;
            }

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("BORNES TEMPORELLES DU CLIP")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(6.0);
            ui.add_enabled_ui(!track_locked, |ui| {
                seconds_field(ui, "Position timeline", &mut draft.values.0, false);
                ui.add_space(4.0);
                seconds_field(ui, "Entrée source", &mut draft.values.1, false);
                ui.add_space(4.0);
                seconds_field(ui, "Durée", &mut draft.values.2, true);
            });
            ui.add_space(8.0);
            let button_width =
                (ui.available_width() - ui.spacing().button_padding.x * 2.0).max(0.0);
            let button = ui.add_enabled(
                can_apply,
                egui::Button::new(
                    egui::RichText::new("Appliquer les bornes")
                        .size(TEXT_BODY)
                        .color(if can_apply { ACCENT() } else { TEXT_DISABLED() }),
                )
                .small()
                .min_size(egui::vec2(button_width, 26.0))
                .fill(PANEL_HEADER())
                .stroke(egui::Stroke::new(1.0, SEPARATOR())),
            );
            if button
                .on_hover_text(
                    "Le fichier source reste intact. Annuler restaure le montage précédent.",
                )
                .clicked()
            {
                apply = true;
            }
        }
        _ => {
            // ── Onglet 3+: Animation ──
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new("ANIMATION & TRAJECTOIRES")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(6.0);
            ui.small("Utilise la timeline d'animation et de trajectoires ci-dessous pour insérer des points clés sur l'échelle, la position et l'opacité.");
        }
    }

    if apply {
        workspace.composition.apply_edit(TimelineEdit::SetBounds {
            clip_id: clip_id.clone(),
            start_us: draft.values.0,
            source_in_us: draft.values.1,
            duration_us: draft.values.2,
        });
    }
    ui.data_mut(|data| data.insert_temp(id, draft.clone()));
}

fn video_playback_rate_panel(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    composition_id: &str,
    clip_id: &str,
    clip_duration_us: i64,
    playback_rate: f64,
    render_engine: CompositionRenderEngine,
    track_locked: bool,
    read_only: bool,
) -> bool {
    let id = egui::Id::new(("studio-video-playback-rate", composition_id, clip_id));
    let mut draft = ui
        .data_mut(|data| data.get_temp::<VideoPlaybackRateDraft>(id))
        .filter(|draft| draft.original.to_bits() == playback_rate.to_bits())
        .unwrap_or(VideoPlaybackRateDraft {
            original: playback_rate,
            value: playback_rate,
        });
    let source_duration_us = scale_video_time_us(clip_duration_us, playback_rate);
    let controls_enabled = !track_locked && !read_only;
    let numeric_rate_enabled =
        controls_enabled && render_engine != CompositionRenderEngine::Hyperframes;
    let mut preset_rate = None;
    let mut commit_numeric_rate = false;
    let mut rate_applied = false;

    ui.add_space(8.0);
    ui.separator();
    ui.add_space(6.0);            ui.label(
                egui::RichText::new("LECTURE VIDÉO")
                    .small()
                    .strong()
                    .color(ACCENT()),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Vitesse")
                        .color(TEXT_MUTED())
                        .size(TEXT_BODY),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let response = ui.add_enabled(
                        numeric_rate_enabled,
                        egui::DragValue::new(&mut draft.value)
                            .range(0.25..=4.0)
                            .speed(0.01)
                            .min_decimals(2)
                            .max_decimals(2)
                            .custom_formatter(|value, _| format!("{value:.2}").replace('.', ","))
                            .custom_parser(|text| text.replace(',', ".").parse::<f64>().ok())
                            .suffix("×"),
                    );
                    commit_numeric_rate = numeric_rate_enabled
                        && (response.drag_stopped() || response.lost_focus());
                });
            });
            ui.horizontal_wrapped(|ui| {
                for (label, rate) in [
                    ("0,5×", 0.5_f64),
                    ("1×", 1.0),
                    ("1,5×", 1.5),
                    ("2×", 2.0),
                ] {
                    let selected = draft.value.to_bits() == rate.to_bits();
                    let preset_enabled = controls_enabled
                        && (render_engine != CompositionRenderEngine::Hyperframes || rate == 1.0);
                    let button = ui.add_enabled(
                        preset_enabled,
                        egui::Button::new(
                            egui::RichText::new(label)
                                .size(TEXT_SMALL)
                                .color(if selected { ACCENT() } else { TEXT_MUTED() }),
                        )
                        .small()
                        .min_size(egui::vec2(48.0, 24.0))
                        .fill(if selected { PANEL_HEADER() } else { PANEL_RAISED() })
                        .stroke(egui::Stroke::new(
                            1.0,
                            if selected { ACCENT() } else { SEPARATOR() },
                        )),
                    );
                    if button.clicked() {
                        preset_rate = Some(rate);
                    }
                }
            });

            if let Some(rate) = preset_rate {
                draft.value = rate;
            }
            if !draft.value.is_finite() {
                draft.value = playback_rate;
            } else {
                draft.value = draft.value.clamp(0.25, 4.0);
            }
            let requested_rate = preset_rate.or_else(|| {
                (commit_numeric_rate && draft.value.to_bits() != playback_rate.to_bits())
                    .then_some(draft.value)
            });
            if let Some(rate) = requested_rate.filter(|rate| rate.to_bits() != playback_rate.to_bits())
                && workspace.composition.apply_edit(TimelineEdit::SetPlaybackRate {
                    clip_id: clip_id.to_owned(),
                    playback_rate: rate,
                })
            {
                draft.original = rate;
                draft.value = rate;
                rate_applied = true;
            }

            let preview_duration_us = (source_duration_us as f64 / draft.value).round() as i64;
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new("Durée sur la timeline")
                        .size(TEXT_SMALL)
                        .color(TEXT_MUTED()),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let seconds = preview_duration_us as f64 / 1_000_000.0;
                    ui.label(
                        egui::RichText::new(format!("{seconds:.1} s").replace('.', ","))
                            .size(TEXT_SMALL)
                            .color(TEXT()),
                    );
                });
            });
            ui.add_space(4.0);
            ui.small("Le son intégré suit la vitesse; la piste voix reste indépendante.");
            ui.small("Les préréglages s’appliquent tout de suite; la valeur saisie se valide en quittant le champ. Annuler restaure le changement.");
            if track_locked {
                ui.small("Piste verrouillée : déverrouille-la pour modifier la vitesse.");
            } else if read_only {
                ui.small("Montage en lecture seule : la vitesse ne peut pas être modifiée.");
            }
            if render_engine == CompositionRenderEngine::Hyperframes
                && (draft.value - 1.0).abs() > f64::EPSILON
            {
                ui.add_space(4.0);
                ui.label(
                    egui::RichText::new(
                        "HyperFrames ne prend pas encore en charge cette vitesse. Rétablis 1× ou choisis le moteur PixiJS avant l’export.",
                    )
                    .small()
                    .color(WARNING()),
                );
            }

    ui.data_mut(|data| data.insert_temp(id, draft));
    rate_applied
}

fn seconds_field(ui: &mut egui::Ui, label: &str, time_us: &mut i64, positive: bool) {
    let mut seconds = *time_us as f64 / 1_000_000.0;
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(label).color(TEXT_MUTED()).size(TEXT_BODY));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_sized(
                    egui::vec2(96.0, 24.0),
                    egui::DragValue::new(&mut seconds)
                        .speed(0.001)
                        .range((if positive { 0.000001 } else { 0.0 })..=21_600.0)
                        .min_decimals(3)
                        .max_decimals(3)
                        .suffix(" s"),
                )
                .changed()
            {
                *time_us = (seconds * 1_000_000.0).round() as i64;
            }
        });
    });
}

pub(super) fn seek(workspace: &mut Workspace, seconds: f64) {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return;
    };
    let frame =
        (seconds.max(0.0) * composition.fps_num as f64 / composition.fps_den.max(1) as f64).round();
    let time_us = (frame * 1_000_000.0 * composition.fps_den.max(1) as f64
        / composition.fps_num.max(1) as f64)
        .round() as i64;
    workspace.composition.set_playhead_us(time_us);
    workspace.current_time_seconds = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let _ = workspace
        .player
        .command("seek", Some(workspace.current_time_seconds));
}

pub(super) fn zoom(workspace: &mut Workspace, factor: f32, duration: f64, anchor: f64, ratio: f64) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let fps = workspace
        .composition
        .active
        .as_ref()
        .map_or(30.0, |c| c.fps_num as f64 / c.fps_den.max(1) as f64);
    let min_span = (8.0 / fps).max(0.1).min(duration);
    let max_zoom = (duration / min_span).max(1.0) as f32;
    workspace.timeline_zoom = (workspace.timeline_zoom * factor).clamp(MIN_TIMELINE_ZOOM, max_zoom);
    let span = duration / workspace.timeline_zoom as f64;
    workspace.timeline_start_seconds =
        (anchor - ratio.clamp(0.0, 1.0) * span).clamp(0.0, (duration - span).max(0.0));
}

pub(super) fn zoom_at_playhead(workspace: &mut Workspace, factor: f32, duration: f64) {
    let old_span = duration / workspace.timeline_zoom.max(MIN_TIMELINE_ZOOM) as f64;
    let anchor = workspace.composition.playhead_us as f64 / 1_000_000.0;
    let ratio = ((anchor - workspace.timeline_start_seconds) / old_span).clamp(0.0, 1.0);
    zoom(workspace, factor, duration, anchor, ratio);
}

pub(super) fn fit_timeline(workspace: &mut Workspace) {
    workspace.timeline_zoom = 1.0;
    workspace.timeline_start_seconds = 0.0;
}

pub(super) fn normalize_view(workspace: &mut Workspace, duration: f64) {
    if !workspace.timeline_zoom.is_finite() || workspace.timeline_zoom < MIN_TIMELINE_ZOOM {
        workspace.timeline_zoom = MIN_TIMELINE_ZOOM;
    }
    let start = workspace.timeline_start_seconds;
    zoom(workspace, 1.0, duration, start, 0.0);
}

pub(super) const TIMELINE_NAVIGATION_HEIGHT: f32 = 11.0;

pub(super) fn navigation_visible(workspace: &Workspace, duration: f64) -> bool {
    if duration <= 0.0 || workspace.timeline_zoom <= 1.001 {
        return false;
    }
    let span = duration / workspace.timeline_zoom.max(MIN_TIMELINE_ZOOM) as f64;
    span < duration - 0.001
}

pub(super) fn navigation(ui: &mut egui::Ui, workspace: &mut Workspace, duration: f64) {
    if !navigation_visible(workspace, duration) {
        return;
    }
    let span = duration / workspace.timeline_zoom.max(MIN_TIMELINE_ZOOM) as f64;
    let max_start = (duration - span).max(0.0);
    workspace.timeline_start_seconds = workspace.timeline_start_seconds.clamp(0.0, max_start);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), TIMELINE_NAVIGATION_HEIGHT),
        egui::Sense::click_and_drag(),
    );
    let rail = rect.shrink2(egui::vec2(0.0, 3.0));
    let painter = ui.painter();
    painter.rect_filled(
        rail,
        egui::CornerRadius::same(3),
        SEPARATOR(),
    );
    let thumb_width = (rail.width() * (span / duration) as f32).clamp(18.0, rail.width());
    let max_thumb_x = (rail.right() - thumb_width).max(rail.left());
    let thumb_x = rail.left()
        + (max_thumb_x - rail.left())
            * (workspace.timeline_start_seconds / max_start.max(0.000001)) as f32;
    let thumb_rect = egui::Rect::from_min_size(
        egui::pos2(thumb_x, rail.top()),
        egui::vec2(thumb_width, rail.height()),
    );
    painter.rect_filled(
        thumb_rect,
        egui::CornerRadius::same(3),
        TEXT_DISABLED(),
    );
    response
        .clone()
        .on_hover_text("Faire défiler la fenêtre visible de la timeline");
    if max_start > 0.000001
        && (response.clicked() || response.dragged())
        && let Some(pointer) = response.interact_pointer_pos()
    {
        let ratio = ((pointer.x - rail.left()) / rail.width().max(1.0)).clamp(0.0, 1.0) as f64;
        workspace.timeline_start_seconds = (ratio * duration - span * 0.5).clamp(0.0, max_start);
    }
}

pub(super) fn add_clip_menu(
    ui: &mut egui::Ui,
    workspace: &mut Workspace,
    editor_ui: &mut EditingStudioUiState,
    text_enabled: bool,
    composition_layers: bool,
) {
    let can_import =
        !workspace.composition.read_only() && !workspace.composition.media_import_pending();
    let can_add_text = text_enabled && workspace.composition.can_add_text_clip();
    let track_locked = workspace
        .composition
        .active_track_id()
        .zip(workspace.composition.active.as_ref())
        .is_some_and(|(track_id, composition)| composition.track_is_locked(&track_id));
    let text_disabled_tooltip = if workspace.composition.read_only() {
        "Le montage est en lecture seule."
    } else if workspace.composition.active.is_none() {
        "Ouvre un montage pour ajouter un clip texte."
    } else if track_locked {
        "Déverrouille la piste sélectionnée pour y ajouter un clip."
    } else {
        "Le texte n’est pas disponible dans cette vue."
    };
    let add_track_disabled_tooltip = if workspace.composition.read_only() {
        "Le montage est en lecture seule."
    } else if workspace.composition.active.is_none() {
        "Ouvre un montage pour ajouter une piste ou un calque."
    } else {
        "La limite de pistes de ce montage est atteinte."
    };
    let add_menu = ui.menu_button(egui::RichText::new("+").size(17.0).color(TEXT_ICON()), |ui| {
        let image_response = ui
            .add_enabled(
                can_import && !track_locked,
                egui::Button::new("Image fixe…"),
            )
            .on_disabled_hover_text(if workspace.composition.read_only() {
                "Le montage est en lecture seule."
            } else if workspace.composition.media_import_pending() {
                "Attends la fin de l’opération média en cours."
            } else {
                "Déverrouille la piste sélectionnée pour y ajouter un média."
            });
        if image_response.clicked() {
            workspace.composition.request_image_import(ui.ctx());
            ui.close();
        }
        if ui
            .add_enabled(can_add_text, egui::Button::new("Texte"))
            .on_disabled_hover_text(text_disabled_tooltip)
            .clicked()
        {
            workspace.composition.add_text_clip();
            ui.close();
        }
        let video_response = ui
            .add_enabled(can_import && !track_locked, egui::Button::new("Vidéo…"))
            .on_disabled_hover_text(if workspace.composition.read_only() {
                "Le montage est en lecture seule."
            } else if workspace.composition.media_import_pending() {
                "Attends la fin de l’opération média en cours."
            } else {
                "Déverrouille la piste sélectionnée pour y ajouter un média."
            });
        if video_response.clicked() {
            workspace.composition.request_video_import(ui.ctx());
            ui.close();
        }
        let audio_response = ui.add_enabled_ui(can_import && !track_locked, |ui| {
            ui.menu_button("Audio", |ui| {
                for (kind, label) in [
                    (crate::editing_studio::AudioClipKind::Voiceover, "Voix off"),
                    (crate::editing_studio::AudioClipKind::Music, "Musique"),
                    (crate::editing_studio::AudioClipKind::Effect, "Effet sonore"),
                ] {
                    if ui.button(label).clicked() {
                        workspace.composition.request_audio_import(kind, ui.ctx());
                        ui.close();
                    }
                }
            })
        });
        audio_response
            .response
            .on_disabled_hover_text(if workspace.composition.read_only() {
                "Le montage est en lecture seule."
            } else if workspace.composition.media_import_pending() {
                "Attends la fin de l’opération média en cours."
            } else {
                "Déverrouille la piste sélectionnée pour y ajouter un média audio."
            });
        ui.separator();
        let teaser_ready = super::editing_studio_recap_ui::recap_can_open_from_timeline(
            &workspace.composition,
            &editor_ui.recap,
        );
        let teaser_response = ui
            .add_enabled(
                teaser_ready,
                egui::Button::new("Teaser / Récapitulatif animé"),
            )
            .on_disabled_hover_text(if editor_ui.recap.running() {
                "Attends la fin du teaser en cours."
            } else if workspace.composition.read_only() {
                "Le montage est en lecture seule."
            } else {
                "Un teaser demande au moins trois rushs sur des pistes visibles."
            });
        if teaser_response.clicked() {
            super::editing_studio_recap_ui::open_recap_generator(
                &mut editor_ui.recap,
                &workspace.composition,
                crate::editing_studio::RecapScope::AllVisibleTracks,
            );
            ui.close();
        }
        let can_add_sequencer = workspace.composition.active.is_some()
            && !workspace.composition.read_only()
            && !track_locked;
        let sequencer_response = ui
            .add_enabled(
                can_add_sequencer,
                egui::Button::new("🎞️ Séquenceur d’images…"),
            )
            .on_disabled_hover_text(if workspace.composition.read_only() {
                "Le montage est en lecture seule."
            } else if track_locked {
                "Déverrouille la piste sélectionnée pour y ajouter un séquenceur."
            } else {
                "Ouvre un montage pour ajouter un séquenceur d’images."
            });
        if sequencer_response.clicked() {
            create_sequencer_at_playhead(workspace);
            ui.close();
        }
        ui.separator();
        let add_track_label = if composition_layers {
            "Ajouter un calque"
        } else {
            "Ajouter une piste"
        };
        let add_track_response = ui
            .add_enabled(
                workspace.composition.can_add_track(),
                egui::Button::new(add_track_label),
            )
            .on_disabled_hover_text(add_track_disabled_tooltip);
        if add_track_response.clicked() {
            if let Some(track_id) = workspace.composition.active_track_id() {
                workspace
                    .composition
                    .insert_track_relative(&track_id, false);
            }
            ui.close();
        }
        ui.separator();
        if ui.button("Importer les légendes CapCut…").clicked() {
            if composition_layers {
                editor_ui.timeline_composition_panel =
                    super::app_state::EditingStudioCompositionPanel::Text;
                editor_ui.timeline_workspace_panel_open = true;
                editor_ui.timeline_last_open_sidebar =
                    Some(super::app_state::EditingStudioTimelineSidebar::Workspace);
            } else {
                editor_ui.composition_panel = super::app_state::EditingStudioCompositionPanel::Text;
            }
            ui.close();
        }
    });
    let response = add_menu
        .response
        .on_hover_text("Ajouter un média, du texte, de l’audio ou une piste");
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Button,
            true,
            "Ajouter un média ou une piste",
        )
    });
    ui.painter().circle_filled(
        egui::pos2(response.rect.right() - 4.0, response.rect.top() + 4.0),
        1.8,
        ACCENT(),
    );
}

pub(super) fn toolbar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut Workspace,
    editor_ui: &mut EditingStudioUiState,
    duration: f64,
    show_add_menu: bool,
    ffmpeg_executable: Result<PathBuf, String>,
    composition_layers: bool,
) {
    let can_zoom = workspace.composition.active.is_some();
    let can_delete = workspace.composition.can_delete_selected();
    let link_pending = workspace.composition.link_pending();
    let selected_on_main_track = workspace.composition.selected_clip_is_on_main_track();
    let selected_track_locked = workspace.composition.selected_clip_track_is_locked();
    let main_track_ripple =
        workspace.composition.main_track_magnet_enabled() && selected_on_main_track;
    let delete_tooltip = if main_track_ripple {
        "Supprimer · l’aimant raccorde uniquement la piste principale"
    } else if selected_track_locked {
        "Supprimer le clip sélectionné, même si sa piste est verrouillée"
    } else {
        "Supprimer en laissant un espace"
    };
    let max_zoom = workspace
        .composition
        .active
        .as_ref()
        .map_or(1.0, |composition| {
            let fps = composition.fps_num as f64 / composition.fps_den.max(1) as f64;
            let min_span = (8.0 / fps.max(1.0)).max(0.1).min(duration);
            (duration / min_span).max(1.0) as f32
        });

    ui.spacing_mut().item_spacing.x = 3.0;
    ui.horizontal_wrapped(|ui| {
        if show_add_menu {
            add_clip_menu(ui, workspace, editor_ui, true, composition_layers);
            ui.separator();
        }

        let broll_active = editor_ui.broll_assembly.active;
        let pointer_tooltip = if link_pending {
            "Revenir à Sélection et annuler la liaison en attente"
        } else if broll_active {
            "Revenir à Sélection et fermer le mode B-roll (Échap)"
        } else {
            "Outil Sélection actif"
        };
        if timeline_toggle_icon_button(
            ui,
            "timeline-pointer",
            pointer_tooltip,
            TimelineIcon::Pointer,
            true,
            !link_pending && !broll_active,
            ACCENT(),
        ) {
            workspace.composition.cancel_pending_link();
            if broll_active {
                editor_ui.broll_assembly.reset();
            }
        }
        ui.separator();
        if timeline_icon_button(
            ui,
            "timeline-undo",
            "Annuler",
            TimelineIcon::Undo,
            workspace.composition.can_undo(),
        ) {
            workspace.composition.undo();
        }
        if timeline_icon_button(
            ui,
            "timeline-redo",
            "Rétablir",
            TimelineIcon::Redo,
            workspace.composition.can_redo(),
        ) {
            workspace.composition.redo();
        }
        if timeline_icon_button(
            ui,
            "timeline-split",
            "Couper au curseur (Ctrl+B)",
            TimelineIcon::Split,
            workspace.composition.can_split_selected(),
        ) {
            workspace.composition.split_selected();
        }
        if timeline_icon_button(
            ui,
            "timeline-delete-left",
            if main_track_ripple {
                "Supprimer à gauche du curseur · l’aimant du montage principal raccorde sa piste"
            } else {
                "Supprimer à gauche du curseur sans déplacer les autres clips"
            },
            TimelineIcon::DeleteLeft,
            workspace.composition.can_delete_selected_side(),
        ) {
            workspace.composition.delete_left_of_playhead();
        }
        if timeline_icon_button(
            ui,
            "timeline-delete-right",
            if main_track_ripple {
                "Supprimer à droite du curseur · l’aimant du montage principal raccorde sa piste"
            } else {
                "Supprimer à droite du curseur sans déplacer les autres clips"
            },
            TimelineIcon::DeleteRight,
            workspace.composition.can_delete_selected_side(),
        ) {
            workspace.composition.delete_right_of_playhead();
        }
        if timeline_icon_button(
            ui,
            "timeline-delete",
            delete_tooltip,
            TimelineIcon::Delete,
            can_delete,
        ) {
            workspace.composition.remove_selected();
        }
        if timeline_icon_button(
            ui,
            "timeline-add-marker",
            "Ajouter un marqueur au curseur de lecture",
            TimelineIcon::Marker,
            workspace.composition.can_add_timeline_marker(),
        ) {
            workspace.composition.add_timeline_marker();
        }
        if timeline_icon_button(
            ui,
            "timeline-ripple-delete",
            "Supprimer et raccorder les clips suivants",
            TimelineIcon::Ripple,
            can_delete,
        ) {
            workspace.composition.remove_selected_with_ripple(true);
        }
        // Le layout `right_to_left` ancre les contrôles sur le bord réel de la barre :
        // l'ancien spacer, calculé sur une largeur estimée, laissait un vide résiduel
        // quand le groupe mesurait moins que l'estimation. `main_wrap` reprend la
        // deuxième rangée quand la place manque, au lieu de chevaucher les outils de gauche.
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center).with_main_wrap(true),
            |ui| {
                if editor_ui.view == super::app_state::EditingStudioView::Rhythm {
                    super::editing_studio_composition_ui::timeline_share_selection_button(
                        ui,
                        &mut workspace.composition,
                    );
                    ui.separator();
                    if !composition_layers {
                        super::editing_studio_ab_ui::draw_toolbar_button(
                            ui, ctx, workspace, editor_ui,
                        );
                    }
                }
                if timeline_icon_button(
                    ui,
                    "timeline-fit",
                    "Ajuster toute la durée à l’écran",
                    TimelineIcon::Fit,
                    can_zoom
                        && (workspace.timeline_zoom != 1.0
                            || workspace.timeline_start_seconds > 0.0),
                ) {
                    fit_timeline(workspace);
                }
                if timeline_icon_button(
                    ui,
                    "timeline-zoom-in",
                    "Augmenter le zoom",
                    TimelineIcon::ZoomIn,
                    can_zoom && workspace.timeline_zoom < max_zoom,
                ) {
                    zoom_at_playhead(workspace, 1.4, duration);
                }
                let mut zoom_value = workspace.timeline_zoom;
                ui.spacing_mut().slider_width = 86.0;
                if ui
                    .add_enabled(
                        can_zoom && max_zoom > MIN_TIMELINE_ZOOM,
                        egui::Slider::new(&mut zoom_value, MIN_TIMELINE_ZOOM..=max_zoom)
                            .logarithmic(true)
                            .show_value(false),
                    )
                    .on_hover_text(format!("Zoom timeline · {:.1}×", workspace.timeline_zoom))
                    .changed()
                {
                    zoom_at_playhead(
                        workspace,
                        zoom_value / workspace.timeline_zoom.max(MIN_TIMELINE_ZOOM),
                        duration,
                    );
                }
                if timeline_icon_button(
                    ui,
                    "timeline-zoom-out",
                    "Réduire le zoom",
                    TimelineIcon::ZoomOut,
                    can_zoom && workspace.timeline_zoom > MIN_TIMELINE_ZOOM,
                ) {
                    zoom_at_playhead(workspace, 1.0 / 1.4, duration);
                }
                ui.separator();
                let linked_selection = workspace.composition.selected_clip_is_linked();
                let link_tooltip = if link_pending {
                    "Annuler la sélection du second clip"
                } else if linked_selection {
                    "Délier le clip sélectionné"
                } else {
                    "Sélectionner un clip puis choisir un second clip à lier"
                };
                if timeline_toggle_icon_button(
                    ui,
                    "timeline-link",
                    link_tooltip,
                    TimelineIcon::Link,
                    workspace.composition.can_toggle_link_selected(),
                    link_pending || linked_selection,
                    ACCENT(),
                ) {
                    workspace.composition.toggle_link_selected();
                }
                let snap_enabled = workspace.composition.snap_enabled();
                if timeline_toggle_icon_button(
                    ui,
                    "timeline-snap",
                    if snap_enabled {
                        "Auto Snapping activé · alignement aux bords des clips et au curseur"
                    } else {
                        "Activer Auto Snapping · alignement aux bords des clips et au curseur"
                    },
                    TimelineIcon::AutoSnap,
                    true,
                    snap_enabled,
                    ACCENT(),
                ) {
                    let enabled = workspace.composition.toggle_snap();
                    workspace.composition.notice = Some(if enabled {
                        "Auto Snapping activé.".into()
                    } else {
                        "Auto Snapping désactivé.".into()
                    });
                }
                if timeline_toggle_icon_button(
                    ui,
                    "timeline-main-track-magnet",
                    if workspace.composition.main_track_magnet_enabled() {
                        "Aimant du montage principal activé · raccorde cette piste si elle est déverrouillée"
                    } else {
                        "Activer l’aimant du montage principal · les suppressions raccorderont cette piste"
                    },
                    TimelineIcon::MainTrackMagnet,
                    workspace.composition.active.is_some(),
                    workspace.composition.main_track_magnet_enabled(),
                    ACCENT(),
                ) {
                    let enabled = workspace.composition.toggle_main_track_magnet();
                    workspace.composition.notice = Some(if enabled {
                        "Aimant du montage principal activé.".into()
                    } else {
                        "Aimant du montage principal désactivé.".into()
                    });
                }
                let recording = workspace.composition.recording_active();
                let microphone_enabled = workspace.composition.can_toggle_voiceover_recording()
                    && (recording || ffmpeg_executable.as_ref().is_ok());
                let microphone_tooltip = if recording {
                    "Arrêter l’enregistrement et ajouter la voix off au curseur de départ"
                } else {
                    "Enregistrer une voix off depuis le curseur de lecture"
                };
                if timeline_toggle_icon_button(
                    ui,
                    "timeline-microphone",
                    microphone_tooltip,
                    TimelineIcon::Microphone,
                    microphone_enabled,
                    workspace.composition.recording_is_capturing(),
                    egui::Color32::from_rgb(218, 73, 72),
                ) {
                    workspace
                        .composition
                        .toggle_voiceover_recording(ffmpeg_executable.clone(), ui.ctx());
                }
                ui.separator();
            },
        );
    });
}

#[derive(Clone, Copy)]
pub(super) enum TimelineIcon {
    Pointer,
    Undo,
    Redo,
    Split,
    DeleteLeft,
    DeleteRight,
    Delete,
    Ripple,
    Marker,
    ZoomOut,
    ZoomIn,
    Fit,
    Microphone,
    Clock,
    InOut,
    AutoSnap,
    MainTrackMagnet,
    Link,
}

pub(super) fn timeline_icon_button(
    ui: &mut egui::Ui,
    id: &'static str,
    tooltip: &str,
    icon: TimelineIcon,
    enabled: bool,
) -> bool {
    timeline_toggle_icon_button(ui, id, tooltip, icon, enabled, false, ACCENT())
}

pub(super) fn timeline_toggle_icon_button(
    ui: &mut egui::Ui,
    id: &'static str,
    tooltip: &str,
    icon: TimelineIcon,
    enabled: bool,
    active: bool,
    active_color: egui::Color32,
) -> bool {
    let response = ui
        .push_id(id, |ui| {
            ui.add_enabled(
                enabled,
                egui::Button::new(" ")
                    .frame(false)
                    .min_size(egui::vec2(28.0, 28.0)),
            )
        })
        .inner
        .on_hover_text(tooltip);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, tooltip));
    if active {
        ui.painter().rect_filled(
            response.rect.shrink(1.0),
            egui::CornerRadius::same(3),
            ROW_SELECTED(),
        );
    }
    let color = if !enabled {
        TEXT_DISABLED()
    } else if active {
        active_color
    } else if response.hovered() {
        TEXT()
    } else {
        TEXT_ICON()
    };
    paint_timeline_icon(ui.painter(), response.rect, icon, color);
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect.shrink(1.0),
            egui::CornerRadius::same(2),
            egui::Stroke::new(1.5, ACCENT()),
            egui::StrokeKind::Inside,
        );
    }
    response.clicked()
}

fn paint_timeline_icon(
    painter: &egui::Painter,
    rect: egui::Rect,
    icon: TimelineIcon,
    color: egui::Color32,
) {
    let c = rect.center();
    let stroke = egui::Stroke::new(1.5, color);
    let line = |a, b| painter.line_segment([a, b], stroke);
    match icon {
        TimelineIcon::Pointer => {
            let offset = -2.0;
            let points = vec![
                egui::pos2(c.x - 5.0 + offset, c.y - 8.0),
                egui::pos2(c.x + 5.0 + offset, c.y + 1.0),
                egui::pos2(c.x + offset, c.y + 1.0),
                egui::pos2(c.x + 2.5 + offset, c.y + 7.0),
                egui::pos2(c.x + offset, c.y + 8.0),
                egui::pos2(c.x - 2.5 + offset, c.y + 2.0),
                egui::pos2(c.x - 5.0 + offset, c.y + 5.0),
            ];
            painter.add(egui::Shape::convex_polygon(
                points,
                color,
                egui::Stroke::NONE,
            ));
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(c.x + 6.0, c.y - 1.0),
                    egui::pos2(c.x + 8.0, c.y + 1.0),
                    egui::pos2(c.x + 10.0, c.y - 1.0),
                ],
                stroke,
            ));
        }
        TimelineIcon::Undo | TimelineIcon::Redo => {
            let direction = if matches!(icon, TimelineIcon::Undo) {
                -1.0
            } else {
                1.0
            };
            let x = c.x;
            line(
                egui::pos2(x - 5.0 * direction, c.y - 3.0),
                egui::pos2(x, c.y - 7.0),
            );
            line(
                egui::pos2(x - 5.0 * direction, c.y - 3.0),
                egui::pos2(x, c.y + 1.0),
            );
            line(
                egui::pos2(x - 5.0 * direction, c.y - 3.0),
                egui::pos2(x + 6.0 * direction, c.y - 3.0),
            );
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(x + 6.0 * direction, c.y - 3.0),
                    egui::pos2(x + 7.0 * direction, c.y + 1.0),
                    egui::pos2(x + 4.0 * direction, c.y + 5.0),
                    egui::pos2(x - 1.0 * direction, c.y + 5.0),
                ],
                stroke,
            ));
        }
        TimelineIcon::Split => {
            for (outer_x, inner_x) in [(c.x - 6.0, c.x - 1.5), (c.x + 6.0, c.x + 1.5)] {
                line(
                    egui::pos2(outer_x, c.y - 5.0),
                    egui::pos2(inner_x, c.y - 5.0),
                );
                line(
                    egui::pos2(outer_x, c.y - 5.0),
                    egui::pos2(outer_x, c.y + 5.0),
                );
                line(
                    egui::pos2(outer_x, c.y + 5.0),
                    egui::pos2(inner_x, c.y + 5.0),
                );
            }
        }
        TimelineIcon::DeleteLeft | TimelineIcon::DeleteRight => {
            let (outer_x, inner_x) = if matches!(icon, TimelineIcon::DeleteLeft) {
                (c.x + 6.0, c.x - 1.5)
            } else {
                (c.x - 6.0, c.x + 1.5)
            };
            line(
                egui::pos2(outer_x, c.y - 5.0),
                egui::pos2(inner_x, c.y - 5.0),
            );
            line(
                egui::pos2(outer_x, c.y - 5.0),
                egui::pos2(outer_x, c.y + 5.0),
            );
            line(
                egui::pos2(outer_x, c.y + 5.0),
                egui::pos2(inner_x, c.y + 5.0),
            );
        }
        TimelineIcon::Delete => {
            painter.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y + 2.0), egui::vec2(9.0, 11.0)),
                egui::CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
            line(
                egui::pos2(c.x - 6.0, c.y - 5.0),
                egui::pos2(c.x + 6.0, c.y - 5.0),
            );
            line(
                egui::pos2(c.x - 2.5, c.y - 7.0),
                egui::pos2(c.x + 2.5, c.y - 7.0),
            );
        }
        TimelineIcon::Ripple => {
            line(
                egui::pos2(c.x - 7.0, c.y - 6.0),
                egui::pos2(c.x - 7.0, c.y + 6.0),
            );
            line(
                egui::pos2(c.x - 3.0, c.y - 6.0),
                egui::pos2(c.x - 3.0, c.y + 6.0),
            );
            line(egui::pos2(c.x, c.y), egui::pos2(c.x + 7.0, c.y));
            line(egui::pos2(c.x + 4.0, c.y - 3.0), egui::pos2(c.x + 7.0, c.y));
            line(egui::pos2(c.x + 4.0, c.y + 3.0), egui::pos2(c.x + 7.0, c.y));
        }
        TimelineIcon::Marker => {
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(c.x - 5.0, c.y - 6.0),
                    egui::pos2(c.x + 5.0, c.y - 6.0),
                    egui::pos2(c.x + 5.0, c.y + 1.0),
                    egui::pos2(c.x + 3.0, c.y + 4.0),
                    c,
                    egui::pos2(c.x - 3.0, c.y + 4.0),
                    egui::pos2(c.x - 5.0, c.y + 1.0),
                    egui::pos2(c.x - 5.0, c.y - 6.0),
                ],
                stroke,
            ));
        }
        TimelineIcon::ZoomOut => {
            line(egui::pos2(c.x - 4.5, c.y), egui::pos2(c.x + 4.5, c.y));
        }
        TimelineIcon::ZoomIn => {
            line(egui::pos2(c.x - 4.5, c.y), egui::pos2(c.x + 4.5, c.y));
            line(egui::pos2(c.x, c.y - 4.5), egui::pos2(c.x, c.y + 4.5));
        }
        TimelineIcon::Fit => {
            for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let x = c.x + dx * 7.0;
                let y = c.y + dy * 7.0;
                line(egui::pos2(x, y), egui::pos2(x - dx * 4.0, y));
                line(egui::pos2(x, y), egui::pos2(x, y - dy * 4.0));
            }
        }
        TimelineIcon::Microphone => {
            painter.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(c.x, c.y - 2.0), egui::vec2(5.0, 10.0)),
                egui::CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(c.x - 6.0, c.y),
                    egui::pos2(c.x - 5.0, c.y + 4.0),
                    c,
                    egui::pos2(c.x + 5.0, c.y + 4.0),
                    egui::pos2(c.x + 6.0, c.y),
                ],
                stroke,
            ));
            line(egui::pos2(c.x, c.y + 4.0), egui::pos2(c.x, c.y + 8.0));
        }
        TimelineIcon::Clock => {
            painter.circle_stroke(c, 7.0, stroke);
            line(egui::pos2(c.x, c.y), egui::pos2(c.x, c.y - 4.0));
            line(egui::pos2(c.x, c.y), egui::pos2(c.x + 3.5, c.y + 2.0));
        }
        TimelineIcon::InOut => {
            line(egui::pos2(c.x - 7.0, c.y - 7.0), egui::pos2(c.x - 7.0, c.y + 7.0));
            line(egui::pos2(c.x + 7.0, c.y - 7.0), egui::pos2(c.x + 7.0, c.y + 7.0));
            line(egui::pos2(c.x - 7.0, c.y - 6.0), egui::pos2(c.x - 1.0, c.y - 6.0));
            line(egui::pos2(c.x - 4.0, c.y - 9.0), egui::pos2(c.x - 1.0, c.y - 6.0));
            line(egui::pos2(c.x - 4.0, c.y - 3.0), egui::pos2(c.x - 1.0, c.y - 6.0));
            line(egui::pos2(c.x + 7.0, c.y + 6.0), egui::pos2(c.x + 1.0, c.y + 6.0));
            line(egui::pos2(c.x + 4.0, c.y + 3.0), egui::pos2(c.x + 1.0, c.y + 6.0));
            line(egui::pos2(c.x + 4.0, c.y + 9.0), egui::pos2(c.x + 1.0, c.y + 6.0));
        }
        TimelineIcon::AutoSnap => {
            painter.rect_filled(
                egui::Rect::from_center_size(c, egui::vec2(12.0, 7.0)),
                egui::CornerRadius::same(1),
                color,
            );
            for (start, end) in [
                (egui::pos2(c.x, c.y - 7.0), egui::pos2(c.x, c.y - 5.0)),
                (
                    egui::pos2(c.x - 6.0, c.y - 6.0),
                    egui::pos2(c.x - 4.0, c.y - 4.0),
                ),
                (
                    egui::pos2(c.x + 6.0, c.y - 6.0),
                    egui::pos2(c.x + 4.0, c.y - 4.0),
                ),
                (egui::pos2(c.x, c.y + 7.0), egui::pos2(c.x, c.y + 5.0)),
                (
                    egui::pos2(c.x - 6.0, c.y + 6.0),
                    egui::pos2(c.x - 4.0, c.y + 4.0),
                ),
                (
                    egui::pos2(c.x + 6.0, c.y + 6.0),
                    egui::pos2(c.x + 4.0, c.y + 4.0),
                ),
            ] {
                painter.line_segment([start, end], stroke);
            }
        }
        TimelineIcon::MainTrackMagnet => {
            for x in [-4.5, 4.5] {
                painter.rect_filled(
                    egui::Rect::from_center_size(egui::pos2(c.x + x, c.y), egui::vec2(6.0, 9.0)),
                    egui::CornerRadius::same(1),
                    color,
                );
            }
            painter.rect_filled(
                egui::Rect::from_center_size(c, egui::vec2(4.0, 3.0)),
                egui::CornerRadius::same(1),
                color,
            );
            line(egui::pos2(c.x, c.y - 2.0), egui::pos2(c.x, c.y + 2.0));
        }
        TimelineIcon::Link => {
            for (offset, vertical_offset) in [(-2.0, 1.0), (2.0, -1.0)] {
                painter.rect_stroke(
                    egui::Rect::from_center_size(
                        egui::pos2(c.x + offset, c.y + vertical_offset),
                        egui::vec2(9.0, 5.0),
                    ),
                    egui::CornerRadius::same(3),
                    stroke,
                    egui::StrokeKind::Inside,
                );
            }
            line(
                egui::pos2(c.x - 1.0, c.y + 1.0),
                egui::pos2(c.x + 1.0, c.y - 1.0),
            );
        }
    }
}

fn create_sequencer_at_playhead(workspace: &mut Workspace) {
    let selected_image_ids = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .assets
                .iter()
                .filter(|asset| {
                    asset.kind == crate::editing_studio::CompositionAssetKind::Image
                        && workspace
                            .composition
                            .selected_media_asset_ids
                            .contains(&asset.asset_id)
                })
                .map(|asset| asset.asset_id.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    workspace
        .composition
        .create_image_sequencer(&selected_image_ids);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::Composition;

    #[test]
    fn locked_selected_clip_can_be_deleted_from_timeline_icon_and_undo_restores_it() {
        let ctx = egui::Context::default();
        let mut workspace = Workspace::default();
        let mut composition = Composition::blank("project", "Timeline");
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "title".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 1_000_000,
                text: "Titre".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: false,
                box_style: None,
            });
        composition.tracks[0].locked = true;
        workspace.composition.set_active(composition, false);
        workspace.composition.select_clip(Some("title".into()));
        assert!(workspace.composition.can_delete_selected());

        let click_position = std::cell::Cell::new(egui::Pos2::ZERO);
        let mut render = |events: Vec<egui::Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(160.0, 100.0),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        click_position.set(ui.cursor().min + egui::vec2(11.0, 12.0));
                        if timeline_icon_button(
                            ui,
                            "timeline-delete-test",
                            "Supprimer",
                            TimelineIcon::Delete,
                            workspace.composition.can_delete_selected(),
                        ) {
                            workspace.composition.remove_selected();
                        }
                    });
                },
            );
        };

        let position = click_position.get();
        render(vec![egui::Event::PointerMoved(position)]);
        let position = click_position.get();
        render(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        let position = click_position.get();
        render(vec![
            egui::Event::PointerMoved(position),
            egui::Event::PointerButton {
                pos: position,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ]);

        let after_delete = workspace.composition.active.as_ref().unwrap();
        assert!(after_delete.text_clips.is_empty());
        assert!(workspace.composition.selected_clip_id.is_none());
        assert!(workspace.composition.dirty);

        workspace.composition.undo();
        let after_undo = workspace.composition.active.as_ref().unwrap();
        assert_eq!(after_undo.text_clips.len(), 1);
        assert_eq!(after_undo.text_clips[0].clip_id, "title");
    }

    #[test]
    fn seek_steps_by_composition_frame_and_clamps_the_numeric_position() {
        let mut workspace = Workspace::default();
        let mut composition = Composition::blank("project", "Timeline");
        composition
            .text_clips
            .push(crate::editing_studio::TextClip {
                clip_id: "title".into(),
                track_id: "track-1".into(),
                start_us: 0,
                duration_us: 1_000_000,
                text: "Titre".into(),
                font_size_px: 48.0,
                color_hex: "#FFFFFF".into(),
                x_percent: 50.0,
                y_percent: 50.0,
                alignment: crate::editing_studio::TextAlignment::Center,
                bold: false,
                box_style: None,
            });
        workspace.composition.set_active(composition, false);

        seek(&mut workspace, 1.0 / 30.0);
        assert_eq!(workspace.composition.playhead_us, 33_333);

        seek(&mut workspace, -1.0);
        assert_eq!(workspace.composition.playhead_us, 0);

        let duration = workspace.composition.active.as_ref().unwrap().duration_us();
        seek(&mut workspace, 9_999.0);
        assert_eq!(workspace.composition.playhead_us, duration);
    }

    #[test]
    fn zoom_can_reach_frames_in_a_long_rush_without_losing_anchor() {
        let mut workspace = Workspace::default();
        zoom(&mut workspace, 100_000.0, 3600.0, 1800.0, 0.5);
        let span = 3600.0 / workspace.timeline_zoom as f64;
        assert!(span < 0.3);
        assert!((workspace.timeline_start_seconds + span / 2.0 - 1800.0).abs() < 0.001);
        zoom(&mut workspace, f32::NAN, 3600.0, 1800.0, 0.5);
        assert!(workspace.timeline_zoom.is_finite());
    }

    #[test]
    fn zoom_in_slider_zoom_out_and_fit_restore_the_timeline_view() {
        let mut workspace = Workspace::default();
        let duration = 60.0;

        zoom_at_playhead(&mut workspace, 1.4, duration);
        assert!(workspace.timeline_zoom > 1.0);
        zoom_at_playhead(&mut workspace, 1.0 / 1.4, duration);
        assert!((workspace.timeline_zoom - 1.0).abs() < 0.001);

        let slider_zoom = 2.0;
        let slider_factor = slider_zoom / workspace.timeline_zoom.max(MIN_TIMELINE_ZOOM);
        zoom_at_playhead(&mut workspace, slider_factor, duration);
        assert!((workspace.timeline_zoom - slider_zoom).abs() < 0.001);
        workspace.timeline_start_seconds = 5.0;
        fit_timeline(&mut workspace);
        assert_eq!(workspace.timeline_zoom, 1.0);
        assert_eq!(workspace.timeline_start_seconds, 0.0);
    }

    #[test]
    fn zoom_out_reaches_minimum_and_fit_returns_to_full_duration() {
        let mut workspace = Workspace::default();
        let duration = 60.0;

        zoom_at_playhead(&mut workspace, 0.01, duration);

        assert_eq!(workspace.timeline_zoom, MIN_TIMELINE_ZOOM);
        assert!((duration / workspace.timeline_zoom as f64 - 600.0).abs() < 0.001);
        fit_timeline(&mut workspace);
        assert_eq!(workspace.timeline_zoom, 1.0);
        assert_eq!(workspace.timeline_start_seconds, 0.0);
    }
}
