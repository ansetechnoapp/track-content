//! Légendes automatiques 2-clics sur whisper-cli.exe local (Lot X4 — T15)
//! et export SRT sidecar + word_timings.json (Lot MC1).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::composition::{AudioClipKind, Composition, CompositionTrack};
use super::store::StudioStore;
use super::text_audio::{TextPassage, TextRole, TextTreatment, TimingSource};
use super::text_presets::{TextPresetKind, build_preset_clip_and_treatment};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CaptionStylePreset {
    DocClean,
    KineticYellow,
    PillAccent,
    MinimalBottom,
}

impl CaptionStylePreset {
    pub fn from_str_opt(raw: Option<&str>) -> Self {
        match raw.map(str::trim).unwrap_or("doc_clean") {
            "kinetic_yellow" => Self::KineticYellow,
            "pill_accent" => Self::PillAccent,
            "minimal_bottom" => Self::MinimalBottom,
            _ => Self::DocClean,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::DocClean => "doc_clean",
            Self::KineticYellow => "kinetic_yellow",
            Self::PillAccent => "pill_accent",
            Self::MinimalBottom => "minimal_bottom",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WhisperRuntimeProbe {
    pub ready: bool,
    pub binary_path: Option<String>,
    pub model_path: Option<String>,
    pub vad_model_path: Option<String>,
    pub missing: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptionSegment {
    pub start_us: i64,
    pub end_us: i64,
    pub text: String,
}

fn find_repo_or_exe_root() -> PathBuf {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        for anc in dir.ancestors().take(5) {
            if anc.join("tools").join("whisper").exists() {
                return anc.to_path_buf();
            }
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn probe_whisper_runtime() -> WhisperRuntimeProbe {
    let root = find_repo_or_exe_root();
    let mut missing = Vec::new();

    let bin_candidate = std::env::var("WHISPER_CPP_BIN")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let p = root.join("tools").join("whisper").join("Release").join("whisper-cli.exe");
            p.is_file().then_some(p)
        });
    if bin_candidate.is_none() {
        missing.push("tools/whisper/Release/whisper-cli.exe (ou WHISPER_CPP_BIN)".to_string());
    }

    let model_candidate = std::env::var("WHISPER_MODEL_PATH")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let p = root.join("models").join("ggml-base.bin");
            p.is_file().then_some(p)
        });
    if model_candidate.is_none() {
        missing.push("models/ggml-base.bin (ou WHISPER_MODEL_PATH)".to_string());
    }

    let vad_candidate = std::env::var("WHISPER_VAD_MODEL_PATH")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .or_else(|| {
            let p = root.join("models").join("ggml-silero-v6.2.0.bin");
            p.is_file().then_some(p)
        });

    WhisperRuntimeProbe {
        ready: bin_candidate.is_some() && model_candidate.is_some(),
        binary_path: bin_candidate.map(|p| p.to_string_lossy().to_string()),
        model_path: model_candidate.map(|p| p.to_string_lossy().to_string()),
        vad_model_path: vad_candidate.map(|p| p.to_string_lossy().to_string()),
        missing,
    }
}

pub fn parse_whisper_json_segments(
    raw_json: &str,
    max_chars_per_line: usize,
) -> Result<Vec<CaptionSegment>, String> {
    let val: Value = serde_json::from_str(raw_json).map_err(|e| format!("parse whisper json: {e}"))?;
    let arr = val
        .get("transcription")
        .and_then(Value::as_array)
        .ok_or_else(|| "Champ 'transcription' absent du JSON Whisper.".to_string())?;

    let max_chars = max_chars_per_line.clamp(16, 64) * 2;
    let mut out = Vec::new();

    for item in arr {
        let from_ms = item
            .get("offsets")
            .and_then(|o| o.get("from"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let to_ms = item
            .get("offsets")
            .and_then(|o| o.get("to"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let raw_text = item.get("text").and_then(Value::as_str).unwrap_or("");
        let cleaned = raw_text
            .replace("[BLANK_AUDIO]", "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");

        if cleaned.is_empty() || to_ms <= from_ms {
            continue;
        }
        let start_us = from_ms * 1_000;
        let end_us = to_ms * 1_000;
        if cleaned.chars().count() <= max_chars {
            out.push(CaptionSegment { start_us, end_us, text: cleaned });
        } else {
            let words: Vec<&str> = cleaned.split_whitespace().collect();
            let total_words = words.len().max(1);
            let mut chunks: Vec<Vec<&str>> = Vec::new();
            let mut cur = Vec::new();
            let mut cur_len = 0usize;
            for w in words {
                let w_chars = w.chars().count();
                if !cur.is_empty() && cur_len + 1 + w_chars > max_chars {
                    chunks.push(cur);
                    cur = vec![w];
                    cur_len = w_chars;
                } else {
                    cur_len += if cur.is_empty() { w_chars } else { 1 + w_chars };
                    cur.push(w);
                }
            }
            if !cur.is_empty() {
                chunks.push(cur);
            }
            let total_dur = (end_us - start_us).max(400_000);
            let mut cursor = start_us;
            let chunk_count = chunks.len();
            for (idx, ch) in chunks.into_iter().enumerate() {
                let w_count = ch.len();
                let seg_dur = if idx + 1 == chunk_count {
                    (end_us - cursor).max(400_000)
                } else {
                    ((total_dur as f64 * (w_count as f64 / total_words as f64)).round() as i64)
                        .max(400_000)
                };
                let seg_end = (cursor + seg_dur).min(end_us.max(cursor + 400_000));
                out.push(CaptionSegment {
                    start_us: cursor,
                    end_us: seg_end,
                    text: ch.join(" "),
                });
                cursor = seg_end;
            }
        }
    }
    Ok(out)
}

fn format_srt_timestamp(us: i64) -> String {
    let total_ms = (us.max(0) / 1_000) as u64;
    let ms = total_ms % 1_000;
    let total_sec = total_ms / 1_000;
    let sec = total_sec % 60;
    let total_min = total_sec / 60;
    let min = total_min % 60;
    let hours = total_min / 60;
    format!("{hours:02}:{min:02}:{sec:02},{ms:03}")
}

/// Formate des segments en fichier SRT strict (`HH:MM:SS,mmm --> HH:MM:SS,mmm`, index 1..=N).
pub fn format_srt(segments: &[CaptionSegment]) -> String {
    let mut blocks = Vec::new();
    let mut seq = 1usize;
    for seg in segments {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let start = seg.start_us.max(0);
        let end = seg.end_us.max(start + 1_000);
        blocks.push(format!(
            "{seq}\n{} --> {}\n{text}",
            format_srt_timestamp(start),
            format_srt_timestamp(end)
        ));
        seq += 1;
    }
    if blocks.is_empty() {
        String::new()
    } else {
        format!("{}\n", blocks.join("\n\n"))
    }
}

fn extract_caption_segments_from_comp(comp: &Composition) -> Vec<CaptionSegment> {
    let cap_track_id = comp
        .tracks
        .iter()
        .find(|t| t.name == "Légendes Auto")
        .map(|t| t.track_id.as_str());

    let mut segments: Vec<CaptionSegment> = comp
        .text_clips
        .iter()
        .filter(|clip| {
            !comp.disabled_clip_ids.contains(&clip.clip_id)
                && !clip.text.trim().is_empty()
                && (cap_track_id.is_some_and(|tid| clip.track_id == tid)
                    || comp
                        .text_audio
                        .treatments
                        .iter()
                        .any(|t| t.clip_id == clip.clip_id && t.role == TextRole::Subtitle))
        })
        .map(|clip| CaptionSegment {
            start_us: clip.start_us.max(0),
            end_us: (clip.start_us + clip.duration_us).max(clip.start_us.max(0) + 1_000),
            text: clip.text.trim().to_string(),
        })
        .collect();

    if segments.is_empty() {
        segments = comp
            .text_audio
            .passages
            .iter()
            .filter(|p| !p.text.trim().is_empty())
            .map(|p| CaptionSegment {
                start_us: p.start_us.max(0),
                end_us: p.end_us.max(p.start_us.max(0) + 1_000),
                text: p.text.trim().to_string(),
            })
            .collect();
    }

    segments.sort_by_key(|s| (s.start_us, s.end_us));
    segments
}

fn word_timings_path_for(srt_path: &Path) -> PathBuf {
    let stem = srt_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("subtitles");
    let prefix = stem.strip_suffix("_subtitles").unwrap_or(stem);
    let filename = if prefix.is_empty() {
        "word_timings.json".to_string()
    } else {
        format!("{prefix}_word_timings.json")
    };
    match srt_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(filename),
        _ => PathBuf::from(filename),
    }
}

fn build_word_timings_json(composition_id: &str, segments: &[CaptionSegment]) -> (Value, usize) {
    let mut total_words = 0usize;
    let mut seg_values = Vec::with_capacity(segments.len());

    for (index, seg) in segments.iter().enumerate() {
        let text = seg.text.trim();
        if text.is_empty() {
            continue;
        }
        let start = seg.start_us.max(0);
        let end = seg.end_us.max(start + 1_000);
        let duration = end - start;
        let words: Vec<&str> = text.split_whitespace().collect();
        let total_weight: usize = words.iter().map(|w| w.chars().count().max(1)).sum::<usize>().max(1);
        let mut cursor = start;
        let mut word_entries = Vec::with_capacity(words.len());
        for (w_idx, word) in words.iter().enumerate() {
            let weight = word.chars().count().max(1);
            let w_end = if w_idx + 1 == words.len() {
                end
            } else {
                let span = ((duration as f64) * (weight as f64 / total_weight as f64)).round() as i64;
                (cursor + span.max(1_000)).min(end)
            };
            word_entries.push(json!({
                "word": word,
                "startUs": cursor,
                "endUs": w_end,
                "startSec": (cursor as f64 / 1_000_000.0 * 1000.0).round() / 1000.0,
                "endSec": (w_end as f64 / 1_000_000.0 * 1000.0).round() / 1000.0,
            }));
            cursor = w_end;
            total_words += 1;
        }
        seg_values.push(json!({
            "index": index + 1,
            "startUs": start,
            "endUs": end,
            "startSec": (start as f64 / 1_000_000.0 * 1000.0).round() / 1000.0,
            "endSec": (end as f64 / 1_000_000.0 * 1000.0).round() / 1000.0,
            "text": text,
            "words": word_entries,
        }));
    }

    let payload = json!({
        "schemaVersion": 1,
        "compositionId": composition_id,
        "segmentCount": seg_values.len(),
        "wordCount": total_words,
        "segments": seg_values,
    });
    (payload, total_words)
}

fn resolve_default_srt_path(project_id: &str, comp: &Composition) -> PathBuf {
    let filename = format!("{}_subtitles.srt", comp.composition_id);
    // Si un asset pointe sous medias/<folderId>/..., on place le sidecar dans medias/<folderId>/04_rendus/.
    for asset in &comp.assets {
        let path = Path::new(&asset.path);
        let comps: Vec<String> = path
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        if let Some(pos) = comps.iter().position(|c| c.eq_ignore_ascii_case("medias"))
            && let Some(folder_id) = comps.get(pos + 1)
            && !folder_id.is_empty()
        {
            let mut base = PathBuf::new();
            for part in &comps[..=pos + 1] {
                base.push(part);
            }
            return base.join("04_rendus").join(filename);
        }
    }
    if let Ok(root) = crate::desktop_data::root() {
        return root
            .join("editing-studio")
            .join("captions")
            .join(project_id)
            .join(filename);
    }
    find_repo_or_exe_root().join("medias").join("04_rendus").join(filename)
}

pub fn export_composition_srt_from_comp(
    comp: &Composition,
    output_path: &Path,
) -> Result<Value, String> {
    let segments = extract_caption_segments_from_comp(comp);
    if segments.is_empty() {
        return Err(
            "Aucune légende ni passage synchronisé à exporter en SRT pour cette composition."
                .to_string(),
        );
    }
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Impossible de créer le dossier SRT : {e}"))?;
    }
    let srt_content = format_srt(&segments);
    std::fs::write(output_path, srt_content.as_bytes())
        .map_err(|e| format!("Impossible d'écrire le fichier SRT : {e}"))?;

    let word_timings_path = word_timings_path_for(output_path);
    let (word_timings, word_count) = build_word_timings_json(&comp.composition_id, &segments);
    let word_timings_str = serde_json::to_string_pretty(&word_timings)
        .map_err(|e| format!("Sérialisation word_timings.json impossible : {e}"))?;
    std::fs::write(&word_timings_path, format!("{word_timings_str}\n").as_bytes())
        .map_err(|e| format!("Impossible d'écrire word_timings.json : {e}"))?;

    Ok(json!({
        "ok": true,
        "compositionId": comp.composition_id,
        "srtPath": output_path.to_string_lossy().to_string(),
        "wordTimingsPath": word_timings_path.to_string_lossy().to_string(),
        "segmentCount": segments.len(),
        "wordCount": word_count,
    }))
}

pub fn export_composition_srt(
    project_id: &str,
    composition_id: Option<&str>,
    output_path: Option<&Path>,
) -> Result<Value, String> {
    let store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };

    let target = output_path
        .map(Path::to_path_buf)
        .unwrap_or_else(|| resolve_default_srt_path(project_id, &comp));
    export_composition_srt_from_comp(&comp, &target)
}

fn ensure_captions_track(comp: &mut Composition) -> String {
    if let Some(idx) = comp.tracks.iter().position(|t| t.name == "Légendes Auto") {
        if idx > 0 {
            let track = comp.tracks.remove(idx);
            comp.tracks.insert(0, track);
        }
        return comp.tracks[0].track_id.clone();
    }
    let tid = format!("track_{}", uuid::Uuid::new_v4().simple());
    comp.tracks.insert(
        0,
        CompositionTrack {
            track_id: tid.clone(),
            name: "Légendes Auto".to_string(),
            locked: false,
            visible: true,
            muted: false,
        },
    );
    tid
}

fn style_to_preset_kind(style: CaptionStylePreset) -> TextPresetKind {
    match style {
        CaptionStylePreset::DocClean => TextPresetKind::Subtitle,
        CaptionStylePreset::KineticYellow => TextPresetKind::HighlightYellow,
        CaptionStylePreset::PillAccent => TextPresetKind::AccentBadge,
        CaptionStylePreset::MinimalBottom => TextPresetKind::Default,
    }
}

fn build_caption_clip_and_treatment(
    clip_id: String,
    track_id: String,
    start: i64,
    dur: i64,
    style: CaptionStylePreset,
) -> (super::composition::TextClip, Option<TextTreatment>) {
    if style == CaptionStylePreset::MinimalBottom {
        let (mut clip, _) = build_preset_clip_and_treatment(
            clip_id.clone(),
            track_id,
            start,
            dur,
            TextPresetKind::Default,
        );
        clip.font_size_px = 46.0;
        clip.color_hex = "#FFFFFF".to_string();
        clip.y_percent = 84.0;
        clip.bold = true;
        let mut tr = TextTreatment::neutral_for_clip(&clip_id);
        tr.role = TextRole::Subtitle;
        tr.font_weight = 600;
        tr.max_width_percent = 90.0;
        return (clip, Some(tr));
    }
    let kind = style_to_preset_kind(style);
    let (mut clip, treatment) = build_preset_clip_and_treatment(clip_id, track_id, start, dur, kind);
    clip.y_percent = 84.0;
    if style == CaptionStylePreset::KineticYellow {
        clip.color_hex = "#FFD34E".to_string();
    }
    let tr = treatment.map(|mut t| {
        t.role = TextRole::Subtitle;
        t
    });
    (clip, tr)
}

pub fn insert_caption_segments_into_composition(
    comp: &mut Composition,
    segments: &[CaptionSegment],
    style: CaptionStylePreset,
    offset_us: i64,
) -> Result<Vec<String>, String> {
    let track_id = ensure_captions_track(comp);
    let mut created_ids = Vec::with_capacity(segments.len());

    for seg in segments {
        let clip_id = format!("clip_{}", uuid::Uuid::new_v4().simple());
        let start = (seg.start_us + offset_us).max(0);
        let dur = (seg.end_us - seg.start_us).max(400_000);
        let (mut clip, treatment) =
            build_caption_clip_and_treatment(clip_id.clone(), track_id.clone(), start, dur, style);
        clip.text = seg.text.clone();
        comp.text_clips.push(clip);
        if let Some(tr) = treatment {
            comp.text_audio.treatments.push(tr);
        }
        let passage: TextPassage = serde_json::from_value(json!({
            "passage_id": format!("pas_{}", uuid::Uuid::new_v4().simple()),
            "text": seg.text,
            "start_us": start,
            "end_us": start + dur,
            "timing_source": TimingSource::Imported,
            "source_clip_ids": [clip_id.clone()],
        }))
        .map_err(|e| format!("build TextPassage: {e}"))?;
        comp.text_audio.passages.push(passage);
        created_ids.push(clip_id);
    }

    Ok(created_ids)
}

fn record_sidecar_passages_into_composition(
    comp: &mut Composition,
    segments: &[CaptionSegment],
    offset_us: i64,
) -> Result<usize, String> {
    for seg in segments {
        let start = (seg.start_us + offset_us).max(0);
        let dur = (seg.end_us - seg.start_us).max(400_000);
        let passage: TextPassage = serde_json::from_value(json!({
            "passage_id": format!("pas_{}", uuid::Uuid::new_v4().simple()),
            "text": seg.text,
            "start_us": start,
            "end_us": start + dur,
            "timing_source": TimingSource::Imported,
            "source_clip_ids": [],
        }))
        .map_err(|e| format!("build TextPassage: {e}"))?;
        comp.text_audio.passages.push(passage);
    }
    Ok(segments.len())
}

pub fn apply_caption_style_batch(
    comp: &mut Composition,
    style: CaptionStylePreset,
    track_id: Option<&str>,
) -> Result<usize, String> {
    let target_tid = track_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| comp.tracks.iter().find(|t| t.name == "Légendes Auto").map(|t| t.track_id.clone()));

    let mut updated = 0usize;

    for clip in &mut comp.text_clips {
        let matches = match &target_tid {
            Some(tid) => clip.track_id == *tid,
            None => comp
                .text_audio
                .treatments
                .iter()
                .any(|t| t.clip_id == clip.clip_id && t.role == TextRole::Subtitle),
        };
        if !matches {
            continue;
        }
        let (styled, treatment) = build_caption_clip_and_treatment(
            clip.clip_id.clone(),
            clip.track_id.clone(),
            clip.start_us,
            clip.duration_us,
            style,
        );
        clip.color_hex = styled.color_hex;
        clip.font_size_px = styled.font_size_px;
        clip.y_percent = styled.y_percent;
        clip.bold = styled.bold;
        if let Some(tr) = treatment {
            if let Some(existing) = comp.text_audio.treatments.iter_mut().find(|t| t.clip_id == clip.clip_id) {
                *existing = tr;
            } else {
                comp.text_audio.treatments.push(tr);
            }
        }
        updated += 1;
    }

    Ok(updated)
}

pub fn generate_auto_captions(
    project_id: &str,
    composition_id: Option<&str>,
    language: &str,
    style: CaptionStylePreset,
    max_chars: usize,
    clip_id: Option<&str>,
) -> Result<Value, String> {
    generate_auto_captions_with_options(
        project_id,
        composition_id,
        language,
        style,
        max_chars,
        clip_id,
        false,
    )
}

pub fn generate_auto_captions_with_options(
    project_id: &str,
    composition_id: Option<&str>,
    language: &str,
    style: CaptionStylePreset,
    max_chars: usize,
    clip_id: Option<&str>,
    sidecar_only: bool,
) -> Result<Value, String> {
    let probe = probe_whisper_runtime();
    if !probe.ready {
        return Err(format!("Whisper local indisponible: {}", probe.missing.join(", ")));
    }
    let bin_path = probe.binary_path.ok_or_else(|| "whisper-cli.exe introuvable".to_string())?;
    let model_path = probe.model_path.ok_or_else(|| "Modèle ggml introuvable".to_string())?;

    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let mut comp = if let Some(cid) = composition_id.map(str::trim).filter(|s| !s.is_empty()) {
        comps.into_iter().find(|c| c.composition_id == cid).ok_or_else(|| format!("Composition introuvable: {cid}"))?
    } else {
        comps.into_iter().next().ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };

    let (asset_id, offset_us) = if let Some(cid) = clip_id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some(a) = comp.audio_clips.iter().find(|c| c.clip_id == cid) {
            (a.asset_id.clone(), a.start_us)
        } else if let Some(v) = comp.video_clips.iter().find(|c| c.clip_id == cid) {
            (v.asset_id.clone(), v.start_us)
        } else {
            return Err(format!("Clip source introuvable: {cid}"));
        }
    } else if let Some(a) = comp.audio_clips.iter().find(|c| c.kind == AudioClipKind::Voiceover) {
        (a.asset_id.clone(), a.start_us)
    } else if let Some(a) = comp.audio_clips.first() {
        (a.asset_id.clone(), a.start_us)
    } else if let Some(v) = comp.video_clips.first() {
        (v.asset_id.clone(), v.start_us)
    } else {
        return Err("Aucun clip audio ou vidéo dans la composition.".to_string());
    };

    let source_path = comp
        .assets
        .iter()
        .find(|a| a.asset_id == asset_id)
        .map(|a| a.path.clone())
        .ok_or_else(|| format!("Asset introuvable: {asset_id}"))?;

    if !std::path::Path::new(&source_path).is_file() {
        return Err(format!("Fichier source audio/vidéo introuvable: {source_path}"));
    }

    struct TempDirCleanup(PathBuf);
    impl Drop for TempDirCleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    let tmp_dir = std::env::temp_dir().join(format!("tc_whisper_{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("create tmp dir: {e}"))?;
    let _cleanup = TempDirCleanup(tmp_dir.clone());
    let wav_path = tmp_dir.join("input_16k.wav");
    let out_base = tmp_dir.join("captions");

    let ffmpeg_args = vec![
        "-y".to_string(),
        "-i".to_string(),
        source_path,
        "-ar".to_string(),
        "16000".to_string(),
        "-ac".to_string(),
        "1".to_string(),
        "-c:a".to_string(),
        "pcm_s16le".to_string(),
        wav_path.to_string_lossy().to_string(),
    ];
    crate::worker::run_scheduled_media_command("ffmpeg", &ffmpeg_args, 128 * 1024)?;

    let mut cmd = crate::system_command::background_command(&bin_path);
    cmd.args([
        "--model",
        &model_path,
        "--language",
        language,
        "--output-json",
        "--output-file",
        &out_base.to_string_lossy(),
        "--no-prints",
    ]);
    if let Some(vad) = probe.vad_model_path {
        cmd.args(["--vad", "--vad-model", &vad]);
    }
    cmd.arg(&wav_path);

    let output = cmd.output().map_err(|e| format!("whisper-cli.exe failed: {e}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&tmp_dir);
        return Err(format!("whisper-cli.exe exit {:?}", output.status.code()));
    }

    let json_path = tmp_dir.join("captions.json");
    let raw_json = std::fs::read_to_string(&json_path).map_err(|e| format!("read whisper json: {e}"))?;
    let _ = std::fs::remove_dir_all(&tmp_dir);

    let segments = parse_whisper_json_segments(&raw_json, max_chars)?;
    if sidecar_only {
        let count = record_sidecar_passages_into_composition(&mut comp, &segments, offset_us)?;
        let saved = store.save_composition(&comp)?;
        let srt_target = resolve_default_srt_path(project_id, &saved);
        let export = export_composition_srt_from_comp(&saved, &srt_target)?;
        return Ok(json!({
            "ok": true,
            "sidecarOnly": true,
            "captionCount": count,
            "clipIds": [],
            "srtPath": export.get("srtPath").cloned().unwrap_or(Value::Null),
            "wordTimingsPath": export.get("wordTimingsPath").cloned().unwrap_or(Value::Null),
            "language": language,
            "style": style.as_str(),
            "composition": saved,
        }));
    }

    let clip_ids = insert_caption_segments_into_composition(&mut comp, &segments, style, offset_us)?;
    let saved = store.save_composition(&comp)?;

    Ok(json!({
        "ok": true,
        "sidecarOnly": false,
        "captionCount": clip_ids.len(),
        "clipIds": clip_ids,
        "language": language,
        "style": style.as_str(),
        "composition": saved,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_whisper_json_cleans_and_splits_long_segments() {
        let raw = r#"{
            "transcription": [
                { "offsets": { "from": 0, "to": 1200 }, "text": " [BLANK_AUDIO] Bonjour le monde " },
                { "offsets": { "from": 1500, "to": 4500 }, "text": "Voici une phrase beaucoup trop longue pour tenir sur une seule ligne de sous titre documentaire" }
            ]
        }"#;
        let segs = parse_whisper_json_segments(raw, 20).expect("parse");
        assert!(segs.len() >= 3);
        assert_eq!(segs[0].text, "Bonjour le monde");
        assert!(segs.windows(2).all(|w| w[0].end_us <= w[1].start_us || w[0].start_us <= w[1].start_us));
    }

    #[test]
    fn insert_and_batch_style_captions_updates_treatments() {
        let mut comp = Composition::blank("proj_1", "Demo");
        let segs = vec![CaptionSegment { start_us: 0, end_us: 1_500_000, text: "Test".into() }];
        let ids = insert_caption_segments_into_composition(&mut comp, &segs, CaptionStylePreset::DocClean, 0)
            .expect("insert");
        assert_eq!(ids.len(), 1);
        assert_eq!(comp.text_audio.passages.len(), 1);
        assert_eq!(comp.text_audio.passages[0].end_us, 1_500_000);
        assert_eq!(comp.text_clips[0].y_percent, 84.0);
        let updated = apply_caption_style_batch(&mut comp, CaptionStylePreset::MinimalBottom, None)
            .expect("batch");
        assert_eq!(updated, 1);
        assert_eq!(comp.text_clips[0].y_percent, 84.0);
        assert_eq!(comp.text_audio.treatments[0].role, TextRole::Subtitle);
        assert!(comp.text_audio.treatments[0].background.is_none());
    }

    #[test]
    fn format_srt_produces_valid_timestamps_and_indices() {
        let segs = vec![
            CaptionSegment {
                start_us: 0,
                end_us: 1_500_000,
                text: "Dix mille unités par mois.".into(),
            },
            CaptionSegment {
                start_us: 3_661_250_000,
                end_us: 3_663_500_000,
                text: "Make affiche seize dollars.".into(),
            },
        ];
        let srt = format_srt(&segs);
        assert_eq!(
            srt,
            "1\n00:00:00,000 --> 00:00:01,500\nDix mille unités par mois.\n\n2\n01:01:01,250 --> 01:01:03,500\nMake affiche seize dollars.\n"
        );

        let dir = std::env::temp_dir().join(format!("tc_srt_export_{}", uuid::Uuid::new_v4()));
        let mut comp = Composition::blank("proj_srt", "Demo");
        record_sidecar_passages_into_composition(&mut comp, &segs, 0).expect("record sidecar");
        assert!(comp.text_clips.is_empty());
        let out_srt = dir.join("demo_subtitles.srt");
        let res = export_composition_srt_from_comp(&comp, &out_srt).expect("export srt");
        assert_eq!(res["ok"], true);
        assert_eq!(res["segmentCount"], 2);
        assert!(out_srt.is_file());
        let wt_path = PathBuf::from(res["wordTimingsPath"].as_str().unwrap());
        assert!(wt_path.is_file());
        let wt_json: Value =
            serde_json::from_str(&std::fs::read_to_string(&wt_path).unwrap()).unwrap();
        assert_eq!(wt_json["segmentCount"], 2);
        assert!(wt_json["wordCount"].as_u64().unwrap() >= 8);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn probe_whisper_runtime_is_honest_without_downloading() {
        let probe = probe_whisper_runtime();
        assert!(probe.ready || !probe.missing.is_empty());
    }
}
