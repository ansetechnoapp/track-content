//! Macros natives de montage vidéo `editing-studio pipeline`.
//!
//! Regroupe les étapes répétables du pipeline script -> vidéo sans surcoût de
//! sous-processus : diagnostic d'état, auto-animation par lot des images fixes,
//! revue pilote Acte 1 (planche-contact + audits) et porte finale pré-export.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::timeline::find_composition;
use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::retention_audit::{
    audit_composition_retention_with_config, load_channel_retention_config_from_db,
};
#[cfg(not(test))]
use crate::editing_studio::write_guard::begin_timeline_write;
use crate::editing_studio::write_guard::notify_agent_write;
use crate::editing_studio::{
    AnimationProperty, AudioClipKind, Composition, KeyframeInterpolation, PreviewCaptureOptions,
    ProjectArtifactRoots, ScriptVisualDocument, StudioStore, TimelineEdit,
    capture_composition_preview_from_store, discover_render_locks, evaluate_script_visuals,
    project_title_from_info, scan_project_code_artifacts_at,
};

const MAX_IMAGE_HOLD_US: i64 = 6_000_000;
const MIN_INTENSITY: f64 = 0.3;
const MAX_INTENSITY: f64 = 2.5;

pub const COMMANDS: &[&str] = &[
    "editing-studio pipeline capabilities",
    "editing-studio pipeline radio-cut <request.json> [--dry-run]",
    "editing-studio pipeline auto-beats <request.json> [--dry-run]",
    "editing-studio pipeline status <project-id> [--composition-id <id>] [--act <act-id>]",
    "editing-studio pipeline animate-stills <request.json> [--dry-run]",
    "editing-studio pipeline sound-design <request.json> [--dry-run]",
    "editing-studio pipeline pilot-review <project-id> <composition-id> [--act <act-id>] [--contact-sheet <N>] [--start-sec <sec>] [--end-sec <sec>] [--width <px>] [--out <path.png>]",
    "editing-studio pipeline delivery-gate <project-id> <composition-id> [--act <act-id>] [--strict] [--enforce]",
];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AnimateStillsRequest {
    pub project_id: String,
    pub composition_id: String,
    pub expected_revision: u64,
    #[serde(default)]
    pub act_id: Option<String>,
    #[serde(default)]
    pub track_id: Option<String>,
    #[serde(default)]
    pub clip_ids: Option<Vec<String>>,
    #[serde(default = "default_intensity")]
    pub intensity: f64,
    #[serde(default)]
    pub overwrite_existing: bool,
    #[serde(default)]
    pub dry_run: bool,
}

fn default_intensity() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize)]
struct MotionAssignment {
    clip_id: String,
    track_id: String,
    start_us: i64,
    duration_us: i64,
    end_frame: u32,
    preset: &'static str,
    operations_count: usize,
    exceeds_max_hold: bool,
}

#[derive(Clone, Debug, Serialize)]
struct AnimateStillsOutcome {
    dry_run: bool,
    previous_revision: u64,
    saved_revision: u64,
    animated_clip_count: usize,
    skipped_already_animated_count: usize,
    keyframe_operations_applied: usize,
    assignments: Vec<MotionAssignment>,
    long_clips_requiring_split_or_overlay: Vec<String>,
}

const PRESET_NAMES: [&str; 5] = [
    "push_in_center",
    "pull_out_reveal",
    "pan_left_to_right",
    "pan_right_to_left",
    "drift_diagonal_up",
];

pub fn capabilities_value() -> Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "commands": COMMANDS,
        "animate_stills": {
            "request_fields": [
                "project_id",
                "composition_id",
                "expected_revision",
                "act_id",
                "track_id",
                "clip_ids",
                "intensity",
                "overwrite_existing",
                "dry_run"
            ],
            "intensity_range": [MIN_INTENSITY, MAX_INTENSITY],
            "default_intensity": default_intensity(),
            "presets": PRESET_NAMES,
            "atomic_single_undo": true
        },
        "workflow_order": [
            "1. Verrouiller la voix off et les bornes SRT via editing-studio pipeline radio-cut <request.json>.",
            "2. Découper en beats courts et typer via editing-studio pipeline auto-beats <request.json>.",
            "3. Lancer tools/script-visuals-orchestrator.mjs execute-route puis ingest-acquired.",
            "4. Diagnostiquer via editing-studio pipeline status <project-id>.",
            "5. Auto-animer les images fixes via editing-studio pipeline animate-stills <request.json>.",
            "6. Habiller (ducking + SFX) via editing-studio pipeline sound-design <request.json>.",
            "7. Inspecter l'Acte 1 via editing-studio pipeline pilot-review <project-id> <composition-id>.",
            "8. Valider avant export via editing-studio pipeline delivery-gate <project-id> <composition-id> --enforce."
        ]
    })
}

pub fn handle_pipeline_cli(args: &[String]) -> Result<(), String> {
    let Some(sub) = args.first().map(String::as_str) else {
        return Err(
            "Usage: editing-studio pipeline <capabilities|radio-cut|auto-beats|status|animate-stills|sound-design|pilot-review|delivery-gate> ..."
                .to_owned(),
        );
    };
    let rest = &args[1..];
    match sub {
        "capabilities" => print_json(&capabilities_value()),
        "radio-cut" => super::radio_cut::cmd_radio_cut(rest),
        "auto-beats" => super::auto_beats::cmd_auto_beats(rest),
        "status" => cmd_status(rest),
        "animate-stills" => cmd_animate_stills(rest),
        "sound-design" => super::sound_design::cmd_sound_design(rest),
        "pilot-review" => cmd_pilot_review(rest),
        "delivery-gate" => cmd_delivery_gate(rest),
        other => Err(format!(
            "Sous-commande editing-studio pipeline inconnue : {other}. Attendu : capabilities, radio-cut, auto-beats, status, animate-stills, sound-design, pilot-review, delivery-gate."
        )),
    }
}

fn take_flag(args: &[String], name: &str) -> Result<Option<String>, String> {
    let mut found = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            if found.is_some() {
                return Err(format!("Option {name} répétée."));
            }
            let val = args
                .get(i + 1)
                .filter(|v| !v.starts_with("--"))
                .ok_or_else(|| format!("Valeur manquante pour {name}."))?;
            found = Some(val.clone());
            i += 2;
        } else {
            i += 1;
        }
    }
    Ok(found)
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

fn validate_flags(args: &[String], allowed_value: &[&str], allowed_bool: &[&str]) -> Result<(), String> {
    let mut i = 0;
    while i < args.len() {
        let token = args[i].as_str();
        if allowed_value.contains(&token) {
            i += 2;
            continue;
        }
        if allowed_bool.contains(&token) {
            i += 1;
            continue;
        }
        return Err(format!("Option inconnue : {token}"));
    }
    Ok(())
}

fn has_distinct_keyframes(comp: &Composition, owner_id: &str) -> bool {
    let mut first_by_prop: HashMap<AnimationProperty, (u32, f64)> = HashMap::new();
    for key in comp.keyframes.iter().filter(|k| k.clip_id == owner_id) {
        if let Some((prev_frame, prev_val)) = first_by_prop.get(&key.property) {
            if *prev_frame != key.frame && (*prev_val - key.value).abs() > 1e-4 {
                return true;
            }
        } else {
            first_by_prop.insert(key.property, (key.frame, key.value));
        }
    }
    false
}

fn track_is_visible(comp: &Composition, track_id: &str) -> bool {
    comp.tracks
        .iter()
        .find(|t| t.track_id == track_id)
        .is_none_or(|t| t.visible)
}

fn act_time_bounds(doc: &ScriptVisualDocument, act_id: &str) -> Result<(i64, i64), String> {
    let passages: Vec<_> = doc.passages.iter().filter(|p| p.act_id == act_id).collect();
    if passages.is_empty() {
        return Err(format!("Aucun passage ne correspond à l'acte « {act_id} »."));
    }
    let start = passages
        .iter()
        .filter_map(|p| p.start_us)
        .min()
        .ok_or_else(|| format!("L'acte « {act_id} » ne possède aucune borne temporelle."))?;
    let end = passages
        .iter()
        .filter_map(|p| p.end_us)
        .max()
        .ok_or_else(|| format!("L'acte « {act_id} » ne possède aucune borne temporelle."))?;
    if end <= start {
        return Err(format!("Plage temporelle invalide pour l'acte « {act_id} »."));
    }
    Ok((start, end))
}

fn build_preset_keyframes(
    clip_id: &str,
    preset_index: usize,
    end_frame: u32,
    intensity: f64,
) -> (&'static str, Vec<TimelineEdit>) {
    let ease_in = KeyframeInterpolation::CubicBezier {
        x1: 0.25,
        y1: 0.1,
        x2: 0.25,
        y2: 1.0,
    };
    let linear = KeyframeInterpolation::Linear;
    let pair = |property: AnimationProperty, start_val: f64, end_val: f64| {
        vec![
            TimelineEdit::SetKeyframe {
                clip_id: clip_id.to_owned(),
                property,
                frame: 0,
                value: start_val,
                interpolation: ease_in.clone(),
            },
            TimelineEdit::SetKeyframe {
                clip_id: clip_id.to_owned(),
                property,
                frame: end_frame,
                value: end_val,
                interpolation: linear.clone(),
            },
        ]
    };

    let idx = preset_index % PRESET_NAMES.len();
    let mut ops = Vec::with_capacity(8);
    match idx {
        0 => {
            let end_scale = 1.0 + 0.08 * intensity;
            ops.extend(pair(AnimationProperty::ScaleX, 1.0, end_scale));
            ops.extend(pair(AnimationProperty::ScaleY, 1.0, end_scale));
        }
        1 => {
            let start_scale = 1.0 + 0.09 * intensity;
            ops.extend(pair(AnimationProperty::ScaleX, start_scale, 1.01));
            ops.extend(pair(AnimationProperty::ScaleY, start_scale, 1.01));
            ops.extend(pair(AnimationProperty::PositionY, -12.0 * intensity, 0.0));
        }
        2 => {
            let end_scale = 1.05 + 0.03 * intensity;
            ops.extend(pair(AnimationProperty::ScaleX, 1.05, end_scale));
            ops.extend(pair(AnimationProperty::ScaleY, 1.05, end_scale));
            ops.extend(pair(
                AnimationProperty::PositionX,
                -28.0 * intensity,
                28.0 * intensity,
            ));
        }
        3 => {
            let start_scale = 1.05 + 0.03 * intensity;
            ops.extend(pair(AnimationProperty::ScaleX, start_scale, 1.05));
            ops.extend(pair(AnimationProperty::ScaleY, start_scale, 1.05));
            ops.extend(pair(
                AnimationProperty::PositionX,
                28.0 * intensity,
                -28.0 * intensity,
            ));
        }
        _ => {
            let end_scale = 1.03 + 0.06 * intensity;
            ops.extend(pair(AnimationProperty::ScaleX, 1.03, end_scale));
            ops.extend(pair(AnimationProperty::ScaleY, 1.03, end_scale));
            ops.extend(pair(
                AnimationProperty::PositionX,
                -18.0 * intensity,
                18.0 * intensity,
            ));
            ops.extend(pair(
                AnimationProperty::PositionY,
                14.0 * intensity,
                -14.0 * intensity,
            ));
        }
    }
    (PRESET_NAMES[idx], ops)
}

fn frame_time_us_exact(fps_num: u32, fps_den: u32, frame: u32) -> i64 {
    let numerator = i128::from(frame) * 1_000_000 * i128::from(fps_den.max(1));
    let denominator = i128::from(fps_num.max(1));
    ((numerator + denominator / 2) / denominator).min(i128::from(i64::MAX)) as i64
}

fn max_valid_end_frame(fps_num: u32, fps_den: u32, duration_us: i64) -> Option<u32> {
    if duration_us <= 0 {
        return None;
    }
    let fps = f64::from(fps_num.max(1)) / f64::from(fps_den.max(1));
    let mut end_frame = (((duration_us as f64) / 1_000_000.0) * fps).floor() as u32;
    while end_frame > 0 && frame_time_us_exact(fps_num, fps_den, end_frame) >= duration_us {
        end_frame -= 1;
    }
    (end_frame > 0).then_some(end_frame)
}

fn plan_and_apply_animate_stills(
    composition: &mut Composition,
    request: &AnimateStillsRequest,
    act_bounds: Option<(i64, i64)>,
    force_dry_run: bool,
) -> Result<(AnimateStillsOutcome, Vec<TimelineEdit>), String> {
    if !request.intensity.is_finite()
        || !(MIN_INTENSITY..=MAX_INTENSITY).contains(&request.intensity)
    {
        return Err(format!(
            "intensity doit être compris entre {MIN_INTENSITY} et {MAX_INTENSITY}."
        ));
    }

    let filter_ids: Option<HashSet<&str>> = request
        .clip_ids
        .as_ref()
        .map(|list| list.iter().map(String::as_str).collect());
    let fps_num = composition.fps_num.max(1);
    let fps_den = composition.fps_den.max(1);

    let mut targets: Vec<(String, String, i64, i64)> = composition
        .image_clips
        .iter()
        .filter(|clip| !composition.clip_is_disabled(&clip.clip_id))
        .filter(|clip| track_is_visible(composition, &clip.track_id))
        .filter(|clip| {
            request
                .track_id
                .as_deref()
                .is_none_or(|tid| clip.track_id == tid)
        })
        .filter(|clip| {
            filter_ids
                .as_ref()
                .is_none_or(|set| set.contains(clip.clip_id.as_str()))
        })
        .filter(|clip| {
            act_bounds.is_none_or(|(lo, hi)| {
                let end = clip.start_us.saturating_add(clip.duration_us);
                end > lo && hi > clip.start_us
            })
        })
        .map(|clip| {
            (
                clip.clip_id.clone(),
                clip.track_id.clone(),
                clip.start_us,
                clip.duration_us,
            )
        })
        .collect();

    targets.sort_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));

    let mut skipped_already_animated = 0usize;
    let mut all_ops = Vec::new();
    let mut assignments = Vec::new();
    let mut long_clips = Vec::new();
    let mut preset_cursor = 0usize;

    for (clip_id, track_id, start_us, duration_us) in targets {
        let exceeds_max_hold = duration_us > MAX_IMAGE_HOLD_US;
        if exceeds_max_hold {
            long_clips.push(clip_id.clone());
        }
        if !request.overwrite_existing && has_distinct_keyframes(composition, &clip_id) {
            skipped_already_animated += 1;
            continue;
        }
        let Some(end_frame) = max_valid_end_frame(fps_num, fps_den, duration_us) else {
            continue;
        };
        let (preset, ops) =
            build_preset_keyframes(&clip_id, preset_cursor, end_frame, request.intensity);
        preset_cursor += 1;
        assignments.push(MotionAssignment {
            clip_id,
            track_id,
            start_us,
            duration_us,
            end_frame,
            preset,
            operations_count: ops.len(),
            exceeds_max_hold,
        });
        all_ops.extend(ops);
    }

    let previous_revision = composition.revision;
    let effective_dry_run = force_dry_run || request.dry_run || all_ops.is_empty();
    if !effective_dry_run {
        for (idx, op) in all_ops.iter().enumerate() {
            composition
                .apply_timeline_edit(op)
                .map_err(|err| format!("Opération keyframe {} refusée : {err}", idx + 1))?;
        }
    }

    let outcome = AnimateStillsOutcome {
        dry_run: effective_dry_run,
        previous_revision,
        saved_revision: previous_revision,
        animated_clip_count: assignments.len(),
        skipped_already_animated_count: skipped_already_animated,
        keyframe_operations_applied: if effective_dry_run { 0 } else { all_ops.len() },
        assignments,
        long_clips_requiring_split_or_overlay: long_clips,
    };
    Ok((outcome, all_ops))
}

fn summarize_text_audio_diagnostics(comp: &Composition) -> Value {
    let diags = comp.text_audio_diagnostics();
    let errors = diags.iter().filter(|d| d["severity"] == "error").count();
    let warnings = diags.iter().filter(|d| d["severity"] == "warning").count();
    json!({
        "structurally_valid": errors == 0,
        "errors": errors,
        "warnings": warnings,
        "diagnostics": diags,
    })
}

fn count_static_image_clips(comp: &Composition) -> usize {
    comp.image_clips
        .iter()
        .filter(|clip| !comp.clip_is_disabled(&clip.clip_id) && track_is_visible(comp, &clip.track_id))
        .filter(|clip| !has_distinct_keyframes(comp, &clip.clip_id))
        .filter(|clip| {
            !comp
                .clip_visual_variations
                .get(&clip.clip_id)
                .is_some_and(|v| v.slow_zoom || v.reframe_crop)
        })
        .count()
}

fn cmd_status(args: &[String]) -> Result<(), String> {
    let project_id = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline status <project-id> [--composition-id <id>] [--act <act-id>]")?;
    let opts = &args[1..];
    validate_flags(opts, &["--composition-id", "--act"], &[])?;
    let composition_id = take_flag(opts, "--composition-id")?;
    let act_id = take_flag(opts, "--act")?;

    let store = StudioStore::open()?;
    store.active_project(project_id)?;
    let compositions = store.list_compositions(project_id)?;
    let comp = match composition_id.as_deref() {
        Some(cid) => Some(
            compositions
                .into_iter()
                .find(|c| c.composition_id == cid)
                .ok_or_else(|| format!("Composition introuvable : {cid}"))?,
        ),
        None => compositions.into_iter().next(),
    };

    let resolved_comp_id = comp.as_ref().map(|c| c.composition_id.as_str());
    let doc = store.load_script_visual_document_for_composition(project_id, resolved_comp_id)?;
    let script_visuals_report = if let Some(ref document) = doc {
        let receipts =
            store.list_script_visual_transfer_receipts(project_id, &document.document_id)?;
        Some(evaluate_script_visuals(
            document,
            comp.as_ref(),
            &receipts,
            act_id.as_deref(),
            false,
        ))
    } else {
        None
    };

    let mut next_commands = Vec::new();
    let composition_summary = if let Some(ref c) = comp {
        let has_voiceover = c.audio_clips.iter().any(|a| {
            a.kind == AudioClipKind::Voiceover && !c.clip_is_disabled(&a.clip_id)
        });
        let static_images = count_static_image_clips(c);
        let text_audio = summarize_text_audio_diagnostics(c);
        let retention_cfg = load_channel_retention_config_from_db(project_id);
        let retention = audit_composition_retention_with_config(c, &retention_cfg);

        if !has_voiceover {
            next_commands.push("Verrouiller d'abord la voix off (audio TTS ou import piste A1) avant le montage visuel.".to_owned());
        }
        if static_images > 0 {
            next_commands.push(format!(
                "editing-studio pipeline animate-stills <request.json> (composition {}, révision {}, {} image(s) sans mouvement)",
                c.composition_id, c.revision, static_images
            ));
        }
        if let Some(ref sv) = script_visuals_report
            && !sv.passed
        {
            next_commands.push(format!(
                "editing-studio script-visuals check {project_id} --composition-id {}",
                c.composition_id
            ));
        }
        if let Some(ref d) = doc
            && d.passages.iter().any(|p| p.end_us.zip(p.start_us).is_some_and(|(e, s)| e - s > MAX_IMAGE_HOLD_US))
        {
            next_commands.push("editing-studio pipeline auto-beats <request.json> --dry-run".to_owned());
        }
        if !c.audio_clips.iter().any(|a| a.kind == AudioClipKind::Effect)
            && !(c.video_clips.is_empty() && c.image_clips.is_empty())
        {
            next_commands.push("editing-studio pipeline sound-design <request.json> --dry-run".to_owned());
        }
        if next_commands.is_empty() {
            next_commands.push(format!(
                "editing-studio pipeline pilot-review {project_id} {}",
                c.composition_id
            ));
            next_commands.push(format!(
                "editing-studio pipeline delivery-gate {project_id} {} --enforce",
                c.composition_id
            ));
        }

        json!({
            "composition_id": c.composition_id,
            "revision": c.revision,
            "duration_us": c.duration_us(),
            "has_voiceover": has_voiceover,
            "counts": {
                "video_clips": c.video_clips.len(),
                "image_clips": c.image_clips.len(),
                "static_image_clips": static_images,
                "graphic_clips": c.graphic_clips.len(),
                "text_clips": c.text_clips.len(),
                "audio_clips": c.audio_clips.len(),
            },
            "text_audio": text_audio,
            "retention": {
                "ok": retention.ok,
                "retention_score": retention.retention_score,
                "verdict": retention.verdict,
                "hotspot_count": retention.hotspots.len(),
            }
        })
    } else {
        next_commands.push("editing-studio timeline create <request.json>".to_owned());
        Value::Null
    };

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "scope_act_id": act_id,
        "composition": composition_summary,
        "script_visuals": script_visuals_report,
        "next_recommended_commands": next_commands,
    }))
}

fn cmd_animate_stills(args: &[String]) -> Result<(), String> {
    let request_path = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline animate-stills <request.json> [--dry-run]")?;
    let opts = &args[1..];
    validate_flags(opts, &[], &["--dry-run"])?;
    let force_dry_run = has_flag(opts, "--dry-run");

    let request: AnimateStillsRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant animate-stills.",
            request.expected_revision, composition.revision
        ));
    }

    let act_bounds = if let Some(act_id) = request.act_id.as_deref() {
        let doc = store
            .load_script_visual_document_for_composition(
                &request.project_id,
                Some(&request.composition_id),
            )?
            .ok_or("Aucun document Visuels du script n’existe pour filtrer par --act.")?;
        Some(act_time_bounds(&doc, act_id)?)
    } else {
        None
    };

    let before = composition.clone();
    let (mut outcome, _ops) =
        plan_and_apply_animate_stills(&mut composition, &request, act_bounds, force_dry_run)?;

    if !outcome.dry_run {
        #[cfg(not(test))]
        let write_guard = begin_timeline_write(
            &request.project_id,
            &before,
            "Auto-animation des images fixes",
        )?;
        let saved = store.save_composition(&composition)?;
        #[cfg(not(test))]
        write_guard.finish(&saved);
        outcome.saved_revision = saved.revision;
        let summary = format!(
            "Auto-animation de {} image(s) fixe(s)",
            outcome.animated_clip_count
        );
        notify_agent_write(Some(&before), &saved, &summary, None);
    }

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "outcome": outcome,
    }))
}

fn cmd_pilot_review(args: &[String]) -> Result<(), String> {
    let project_id = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline pilot-review <project-id> <composition-id> [--act <act-id>] [--contact-sheet <N>] [--start-sec <sec>] [--end-sec <sec>] [--width <px>] [--out <path.png>]")?;
    let composition_id = args
        .get(1)
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("composition-id est obligatoire pour pipeline pilot-review.")?;
    let opts = &args[2..];
    validate_flags(
        opts,
        &["--act", "--contact-sheet", "--start-sec", "--end-sec", "--width", "--out"],
        &[],
    )?;

    let act_id = take_flag(opts, "--act")?;
    let count = take_flag(opts, "--contact-sheet")?
        .map(|raw| raw.parse::<usize>().map_err(|_| "--contact-sheet doit être un entier."))
        .transpose()?
        .unwrap_or(12)
        .clamp(1, 36);
    let width = take_flag(opts, "--width")?
        .map(|raw| raw.parse::<u32>().map_err(|_| "--width doit être un entier."))
        .transpose()?
        .unwrap_or(1280);
    let mut start_sec = take_flag(opts, "--start-sec")?
        .map(|raw| raw.parse::<f64>().map_err(|_| "--start-sec invalide."))
        .transpose()?;
    let mut end_sec = take_flag(opts, "--end-sec")?
        .map(|raw| raw.parse::<f64>().map_err(|_| "--end-sec invalide."))
        .transpose()?;
    let output_path = take_flag(opts, "--out")?.map(PathBuf::from);

    let store = StudioStore::open()?;
    let comp = find_composition(&store, project_id, composition_id)?;
    let doc = store.load_script_visual_document_for_composition(project_id, Some(composition_id))?;

    if let (None, None, Some(aid), Some(document)) = (start_sec, end_sec, act_id.as_deref(), doc.as_ref()) {
        let (lo, hi) = act_time_bounds(document, aid)?;
        start_sec = Some(lo as f64 / 1_000_000.0);
        end_sec = Some(hi as f64 / 1_000_000.0);
    }

    let contact_sheet = capture_composition_preview_from_store(
        &store,
        &PreviewCaptureOptions {
            project_id: project_id.to_owned(),
            composition_id: composition_id.to_owned(),
            timecode_sec: None,
            contact_sheet_count: Some(count),
            width: Some(width),
            output_path,
            start_sec,
            end_sec,
        },
    )?;

    let script_visuals_report = if let Some(ref document) = doc {
        let receipts =
            store.list_script_visual_transfer_receipts(project_id, &document.document_id)?;
        Some(evaluate_script_visuals(
            document,
            Some(&comp),
            &receipts,
            act_id.as_deref(),
            false,
        ))
    } else {
        None
    };

    let text_audio_summary = summarize_text_audio_diagnostics(&comp);
    let retention_cfg = load_channel_retention_config_from_db(project_id);
    let retention = audit_composition_retention_with_config(&comp, &retention_cfg);

    let mut blockers = Vec::new();
    if contact_sheet.missing_asset_count > 0 {
        blockers.push(json!({"gate": "contact_sheet", "code": "MISSING_ASSETS", "count": contact_sheet.missing_asset_count}));
    }
    if let Some(ref sv) = script_visuals_report
        && !sv.passed
    {
        blockers.push(json!({"gate": "script_visuals", "code": "SCRIPT_VISUALS_ERRORS", "count": sv.errors.len()}));
    }
    if text_audio_summary["errors"].as_u64().unwrap_or(0) > 0 {
        blockers.push(json!({"gate": "text_audio", "code": "TEXT_AUDIO_ERRORS", "count": text_audio_summary["errors"]}));
    }

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "composition_id": composition_id,
        "scope_act_id": act_id,
        "contact_sheet": {
            "output_path": contact_sheet.output_path,
            "sha256": contact_sheet.sha256,
            "width": contact_sheet.width,
            "height": contact_sheet.height,
            "missing_asset_count": contact_sheet.missing_asset_count,
            "frame_count": contact_sheet.frames.len(),
        },
        "script_visuals": script_visuals_report,
        "text_audio_summary": text_audio_summary,
        "retention": {
            "ok": retention.ok,
            "retention_score": retention.retention_score,
            "verdict": retention.verdict,
            "hotspots": retention.hotspots,
        },
        "blockers": blockers,
    }))
}

fn cmd_delivery_gate(args: &[String]) -> Result<(), String> {
    let project_id = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline delivery-gate <project-id> <composition-id> [--act <act-id>] [--strict] [--enforce]")?;
    let composition_id = args
        .get(1)
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("composition-id est obligatoire pour pipeline delivery-gate.")?;
    let opts = &args[2..];
    validate_flags(opts, &["--act"], &["--strict", "--enforce"])?;

    let act_id = take_flag(opts, "--act")?;
    let strict = has_flag(opts, "--strict");
    let enforce = has_flag(opts, "--enforce");

    let store = StudioStore::open()?;
    let comp = find_composition(&store, project_id, composition_id)?;
    let doc = store.load_script_visual_document_for_composition(project_id, Some(composition_id))?;

    let mut blockers = Vec::new();
    let script_visuals_report = if let Some(ref document) = doc {
        let receipts =
            store.list_script_visual_transfer_receipts(project_id, &document.document_id)?;
        let report = evaluate_script_visuals(
            document,
            Some(&comp),
            &receipts,
            act_id.as_deref(),
            strict,
        );
        if !report.passed {
            for err in &report.errors {
                blockers.push(json!({"gate": "script_visuals", "code": err.code, "message": err.message}));
            }
        }
        Some(report)
    } else {
        None
    };

    let text_audio_summary = summarize_text_audio_diagnostics(&comp);
    if text_audio_summary["errors"].as_u64().unwrap_or(0) > 0 {
        blockers.push(json!({
            "gate": "text_audio",
            "code": "TEXT_AUDIO_ERRORS",
            "message": format!("{} erreur(s) structurelle(s) text-audio.", text_audio_summary["errors"])
        }));
    }

    let retention_cfg = load_channel_retention_config_from_db(project_id);
    let retention = audit_composition_retention_with_config(&comp, &retention_cfg);
    if !retention.ok {
        blockers.push(json!({
            "gate": "retention",
            "code": "RETENTION_AUDIT_FAILED",
            "message": format!("Score de rétention : {}/100 ({}).", retention.retention_score, retention.verdict)
        }));
    }

    let copyright_report =
        crate::editing_studio::copyright_audit::audit_composition_copyright_from_db(&comp, true);
    if copyright_report.blocker_count > 0 {
        blockers.push(json!({
            "gate": "copyright",
            "code": "COPYRIGHT_BLOCKERS",
            "message": format!(
                "{} bloqueur(s) droit d'auteur / monétisation ({}).",
                copyright_report.blocker_count, copyright_report.verdict
            )
        }));
    }

    let missing_assets: Vec<String> = comp
        .assets
        .iter()
        .filter(|a| !std::path::Path::new(&a.path).is_file())
        .map(|a| a.asset_id.clone())
        .collect();
    if !missing_assets.is_empty() {
        blockers.push(json!({
            "gate": "assets",
            "code": "MISSING_MEDIA_FILES",
            "message": format!("{} média(s) manquant(s) sur disque.", missing_assets.len()),
            "asset_ids": missing_assets,
        }));
    }

    let locks_summary = match ProjectArtifactRoots::for_project_id(project_id) {
        Ok(roots) => {
            let locks = discover_render_locks(&roots)?;
            let project_title = project_title_from_info(&roots);
            let comps = store.list_compositions(project_id)?;
            let snap = scan_project_code_artifacts_at(&roots, &project_title, &comps, true, false, locks)?;
            let active_locks = !snap.render_lock_files.is_empty();
            if active_locks {
                blockers.push(json!({
                    "gate": "code_artefacts",
                    "code": "ACTIVE_RENDER_LOCK",
                    "message": "Un bail ou verrou de rendu actif bloque la porte finale."
                }));
            }
            json!({
                "checked": true,
                "active_render_lock": active_locks,
                "render_lock_files": snap.render_lock_files,
                "artifact_count": snap.artifacts.len(),
                "metrics": snap.metrics,
            })
        }
        Err(err) => json!({
            "checked": false,
            "warning": err,
        }),
    };

    let passed = blockers.is_empty();
    let payload = json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "composition_id": composition_id,
        "scope_act_id": act_id,
        "strict": strict,
        "passed": passed,
        "blockers": blockers,
        "script_visuals": script_visuals_report,
        "text_audio_summary": text_audio_summary,
        "retention": {
            "ok": retention.ok,
            "retention_score": retention.retention_score,
            "verdict": retention.verdict,
            "hotspot_count": retention.hotspots.len(),
        },
        "code_artefacts": locks_summary,
    });
    print_json(&payload)?;

    if enforce && !passed {
        return Err(format!(
            "Porte de livraison bloquée ({} blocage(s)).",
            payload["blockers"].as_array().map_or(0, Vec::len)
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionAsset, CompositionAssetKind, CompositionTrack, ImageClip,
        ScriptVisualDocument, ScriptVisualPassage, VisualBeatRole, VisualTargetMedium,
    };

    fn fixture_composition_with_stills() -> Composition {
        let mut comp = Composition::blank("proj-pipe", "Montage Test");
        comp.width = 1920;
        comp.height = 1080;
        comp.fps_num = 30;
        comp.fps_den = 1;
        comp.tracks.push(CompositionTrack {
            track_id: "track-v1".to_owned(),
            name: "Images".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
        for i in 0..3 {
            let asset_id = format!("asset-{i}");
            comp.assets.push(CompositionAsset {
                asset_id: asset_id.clone(),
                kind: CompositionAssetKind::Image,
                name: format!("img-{i}.png"),
                path: format!("C:/tmp/img-{i}.png"),
                sha256: format!("{:064x}", i + 1),
                duration_us: 5_000_000,
                width: 1920,
                height: 1080,
                fps_num: 30,
                fps_den: 1,
                waveform_path: None,
                source_path: None,
            });
            comp.image_clips.push(ImageClip {
                clip_id: format!("img-{i}"),
                asset_id,
                track_id: "track-v1".to_owned(),
                start_us: (i as i64) * 5_000_000,
                duration_us: 5_000_000,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            });
        }
        comp
    }

    fn fixture_doc() -> ScriptVisualDocument {
        let mut doc = ScriptVisualDocument::new_for_composition("proj-pipe", None);
        doc.passages.push(ScriptVisualPassage {
            passage_id: "p-1".to_owned(),
            start_char: 0,
            end_char: 6,
            text: "Test 1".to_owned(),
            meaning: String::new(),
            intent: String::new(),
            act_id: "acte-01".to_owned(),
            act_label: "Acte 1".to_owned(),
            visual_role: VisualBeatRole::ArchiveProof,
            target_medium: VisualTargetMedium::LocalImage,
            recommended_skill: String::new(),
            visual_brief: "Brief".to_owned(),
            script_sha256: String::new(),
            word_cues: Vec::new(),
            start_us: Some(0),
            end_us: Some(15_000_000),
            timing_basis: None,
            decision: crate::editing_studio::VisualDecision::default(),
            needs_review: false,
            timing_needs_review: false,
            linked_text_passage_id: None,
            contract: Default::default(),
        });
        doc
    }

    #[test]
    fn animate_stills_clears_static_image_errors_in_script_visuals_and_retention() {
        let mut comp = fixture_composition_with_stills();
        let doc = fixture_doc();

        let before = evaluate_script_visuals(&doc, Some(&comp), &[], None, false);
        assert!(
            before.errors.iter().any(|e| e.code == "STATIC_IMAGE_FORBIDDEN"),
            "expected STATIC_IMAGE_FORBIDDEN before animate-stills"
        );
        let retention_before = audit_composition_retention_with_config(
            &comp,
            &crate::editing_studio::retention_audit::RetentionAuditConfig::default(),
        );
        assert!(
            retention_before
                .hotspots
                .iter()
                .any(|h| h.code == "STATIC_HOLD_TOO_LONG"),
            "expected STATIC_HOLD_TOO_LONG before animate-stills, got {:?}",
            retention_before.hotspots
        );
        assert!(
            retention_before
                .hotspots
                .iter()
                .any(|h| h.code == "WEAK_HOOK"),
            "expected WEAK_HOOK before animate-stills, got {:?}",
            retention_before.hotspots
        );

        let req = AnimateStillsRequest {
            project_id: comp.project_id.clone(),
            composition_id: comp.composition_id.clone(),
            expected_revision: comp.revision,
            act_id: None,
            track_id: None,
            clip_ids: None,
            intensity: 1.0,
            overwrite_existing: false,
            dry_run: false,
        };
        let (outcome, _) = plan_and_apply_animate_stills(&mut comp, &req, None, false)
            .expect("animate-stills should succeed");
        assert!(!outcome.dry_run);
        assert_eq!(outcome.animated_clip_count, 3);
        let presets: HashSet<&str> = outcome.assignments.iter().map(|a| a.preset).collect();
        assert_eq!(presets.len(), 3, "three consecutive clips must receive 3 distinct presets");

        let after = evaluate_script_visuals(&doc, Some(&comp), &[], None, false);
        assert!(
            !after.errors.iter().any(|e| e.code == "STATIC_IMAGE_FORBIDDEN"),
            "expected zero STATIC_IMAGE_FORBIDDEN after animate-stills, got {:?}",
            after.errors
        );
        for i in 0..3 {
            assert!(
                comp.keyframes.iter().any(|k| k.clip_id == format!("img-{i}")),
                "retention_audit expects keyframes on img-{i}"
            );
        }
        let retention_after = audit_composition_retention_with_config(
            &comp,
            &crate::editing_studio::retention_audit::RetentionAuditConfig::default(),
        );
        assert!(
            !retention_after
                .hotspots
                .iter()
                .any(|h| matches!(
                    h.code.as_str(),
                    "STATIC_HOLD_TOO_LONG" | "WEAK_HOOK" | "SLOW_OPENING_HOOK"
                )),
            "expected no static/weak-hook/slow-opening hotspot after animate-stills, got {:?}",
            retention_after.hotspots
        );
    }

    #[test]
    fn animate_stills_dry_run_does_not_mutate_composition() {
        let mut comp = fixture_composition_with_stills();
        let before_kf = comp.keyframes.len();
        let req = AnimateStillsRequest {
            project_id: comp.project_id.clone(),
            composition_id: comp.composition_id.clone(),
            expected_revision: comp.revision,
            act_id: None,
            track_id: None,
            clip_ids: None,
            intensity: 1.0,
            overwrite_existing: false,
            dry_run: true,
        };
        let (outcome, _) = plan_and_apply_animate_stills(&mut comp, &req, None, true)
            .expect("dry-run should succeed");
        assert!(outcome.dry_run);
        assert_eq!(outcome.animated_clip_count, 3);
        assert_eq!(outcome.keyframe_operations_applied, 0);
        assert_eq!(comp.keyframes.len(), before_kf);
    }
}
