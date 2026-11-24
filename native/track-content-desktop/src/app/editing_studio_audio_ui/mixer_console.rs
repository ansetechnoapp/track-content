//! Mini-console de mixage (Voix / Musique / Effets / Master) et rack
//! « Mesures & écoute » de l'inspecteur audio.
//!
//! La console lit les quatre gains persistés du modèle (`text_audio.buses`) et
//! les niveaux mesurés par le callback audio : rien ici n'est simulé. Une mesure
//! absente s'affiche vide, jamais à `−120`.

use super::super::{editing_studio_text_audio_ui::apply_edit, editing_studio_theme::*, egui};
use super::inspector::{
    DUCK_TARGET_GAIN, set_track_ducking, set_track_ducking_at_level, track_ducking_active,
};
use super::timeline::get_row_states;
use super::timeline_headers::{TrackFlag, set_track_flag, track_accent, vu_color_at};
use super::widgets::truncate_to_width;
use crate::editing_studio::{
    AudioBus, AudioBusGains, AudioClipKind, AudioMeterReadout, AudioMeterSnapshot,
    MAX_AUDIO_BUS_GAIN, TextAudioEdit, Workspace as StudioWorkspace,
};

const STRIP_WIDTH: f32 = 64.0;
const STRIP_HEIGHT: f32 = 170.0;
/// Course du fader : de −60 dB à +6 dB, soit 0 à 2 en amplitude linéaire, la
/// borne que valide le modèle.
const FADER_TOP_DB: f32 = 6.0;
const FADER_BOTTOM_DB: f32 = -60.0;
const FADER_WIDTH: f32 = 16.0;
const METER_WIDTH: f32 = 7.0;
/// Le marqueur de crête reste figé 1,5 s avant de retomber sur le niveau courant.
const PEAK_HOLD_SECONDS: f64 = 1.5;
const RACK_MIN_WIDTH: f32 = 180.0;

/// Norme cible de loudness : le rack de mesures compare la mesure courante à la
/// cible choisie, comme le panneau « MESURES & ÉCOUTE » d'une station.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LoudnessTargetPreset {
    YoutubeWeb,
    PodcastVoice,
    BroadcastEbu,
}

impl LoudnessTargetPreset {
    const ALL: [Self; 3] = [Self::YoutubeWeb, Self::PodcastVoice, Self::BroadcastEbu];

    fn label(self) -> &'static str {
        match self {
            Self::YoutubeWeb => "YouTube / Web",
            Self::PodcastVoice => "Podcast / Voix",
            Self::BroadcastEbu => "EBU R 128 : TV",
        }
    }

    fn short_label(self) -> &'static str {
        match self {
            Self::YoutubeWeb => "YouTube",
            Self::PodcastVoice => "Podcast",
            Self::BroadcastEbu => "EBU R128",
        }
    }

    fn target_lufs(self) -> f32 {
        match self {
            Self::YoutubeWeb => -14.0,
            Self::PodcastVoice => -16.0,
            Self::BroadcastEbu => -23.0,
        }
    }

    /// Marge de tête demandée par la norme : la crête vraie ne doit pas la
    /// dépasser.
    fn max_true_peak_dbtp(self) -> f32 {
        -1.0
    }

    fn index(self) -> u8 {
        match self {
            Self::YoutubeWeb => 0,
            Self::PodcastVoice => 1,
            Self::BroadcastEbu => 2,
        }
    }

    fn from_index(index: u8) -> Self {
        Self::ALL[usize::from(index).min(Self::ALL.len() - 1)]
    }
}

/// Préréglage d'auto-ducking proposé par la capsule des pistes Musique et Effets.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DuckPreset {
    label: &'static str,
    target_gain: f32,
}

const DUCK_PRESETS: [DuckPreset; 3] = [
    DuckPreset {
        label: "Discret −6 dB",
        target_gain: 0.5,
    },
    DuckPreset {
        label: "Standard −11 dB",
        target_gain: DUCK_TARGET_GAIN,
    },
    DuckPreset {
        label: "Fort −16 dB",
        target_gain: 0.158,
    },
];

struct StripSpec {
    label: &'static str,
    bus: AudioBus,
    /// Rangée de timeline correspondante ; `None` pour le master, qui ne mute
    /// pas une piste mais toute la sortie.
    row: Option<usize>,
    kind: Option<AudioClipKind>,
}

const STRIPS: [StripSpec; 4] = [
    StripSpec {
        label: "Voix",
        bus: AudioBus::Voice,
        row: Some(1),
        kind: Some(AudioClipKind::Voiceover),
    },
    StripSpec {
        label: "Musique",
        bus: AudioBus::Music,
        row: Some(2),
        kind: Some(AudioClipKind::Music),
    },
    StripSpec {
        label: "Effets",
        bus: AudioBus::Effects,
        row: Some(3),
        kind: Some(AudioClipKind::Effect),
    },
    StripSpec {
        label: "Master",
        bus: AudioBus::Master,
        row: None,
        kind: None,
    },
];

pub(super) fn mixer_console_panel(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
) {
    let readout = workspace.player.meter_readout();
    let snapshot = match &readout {
        AudioMeterReadout::Measured(snapshot) => Some(*snapshot),
        AudioMeterReadout::Unavailable => None,
    };
    let strip_size = egui::vec2(STRIPS.len() as f32 * STRIP_WIDTH, STRIP_HEIGHT);
    let room = ui.available_size();
    // Le rack se place à droite des tranches dès qu'il a 180 px, sinon il passe
    // dessous : une console coupée vaut mieux qu'une console qui déborde.
    let rack_beside = room.x >= strip_size.x + RACK_MIN_WIDTH;

    let measured = snapshot.as_ref();
    if rack_beside {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            draw_strips(ui, ctx, workspace, measured);
            draw_measures_rack(ui, ctx, workspace, measured.is_some());
        });
    } else {
        draw_strips(ui, ctx, workspace, measured);
        ui.add_space(4.0);
        draw_measures_rack(ui, ctx, workspace, measured.is_some());
    }
}

fn draw_strips(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    meter: Option<&AudioMeterSnapshot>,
) {
    let rows = get_row_states(workspace);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(STRIPS.len() as f32 * STRIP_WIDTH, STRIP_HEIGHT),
        egui::Sense::hover(),
    );
    for (index, spec) in STRIPS.iter().enumerate() {
        let strip = egui::Rect::from_min_size(
            egui::pos2(rect.left() + index as f32 * STRIP_WIDTH, rect.top()),
            egui::vec2(STRIP_WIDTH, STRIP_HEIGHT),
        );
        let row = spec.row.map(|row| rows[row]);
        let level = meter.map_or(BusPeaks::default(), |snapshot| {
            bus_level(snapshot, spec.bus)
        });
        draw_strip(ui, ctx, workspace, spec, strip, row, level);
    }
}

fn bus_level(snapshot: &AudioMeterSnapshot, bus: AudioBus) -> BusPeaks {
    let level = match bus {
        AudioBus::Voice => snapshot.voice,
        AudioBus::Music => snapshot.music,
        AudioBus::Effects => snapshot.effects,
        AudioBus::Master => snapshot.master,
    };
    BusPeaks {
        left: level.peak_left,
        right: level.peak_right,
    }
}

#[derive(Default)]
struct BusPeaks {
    left: f32,
    right: f32,
}

fn strip_gain(workspace: &StudioWorkspace, bus: AudioBus) -> f32 {
    workspace
        .composition
        .active
        .as_ref()
        .map_or(1.0, |composition| {
            bus_gain(&composition.text_audio.buses, bus)
        })
}

fn bus_gain(gains: &AudioBusGains, bus: AudioBus) -> f32 {
    match bus {
        AudioBus::Voice => gains.voice,
        AudioBus::Music => gains.music,
        AudioBus::Effects => gains.effects,
        AudioBus::Master => gains.master,
    }
}

fn gain_to_db(gain: f32) -> f32 {
    if gain.is_finite() && gain > 0.000_1 {
        20.0 * gain.log10()
    } else {
        f32::NEG_INFINITY
    }
}

/// Position du fader dans [0, 1] (0 en bas) pour un gain linéaire.
fn gain_to_fader(gain: f32) -> f32 {
    let db = if gain <= 0.000_1 {
        FADER_BOTTOM_DB
    } else {
        gain_to_db(gain).clamp(FADER_BOTTOM_DB, FADER_TOP_DB)
    };
    (db - FADER_BOTTOM_DB) / (FADER_TOP_DB - FADER_BOTTOM_DB)
}

fn fader_to_gain(position: f32) -> f32 {
    let db = FADER_BOTTOM_DB + position.clamp(0.0, 1.0) * (FADER_TOP_DB - FADER_BOTTOM_DB);
    (10.0f32).powf(db / 20.0).clamp(0.0, MAX_AUDIO_BUS_GAIN)
}

fn format_gain(gain: f32) -> String {
    // Un bus à zéro vaut « −∞ » ; le bas du fader, lui, vaut bien −60 dB.
    let db = gain_to_db(gain);
    if !db.is_finite() {
        "−∞ dB".to_owned()
    } else {
        format!("{db:+.1} dB")
    }
}

fn peak_hold(previous: f32, elapsed_seconds: f64, current: f32) -> f32 {
    if elapsed_seconds >= PEAK_HOLD_SECONDS {
        current
    } else {
        previous.max(current)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_strip(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    spec: &StripSpec,
    strip: egui::Rect,
    row: Option<super::timeline::RowState>,
    level: BusPeaks,
) {
    let painter = ui.painter_at(strip);
    let accent = spec
        .row
        .map(track_accent)
        .unwrap_or_else(|| egui::Color32::from_rgb(190, 200, 214));
    painter.rect_filled(
        strip,
        egui::CornerRadius::same(RADIUS_PANEL),
        egui::Color32::from_rgba_unmultiplied(STRIP().r(), STRIP().g(), STRIP().b(), 150),
    );
    painter.rect_stroke(
        strip,
        egui::CornerRadius::same(RADIUS_PANEL),
        egui::Stroke::new(1.0, SEPARATOR()),
        egui::StrokeKind::Inside,
    );

    // En-tête : pastille de bus + nom tronqué.
    let head = egui::Rect::from_min_size(strip.min, egui::vec2(strip.width(), 15.0));
    painter.circle_filled(egui::pos2(head.left() + 8.0, head.center().y), 3.0, accent);
    let label_font = ui_font(ctx, TEXT_TINY);
    let label = truncate_to_width(
        &painter,
        spec.label,
        label_font.clone(),
        strip.width() - 18.0,
    );
    painter.text(
        egui::pos2(head.left() + 14.0, head.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        label_font.clone(),
        TEXT(),
    );

    // Gain du bus, en dB, sous l'en-tête. Le double-clic remet la tranche à
    // 0.0 dB, comme sur une console.
    let gain = strip_gain(workspace, spec.bus);
    let value_font = mono_font(ctx, TEXT_TINY);
    painter.text(
        egui::pos2(strip.center().x, head.bottom() + 7.0),
        egui::Align2::CENTER_CENTER,
        format_gain(gain),
        value_font,
        TEXT_MUTED(),
    );
    let value_rect = egui::Rect::from_min_size(
        egui::pos2(strip.left() + 2.0, head.bottom()),
        egui::vec2(strip.width() - 4.0, 14.0),
    );
    let value_response = ui.interact(
        value_rect,
        egui::Id::new(("mixer-value", spec.label)),
        egui::Sense::click(),
    );
    if value_response.double_clicked() && (gain - 1.0).abs() > f32::EPSILON {
        apply_edit(
            workspace,
            TextAudioEdit::SetAudioBusGain {
                bus: spec.bus,
                gain: 1.0,
            },
        );
        ctx.request_repaint();
    }
    value_response.on_hover_text("Double-clic : revenir à 0.0 dB");

    // Fader + vumètre stéréo segmenté.
    let body_top = head.bottom() + 14.0;
    let body_height = 78.0;
    let fader = egui::Rect::from_min_size(
        egui::pos2(strip.left() + 5.0, body_top),
        egui::vec2(FADER_WIDTH, body_height),
    );
    paint_fader(&painter, fader, gain_to_fader(gain));
    let meter_left = fader.right() + 4.0;
    let meter_l = egui::Rect::from_min_size(
        egui::pos2(meter_left, body_top),
        egui::vec2(METER_WIDTH, body_height),
    );
    let meter_r = egui::Rect::from_min_size(
        egui::pos2(meter_l.right() + 2.0, body_top),
        egui::vec2(METER_WIDTH, body_height),
    );
    let now = ctx.input(|input| input.time) as f64;
    let hold_id = egui::Id::new(("mixer-hold", spec.label));
    let (hold_l, hold_r) = peak_hold_state(ui, hold_id, now, level.left, level.right);
    paint_stereo_meter(&painter, meter_l, level.left, hold_l);
    paint_stereo_meter(&painter, meter_r, level.right, hold_r);
    paint_meter_scale(&painter, meter_r, body_top, body_height, ctx);

    fader_interaction(ui, ctx, workspace, spec, fader.expand(3.0), gain);

    // M / S.
    let flags_top = body_top + body_height + 6.0;
    let mute_rect = egui::Rect::from_min_size(
        egui::pos2(strip.left() + 6.0, flags_top),
        egui::vec2(24.0, 16.0),
    );
    let muted = match spec.row {
        Some(_) => row.is_some_and(|state| state.muted),
        None => workspace.player.listen_muted(),
    };
    if toggle_button(ui, ctx, mute_rect, "M", muted, ERROR()) {
        match spec.row {
            Some(index) => set_track_flag(workspace, index, TrackFlag::Muted, !muted),
            None => workspace.player.set_listen_muted(!muted),
        }
        ctx.request_repaint();
    }
    if let Some(index) = spec.row {
        let solo_rect = egui::Rect::from_min_size(
            egui::pos2(mute_rect.right() + 3.0, flags_top),
            egui::vec2(24.0, 16.0),
        );
        let solo = row.is_some_and(|state| state.solo);
        if toggle_button(ui, ctx, solo_rect, "S", solo, WARNING()) {
            set_track_flag(workspace, index, TrackFlag::Solo, !solo);
            ctx.request_repaint();
        }
    }

    // Capsule d'auto-ducking, propre aux pistes qui s'effacent sous la voix.
    let Some(kind) = spec.kind.filter(|kind| kind != &AudioClipKind::Voiceover) else {
        return;
    };
    let duck_rect = egui::Rect::from_min_size(
        egui::pos2(strip.left() + 5.0, flags_top + 20.0),
        egui::vec2(strip.width() - 10.0, 16.0),
    );
    let ducking = track_ducking_active(workspace, kind);
    let on = ducking.unwrap_or(false);
    let response = ui.interact(
        duck_rect,
        egui::Id::new(("mixer-duck", spec.label)),
        egui::Sense::click(),
    );
    let fill = if on {
        STATUS_WARNING_BG()
    } else {
        INPUT_BG()
    };
    let painter = ui.painter_at(duck_rect.expand(2.0));
    painter.rect_filled(duck_rect, egui::CornerRadius::same(3), fill);
    painter.rect_stroke(
        duck_rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, if on { WARNING() } else { SEPARATOR() }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        duck_rect.center(),
        egui::Align2::CENTER_CENTER,
        "S'efface",
        ui_font(ctx, TEXT_TINY - 1.0),
        if on { WARNING() } else { TEXT_MUTED() },
    );
    if response.clicked() && ducking.is_some() {
        set_track_ducking(workspace, kind, !on);
        ctx.request_repaint();
    }
    response.context_menu(|menu| {
        for preset in DUCK_PRESETS {
            let active = (track_duck_target(workspace, kind) - preset.target_gain).abs() < 0.01;
            // Le preset retenu se lit au fond de la ligne, pas à un glyphe de
            // liste : aucune police embarquée du logiciel ne dessine « ● ».
            if menu
                .add(egui::Button::selectable(
                    active,
                    egui::RichText::new(preset.label).small(),
                ))
                .clicked()
            {
                set_track_ducking_at_level(workspace, kind, true, preset.target_gain);
                menu.close();
                ctx.request_repaint();
            }
        }
        if menu
            .button(egui::RichText::new("Couper l'atténuation").small())
            .clicked()
        {
            set_track_ducking(workspace, kind, false);
            menu.close();
            ctx.request_repaint();
        }
    });
}

fn track_duck_target(workspace: &StudioWorkspace, kind: AudioClipKind) -> f32 {
    let Some(composition) = workspace.composition.active.as_ref() else {
        return DUCK_TARGET_GAIN;
    };
    composition
        .audio_clips
        .iter()
        .filter(|clip| clip.kind == kind)
        .find_map(|clip| {
            composition
                .text_audio
                .audio
                .iter()
                .find(|treatment| treatment.clip_id == clip.clip_id)
                .and_then(|treatment| treatment.ducking.as_ref())
                .map(|ducking| ducking.target_gain)
        })
        .unwrap_or(DUCK_TARGET_GAIN)
}

/// Marqueur de crête, par canal : la plus haute valeur rencontrée depuis le
/// dernier figeage, qui retombe sur le niveau courant au bout d'1,5 s.
#[derive(Clone, Copy, Default)]
struct PeakHold {
    stamp: f32,
    left: f32,
    right: f32,
}

fn peak_hold_state(ui: &mut egui::Ui, id: egui::Id, now: f64, left: f32, right: f32) -> (f32, f32) {
    let stored = ui.data(|data| data.get_temp::<PeakHold>(id));
    let raw = stored.map_or(f64::from(u32::MAX), |previous| {
        now - f64::from(previous.stamp)
    });
    // Un horodatage incohérent (changement de fenêtre, premier frame) vaut
    // figeage dépassé : on repart du niveau courant.
    let elapsed = if (0.0..=60.0).contains(&raw) {
        raw
    } else {
        PEAK_HOLD_SECONDS
    };
    let hold = PeakHold {
        stamp: if elapsed >= PEAK_HOLD_SECONDS {
            now as f32
        } else {
            stored.map_or(now as f32, |previous| previous.stamp)
        },
        left: peak_hold(stored.map_or(left, |previous| previous.left), elapsed, left),
        right: peak_hold(
            stored.map_or(right, |previous| previous.right),
            elapsed,
            right,
        ),
    };
    ui.data_mut(|data| data.insert_temp(id, hold));
    (hold.left, hold.right)
}

fn paint_fader(painter: &egui::Painter, rect: egui::Rect, position: f32) {
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(2),
        egui::Color32::from_rgba_unmultiplied(0, 0, 0, 90),
    );
    let fill = egui::Rect::from_min_max(
        egui::pos2(rect.left(), rect.bottom() - rect.height() * position),
        rect.right_bottom(),
    );
    painter.rect_filled(fill, egui::CornerRadius::same(2), alpha(ACCENT(), 90));
    let knob_y = rect.bottom() - rect.height() * position;
    painter.line_segment(
        [
            egui::pos2(rect.left() - 2.0, knob_y),
            egui::pos2(rect.right() + 2.0, knob_y),
        ],
        egui::Stroke::new(2.0, ACCENT()),
    );
}

/// Barre segmentée, remplie depuis le bas, avec son marqueur de crête. La
/// couleur dépend de la hauteur du segment, pas de son ordonnée absolue.
fn paint_stereo_meter(painter: &egui::Painter, rect: egui::Rect, level: f32, hold: f32) {
    painter.rect_filled(rect, 1.0, INPUT_BG());
    let segments = (rect.height() / 4.0).max(1.0) as usize;
    let segment_height = rect.height() / segments as f32;
    let filled = level.clamp(0.0, 1.0) * segments as f32;
    for index in 0..segments {
        if index as f32 >= filled {
            continue;
        }
        let ratio = (index as f32 + 1.0) / segments as f32;
        let top = rect.bottom() - (index as f32 + 1.0) * segment_height;
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(rect.left(), top + 0.5),
                egui::pos2(rect.right(), top + segment_height - 0.5),
            ),
            0.0,
            vu_color_at(ratio),
        );
    }
    let hold_y = rect.bottom() - rect.height() * hold.clamp(0.0, 1.0);
    painter.line_segment(
        [
            egui::pos2(rect.left() - 1.0, hold_y),
            egui::pos2(rect.right() + 1.0, hold_y),
        ],
        egui::Stroke::new(1.0, TEXT()),
    );
}

fn paint_meter_scale(
    painter: &egui::Painter,
    meter: egui::Rect,
    body_top: f32,
    body_height: f32,
    ctx: &egui::Context,
) {
    let font = mono_font(ctx, TEXT_TINY - 2.0);
    let left = meter.right() + 3.0;
    for (db, ratio) in [(0.0, 1.0), (-3.0, 0.708), (-12.0, 0.224)] {
        let y = body_top + body_height * (1.0 - ratio);
        painter.line_segment(
            [
                egui::pos2(meter.right() + 1.0, y),
                egui::pos2(left + 1.0, y),
            ],
            egui::Stroke::new(0.5, TEXT_DISABLED()),
        );
        painter.text(
            egui::pos2(left + 3.0, y),
            egui::Align2::LEFT_CENTER,
            if db == 0.0 {
                "0".to_owned()
            } else {
                format!("{db:.0}")
            },
            font.clone(),
            TEXT_DISABLED(),
        );
    }
}

fn fader_interaction(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    spec: &StripSpec,
    rect: egui::Rect,
    current_gain: f32,
) {
    let response = ui.interact(
        rect,
        egui::Id::new(("mixer-fader", spec.label)),
        egui::Sense::drag(),
    );
    if response.hovered() || response.dragged() {
        ctx.set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    let mut next: Option<f32> = None;
    if response.dragged() {
        if let Some(pointer) = ctx.input(|input| input.pointer.interact_pos()) {
            let position = ((rect.bottom() - pointer.y) / rect.height()).clamp(0.0, 1.0);
            next = Some(fader_to_gain(position));
        }
    }
    if response.double_clicked() {
        next = Some(1.0);
    }
    let Some(gain) = next.filter(|gain| (gain - current_gain).abs() > 0.002) else {
        return;
    };
    apply_edit(
        workspace,
        TextAudioEdit::SetAudioBusGain {
            bus: spec.bus,
            gain,
        },
    );
    ctx.request_repaint();
}

fn toggle_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    rect: egui::Rect,
    label: &str,
    active: bool,
    active_color: egui::Color32,
) -> bool {
    let response = ui.interact(
        rect,
        egui::Id::new(("mixer-toggle", label, rect.left() as i32, rect.top() as i32)),
        egui::Sense::click(),
    );
    let painter = ui.painter_at(rect.expand(2.0));
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(3),
        if active {
            egui::Color32::from_rgba_unmultiplied(
                active_color.r(),
                active_color.g(),
                active_color.b(),
                70,
            )
        } else {
            INPUT_BG()
        },
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(1.0, if active { active_color } else { SEPARATOR() }),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        bold_font(ctx, TEXT_TINY),
        if active { active_color } else { TEXT_MUTED() },
    );
    response.clicked()
}

// ── Rack « MESURES & ÉCOUTE » ───────────────────────────────────────────────

fn draw_measures_rack(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    measured: bool,
) {
    let width = ui.available_width();
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("audio-measures-rack")
            .max_rect(egui::Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(width, ui.available_height()),
            ))
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_width(width);
    child.spacing_mut().item_spacing.y = 3.0;

    child.label(
        egui::RichText::new("MESURES & ÉCOUTE")
            .small()
            .strong()
            .color(TEXT_MUTED()),
    );

    let target_id = egui::Id::new("audio-loudness-target");
    let mut target = LoudnessTargetPreset::from_index(
        child
            .data(|data| data.get_temp::<u8>(target_id))
            .unwrap_or(0),
    );
    child.horizontal_wrapped(|ui| {
        for preset in LoudnessTargetPreset::ALL {
            let selected = preset == target;
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(format!(
                            "{} {:+.0}",
                            preset.short_label(),
                            preset.target_lufs()
                        ))
                        .small()
                        .color(if selected { ACCENT() } else { TEXT_MUTED() }),
                    )
                    .stroke(egui::Stroke::new(
                        1.0,
                        if selected { ACCENT() } else { SEPARATOR() },
                    ))
                    .fill(if selected { PANEL_RAISED() } else { INPUT_BG() }),
                )
                .on_hover_text(preset.label())
                .clicked()
            {
                target = preset;
            }
        }
    });
    child.data_mut(|data| data.insert_temp::<u8>(target_id, target.index()));

    let readout = workspace.player.meter_readout();
    let snapshot = match &readout {
        AudioMeterReadout::Measured(snapshot) => *snapshot,
        AudioMeterReadout::Unavailable => AudioMeterSnapshot::default(),
    };
    let dash = |available: bool, value: f32, unit: &str| -> String {
        if !available || !value.is_finite() || value <= -70.0 {
            "—".to_owned()
        } else {
            format!("{value:.1} {unit}")
        }
    };

    egui::Grid::new("audio-measures-grid")
        .num_columns(2)
        .spacing([8.0, 2.0])
        .show(&mut child, |ui| {
            let font = mono_font(ctx, TEXT_MONO);
            let rows = [
                (
                    "Instantanée",
                    dash(measured, snapshot.momentary_lufs, "LUFS"),
                ),
                (
                    "Court terme",
                    dash(measured, snapshot.short_term_lufs, "LUFS"),
                ),
                ("Intégrée", dash(measured, snapshot.integrated_lufs, "LUFS")),
                ("Plage", dash(measured, snapshot.loudness_range_lu, "LU")),
                (
                    "Crête vraie",
                    dash(measured, snapshot.true_peak_dbtp, "dBTP"),
                ),
                ("Cible", format!("{:+.0} LUFS", target.target_lufs())),
            ];
            for (label, value) in rows {
                ui.label(
                    egui::RichText::new(label)
                        .small()
                        .color(TEXT_MUTED())
                        .font(font.clone()),
                );
                ui.label(
                    egui::RichText::new(&value)
                        .small()
                        .color(TEXT())
                        .font(font.clone()),
                );
                // `num_columns` ne renvoie pas la ligne en egui 0.33 : sans cet
                // appel explicite, les douze cellules tiennent sur une seule
                // ligne et la grille déborde hors de la fenêtre.
                ui.end_row();
            }
        });

    let over_peak = measured
        && snapshot.true_peak_dbtp.is_finite()
        && snapshot.true_peak_dbtp > target.max_true_peak_dbtp();
    if over_peak {
        child.label(
            egui::RichText::new(format!(
                "Crête au-dessus de {:.0} dBTP",
                target.max_true_peak_dbtp()
            ))
            .small()
            .strong()
            .color(ERROR()),
        );
    } else if measured && snapshot.short_term_lufs.is_finite() {
        let distance = snapshot.short_term_lufs - target.target_lufs();
        child.label(
            egui::RichText::new(format!("Écart à la cible : {:+.1} LU", distance))
                .small()
                .color(if distance.abs() <= 1.0 {
                    COMMENT_RESOLVED()
                } else {
                    TEXT_MUTED()
                }),
        );
    }

    // Corrélation de phase.
    let bar_width = child.available_width();
    let (phase_rect, _) =
        child.allocate_exact_size(egui::vec2(bar_width, 12.0), egui::Sense::hover());
    paint_phase_bar(
        &child.painter_at(phase_rect),
        phase_rect,
        snapshot.phase_correlation,
        measured,
    );
    child.label(
        egui::RichText::new(format!(
            "Corrélation : {}",
            if measured {
                format!("{:+.2}", snapshot.phase_correlation)
            } else {
                "—".to_owned()
            }
        ))
        .small()
        .color(TEXT_MUTED()),
    );

    // Écoute.
    child.add_space(2.0);
    child.horizontal(|ui| {
        let mono = workspace.player.monitor_mono_enabled();
        if ui
            .add(
                egui::Button::new(egui::RichText::new("Mono").small().color(if mono {
                    ACCENT()
                } else {
                    TEXT_MUTED()
                }))
                .stroke(egui::Stroke::new(
                    1.0,
                    if mono { ACCENT() } else { SEPARATOR() },
                ))
                .fill(if mono { PANEL_RAISED() } else { INPUT_BG() }),
            )
            .on_hover_text("Additionne les deux canaux : ce qu'entend un téléphone")
            .clicked()
        {
            workspace.player.set_monitor_mono(!mono);
        }
        let dim = workspace.player.monitor_dim_enabled();
        if ui
            .add(
                egui::Button::new(egui::RichText::new("−12 dB").small().color(if dim {
                    ACCENT()
                } else {
                    TEXT_MUTED()
                }))
                .stroke(egui::Stroke::new(1.0, if dim { ACCENT() } else { SEPARATOR() }))
                .fill(if dim { PANEL_RAISED() } else { INPUT_BG() }),
            )
            .on_hover_text("Atténue seulement l'écoute, jamais la mesure ni le rendu")
            .clicked()
        {
            workspace.player.set_monitor_dim(!dim);
        }
    });
    let mut level = workspace.player.listen_level();
    child.horizontal(|ui| {
        ui.label(egui::RichText::new("Écoute").small().color(TEXT_MUTED()));
        if ui
            .add(
                egui::Slider::new(&mut level, 0.0..=1.0)
                    .show_value(false)
                    .text(""),
            )
            .changed()
        {
            workspace.player.set_listen_level(level);
        }
        ui.label(
            egui::RichText::new(format!("{:.0} %", level * 100.0))
                .small()
                .color(TEXT()),
        );
    });
    // La consigne reste dans le rack : elle fait partie des mesures.
    if !measured {
        child.label(
            egui::RichText::new("Lance la lecture pour mesurer le mix.")
                .small()
                .color(TEXT_DISABLED()),
        );
    }

    // `new_child` ne réserve rien chez le parent : sans cet avancement, le rack
    // peignait par-dessus les cartes de l'inspecteur qui le suivent.
    let used = child.min_rect();
    drop(child);
    ui.advance_cursor_after_rect(used);
}

fn paint_phase_bar(painter: &egui::Painter, rect: egui::Rect, value: f32, measured: bool) {
    painter.rect_filled(rect, 2.0, INPUT_BG());
    let center = rect.center().x;
    painter.line_segment(
        [
            egui::pos2(center, rect.top()),
            egui::pos2(center, rect.bottom()),
        ],
        egui::Stroke::new(1.0, TEXT_DISABLED()),
    );
    if !measured {
        return;
    }
    let value = value.clamp(-1.0, 1.0);
    let cursor = center + (rect.width() * 0.5) * value;
    let color = if value > 0.0 { COMMENT_RESOLVED() } else { ERROR() };
    let from = center.min(cursor);
    let to = center.max(cursor);
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(from, rect.top() + 3.0),
            egui::pos2(to, rect.bottom() - 3.0),
        ),
        1.0,
        alpha(color, 150),
    );
    painter.line_segment(
        [
            egui::pos2(cursor, rect.top()),
            egui::pos2(cursor, rect.bottom()),
        ],
        egui::Stroke::new(2.0, color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fader_maps_the_whole_db_course_onto_the_modelled_gain_range() {
        // 0 dB ne se place pas au milieu : la course va de −60 dB à +6 dB.
        let zero_db = 60.0 / 66.0;
        assert!((gain_to_fader(1.0) - zero_db).abs() < 0.001);
        assert!((fader_to_gain(zero_db) - 1.0).abs() < 0.001);
        assert!(
            fader_to_gain(0.0) < 0.002,
            "le bas de course est quasi muet"
        );
        assert!(
            (fader_to_gain(1.0) - MAX_AUDIO_BUS_GAIN).abs() < 0.01,
            "la butée haute vaut le plafond du modèle"
        );
        assert!(gain_to_fader(MAX_AUDIO_BUS_GAIN) > 0.99);
        assert_eq!(gain_to_fader(0.0), 0.0);
        for gain in [0.05f32, 0.3, 1.0, 1.7] {
            let round = fader_to_gain(gain_to_fader(gain));
            assert!((round - gain).abs() / gain < 0.01, "{gain} -> {round}");
        }
    }

    #[test]
    fn a_bus_above_the_models_ceiling_is_never_requested() {
        for position in [0.95, 1.0, 1.4] {
            let gain = fader_to_gain(position);
            assert!(
                (0.0..=MAX_AUDIO_BUS_GAIN).contains(&gain),
                "position {position} donne {gain}"
            );
        }
    }

    #[test]
    fn the_hold_marker_stays_put_then_follows_the_meter() {
        assert_eq!(peak_hold(0.8, 0.4, 0.2), 0.8);
        assert_eq!(peak_hold(0.8, 0.4, 0.95), 0.95);
        assert_eq!(peak_hold(0.8, PEAK_HOLD_SECONDS + 0.1, 0.2), 0.2);
    }

    #[test]
    fn the_norms_carry_their_published_targets() {
        assert_eq!(LoudnessTargetPreset::YoutubeWeb.target_lufs(), -14.0);
        assert_eq!(LoudnessTargetPreset::PodcastVoice.target_lufs(), -16.0);
        assert_eq!(LoudnessTargetPreset::BroadcastEbu.target_lufs(), -23.0);
        for preset in LoudnessTargetPreset::ALL {
            assert_eq!(LoudnessTargetPreset::from_index(preset.index()), preset);
            assert_eq!(preset.max_true_peak_dbtp(), -1.0);
        }
        assert_eq!(
            LoudnessTargetPreset::from_index(9),
            LoudnessTargetPreset::BroadcastEbu
        );
    }

    #[test]
    fn the_duck_presets_span_six_to_sixteen_db() {
        let gains: Vec<f32> = DUCK_PRESETS
            .iter()
            .map(|preset| preset.target_gain)
            .collect();
        assert_eq!(gains.len(), 3);
        for window in gains.windows(2) {
            assert!(window[0] > window[1], "les paliers doivent être ordonnés");
        }
        assert!((gain_to_db(0.5) + 6.02).abs() < 0.05);
        assert!((gain_to_db(0.158) + 16.0).abs() < 0.1);
    }

    #[test]
    fn the_gain_readout_never_prints_an_infinity_it_does_not_have() {
        assert_eq!(format_gain(0.0), "−∞ dB");
        assert_eq!(format_gain(1.0), "+0.0 dB");
        assert_eq!(format_gain(2.0), "+6.0 dB");
    }
}
