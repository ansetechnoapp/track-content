//! Assemblage des tranches reçues et avancement vidéo par vidéo.
//!
//! Une mission n'est close que lorsque CHAQUE vidéo est décrite en entier. Ce module dit ce qui
//! est reçu, ce qui manque, et écrit `report.json` / `report.md` pour chaque vidéo terminée.

use super::contract::{
    AssembledVisionReport, AudioBreakdown, HookSecondEntry, MissionKind, NarrativeSummary,
    PartKind, RetentionBreakdown, ShotBreakdown, StyleBreakdown, SurpassMatrixEntry,
    VISION_SCHEMA_VERSION, ViewingMeta, VisionReportPartPayload, render_report_markdown,
};
use super::facts::{LocalVideoFacts, facts_for_video};
use super::store::{VisionMissionRecord, VisionMissionStore};
use super::validate::{
    HOOK_END_MS, ValidationOutcome, ValidationReport, hook_is_complete, merge_intervals,
    validate_assembled_report, window_is_covered,
};
use super::{VisionError, VisionResult, database_error, now_ms, serialization_error, sha256_hex};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

/// Au-delà de 4 minutes, la vidéo est lue par tranches pour garder un rapport détaillé.
pub const SLICE_MS: i64 = 240_000;
/// Une fin plus courte que cela est rattachée à la tranche précédente.
const MIN_TAIL_MS: i64 = 30_000;

/// Une lecture à demander : une vidéo, une plage, un nom de tranche.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisionPass {
    pub video_ref: String,
    pub part_key: String,
    pub part_kind: PartKind,
    pub range_start_ms: i64,
    /// `0` : durée inconnue, la vidéo entière est demandée.
    pub range_end_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoProgress {
    pub video_ref: String,
    pub complete: bool,
    pub parts_received: usize,
    pub validation: ValidationReport,
    pub missing_passes: Vec<VisionPass>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionProgress {
    pub complete: bool,
    pub videos_complete: usize,
    pub videos_total: usize,
    pub videos: Vec<VideoProgress>,
}

impl MissionProgress {
    pub fn missing_passes(&self) -> Vec<VisionPass> {
        self.videos
            .iter()
            .flat_map(|video| video.missing_passes.iter().cloned())
            .collect()
    }

    pub fn summary_fr(&self) -> String {
        if self.complete {
            return format!("{} vidéo(s) sur {} validée(s).", self.videos_complete, self.videos_total);
        }
        let missing: Vec<String> = self
            .videos
            .iter()
            .filter(|video| !video.complete)
            .map(|video| {
                let keys: Vec<&str> =
                    video.missing_passes.iter().map(|p| p.part_key.as_str()).collect();
                format!("{} ({})", video.video_ref, keys.join(", "))
            })
            .collect();
        format!(
            "{} vidéo(s) sur {} validée(s). Manque : {}.",
            self.videos_complete,
            self.videos_total,
            missing.join(" ; ")
        )
    }
}

/// Lectures nécessaires pour couvrir une vidéo entière.
pub fn required_passes(kind: MissionKind, video_ref: &str, duration_ms: i64) -> Vec<VisionPass> {
    let pass = |key: String, part_kind: PartKind, start: i64, end: i64| VisionPass {
        video_ref: video_ref.to_owned(),
        part_key: key,
        part_kind,
        range_start_ms: start,
        range_end_ms: end,
    };
    let hook_end = if duration_ms > 0 {
        duration_ms.min(HOOK_END_MS)
    } else {
        HOOK_END_MS
    };
    let mut passes = vec![pass("01-hook".to_owned(), PartKind::Hook, 0, hook_end)];
    if kind == MissionKind::Hook30sGate {
        return passes;
    }
    if duration_ms <= SLICE_MS {
        passes.push(pass("00-global".to_owned(), PartKind::Global, 0, duration_ms.max(0)));
        return passes;
    }
    let mut start = 0;
    while start < duration_ms {
        let mut end = (start + SLICE_MS).min(duration_ms);
        if duration_ms - end < MIN_TAIL_MS {
            end = duration_ms;
        }
        passes.push(pass(
            format!("tranche-{:04}-{:04}", start / 1_000, end / 1_000),
            PartKind::Slice,
            start,
            end,
        ));
        start = end;
    }
    passes
}

struct StoredPart {
    payload: VisionReportPartPayload,
    partial: bool,
}

/// La description la plus fine gagne quand deux tranches racontent le même instant.
const fn detail_rank(kind: PartKind) -> u8 {
    match kind {
        PartKind::Hook => 0,
        PartKind::Slice => 1,
        PartKind::Global => 2,
        PartKind::Synthesis => 3,
    }
}

fn uncovered_ms(start: i64, end: i64, covered: &[(i64, i64)]) -> i64 {
    let overlap: i64 = covered
        .iter()
        .map(|(s, e)| (end.min(*e) - start.max(*s)).max(0))
        .sum();
    (end - start) - overlap
}

fn push_unique(target: &mut Vec<String>, items: Vec<String>) {
    for item in items {
        if !item.trim().is_empty() && !target.contains(&item) {
            target.push(item);
        }
    }
}

/// Retire d'une tranche incomplète les instants dont le code de preuve n'a pas été lu.
fn drop_unproven_moments(part: &mut VisionReportPartPayload, facts: &LocalVideoFacts) {
    let unseen: Vec<(i64, i64)> = facts
        .control_codes
        .iter()
        .filter(|window| {
            !part
                .viewing
                .control_codes_seen
                .iter()
                .any(|code| code.trim().eq_ignore_ascii_case(&window.code))
        })
        .map(|window| (window.start_ms, window.end_ms))
        .collect();
    let is_unseen = |at: i64| unseen.iter().any(|(s, e)| at >= *s && at < *e);
    part.shots.retain(|shot| !is_unseen((shot.start_ms + shot.end_ms) / 2));
    part.hook_seconds.retain(|entry| !is_unseen(i64::from(entry.second) * 1_000));
}

impl VisionMissionStore {
    /// Tranches exploitables d'une vidéo, de la plus récente à la plus ancienne. Une version plus
    /// récente et acceptée de la même tranche remplace l'ancienne.
    fn usable_parts(
        &self,
        mission: &VisionMissionRecord,
        video_ref: &str,
    ) -> VisionResult<Vec<StoredPart>> {
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT payload_json, status FROM vision_mission_parts
                 WHERE mission_id = ?1 AND video_ref = ?2 AND status IN ('accepted', 'partial')
                 ORDER BY created_at_ms DESC, rowid DESC",
            )
            .map_err(database_error)?;
        let rows = stmt
            .query_map(params![mission.mission_id, video_ref], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(database_error)?;
        let mut parts: Vec<StoredPart> = Vec::new();
        for row in rows {
            let (raw, status) = row.map_err(database_error)?;
            let payload: VisionReportPartPayload =
                serde_json::from_str(raw.trim_start_matches('\u{feff}'))
                    .map_err(serialization_error)?;
            let partial = status == "partial";
            let replaced = parts.iter().any(|newer| {
                newer.payload.part_key == payload.part_key
                    && newer.payload.range_start_ms <= payload.range_start_ms
                    && newer.payload.range_end_ms >= payload.range_end_ms
                    && (!newer.partial || partial)
            });
            if !replaced {
                parts.push(StoredPart { payload, partial });
            }
        }
        Ok(parts)
    }

    pub fn assemble_video_report(
        &self,
        mission: &VisionMissionRecord,
        video_ref: &str,
    ) -> VisionResult<AssembledVisionReport> {
        let mut parts = self.usable_parts(mission, video_ref)?;
        if let Some(video) = mission.videos.iter().find(|v| v.video_ref == video_ref) {
            let facts = facts_for_video(&mission.facts, video);
            for part in parts.iter_mut().filter(|part| part.partial) {
                drop_unproven_moments(&mut part.payload, &facts);
            }
        }
        let one_mechanism_per_creator = mission.facts.distinct_reference_creators >= 3;
        Ok(merge_parts(
            mission,
            video_ref,
            parts.into_iter().map(|part| part.payload).collect(),
            one_mechanism_per_creator,
        ))
    }

    pub fn mission_progress(&self, mission: &VisionMissionRecord) -> VisionResult<MissionProgress> {
        let mut videos = Vec::with_capacity(mission.videos.len());
        for video in &mission.videos {
            let report = self.assemble_video_report(mission, &video.video_ref)?;
            let mut facts = facts_for_video(&mission.facts, video);
            let known_duration = facts.expected_duration_ms;
            if known_duration <= 0 {
                // Durée absente du catalogue : seule la plage annoncée par le rapport fait foi.
                facts.expected_duration_ms = observed_end_ms(&report);
            }
            let validation = validate_assembled_report(&report, &facts);
            // Durée inconnue : un Hook parfait ne dit rien de la suite, il faut la passe globale.
            let end_unproven = known_duration <= 0
                && mission.mission_kind != MissionKind::Hook30sGate
                && !self
                    .usable_parts(mission, &video.video_ref)?
                    .iter()
                    .any(|part| part.payload.part_kind == PartKind::Global);
            let complete = validation.outcome == ValidationOutcome::Accepted && !end_unproven;
            let missing_passes = if complete {
                Vec::new()
            } else if end_unproven {
                required_passes(mission.mission_kind, &video.video_ref, known_duration)
                    .into_iter()
                    .filter(|pass| {
                        pass.part_kind != PartKind::Hook
                            || report.hook_seconds.is_empty()
                            || !hook_is_complete(&report, &facts)
                    })
                    .collect()
            } else {
                missing_passes(mission.mission_kind, &report, &facts, known_duration)
            };
            videos.push(VideoProgress {
                video_ref: video.video_ref.clone(),
                complete,
                parts_received: report.part_keys.len(),
                validation,
                missing_passes,
            });
        }
        let videos_complete = videos.iter().filter(|video| video.complete).count();
        Ok(MissionProgress {
            complete: !videos.is_empty() && videos_complete == videos.len(),
            videos_complete,
            videos_total: videos.len(),
            videos,
        })
    }

    /// Écrit `<output_dir>/<missionId>/<videoRef>/report.{json,md}` pour les vidéos terminées.
    /// Retourne l'empreinte et le chemin à enregistrer : le fichier s'il n'y a qu'une vidéo,
    /// sinon le dossier de la mission.
    pub(super) fn write_completed_reports(
        &self,
        mission: &VisionMissionRecord,
        progress: &MissionProgress,
        output_dir: Option<&Path>,
    ) -> VisionResult<(String, String)> {
        let io = |error: std::io::Error| VisionError::new("io_error", error.to_string());
        let mut digests = Vec::new();
        let mut path = String::new();
        let mut folders = HashSet::new();
        for video in progress.videos.iter().filter(|video| video.complete) {
            let report = self.assemble_video_report(mission, &video.video_ref)?;
            let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
            digests.push(sha256_hex(json.as_bytes()));
            let Some(dir) = output_dir else { continue };
            let mission_dir = dir.join(&mission.mission_id);
            let mut folder = sanitize_segment(&video.video_ref);
            if !folders.insert(folder.clone()) {
                // Deux références différentes peuvent donner le même nom de dossier.
                folder = format!("{folder}_{}", &sha256_hex(video.video_ref.as_bytes())[..8]);
                folders.insert(folder.clone());
            }
            let target = mission_dir.join(folder);
            std::fs::create_dir_all(&target).map_err(io)?;
            let json_path = target.join("report.json");
            std::fs::write(&json_path, json.as_bytes()).map_err(io)?;
            std::fs::write(target.join("report.md"), render_report_markdown(&report)).map_err(io)?;
            path = if progress.videos_total == 1 {
                json_path.to_string_lossy().into_owned()
            } else {
                mission_dir.to_string_lossy().into_owned()
            };
        }
        let digest = match digests.as_slice() {
            [single] => single.clone(),
            many => sha256_hex(many.join("\n").as_bytes()),
        };
        Ok((digest, path))
    }
}

fn observed_end_ms(report: &AssembledVisionReport) -> i64 {
    let shots = report.shots.iter().map(|shot| shot.end_ms);
    let ranges = report.viewing.ranges_ms.iter().map(|range| range[1]);
    shots.chain(ranges).max().unwrap_or(0)
}

fn missing_passes(
    kind: MissionKind,
    report: &AssembledVisionReport,
    facts: &LocalVideoFacts,
    known_duration_ms: i64,
) -> Vec<VisionPass> {
    let all = required_passes(kind, &report.video_ref, known_duration_ms);
    if kind == MissionKind::Hook30sGate {
        return all;
    }
    let missing: Vec<VisionPass> = all
        .iter()
        .filter(|pass| match pass.part_kind {
            PartKind::Hook => !hook_is_complete(report, facts) || report.hook_seconds.is_empty(),
            _ => {
                let end = if pass.range_end_ms > 0 {
                    pass.range_end_ms
                } else {
                    facts.expected_duration_ms
                };
                !window_is_covered(report, facts, pass.range_start_ms, end)
            }
        })
        .cloned()
        .collect();
    if !missing.is_empty() {
        return missing;
    }
    // Tout est couvert, mais il manque une rubrique d'ensemble (ex. `verticalNotes`).
    vec![VisionPass {
        video_ref: report.video_ref.clone(),
        part_key: "00-global".to_owned(),
        part_kind: PartKind::Global,
        range_start_ms: 0,
        range_end_ms: known_duration_ms.max(0),
    }]
}

fn merge_parts(
    mission: &VisionMissionRecord,
    video_ref: &str,
    mut parts: Vec<VisionReportPartPayload>,
    one_mechanism_per_creator: bool,
) -> AssembledVisionReport {
    // Tri stable : à finesse égale, la tranche la plus récente reste devant.
    parts.sort_by_key(|part| detail_rank(part.part_kind));

    let mut viewing = ViewingMeta::default();
    let mut codes_seen = BTreeSet::new();
    let mut hook_by_second: BTreeMap<u32, HookSecondEntry> = BTreeMap::new();
    let mut shots: Vec<ShotBreakdown> = Vec::new();
    let mut shot_ids = HashSet::new();
    let mut covered: Vec<(i64, i64)> = Vec::new();
    for part in &parts {
        if viewing.model.is_empty() {
            viewing.model.clone_from(&part.viewing.model);
        }
        viewing.fps_sampled = viewing.fps_sampled.max(part.viewing.fps_sampled);
        viewing.audio_heard |= part.viewing.audio_heard;
        viewing.ranges_ms.extend(part.viewing.ranges_ms.iter().copied());
        if part.part_kind != PartKind::Synthesis {
            viewing.ranges_ms.push([part.range_start_ms, part.range_end_ms]);
        }
        codes_seen.extend(part.viewing.control_codes_seen.iter().cloned());
        for entry in &part.hook_seconds {
            hook_by_second.entry(entry.second).or_insert_with(|| entry.clone());
        }
        let mut added = Vec::new();
        for shot in &part.shots {
            let length = shot.end_ms - shot.start_ms;
            if !covered.is_empty()
                && uncovered_ms(shot.start_ms, shot.end_ms, &covered) <= 250.min(length / 2)
            {
                continue;
            }
            let mut shot = shot.clone();
            if !shot_ids.insert(shot.id.clone()) {
                shot.id = format!("{}:{}", part.part_key, shot.id);
                shot_ids.insert(shot.id.clone());
            }
            added.push((shot.start_ms, shot.end_ms));
            shots.push(shot);
        }
        covered.extend(added);
        covered = merge_intervals(std::mem::take(&mut covered));
    }
    viewing.control_codes_seen = codes_seen.into_iter().collect();
    viewing.ranges_ms.retain(|range| range[1] > range[0]);
    viewing.ranges_ms.sort_unstable();
    viewing.ranges_ms.dedup();
    shots.sort_by_key(|shot| (shot.start_ms, shot.end_ms));

    // Les textes d'ensemble se lisent dans l'ordre de la vidéo.
    parts.sort_by_key(|part| (part.range_start_ms, detail_rank(part.part_kind)));
    let mut audio = AudioBreakdown::default();
    let mut voice_notes = Vec::new();
    let mut style = StyleBreakdown::default();
    let mut retention = RetentionBreakdown::default();
    let mut surpass_entries: Vec<SurpassMatrixEntry> = Vec::new();
    let mut corrections = Vec::new();
    let mut unknowns = Vec::new();
    let mut vertical_notes = None;
    let mut part_keys = Vec::new();
    let narrative = merge_narratives(&parts);
    for part in parts {
        part_keys.push(part.part_key);
        if let Some(a) = part.audio {
            push_unique(&mut voice_notes, vec![a.voice_pacing_notes]);
            push_unique(&mut audio.music_cues, a.music_cues);
            push_unique(&mut audio.sfx_cues, a.sfx_cues);
        }
        if let Some(s) = part.style {
            if style.fonts_impression.is_empty() {
                style.fonts_impression = s.fonts_impression;
            }
            if style.density.is_empty() {
                style.density = s.density;
            }
            if style.focal_point_discipline.is_empty() {
                style.focal_point_discipline = s.focal_point_discipline;
            }
            push_unique(&mut style.palette, s.palette);
        }
        if let Some(r) = part.retention {
            push_unique(&mut retention.open_loops, r.open_loops);
            push_unique(&mut retention.closed_loops, r.closed_loops);
            push_unique(&mut retention.rehooks, r.rehooks);
            push_unique(&mut retention.weak_moments, r.weak_moments);
        }
        for entry in part.surpass_entries {
            let creator = entry.source_creator.trim().to_lowercase();
            let duplicate = surpass_entries.iter().any(|known| {
                known.source_creator.trim().to_lowercase() == creator
                    && (one_mechanism_per_creator || known.mechanism == entry.mechanism)
            });
            if !duplicate {
                surpass_entries.push(entry);
            }
        }
        for item in part.corrections {
            if !corrections.contains(&item) {
                corrections.push(item);
            }
        }
        for item in part.unknowns {
            if !unknowns.contains(&item) {
                unknowns.push(item);
            }
        }
        if vertical_notes.is_none() {
            vertical_notes = part.vertical_notes;
        }
    }
    audio.voice_pacing_notes = voice_notes.join(" ");
    corrections.sort_by_key(|item| (item.severity, item.start_ms));

    AssembledVisionReport {
        schema_version: VISION_SCHEMA_VERSION,
        mission_id: mission.mission_id.clone(),
        video_ref: video_ref.to_owned(),
        mission_kind: mission.mission_kind,
        assembled_at_ms: now_ms(),
        part_keys,
        viewing,
        narrative,
        hook_seconds: hook_by_second.into_values().collect(),
        shots,
        audio,
        style,
        retention,
        surpass_entries,
        corrections,
        unknowns,
        vertical_notes,
    }
}

/// Le récit d'ensemble vient de la synthèse ou de la passe globale ; sinon il est recomposé
/// tranche après tranche, sans en perdre une.
fn merge_narratives(parts: &[VisionReportPartPayload]) -> NarrativeSummary {
    let overall = |part: &&VisionReportPartPayload| {
        matches!(part.part_kind, PartKind::Global | PartKind::Synthesis)
    };
    let mut merged = NarrativeSummary::default();
    for narrative in parts.iter().filter(overall).filter_map(|part| part.narrative.as_ref()) {
        if merged.promise.is_empty() {
            merged.promise.clone_from(&narrative.promise);
        }
        if merged.acts.is_empty() {
            merged.acts.clone_from(&narrative.acts);
        }
        if merged.continuous_summary.is_empty() {
            merged.continuous_summary.clone_from(&narrative.continuous_summary);
        }
    }
    let (no_acts, no_summary) = (merged.acts.is_empty(), merged.continuous_summary.is_empty());
    let mut summaries = Vec::new();
    for narrative in parts
        .iter()
        .filter(|part| !overall(part))
        .filter_map(|part| part.narrative.as_ref())
    {
        if merged.promise.is_empty() {
            merged.promise.clone_from(&narrative.promise);
        }
        if no_acts {
            push_unique(&mut merged.acts, narrative.acts.clone());
        }
        push_unique(&mut summaries, vec![narrative.continuous_summary.clone()]);
    }
    if no_summary {
        merged.continuous_summary = summaries.join(" ");
    }
    merged
}

fn sanitize_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    if cleaned.is_empty() {
        "video".to_owned()
    } else {
        cleaned.chars().take(64).collect()
    }
}
