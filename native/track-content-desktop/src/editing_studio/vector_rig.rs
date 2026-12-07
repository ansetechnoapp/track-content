//! DSL vectoriel déclaratif (`VectorRig v1`) et widgets HTML paramétrés pour les briques motion.
//!
//! Permet d'ajouter des milliers de géométries animées (grilles CSS, barres de progression,
//! pipelines de nœuds, viseurs caméra, mascottes waveform, fonds split-screen) en JSON pur,
//! interprétées de manière déterministe par Rust (`egui`), PixiJS et HyperFrames sans recompiler.

use serde::{Deserialize, Serialize};

pub const VECTOR_RIG_SCHEMA_VERSION: u32 = 1;
pub const MAX_VECTOR_RIG_ELEMENTS: usize = 64;
pub const MAX_SVG_PATH_BYTES: usize = 16 * 1024;
pub const MAX_PATH_SUBPATHS: usize = 64;
pub const MAX_HTML_WIDGET_BYTES: usize = 32 * 1024;
pub const MAX_CSS_WIDGET_BYTES: usize = 16 * 1024;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RigLineCap {
    #[default]
    Round,
    Butt,
    Square,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RigPhase {
    #[default]
    Intro,
    Progress,
    Outro,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RigEasing {
    #[default]
    Linear,
    EaseOut,
    Snappy,
    Spring,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum RigNumber {
    Constant(f32),
    Range {
        from: f32,
        to: f32,
        #[serde(default)]
        phase: RigPhase,
        #[serde(default)]
        easing: RigEasing,
    },
    Wave {
        base: f32,
        amp: f32,
        #[serde(default = "default_wave_freq")]
        freq: f32,
        #[serde(default)]
        phase_offset: f32,
    },
}

fn default_wave_freq() -> f32 {
    1.0
}

impl Default for RigNumber {
    fn default() -> Self {
        Self::Constant(0.0)
    }
}

impl RigNumber {
    pub fn validate(&self, label: &str) -> Result<(), String> {
        let valid = match self {
            Self::Constant(v) => v.is_finite() && v.abs() <= 10_000.0,
            Self::Range { from, to, .. } => {
                from.is_finite() && to.is_finite() && from.abs() <= 10_000.0 && to.abs() <= 10_000.0
            }
            Self::Wave {
                base,
                amp,
                freq,
                phase_offset,
            } => {
                base.is_finite()
                    && amp.is_finite()
                    && freq.is_finite()
                    && phase_offset.is_finite()
                    && base.abs() <= 10_000.0
                    && amp.abs() <= 10_000.0
                    && freq.abs() <= 128.0
            }
        };
        if valid {
            Ok(())
        } else {
            Err(format!(
                "Valeur numérique invalide dans VectorRig ({label})."
            ))
        }
    }

    pub fn evaluate(&self, progress: f32, intro: f32) -> f32 {
        let p = progress.clamp(0.0, 1.0);
        let i = intro.clamp(0.0, 1.0);
        match self {
            Self::Constant(v) => *v,
            Self::Range {
                from,
                to,
                phase,
                easing,
            } => {
                let raw = match phase {
                    RigPhase::Intro => i,
                    RigPhase::Progress => p,
                    RigPhase::Outro => ((p - 0.72) / 0.28).clamp(0.0, 1.0),
                };
                let eased = apply_easing(*easing, raw);
                from + (to - from) * eased
            }
            Self::Wave {
                base,
                amp,
                freq,
                phase_offset,
            } => base + amp * ((p * std::f32::consts::TAU * freq) + phase_offset).sin(),
        }
    }
}

fn apply_easing(easing: RigEasing, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    match easing {
        RigEasing::Linear => t,
        RigEasing::EaseOut => {
            let inv = 1.0 - t;
            1.0 - inv * inv * inv
        }
        RigEasing::Snappy => {
            let inv = 1.0 - t;
            1.0 - inv * inv * inv * inv
        }
        RigEasing::Spring => {
            if t >= 1.0 {
                1.0
            } else {
                let decay = (-6.0 * t).exp();
                (1.0 - decay * (t * 14.0).cos()).clamp(0.0, 1.15)
            }
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum VectorRigElement {
    Rect {
        #[serde(default)]
        x: RigNumber,
        #[serde(default)]
        y: RigNumber,
        w: RigNumber,
        h: RigNumber,
        #[serde(default)]
        rx: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_alpha")]
        alpha: RigNumber,
    },
    Circle {
        cx: RigNumber,
        cy: RigNumber,
        r: RigNumber,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_alpha")]
        alpha: RigNumber,
    },
    Line {
        x1: RigNumber,
        y1: RigNumber,
        x2: RigNumber,
        y2: RigNumber,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_alpha")]
        alpha: RigNumber,
    },
    Grid {
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
        #[serde(default = "default_full_extent")]
        w: f32,
        #[serde(default = "default_full_extent")]
        h: f32,
        cols: u8,
        rows: u8,
        #[serde(default = "default_gap")]
        gap: f32,
        #[serde(default = "default_cell_rx")]
        rx: f32,
        #[serde(default)]
        fill: Option<String>,
        /// Optional crest color blended across cells as the radial wave passes.
        #[serde(default)]
        wave_fill: Option<String>,
        /// Optional color for the central band. By default this is 1×1 for odd grids and 2×2 for even grids.
        #[serde(default)]
        center_fill: Option<String>,
        /// Optional terminal color used when a configured wave settles.
        #[serde(default)]
        settle_fill: Option<String>,
        #[serde(default)]
        active_fill: Option<String>,
        #[serde(default)]
        active_col: Option<u8>,
        #[serde(default)]
        active_row: Option<u8>,
        /// Optional square side length for the center color band.
        #[serde(default)]
        center_band_size: Option<u8>,
        /// Optional minimum scale for the wave pulse; absent keeps the legacy scale curve.
        #[serde(default)]
        wave_scale_min: Option<f32>,
        /// Per-cell rotation amplitude, with zero preserving legacy output.
        #[serde(default)]
        wave_rotation_degrees: f32,
        /// Phase shift shared by the color, scale, and rotation waves.
        #[serde(default)]
        wave_phase_offset: f32,
        /// Optional normalized interval over which the grid reaches its settled pose.
        #[serde(default)]
        settle_start: Option<f32>,
        #[serde(default)]
        settle_end: Option<f32>,
        /// Render a reference-ready full grid from its first frame, without the generic scale-in.
        #[serde(default)]
        skip_intro: bool,
        #[serde(default = "default_wave_freq")]
        wave_speed: f32,
    },
    Bars {
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
        #[serde(default = "default_full_extent")]
        w: f32,
        #[serde(default = "default_full_extent")]
        h: f32,
        count: u8,
        #[serde(default = "default_gap")]
        gap: f32,
        #[serde(default = "default_orientation_horizontal")]
        orientation: String,
        #[serde(default = "default_bars_mode")]
        mode: String,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        track_fill: Option<String>,
        #[serde(default = "default_cell_rx")]
        rx: f32,
        #[serde(default)]
        values: Vec<f32>,
    },
    Nodes {
        #[serde(default)]
        x: f32,
        #[serde(default)]
        y: f32,
        #[serde(default = "default_full_extent")]
        w: f32,
        #[serde(default = "default_full_extent")]
        h: f32,
        count: u8,
        #[serde(default = "default_orientation_vertical")]
        orientation: String,
        #[serde(default = "default_cell_rx")]
        node_rx: f32,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default)]
        accent: Option<String>,
        #[serde(default = "default_wave_freq")]
        pulse_speed: f32,
    },
    Viewfinder {
        #[serde(default = "default_corner_size")]
        corner_size: f32,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default = "default_true")]
        rec_dot: bool,
    },
    SplitBackdrop {
        #[serde(default = "default_split_percent")]
        split_percent: f32,
        #[serde(default = "default_orientation_horizontal")]
        orientation: String,
        #[serde(default)]
        left_color: Option<String>,
        #[serde(default)]
        right_color: Option<String>,
    },
    Path {
        d: String,
        #[serde(default)]
        view_box: Option<[f32; 4]>,
        #[serde(default)]
        fill: Option<String>,
        #[serde(default)]
        stroke: Option<String>,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
        #[serde(default)]
        line_cap: RigLineCap,
        #[serde(default)]
        trim_start: RigNumber,
        #[serde(default = "default_one")]
        trim_end: RigNumber,
        #[serde(default = "default_alpha")]
        alpha: RigNumber,
    },
}

fn default_one() -> RigNumber {
    RigNumber::Constant(1.0)
}

fn default_stroke_width() -> f32 {
    1.5
}
fn default_alpha() -> RigNumber {
    RigNumber::Constant(1.0)
}
fn default_full_extent() -> f32 {
    100.0
}
fn default_gap() -> f32 {
    2.5
}
fn default_cell_rx() -> f32 {
    2.0
}
fn default_orientation_horizontal() -> String {
    "horizontal".to_owned()
}
fn default_orientation_vertical() -> String {
    "vertical".to_owned()
}
fn default_bars_mode() -> String {
    "progress".to_owned()
}
fn default_corner_size() -> f32 {
    7.0
}
fn default_true() -> bool {
    true
}
fn default_split_percent() -> f32 {
    50.0
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VectorRigSpec {
    #[serde(default = "default_rig_version")]
    pub version: u32,
    pub elements: Vec<VectorRigElement>,
}

fn default_rig_version() -> u32 {
    VECTOR_RIG_SCHEMA_VERSION
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HtmlWidgetSpec {
    pub html_template: String,
    #[serde(default)]
    pub css_template: String,
    #[serde(default)]
    pub badge_label: Option<String>,
}

fn validate_rig_color_token(token: Option<&String>) -> Result<(), String> {
    let Some(value) = token else {
        return Ok(());
    };
    let trimmed = value.trim();
    if matches!(
        trimmed,
        "accent" | "surface" | "border" | "text" | "secondary" | "none"
    ) || super::parse_color(trimmed).is_some()
    {
        Ok(())
    } else {
        Err(format!(
            "Couleur VectorRig invalide « {trimmed} » (attendu #RRGGBB ou jeton sémantique)."
        ))
    }
}

pub fn validate_vector_rig(rig: &VectorRigSpec) -> Result<(), String> {
    if rig.version != VECTOR_RIG_SCHEMA_VERSION {
        return Err("La version du DSL VectorRig doit être 1.".into());
    }
    if rig.elements.is_empty() || rig.elements.len() > MAX_VECTOR_RIG_ELEMENTS {
        return Err(format!(
            "VectorRig doit contenir entre 1 et {MAX_VECTOR_RIG_ELEMENTS} primitives."
        ));
    }
    for element in &rig.elements {
        match element {
            VectorRigElement::Rect {
                x,
                y,
                w,
                h,
                rx,
                fill,
                stroke,
                stroke_width,
                alpha,
            } => {
                x.validate("rect.x")?;
                y.validate("rect.y")?;
                w.validate("rect.w")?;
                h.validate("rect.h")?;
                alpha.validate("rect.alpha")?;
                if !rx.is_finite() || *rx < 0.0 || !stroke_width.is_finite() || *stroke_width < 0.0
                {
                    return Err("Rayon ou épaisseur invalide dans VectorRig.Rect.".into());
                }
                validate_rig_color_token(fill.as_ref())?;
                validate_rig_color_token(stroke.as_ref())?;
            }
            VectorRigElement::Circle {
                cx,
                cy,
                r,
                fill,
                stroke,
                stroke_width,
                alpha,
            } => {
                cx.validate("circle.cx")?;
                cy.validate("circle.cy")?;
                r.validate("circle.r")?;
                alpha.validate("circle.alpha")?;
                if !stroke_width.is_finite() || *stroke_width < 0.0 {
                    return Err("Épaisseur invalide dans VectorRig.Circle.".into());
                }
                validate_rig_color_token(fill.as_ref())?;
                validate_rig_color_token(stroke.as_ref())?;
            }
            VectorRigElement::Line {
                x1,
                y1,
                x2,
                y2,
                stroke,
                stroke_width,
                alpha,
            } => {
                x1.validate("line.x1")?;
                y1.validate("line.y1")?;
                x2.validate("line.x2")?;
                y2.validate("line.y2")?;
                alpha.validate("line.alpha")?;
                if !stroke_width.is_finite() || *stroke_width < 0.0 {
                    return Err("Épaisseur invalide dans VectorRig.Line.".into());
                }
                validate_rig_color_token(stroke.as_ref())?;
            }
            VectorRigElement::Grid {
                cols,
                rows,
                fill,
                wave_fill,
                center_fill,
                settle_fill,
                active_fill,
                center_band_size,
                wave_scale_min,
                wave_rotation_degrees,
                wave_phase_offset,
                settle_start,
                settle_end,
                wave_speed,
                ..
            } => {
                if *cols == 0
                    || *rows == 0
                    || *cols > 16
                    || *rows > 16
                    || !wave_speed.is_finite()
                    || !wave_phase_offset.is_finite()
                    || !wave_rotation_degrees.is_finite()
                    || wave_rotation_degrees.abs() > 360.0
                    || settle_start.is_some() != settle_end.is_some()
                    || (*settle_start)
                        .zip(*settle_end)
                        .is_some_and(|(start, end)| {
                            !start.is_finite()
                                || !end.is_finite()
                                || !(0.0..1.0).contains(&start)
                                || !(0.0..=1.0).contains(&end)
                                || start >= end
                        })
                    || wave_scale_min
                        .is_some_and(|value| !value.is_finite() || !(0.0..=1.0).contains(&value))
                    || center_band_size.is_some_and(|size| size == 0 || size > (*cols).min(*rows))
                {
                    return Err("Dimensions invalides dans VectorRig.Grid (1..16).".into());
                }
                validate_rig_color_token(fill.as_ref())?;
                validate_rig_color_token(wave_fill.as_ref())?;
                validate_rig_color_token(center_fill.as_ref())?;
                validate_rig_color_token(settle_fill.as_ref())?;
                validate_rig_color_token(active_fill.as_ref())?;
            }
            VectorRigElement::Bars {
                count,
                orientation,
                mode,
                fill,
                track_fill,
                values,
                ..
            } => {
                if *count == 0
                    || *count > 48
                    || !matches!(orientation.as_str(), "horizontal" | "vertical")
                    || !matches!(mode.as_str(), "progress" | "waveform")
                    || values
                        .iter()
                        .any(|v| !v.is_finite() || *v < 0.0 || *v > 1.5)
                {
                    return Err("Paramètres invalides dans VectorRig.Bars.".into());
                }
                validate_rig_color_token(fill.as_ref())?;
                validate_rig_color_token(track_fill.as_ref())?;
            }
            VectorRigElement::Nodes {
                count,
                orientation,
                fill,
                stroke,
                accent,
                pulse_speed,
                ..
            } => {
                if *count < 2
                    || *count > 12
                    || !matches!(orientation.as_str(), "horizontal" | "vertical")
                    || !pulse_speed.is_finite()
                {
                    return Err("Paramètres invalides dans VectorRig.Nodes (2..12).".into());
                }
                validate_rig_color_token(fill.as_ref())?;
                validate_rig_color_token(stroke.as_ref())?;
                validate_rig_color_token(accent.as_ref())?;
            }
            VectorRigElement::Viewfinder {
                corner_size,
                stroke,
                stroke_width,
                ..
            } => {
                if !corner_size.is_finite()
                    || *corner_size <= 0.0
                    || *corner_size > 40.0
                    || !stroke_width.is_finite()
                    || *stroke_width < 0.0
                {
                    return Err("Paramètres invalides dans VectorRig.Viewfinder.".into());
                }
                validate_rig_color_token(stroke.as_ref())?;
            }
            VectorRigElement::SplitBackdrop {
                split_percent,
                orientation,
                left_color,
                right_color,
            } => {
                if !split_percent.is_finite()
                    || !(5.0..=95.0).contains(split_percent)
                    || !matches!(orientation.as_str(), "horizontal" | "vertical")
                {
                    return Err("Paramètres invalides dans VectorRig.SplitBackdrop.".into());
                }
                validate_rig_color_token(left_color.as_ref())?;
                validate_rig_color_token(right_color.as_ref())?;
            }
            VectorRigElement::Path {
                d,
                view_box,
                fill,
                stroke,
                stroke_width,
                line_cap: _,
                trim_start,
                trim_end,
                alpha,
            } => {
                if d.trim().is_empty() || d.len() > MAX_SVG_PATH_BYTES {
                    return Err("Le tracé VectorRig.Path doit faire entre 1 et 16 Ko.".into());
                }
                let subpaths = super::svg_path::flatten_svg_path(d)?;
                if subpaths.len() > MAX_PATH_SUBPATHS {
                    return Err("VectorRig.Path dépasse 64 sous-tracés.".into());
                }
                if let Some(vb) = view_box
                    && (!vb.iter().all(|v| v.is_finite()) || vb[2] <= 0.0 || vb[3] <= 0.0)
                {
                    return Err("Le view_box de VectorRig.Path est invalide.".into());
                }
                if !stroke_width.is_finite() || *stroke_width < 0.0 {
                    return Err("Épaisseur invalide dans VectorRig.Path.".into());
                }
                trim_start.validate("path.trim_start")?;
                trim_end.validate("path.trim_end")?;
                alpha.validate("path.alpha")?;
                validate_rig_color_token(fill.as_ref())?;
                validate_rig_color_token(stroke.as_ref())?;
            }
        }
    }
    Ok(())
}

pub fn validate_html_widget(widget: &HtmlWidgetSpec) -> Result<(), String> {
    if widget.html_template.trim().is_empty() || widget.html_template.len() > MAX_HTML_WIDGET_BYTES
    {
        return Err("Le widget HTML du template est vide ou dépasse 32 Ko.".into());
    }
    if widget.css_template.len() > MAX_CSS_WIDGET_BYTES {
        return Err("Le CSS du widget HTML dépasse 16 Ko.".into());
    }
    let lowered = format!(
        "{}\n{}",
        widget.html_template.to_lowercase(),
        widget.css_template.to_lowercase()
    );
    for forbidden in [
        "<script",
        "javascript:",
        "http://",
        "https://",
        "onerror=",
        "onload=",
    ] {
        if lowered.contains(forbidden) {
            return Err(format!(
                "Le widget HTML contient un motif réseau ou script interdit (« {forbidden} »)."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod grid_wave_tests {
    use super::VectorRigElement;

    #[test]
    fn omitted_grid_wave_controls_preserve_legacy_defaults() {
        let element: VectorRigElement =
            serde_json::from_str(r#"{"kind":"grid","cols":7,"rows":7}"#)
                .expect("legacy VectorRig.Grid JSON should remain valid");

        let VectorRigElement::Grid {
            center_band_size,
            wave_scale_min,
            wave_rotation_degrees,
            wave_phase_offset,
            settle_start,
            settle_end,
            skip_intro,
            ..
        } = element
        else {
            panic!("expected grid element");
        };

        assert_eq!(center_band_size, None);
        assert_eq!(wave_scale_min, None);
        assert_eq!(wave_rotation_degrees, 0.0);
        assert_eq!(wave_phase_offset, 0.0);
        assert_eq!(settle_start, None);
        assert_eq!(settle_end, None);
        assert!(!skip_intro);
    }

    #[test]
    fn validates_and_flattens_path_with_trim_ranges() {
        use super::{RigNumber, RigPhase, VectorRigSpec, validate_vector_rig};
        let rig = VectorRigSpec {
            version: 1,
            elements: vec![VectorRigElement::Path {
                d: "M 10 80 Q 50 10 90 80".into(),
                view_box: Some([0.0, 0.0, 100.0, 100.0]),
                fill: None,
                stroke: Some("accent".into()),
                stroke_width: 3.0,
                line_cap: super::RigLineCap::Round,
                trim_start: RigNumber::Constant(0.0),
                trim_end: RigNumber::Range {
                    from: 0.0,
                    to: 1.0,
                    phase: RigPhase::Intro,
                    easing: super::RigEasing::EaseOut,
                },
                alpha: RigNumber::Constant(1.0),
            }],
        };
        validate_vector_rig(&rig).unwrap();
        let subpaths = super::super::svg_path::flatten_svg_path("M 0 0 L 100 0").unwrap();
        let half = super::super::svg_path::slice_subpaths(&subpaths, 0.25, 0.75);
        assert_eq!(half.len(), 1);
        assert!((half[0][0][0] - 25.0).abs() < 0.01);
        assert!((half[0][1][0] - 75.0).abs() < 0.01);
    }
}
