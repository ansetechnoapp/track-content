use super::super::{
    app_state::EditingStudioUiState,
    editing_studio_rush_ui::{TimelineIcon, timeline_icon_button, timeline_toggle_icon_button},
    editing_studio_theme::*,
    egui,
};
use super::inspector::{set_track_ducking, track_ducking_active};
use super::timeline::{ROW_HEIGHT_STEPS, ZOOM_MAX, ZOOM_MIN, get_row_height, set_row_height};
use crate::editing_studio::{
    AudioClipKind, AudioMeterReadout, Composition, Workspace as StudioWorkspace,
};

const BAR_PADDING: f32 = 6.0;
const ITEM_SPACING: f32 = 6.0;
const TIMECODE_SIZE: f32 = 12.0;
const BADGE_WIDTH: f32 = 150.0;
const BADGE_HEIGHT: f32 = 22.0;
const ZOOM_TRACK_WIDTH: f32 = 112.0;
/// Largeur en dessous de laquelle la barre retire le slider de zoom et le
/// libellé de densité : couper, viser l'aimant et lire la mesure passent avant.
const ROOMY_WIDTH: f32 = 860.0;
const TIGHT_WIDTH: f32 = 700.0;

pub(super) fn draw_timeline_toolbar(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    fit_zoom: f32,
) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, STRIP());
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(1.0, SEPARATOR()),
    );

    let width = rect.width();
    let playhead_us = workspace.composition.playhead_us.max(0);
    let duration_us = workspace
        .composition
        .active
        .as_ref()
        .map_or(0, |composition| composition.duration_us())
        .max(0);
    let has_music = workspace
        .composition
        .active
        .as_ref()
        .is_some_and(|composition| {
            composition
                .audio_clips
                .iter()
                .any(|clip| clip.kind == AudioClipKind::Music)
        });
    let ducking_active = track_ducking_active(workspace, AudioClipKind::Music) == Some(true);

    // ── Zone droite : écoute mono et mesure live ────────────────────────
    let right_zone_width = (width * 0.45).min(260.0);
    let right_max_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - right_zone_width, rect.top()),
        egui::vec2(right_zone_width, rect.height()),
    );
    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(right_max_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right_ui.spacing_mut().item_spacing = egui::vec2(ITEM_SPACING, 0.0);
    right_ui.add_space(BAR_PADDING);

    let readout = workspace.player.meter_readout();
    measurement_badge(&mut right_ui, ctx, &readout);

    let mono_enabled = workspace.player.monitor_mono_enabled();
    if capsule_button(
        &mut right_ui,
        "Mono",
        mono_enabled,
        "Additionner les deux canaux à l'écoute, comme un téléphone",
    )
    .clicked()
    {
        workspace.player.set_monitor_mono(!mono_enabled);
    }
    let right_used_left = right_ui.min_rect().left();

    // ── Zone gauche : timecode, historique, chronologie, coupe, aimant, auto-ducking
    let left_max_width = (right_used_left - ITEM_SPACING - rect.left()).max(0.0);
    let left_max_rect =
        egui::Rect::from_min_size(rect.min, egui::vec2(left_max_width, rect.height()));
    let mut left_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(left_max_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    left_ui.set_clip_rect(ui.clip_rect().intersect(left_max_rect));
    left_ui.spacing_mut().item_spacing = egui::vec2(ITEM_SPACING, 0.0);
    left_ui.add_space(BAR_PADDING);

    let timecode_font = mono_font(ctx, TIMECODE_SIZE);
    left_ui.label(
        egui::RichText::new(format_timecode_us(playhead_us))
            .font(timecode_font.clone())
            .color(ACCENT()),
    );
    if width >= TIGHT_WIDTH {
        left_ui.label(
            egui::RichText::new(format!("/ {}", format_timecode_us(duration_us)))
                .font(timecode_font)
                .color(TEXT_MUTED()),
        );
    }
    vertical_separator(&mut left_ui);

    // Annuler (Undo)
    if timeline_icon_button(
        &mut left_ui,
        "audio-timeline-undo",
        "Annuler (Ctrl+Z)",
        TimelineIcon::Undo,
        workspace.composition.can_undo(),
    ) {
        workspace.composition.undo();
        ctx.request_repaint();
    }

    // Rétablir (Redo)
    if timeline_icon_button(
        &mut left_ui,
        "audio-timeline-redo",
        "Rétablir (Ctrl+Y)",
        TimelineIcon::Redo,
        workspace.composition.can_redo(),
    ) {
        workspace.composition.redo();
        ctx.request_repaint();
    }

    #[cfg(windows)]
    if workspace.composition.compositions.len() > 1 {
        vertical_separator(&mut left_ui);
        super::super::editing_studio_composition_ui::composition_selector(
            &mut left_ui,
            &mut workspace.composition,
        );
    }

    vertical_separator(&mut left_ui);

    let split_targets = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| split_target_clip_ids(workspace, composition, playhead_us))
        .unwrap_or_default();
    let can_split = !split_targets.is_empty() && !workspace.composition.proposal_preview_read_only;
    if timeline_toggle_icon_button(
        &mut left_ui,
        "audio-timeline-split",
        "Couper le clip audio sous le curseur",
        TimelineIcon::Split,
        can_split,
        false,
        ACCENT(),
    ) {
        if let Some(target_id) = split_targets.first() {
            workspace.composition.select_clip(Some(target_id.clone()));
            workspace.composition.split_selected();
            ctx.request_repaint();
        }
    }

    let snap_enabled = editor_ui.audio_timeline_snap_enabled.unwrap_or(true);
    if timeline_toggle_icon_button(
        &mut left_ui,
        "audio-timeline-snap",
        "Aimantation : coller le clip au curseur, aux passages et aux clips voisins",
        TimelineIcon::AutoSnap,
        true,
        snap_enabled,
        ACCENT(),
    ) {
        editor_ui.audio_timeline_snap_enabled = Some(!snap_enabled);
        ctx.request_repaint();
    }

    if has_music {
        let label = if width >= ROOMY_WIDTH {
            "S'efface sous Voix"
        } else {
            "Ducking"
        };
        if capsule_button(
            &mut left_ui,
            label,
            ducking_active,
            "Atténuer la musique sous chaque phrase de la voix, sans autre réglage",
        )
        .clicked()
        {
            set_track_ducking(workspace, AudioClipKind::Music, !ducking_active);
            ctx.request_repaint();
        }
    }

    // ── Zone centrale : zoom et densité, dans la place restante ─────────
    let center_left = left_ui.min_rect().right() + ITEM_SPACING;
    let center_right = right_used_left - ITEM_SPACING;
    let center_width = center_right - center_left;
    if center_width < 120.0 {
        return;
    }
    let mut zoom = editor_ui
        .text_audio_timeline_zoom
        .unwrap_or(1.0)
        .clamp(ZOOM_MIN, ZOOM_MAX);
    let start_zoom = zoom;
    let center_max_rect = egui::Rect::from_min_max(
        egui::pos2(center_left, rect.top()),
        egui::pos2(center_right, rect.bottom()),
    );
    let mut center_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(center_max_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    center_ui.set_clip_rect(ui.clip_rect().intersect(center_max_rect));
    center_ui.spacing_mut().item_spacing = egui::vec2(4.0, 0.0);
    if small_button(&mut center_ui, "\u{2212}", 22.0, None).clicked() {
        zoom = (zoom / 1.25).clamp(ZOOM_MIN, ZOOM_MAX);
    }
    if width >= ROOMY_WIDTH
        && center_width >= 310.0
        && let Some(next_zoom) = zoom_slider(&mut center_ui, ctx, ZOOM_TRACK_WIDTH, zoom)
    {
        zoom = next_zoom;
    }
    if small_button(&mut center_ui, "+", 22.0, None).clicked() {
        zoom = (zoom * 1.25).clamp(ZOOM_MIN, ZOOM_MAX);
    }
    if small_button(
        &mut center_ui,
        "Ajuster",
        48.0,
        Some("Cadre toute la durée"),
    )
    .clicked()
    {
        zoom = fit_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
    }
    center_ui.label(
        egui::RichText::new(format!("{}%", (zoom * 100.0).round()))
            .size(TEXT_SMALL)
            .color(TEXT_MUTED()),
    );
    density_button(&mut center_ui, ctx);

    if zoom != start_zoom {
        editor_ui.text_audio_timeline_zoom = Some(zoom);
        ctx.request_repaint();
    }
}

/// Clip à couper : la sélection si c'est un clip audio, sinon tout clip audio
/// traversé par le curseur.
fn split_target_clip_ids(
    workspace: &StudioWorkspace,
    composition: &Composition,
    playhead_us: i64,
) -> Vec<String> {
    let selected: Vec<String> = if !workspace.composition.selected_clip_ids.is_empty() {
        workspace
            .composition
            .selected_clip_ids
            .iter()
            .cloned()
            .collect()
    } else {
        workspace
            .composition
            .selected_clip_id
            .clone()
            .map(|clip_id| vec![clip_id])
            .unwrap_or_default()
    };
    if selected.iter().any(|clip_id| {
        composition.audio_clips.iter().any(|clip| {
            let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            &clip.clip_id == clip_id
                && start < playhead_us
                && playhead_us < start + clip.duration_us
        })
    }) {
        return selected;
    }
    composition
        .audio_clips
        .iter()
        .filter(|clip| {
            let start = composition.effective_audio_clip_start_us(&clip.clip_id, clip.start_us);
            start < playhead_us && playhead_us < start + clip.duration_us
        })
        .map(|clip| clip.clip_id.clone())
        .collect()
}

fn vertical_separator(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(9.0, 18.0), egui::Sense::hover());
    ui.painter().line_segment(
        [
            egui::pos2(rect.center().x, rect.top()),
            egui::pos2(rect.center().x, rect.bottom()),
        ],
        egui::Stroke::new(1.0, SEPARATOR()),
    );
}

fn small_button(
    ui: &mut egui::Ui,
    label: &str,
    width: f32,
    tooltip: Option<&str>,
) -> egui::Response {
    let response = ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(TEXT_SMALL)
                .color(TEXT_MUTED()),
        )
        .fill(PANEL_RAISED())
        .stroke(egui::Stroke::new(0.5, SEPARATOR()))
        .corner_radius(4.0)
        .min_size(egui::vec2(width, 20.0)),
    );
    match tooltip {
        Some(tooltip) => response.on_hover_text(tooltip),
        None => response,
    }
}

fn capsule_button(ui: &mut egui::Ui, label: &str, active: bool, tooltip: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            egui::RichText::new(label)
                .size(TEXT_SMALL)
                .color(if active { ON_ACCENT() } else { TEXT() }),
        )
        .fill(if active { ACCENT() } else { PANEL_RAISED() })
        .stroke(egui::Stroke::new(
            0.5,
            if active { ACCENT() } else { SEPARATOR() },
        ))
        .corner_radius(9.0)
        .min_size(egui::vec2(0.0, 20.0)),
    )
    .on_hover_text(tooltip)
}

/// Slider de zoom en échelle logarithmique : `ZOOM_MIN` à gauche, `ZOOM_MAX` à
/// droite, la même sensation de glissement à 0,25× qu'à 8×.
fn zoom_slider(ui: &mut egui::Ui, ctx: &egui::Context, track_width: f32, zoom: f32) -> Option<f32> {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(track_width, 18.0), egui::Sense::click_and_drag());
    if !rect.is_positive() {
        return None;
    }
    let painter = ui.painter_at(rect);
    let track = egui::Rect::from_center_size(
        egui::pos2(rect.center().x, rect.center().y),
        egui::vec2(rect.width() - 12.0, 3.0),
    );
    let knob_x = track.left() + zoom_to_ratio(zoom) * track.width();
    painter.rect_filled(track, 1.5, INPUT_BG());
    painter.circle_filled(
        egui::pos2(knob_x, rect.center().y),
        5.0,
        if response.hovered() || response.dragged() {
            ACCENT_HOVER()
        } else {
            ACCENT()
        },
    );
    if !response.dragged() {
        return None;
    }
    let pointer = ctx.input(|input| input.pointer.interact_pos())?;
    let ratio = ((pointer.x - track.left()) / track.width()).clamp(0.0, 1.0);
    Some(ratio_to_zoom(ratio))
}

fn zoom_to_ratio(zoom: f32) -> f32 {
    let span = (ZOOM_MAX / ZOOM_MIN).ln();
    ((zoom / ZOOM_MIN).ln() / span).clamp(0.0, 1.0)
}

fn ratio_to_zoom(ratio: f32) -> f32 {
    let span = (ZOOM_MAX / ZOOM_MIN).ln();
    let zoom = ZOOM_MIN * (span * ratio.clamp(0.0, 1.0)).exp();
    zoom.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// Compact → Standard → Large, en bouclant sur les trois paliers de la timeline.
fn density_button(ui: &mut egui::Ui, ctx: &egui::Context) {
    let current = get_row_height(ui);
    let index = ROW_HEIGHT_STEPS
        .iter()
        .position(|step| (step - current).abs() < 0.5)
        .unwrap_or(1);
    let label = ["Compact", "Standard", "Large"][index];
    if small_button(ui, label, 58.0, Some("Hauteur des pistes audio")).clicked() {
        set_row_height(ui, ROW_HEIGHT_STEPS[(index + 1) % ROW_HEIGHT_STEPS.len()]);
        ctx.request_repaint();
    }
}

/// Pastille de statut, loudness courte et crête vraie du mix en direct.
fn measurement_badge(ui: &mut egui::Ui, ctx: &egui::Context, readout: &AudioMeterReadout) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(BADGE_WIDTH, BADGE_HEIGHT), egui::Sense::hover());
    if !rect.is_positive() {
        return;
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(3), INPUT_BG());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(0.5, SEPARATOR()),
        egui::StrokeKind::Inside,
    );

    let AudioMeterReadout::Measured(snapshot) = readout else {
        painter.circle_filled(
            egui::pos2(rect.left() + 8.0, rect.center().y),
            3.0,
            TEXT_DISABLED(),
        );
        painter.text(
            egui::pos2(rect.left() + 15.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "hors lecture",
            mono_font(ctx, 10.0),
            TEXT_MUTED(),
        );
        return;
    };

    let dot = if snapshot.true_peak_dbtp > -1.0 {
        ERROR()
    } else if snapshot.short_term_lufs > -12.0 || snapshot.short_term_lufs < -20.0 {
        WARNING()
    } else {
        COMMENT_RESOLVED()
    };
    painter.circle_filled(egui::pos2(rect.left() + 8.0, rect.center().y), 3.0, dot);
    let font = mono_font(ctx, 10.0);
    line_with_value(
        &painter,
        egui::pos2(rect.left() + 15.0, rect.top() + 3.0),
        "Court terme ",
        &format!("{:.1} LUFS", snapshot.short_term_lufs),
        font.clone(),
    );
    line_with_value(
        &painter,
        egui::pos2(rect.left() + 15.0, rect.bottom() - 12.0),
        "Crête ",
        &format!("{:.1} dB", snapshot.true_peak_dbtp),
        font,
    );
}

fn line_with_value(
    painter: &egui::Painter,
    pos: egui::Pos2,
    label: &str,
    value: &str,
    font: egui::FontId,
) {
    // La largeur du libellé se mesure avant de poser le nombre : les deux
    // textes doivent se suivre sans chevaucher.
    let galley = painter.layout_no_wrap(label.to_owned(), font.clone(), TEXT_MUTED());
    let label_width = galley.size().x;
    painter.text(
        pos,
        egui::Align2::LEFT_TOP,
        label,
        font.clone(),
        TEXT_MUTED(),
    );
    painter.text(
        pos + egui::vec2(label_width, 0.0),
        egui::Align2::LEFT_TOP,
        value,
        font,
        TEXT(),
    );
}

/// `00:39.320` : minutes, secondes, millisecondes.
fn format_timecode_us(time_us: i64) -> String {
    let total_ms = (time_us / 1_000).max(0);
    let minutes = total_ms / 60_000;
    let seconds = (total_ms / 1_000) % 60;
    let millis = total_ms % 1_000;
    format!("{minutes:02}:{seconds:02}.{millis:03}")
}

#[cfg(test)]
mod tests {
    use super::{format_timecode_us, ratio_to_zoom, split_target_clip_ids, zoom_to_ratio};
    use crate::editing_studio::{
        AudioClip, AudioClipKind, Composition, CompositionAsset, CompositionAssetKind,
        Workspace as StudioWorkspace,
    };

    fn workspace_with_voice(start_us: i64, duration_us: i64) -> StudioWorkspace {
        let mut workspace = StudioWorkspace::default();
        let mut composition = Composition::blank("project-a", "Timeline de test");
        composition.assets = vec![CompositionAsset {
            asset_id: "audio-asset".into(),
            kind: CompositionAssetKind::Audio,
            name: "voice.wav".into(),
            path: "voice.wav".into(),
            sha256: "1".repeat(64),
            duration_us: 20_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 1,
            waveform_path: None,
        }];
        composition.audio_clips.push(AudioClip {
            clip_id: "audio-a".into(),
            asset_id: "audio-asset".into(),
            track_id: "track-1".into(),
            kind: AudioClipKind::Voiceover,
            start_us,
            source_in_us: 0,
            duration_us,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
        });
        workspace.composition.active = Some(composition);
        workspace
    }

    #[test]
    fn split_audio_clip_at_playhead_creates_two_contiguous_clips_and_supports_undo() {
        let mut workspace = workspace_with_voice(7_000_000, 4_000_000);
        let composition = workspace.composition.active.as_ref().unwrap();
        assert_eq!(
            split_target_clip_ids(&workspace, composition, 9_000_000),
            vec!["audio-a".to_owned()],
            "le curseur au milieu du clip doit le proposer"
        );
        assert!(
            split_target_clip_ids(&workspace, composition, 12_000_000).is_empty(),
            "hors du clip, il n'y a rien à couper"
        );

        workspace.composition.playhead_us = 9_000_000;
        workspace.composition.select_clip(Some("audio-a".into()));
        assert!(workspace.composition.split_selected());

        let clips = &workspace.composition.active.as_ref().unwrap().audio_clips;
        assert_eq!(clips.len(), 2, "la coupe laisse deux clips");
        let left = clips
            .iter()
            .find(|clip| clip.start_us == 7_000_000)
            .expect("le clip amont");
        let right = clips
            .iter()
            .find(|clip| clip.start_us == 9_000_000)
            .expect("le clip aval");
        assert_eq!(left.duration_us, 2_000_000);
        assert_eq!(right.duration_us, 2_000_000);
        assert_eq!(
            right.source_in_us, 2_000_000,
            "la source reprend où l'amont s'arrête"
        );
        assert_eq!(
            left.start_us + left.duration_us,
            right.start_us,
            "les deux segments restent contigus"
        );

        workspace.composition.undo();
        let clips = &workspace.composition.active.as_ref().unwrap().audio_clips;
        assert_eq!(clips.len(), 1, "l'annulation rend le clip unique");
        assert_eq!(clips[0].duration_us, 4_000_000);
    }

    #[test]
    fn timecode_shows_minutes_seconds_and_milliseconds() {
        assert_eq!(format_timecode_us(39_320_000), "00:39.320");
        assert_eq!(format_timecode_us(942_960_000), "15:42.960");
        assert_eq!(format_timecode_us(-5_000), "00:00.000");
    }

    #[test]
    fn zoom_slider_is_monotonic_and_round_trips_its_endpoints() {
        let mut previous = ratio_to_zoom(0.0);
        for step in 1..=100 {
            let next = ratio_to_zoom(step as f32 / 100.0);
            assert!(next > previous, "le zoom doit croître avec la course");
            previous = next;
        }
        assert_eq!(ratio_to_zoom(0.0), super::ZOOM_MIN);
        assert_eq!(ratio_to_zoom(1.0), super::ZOOM_MAX);
        for step in [0.0_f32, 0.2, 0.5, 0.8, 1.0] {
            let round_trip = zoom_to_ratio(ratio_to_zoom(step));
            assert!(
                (round_trip - step).abs() < 0.001,
                "la course {step} doit se relire à l'identique: {round_trip}"
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn timeline_toolbar_hosts_chronology_selector_and_zoom_without_overlapping_right_controls() {
        let ctx = super::egui::Context::default();
        let mut workspace = workspace_with_voice(0, 10_000_000);
        let first = workspace.composition.active.clone().unwrap();
        let mut first_renamed = first;
        first_renamed.name = "Chronologie 01".into();
        let second = Composition::blank("project-a", "Chronologie 02");
        workspace.composition.active = Some(first_renamed.clone());
        workspace.composition.compositions = vec![first_renamed, second];
        let mut editor_ui = super::EditingStudioUiState::default();

        let toolbar_rect = super::egui::Rect::from_min_size(
            super::egui::Pos2::ZERO,
            super::egui::vec2(1280.0, 32.0),
        );
        let output = ctx.run(
            super::egui::RawInput {
                screen_rect: Some(toolbar_rect),
                ..Default::default()
            },
            |ctx| {
                super::egui::CentralPanel::default()
                    .frame(super::egui::Frame::NONE)
                    .show(ctx, |ui| {
                        super::draw_timeline_toolbar(
                            ui,
                            ctx,
                            toolbar_rect,
                            &mut workspace,
                            &mut editor_ui,
                            1.0,
                        );
                    });
            },
        );

        let mut text_bounds: Vec<(String, super::egui::Rect)> = Vec::new();
        fn collect(shape: &super::egui::epaint::Shape, out: &mut Vec<(String, super::egui::Rect)>) {
            match shape {
                super::egui::epaint::Shape::Text(t) => {
                    let rect = t.galley.rect.translate(t.pos.to_vec2());
                    out.push((t.galley.text().to_owned(), rect));
                }
                super::egui::epaint::Shape::Vec(items) => {
                    for item in items {
                        collect(item, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut text_bounds);
        }

        let chrono = text_bounds
            .iter()
            .find(|(text, _)| text.contains("Chronologie 01"))
            .map(|(_, rect)| *rect)
            .expect("Chronologie 01 selector should appear in Audio timeline toolbar");
        let fit = text_bounds
            .iter()
            .find(|(text, _)| text == "Ajuster")
            .map(|(_, rect)| *rect)
            .expect("Ajuster zoom button should appear in Audio timeline toolbar");
        let mono = text_bounds
            .iter()
            .find(|(text, _)| text == "Mono")
            .map(|(_, rect)| *rect)
            .expect("Mono button should appear on the right");

        assert!(
            chrono.right() < fit.left(),
            "chronology selector ({:?}) must stay left of zoom controls ({:?})",
            chrono,
            fit
        );
        assert!(
            fit.right() < mono.left(),
            "zoom controls ({:?}) must stay left of Mono ({:?})",
            fit,
            mono
        );
    }
}
