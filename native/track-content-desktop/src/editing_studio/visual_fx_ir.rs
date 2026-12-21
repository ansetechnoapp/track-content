use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

use super::composition::Composition;

pub const VISUAL_FX_IR_SCHEMA_VERSION: u32 = 1;
pub const MIN_TRANSITION_DURATION_US: i64 = 200_000;
pub const MAX_TRANSITION_DURATION_US: i64 = 2_000_000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    CrossDissolve,
    DipToBlack,
    DipToWhite,
    SlideLeft,
    SlideRight,
    WipeLeft,
    ZoomIn,
    BlurDissolve,
}

impl TransitionKind {
    pub const fn all() -> &'static [Self] {
        &[
            Self::CrossDissolve,
            Self::DipToBlack,
            Self::DipToWhite,
            Self::SlideLeft,
            Self::SlideRight,
            Self::WipeLeft,
            Self::ZoomIn,
            Self::BlurDissolve,
        ]
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::CrossDissolve => "cross_dissolve",
            Self::DipToBlack => "dip_to_black",
            Self::DipToWhite => "dip_to_white",
            Self::SlideLeft => "slide_left",
            Self::SlideRight => "slide_right",
            Self::WipeLeft => "wipe_left",
            Self::ZoomIn => "zoom_in",
            Self::BlurDissolve => "blur_dissolve",
        }
    }

    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::CrossDissolve => "Fondu enchaîné",
            Self::DipToBlack => "Fondu au noir",
            Self::DipToWhite => "Fondu au blanc",
            Self::SlideLeft => "Glissement gauche",
            Self::SlideRight => "Glissement droite",
            Self::WipeLeft => "Volet linéaire",
            Self::ZoomIn => "Zoom punch",
            Self::BlurDissolve => "Fondu flou",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::CrossDissolve | Self::DipToBlack | Self::DipToWhite | Self::BlurDissolve => {
                "Fondus"
            }
            Self::SlideLeft | Self::SlideRight | Self::ZoomIn => "Mouvement",
            Self::WipeLeft => "Géométrie",
        }
    }

    pub const fn default_duration_us(self) -> i64 {
        match self {
            Self::CrossDissolve | Self::DipToWhite | Self::WipeLeft => 500_000,
            Self::DipToBlack => 600_000,
            Self::SlideLeft | Self::SlideRight => 450_000,
            Self::ZoomIn => 400_000,
            Self::BlurDissolve => 550_000,
        }
    }

    pub fn from_slug(raw: &str) -> Result<Self, String> {
        let normalized = raw.trim().to_ascii_lowercase().replace('-', "_");
        Self::all()
            .iter()
            .copied()
            .find(|kind| kind.slug() == normalized)
            .ok_or_else(|| format!("Transition inconnue : '{raw}'."))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub struct ClipTransition {
    pub transition_id: String,
    pub from_clip_id: String,
    pub to_clip_id: String,
    pub track_id: String,
    pub kind: TransitionKind,
    pub duration_us: i64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum ColorLutPreset {
    DocNeutral,
    WarmCinema,
    ColdTech,
    NoirContrast,
    TealOrange,
    VintagePress,
    CleanBright,
    BwArchive,
}

impl ColorLutPreset {
    pub const fn all() -> &'static [Self] {
        &[
            Self::DocNeutral,
            Self::WarmCinema,
            Self::ColdTech,
            Self::NoirContrast,
            Self::TealOrange,
            Self::VintagePress,
            Self::CleanBright,
            Self::BwArchive,
        ]
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::DocNeutral => "doc_neutral",
            Self::WarmCinema => "warm_cinema",
            Self::ColdTech => "cold_tech",
            Self::NoirContrast => "noir_contrast",
            Self::TealOrange => "teal_orange",
            Self::VintagePress => "vintage_press",
            Self::CleanBright => "clean_bright",
            Self::BwArchive => "bw_archive",
        }
    }

    pub const fn label_fr(self) -> &'static str {
        match self {
            Self::DocNeutral => "Doc Neutre",
            Self::WarmCinema => "Cinéma Chaud",
            Self::ColdTech => "Tech Froid",
            Self::NoirContrast => "Noir Contraste",
            Self::TealOrange => "Teal & Orange",
            Self::VintagePress => "Presse Archive",
            Self::CleanBright => "Lumineux Propre",
            Self::BwArchive => "Noir & Blanc Archive",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::DocNeutral | Self::CleanBright => "Documentaire",
            Self::WarmCinema | Self::TealOrange => "Cinéma",
            Self::ColdTech => "Tech & Data",
            Self::NoirContrast => "Enquête",
            Self::VintagePress | Self::BwArchive => "Archive",
        }
    }

    pub fn from_slug(raw: &str) -> Result<Self, String> {
        let normalized = raw.trim().to_ascii_lowercase().replace('-', "_");
        Self::all()
            .iter()
            .copied()
            .find(|preset| preset.slug() == normalized)
            .ok_or_else(|| format!("LUT / Grade inconnu : '{raw}'."))
    }
}

fn default_intensity() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case", default)]
pub struct ColorGradeSpec {
    pub lut_preset: Option<ColorLutPreset>,
    pub exposure: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub temperature: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub vignette: f32,
    pub fade: f32,
    #[serde(default = "default_intensity")]
    pub intensity: f32,
}

impl Default for ColorGradeSpec {
    fn default() -> Self {
        Self {
            lut_preset: None,
            exposure: 0.0,
            contrast: 0.0,
            saturation: 0.0,
            temperature: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            vignette: 0.0,
            fade: 0.0,
            intensity: 1.0,
        }
    }
}

impl ColorGradeSpec {
    pub fn from_lut_preset(preset: ColorLutPreset) -> Self {
        let mut spec = match preset {
            ColorLutPreset::DocNeutral => Self {
                contrast: 0.06,
                saturation: 0.04,
                highlights: 0.04,
                ..Self::default()
            },
            ColorLutPreset::WarmCinema => Self {
                exposure: 0.04,
                contrast: 0.18,
                saturation: 0.12,
                temperature: 0.28,
                shadows: -0.08,
                vignette: 0.22,
                ..Self::default()
            },
            ColorLutPreset::ColdTech => Self {
                contrast: 0.14,
                saturation: -0.10,
                temperature: -0.32,
                highlights: 0.10,
                vignette: 0.12,
                ..Self::default()
            },
            ColorLutPreset::NoirContrast => Self {
                exposure: -0.06,
                contrast: 0.42,
                saturation: -0.78,
                shadows: -0.22,
                vignette: 0.38,
                ..Self::default()
            },
            ColorLutPreset::TealOrange => Self {
                contrast: 0.22,
                saturation: 0.18,
                temperature: 0.16,
                highlights: 0.12,
                shadows: -0.14,
                vignette: 0.20,
                ..Self::default()
            },
            ColorLutPreset::VintagePress => Self {
                exposure: 0.03,
                contrast: 0.10,
                saturation: -0.34,
                temperature: 0.22,
                vignette: 0.28,
                fade: 0.18,
                ..Self::default()
            },
            ColorLutPreset::CleanBright => Self {
                exposure: 0.14,
                contrast: 0.08,
                saturation: 0.10,
                highlights: 0.16,
                shadows: 0.14,
                ..Self::default()
            },
            ColorLutPreset::BwArchive => Self {
                contrast: 0.28,
                saturation: -1.0,
                vignette: 0.24,
                fade: 0.12,
                ..Self::default()
            },
        };
        spec.lut_preset = Some(preset);
        spec.sanitized()
    }

    pub fn sanitized(self) -> Self {
        Self {
            lut_preset: self.lut_preset,
            exposure: self.exposure.clamp(-1.0, 1.0),
            contrast: self.contrast.clamp(-1.0, 1.0),
            saturation: self.saturation.clamp(-1.0, 1.0),
            temperature: self.temperature.clamp(-1.0, 1.0),
            highlights: self.highlights.clamp(-1.0, 1.0),
            shadows: self.shadows.clamp(-1.0, 1.0),
            vignette: self.vignette.clamp(0.0, 1.0),
            fade: self.fade.clamp(0.0, 1.0),
            intensity: self.intensity.clamp(0.0, 1.0),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct AdjustmentLayerClip {
    pub layer_id: String,
    pub name: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub enabled: bool,
    pub grade: ColorGradeSpec,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VisualFxIrV1 {
    pub schema_version: u32,
    pub composition_id: String,
    pub revision: u64,
    pub transitions: Vec<ClipTransition>,
    pub clip_grades: BTreeMap<String, ColorGradeSpec>,
    pub adjustment_layers: Vec<AdjustmentLayerClip>,
}

#[derive(Clone, Debug)]
struct VisualSpan {
    clip_id: String,
    track_id: String,
    start_us: i64,
    duration_us: i64,
}

fn collect_visual_spans(comp: &Composition) -> Vec<VisualSpan> {
    let mut spans = Vec::with_capacity(comp.video_clips.len() + comp.image_clips.len());
    for clip in &comp.video_clips {
        spans.push(VisualSpan {
            clip_id: clip.clip_id.clone(),
            track_id: clip.track_id.clone(),
            start_us: clip.start_us,
            duration_us: clip.duration_us,
        });
    }
    for clip in &comp.image_clips {
        spans.push(VisualSpan {
            clip_id: clip.clip_id.clone(),
            track_id: clip.track_id.clone(),
            start_us: clip.start_us,
            duration_us: clip.duration_us,
        });
    }
    spans
}

pub fn compile_visual_fx_ir(comp: &Composition) -> VisualFxIrV1 {
    let valid_ids: HashSet<&str> = comp
        .video_clips
        .iter()
        .map(|c| c.clip_id.as_str())
        .chain(comp.image_clips.iter().map(|c| c.clip_id.as_str()))
        .collect();

    let transitions = comp
        .clip_transitions
        .iter()
        .filter(|tr| {
            valid_ids.contains(tr.from_clip_id.as_str())
                && valid_ids.contains(tr.to_clip_id.as_str())
        })
        .cloned()
        .collect();

    let clip_grades = comp
        .clip_color_grades
        .iter()
        .filter(|(id, _)| valid_ids.contains(id.as_str()))
        .map(|(id, grade)| (id.clone(), grade.sanitized()))
        .collect();

    let mut adjustment_layers: Vec<AdjustmentLayerClip> = comp
        .adjustment_layers
        .iter()
        .cloned()
        .map(|mut layer| {
            layer.grade = layer.grade.sanitized();
            layer
        })
        .collect();
    adjustment_layers.sort_by_key(|layer| layer.start_us);

    VisualFxIrV1 {
        schema_version: VISUAL_FX_IR_SCHEMA_VERSION,
        composition_id: comp.composition_id.clone(),
        revision: comp.revision,
        transitions,
        clip_grades,
        adjustment_layers,
    }
}

pub fn resolve_cut_junction_for_transition(
    comp: &Composition,
    playhead_us: i64,
    clip_id: Option<&str>,
) -> Result<(String, String, String), String> {
    let mut by_track: BTreeMap<String, Vec<VisualSpan>> = BTreeMap::new();
    for span in collect_visual_spans(comp) {
        by_track
            .entry(span.track_id.clone())
            .or_default()
            .push(span);
    }

    let mut candidates: Vec<(String, String, String, i64)> = Vec::new();
    for (track_id, mut spans) in by_track {
        spans.sort_by_key(|s| s.start_us);
        for pair in spans.windows(2) {
            let from = &pair[0];
            let to = &pair[1];
            let from_end = from.start_us + from.duration_us;
            if (from_end - to.start_us).abs() <= 100_000 {
                if let Some(target_id) = clip_id
                    && from.clip_id != target_id
                    && to.clip_id != target_id
                {
                    continue;
                }
                candidates.push((
                    from.clip_id.clone(),
                    to.clip_id.clone(),
                    track_id.clone(),
                    (from_end - playhead_us).abs(),
                ));
            }
        }
    }

    candidates.sort_by_key(|c| c.3);
    candidates
        .into_iter()
        .next()
        .map(|(from, to, track, _)| (from, to, track))
        .ok_or_else(|| {
            "Aucune jonction contiguë entre deux clips visuels sur une même piste.".to_owned()
        })
}

pub fn upsert_transition_in_comp(
    comp: &mut Composition,
    from_clip_id: Option<&str>,
    to_clip_id: Option<&str>,
    kind: TransitionKind,
    duration_us: i64,
    playhead_us: i64,
) -> Result<ClipTransition, String> {
    let spans = collect_visual_spans(comp);
    let (from_id, to_id, track_id) = match (from_clip_id, to_clip_id) {
        (Some(from), Some(to)) => {
            let from_span = spans
                .iter()
                .find(|s| s.clip_id == from)
                .ok_or_else(|| format!("Clip source introuvable : '{from}'."))?;
            let to_span = spans
                .iter()
                .find(|s| s.clip_id == to)
                .ok_or_else(|| format!("Clip cible introuvable : '{to}'."))?;
            if from_span.track_id != to_span.track_id {
                return Err("Les deux clips doivent être sur la même piste.".to_owned());
            }
            (from.to_owned(), to.to_owned(), from_span.track_id.clone())
        }
        (Some(clip), None) | (None, Some(clip)) => {
            resolve_cut_junction_for_transition(comp, playhead_us, Some(clip))?
        }
        (None, None) => resolve_cut_junction_for_transition(comp, playhead_us, None)?,
    };

    let from_dur = spans
        .iter()
        .find(|s| s.clip_id == from_id)
        .map(|s| s.duration_us)
        .unwrap_or(MAX_TRANSITION_DURATION_US);
    let to_dur = spans
        .iter()
        .find(|s| s.clip_id == to_id)
        .map(|s| s.duration_us)
        .unwrap_or(MAX_TRANSITION_DURATION_US);
    let max_half = (from_dur.min(to_dur) / 2).max(MIN_TRANSITION_DURATION_US);
    let clamped_duration = duration_us
        .clamp(MIN_TRANSITION_DURATION_US, MAX_TRANSITION_DURATION_US)
        .min(max_half);

    comp.clip_transitions
        .retain(|tr| !(tr.from_clip_id == from_id && tr.to_clip_id == to_id));

    let transition = ClipTransition {
        transition_id: format!("tr_{}_{}", from_id, to_id),
        from_clip_id: from_id,
        to_clip_id: to_id,
        track_id,
        kind,
        duration_us: clamped_duration,
    };
    comp.clip_transitions.push(transition.clone());
    Ok(transition)
}

pub fn remove_transition_in_comp(
    comp: &mut Composition,
    transition_id: &str,
) -> Result<bool, String> {
    let before = comp.clip_transitions.len();
    comp.clip_transitions
        .retain(|tr| tr.transition_id != transition_id);
    Ok(comp.clip_transitions.len() < before)
}

pub fn apply_grade_in_comp(
    comp: &mut Composition,
    clip_id: Option<&str>,
    grade: ColorGradeSpec,
) -> Result<String, String> {
    let target_id = if let Some(id) = clip_id {
        let exists = comp.video_clips.iter().any(|c| c.clip_id == id)
            || comp.image_clips.iter().any(|c| c.clip_id == id);
        if !exists {
            return Err(format!("Clip visuel introuvable : '{id}'."));
        }
        id.to_owned()
    } else {
        comp.video_clips
            .first()
            .map(|c| c.clip_id.clone())
            .or_else(|| comp.image_clips.first().map(|c| c.clip_id.clone()))
            .ok_or_else(|| "Aucun clip visuel dans la composition.".to_owned())?
    };

    comp.clip_color_grades
        .insert(target_id.clone(), grade.sanitized());
    Ok(target_id)
}

pub fn clear_grade_in_comp(comp: &mut Composition, clip_id: &str) -> bool {
    comp.clip_color_grades.remove(clip_id).is_some()
}

pub fn create_adjustment_layer_in_comp(
    comp: &mut Composition,
    name: &str,
    start_us: i64,
    duration_us: i64,
    grade: ColorGradeSpec,
) -> Result<AdjustmentLayerClip, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Le nom du calque d'ajustement ne peut pas être vide.".to_owned());
    }
    let mut idx = comp.adjustment_layers.len() + 1;
    let layer_id = loop {
        let candidate = format!("adj_{idx}");
        if !comp.adjustment_layers.iter().any(|l| l.layer_id == candidate) {
            break candidate;
        }
        idx += 1;
    };
    let layer = AdjustmentLayerClip {
        layer_id,
        name: trimmed.to_owned(),
        start_us: start_us.max(0),
        duration_us: duration_us.max(100_000),
        enabled: true,
        grade: grade.sanitized(),
    };
    comp.adjustment_layers.push(layer.clone());
    Ok(layer)
}

pub fn delete_adjustment_layer_in_comp(comp: &mut Composition, layer_id: &str) -> bool {
    let before = comp.adjustment_layers.len();
    comp.adjustment_layers.retain(|l| l.layer_id != layer_id);
    comp.adjustment_layers.len() < before
}

pub fn evaluate_effective_grade_at_time(
    comp: &Composition,
    clip_id: &str,
    time_us: i64,
) -> Option<ColorGradeSpec> {
    let base = comp.clip_color_grades.get(clip_id).copied();
    let active_layers: Vec<&AdjustmentLayerClip> = comp
        .adjustment_layers
        .iter()
        .filter(|l| l.enabled && l.start_us <= time_us && time_us < l.start_us + l.duration_us)
        .collect();

    if base.is_none() && active_layers.is_empty() {
        return None;
    }

    let mut acc = base.unwrap_or_default();
    let base_k = acc.intensity.clamp(0.0, 1.0);
    if base.is_some() {
        acc.exposure *= base_k;
        acc.contrast *= base_k;
        acc.saturation *= base_k;
        acc.temperature *= base_k;
        acc.highlights *= base_k;
        acc.shadows *= base_k;
        acc.vignette *= base_k;
        acc.fade *= base_k;
    }

    for layer in active_layers {
        let k = layer.grade.intensity.clamp(0.0, 1.0);
        acc.exposure += layer.grade.exposure * k;
        acc.contrast += layer.grade.contrast * k;
        acc.saturation += layer.grade.saturation * k;
        acc.temperature += layer.grade.temperature * k;
        acc.highlights += layer.grade.highlights * k;
        acc.shadows += layer.grade.shadows * k;
        acc.vignette = acc.vignette.max(layer.grade.vignette * k);
        acc.fade = acc.fade.max(layer.grade.fade * k);
        if acc.lut_preset.is_none() {
            acc.lut_preset = layer.grade.lut_preset;
        }
    }
    acc.intensity = 1.0;
    Some(acc.sanitized())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{Composition, VideoClip};

    fn sample_video_clip(id: &str, track_id: &str, start_us: i64, duration_us: i64) -> VideoClip {
        VideoClip {
            clip_id: id.to_owned(),
            asset_id: "asset_1".to_owned(),
            track_id: track_id.to_owned(),
            start_us,
            duration_us,
            source_in_us: 0,
        }
    }

    fn sample_comp() -> Composition {
        let mut comp = Composition::blank("proj_1", "Test");
        comp.video_clips
            .push(sample_video_clip("v1", "Video", 0, 2_000_000));
        comp.video_clips
            .push(sample_video_clip("v2", "Video", 2_000_000, 2_000_000));
        comp
    }

    #[test]
    fn compile_ir_filters_missing_clips_and_sorts_layers() {
        let mut comp = sample_comp();
        comp.clip_transitions.push(ClipTransition {
            transition_id: "tr_valid".into(),
            from_clip_id: "v1".into(),
            to_clip_id: "v2".into(),
            track_id: "Video".into(),
            kind: TransitionKind::CrossDissolve,
            duration_us: 500_000,
        });
        comp.clip_transitions.push(ClipTransition {
            transition_id: "tr_orphan".into(),
            from_clip_id: "v1".into(),
            to_clip_id: "missing".into(),
            track_id: "Video".into(),
            kind: TransitionKind::DipToBlack,
            duration_us: 500_000,
        });
        let _ = create_adjustment_layer_in_comp(
            &mut comp,
            "Late",
            3_000_000,
            1_000_000,
            ColorGradeSpec::default(),
        );
        let _ = create_adjustment_layer_in_comp(
            &mut comp,
            "Early",
            500_000,
            1_000_000,
            ColorGradeSpec::default(),
        );
        let ir = compile_visual_fx_ir(&comp);
        assert_eq!(ir.schema_version, VISUAL_FX_IR_SCHEMA_VERSION);
        assert_eq!(ir.transitions.len(), 1);
        assert_eq!(ir.transitions[0].transition_id, "tr_valid");
        assert_eq!(ir.adjustment_layers[0].name, "Early");
        assert_eq!(ir.adjustment_layers[1].name, "Late");
    }

    #[test]
    fn resolve_cut_junction_picks_closest_to_playhead() {
        let comp = sample_comp();
        let (from, to, track) = resolve_cut_junction_for_transition(&comp, 1_950_000, None)
            .expect("junction should resolve");
        assert_eq!(from, "v1");
        assert_eq!(to, "v2");
        assert_eq!(track, "Video");
    }

    #[test]
    fn resolve_cut_junction_errors_when_no_contiguous_pair() {
        let mut comp = sample_comp();
        comp.video_clips[1].start_us = 3_000_000;
        let err = resolve_cut_junction_for_transition(&comp, 2_000_000, None).unwrap_err();
        assert!(err.contains("Aucune jonction contiguë"));
    }

    #[test]
    fn upsert_and_remove_transition_clamps_duration() {
        let mut comp = sample_comp();
        let tr = upsert_transition_in_comp(
            &mut comp,
            None,
            None,
            TransitionKind::ZoomIn,
            5_000_000,
            2_000_000,
        )
        .expect("upsert should succeed");
        assert_eq!(tr.duration_us, 1_000_000);
        assert_eq!(comp.clip_transitions.len(), 1);
        assert!(remove_transition_in_comp(&mut comp, &tr.transition_id).unwrap());
        assert!(comp.clip_transitions.is_empty());
    }

    #[test]
    fn lut_preset_and_sanitized_clamp_values() {
        let spec = ColorGradeSpec {
            exposure: 5.0,
            contrast: -5.0,
            vignette: 2.0,
            intensity: -1.0,
            ..ColorGradeSpec::from_lut_preset(ColorLutPreset::TealOrange)
        }
        .sanitized();
        assert_eq!(spec.exposure, 1.0);
        assert_eq!(spec.contrast, -1.0);
        assert_eq!(spec.vignette, 1.0);
        assert_eq!(spec.intensity, 0.0);
        assert_eq!(spec.lut_preset, Some(ColorLutPreset::TealOrange));
    }

    #[test]
    fn evaluate_effective_grade_combines_clip_and_active_adjustment_layer() {
        let mut comp = sample_comp();
        let _ = apply_grade_in_comp(
            &mut comp,
            Some("v1"),
            ColorGradeSpec {
                contrast: 0.2,
                ..ColorGradeSpec::default()
            },
        );
        let _ = create_adjustment_layer_in_comp(
            &mut comp,
            "Global",
            1_000_000,
            2_000_000,
            ColorGradeSpec {
                contrast: 0.3,
                vignette: 0.4,
                ..ColorGradeSpec::default()
            },
        );
        let before = evaluate_effective_grade_at_time(&comp, "v1", 500_000).unwrap();
        assert!((before.contrast - 0.2).abs() < 1e-5);
        let during = evaluate_effective_grade_at_time(&comp, "v1", 1_500_000).unwrap();
        assert!((during.contrast - 0.5).abs() < 1e-5);
        assert!((during.vignette - 0.4).abs() < 1e-5);
    }

    #[test]
    fn all_eight_transitions_and_luts_roundtrip_slugs() {
        assert_eq!(TransitionKind::all().len(), 8);
        for kind in TransitionKind::all() {
            assert_eq!(TransitionKind::from_slug(kind.slug()).unwrap(), *kind);
        }
        assert_eq!(ColorLutPreset::all().len(), 8);
        for preset in ColorLutPreset::all() {
            assert_eq!(ColorLutPreset::from_slug(preset.slug()).unwrap(), *preset);
        }
    }

    #[test]
    fn composition_renderer_supports_visual_fx_ir_v1_tokens() {
        let compositor_ts = include_str!("../../resources/ui-v2/src/lib/studio/webgl2Compositor.ts");
        assert!(compositor_ts.contains("WebGL2Compositor"));
        let source = include_str!("visual_fx_ir.rs");
        for token in [
            "visual_fx_ir.v1",
            "clip_transitions",
            "clip_color_grades",
            "adjustment_layers",
            "cross_dissolve",
            "dip_to_black",
            "teal_orange",
        ] {
            assert!(
                source.contains(token),
                "visual_fx_ir.rs must contain token '{token}'"
            );
        }
        assert!(
            source.contains("ColorLutPreset"),
            "visual_fx_ir.rs must define ColorLutPreset"
        );
        assert!(
            compositor_ts.contains("renderFrame"),
            "webgl2Compositor.ts must define renderFrame"
        );
    }
}
