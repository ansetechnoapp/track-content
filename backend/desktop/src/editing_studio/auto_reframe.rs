use serde::{Deserialize, Serialize};

use std::path::Path;

use super::animation::{AnimationProperty, CompositionKeyframe, KeyframeInterpolation};
use super::composition::{Composition, CompositionAspectRatio, MediaFitMode};
use super::subject_mask::{extract_subject_mask, resolve_asset_disk_path};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SubjectSample {
    pub time_us: i64,
    pub center_x_norm: f32,
    pub confidence: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AutoReframeReport {
    pub ok: bool,
    pub source_composition_id: String,
    pub target_composition_id: String,
    pub created_copy: bool,
    pub aspect_ratio: String,
    pub reframed_clip_count: usize,
    pub keyframe_count: usize,
    pub adjusted_text_count: usize,
    pub composition: Composition,
}

pub fn compute_max_pan_px(
    source_width: u32,
    source_height: u32,
    target_width: u32,
    target_height: u32,
) -> f32 {
    let sw = source_width.max(1) as f32;
    let sh = source_height.max(1) as f32;
    let tw = target_width.max(1) as f32;
    let th = target_height.max(1) as f32;
    let scale = (tw / sw).max(th / sh);
    let scaled_w = sw * scale;
    ((scaled_w - tw) * 0.5).max(0.0)
}

pub fn compute_smoothed_reframe_pan_keyframes(
    clip_id: &str,
    clip_start_us: i64,
    clip_duration_us: i64,
    fps: f64,
    source_width: u32,
    source_height: u32,
    target_width: u32,
    target_height: u32,
    samples: &[SubjectSample],
) -> Vec<CompositionKeyframe> {
    if samples.is_empty() || clip_duration_us <= 0 {
        return Vec::new();
    }
    let max_pan = compute_max_pan_px(source_width, source_height, target_width, target_height);
    if max_pan <= 1.0 {
        return Vec::new();
    }

    let mut sorted = samples.to_vec();
    sorted.sort_by_key(|s| s.time_us);

    let alpha = 0.35_f32;
    let deadzone = 0.04_f32;
    let mut ema_x = sorted[0].center_x_norm.clamp(0.0, 1.0);
    let mut last_emitted_norm = ema_x;
    let mut last_emitted_time = clip_start_us - 1_000_000;
    let mut keyframes = Vec::new();

    for (idx, sample) in sorted.iter().enumerate() {
        let raw_x = sample.center_x_norm.clamp(0.0, 1.0);
        ema_x = alpha * raw_x + (1.0 - alpha) * ema_x;

        let is_first = idx == 0;
        let enough_delta = (ema_x - last_emitted_norm).abs() >= deadzone;
        let enough_time = sample.time_us - last_emitted_time >= 500_000;
        if is_first || (enough_delta && enough_time) {
            let offset_norm = (0.5 - ema_x) * 2.0;
            let pan_px = (offset_norm * max_pan).clamp(-max_pan, max_pan);
            let safe_fps = fps.max(1.0);
            let frame = (((sample.time_us.max(clip_start_us) as f64) / 1_000_000.0) * safe_fps)
                .round()
                .max(0.0) as u32;
            keyframes.push(CompositionKeyframe {
                keyframe_id: format!("kf_reframe_{}_{}", clip_id, keyframes.len() + 1),
                clip_id: clip_id.to_string(),
                property: AnimationProperty::PositionX,
                frame,
                value: pan_px as f64,
                interpolation: KeyframeInterpolation::default(),
            });
            last_emitted_norm = ema_x;
            last_emitted_time = sample.time_us;
        }
    }
    keyframes
}

pub fn sample_clip_subject_for_reframe(
    comp: &Composition,
    clip_id: &str,
    time_us: i64,
    project_dir: Option<&Path>,
) -> Option<SubjectSample> {
    if let Some(v) = comp.video_clips.iter().find(|c| c.clip_id == clip_id)
        && let Some(asset) = comp.assets.iter().find(|a| a.asset_id == v.asset_id)
    {
        let disk_path = resolve_asset_disk_path(asset);
        if Path::new(disk_path).is_file() {
            let src_t = (time_us - v.start_us).max(0) + v.source_in_us;
            if let Ok(mask) = extract_subject_mask(Path::new(disk_path), src_t, project_dir) {
                return Some(SubjectSample {
                    time_us,
                    center_x_norm: mask.subject_center_x,
                    confidence: mask.confidence,
                });
            }
        }
    } else if let Some(im) = comp.image_clips.iter().find(|c| c.clip_id == clip_id)
        && let Some(asset) = comp.assets.iter().find(|a| a.asset_id == im.asset_id)
    {
        let disk_path = resolve_asset_disk_path(asset);
        if Path::new(disk_path).is_file()
            && let Ok(mask) = extract_subject_mask(Path::new(disk_path), 0, project_dir)
        {
            return Some(SubjectSample {
                time_us,
                center_x_norm: mask.subject_center_x,
                confidence: mask.confidence,
            });
        }
    }
    Some(SubjectSample {
        time_us,
        center_x_norm: 0.5,
        confidence: 0.35,
    })
}

pub fn reframe_composition_to_9x16(
    source: &Composition,
    create_copy: bool,
    sample_fn: &dyn Fn(&str, i64) -> Option<SubjectSample>,
) -> Result<AutoReframeReport, String> {
    let source_id = source.composition_id.clone();
    let src_w = source.width;
    let src_h = source.height;
    let mut comp = source.clone();

    if create_copy {
        comp.composition_id = format!("comp_9x16_{}", uuid::Uuid::new_v4().simple());
        comp.name = format!("{} · Shorts 9:16", source.name);
        comp.revision = 1;
    }

    comp.set_aspect_ratio(CompositionAspectRatio::Portrait9x16);
    let target_w = comp.width;
    let target_h = comp.height;
    let fps = (comp.fps_num.max(1) as f64) / (comp.fps_den.max(1) as f64);

    let mut reframed_clip_count = 0usize;
    let mut keyframe_count = 0usize;

    let clip_spans: Vec<(String, i64, i64, bool)> = comp
        .video_clips
        .iter()
        .map(|c| (c.clip_id.clone(), c.start_us, c.duration_us, true))
        .chain(
            comp.image_clips
                .iter()
                .map(|c| (c.clip_id.clone(), c.start_us, c.duration_us, false)),
        )
        .collect();

    for (cid, start_us, dur_us, is_video) in clip_spans {
        comp.visual_fit_modes
            .insert(cid.clone(), MediaFitMode::Cover);
        if is_video {
            comp.video_fit_modes
                .insert(cid.clone(), MediaFitMode::Cover);
        }
        comp.keyframes
            .retain(|k| !(k.clip_id == cid && k.property == AnimationProperty::PositionX));

        let mut samples = Vec::new();
        for i in 0..5 {
            let t = start_us + (dur_us * i) / 4;
            if let Some(s) = sample_fn(&cid, t) {
                samples.push(s);
            }
        }
        let kfs = compute_smoothed_reframe_pan_keyframes(
            &cid, start_us, dur_us, fps, src_w, src_h, target_w, target_h, &samples,
        );
        keyframe_count += kfs.len();
        comp.keyframes.extend(kfs);
        reframed_clip_count += 1;
    }

    let mut adjusted_text_count = 0usize;
    for txt in &mut comp.text_clips {
        txt.y_percent = txt.y_percent.clamp(22.0, 76.0);
        txt.font_size_px = txt.font_size_px.min(58.0);
        adjusted_text_count += 1;
    }

    let target_id = comp.composition_id.clone();
    Ok(AutoReframeReport {
        ok: true,
        source_composition_id: source_id,
        target_composition_id: target_id,
        created_copy: create_copy,
        aspect_ratio: "9:16".to_string(),
        reframed_clip_count,
        keyframe_count,
        adjusted_text_count,
        composition: comp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::composition::{TextAlignment, TextClip, VideoClip};

    #[test]
    fn ema_and_deadzone_filter_micro_jitter() {
        let samples = vec![
            SubjectSample { time_us: 0, center_x_norm: 0.30, confidence: 0.9 },
            SubjectSample { time_us: 600_000, center_x_norm: 0.31, confidence: 0.9 },
            SubjectSample { time_us: 1_200_000, center_x_norm: 0.305, confidence: 0.9 },
        ];
        let kfs = compute_smoothed_reframe_pan_keyframes(
            "v1", 0, 2_000_000, 30.0, 1920, 1080, 1080, 1920, &samples,
        );
        assert_eq!(kfs.len(), 1);
    }

    #[test]
    fn pan_is_clamped_within_max_pan_px() {
        let max_pan = compute_max_pan_px(1920, 1080, 1080, 1920);
        let samples = vec![
            SubjectSample { time_us: 0, center_x_norm: 0.0, confidence: 0.9 },
            SubjectSample { time_us: 1_000_000, center_x_norm: 1.0, confidence: 0.9 },
        ];
        let kfs = compute_smoothed_reframe_pan_keyframes(
            "v1", 0, 2_000_000, 30.0, 1920, 1080, 1080, 1920, &samples,
        );
        assert!(!kfs.is_empty());
        for kf in kfs {
            assert!(kf.value.abs() <= (max_pan + 0.01) as f64);
        }
    }

    #[test]
    fn non_destructive_copy_preserves_source_16x9() {
        let mut src = Composition::blank("proj_1", "Master");
        src.video_clips.push(VideoClip {
            clip_id: "v1".to_string(),
            asset_id: "a1".to_string(),
            track_id: "Video".to_string(),
            start_us: 0,
            duration_us: 2_000_000,
            source_in_us: 0,
        });
        let report = reframe_composition_to_9x16(&src, true, &|_cid, t| {
            Some(SubjectSample { time_us: t, center_x_norm: 0.7, confidence: 0.9 })
        })
        .expect("reframe should succeed");

        assert!(report.created_copy);
        assert_ne!(report.source_composition_id, report.target_composition_id);
        assert_eq!(src.width, 1920);
        assert_eq!(report.composition.width, 1080);
        assert_eq!(report.composition.height, 1920);
    }

    #[test]
    fn text_clips_are_clamped_to_shorts_safe_zone() {
        let mut src = Composition::blank("proj_1", "Master");
        src.text_clips.push(TextClip {
            clip_id: "t1".to_string(),
            track_id: "Texte".to_string(),
            start_us: 0,
            duration_us: 2_000_000,
            text: "Titre".to_string(),
            font_size_px: 96.0,
            color_hex: "#FFFFFF".to_string(),
            x_percent: 50.0,
            y_percent: 92.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        let report = reframe_composition_to_9x16(&src, true, &|_cid, _t| None).unwrap();
        assert_eq!(report.adjusted_text_count, 1);
        let t = &report.composition.text_clips[0];
        assert!((22.0..=76.0).contains(&t.y_percent));
        assert!(t.font_size_px <= 58.0);
    }
}
