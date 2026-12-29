//! Contrôle qualité déterministe qui refuse tout rapport creux, inventé ou hors liste d'outils.

use super::contract::{
    AssembledVisionReport, EvidenceKind, HookSecondEntry, MissionKind, PartKind,
    VisionReportPartPayload,
};
use super::facts::LocalVideoFacts;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

pub const MIN_COVERAGE_RATIO: f64 = 0.95;
pub const MAX_GAP_STANDARD_MS: i64 = 3_000;
pub const MAX_GAP_HOOK_MS: i64 = 1_000;
pub const MAX_UNKNOWN_RATIO: f64 = 0.20;
pub const CLIP_BOUNDARY_TOLERANCE_MS: i64 = 1_000;
pub const HOOK_END_MS: i64 = 30_000;

/// Manques qu'une tranche complémentaire peut combler : le contenu reçu reste utilisable.
const RECOVERABLE_CODES: [&str; 4] = [
    "MISSING_CONTROL_CODES",
    "LOW_COVERAGE",
    "TEMPORAL_GAP",
    "INCOMPLETE_HOOK_SECONDS",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationOutcome {
    Accepted,
    Partial,
    Rejected,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationIssue {
    pub code: String,
    pub blocking: bool,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidationReport {
    pub outcome: ValidationOutcome,
    pub coverage_ratio: f64,
    pub unknown_ratio: f64,
    pub missing_control_codes: Vec<String>,
    pub missing_ranges_ms: Vec<[i64; 2]>,
    pub issues: Vec<ValidationIssue>,
}

fn push_issue(
    issues: &mut Vec<ValidationIssue>,
    code: &str,
    blocking: bool,
    message: impl Into<String>,
) {
    issues.push(ValidationIssue {
        code: code.to_owned(),
        blocking,
        message: message.into(),
    });
}

fn decide_outcome(issues: &[ValidationIssue]) -> ValidationOutcome {
    let mut blocking = issues.iter().filter(|issue| issue.blocking).peekable();
    if blocking.peek().is_none() {
        ValidationOutcome::Accepted
    } else if blocking.all(|issue| RECOVERABLE_CODES.contains(&issue.code.as_str())) {
        ValidationOutcome::Partial
    } else {
        ValidationOutcome::Rejected
    }
}

/// Le Hook est décrit seconde par seconde (deux secondes de tolérance).
fn hook_seconds_complete(seconds: &[HookSecondEntry], start_ms: i64, end_ms: i64) -> bool {
    let expected = ((end_ms - start_ms).max(0) / 1_000).min(30) as usize;
    let described: HashSet<u32> = seconds
        .iter()
        .map(|entry| entry.second)
        .filter(|second| {
            let at = i64::from(*second) * 1_000;
            at >= start_ms && at < end_ms
        })
        .collect();
    expected < 5 || described.len() + 2 >= expected
}

/// Une plage du rapport assemblé est-elle vraiment décrite (plans et codes de preuve) ?
pub(super) fn window_is_covered(
    report: &AssembledVisionReport,
    facts: &LocalVideoFacts,
    start_ms: i64,
    end_ms: i64,
) -> bool {
    let shots: Vec<(i64, i64)> = report.shots.iter().map(|s| (s.start_ms, s.end_ms)).collect();
    let (ratio, gaps) = compute_gaps(start_ms, end_ms, &shots);
    let codes_seen = facts
        .control_codes
        .iter()
        .filter(|w| w.end_ms > start_ms && w.start_ms < end_ms)
        .all(|w| {
            report
                .viewing
                .control_codes_seen
                .iter()
                .any(|code| code.trim().eq_ignore_ascii_case(&w.code))
        });
    end_ms > start_ms
        && codes_seen
        && ratio >= MIN_COVERAGE_RATIO
        && gaps.iter().all(|(s, e)| e - s <= MAX_GAP_STANDARD_MS)
}

pub(super) fn hook_is_complete(report: &AssembledVisionReport, facts: &LocalVideoFacts) -> bool {
    hook_seconds_complete(
        &report.hook_seconds,
        0,
        facts.expected_duration_ms.min(HOOK_END_MS),
    )
}

pub(super) fn merge_intervals(mut intervals: Vec<(i64, i64)>) -> Vec<(i64, i64)> {
    intervals.retain(|(s, e)| e > s);
    intervals.sort_by_key(|(s, e)| (*s, *e));
    let mut merged: Vec<(i64, i64)> = Vec::new();
    for (s, e) in intervals {
        if let Some(last) = merged.last_mut()
            && s <= last.1
        {
            last.1 = last.1.max(e);
            continue;
        }
        merged.push((s, e));
    }
    merged
}

fn compute_gaps(
    range_start_ms: i64,
    range_end_ms: i64,
    covered: &[(i64, i64)],
) -> (f64, Vec<(i64, i64)>) {
    let total = (range_end_ms - range_start_ms).max(0);
    if total == 0 {
        return (1.0, Vec::new());
    }
    let clipped: Vec<(i64, i64)> = covered
        .iter()
        .map(|(s, e)| ((*s).max(range_start_ms), (*e).min(range_end_ms)))
        .filter(|(s, e)| e > s)
        .collect();
    let merged = merge_intervals(clipped);
    let mut covered_ms: i64 = 0;
    let mut gaps = Vec::new();
    let mut cursor = range_start_ms;
    for (s, e) in merged {
        if s > cursor {
            gaps.push((cursor, s));
        }
        covered_ms += e - s;
        cursor = cursor.max(e);
    }
    if cursor < range_end_ms {
        gaps.push((cursor, range_end_ms));
    }
    (covered_ms as f64 / total as f64, gaps)
}

fn is_generic_filler(text: &str) -> bool {
    let normalized = text.trim().to_lowercase();
    if normalized.chars().count() < 4 {
        return true;
    }
    const GENERIC: [&str; 6] = [
        "plan standard",
        "transition normale",
        "visuel generique",
        "visuel générique",
        "n/a",
        "rien a signaler",
    ];
    GENERIC.contains(&normalized.as_str())
}

/// Valide une tranche individuelle (`VisionReportPartPayload`) contre les faits locaux.
pub fn validate_report_part(
    part: &VisionReportPartPayload,
    facts: &LocalVideoFacts,
    mission_kind: MissionKind,
) -> ValidationReport {
    let mut issues = Vec::new();
    let mut missing_codes = Vec::new();
    let mut missing_ranges: Vec<[i64; 2]> = Vec::new();

    if part.mission_id.trim().is_empty() || part.video_ref.trim().is_empty() {
        push_issue(
            &mut issues,
            "MISSING_IDENTIFIERS",
            true,
            "missionId et videoRef sont obligatoires.",
        );
    }
    if part.viewing.model.trim().is_empty() {
        push_issue(
            &mut issues,
            "MISSING_VIEWING_MODEL",
            true,
            "Le champ viewing.model doit identifier le modèle qui a visionné la vidéo.",
        );
    }

    if part.part_kind != PartKind::Synthesis && part.range_end_ms <= part.range_start_ms {
        push_issue(
            &mut issues,
            "INVALID_RANGE",
            true,
            "rangeEndMs doit être supérieur à rangeStartMs : indiquer la plage réellement vue.",
        );
    }

    // 1. Preuve de visionnage (codes de contrôle 24 px toutes les 10 s)
    if !facts.control_codes.is_empty() && part.part_kind != PartKind::Synthesis {
        let seen_set: HashSet<String> = part
            .viewing
            .control_codes_seen
            .iter()
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| !c.is_empty())
            .collect();
        for window in &facts.control_codes {
            if window.end_ms > part.range_start_ms && window.start_ms < part.range_end_ms
                && !seen_set.contains(&window.code)
            {
                missing_codes.push(window.code.clone());
                missing_ranges.push([window.start_ms, window.end_ms]);
            }
        }
        if !missing_codes.is_empty() {
            push_issue(
                &mut issues,
                "MISSING_CONTROL_CODES",
                true,
                format!(
                    "Codes de preuve 24 px non cités ({}) : plage(s) probablement non visionnée(s).",
                    missing_codes.join(", ")
                ),
            );
        }
    }

    // 2. Couverture temporelle et trous
    let max_gap = if part.part_kind == PartKind::Hook {
        MAX_GAP_HOOK_MS
    } else {
        MAX_GAP_STANDARD_MS
    };
    let (coverage_ratio, gaps) = if part.part_kind == PartKind::Synthesis {
        (1.0, Vec::new())
    } else if part.part_kind == PartKind::Hook && part.shots.is_empty() && !part.hook_seconds.is_empty() {
        let intervals: Vec<(i64, i64)> = part
            .hook_seconds
            .iter()
            .map(|h| (i64::from(h.second) * 1_000, i64::from(h.second + 1) * 1_000))
            .collect();
        compute_gaps(part.range_start_ms, part.range_end_ms, &intervals)
    } else {
        let intervals: Vec<(i64, i64)> = part.shots.iter().map(|s| (s.start_ms, s.end_ms)).collect();
        compute_gaps(part.range_start_ms, part.range_end_ms, &intervals)
    };

    if part.part_kind != PartKind::Synthesis {
        if coverage_ratio < MIN_COVERAGE_RATIO {
            push_issue(
                &mut issues,
                "LOW_COVERAGE",
                true,
                format!(
                    "Couverture insuffisante : {:.1} % (seuil >= {:.0} %).",
                    coverage_ratio * 100.0,
                    MIN_COVERAGE_RATIO * 100.0
                ),
            );
        }
        for (gs, ge) in gaps {
            if ge - gs > max_gap {
                missing_ranges.push([gs, ge]);
                push_issue(
                    &mut issues,
                    "TEMPORAL_GAP",
                    true,
                    format!(
                        "Trou non couvert de {:.1} s ({gs}..{ge} ms, max {:.1} s).",
                        (ge - gs) as f64 / 1_000.0,
                        max_gap as f64 / 1_000.0
                    ),
                );
            }
        }
    }

    // 3. Hook seconde par seconde
    if part.part_kind == PartKind::Hook
        && !hook_seconds_complete(&part.hook_seconds, part.range_start_ms, part.range_end_ms)
    {
        push_issue(
            &mut issues,
            "INCOMPLETE_HOOK_SECONDS",
            true,
            format!(
                "Hook incomplet : {} seconde(s) décrite(s) ; il en faut une par seconde.",
                part.hook_seconds.len()
            ),
        );
    }

    // 4. Anti-remplissage (répétitions et descriptions génériques)
    if part.shots.len() >= 4 {
        let mut signatures: HashMap<String, usize> = HashMap::new();
        let mut generic_count = 0usize;
        for shot in &part.shots {
            if is_generic_filler(&shot.subject) && is_generic_filler(&shot.motion) {
                generic_count += 1;
            }
            let sig = format!(
                "{}|{}",
                shot.subject.trim().to_lowercase(),
                shot.motion.trim().to_lowercase()
            );
            *signatures.entry(sig).or_insert(0) += 1;
        }
        let max_dup = signatures.values().copied().max().unwrap_or(0);
        if generic_count * 2 >= part.shots.len() || (max_dup >= 4 && max_dup * 2 >= part.shots.len()) {
            push_issue(
                &mut issues,
                "HOLLOW_FILLER_DETECTED",
                true,
                "Rapport creux : descriptions trop génériques ou répétées entre les plans.",
            );
        }
    }

    // 5. Honnêteté (taux unknown <= 20 % et toujours justifié)
    let total_shots = part.shots.len();
    let unknown_shots = part
        .shots
        .iter()
        .filter(|s| s.evidence == EvidenceKind::Unknown)
        .count();
    let unknown_ratio = if total_shots == 0 {
        0.0
    } else {
        unknown_shots as f64 / total_shots as f64
    };
    if unknown_ratio > MAX_UNKNOWN_RATIO {
        push_issue(
            &mut issues,
            "EXCESSIVE_UNKNOWN_RATIO",
            true,
            format!(
                "Part de plans `unknown` trop élevée : {:.1} % (seuil <= {:.0} %).",
                unknown_ratio * 100.0,
                MAX_UNKNOWN_RATIO * 100.0
            ),
        );
    }
    if unknown_shots > 0 && part.unknowns.is_empty() {
        push_issue(
            &mut issues,
            "UNJUSTIFIED_UNKNOWN",
            true,
            "Des éléments `unknown` sont présents sans justification dans `unknowns`.",
        );
    }

    // 6. Alignement des bornes de clips locaux (à ± 1 s)
    if facts.is_our_video
        && !facts.clip_boundaries_ms.is_empty()
        && !part.shots.is_empty()
        && part.part_kind != PartKind::Synthesis
    {
        let relevant: Vec<i64> = facts
            .clip_boundaries_ms
            .iter()
            .copied()
            .filter(|b| *b > part.range_start_ms && *b < part.range_end_ms)
            .collect();
        if !relevant.is_empty() {
            let matched = relevant
                .iter()
                .filter(|&&b| {
                    part.shots.iter().any(|s| {
                        (s.start_ms - b).abs() <= CLIP_BOUNDARY_TOLERANCE_MS
                            || (s.end_ms - b).abs() <= CLIP_BOUNDARY_TOLERANCE_MS
                    })
                })
                .count();
            if matched * 2 < relevant.len() {
                push_issue(
                    &mut issues,
                    "CLIP_BOUNDARY_DRIFT",
                    false,
                    format!(
                        "Seules {matched}/{} coupes locales ont été retrouvées à ±1 s.",
                        relevant.len()
                    ),
                );
            }
        }
    }

    // 7. Ancrage des textes à l'écran attendus
    if !facts.expected_on_screen_tokens.is_empty() && !part.shots.is_empty() {
        let corpus = part
            .shots
            .iter()
            .flat_map(|s| s.on_screen_text.iter())
            .chain(part.hook_seconds.iter().map(|h| &h.on_screen_text))
            .map(|t| t.to_lowercase())
            .collect::<Vec<_>>()
            .join(" ");
        let hits = facts
            .expected_on_screen_tokens
            .iter()
            .filter(|tok| corpus.contains(tok.as_str()))
            .count();
        if hits == 0 && facts.expected_on_screen_tokens.len() >= 3 {
            push_issue(
                &mut issues,
                "MISSING_ON_SCREEN_TEXT",
                false,
                "Aucun mot attendu du montage n'a été relevé dans `onScreenText`.",
            );
        }
    }

    // 8. Liste fermée des outils locaux + champs obligatoires des corrections
    let allowed: HashSet<&str> = facts.allowed_tools.iter().map(String::as_str).collect();
    for corr in &part.corrections {
        if corr.end_ms <= corr.start_ms
            || corr.exact_change.trim().is_empty()
            || corr.acceptance.trim().is_empty()
        {
            push_issue(
                &mut issues,
                "INCOMPLETE_CORRECTION",
                true,
                "Chaque correction doit renseigner plage valide, `exactChange` et `acceptance`.",
            );
        }
        if !allowed.is_empty() && !allowed.contains(corr.tool.trim()) {
            push_issue(
                &mut issues,
                "UNKNOWN_LOCAL_TOOL",
                true,
                format!(
                    "Outil local non autorisé dans une correction : `{}`.",
                    corr.tool
                ),
            );
        }
    }
    for shot in &part.shots {
        if let Some(ref finding) = shot.finding {
            if finding.change.trim().is_empty() || finding.acceptance.trim().is_empty() {
                push_issue(
                    &mut issues,
                    "INCOMPLETE_SHOT_FINDING",
                    true,
                    format!("Finding incomplet sur le plan `{}`.", shot.id),
                );
            }
            if !allowed.is_empty() && !allowed.contains(finding.tool.trim()) {
                push_issue(
                    &mut issues,
                    "UNKNOWN_LOCAL_TOOL",
                    true,
                    format!(
                        "Outil local non autorisé sur `{}` : `{}`.",
                        shot.id, finding.tool
                    ),
                );
            }
        }
    }

    // 9. Matrice de Surpassement (inspiration : 1 mécanisme distinctif max par créateur)
    if mission_kind == MissionKind::NicheInspiration && !part.surpass_entries.is_empty() {
        let mut per_creator: HashMap<String, usize> = HashMap::new();
        for entry in &part.surpass_entries {
            if !allowed.is_empty() && !allowed.contains(entry.local_tool.trim()) {
                push_issue(
                    &mut issues,
                    "UNKNOWN_LOCAL_TOOL",
                    true,
                    format!(
                        "Outil local non autorisé dans la Matrice de Surpassement : `{}`.",
                        entry.local_tool
                    ),
                );
            }
            if entry.weakness_to_beat.trim().is_empty() || entry.our_upgrade.trim().is_empty() {
                push_issue(
                    &mut issues,
                    "INCOMPLETE_SURPASS_ENTRY",
                    true,
                    "Chaque entrée de surpassement doit préciser `weaknessToBeat` et `ourUpgrade`.",
                );
            }
            let key = entry.source_creator.trim().to_lowercase();
            if !key.is_empty() {
                *per_creator.entry(key).or_insert(0) += 1;
            }
        }
        if facts.distinct_reference_creators >= 3
            && per_creator.values().any(|count| *count > 1)
        {
            push_issue(
                &mut issues,
                "SURPASS_CREATOR_CONCENTRATION",
                true,
                "Anti-clonage : un seul mécanisme distinctif maximum par créateur.",
            );
        }
    }

    // 10. Notes verticales TikTok / Short
    if facts.is_vertical_short
        && part.part_kind == PartKind::Global
        && part.vertical_notes.is_none()
    {
        push_issue(
            &mut issues,
            "MISSING_VERTICAL_NOTES",
            true,
            "Pour une vidéo verticale (TikTok/Short), `verticalNotes` est obligatoire.",
        );
    }

    let outcome = decide_outcome(&issues);

    ValidationReport {
        outcome,
        coverage_ratio: (coverage_ratio * 1_000.0).round() / 1_000.0,
        unknown_ratio: (unknown_ratio * 1_000.0).round() / 1_000.0,
        missing_control_codes: missing_codes,
        missing_ranges_ms: missing_ranges,
        issues,
    }
}

/// Valide le rapport assemblé d'une vidéo sur toute sa durée. Seul ce verdict permet de clore
/// une mission : une tranche acceptée isolément ne prouve pas que la vidéo entière a été vue.
/// `facts` doit venir de `facts_for_video`.
pub fn validate_assembled_report(
    report: &AssembledVisionReport,
    facts: &LocalVideoFacts,
) -> ValidationReport {
    let hook_only = report.mission_kind == MissionKind::Hook30sGate;
    let range_end_ms = if hook_only {
        facts.expected_duration_ms.min(HOOK_END_MS)
    } else {
        facts.expected_duration_ms
    };
    let synthetic_part = VisionReportPartPayload {
        schema_version: report.schema_version,
        mission_id: report.mission_id.clone(),
        video_ref: report.video_ref.clone(),
        part_key: "assembled".to_owned(),
        part_kind: if hook_only { PartKind::Hook } else { PartKind::Global },
        range_start_ms: 0,
        range_end_ms,
        project_folder_id: None,
        source_fingerprint: None,
        viewing: report.viewing.clone(),
        narrative: Some(report.narrative.clone()),
        hook_seconds: report.hook_seconds.clone(),
        shots: report.shots.clone(),
        audio: Some(report.audio.clone()),
        style: Some(report.style.clone()),
        retention: Some(report.retention.clone()),
        surpass_entries: report.surpass_entries.clone(),
        corrections: report.corrections.clone(),
        unknowns: report.unknowns.clone(),
        vertical_notes: report.vertical_notes.clone(),
    };
    let mut verdict = validate_report_part(&synthetic_part, facts, report.mission_kind);
    if !hook_only && !hook_is_complete(report, facts) {
        push_issue(
            &mut verdict.issues,
            "INCOMPLETE_HOOK_SECONDS",
            true,
            "Le Hook 0–30 s n'est pas décrit seconde par seconde dans `hookSeconds`.",
        );
        verdict.outcome = decide_outcome(&verdict.issues);
    }
    verdict
}
