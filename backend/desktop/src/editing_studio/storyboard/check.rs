//! Contrôles déterministes du Storyboard (Porte A / Porte B / Carte de travail / Écart montage).

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::{HOOK_WINDOW_US, StoryboardDriftItem, StoryboardPlanView, normalize_storyboard_pause_mode};
use crate::editing_studio::Composition;
use crate::editing_studio::retention_audit::contains_debug_card_marker;

const MAX_TIMING_GAP_US: i64 = 500_000;
const MAX_UNCOVERED_VOICE_RATIO: f64 = 0.05;
const BODY_SLIDESHOW_MIN_TOTAL_US: i64 = 60_000_000;
const BODY_SLIDESHOW_MIN_PLANS: usize = 4;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StoryboardGateMode {
    Standard,
    /// Porte A (étape 09 · visual_shot_list) : intention, actes, rythme avant sourcing.
    IntentionGateA,
    /// Porte B (étape 11 · visual_coverage_check) : illustré, 0 working card, planche + audit-mark frais.
    IllustratedGateB,
}

#[derive(Clone, Debug)]
pub struct StoryboardCheckOptions<'a> {
    pub act_filter: Option<&'a str>,
    /// `off | hook_only | full_board`
    pub pause_mode: &'a str,
    pub for_transfer_or_export: bool,
    pub gate_mode: StoryboardGateMode,
    pub voice_duration_us: Option<i64>,
    pub has_fresh_sheet: Option<bool>,
    pub open_blocking_comment_count: usize,
}

impl Default for StoryboardCheckOptions<'_> {
    fn default() -> Self {
        Self {
            act_filter: None,
            pause_mode: "off",
            for_transfer_or_export: false,
            gate_mode: StoryboardGateMode::Standard,
            voice_duration_us: None,
            has_fresh_sheet: None,
            open_blocking_comment_count: 0,
        }
    }
}

/// Évalue la qualité structurelle et les garde-fous du storyboard (API rétrocompatible).
/// Note : un contrôle vert n'équivaut JAMAIS à une validation humaine.
pub fn evaluate_storyboard(
    plans: &mut [StoryboardPlanView],
    act_filter: Option<&str>,
    pause_after_storyboard: bool,
    for_transfer_or_export: bool,
) -> StoryboardCheckReport {
    evaluate_storyboard_with_options(
        plans,
        &StoryboardCheckOptions {
            act_filter,
            pause_mode: if pause_after_storyboard {
                "full_board"
            } else {
                "off"
            },
            for_transfer_or_export,
            gate_mode: StoryboardGateMode::Standard,
            voice_duration_us: None,
            has_fresh_sheet: None,
            open_blocking_comment_count: 0,
        },
    )
}

/// Évalue le Storyboard avec prise en charge complète Porte A / Porte B,
/// mode de pause (`off | hook_only | full_board`), couverture voix, écarts temporels,
/// anti-diaporama corps, rejet des cartes debug, planche fraîche et audit-mark frais.
pub fn evaluate_storyboard_with_options(
    plans: &mut [StoryboardPlanView],
    opts: &StoryboardCheckOptions<'_>,
) -> StoryboardCheckReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let pause_mode = normalize_storyboard_pause_mode(opts.pause_mode).unwrap_or("off");
    let pause_active = pause_mode != "off";
    let strict_illustrated =
        opts.for_transfer_or_export || opts.gate_mode == StoryboardGateMode::IllustratedGateB;
    let strict_intention = opts.gate_mode == StoryboardGateMode::IntentionGateA;

    let indices: Vec<usize> = plans
        .iter()
        .enumerate()
        .filter(|(_, p)| opts.act_filter.is_none_or(|act| act == "all" || p.act_id == act))
        .map(|(i, _)| i)
        .collect();

    if indices.is_empty() {
        errors.push(StoryboardDiagnostic {
            code: "STORYBOARD_EMPTY".to_owned(),
            severity: "error".to_owned(),
            message: "Aucun plan dans le storyboard pour cette portée.".to_owned(),
            plan_ids: Vec::new(),
        });
        return StoryboardCheckReport {
            passed: false,
            ready_for_production: false,
            pause_required: pause_active,
            working_card_count: 0,
            missing_license_count: 0,
            unapproved_count: 0,
            hesitant_count: 0,
            errors,
            warnings,
        };
    }

    let mut working_card_ids = Vec::new();
    let mut debug_label_ids = Vec::new();
    let mut missing_license_ids = Vec::new();
    let mut incomplete_intention_ids = Vec::new();
    let mut overlap_ids = Vec::new();
    let mut gap_ids = Vec::new();
    let mut hook_issue_ids = Vec::new();
    let mut unapproved_ids = Vec::new();
    let mut unapproved_hook_ids = Vec::new();
    let mut hesitant_ids = Vec::new();
    let mut hesitant_hook_ids = Vec::new();
    let mut unaudited_ids = Vec::new();
    let mut covered_duration_us: i64 = 0;
    let mut body_plan_ids = Vec::new();
    let mut body_motion_plan_count = 0usize;

    let mut prev_end_us: Option<i64> = None;
    let mut repeat_run: Vec<String> = Vec::new();
    let mut prev_format: Option<String> = None;

    for &idx in &indices {
        let p = &mut plans[idx];
        p.warning_codes.clear();
        let in_hook = p.start_us < HOOK_WINDOW_US;
        covered_duration_us += (p.end_us - p.start_us).max(0);

        if !in_hook {
            body_plan_ids.push(p.plan_id.clone());
            let is_motion = p.video_overlay.is_some()
                || matches!(
                    p.target_medium.as_str(),
                    "video_clip" | "ai_video_clip" | "motion_graphic" | "screencast" | "live_scene"
                );
            if is_motion {
                body_motion_plan_count += 1;
            }
        }

        if p.approval_status == "hesitant" {
            hesitant_ids.push(p.plan_id.clone());
            if in_hook {
                hesitant_hook_ids.push(p.plan_id.clone());
            }
        }
        if !p.human_approved {
            unapproved_ids.push(p.plan_id.clone());
            if in_hook {
                unapproved_hook_ids.push(p.plan_id.clone());
            }
        }
        if !p.human_approved && p.approval_status != "agent_audited" {
            unaudited_ids.push(p.plan_id.clone());
        }
        if p.is_working_card {
            working_card_ids.push(p.plan_id.clone());
            p.warning_codes.push("WORKING_CARD".to_owned());
            if in_hook {
                hook_issue_ids.push(p.plan_id.clone());
            }
        }
        if contains_debug_card_marker(&p.title)
            || contains_debug_card_marker(&p.on_screen_text)
            || p.media_path
                .as_deref()
                .is_some_and(contains_debug_card_marker)
        {
            debug_label_ids.push(p.plan_id.clone());
            p.warning_codes.push("DEBUG_CARD_LABEL".to_owned());
            if in_hook {
                hook_issue_ids.push(p.plan_id.clone());
            }
        }
        if p.media_path.is_some() && !p.rights_declared {
            missing_license_ids.push(p.plan_id.clone());
            p.warning_codes.push("MISSING_LICENSE".to_owned());
            if in_hook {
                hook_issue_ids.push(p.plan_id.clone());
            }
        }
        let intention_incomplete = if strict_intention {
            p.intent.trim().is_empty() || p.target_medium == "unspecified"
        } else {
            p.intent.trim().is_empty()
                && p.focus.trim().is_empty()
                && p.target_medium == "unspecified"
        };
        if intention_incomplete {
            incomplete_intention_ids.push(p.plan_id.clone());
            p.warning_codes.push("INTENTION_INCOMPLETE".to_owned());
        }
        if let Some(prev_end) = prev_end_us {
            if p.start_us < prev_end - 50_000 {
                overlap_ids.push(p.plan_id.clone());
                p.warning_codes.push("TIMING_OVERLAP".to_owned());
            } else if p.start_us - prev_end > MAX_TIMING_GAP_US {
                gap_ids.push(p.plan_id.clone());
                p.warning_codes.push("TIMING_GAP".to_owned());
                if in_hook {
                    hook_issue_ids.push(p.plan_id.clone());
                }
            }
        }
        prev_end_us = Some(p.end_us);

        let key = if !p.format_id.trim().is_empty() {
            p.format_id.trim().to_owned()
        } else {
            p.target_medium.clone()
        };
        let is_contemplative = key.eq_ignore_ascii_case("contemplative_ambient_quote");
        if prev_format.as_deref() == Some(key.as_str()) && key != "unspecified" && !is_contemplative
        {
            repeat_run.push(p.plan_id.clone());
        } else {
            if repeat_run.len() >= 3 {
                let diag = StoryboardDiagnostic {
                    code: "FORMAT_REPETITION".to_owned(),
                    severity: if strict_intention { "error" } else { "warning" }.to_owned(),
                    message: format!(
                        "{} plans consécutifs utilisent le même format/médium ({}).",
                        repeat_run.len(),
                        prev_format.as_deref().unwrap_or("")
                    ),
                    plan_ids: repeat_run.clone(),
                };
                if strict_intention {
                    errors.push(diag);
                } else {
                    warnings.push(diag);
                }
            }
            repeat_run = vec![p.plan_id.clone()];
            prev_format = Some(key);
        }
    }
    if repeat_run.len() >= 3 {
        let diag = StoryboardDiagnostic {
            code: "FORMAT_REPETITION".to_owned(),
            severity: if strict_intention { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} plans consécutifs utilisent le même format/médium ({}).",
                repeat_run.len(),
                prev_format.as_deref().unwrap_or("")
            ),
            plan_ids: repeat_run,
        };
        if strict_intention {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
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

    if !gap_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "TIMING_GAP".to_owned(),
            severity: if strict_illustrated { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} trou(s) temporel(s) > 0,5 s détecté(s) dans le storyboard.",
                gap_ids.len()
            ),
            plan_ids: gap_ids,
        };
        if strict_illustrated {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if let Some(voice_dur) = opts.voice_duration_us
        && voice_dur > 0
    {
        let uncovered_ratio =
            (1.0 - (covered_duration_us as f64 / voice_dur as f64)).clamp(0.0, 1.0);
        if uncovered_ratio > MAX_UNCOVERED_VOICE_RATIO {
            errors.push(StoryboardDiagnostic {
                code: "VOICE_COVERAGE_LOW".to_owned(),
                severity: "error".to_owned(),
                message: format!(
                    "Couverture voix insuffisante ({:.1} % couvert, seuil minimal 95 %).",
                    (1.0 - uncovered_ratio) * 100.0
                ),
                plan_ids: Vec::new(),
            });
        }
    }

    if !working_card_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "WORKING_CARD_BLOCKED".to_owned(),
            severity: if strict_illustrated { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} carte(s) de travail provisoire(s) : interdit au montage et à l'export final.",
                working_card_ids.len()
            ),
            plan_ids: working_card_ids.clone(),
        };
        if strict_illustrated {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if !debug_label_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "DEBUG_CARD_LABEL_BLOCKED".to_owned(),
            severity: if strict_illustrated { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} plan(s) portent un libellé de travail/debug (AUDIT # / PLAN # / WORKING_CARD) : interdit au montage.",
                debug_label_ids.len()
            ),
            plan_ids: debug_label_ids,
        };
        if strict_illustrated {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if covered_duration_us >= BODY_SLIDESHOW_MIN_TOTAL_US
        && body_plan_ids.len() >= BODY_SLIDESHOW_MIN_PLANS
        && body_motion_plan_count == 0
    {
        let diag = StoryboardDiagnostic {
            code: "STORYBOARD_BODY_SLIDESHOW_BLOCKED".to_owned(),
            severity: if strict_illustrated { "error" } else { "warning" }.to_owned(),
            message: format!(
                "Corps du storyboard après 00:30 composé uniquement d'images fixes ({} plans sans scène animée 30 fps ni vidéo) : intégrer des plans motion_graphic / video_clip.",
                body_plan_ids.len()
            ),
            plan_ids: body_plan_ids,
        };
        if strict_illustrated {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if !missing_license_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "MISSING_LICENSE".to_owned(),
            severity: if strict_illustrated { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} plan(s) utilisent un média sans provenance/licence déclarée.",
                missing_license_ids.len()
            ),
            plan_ids: missing_license_ids.clone(),
        };
        if strict_illustrated {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if !hook_issue_ids.is_empty() && strict_illustrated {
        hook_issue_ids.sort();
        hook_issue_ids.dedup();
        errors.push(StoryboardDiagnostic {
            code: "HOOK_QUALITY_BLOCKED".to_owned(),
            severity: "error".to_owned(),
            message: format!(
                "Hook 0–30 s non conforme : {} plan(s) avec carte de travail, licence manquante ou trou.",
                hook_issue_ids.len()
            ),
            plan_ids: hook_issue_ids,
        });
    }

    if !incomplete_intention_ids.is_empty() {
        let diag = StoryboardDiagnostic {
            code: "INTENTION_INCOMPLETE".to_owned(),
            severity: if strict_intention { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} plan(s) n'ont pas encore d'intention ou de matière renseignées.",
                incomplete_intention_ids.len()
            ),
            plan_ids: incomplete_intention_ids,
        };
        if strict_intention {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if opts.open_blocking_comment_count > 0 {
        let diag = StoryboardDiagnostic {
            code: "OPEN_COMMENTS_BLOCKING".to_owned(),
            severity: if strict_illustrated { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} remarque(s) humaine(s) de correction ou refonte restent ouvertes.",
                opts.open_blocking_comment_count
            ),
            plan_ids: Vec::new(),
        };
        if strict_illustrated {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if !hesitant_ids.is_empty() {
        let blocking_hesitant =
            strict_illustrated && (pause_active || !hesitant_hook_ids.is_empty());
        let diag = StoryboardDiagnostic {
            code: "HESITANT_UNRESOLVED".to_owned(),
            severity: if blocking_hesitant { "error" } else { "warning" }.to_owned(),
            message: format!(
                "{} plan(s) marqués « j'hésite » restent à arbitrer.",
                hesitant_ids.len()
            ),
            plan_ids: hesitant_ids.clone(),
        };
        if blocking_hesitant {
            errors.push(diag);
        } else {
            warnings.push(diag);
        }
    }

    if opts.gate_mode == StoryboardGateMode::IllustratedGateB {
        if opts.has_fresh_sheet == Some(false) {
            errors.push(StoryboardDiagnostic {
                code: "SHEET_MISSING_OR_STALE".to_owned(),
                severity: "error".to_owned(),
                message: "Planche-contact PNG manquante ou périmée : lancer `editing-studio storyboard render-sheet`.".to_owned(),
                plan_ids: Vec::new(),
            });
        }
        if !unaudited_ids.is_empty() {
            errors.push(StoryboardDiagnostic {
                code: "AGENT_AUDIT_STALE".to_owned(),
                severity: "error".to_owned(),
                message: format!(
                    "{} plan(s) n'ont pas d'auto-audit agent frais (`audit-mark`) ni de validation humaine.",
                    unaudited_ids.len()
                ),
                plan_ids: unaudited_ids,
            });
        }
    }

    let pending_approval_ids = match pause_mode {
        "hook_only" => &unapproved_hook_ids,
        "full_board" => &unapproved_ids,
        _ => &unapproved_ids,
    };
    let pause_required = pause_active && !pending_approval_ids.is_empty();
    if pause_required {
        let scope_label = if pause_mode == "hook_only" {
            "Hook 0–30 s"
        } else {
            "storyboard complet"
        };
        warnings.push(StoryboardDiagnostic {
            code: "HUMAN_APPROVAL_REQUIRED".to_owned(),
            severity: "warning".to_owned(),
            message: format!(
                "Pause active ({scope_label}) : {} plan(s) attendent une validation humaine.",
                pending_approval_ids.len()
            ),
            plan_ids: pending_approval_ids.clone(),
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
        unapproved_count: pending_approval_ids.len(),
        hesitant_count: hesitant_ids.len(),
        errors,
        warnings,
    }
}

/// Détecte de manière purement informative les écarts entre le storyboard
/// (validé humainement OU audité par l'agent) et la timeline actuelle.
/// N'écrase jamais les retouches humaines du montage.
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
        let is_tracked = plan.human_approved || plan.approval_status == "agent_audited";
        if !is_tracked {
            continue;
        }
        let origin_label = if plan.human_approved {
            "validé au storyboard"
        } else {
            "audité au storyboard"
        };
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
                    "Plan {} {origin_label} mais absent de la timeline sur cette plage.",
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
                        "Plan {} : le média monté diffère de celui {origin_label} (vos retouches restent préservées).",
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
                    "Plan {} : décalage temporel > 0,5 s entre le montage et le storyboard ({origin_label}).",
                    plan.sequence
                ),
                start_us: plan.start_us,
                end_us: plan.end_us,
            });
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::{StoryboardCheckOptions, StoryboardGateMode, evaluate_storyboard_with_options};
    use crate::editing_studio::storyboard::StoryboardPlanView;

    fn plan_at(seq: u32, start_s: i64, end_s: i64, title: &str, medium: &str) -> StoryboardPlanView {
        StoryboardPlanView {
            plan_id: format!("plan-{seq:03}"),
            sequence: seq,
            act_id: if start_s < 30 { "act-1" } else { "act-2" }.to_owned(),
            act_label: if start_s < 30 { "Hook" } else { "Corps" }.to_owned(),
            passage_ids: vec![format!("p-{seq}")],
            start_us: start_s * 1_000_000,
            end_us: end_s * 1_000_000,
            duration_us: (end_s - start_s) * 1_000_000,
            title: title.to_owned(),
            narration_excerpt: "Narration".to_owned(),
            format_id: format!("fmt_{}", seq % 2),
            target_medium: medium.to_owned(),
            intent: "Intention".to_owned(),
            focus: "Foyer".to_owned(),
            on_screen_text: String::new(),
            motion_note: String::new(),
            transition_out: String::new(),
            sound_cue: String::new(),
            hesitation_note: String::new(),
            is_working_card: false,
            candidate_id: None,
            media_path: Some("visuals/scene.png".to_owned()),
            media_sha256: None,
            rights_declared: true,
            preview_image_path: None,
            timing_cues: Vec::new(),
            keyframes: Vec::new(),
            video_overlay: None,
            fingerprint: format!("fp-{seq}"),
            approval_status: "agent_audited".to_owned(),
            human_approved: false,
            human_opened: false,
            open_comment_count: 0,
            warning_codes: Vec::new(),
        }
    }

    #[test]
    fn storyboard_gate_b_blocks_debug_labels_and_png_only_body() {
        let mut plans = vec![
            plan_at(1, 0, 15, "Hook ouverture", "motion_graphic"),
            plan_at(2, 15, 30, "Hook duel", "video_clip"),
            plan_at(3, 30, 40, "AUDIT #01 — Make", "local_image"),
            plan_at(4, 40, 50, "Carte 2", "local_image"),
            plan_at(5, 50, 60, "Carte 3", "local_image"),
            plan_at(6, 60, 70, "Carte 4", "local_image"),
        ];
        let report = evaluate_storyboard_with_options(
            &mut plans,
            &StoryboardCheckOptions {
                gate_mode: StoryboardGateMode::IllustratedGateB,
                has_fresh_sheet: Some(true),
                ..Default::default()
            },
        );
        assert!(!report.passed);
        assert!(report.errors.iter().any(|e| e.code == "DEBUG_CARD_LABEL_BLOCKED"));
        assert!(
            report
                .errors
                .iter()
                .any(|e| e.code == "STORYBOARD_BODY_SLIDESHOW_BLOCKED")
        );

        plans[2].title = "Comparatif Make".to_owned();
        plans[3].target_medium = "motion_graphic".to_owned();
        let fixed = evaluate_storyboard_with_options(
            &mut plans,
            &StoryboardCheckOptions {
                gate_mode: StoryboardGateMode::IllustratedGateB,
                has_fresh_sheet: Some(true),
                ..Default::default()
            },
        );
        assert!(fixed.passed, "erreurs restantes : {:?}", fixed.errors);
    }
}
