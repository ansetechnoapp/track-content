//! Édition par transcription bidirectionnelle avec coupe Ripple (Lot X4 — T17).

use std::collections::HashSet;

use serde::Serialize;
use serde_json::{Value, json};

use super::composition::Composition;
use super::store::StudioStore;
use super::text_audio::TextRole;

const FILLERS: &[&str] = &["euh", "hum", "hmm", "bah", "uh", "um", "er"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TranscriptSegmentView {
    pub clip_id: String,
    pub track_id: String,
    pub start_us: i64,
    pub end_us: i64,
    pub duration_us: i64,
    pub text: String,
    pub is_filler: bool,
    pub matched_fillers: Vec<String>,
}

fn detect_fillers(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|w| !w.is_empty() && FILLERS.contains(&w.as_str()))
        .collect()
}

pub fn list_transcript_segments(comp: &Composition) -> Vec<TranscriptSegmentView> {
    let caption_track_ids: HashSet<&str> = comp
        .tracks
        .iter()
        .filter(|t| t.name == "Légendes Auto" || t.name == "Légendes CapCut")
        .map(|t| t.track_id.as_str())
        .collect();
    let subtitle_clip_ids: HashSet<&str> = comp
        .text_audio
        .treatments
        .iter()
        .filter(|t| t.role == TextRole::Subtitle)
        .map(|t| t.clip_id.as_str())
        .collect();
    let has_explicit = !caption_track_ids.is_empty() || !subtitle_clip_ids.is_empty();

    let mut out: Vec<TranscriptSegmentView> = comp
        .text_clips
        .iter()
        .filter(|c| {
            if !has_explicit {
                true
            } else {
                caption_track_ids.contains(c.track_id.as_str())
                    || subtitle_clip_ids.contains(c.clip_id.as_str())
            }
        })
        .map(|c| {
            let matched = detect_fillers(&c.text);
            TranscriptSegmentView {
                clip_id: c.clip_id.clone(),
                track_id: c.track_id.clone(),
                start_us: c.start_us,
                end_us: c.start_us + c.duration_us,
                duration_us: c.duration_us,
                text: c.text.clone(),
                is_filler: !matched.is_empty(),
                matched_fillers: matched,
            }
        })
        .collect();

    out.sort_by_key(|s| s.start_us);
    out
}

pub fn update_transcript_text_in_comp(
    comp: &mut Composition,
    clip_id: &str,
    new_text: &str,
) -> Result<TranscriptSegmentView, String> {
    let clip = comp
        .text_clips
        .iter_mut()
        .find(|c| c.clip_id == clip_id)
        .ok_or_else(|| format!("Segment transcription introuvable: {clip_id}"))?;
    clip.text = new_text.to_string();

    for passage in &mut comp.text_audio.passages {
        if passage.source_clip_ids.iter().any(|id| id == clip_id)
            || passage.linked_clip_ids.iter().any(|id| id == clip_id)
        {
            passage.text = new_text.to_string();
        }
    }

    let matched = detect_fillers(new_text);
    Ok(TranscriptSegmentView {
        clip_id: clip.clip_id.clone(),
        track_id: clip.track_id.clone(),
        start_us: clip.start_us,
        end_us: clip.start_us + clip.duration_us,
        duration_us: clip.duration_us,
        text: clip.text.clone(),
        is_filler: !matched.is_empty(),
        matched_fillers: matched,
    })
}

pub fn delete_transcript_segment_ripple_in_comp(
    comp: &mut Composition,
    clip_id: &str,
    ripple_audio_video: bool,
) -> Result<Value, String> {
    let idx = comp
        .text_clips
        .iter()
        .position(|c| c.clip_id == clip_id)
        .ok_or_else(|| format!("Segment transcription introuvable: {clip_id}"))?;
    let target = comp.text_clips.remove(idx);
    let cut_start = target.start_us;
    let cut_dur = target.duration_us.max(0);
    let cut_end = cut_start + cut_dur;

    comp.text_audio.treatments.retain(|t| t.clip_id != clip_id);
    comp.text_audio.passages.retain(|p| {
        !p.source_clip_ids.iter().any(|id| id == clip_id)
            && !p.linked_clip_ids.iter().any(|id| id == clip_id)
    });

    let mut shifted_count = 0usize;
    if ripple_audio_video && cut_dur > 0 {
        let locked_tracks: HashSet<String> = comp
            .tracks
            .iter()
            .filter(|t| t.locked)
            .map(|t| t.track_id.clone())
            .collect();

        macro_rules! ripple_vec {
            ($vec:expr, $has_src:expr) => {{
                let mut next = Vec::with_capacity($vec.len());
                for mut c in std::mem::take(&mut $vec) {
                    if locked_tracks.contains(&c.track_id) {
                        next.push(c);
                        continue;
                    }
                    let s = c.start_us;
                    let e = s + c.duration_us;
                    if e <= cut_start {
                        next.push(c);
                    } else if s >= cut_end {
                        c.start_us -= cut_dur;
                        shifted_count += 1;
                        next.push(c);
                    } else if s >= cut_start && e <= cut_end {
                        shifted_count += 1;
                    } else if s < cut_start && e > cut_end {
                        let mut right = c.clone();
                        c.duration_us = cut_start - s;
                        right.clip_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
                        right.start_us = cut_start;
                        right.duration_us = e - cut_end;
                        if $has_src {
                            right.source_in_us += cut_end - s;
                        }
                        shifted_count += 1;
                        next.push(c);
                        next.push(right);
                    } else if s < cut_start {
                        c.duration_us = cut_start - s;
                        shifted_count += 1;
                        next.push(c);
                    } else {
                        if $has_src {
                            c.source_in_us += cut_end - s;
                        }
                        c.start_us = cut_start;
                        c.duration_us = e - cut_end;
                        shifted_count += 1;
                        next.push(c);
                    }
                }
                $vec = next;
            }};
        }

        ripple_vec!(comp.audio_clips, true);
        ripple_vec!(comp.video_clips, true);
        {
            let mut next = Vec::with_capacity(comp.image_clips.len());
            for mut c in std::mem::take(&mut comp.image_clips) {
                if locked_tracks.contains(&c.track_id) { next.push(c); continue; }
                let s = c.start_us;
                let e = s + c.duration_us;
                if e <= cut_start { next.push(c); }
                else if s >= cut_end { c.start_us -= cut_dur; shifted_count += 1; next.push(c); }
                else if s >= cut_start && e <= cut_end { shifted_count += 1; }
                else if s < cut_start && e > cut_end { c.duration_us = (c.duration_us - cut_dur).max(1); shifted_count += 1; next.push(c); }
                else if s < cut_start { c.duration_us = cut_start - s; shifted_count += 1; next.push(c); }
                else { c.start_us = cut_start; c.duration_us = e - cut_end; shifted_count += 1; next.push(c); }
            }
            comp.image_clips = next;
        }
        {
            let mut next = Vec::with_capacity(comp.text_clips.len());
            for mut c in std::mem::take(&mut comp.text_clips) {
                if locked_tracks.contains(&c.track_id) { next.push(c); continue; }
                let s = c.start_us;
                let e = s + c.duration_us;
                if e <= cut_start { next.push(c); }
                else if s >= cut_end { c.start_us -= cut_dur; shifted_count += 1; next.push(c); }
                else if s >= cut_start && e <= cut_end { shifted_count += 1; }
                else if s < cut_start && e > cut_end { c.duration_us = (c.duration_us - cut_dur).max(1); shifted_count += 1; next.push(c); }
                else if s < cut_start { c.duration_us = cut_start - s; shifted_count += 1; next.push(c); }
                else { c.start_us = cut_start; c.duration_us = e - cut_end; shifted_count += 1; next.push(c); }
            }
            comp.text_clips = next;
        }

        for p in &mut comp.text_audio.passages {
            if p.start_us >= cut_end {
                p.start_us -= cut_dur;
                p.end_us = (p.end_us - cut_dur).max(p.start_us);
            }
        }
    }

    Ok(json!({
        "ok": true,
        "deletedClipId": clip_id,
        "cutStartUs": cut_start,
        "cutEndUs": cut_end,
        "rippleApplied": ripple_audio_video,
        "shiftedCount": shifted_count,
    }))
}

pub fn run_transcript_list(project_id: &str, composition_id: Option<&str>) -> Result<Value, String> {
    let store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    let segments = list_transcript_segments(&comp);
    Ok(json!({ "ok": true, "segments": segments }))
}

pub fn run_transcript_update(
    project_id: &str,
    composition_id: Option<&str>,
    clip_id: &str,
    new_text: &str,
) -> Result<Value, String> {
    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let mut comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    let seg = update_transcript_text_in_comp(&mut comp, clip_id, new_text)?;
    let saved = store.save_composition(&comp)?;
    Ok(json!({ "ok": true, "segment": seg, "composition": saved }))
}

pub fn run_transcript_delete_ripple(
    project_id: &str,
    composition_id: Option<&str>,
    clip_id: &str,
    ripple: bool,
) -> Result<Value, String> {
    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let mut comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };
    let mut res = delete_transcript_segment_ripple_in_comp(&mut comp, clip_id, ripple)?;
    let saved = store.save_composition(&comp)?;
    if let Some(obj) = res.as_object_mut() {
        obj.insert("composition".to_string(), serde_json::to_value(saved).unwrap_or(Value::Null));
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::text_presets::{TextPresetKind, build_preset_clip_and_treatment};

    #[test]
    fn list_transcript_detects_fillers() {
        let mut comp = Composition::blank("proj_1", "Demo");
        let (mut c, _) = build_preset_clip_and_treatment("c1".into(), "t1".into(), 0, 1_000_000, TextPresetKind::Subtitle);
        c.text = "Euh bonjour hum".to_string();
        comp.text_clips.push(c);
        let segs = list_transcript_segments(&comp);
        assert_eq!(segs.len(), 1);
        assert!(segs[0].is_filler);
        assert_eq!(segs[0].matched_fillers, vec!["euh", "hum"]);
    }

    #[test]
    fn update_transcript_syncs_clip_and_passage() {
        let mut comp = Composition::blank("proj_1", "Demo");
        let (c, _) = build_preset_clip_and_treatment("c1".into(), "t1".into(), 0, 1_000_000, TextPresetKind::Subtitle);
        comp.text_clips.push(c);
        comp.text_audio.passages.push(serde_json::from_value(json!({
            "passage_id": "p1", "text": "Old", "start_us": 0, "end_us": 1000000,
            "timing_source": "imported", "source_clip_ids": ["c1"]
        })).unwrap());
        let seg = update_transcript_text_in_comp(&mut comp, "c1", "Nouveau texte").expect("upd");
        assert_eq!(seg.text, "Nouveau texte");
        assert_eq!(comp.text_audio.passages[0].text, "Nouveau texte");
    }

    #[test]
    fn delete_ripple_splits_overlapping_audio_and_shifts_downstream() {
        let mut comp = Composition::blank("proj_1", "Demo");
        let (c, _) = build_preset_clip_and_treatment("c1".into(), "t1".into(), 2_000_000, 1_000_000, TextPresetKind::Subtitle);
        comp.text_clips.push(c);
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "a1", "track_id": "ta", "asset_id": "as1",
            "kind": "voiceover", "start_us": 0, "duration_us": 5_000_000, "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());
        comp.image_clips.push(serde_json::from_value(json!({
            "clip_id": "im1", "track_id": "ti", "asset_id": "img1",
            "start_us": 0, "duration_us": 5_000_000
        })).unwrap());
        comp.text_audio.passages.push(serde_json::from_value(json!({
            "passage_id": "p2", "text": "Aval", "start_us": 4_000_000, "end_us": 5_000_000,
            "timing_source": "imported", "source_clip_ids": ["c2"]
        })).unwrap());
        let res = delete_transcript_segment_ripple_in_comp(&mut comp, "c1", true).expect("ripple");
        assert_eq!(res["rippleApplied"], true);
        assert_eq!(comp.audio_clips.len(), 2);
        assert_eq!(comp.audio_clips[0].duration_us, 2_000_000);
        assert_eq!(comp.audio_clips[1].start_us, 2_000_000);
        assert_eq!(comp.audio_clips[1].duration_us, 2_000_000);
        assert_eq!(comp.audio_clips[1].source_in_us, 3_000_000);
        assert_eq!(comp.image_clips[0].duration_us, 4_000_000);
        assert_eq!(comp.text_audio.passages[0].start_us, 3_000_000);
        assert_eq!(comp.text_audio.passages[0].end_us, 4_000_000);
    }
}
