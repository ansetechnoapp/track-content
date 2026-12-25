//! Preset text cards shared by the Studio inspector and the native agent CLI.
//!
//! The defaults live here so the timeline inspector, the CLI `add_text_clip`
//! operation and the drag-and-drop presets cannot drift apart.

use serde::{Deserialize, Serialize};

use super::{
    BackgroundStyle, FrameStyle, OutlineStyle, ShadowStyle, TextAlignment, TextClip, TextRole,
    TextTreatment,
};

/// Styles de texte posables depuis l'onglet Texte ; rendus par les seuls
/// `TextClip` + `TextTreatment` déjà supportés par le moteur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextPresetKind {
    #[default]
    Default,
    MainTitle,
    Subtitle,
    AccentBadge,
    FramedCallout,
    HighlightYellow,
}

pub fn build_preset_clip_and_treatment(
    clip_id: String,
    track_id: String,
    start_us: i64,
    duration_us: i64,
    preset: TextPresetKind,
) -> (TextClip, Option<TextTreatment>) {
    let base_clip = TextClip {
        clip_id: clip_id.clone(),
        track_id,
        start_us,
        duration_us,
        text: "Votre texte".into(),
        font_size_px: 72.0,
        color_hex: "#FFFFFF".into(),
        x_percent: 50.0,
        y_percent: 50.0,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    };
    if preset == TextPresetKind::Default {
        return (base_clip, None);
    }
    let mut treatment = TextTreatment::neutral_for_clip(clip_id);
    let clip = match preset {
        TextPresetKind::Default => unreachable!("handled above"),
        TextPresetKind::MainTitle => {
            treatment.font_weight = 800;
            treatment.line_height = 1.05;
            treatment.letter_spacing_px = 1.5;
            treatment.max_width_percent = 88.0;
            treatment.outline = Some(OutlineStyle {
                color_hex: "#101719".into(),
                width_px: 3.0,
            });
            treatment.shadow = Some(ShadowStyle {
                color_hex: "#000000".into(),
                blur_px: 12.0,
                offset_x_px: 4.0,
                offset_y_px: 6.0,
            });
            TextClip {
                text: "TITRE PRINCIPAL".into(),
                font_size_px: 88.0,
                y_percent: 46.0,
                ..base_clip
            }
        }
        TextPresetKind::Subtitle => {
            treatment.role = TextRole::Subtitle;
            treatment.font_weight = 600;
            treatment.line_height = 1.15;
            treatment.letter_spacing_px = 0.5;
            treatment.max_width_percent = 90.0;
            treatment.shadow = None;
            treatment.background = Some(BackgroundStyle {
                color_hex: "#101719CC".into(),
                padding_x_px: 16.0,
                padding_y_px: 8.0,
                radius_px: 8.0,
            });
            TextClip {
                text: "Sous-titre".into(),
                font_size_px: 46.0,
                y_percent: 84.0,
                ..base_clip
            }
        }
        TextPresetKind::AccentBadge => {
            treatment.font_weight = 800;
            treatment.line_height = 1.0;
            treatment.letter_spacing_px = 2.0;
            treatment.max_width_percent = 70.0;
            treatment.shadow = None;
            treatment.background = Some(BackgroundStyle {
                color_hex: "#00C1CD".into(),
                padding_x_px: 20.0,
                padding_y_px: 10.0,
                // 256 px est le rayon maximal accepté par la validation : le CSS le réduit
                // à la moitié du petit côté, ce qui donne la pilule CapCut.
                radius_px: 256.0,
            });
            TextClip {
                text: "POINT CLÉ".into(),
                font_size_px: 50.0,
                color_hex: "#0F1418".into(),
                y_percent: 20.0,
                ..base_clip
            }
        }
        TextPresetKind::FramedCallout => {
            treatment.font_weight = 700;
            treatment.line_height = 1.12;
            treatment.letter_spacing_px = 0.8;
            treatment.max_width_percent = 72.0;
            treatment.shadow = None;
            treatment.background = Some(BackgroundStyle {
                color_hex: "#12181EE0".into(),
                padding_x_px: 22.0,
                padding_y_px: 12.0,
                radius_px: 12.0,
            });
            treatment.frame = Some(FrameStyle {
                color_hex: "#00C1CD".into(),
                width_px: 2.0,
                padding_px: 22.0,
                radius_px: 12.0,
            });
            TextClip {
                text: "À retenir".into(),
                font_size_px: 54.0,
                ..base_clip
            }
        }
        TextPresetKind::HighlightYellow => {
            treatment.font_weight = 900;
            treatment.line_height = 1.05;
            treatment.letter_spacing_px = 1.0;
            treatment.max_width_percent = 80.0;
            treatment.outline = Some(OutlineStyle {
                color_hex: "#0D1117".into(),
                width_px: 5.0,
            });
            treatment.shadow = Some(ShadowStyle {
                color_hex: "#000000".into(),
                blur_px: 10.0,
                offset_x_px: 3.0,
                offset_y_px: 4.0,
            });
            TextClip {
                text: "MOT CLÉ".into(),
                font_size_px: 68.0,
                color_hex: "#FFD34E".into(),
                ..base_clip
            }
        }
    };
    (clip, Some(treatment))
}
