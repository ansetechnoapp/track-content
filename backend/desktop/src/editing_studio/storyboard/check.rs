//! Contrôles déterministes du Storyboard (Porte A / Porte B / Carte de travail / Écart montage).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{StoryboardDriftItem, StoryboardPlanView};
use crate::editing_studio::Composition;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardDiagnostic {
    pub code: String,
    /// `error | warning`
    pub severity: String,
    pub message: String,
    pub plan_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardCheckReport {
    pub passed: bool,
    pub ready_for_production: bool,
    pub pause_required: bool,
    pub working_card_count: usize,
    pub missing_license_count: usize,
    pub unapproved_count: usize,
    pub hesitant_count: usize,
    pub errors: Vec<StoryboardDiagnostic>,
    pub warnings: Vec<StoryboardDiagnostic>,
}

/// Évalue la qualité structurelle et les garde-fous du storyboard.
/// Note : un contrôle vert n'équivaut JAMAIS à une validation humaine.
pub fn evaluate_storyboard(
    plans: &mut [StoryboardPlanView],
    act_filter: Option<&str>,
    pause_after_storyboard: bool,
    for_transfer_or_export: bool,
) -> StoryboardCheckReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    let indices: Vec<usize> = plans
        .iter()
        .enumerate()
        .filter(|(_, p)| act_filter.is_none_or(|act| act == "all" || p.act_id == act))
        .map(|(i, _)| i)
        .collect();

    if indices.is_empty() {
        warnings.push(StoryboardDiagnostic {
            code: "STORYBOARD_EMPTY".to_owned(),
            severity: "warning".to_owned(),
            message: "Aucun plan dans le storyboard pour cette portée.".to_owned(),
            plan_ids: Vec::new(),
        });
        return StoryboardCheckReport {
            passed: true,
            ready_for_production: !pause_after_storyboard,
            pause_required: pause_after_storyboard,
            working_card_count: 0,
            missing_license_count: 0,
            unapproved_count: 0,
            hesitant_count: 0,
            errors,
            warnings,
        };
    }

    let mut working_card_ids = Vec::new();
    let mut missing_license_ids = Vec::new();
    let mut incomplete_intention_ids = Vec::new();
    let mut overlap_ids = Vec::new();
    let mut unapproved_ids = Vec::new();
    let mut hesitant_count = 0usize;

    let mut prev_end_us: Option<i64> = None;
    let mut repeat_run: Vec<String> = Vec::new();
    let mut prev_format: Option<String> = None;

    for &idx in &indices {
        let p = &mut plans[idx];
        p.warning_codes.clear();

        if p.approval_status == "hesitant" {
            hesitant_count += 1;
        }
        if !p.human_approved {
            unapproved_ids.push(p.plan_id.clone());
        }
        if p.is_working_card {
            working_card_ids.push(p.plan_id.clone());
            p.warning_codes.push("WORKING_CARD".to_owned());
        }
        if p.media_path.is_some() && !p.rights_declared {
            missing_license_ids.push(p.plan_id.clone());
            p.warning_codes.push("MISSING_LICENSE".to_owned());
        }
        if p.intent.trim().is_empty() && p.focus.trim().is_empty() && p.target_medium == "unspecified"
        {
            incomplete_intention_ids.push(p.plan_id.clone());
            p.warning_codes.push("INTENTION_INCOMPLETE".to_owned());
        }
        if let Some(prev_end) = prev_end_us
            && p.start_us < prev_end - 50_000
        {
            overlap_ids.push(p.plan_id.clone());
            p.warning_codes.push("TIMING_OVERLAP".to_owned());
        }
        prev_end_us = Some(p.end_us);

        let key = if !p.format_id.trim().is_empty() {
            p.format_id.trim().to_owned()
        } else {
            p.target_medium.clone()
        };
        if prev_format.as_deref() == Some(key.as_str()) && key != "unspecified" {
            repeat_run.push(p.plan_id.clone());
        } else {
            if repeat_run.len() >= 3 {
                warnings.push(StoryboardDiagnostic {
                    code: "FORMAT_REPETITION".to_owned(),
                    severity: "warning".to_owned(),
                    message: format!(
                        "{} plans consécutifs utilisent le même format/médium ({}).",
                        repeat_run.len(),
                        prev_format.as_deref().unwrap_or("")
                    ),
                    plan_ids: repeat_run.clone(),
                });
            }
            repeat_run = vec![p.plan_id.clone()];
            prev_format = Some(key);
        }
    }
    if repeat_run.len() >= 3 {
        warnings.push(StoryboardDiagnostic {
            code: "FORMAT_REPETITION".to_owned(),
            severity: "warning".to_owned(),
            message: format!(
                "{} plans consécutifs utilisent le même format/médium ({}).",
                repeat_run.len(),
                prev_format.as_deref().unwrap_or("")
            ),
            plan_ids: repeat_run,
        });
    }

    if !overlap_ids.is_empty() {
        errors.push(StoryboardDiagnostic {
            code: "TIMING_OVERLAP".to_owned(),
            severity: "error".to_owned(),
            message: format!(
                "{} plan(s) se chevauchent dans la chronologie du storyboard.",
                overlap_ids.len()
            ),
            plan_ids: overlap_ids,
        });
    }

    if !working_card_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "WORKING_CARD_BLOCKED".to_owned(),
            severity: if for_transfer_or_export {
                "error"
            } else {
                "warning"
            }
            .to_owned(),
            message: format!(
                "{} carte(s) de travail provisoire(s) : interdit au montage et à l'export final.",
                working_card_ids.len()
            ),
            plan_ids: working_card_ids.clone(),
        };
        if for_transfer_or_export {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if !missing_license_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "MISSING_LICENSE".to_owned(),
            severity: if for_transfer_or_export {
                "error"
            } else {
                "warning"
            }
            .to_owned(),
            message: format!(
                "{} plan(s) utilisent un média sans provenance/licence déclarée.",
                missing_license_ids.len()
            ),
            plan_ids: missing_license_ids.clone(),
        };
        if for_transfer_or_export {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if !incomplete_intention_ids.is_empty() {
        warnings.push(StoryboardDiagnostic {
            code: "INTENTION_INCOMPLETE".to_owned(),
            severity: "warning".to_owned(),
            message: format!(
                "{} plan(s) n'ont pas encore d'intention, de foyer ni de matière renseignés.",
                incomplete_intention_ids.len()
            ),
            plan_ids: incomplete_intention_ids,
        });
    }

    let pause_required = pause_after_storyboard && !unapproved_ids.is_empty();
    if pause_required {
        warnings.push(StoryboardDiagnostic {
            code: "HUMAN_APPROVAL_REQUIRED".to_owned(),
            severity: "warning".to_owned(),
            message: format!(
                "Pause après storyboard active : {} plan(s) attendent une validation humaine.",
                unapproved_ids.len()
            ),
            plan_ids: unapproved_ids.clone(),
        });
    }

    let passed = errors.is_empty();
    let ready_for_production = passed && !pause_required;
    StoryboardCheckReport {
        passed,
        ready_for_production,
        pause_required,
        working_card_count: working_card_ids.len(),
        missing_license_count: missing_license_ids.len(),
        unapproved_count: unapproved_ids.len(),
        hesitant_count,
        errors,
        warnings,
    }
}

/// Détecte de manière purement informative les écarts entre le storyboard validé
/// et la timeline actuelle (n'écrase jamais les retouches humaines du montage).
pub fn detect_montage_drift(
    plans: &[StoryboardPlanView],
    composition: Option<&Composition>,
) -> Vec<StoryboardDriftItem> {
    let Some(comp) = composition else {
        return Vec::new();
    };
    let assets_by_id: HashMap<&str, &str> = comp
        .assets
        .iter()
        .map(|a| (a.asset_id.as_str(), a.path.as_str()))
        .collect();

    let mut timeline_spans: Vec<(i64, i64, String)> = Vec::new();
    for clip in &comp.image_clips {
        let path = assets_by_id
            .get(clip.asset_id.as_str())
            .copied()
            .unwrap_or_default()
            .to_lowercase()
            .replace('\\', "/");
        timeline_spans.push((clip.start_us, clip.start_us + clip.duration_us, path));
    }
    for clip in &comp.video_clips {
        let path = assets_by_id
            .get(clip.asset_id.as_str())
            .copied()
            .unwrap_or_default()
            .to_lowercase()
            .replace('\\', "/");
        timeline_spans.push((clip.start_us, clip.start_us + clip.duration_us, path));
    }

    let mut items = Vec::new();
    for plan in plans {
        if !plan.human_approved {
            continue;
        }
        let overlapping: Vec<&(i64, i64, String)> = timeline_spans
            .iter()
            .filter(|(s, e, _)| *s < plan.end_us && *e > plan.start_us)
            .collect();
        if overlapping.is_empty() {
            items.push(StoryboardDriftItem {
                plan_id: plan.plan_id.clone(),
                sequence: plan.sequence,
                kind: "missing_on_timeline".to_owned(),
                message: format!(
                    "Plan {} validé au storyboard mais absent de la timeline sur cette plage.",
                    plan.sequence
                ),
                start_us: plan.start_us,
                end_us: plan.end_us,
            });
            continue;
        }
        if let Some(expected) = &plan.media_path {
            let norm_expected = expected.to_lowercase().replace('\\', "/");
            let media_found = overlapping
                .iter()
                .any(|(_, _, path)| !path.is_empty() && *path == norm_expected);
            if !media_found {
                items.push(StoryboardDriftItem {
                    plan_id: plan.plan_id.clone(),
                    sequence: plan.sequence,
                    kind: "media_changed".to_owned(),
                    message: format!(
                        "Plan {} : le média monté diffère de celui validé au storyboard (vos retouches restent préservées).",
                        plan.sequence
                    ),
                    start_us: plan.start_us,
                    end_us: plan.end_us,
                });
            }
        }
        let min_start = overlapping.iter().map(|(s, _, _)| *s).min().unwrap_or(plan.start_us);
        if (min_start - plan.start_us).abs() > 500_000 {
            items.push(StoryboardDriftItem {
                plan_id: plan.plan_id.clone(),
                sequence: plan.sequence,
                kind: "timing_shifted".to_owned(),
                message: format!(
                    "Plan {} : décalage temporel > 0,5 s entre le montage et le storyboard.",
                    plan.sequence
                ),
                start_us: plan.start_us,
                end_us: plan.end_us,
            });
        }
    }
    items
}
