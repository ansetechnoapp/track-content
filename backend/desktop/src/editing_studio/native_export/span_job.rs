//! Réduit la composition à un segment : ce que la page reçoit, et ce qui identifie le segment.
//!
//! Tout ce qui ne change pas l'image du segment en est retiré. Une retouche ailleurs dans le
//! montage laisse donc son empreinte intacte, et le segment déjà rendu est réutilisé.
use super::super::code_motion::bundled_runtime;
use super::super::composition::{Composition, CompositionAssetKind};
use super::super::creative_system::{MotionAnchor, MotionAnchorKind};
use super::super::stage_director::StageFocusMode;
use super::media_facts::file_stamp;
use super::span_compiler::{ExportSpan, FrameGrid, SpanBase, motion_element_window};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Images d'une vidéo déjà extraites par FFmpeg pour un segment composite.
pub struct ExtractedFrames {
    pub pattern: String,
    pub first_frame: u32,
    pub count: u32,
}

fn keep_keys<V: Clone>(source: &BTreeMap<String, V>, kept: &BTreeSet<String>) -> BTreeMap<String, V> {
    source
        .iter()
        .filter(|(id, _)| kept.contains(*id))
        .map(|(id, value)| (id.clone(), value.clone()))
        .collect()
}

/// Composition réduite aux éléments visibles pendant le segment, aux temps d'origine.
pub fn span_composition(source: &Composition, span: &ExportSpan) -> Composition {
    let grid = FrameGrid::of(source);
    let first = grid.time_us(span.start_frame);
    let last = grid.time_us(span.end_frame - 1);
    let overlaps = |start: i64, end: i64| start <= last && end > first;

    let transitions: Vec<_> = source
        .clip_transitions
        .iter()
        .filter(|transition| {
            // La fenêtre est centrée sur la coupe, donc jamais plus loin que sa durée entière.
            let reach = transition.duration_us.max(200_000);
            source
                .clip_timing_on_track(&transition.from_clip_id)
                .is_some_and(|(start, duration, _)| {
                    let cut = start + duration;
                    overlaps(cut - reach, cut + reach)
                })
        })
        .cloned()
        .collect();
    let partners: BTreeSet<&str> = transitions
        .iter()
        .flat_map(|transition| [transition.from_clip_id.as_str(), &transition.to_clip_id])
        .filter(|_| span.base == SpanBase::Scene)
        .collect();
    let visible = |id: &str, track_id: &str, start: i64, duration: i64| {
        (overlaps(start, start.saturating_add(duration)) || partners.contains(id))
            && !span.hidden.contains(id)
            && !source.clip_is_disabled(id)
            && source
                .tracks
                .iter()
                .any(|track| track.track_id == track_id && track.visible)
    };
    macro_rules! kept {
        ($field:ident, $id:ident) => {
            source
                .$field
                .iter()
                .filter(|clip| visible(&clip.$id, &clip.track_id, clip.start_us, clip.duration_us))
                .cloned()
                .collect::<Vec<_>>()
        };
    }

    let mut out = Composition::blank("", "");
    out.composition_id = String::new();
    (out.created_at_ms, out.updated_at_ms) = (0, 0);
    (out.width, out.height) = (source.width, source.height);
    (out.fps_num, out.fps_den) = (grid.fps_num, grid.fps_den);
    out.video_clips = kept!(video_clips, clip_id);
    out.image_clips = kept!(image_clips, clip_id);
    out.text_clips = kept!(text_clips, clip_id);
    out.graphic_clips = kept!(graphic_clips, clip_id);
    out.quiz_clips = kept!(quiz_clips, clip_id);
    out.image_sequencers = kept!(image_sequencers, instance_id);

    let mut ids = BTreeSet::new();
    let mut used_tracks = BTreeSet::new();
    macro_rules! remember {
        ($field:ident, $id:ident) => {
            for clip in &out.$field {
                ids.insert(clip.$id.clone());
                used_tracks.insert(clip.track_id.clone());
            }
        };
    }
    remember!(video_clips, clip_id);
    remember!(image_clips, clip_id);
    remember!(text_clips, clip_id);
    remember!(graphic_clips, clip_id);
    remember!(quiz_clips, clip_id);
    remember!(image_sequencers, instance_id);

    // Seul l'ordre des pistes compte : une piste ajoutée ailleurs ne change pas ce segment.
    out.tracks = source
        .tracks
        .iter()
        .filter(|track| used_tracks.contains(&track.track_id))
        .cloned()
        .map(|mut track| {
            track.name = String::new();
            (track.locked, track.muted) = (false, false);
            track
        })
        .collect();
    out.clip_transitions = if span.base == SpanBase::Scene { transitions } else { Vec::new() };
    out.video_playback_rates = keep_keys(&source.video_playback_rates, &ids);
    out.video_fit_modes = keep_keys(&source.video_fit_modes, &ids);
    out.visual_fit_modes = keep_keys(&source.visual_fit_modes, &ids);
    out.canvas_background_modes = keep_keys(&source.canvas_background_modes, &ids);
    out.canvas_background_colors = keep_keys(&source.canvas_background_colors, &ids);
    out.clip_visual_variations = keep_keys(&source.clip_visual_variations, &ids);
    out.clip_effects = keep_keys(&source.clip_effects, &ids);
    out.clip_blend_modes = keep_keys(&source.clip_blend_modes, &ids);
    out.clip_masks = keep_keys(&source.clip_masks, &ids);
    out.clip_color_grades = keep_keys(&source.clip_color_grades, &ids);
    out.transform_groups = source
        .transform_groups
        .iter()
        .filter(|group| group.member_clip_ids.iter().any(|id| ids.contains(id)))
        .cloned()
        .collect();
    let groups: BTreeSet<&str> =
        out.transform_groups.iter().map(|group| group.group_id.as_str()).collect();
    out.keyframes = source
        .keyframes
        .iter()
        .filter(|key| ids.contains(&key.clip_id) || groups.contains(key.clip_id.as_str()))
        .cloned()
        .collect();
    out.adjustment_layers = source
        .adjustment_layers
        .iter()
        .filter(|layer| layer.enabled && overlaps(layer.start_us, layer.start_us + layer.duration_us))
        .cloned()
        .collect();
    out.stage_actions = source
        .stage_actions
        .iter()
        .filter(|action| ids.contains(&action.target_clip_id))
        .cloned()
        .collect();
    out.stage_camera = source.stage_camera.clone();
    let mut staged = ids.clone();
    if let StageFocusMode::Clip { clip_id } = &source.stage_camera.focus_mode {
        staged.insert(clip_id.clone());
    }
    out.clip_stage_meta = keep_keys(&source.clip_stage_meta, &staged);
    out.stage_world.clone_from(&source.stage_world);
    out.stage_lights = source.stage_lights.iter().filter(|light| light.enabled).cloned().collect();

    copy_text_studio(source, &mut out, &ids, &overlaps);
    let mentioned = serde_json::to_string(&out).unwrap_or_default();
    out.assets = source
        .assets
        .iter()
        .filter(|asset| {
            asset.kind != CompositionAssetKind::Audio
                && mentioned.contains(&Value::from(asset.asset_id.as_str()).to_string())
        })
        .cloned()
        .map(|mut asset| {
            asset.name = String::new();
            (asset.waveform_path, asset.source_path) = (None, None);
            asset
        })
        .collect();
    out
}

fn copy_text_studio(
    source: &Composition,
    out: &mut Composition,
    ids: &BTreeSet<String>,
    overlaps: &dyn Fn(i64, i64) -> bool,
) {
    let from = &source.text_audio;
    let to = &mut out.text_audio;
    to.treatments = from.treatments.iter().filter(|t| ids.contains(&t.clip_id)).cloned().collect();
    to.decorations = from.decorations.iter().filter(|d| ids.contains(&d.clip_id)).cloned().collect();
    to.animations = from.animations.iter().filter(|a| ids.contains(&a.clip_id)).cloned().collect();
    // Les mots minutés ne servent qu'aux textes animés ou décorés mot à mot.
    let timed: BTreeSet<&String> = to
        .animations
        .iter()
        .map(|animation| &animation.clip_id)
        .chain(to.decorations.iter().map(|decoration| &decoration.clip_id))
        .collect();
    to.passages = from
        .passages
        .iter()
        .filter(|passage| {
            let linked = passage.source_clip_ids.iter().chain(&passage.linked_clip_ids);
            linked.into_iter().any(|id| timed.contains(id))
        })
        .cloned()
        .map(|mut passage| {
            passage.intent = String::new();
            passage.placement_notes = String::new();
            passage.review_state = Default::default();
            passage.timeline_changed_clip_ids = Vec::new();
            passage
        })
        .collect();
    // L'ancre est résolue ici : la page n'a besoin ni du passage ni du clip visé.
    to.motion_elements = from
        .motion_elements
        .iter()
        .filter_map(|element| {
            let (start, end) = motion_element_window(source, element)?;
            overlaps(start, end).then(|| {
                let mut element = element.clone();
                element.note = String::new();
                element.anchor = MotionAnchor {
                    kind: MotionAnchorKind::Time,
                    clip_id: None,
                    passage_id: None,
                    token_id: None,
                    start_us: Some(start),
                    end_us: Some(end),
                    offset_us: 0,
                };
                element
            })
        })
        .collect();
    if !to.motion_elements.is_empty() {
        to.creative = from.creative.clone();
    }
}

/// Vrai si une donnée du segment est exprimée en images absolues du montage.
fn uses_absolute_frames(composition: &Composition) -> bool {
    !composition.stage_camera.keyframes.is_empty()
        || !composition.transform_groups.is_empty()
        || composition.stage_lights.iter().any(|light| !light.keyframes.is_empty())
}

/// Ramène les temps au début du segment, pour reconnaître un segment simplement déplacé.
fn relative_to(mut composition: Composition, origin_us: i64) -> Composition {
    macro_rules! shift {
        ($($field:ident),*) => {
            $(for clip in &mut composition.$field { clip.start_us -= origin_us; })*
        };
    }
    shift!(
        video_clips, image_clips, text_clips, graphic_clips, quiz_clips, image_sequencers,
        adjustment_layers, stage_actions
    );
    for passage in &mut composition.text_audio.passages {
        passage.start_us -= origin_us;
        passage.end_us -= origin_us;
        for token in &mut passage.tokens {
            token.start_us -= origin_us;
            token.end_us -= origin_us;
        }
    }
    for element in &mut composition.text_audio.motion_elements {
        for bound in [&mut element.anchor.start_us, &mut element.anchor.end_us] {
            *bound = bound.map(|time_us| time_us - origin_us);
        }
    }
    composition
}

/// Empreinte SHA-256 du segment. `engine` décrit la version du moteur et le profil d'encodage.
pub fn span_signature(
    reduced: &Composition,
    span: &ExportSpan,
    output_size: (u32, u32),
    engine: &str,
) -> Result<String, String> {
    let absolute = uses_absolute_frames(reduced);
    let origin_us = FrameGrid::of(reduced).time_us(span.start_frame);
    let content = if absolute {
        reduced.clone()
    } else {
        relative_to(reduced.clone(), origin_us)
    };
    let mut media = Vec::new();
    for asset in &reduced.assets {
        let (size, modified) = file_stamp(Path::new(&asset.path))?;
        media.push(json!([asset.asset_id, size, modified.to_string()]));
    }
    let description = json!({
        "engine": engine,
        "class": format!("{:?}", span.class),
        "overlay": span.has_overlay,
        "firstFrame": if absolute { span.start_frame } else { 0 },
        "frames": span.frames(),
        "output": [output_size.0, output_size.1],
        "composition": content,
        "media": media,
    });
    let bytes = serde_json::to_vec(&description).map_err(|error| error.to_string())?;
    Ok(format!("{:x}", Sha256::digest(&bytes)))
}

/// Adresse `file:///` d'un fichier local, lisible par Chromium quels que soient ses caractères.
pub fn file_url(path: &Path) -> String {
    use std::fmt::Write as _;
    let text = crate::runtime_paths::external_process_path(path)
        .to_string_lossy()
        .replace('\\', "/");
    let mut url = String::from("file:///");
    for byte in text.trim_start_matches('/').bytes() {
        if byte.is_ascii_alphanumeric() || b"/:-_.~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

/// Description du segment lue par `tc-scene-engine.js` (type `SpanJob`).
pub fn page_job(
    reduced: &Composition,
    span: &ExportSpan,
    output_size: (u32, u32),
    frames: &BTreeMap<String, ExtractedFrames>,
) -> Result<Value, String> {
    let images: Map<String, Value> = reduced
        .assets
        .iter()
        .filter(|asset| asset.kind == CompositionAssetKind::Image)
        .map(|asset| (asset.asset_id.clone(), file_url(Path::new(&asset.path)).into()))
        .collect();
    let videos: Map<String, Value> = frames
        .iter()
        .map(|(clip_id, frames)| {
            let sequence = json!({
                "pattern": frames.pattern,
                "firstFrame": frames.first_frame,
                "count": frames.count,
            });
            (clip_id.clone(), sequence)
        })
        .collect();
    let mut runtimes = Map::new();
    let texts = reduced.text_clips.iter().filter_map(|clip| clip.box_style.as_ref());
    let graphics = reduced.graphic_clips.iter().map(|clip| &clip.box_style);
    for motion in texts.chain(graphics).filter_map(|style| style.code_motion.as_ref()) {
        let source = bundled_runtime(motion.engine, &motion.runtime_version, &motion.runtime_sha256)?;
        if let Value::String(engine) = json!(motion.engine) {
            runtimes.insert(engine, String::from_utf8_lossy(source).into());
        }
    }
    let base = match &span.base {
        SpanBase::Media { clip_id, .. } => Some(clip_id),
        SpanBase::Color | SpanBase::Scene => None,
    };
    Ok(json!({
        "composition": reduced,
        "mode": if span.base == SpanBase::Scene { "full" } else { "overlay" },
        "startFrame": span.start_frame,
        "endFrame": span.end_frame,
        "outputWidth": output_size.0,
        "outputHeight": output_size.1,
        "baseClipId": base,
        "assetUrls": images,
        "videoFrames": videos,
        "codeMotionRuntimes": runtimes,
    }))
}

#[cfg(test)]
#[path = "span_job_tests.rs"]
mod tests;
