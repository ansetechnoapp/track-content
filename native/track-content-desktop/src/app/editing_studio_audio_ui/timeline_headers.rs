use super::super::{
    app_state::EditingStudioUiState, editing_studio_text_audio_ui::apply_edit,
    editing_studio_theme::*, egui,
};
use super::inspector::{find_treatment, set_track_ducking, track_ducking_active};
use super::open_tts_generation_modal;
use super::widgets::truncate_to_width;
use crate::editing_studio::{
    AudioClipKind, AudioMeterSnapshot, TextAudioEdit, Workspace as StudioWorkspace,
};

/// Barre sémantique et vumètre : 4 px, collés aux bords de l'en-tête.
const ACCENT_BAR_WIDTH: f32 = 4.0;
const VUMETER_WIDTH: f32 = 4.0;
const VUMETER_INSET: f32 = 4.0;
const LINE_ONE: f32 = 6.0;
const LINE_TWO: f32 = 28.0;
const CAPSULE_SIZE: egui::Vec2 = egui::vec2(18.0, 18.0);
const CAPSULE_GAP: f32 = 2.0;
/// Seuils du vumètre, en amplitudes linéaires : −12 dB et −3 dB.
const VUMETER_AMBER_LINEAR: f32 = 0.224;
const VUMETER_RED_LINEAR: f32 = 0.708;
/// Largeur minimale pour afficher la pilule de ducking en toutes lettres.
const ROOMY_PILL_WIDTH: f32 = 130.0;

/// Une rangée de la Timeline Audio, telle que la peinture de timeline la voit.
pub(super) struct HeaderRow<'a> {
    pub rect: egui::Rect,
    pub index: usize,
    pub label: &'a str,
    pub clip_count: usize,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    pub meter: Option<&'a AudioMeterSnapshot>,
}

/// En-tête de piste façon station de montage : barre de couleur, icône
/// vectorielle, nom tronqué, compteur de clips, M/S/cadenas, puis la commande
/// propre à la piste et son vumètre.
pub(super) fn draw_audio_track_header(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    workspace: &mut StudioWorkspace,
    editor_ui: &mut EditingStudioUiState,
    row: &HeaderRow<'_>,
) {
    let rect = row.rect;
    let accent = track_accent(row.index);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::ZERO, header_fill(row));
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(ACCENT_BAR_WIDTH, rect.height())),
        egui::CornerRadius::ZERO,
        accent,
    );
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        egui::Stroke::new(0.5, SEPARATOR()),
    );

    // ── Ligne supérieure : icône, nom tronqué, compteur, drapeaux ───────
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + ACCENT_BAR_WIDTH + 6.0, rect.top() + LINE_ONE),
        egui::vec2(14.0, 14.0),
    );
    paint_track_icon(&painter, icon_rect, row.index, accent);
    let text_left = icon_rect.right() + 6.0;
    // Le texte s'arrête là où commencent les capsules, jamais dessus.
    let controls_left = capsules_left_edge(rect, row.index);
    let label = truncate_to_width(
        &painter,
        row.label,
        bold_font(ctx, TEXT_SMALL + 0.5),
        (controls_left - text_left - 24.0).max(0.0),
    );
    painter.text(
        egui::pos2(text_left, rect.top() + LINE_ONE),
        egui::Align2::LEFT_TOP,
        &label,
        bold_font(ctx, TEXT_SMALL + 0.5),
        if row.muted { TEXT_DISABLED() } else { TEXT() },
    );
    let label_width = painter
        .layout_no_wrap(label.clone(), bold_font(ctx, TEXT_SMALL + 0.5), TEXT())
        .size()
        .x;
    painter.text(
        egui::pos2(text_left + label_width + 5.0, rect.top() + LINE_ONE + 1.5),
        egui::Align2::LEFT_TOP,
        format!("· {}", row.clip_count),
        ui_font(ctx, TEXT_TINY),
        TEXT_DISABLED(),
    );

    let mut edited = false;
    if row.index > 0 {
        if letter_capsule(ui, ctx, rect, row.index, "M", row.muted, ERROR()) {
            set_track_flag(workspace, row.index, TrackFlag::Muted, !row.muted);
            edited = true;
        }
        if letter_capsule(ui, ctx, rect, row.index, "S", row.solo, AUDIO_SOLO_GOLD()) {
            set_track_flag(workspace, row.index, TrackFlag::Solo, !row.solo);
            edited = true;
        }
        if lock_capsule(ui, rect, row.index, row.locked) {
            set_track_flag(workspace, row.index, TrackFlag::Locked, !row.locked);
            edited = true;
        }
    }

    // ── Ligne inférieure : la commande propre à la piste ────────────────
    if rect.height() >= LINE_TWO + CAPSULE_SIZE.y {
        match row.index {
            1 => {
                let rms = row.meter.map_or(0.0, |snapshot| snapshot.voice.rms);
                paint_level_badge(ui, ctx, rect, text_left, rms);
                if pill_button(
                    ui,
                    ctx,
                    row.index,
                    egui::pos2(text_left + 76.0, rect.top() + LINE_TWO),
                    "+ Voix",
                    false,
                    "Générer une prise vocale",
                ) {
                    open_tts_generation_modal(ctx, editor_ui);
                }
            }
            2 | 3 => {
                let kind = kind_for_row(row.index);
                let ducked = track_ducking_active(workspace, kind) == Some(true);
                // La deuxième ligne n'a que le vumètre en face d'elle : les
                // capsules sont sur la première, le libellé peut donc respirer.
                let label = if rect.right() - VUMETER_INSET - VUMETER_WIDTH - text_left
                    >= ROOMY_PILL_WIDTH
                {
                    "S'efface sous Voix"
                } else {
                    "S'efface"
                };
                if pill_button(
                    ui,
                    ctx,
                    row.index,
                    egui::pos2(text_left, rect.top() + LINE_TWO),
                    label,
                    ducked,
                    "Atténuer toute la piste sous chaque phrase de la voix",
                ) {
                    set_track_ducking(workspace, kind, !ducked);
                    edited = true;
                }
            }
            _ => {}
        }
    }

    // La rangée des passages n'a pas de bus à mesurer : rien à peindre.
    if row.index > 0 {
        paint_track_vumeter(&painter, rect, bus_level(row.meter, row.index));
    }

    if edited {
        ctx.request_repaint();
    }
}

fn header_fill(row: &HeaderRow<'_>) -> egui::Color32 {
    if row.muted {
        darken_color(PANEL(), 0.5)
    } else if row.index.is_multiple_of(2) {
        PANEL()
    } else {
        GUTTER()
    }
}

/// Couleur sémantique de la rangée : la voix se reconnaît sans lire le libellé.
pub(super) fn track_accent(index: usize) -> egui::Color32 {
    match index {
        0 => CLIP_TEXT_HEAD(),
        1 => AUDIO_TRACK_VOICE_ACCENT(),
        2 => AUDIO_TRACK_MUSIC_ACCENT(),
        _ => AUDIO_TRACK_EFFECT_ACCENT(),
    }
}

fn kind_for_row(index: usize) -> AudioClipKind {
    match index {
        1 => AudioClipKind::Voiceover,
        2 => AudioClipKind::Music,
        _ => AudioClipKind::Effect,
    }
}

/// Bord gauche de la rangée de capsules : à droite du texte, à gauche du vumètre.
fn capsules_left_edge(rect: egui::Rect, index: usize) -> f32 {
    if index == 0 {
        return rect.right() - VUMETER_INSET - 4.0;
    }
    rect.right() - VUMETER_INSET - (CAPSULE_SIZE.x * 3.0 + CAPSULE_GAP * 2.0) - 4.0
}

fn capsule_column(letter: &str) -> f32 {
    match letter {
        "S" => 1.0,
        "L" => 2.0,
        _ => 0.0,
    }
}

fn capsule_rect(rect: egui::Rect, index: usize, letter: &str) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(
            capsules_left_edge(rect, index)
                + capsule_column(letter) * (CAPSULE_SIZE.x + CAPSULE_GAP),
            rect.top() + LINE_ONE,
        ),
        CAPSULE_SIZE,
    )
}

fn bus_level(meter: Option<&AudioMeterSnapshot>, index: usize) -> Option<f32> {
    let snapshot = meter?;
    match index {
        1 => Some(snapshot.voice.peak),
        2 => Some(snapshot.music.peak),
        3 => Some(snapshot.effects.peak),
        _ => None,
    }
}

pub(super) enum TrackFlag {
    Muted,
    Solo,
    Locked,
}

/// Applique un drapeau à chaque clip de la piste, dans le même mouvement
/// d'historique que l'inspecteur.
pub(super) fn set_track_flag(
    workspace: &mut StudioWorkspace,
    index: usize,
    flag: TrackFlag,
    value: bool,
) {
    let kind = kind_for_row(index);
    let clip_ids: Vec<String> = workspace
        .composition
        .active
        .as_ref()
        .map(|composition| {
            composition
                .audio_clips
                .iter()
                .filter(|clip| clip.kind == kind)
                .map(|clip| clip.clip_id.clone())
                .collect()
        })
        .unwrap_or_default();
    for clip_id in clip_ids {
        let mut treatment = find_treatment(workspace, &clip_id);
        match flag {
            TrackFlag::Muted => treatment.muted = value,
            TrackFlag::Solo => treatment.solo = value,
            TrackFlag::Locked => treatment.locked = value,
        }
        apply_edit(workspace, TextAudioEdit::SetAudioTreatment { treatment });
    }
}

fn letter_capsule(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    header: egui::Rect,
    index: usize,
    letter: &str,
    active: bool,
    active_color: egui::Color32,
) -> bool {
    let rect = capsule_rect(header, index, letter);
    let response = ui.interact(
        rect,
        egui::Id::new(("audio-header-flag", index, letter)),
        egui::Sense::click(),
    );
    let painter = ui.painter_at(rect);
    paint_capsule_background(&painter, &response, rect, active, active_color);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        letter,
        bold_font(ctx, TEXT_TINY),
        glyph_color(&response, active),
    );
    response
        .on_hover_text(if letter == "M" {
            "Couper toute la piste"
        } else {
            "Écouter seulement cette piste"
        })
        .clicked()
}

/// Cadenas peint, arceau ouvert quand la piste est libre.
fn lock_capsule(ui: &mut egui::Ui, header: egui::Rect, index: usize, locked: bool) -> bool {
    let rect = capsule_rect(header, index, "L");
    let response = ui.interact(
        rect,
        egui::Id::new(("audio-header-lock", index)),
        egui::Sense::click(),
    );
    let painter = ui.painter_at(rect);
    paint_capsule_background(&painter, &response, rect, locked, ACCENT());
    let stroke = egui::Stroke::new(1.1, glyph_color(&response, locked));
    let center = rect.center();
    painter.rect_stroke(
        egui::Rect::from_min_max(
            egui::pos2(center.x - 3.5, center.y - 0.5),
            egui::pos2(center.x + 3.5, center.y + 4.5),
        ),
        1.0,
        stroke,
        egui::StrokeKind::Inside,
    );
    // L'anseau ne retombe sur le corps que lorsque la piste est protégée.
    let shackle_bottom = if locked {
        center.y - 0.5
    } else {
        center.y - 2.5
    };
    painter.add(egui::Shape::line(
        vec![
            egui::pos2(center.x - 2.2, center.y - 0.5),
            egui::pos2(center.x - 2.2, center.y - 4.5),
            egui::pos2(center.x, center.y - 6.0),
            egui::pos2(center.x + 2.2, center.y - 4.5),
            egui::pos2(center.x + 2.2, shackle_bottom),
        ],
        stroke,
    ));
    response
        .on_hover_text(if locked {
            "Déprotéger la piste"
        } else {
            "Protéger la piste"
        })
        .clicked()
}

fn paint_capsule_background(
    painter: &egui::Painter,
    response: &egui::Response,
    rect: egui::Rect,
    active: bool,
    active_color: egui::Color32,
) {
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(3),
        if active {
            active_color
        } else if response.hovered() {
            HOVER()
        } else {
            INPUT_BG()
        },
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(0.5, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect,
            egui::CornerRadius::same(3),
            egui::Stroke::new(1.5, ACCENT()),
            egui::StrokeKind::Inside,
        );
    }
}

fn glyph_color(response: &egui::Response, active: bool) -> egui::Color32 {
    if active {
        ON_ACCENT()
    } else if response.hovered() {
        TEXT()
    } else {
        TEXT_MUTED()
    }
}

/// Pilule de commande de 18 px, largeur ajustée au libellé.
fn pill_button(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    index: usize,
    at: egui::Pos2,
    label: &str,
    active: bool,
    tooltip: &str,
) -> bool {
    let glyph_width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), ui_font(ctx, TEXT_TINY), TEXT())
        .size()
        .x;
    let rect = egui::Rect::from_min_size(
        at,
        egui::vec2((glyph_width + 14.0).min(132.0), CAPSULE_SIZE.y),
    );
    let response = ui.interact(
        rect,
        egui::Id::new(("audio-header-pill", index, label)),
        egui::Sense::click(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(
        rect,
        egui::CornerRadius::same(9),
        if active {
            AUDIO_TRACK_VOICE_ACCENT()
        } else if response.hovered() {
            HOVER()
        } else {
            INPUT_BG()
        },
    );
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(9),
        egui::Stroke::new(0.5, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        ui_font(ctx, TEXT_TINY),
        glyph_color(&response, active),
    );
    response.on_hover_text(tooltip).clicked()
}

/// Niveau moyen de la piste, en dB, lu sur le bus correspondant.
fn paint_level_badge(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    header: egui::Rect,
    text_left: f32,
    rms: f32,
) {
    let rect = egui::Rect::from_min_size(
        egui::pos2(text_left, header.top() + LINE_TWO),
        egui::vec2(68.0, CAPSULE_SIZE.y),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(3), INPUT_BG());
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        egui::Stroke::new(0.5, SEPARATOR()),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{} dB", amplitude_to_db(rms)),
        mono_font(ctx, TEXT_TINY),
        TEXT_MUTED(),
    );
}

/// Le dB d'une amplitude linéaire, borné au plancher du mètre pour que la
/// pastille n'affiche jamais un infini.
fn amplitude_to_db(amplitude: f32) -> f32 {
    if amplitude.is_finite() && amplitude > 0.000_1 {
        20.0 * amplitude.log10()
    } else {
        -120.0
    }
}

/// Échelle commune des vumètres : verte jusqu'à −12 dB, ambre jusqu'à −3 dB,
/// rouge au-delà. La timeline et la console de mixage partagent ces seuils.
pub(super) fn vu_color_at(level: f32) -> egui::Color32 {
    if level > VUMETER_RED_LINEAR {
        ERROR()
    } else if level > VUMETER_AMBER_LINEAR {
        WARNING()
    } else {
        COMMENT_RESOLVED()
    }
}

/// Barre de 4 px remplie depuis le bas : verte jusqu'à −12 dB, ambre jusqu'à
/// −3 dB, rouge au-delà.
fn paint_track_vumeter(painter: &egui::Painter, header: egui::Rect, level: Option<f32>) {
    let area = egui::Rect::from_min_max(
        egui::pos2(
            header.right() - VUMETER_INSET - VUMETER_WIDTH,
            header.top() + 2.0,
        ),
        egui::pos2(header.right() - VUMETER_INSET, header.bottom() - 2.0),
    );
    painter.rect_filled(area, 1.0, INPUT_BG());
    let Some(level) = level.filter(|level| level.is_finite() && *level > 0.0) else {
        return;
    };
    let level = level.clamp(0.0, 1.0);
    let color = vu_color_at(level);
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(area.left(), area.bottom() - area.height() * level),
            area.right_bottom(),
        ),
        1.0,
        color,
    );
}

/// Icônes de piste dessinées à la main : la police embarquée n'a pas les
/// glyphes emoji et le rendu était un carré.
fn paint_track_icon(painter: &egui::Painter, rect: egui::Rect, index: usize, color: egui::Color32) {
    let stroke = egui::Stroke::new(1.2, color);
    let center = rect.center();
    match index {
        0 => {
            // Repère de passage : signet.
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(rect.left() + 1.0, rect.top()),
                    egui::pos2(rect.right() - 1.0, rect.top()),
                    egui::pos2(rect.right() - 1.0, rect.bottom()),
                    egui::pos2(center.x, rect.bottom() - 4.5),
                    egui::pos2(rect.left() + 1.0, rect.bottom()),
                    egui::pos2(rect.left() + 1.0, rect.top()),
                ],
                stroke,
            ));
        }
        1 => {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(center.x - 2.5, rect.top() + 0.5),
                    egui::pos2(center.x + 2.5, center.y + 1.5),
                ),
                2.0,
                color,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y + 1.5),
                    egui::pos2(center.x, rect.bottom() - 2.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(center.x - 3.0, rect.bottom() - 2.0),
                    egui::pos2(center.x + 3.0, rect.bottom() - 2.0),
                ],
                stroke,
            );
        }
        2 => {
            painter.line_segment(
                [
                    egui::pos2(rect.right() - 2.5, rect.top() + 1.0),
                    egui::pos2(rect.right() - 2.5, rect.bottom() - 3.0),
                ],
                stroke,
            );
            painter.circle_filled(
                egui::pos2(rect.left() + 3.5, rect.bottom() - 3.0),
                2.6,
                color,
            );
        }
        _ => {
            for (offset, height) in [(-4.5_f32, 5.0_f32), (0.0, 9.0), (4.5, 6.0)] {
                painter.line_segment(
                    [
                        egui::pos2(center.x + offset, center.y - height * 0.5),
                        egui::pos2(center.x + offset, center.y + height * 0.5),
                    ],
                    egui::Stroke::new(1.4, color),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{amplitude_to_db, kind_for_row, track_accent};
    use crate::editing_studio::AudioClipKind;

    #[test]
    fn row_kinds_match_the_track_semantics() {
        assert_eq!(kind_for_row(1), AudioClipKind::Voiceover);
        assert_eq!(kind_for_row(2), AudioClipKind::Music);
        assert_eq!(kind_for_row(3), AudioClipKind::Effect);
        assert_ne!(track_accent(1), track_accent(2));
        assert_ne!(track_accent(2), track_accent(3));
    }

    #[test]
    fn level_badge_stays_on_the_meter_scale() {
        assert_eq!(amplitude_to_db(1.0), 0.0);
        assert!((amplitude_to_db(0.5) - -6.020_6).abs() < 0.01);
        assert_eq!(amplitude_to_db(0.0), -120.0);
        assert_eq!(amplitude_to_db(f32::NAN), -120.0);
    }
}
