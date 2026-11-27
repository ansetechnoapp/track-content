use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};

use serde_json::Value;

use super::super::composition_bake::{BakeJob, BakeVocabulary};
use crate::editing_studio::Composition;

const MOTION_ENGINE_VERSION: &str = "track-content-motion-cache-v6";

static MOTION_VOCABULARY: BakeVocabulary = BakeVocabulary {
    noun: "motion",
    store: "cache motion",
};

/// A content-addressed motion bake; the shared runner machinery lives in `composition_bake`.
#[derive(Clone)]
pub(crate) struct MotionCacheEntry {
    job: BakeJob,
}

pub(crate) enum MotionCacheEvent {
    Prepared(MotionCacheEntry),
    Progress(String),
    Finished(Result<(), String>),
}

impl MotionCacheEntry {
    pub(crate) fn for_composition(
        composition: &Composition,
        _edit_revision: u64,
        solo_track_id: Option<&str>,
        cancel: &AtomicBool,
    ) -> Result<Option<Self>, String> {
        if cancel.load(Ordering::Acquire) {
            return Err("Rendu motion annulé.".to_owned());
        }
        let (normalized, manifest_bytes) =
            native_overlay_cache_manifest(composition, solo_track_id)?;
        if normalized.text_audio.motion_elements.is_empty() {
            return Ok(None);
        }
        let Some((motion_start_us, motion_end_us)) = useful_motion_range(&normalized)? else {
            return Ok(None);
        };
        let (render_start_us, render_end_us) = align_range_to_frames(
            motion_start_us,
            motion_end_us,
            normalized.fps_num,
            normalized.fps_den,
        )?;
        let job = BakeJob::prepare(
            &normalized,
            manifest_bytes,
            render_start_us,
            render_end_us,
            "motion",
            MOTION_ENGINE_VERSION,
            &MOTION_VOCABULARY,
            cancel,
        )?;
        Ok(Some(Self { job }))
    }

    pub(crate) fn key(&self) -> &str {
        self.job.key()
    }

    pub(crate) fn output_path(&self) -> &std::path::Path {
        self.job.output_path()
    }

    pub(crate) fn render_range(&self) -> (i64, i64) {
        self.job.render_range()
    }

    pub(crate) fn start_for_composition(
        composition: Composition,
        edit_revision: u64,
        solo_track_id: Option<String>,
    ) -> Result<(mpsc::Receiver<MotionCacheEvent>, Arc<AtomicBool>), String> {
        let (sender, receiver) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        thread::Builder::new()
            .name("studio-motion-cache-prepare".into())
            .spawn(move || {
                let result = if worker_cancel.load(Ordering::Acquire) {
                    Err("Rendu motion annulé.".to_owned())
                } else {
                    match Self::for_composition(
                        &composition,
                        edit_revision,
                        solo_track_id.as_deref(),
                        &worker_cancel,
                    ) {
                        Ok(Some(entry)) => {
                            if worker_cancel.load(Ordering::Acquire) {
                                return;
                            }
                            let _ = sender.send(MotionCacheEvent::Prepared(entry.clone()));
                            entry.job.run(
                                &mut |message| {
                                    let _ = sender.send(MotionCacheEvent::Progress(message));
                                },
                                &worker_cancel,
                            )
                        }
                        Ok(None) => Ok(()),
                        Err(error) => Err(error),
                    }
                };
                let _ = sender.send(MotionCacheEvent::Finished(result));
            })
            .map_err(|error| format!("Impossible de démarrer le cache motion : {error}"))?;
        Ok((receiver, cancel))
    }
}

fn native_overlay_cache_manifest(
    composition: &Composition,
    solo_track_id: Option<&str>,
) -> Result<(Composition, Vec<u8>), String> {
    let mut normalized = composition.clone();
    if let Some(solo_track_id) = solo_track_id {
        for track in &mut normalized.tracks {
            track.visible &= track.track_id == solo_track_id;
            track.muted |= track.track_id != solo_track_id;
        }
    }

    let native_clip_ids = normalized
        .text_clips
        .iter()
        .map(|clip| clip.clip_id.clone())
        .chain(
            normalized
                .graphic_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .chain(
            normalized
                .quiz_clips
                .iter()
                .map(|clip| clip.clip_id.clone()),
        )
        .collect::<HashSet<_>>();
    let used_asset_ids = normalized
        .video_clips
        .iter()
        .map(|clip| clip.asset_id.as_str())
        .chain(
            normalized
                .image_clips
                .iter()
                .map(|clip| clip.asset_id.as_str()),
        )
        .chain(
            normalized
                .audio_clips
                .iter()
                .map(|clip| clip.asset_id.as_str()),
        )
        .collect::<HashSet<_>>();
    normalized
        .assets
        .retain(|asset| used_asset_ids.contains(asset.asset_id.as_str()));

    // The MP4 cache contains only media and creative motion. Native text and Quiz
    // timing/track identities remain so motion anchors can still resolve, while
    // their editable presentation cannot invalidate or leak into the cache.
    normalized.revision = 0;
    normalized.name = "Motion cache".to_owned();
    normalized.created_at_ms = 0;
    normalized.updated_at_ms = 0;
    normalized.timeline_markers.clear();
    normalized.sequences.clear();
    normalized.linked_clip_groups.clear();
    normalized.template_instances.clear();
    normalized.teaser_recipes.clear();
    normalized
        .video_fit_modes
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .visual_fit_modes
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .canvas_background_modes
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .canvas_background_colors
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .clip_visual_variations
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .clip_effects
        .retain(|clip_id, _| !native_clip_ids.contains(clip_id));
    normalized
        .keyframes
        .retain(|keyframe| !native_clip_ids.contains(&keyframe.clip_id));
    for clip in &mut normalized.text_clips {
        clip.text.clear();
        clip.font_size_px = 1.0;
        clip.color_hex = "#ffffff".to_owned();
        clip.alignment = crate::editing_studio::TextAlignment::Center;
        clip.bold = false;
        clip.box_style = None;
    }
    for clip in &mut normalized.graphic_clips {
        clip.label.clear();
        clip.color_hex = "#ffffff".to_owned();
        clip.x_percent = 50.0;
        clip.y_percent = 50.0;
        clip.box_style = crate::editing_studio::TextClipBoxStyle::default();
    }
    for clip in &mut normalized.quiz_clips {
        let duration = (clip.duration_us / 1_000_000).clamp(5, 15) as u32;
        clip.draft = crate::quiz_video::Draft::for_country("ghana");
        clip.draft.duration_seconds = duration;
        clip.draft.updated_at.clear();
        clip.background_color = "#0b2030".to_owned();
        clip.accent_color = "#65e6cf".to_owned();
        clip.secondary_color = "#ffd166".to_owned();
        clip.clue_asset_id = None;
        clip.cta_text = "".to_owned();
        clip.customized = false;
    }

    let mut manifest: Value = serde_json::to_value(&normalized)
        .map_err(|error| format!("Impossible de préparer le manifeste motion : {error}"))?;
    sanitize_native_overlay_text_audio(&mut manifest, &native_clip_ids);
    manifest["native_overlays_rendered_natively"] = Value::Bool(true);
    let manifest_bytes = serde_json::to_vec(&manifest)
        .map_err(|error| format!("Impossible de préparer le manifeste motion : {error}"))?;
    Ok((normalized, manifest_bytes))
}

fn sanitize_native_overlay_text_audio(manifest: &mut Value, native_clip_ids: &HashSet<String>) {
    let Some(text_audio) = manifest
        .get_mut("text_audio")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    for key in ["treatments", "decorations", "animations"] {
        if let Some(entries) = text_audio.get_mut(key).and_then(Value::as_array_mut) {
            entries.retain(|entry| {
                entry
                    .get("clip_id")
                    .and_then(Value::as_str)
                    .is_none_or(|clip_id| !native_clip_ids.contains(clip_id))
            });
        }
    }
    for key in [
        "script",
        "script_revision",
        "script_timeline_sync",
        "passage_source_track_id",
        "reviews",
    ] {
        text_audio.remove(key);
    }
    if let Some(passages) = text_audio.get_mut("passages").and_then(Value::as_array_mut) {
        for passage in passages {
            let Some(passage) = passage.as_object_mut() else {
                continue;
            };
            for key in [
                "text",
                "script_start_char",
                "script_end_char",
                "timing_source",
                "intent",
                "accents",
                "placement_notes",
                "review_state",
                "source_outdated",
                "timeline_outdated",
                "timeline_changed_clip_ids",
            ] {
                passage.remove(key);
            }
            if let Some(tokens) = passage.get_mut("tokens").and_then(Value::as_array_mut) {
                for token in tokens {
                    if let Some(token) = token.as_object_mut() {
                        token.remove("text");
                        token.remove("timing_source");
                    }
                }
            }
        }
    }
}

fn useful_motion_range(composition: &Composition) -> Result<Option<(i64, i64)>, String> {
    use crate::editing_studio::MotionAnchorKind;

    let mut ranges = Vec::new();
    for element in &composition.text_audio.motion_elements {
        let anchor = &element.anchor;
        let (mut start_us, mut end_us) = match anchor.kind {
            MotionAnchorKind::Clip => {
                let clip_id = anchor.clip_id.as_deref().ok_or_else(|| {
                    format!(
                        "L’ancrage de « {} » ne référence aucun clip.",
                        element.label
                    )
                })?;
                let (start_us, duration_us, _) = composition
                    .clip_timing_on_track(clip_id)
                    .ok_or_else(|| format!("Le clip lié à « {} » n’existe plus.", element.label))?;
                (start_us, start_us.saturating_add(duration_us))
            }
            MotionAnchorKind::Passage => {
                let passage_id = anchor.passage_id.as_deref().ok_or_else(|| {
                    format!(
                        "L’ancrage de « {} » ne référence aucun passage.",
                        element.label
                    )
                })?;
                let passage = composition
                    .text_audio
                    .passages
                    .iter()
                    .find(|passage| passage.passage_id == passage_id)
                    .ok_or_else(|| {
                        format!("Le passage lié à « {} » n’existe plus.", element.label)
                    })?;
                (passage.start_us, passage.end_us)
            }
            MotionAnchorKind::Token => {
                let token_id = anchor.token_id.as_deref().ok_or_else(|| {
                    format!("L’ancrage de « {} » ne référence aucun mot.", element.label)
                })?;
                let token = composition
                    .text_audio
                    .passages
                    .iter()
                    .flat_map(|passage| passage.tokens.iter())
                    .find(|token| token.token_id == token_id)
                    .ok_or_else(|| format!("Le mot lié à « {} » n’existe plus.", element.label))?;
                (token.start_us, token.end_us)
            }
            MotionAnchorKind::Time => (
                anchor.start_us.ok_or_else(|| {
                    format!("L’ancrage temporel de « {} » est incomplet.", element.label)
                })?,
                anchor.end_us.ok_or_else(|| {
                    format!("L’ancrage temporel de « {} » est incomplet.", element.label)
                })?,
            ),
        };
        start_us = start_us.saturating_add(anchor.offset_us);
        end_us = end_us.saturating_add(anchor.offset_us);
        if start_us < 0 || end_us <= start_us {
            return Err(format!(
                "La plage motion de « {} » est invalide.",
                element.label
            ));
        }
        ranges.push((start_us, end_us));
    }

    Ok(ranges
        .into_iter()
        .reduce(|current, range| (current.0.min(range.0), current.1.max(range.1))))
}

fn align_range_to_frames(
    start_us: i64,
    end_us: i64,
    fps_num: u32,
    fps_den: u32,
) -> Result<(i64, i64), String> {
    if start_us < 0 || end_us <= start_us || fps_num == 0 || fps_den == 0 {
        return Err("La plage temporelle du cache motion est invalide.".to_owned());
    }
    let numerator = i128::from(fps_num);
    let denominator = 1_000_000_i128 * i128::from(fps_den);
    let start_frame = (i128::from(start_us) * numerator) / denominator;
    let end_numerator = i128::from(end_us) * numerator;
    let end_frame = (end_numerator + denominator - 1) / denominator;
    let frame_to_us = |frame: i128| -> Result<i64, String> {
        let value = frame * denominator;
        let rounded = (value + numerator / 2) / numerator;
        i64::try_from(rounded)
            .map_err(|_| "La plage du cache motion dépasse la durée autorisée.".to_owned())
    };
    let aligned_start = frame_to_us(start_frame)?;
    let aligned_end = frame_to_us(end_frame)?;
    if aligned_end <= aligned_start {
        return Err("La plage du cache motion ne contient aucune image.".to_owned());
    }
    Ok((aligned_start, aligned_end))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::{
        MotionCacheEntry, align_range_to_frames, native_overlay_cache_manifest, useful_motion_range,
    };
    use crate::editing_studio::{
        Composition, MotionAnchor, MotionAnchorKind, MotionElement, MotionElementStyle, QuizClip,
        TextAlignment, TextClip,
    };
    use serde_json::Value;

    #[test]
    fn quiz_only_composition_does_not_start_a_motion_cache() {
        let mut composition = Composition::blank("project", "Quiz sans cache");
        let track_id = composition.tracks[0].track_id.clone();
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        composition
            .quiz_clips
            .push(QuizClip::from_draft("quiz-clip".into(), track_id, 0, draft));

        let cancel = AtomicBool::new(false);
        let entry = MotionCacheEntry::for_composition(&composition, 0, None, &cancel).unwrap();
        assert!(entry.is_none());
    }

    #[test]
    fn native_overlay_content_does_not_change_the_motion_cache_manifest() {
        let mut base = Composition::blank("project", "Cache éditable");
        let track_id = base.tracks[0].track_id.clone();
        let mut draft = crate::quiz_video::Draft::for_country("ghana");
        draft.set_template("africa-flags-scanner");
        base.quiz_clips.push(QuizClip::from_draft(
            "quiz-clip".into(),
            track_id.clone(),
            2_000_000,
            draft,
        ));
        base.text_clips.push(TextClip {
            clip_id: "text-clip".into(),
            track_id,
            start_us: 0,
            duration_us: 5_000_000,
            text: "Titre éditable".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        });
        base.set_media_fit_mode("quiz-clip", crate::editing_studio::MediaFitMode::Cover)
            .unwrap();
        base.set_canvas_background_mode(
            "quiz-clip",
            crate::editing_studio::CanvasBackgroundMode::Blur,
        )
        .unwrap();
        base.text_audio.script = "Titre éditable".into();
        base.text_audio.script_revision = 1;

        let mut edited = base.clone();
        edited.revision += 1;
        edited.updated_at_ms += 1;
        edited.quiz_clips[0].draft.question = "Nouvelle question".into();
        edited.quiz_clips[0].draft.options = vec!["Alfa".into(), "Bravo".into(), "Charlie".into()];
        edited.quiz_clips[0].accent_color = "#aa33ee".into();
        edited.quiz_clips[0].cta_text = "Nouveau CTA".into();
        edited.text_clips[0].text = "Titre modifié".into();
        edited.text_clips[0].font_size_px = 90.0;
        edited.text_clips[0].color_hex = "#00FF00".into();
        edited.text_audio.script = "Titre modifié".into();
        edited.text_audio.script_revision += 1;
        edited.teaser_recipes.insert(
            "teaser-clip".into(),
            crate::editing_studio::RecapRecipe {
                config: crate::editing_studio::TimelineRecapConfig {
                    scope: crate::editing_studio::RecapScope::AllVisibleTracks,
                    style: crate::editing_studio::RecapStyle::GridMosaic,
                    duration_us: 3_000_000,
                    include_sfx: true,
                    placement: crate::editing_studio::RecapPlacement::Playhead,
                },
                teaser_composition_id: "teaser-composition".into(),
                render_key: "b".repeat(64),
                shot_count: 4,
            },
        );
        edited
            .set_media_fit_mode("quiz-clip", crate::editing_studio::MediaFitMode::Contain)
            .unwrap();
        edited
            .set_canvas_background_mode(
                "quiz-clip",
                crate::editing_studio::CanvasBackgroundMode::SolidColor,
            )
            .unwrap();

        let (_, base_manifest) = native_overlay_cache_manifest(&base, None).unwrap();
        let (_, edited_manifest) = native_overlay_cache_manifest(&edited, None).unwrap();
        assert_eq!(base_manifest, edited_manifest);

        let manifest: Value = serde_json::from_slice(&base_manifest).unwrap();
        assert_eq!(manifest["native_overlays_rendered_natively"], true);
        assert_eq!(manifest["quiz_clips"][0]["clip_id"], "quiz-clip");
        assert_eq!(manifest["quiz_clips"][0]["start_us"], 2_000_000);
        assert_eq!(manifest["text_clips"][0]["clip_id"], "text-clip");
        assert_eq!(manifest["text_clips"][0]["start_us"], 0);
        assert_eq!(manifest["text_clips"][0]["text"], "");
        assert!(manifest["text_audio"].get("script").is_none());
        assert!(
            manifest["teaser_recipes"]
                .as_object()
                .is_none_or(|recipes| recipes.is_empty()),
            "la recette d’un teaser ne doit pas invalider le cache motion"
        );
    }

    #[test]
    fn motion_cache_range_covers_motion_and_ignores_unrelated_composition_tail() {
        let mut composition = Composition::blank("project", "Cache partiel");
        composition.text_clips.push(TextClip {
            clip_id: "long-background-title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 942_970_000,
            text: "Composition de 15 minutes".into(),
            font_size_px: 40.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
            box_style: None,
        });
        composition.text_audio.motion_elements.push(MotionElement {
            element_id: "short-overlay".into(),
            label: "Overlay court".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Time,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(400_000_000),
                end_us: Some(403_000_000),
                offset_us: 250_000,
            },
            style: MotionElementStyle::Accent {
                shape: crate::editing_studio::AccentShape::Line,
                color_hex: "#FFFFFF".into(),
                thickness_px: 2.0,
                length_percent: 20.0,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        });

        assert_eq!(
            useful_motion_range(&composition).unwrap(),
            Some((400_250_000, 403_250_000))
        );
    }

    #[test]
    fn motion_cache_range_is_snapped_to_whole_frames() {
        let (start_us, end_us) = align_range_to_frames(100_000, 1_980_000, 30, 1).unwrap();
        assert_eq!((start_us, end_us), (100_000, 2_000_000));
        assert!(align_range_to_frames(0, 0, 30, 1).is_err());
    }
}
