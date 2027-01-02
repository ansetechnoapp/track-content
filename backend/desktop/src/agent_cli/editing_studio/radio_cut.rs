//! Macro native `editing-studio pipeline radio-cut` :
//! Importe une voix off validée, parse le SRT (ou répartit le script proportionnellement),
//! crée/met à jour la chronologie et initialise les passages `script-visuals` alignés.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::timeline::find_composition;
use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
#[cfg(not(test))]
use crate::editing_studio::write_guard::begin_timeline_write;
use crate::editing_studio::write_guard::notify_agent_write;
use crate::editing_studio::{
    AudioClip, AudioClipKind, Composition, CompositionAspectRatio, CompositionAssetKind,
    CompositionTrack, ScriptVisualDocument, ScriptVisualPassage, ScriptVisualSource, StudioStore,
    VisualBeatRole, VisualDecision, VisualTargetMedium, VisualTimingBasis,
    import_composition_asset_with_id_from_store, refresh_voice_reference_in_document,
};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RadioCutRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    #[serde(default)]
    pub expected_revision: Option<u64>,
    #[serde(default)]
    pub composition_name: Option<String>,
    #[serde(default)]
    pub aspect_ratio: Option<CompositionAspectRatio>,
    pub audio_path: PathBuf,
    #[serde(default)]
    pub srt_path: Option<PathBuf>,
    #[serde(default)]
    pub script_text: Option<String>,
    #[serde(default)]
    pub voice_track_id: Option<String>,
    #[serde(default = "default_act_id")]
    pub act_id: String,
    #[serde(default = "default_act_label")]
    pub act_label: String,
    #[serde(default = "default_max_beat_sec")]
    pub max_beat_sec: f64,
    #[serde(default = "default_true")]
    pub sync_script_visuals: bool,
    #[serde(default)]
    pub dry_run: bool,
}

fn default_act_id() -> String {
    "acte-01".to_owned()
}
fn default_act_label() -> String {
    "Acte 1".to_owned()
}
fn default_max_beat_sec() -> f64 {
    6.0
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct TimedCue {
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
}

fn parse_srt_timestamp_us(raw: &str) -> Result<i64, String> {
    let trimmed = raw.trim().replace('.', ",");
    let (hms, ms_str) = trimmed
        .split_once(',')
        .ok_or_else(|| format!("Horodatage SRT invalide : « {raw} »"))?;
    let mut parts = hms.split(':');
    let hours: i64 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("Heures SRT invalides : « {raw} »"))?;
    let minutes: i64 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("Minutes SRT invalides : « {raw} »"))?;
    let seconds: i64 = parts
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| format!("Secondes SRT invalides : « {raw} »"))?;
    let ms: i64 = ms_str
        .parse()
        .map_err(|_| format!("Millisecondes SRT invalides : « {raw} »"))?;
    if !(0..60).contains(&minutes) || !(0..60).contains(&seconds) || !(0..1000).contains(&ms) {
        return Err(format!("Horodatage SRT hors plage : « {raw} »"));
    }
    Ok((((hours * 3600 + minutes * 60 + seconds) * 1000) + ms) * 1000)
}

pub fn parse_srt_cues(content: &str) -> Result<Vec<TimedCue>, String> {
    let clean = content.strip_prefix('\u{feff}').unwrap_or(content);
    let normalized = clean.replace("\r\n", "\n").replace('\r', "\n");
    let mut cues = Vec::new();
    for block in normalized.split("\n\n") {
        let lines: Vec<&str> = block.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.is_empty() {
            continue;
        }
        let timing_idx = lines
            .iter()
            .position(|l| l.contains("-->"))
            .ok_or_else(|| format!("Bloc SRT sans flèche temporelle : {}", lines[0]))?;
        let (start_raw, end_raw) = lines[timing_idx]
            .split_once("-->")
            .ok_or_else(|| format!("Ligne temporelle SRT invalide : {}", lines[timing_idx]))?;
        let start_us = parse_srt_timestamp_us(start_raw)?;
        let end_us = parse_srt_timestamp_us(end_raw)?;
        if end_us <= start_us {
            return Err(format!("Borne SRT invalide ({start_us} >= {end_us})."));
        }
        let text = lines[timing_idx + 1..].join(" ").trim().to_owned();
        if !text.is_empty() {
            cues.push(TimedCue {
                start_us,
                end_us,
                text,
            });
        }
    }
    if cues.is_empty() {
        return Err("Le fichier SRT ne contient aucun sous-titre exploitable.".to_owned());
    }
    Ok(cues)
}

pub fn distribute_script_passages(script: &str, duration_us: i64) -> Vec<TimedCue> {
    let mut segments = Vec::new();
    let mut current = String::new();
    for ch in script.replace("\r\n", "\n").chars() {
        current.push(ch);
        if matches!(ch, '.' | '!' | '?' | '\n') {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                segments.push(trimmed.to_owned());
            }
            current.clear();
        }
    }
    let tail = current.trim();
    if !tail.is_empty() {
        segments.push(tail.to_owned());
    }
    if segments.is_empty() || duration_us <= 0 {
        return Vec::new();
    }

    let weights: Vec<usize> = segments
        .iter()
        .map(|s| s.split_whitespace().count().max(1))
        .collect();
    let total_weight: usize = weights.iter().sum::<usize>().max(1);
    let total_segments = segments.len();
    let mut cursor_us = 0i64;
    let mut cues = Vec::with_capacity(total_segments);
    for (idx, (text, weight)) in segments.into_iter().zip(weights).enumerate() {
        let end_us = if idx + 1 == total_segments {
            duration_us
        } else {
            let span = ((i128::from(duration_us) * (weight as i128)) / (total_weight as i128)) as i64;
            (cursor_us + span.max(1)).min(duration_us)
        };
        if end_us > cursor_us {
            cues.push(TimedCue {
                start_us: cursor_us,
                end_us,
                text,
            });
            cursor_us = end_us;
        }
    }
    cues
}

pub fn find_long_beats(cues: &[TimedCue], max_beat_sec: f64) -> Vec<Value> {
    let max_us = (max_beat_sec * 1_000_000.0).round() as i64;
    cues.iter()
        .enumerate()
        .filter(|(_, cue)| cue.end_us.saturating_sub(cue.start_us) > max_us)
        .map(|(idx, cue)| {
            json!({
                "index": idx + 1,
                "start_us": cue.start_us,
                "end_us": cue.end_us,
                "duration_sec": (cue.end_us - cue.start_us) as f64 / 1_000_000.0,
                "text_preview": cue.text.chars().take(80).collect::<String>(),
            })
        })
        .collect()
}

fn sha256_hex(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

pub fn cmd_radio_cut(args: &[String]) -> Result<(), String> {
    let request_path = args
        .first()
        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
        .ok_or("Usage: editing-studio pipeline radio-cut <request.json> [--dry-run]")?;
    let mut force_dry_run = false;
    for arg in &args[1..] {
        if arg == "--dry-run" {
            force_dry_run = true;
        } else {
            return Err(format!("Option inconnue pour pipeline radio-cut : {arg}"));
        }
    }

    let request: RadioCutRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if !request.max_beat_sec.is_finite() || !(1.0..=30.0).contains(&request.max_beat_sec) {
        return Err("max_beat_sec doit être compris entre 1.0 et 30.0.".to_owned());
    }
    if !request.audio_path.is_file() {
        return Err(format!(
            "Fichier audio introuvable : {}",
            request.audio_path.display()
        ));
    }

    let dry_run = force_dry_run || request.dry_run;
    let voice_track_id = request
        .voice_track_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("track-a1")
        .to_owned();

    let (parsed_srt_cues, raw_script_text, timing_basis) = if let Some(ref srt_path) = request.srt_path {
        let srt_text = fs::read_to_string(srt_path)
            .map_err(|err| format!("Impossible de lire le SRT ({}) : {err}", srt_path.display()))?;
        let cues = parse_srt_cues(&srt_text)?;
        let joined = cues
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let full_text = request
            .script_text
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(joined);
        (Some(cues), full_text, VisualTimingBasis::Imported)
    } else if let Some(ref text) = request.script_text
        && !text.trim().is_empty()
    {
        (None, text.clone(), VisualTimingBasis::Estimated)
    } else {
        return Err("Fournir au moins srt_path ou script_text pour pipeline radio-cut.".to_owned());
    };

    if dry_run {
        let cues = parsed_srt_cues
            .clone()
            .unwrap_or_else(|| distribute_script_passages(&raw_script_text, 60_000_000));
        let beats_over = find_long_beats(&cues, request.max_beat_sec);
        return print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "dry_run": true,
            "project_id": request.project_id,
            "composition_id": request.composition_id,
            "voice_track_id": voice_track_id,
            "timing_basis": timing_basis,
            "estimated_passage_count": cues.len(),
            "beats_over_max_sec": beats_over,
            "note": "Simulation sans copie média ni écriture SQLite."
        }));
    }

    let mut store = StudioStore::open()?;
    store.active_project(&request.project_id)?;

    let (mut composition, is_new_comp) = match request.composition_id.as_deref() {
        Some(cid) => {
            let comp = find_composition(&store, &request.project_id, cid)?;
            if let Some(expected) = request.expected_revision
                && comp.revision != expected
            {
                return Err(format!(
                    "Révision périmée : attendue {expected}, actuelle {}.",
                    comp.revision
                ));
            }
            (comp, false)
        }
        None => {
            let name = request
                .composition_name
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Radio cut");
            let mut comp = Composition::blank(&request.project_id, name);
            if let Some(ratio) = request.aspect_ratio {
                comp.set_aspect_ratio(ratio);
            }
            (comp, true)
        }
    };

    if !composition.tracks.iter().any(|t| t.track_id == voice_track_id) {
        composition.tracks.push(CompositionTrack {
            track_id: voice_track_id.clone(),
            name: "Voix off".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
    }

    let asset_id = Uuid::new_v4().to_string();
    let asset = import_composition_asset_with_id_from_store(
        &store,
        &request.project_id,
        &composition.composition_id,
        &request.audio_path,
        CompositionAssetKind::Audio,
        &asset_id,
    )?;
    let duration_us = asset.duration_us.max(1);
    let voice_clip_id = Uuid::new_v4().to_string();
    let before = composition.clone();
    composition.audio_clips.push(AudioClip {
        clip_id: voice_clip_id.clone(),
        asset_id: asset.asset_id.clone(),
        track_id: voice_track_id.clone(),
        kind: AudioClipKind::Voiceover,
        start_us: 0,
        source_in_us: 0,
        duration_us,
        gain: 1.0,
        fade_in_us: 0,
        fade_out_us: 0,
        narration_text: raw_script_text.clone(),
        voiceover_generation: None,
    });
    composition.assets.push(asset);

    #[cfg(not(test))]
    let write_guard = begin_timeline_write(
        &request.project_id,
        &before,
        "Import radio-cut voix off",
    )?;
    let saved = store.save_composition(&composition)?;
    #[cfg(not(test))]
    write_guard.finish(&saved);
    notify_agent_write(
        if is_new_comp { None } else { Some(&before) },
        &saved,
        "Radio cut voix off importé",
        None,
    );

    let cues = parsed_srt_cues
        .unwrap_or_else(|| distribute_script_passages(&raw_script_text, duration_us));
    let beats_over = find_long_beats(&cues, request.max_beat_sec);

    let mut document_id = None;
    let mut passage_count = 0usize;
    if request.sync_script_visuals {
        let mut doc = store
            .load_script_visual_document_for_composition(
                &request.project_id,
                Some(&saved.composition_id),
            )?
            .unwrap_or_else(|| {
                ScriptVisualDocument::new_for_composition(
                    &request.project_id,
                    Some(&saved.composition_id),
                )
            });
        let script_hash = sha256_hex(&raw_script_text);
        doc.draft_text = Some(raw_script_text.clone());
        doc.source = Some(ScriptVisualSource {
            composition_id: saved.composition_id.clone(),
            composition_revision: saved.revision,
            script_revision: saved.text_audio.script_revision,
            script_sha256: script_hash.clone(),
            text: raw_script_text.clone(),
        });
        refresh_voice_reference_in_document(&mut doc, &saved, Some(&voice_clip_id))?;

        let mut char_cursor = 0usize;
        doc.passages = cues
            .iter()
            .map(|cue| {
                let len = cue.text.chars().count();
                let start_char = char_cursor;
                let end_char = start_char + len;
                char_cursor = end_char + 1;
                ScriptVisualPassage {
                    passage_id: Uuid::new_v4().to_string(),
                    start_char,
                    end_char,
                    text: cue.text.clone(),
                    meaning: String::new(),
                    intent: String::new(),
                    act_id: request.act_id.clone(),
                    act_label: request.act_label.clone(),
                    visual_role: VisualBeatRole::Unspecified,
                    target_medium: VisualTargetMedium::Unspecified,
                    recommended_skill: String::new(),
                    visual_brief: String::new(),
                    script_sha256: script_hash.clone(),
                    word_cues: Vec::new(),
                    start_us: Some(cue.start_us.min(duration_us)),
                    end_us: Some(cue.end_us.min(duration_us)),
                    timing_basis: Some(timing_basis),
                    decision: VisualDecision::default(),
                    needs_review: false,
                    timing_needs_review: false,
                    linked_text_passage_id: None,
                    contract: Default::default(),
                }
            })
            .collect();
        passage_count = doc.passages.len();
        let saved_doc = store.save_script_visual_document(&doc)?;
        document_id = Some(saved_doc.document_id);
    }

    let next_commands = vec![
        if !beats_over.is_empty() {
            format!(
                "Découper les {} beat(s) > {:.1} s via editing-studio script-visuals edit (split_passage_into_beats).",
                beats_over.len(),
                request.max_beat_sec
            )
        } else {
            format!(
                "node tools/script-visuals-orchestrator.mjs execute-route --show-json <show.json> --folder-id <folderId> --act {} --download",
                request.act_id
            )
        },
        format!(
            "editing-studio pipeline status {} --composition-id {}",
            request.project_id, saved.composition_id
        ),
    ];

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "dry_run": false,
        "project_id": request.project_id,
        "composition_id": saved.composition_id,
        "saved_revision": saved.revision,
        "voice_track_id": voice_track_id,
        "voice_clip_id": voice_clip_id,
        "asset_id": asset_id,
        "duration_us": duration_us,
        "timing_basis": timing_basis,
        "document_id": document_id,
        "passage_count": passage_count,
        "beats_over_max_sec": beats_over,
        "next_recommended_commands": next_commands,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_srt_with_bom_crlf_and_multiline_text() {
        let srt = "\u{feff}1\r\n00:00:00,000 --> 00:00:03,500\r\nBonjour le monde\r\nLigne deux\r\n\r\n2\r\n00:00:03.500 --> 00:00:11,000\r\nBeat très long à redécouper.\r\n";
        let cues = parse_srt_cues(srt).expect("valid SRT");
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].start_us, 0);
        assert_eq!(cues[0].end_us, 3_500_000);
        assert_eq!(cues[0].text, "Bonjour le monde Ligne deux");
        assert_eq!(cues[1].end_us, 11_000_000);
        let long = find_long_beats(&cues, 6.0);
        assert_eq!(long.len(), 1);
        assert_eq!(long[0]["index"], 2);
    }

    #[test]
    fn rejects_malformed_srt_ranges() {
        let bad = "1\n00:00:05,000 --> 00:00:03,000\nInversé\n";
        assert!(parse_srt_cues(bad).is_err());
    }

    #[test]
    fn distributes_script_proportionally_across_duration() {
        let script = "Première phrase courte. Deuxième phrase un peu plus longue avec plus de mots.";
        let cues = distribute_script_passages(script, 10_000_000);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].start_us, 0);
        assert_eq!(cues[1].end_us, 10_000_000);
        assert!(cues[1].end_us - cues[1].start_us > cues[0].end_us - cues[0].start_us);
    }
}
