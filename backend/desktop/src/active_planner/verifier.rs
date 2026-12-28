//! Moteur de vérification déterministe des 26 `AutoCheckSpec`.
//!
//! Chaque contrôle mesure réellement la composition SQLite du Studio, le
//! disque, l'autopilote ou le reçu d'étape. Aucun modèle, aucun réseau.

pub(super) mod composition;
mod quality;
mod storyboard_checks;

use super::store::ActivePlannerStore;
use super::{ActivePlanRecord, ActivePlanStepRecord, PlanCheckResult, PlannerError, PlannerResult};
use crate::editing_studio::Composition;
use crate::niche_forge::{AUTO_CHECK_KINDS, AUTO_CHECK_OPERATORS, AutoCheckSpec};
use composition::{
    audio_layers_count, audit_composition_visual_frames, clip_overlaps,
    distinct_visual_assets_count, load_composition, max_static_span_sec, motion_animations_count,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

/// Contrat `active-planner-complete-request.v1`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CompleteStepRequest {
    pub agent_id: String,
    pub summary: String,
    pub artifacts: Vec<String>,
    #[serde(default = "empty_object")]
    pub metrics: Value,
    #[serde(default = "empty_object")]
    pub flags: Value,
    #[serde(default = "empty_object")]
    pub preview_meta: Value,
    pub composition_id: Option<String>,
}

fn empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}

pub(crate) fn validate_checks(checks: &[AutoCheckSpec]) -> PlannerResult<()> {
    if checks.len() > 12 {
        return Err(PlannerError::invalid(
            "autoChecks : 12 contrôles maximum par étape.",
        ));
    }
    for check in checks {
        if !AUTO_CHECK_KINDS.contains(&check.kind.as_str()) {
            return Err(PlannerError::invalid(format!(
                "Contrôle inconnu : {}.",
                check.kind
            )));
        }
        if !AUTO_CHECK_OPERATORS.contains(&check.operator.as_str()) {
            return Err(PlannerError::invalid(format!(
                "Opérateur inconnu : {}.",
                check.operator
            )));
        }
        if check.label.trim().is_empty() || check.label.chars().count() > 160 {
            return Err(PlannerError::invalid(
                "autoChecks.label doit compter entre 1 et 160 caractères.",
            ));
        }
        let valid_value = match check.kind.as_str() {
            "max_static_span_sec" => check.value.as_f64().is_some_and(|value| {
                value.is_finite()
                    && value >= 0.0
                    && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
            }),
            "target_lufs_range" if check.operator == "range" => {
                check.value.as_array().is_some_and(|bounds| {
                    if bounds.len() != 2 {
                        return false;
                    }
                    match (bounds[0].as_f64(), bounds[1].as_f64()) {
                        (Some(min), Some(max)) => min.is_finite() && max.is_finite() && min <= max,
                        _ => false,
                    }
                })
            }
            "target_lufs_range" => check.value.as_f64().is_some_and(|value| {
                value.is_finite() && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
            }),
            "min_clip_count" | "min_audio_clip_count" | "min_word_count" => {
                check.value.as_f64().is_some_and(|value| {
                    value.is_finite()
                        && value >= 0.0
                        && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
                })
            }
            "min_distinct_visual_assets"
            | "min_motion_animations"
            | "min_audio_layers"
            | "min_recent_niche_references" => check.value.as_f64().is_some_and(|value| {
                value.is_finite()
                    && value >= 1.0
                    && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
            }),
            "min_retention_score" | "min_monetization_score" => {
                check.value.as_f64().is_some_and(|value| {
                    value.is_finite()
                        && (0.0..=100.0).contains(&value)
                        && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
                })
            }
            "shot_list_format_diversity" => check.value.as_f64().is_some_and(|value| {
                value.is_finite()
                    && value >= 1.0
                    && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
            }),
            "shot_list_zero_cost_discipline" => check.value.as_f64().is_some_and(|value| {
                value.is_finite()
                    && (0.0..=100.0).contains(&value)
                    && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
            }),
            "packaging_audit_ready" => {
                matches!(&check.value, Value::Bool(true))
                    || check.operator == "exists"
                    || check.value.as_f64().is_some_and(|value| {
                        value.is_finite()
                            && (0.0..=100.0).contains(&value)
                            && matches!(check.operator.as_str(), "eq" | "lte" | "gte")
                    })
            }
            "composition_exists"
            | "preview_contact_sheet_clean"
            | "zero_copyright_blockers"
            | "synthetic_disclosure_checked"
            | "storyboard_intention_ready"
            | "storyboard_illustrated_audited" => {
                check.operator == "exists" || matches!(&check.value, Value::Bool(true))
            }
            "has_world_applied" => {
                matches!(&check.value, Value::Bool(true))
                    || check
                        .value
                        .as_str()
                        .is_some_and(|value| !value.trim().is_empty())
                    || check.operator == "exists"
            }
            "custom_receipt_flag" => match &check.value {
                Value::String(key) => !key.trim().is_empty(),
                Value::Object(object) => {
                    object
                        .get("key")
                        .and_then(Value::as_str)
                        .is_some_and(|key| !key.trim().is_empty())
                        && object.contains_key("expected")
                }
                _ => false,
            },
            _ => true,
        };
        if !valid_value {
            return Err(PlannerError::invalid(format!(
                "La valeur de contrôle {} est incompatible avec son type ou opérateur.",
                check.kind
            )));
        }
    }
    Ok(())
}

pub(crate) fn evaluate(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    step: &ActivePlanStepRecord,
    request: &CompleteStepRequest,
) -> PlannerResult<Vec<PlanCheckResult>> {
    let composition = if step.auto_checks.iter().any(|check| {
        matches!(
            check.kind.as_str(),
            "max_static_span_sec"
                | "has_world_applied"
                | "zero_clip_overlap"
                | "min_clip_count"
                | "min_audio_clip_count"
                | "composition_exists"
                | "min_distinct_visual_assets"
                | "min_motion_animations"
                | "min_audio_layers"
                | "preview_contact_sheet_clean"
                | "min_retention_score"
                | "min_monetization_score"
                | "zero_copyright_blockers"
                | "synthetic_disclosure_checked"
                | "storyboard_intention_ready"
                | "storyboard_illustrated_audited"
        )
    }) {
        load_composition(store, plan, request)?
    } else {
        None
    };
    step.auto_checks
        .iter()
        .map(|check| {
            Ok(evaluate_check(
                store,
                plan,
                step,
                request,
                composition.as_ref(),
                check,
            ))
        })
        .collect()
}

pub(crate) fn diagnostic(results: &[PlanCheckResult]) -> String {
    let failures: Vec<&PlanCheckResult> = results.iter().filter(|result| !result.passed).collect();
    if failures.is_empty() {
        return String::new();
    }
    let mut lines = vec![format!(
        "{} contrôle(s) en échec sur {} :",
        failures.len(),
        results.len()
    )];
    for failure in failures {
        lines.push(format!(
            "- {} ({}) : {} Mesuré : {}.",
            failure.label,
            failure.kind,
            failure.message,
            compact(&failure.measured)
        ));
    }
    lines.join("\n")
}

fn compact(value: &Value) -> String {
    let raw = value.to_string();
    if raw.chars().count() > 120 {
        raw.chars().take(120).collect::<String>() + "…"
    } else {
        raw
    }
}

fn result(
    check: &AutoCheckSpec,
    passed: bool,
    measured: Value,
    message: impl Into<String>,
) -> PlanCheckResult {
    PlanCheckResult {
        kind: check.kind.clone(),
        operator: check.operator.clone(),
        label: check.label.clone(),
        passed,
        measured,
        message: message.into(),
    }
}

fn evaluate_check(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    step: &ActivePlanStepRecord,
    request: &CompleteStepRequest,
    composition: Option<&Composition>,
    check: &AutoCheckSpec,
) -> PlanCheckResult {
    match check.kind.as_str() {
        "non_empty_artifact" => {
            let words = request.summary.trim().chars().count();
            let artifacts = request
                .artifacts
                .iter()
                .filter(|path| !path.trim().is_empty())
                .count();
            let passed = words >= 10 || artifacts >= 1;
            result(
                check,
                passed,
                json!({ "summaryChars": words, "artifacts": artifacts }),
                if passed {
                    "Reçu non vide."
                } else {
                    "Fournissez un résumé d'au moins 10 caractères ou un artefact."
                },
            )
        }
        "file_exists" => {
            let targets: Vec<String> = match check.value.as_str() {
                Some(path) if !path.trim().is_empty() => vec![path.trim().to_owned()],
                _ => request
                    .artifacts
                    .iter()
                    .map(|path| path.trim().to_owned())
                    .filter(|path| !path.is_empty())
                    .collect(),
            };
            if targets.is_empty() {
                return result(
                    check,
                    false,
                    json!([]),
                    "Aucun chemin d'artefact à vérifier sur le disque.",
                );
            }
            let mut missing = Vec::new();
            for target in &targets {
                if let Err(reason) = check_file(target) {
                    missing.push(json!({ "path": target, "reason": reason }));
                }
            }
            let passed = missing.is_empty();
            result(
                check,
                passed,
                json!({ "checked": targets.len(), "missing": missing }),
                if passed {
                    "Tous les artefacts existent et ne sont pas vides."
                } else {
                    "Un ou plusieurs artefacts sont absents, vides ou malformés."
                },
            )
        }
        "max_static_span_sec" => {
            let measured = composition.and_then(max_static_span_sec).or_else(|| {
                metric_number(
                    &request.metrics,
                    &["maxStaticSpanSec", "max_static_span_sec"],
                )
            });
            let Some(measured) = measured else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition visuelle et aucune mesure maxStaticSpanSec fournie.",
                );
            };
            let Some(value) = check.value.as_f64().filter(|value| value.is_finite()) else {
                return result(
                    check,
                    false,
                    json!(measured),
                    "Le seuil maxStaticSpanSec doit être un nombre fini.",
                );
            };
            let passed = compare(measured, &check.operator, value).unwrap_or(false);
            result(
                check,
                passed,
                json!({ "maxStaticSpanSec": measured, "threshold": value }),
                format!(
                    "Écart visuel maximal de {measured:.2} s (seuil {} {value}).",
                    check.operator
                ),
            )
        }
        "target_lufs_range" => {
            let Some(measured) =
                metric_number(&request.metrics, &["measuredLufs", "measured_lufs", "lufs"])
            else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Mesure LUFS manquante dans metrics.measuredLufs.",
                );
            };
            let passed = match (check.operator.as_str(), &check.value) {
                ("range", Value::Array(bounds)) if bounds.len() == 2 => {
                    match (bounds[0].as_f64(), bounds[1].as_f64()) {
                        (Some(min), Some(max))
                            if min.is_finite() && max.is_finite() && min <= max =>
                        {
                            min <= measured && measured <= max
                        }
                        _ => false,
                    }
                }
                (operator, value) => value
                    .as_f64()
                    .filter(|value| value.is_finite())
                    .and_then(|value| compare(measured, operator, value))
                    .unwrap_or(false),
            };
            result(
                check,
                passed,
                json!({ "measuredLufs": measured, "expected": check.value }),
                format!("Mesure LUFS réelle : {measured}."),
            )
        }
        "has_world_applied" => {
            let world = composition.and_then(|composition| {
                composition
                    .stage_world
                    .as_ref()
                    .map(|world| world.world_id.clone())
            });
            let passed = match &check.value {
                Value::String(expected) if !expected.trim().is_empty() => {
                    world.as_deref() == Some(expected.as_str())
                }
                Value::Bool(true) => world.is_some(),
                _ if check.operator == "exists" => world.is_some(),
                _ => false,
            };
            result(
                check,
                passed,
                json!({ "worldId": world, "expected": check.value }),
                if passed {
                    "Monde de scène appliqué.".to_owned()
                } else {
                    "Aucun monde de scène appliqué sur la composition active.".to_owned()
                },
            )
        }
        "zero_clip_overlap" => {
            let Some(composition) = composition else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition active à vérifier.",
                );
            };
            let overlaps = clip_overlaps(composition);
            let passed = overlaps.is_empty();
            result(
                check,
                passed,
                json!({ "overlaps": overlaps }),
                if passed {
                    "Aucun chevauchement de clips visuels.".to_owned()
                } else {
                    "Chevauchement de clips sur une même piste.".to_owned()
                },
            )
        }
        "composition_exists" => match composition {
            Some(comp) => result(
                check,
                true,
                json!({ "compositionId": comp.composition_id, "revision": comp.revision }),
                "Composition Studio présente sur le projet.".to_owned(),
            ),
            None => result(
                check,
                false,
                Value::Null,
                "Aucune composition Studio trouvée : créez-la via editing-studio timeline create avant de clôturer.".to_owned(),
            ),
        },
        "min_audio_clip_count" => {
            let Some(comp) = composition else {
                return result(
                    check,
                    false,
                    json!(0),
                    "Aucune composition Studio trouvée pour compter les clips audio.".to_owned(),
                );
            };
            let count = comp
                .audio_clips
                .iter()
                .filter(|clip| !comp.disabled_clip_ids.contains(&clip.clip_id))
                .count();
            let threshold = check.value.as_f64().unwrap_or(0.0);
            let passed = compare(count as f64, &check.operator, threshold).unwrap_or(false);
            let message = if passed {
                format!(
                    "{count} clip(s) audio actif(s) présent(s) sur la timeline (seuil : {threshold})."
                )
            } else {
                format!(
                    "Seulement {count} clip(s) audio actif(s) sur la timeline (attendu : {threshold}). Utilisez editing-studio timeline import-asset + insert-media ou editing-studio audio voice."
                )
            };
            result(check, passed, json!(count), message)
        }
        "min_clip_count" => {
            let measured = match composition {
                Some(composition) => {
                    let disabled = &composition.disabled_clip_ids;
                    let count = composition
                        .video_clips
                        .iter()
                        .filter(|clip| !disabled.contains(&clip.clip_id))
                        .count()
                        + composition
                            .image_clips
                            .iter()
                            .filter(|clip| !disabled.contains(&clip.clip_id))
                            .count()
                        + composition
                            .text_clips
                            .iter()
                            .filter(|clip| !disabled.contains(&clip.clip_id))
                            .count()
                        + composition
                            .graphic_clips
                            .iter()
                            .filter(|clip| !disabled.contains(&clip.clip_id))
                            .count()
                        + composition
                            .audio_clips
                            .iter()
                            .filter(|clip| !disabled.contains(&clip.clip_id))
                            .count();
                    Some(count as f64)
                }
                None => metric_number(&request.metrics, &["clipCount", "clip_count"]),
            };
            let Some(measured) = measured else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition et aucune métrique clipCount.",
                );
            };
            let expected = check.value.as_f64().filter(|value| value.is_finite());
            let passed = expected.is_some_and(|expected| {
                compare(measured, &check.operator, expected).unwrap_or(false)
            });
            result(
                check,
                passed,
                json!({ "clipCount": measured, "expected": expected }),
                format!("{measured} clip(s) actif(s) comptés."),
            )
        }
        "min_word_count" => {
            let measured = metric_number(&request.metrics, &["wordCount", "word_count"])
                .or_else(|| artifact_word_count(&request.artifacts))
                .unwrap_or_else(|| request.summary.split_whitespace().count() as f64);
            let expected = check.value.as_f64().filter(|value| value.is_finite());
            let passed = expected.is_some_and(|expected| {
                compare(measured, &check.operator, expected).unwrap_or(false)
            });
            result(
                check,
                passed,
                json!({ "wordCount": measured, "expected": expected }),
                format!(
                    "{measured} mot(s) comptés (seuil {} {expected:?}).",
                    check.operator
                ),
            )
        }
        "human_decision_resolved" => human_decision_check(store, plan, step, check),
        "custom_receipt_flag" => {
            if let Value::Object(map) = &check.value
                && (!map
                    .get("key")
                    .and_then(Value::as_str)
                    .is_some_and(|key| !key.trim().is_empty())
                    || !map.contains_key("expected"))
            {
                return result(
                    check,
                    false,
                    check.value.clone(),
                    "custom_receipt_flag exige une clé non vide et une valeur expected.",
                );
            }
            let (key, expected) = match &check.value {
                Value::Object(map) => (
                    map.get("key")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned(),
                    map.get("expected").cloned().unwrap_or(Value::Null),
                ),
                Value::String(key) if !key.trim().is_empty() => (key.clone(), Value::Bool(true)),
                Value::String(_) => {
                    return result(
                        check,
                        false,
                        check.value.clone(),
                        "custom_receipt_flag exige une clé non vide.",
                    );
                }
                _ => {
                    return result(
                        check,
                        false,
                        check.value.clone(),
                        "custom_receipt_flag exige { key, expected } ou un nom de drapeau.",
                    );
                }
            };
            let observed = request
                .flags
                .get(&key)
                .or_else(|| request.metrics.get(&key))
                .cloned();
            let passed = match &observed {
                None => false,
                Some(_) if check.operator == "exists" => true,
                Some(observed) => match (observed.as_f64(), expected.as_f64()) {
                    (Some(observed), Some(expected)) => {
                        compare(observed, check.operator.as_str(), expected).unwrap_or(false)
                    }
                    _ => observed == &expected,
                },
            };
            result(
                check,
                passed,
                json!({ "key": key, "observed": observed, "expected": expected }),
                format!("Drapeau de reçu « {key} » vérifié."),
            )
        }
        "min_distinct_visual_assets" => {
            let Some(comp) = composition else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition disponible pour compter les assets visuels distincts.",
                );
            };
            let measured = distinct_visual_assets_count(comp) as f64;
            let expected = check.value.as_f64().unwrap_or(1.0);
            let passed = compare(measured, &check.operator, expected).unwrap_or(false);
            result(
                check,
                passed,
                json!({ "distinctVisualAssets": measured, "threshold": expected }),
                format!("Assets visuels distincts mesurés : {measured} (seuil {} {expected}).", check.operator),
            )
        }
        "min_motion_animations" => {
            let Some(comp) = composition else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition disponible pour compter les animations.",
                );
            };
            let measured = motion_animations_count(comp) as f64;
            let expected = check.value.as_f64().unwrap_or(1.0);
            let passed = compare(measured, &check.operator, expected).unwrap_or(false);
            result(
                check,
                passed,
                json!({ "distinctAnimatedClips": measured, "threshold": expected }),
                format!("Clips animés distincts mesurés : {measured} (seuil {} {expected}).", check.operator),
            )
        }
        "min_audio_layers" => {
            let Some(comp) = composition else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition disponible pour compter les pistes audio.",
                );
            };
            let measured = audio_layers_count(comp) as f64;
            let expected = check.value.as_f64().unwrap_or(1.0);
            let passed = compare(measured, &check.operator, expected).unwrap_or(false);
            result(
                check,
                passed,
                json!({ "audioLayers": measured, "threshold": expected }),
                format!("Pistes audio actives non mutées : {measured} (seuil {} {expected}).", check.operator),
            )
        }
        "preview_contact_sheet_clean" => {
            let Some(comp) = composition else {
                return result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition disponible pour l'audit de planche contact.",
                );
            };
            let (passed, details) = audit_composition_visual_frames(comp, 6);
            result(
                check,
                passed,
                details,
                if passed {
                    "Planche contact visuelle propre (0 asset manquant, 0 texte Script visible, 6/6 frames couvertes)."
                } else {
                    "Audit de planche contact en échec (asset manquant, piste Script visible ou frame vide)."
                },
            )
        }
        "min_recent_niche_references" => {
            let expected = check.value.as_f64().unwrap_or(3.0);
            let radar_result = store
                .database
                .connection
                .path()
                .and_then(|db_path| rusqlite::Connection::open(db_path).ok())
                .map(|connection| {
                    crate::creators_radar::store::CreatorsRadarStore::from_database(
                        crate::storage::Database { connection },
                    )
                })
                .unwrap_or_else(crate::creators_radar::store::CreatorsRadarStore::open);
            let radar = match radar_result {
                Ok(r) => r,
                Err(err) => {
                    return result(
                        check,
                        false,
                        Value::Null,
                        format!("Impossible d'ouvrir CreatorsRadarStore : {}", err.message),
                    );
                }
            };
            let pack = match crate::creators_radar::select_niche_reference_pack(
                &radar,
                &plan.channel_id,
                expected.max(1.0) as usize,
                90,
                240,
            ) {
                Ok(p) => p,
                Err(err) => {
                    return result(
                        check,
                        false,
                        Value::Null,
                        format!("Erreur de sélection des références : {}", err.message),
                    );
                }
            };
            let measured = pack.videos.len() as f64;
            let passed = compare(measured, &check.operator, expected).unwrap_or(false);
            result(
                check,
                passed,
                json!({
                    "selectedCount": pack.videos.len(),
                    "threshold": expected,
                    "ready": pack.ready,
                    "appliedWindowDays": pack.applied_window_days,
                }),
                format!(
                    "Références récentes de niche sélectionnées : {} (seuil {} {expected}).",
                    pack.videos.len(),
                    check.operator
                ),
            )
        }
        other => {
            if let Some(sb_result) =
                storyboard_checks::evaluate_storyboard_check(store, plan, request, composition, check)
            {
                return sb_result;
            }
            if let Some(res) =
                quality::evaluate_quality_check(store, plan, request, composition, check)
            {
                return res;
            }
            result(
                check,
                false,
                Value::Null,
                format!("Contrôle inconnu : {other}."),
            )
        }
    }
}

fn human_decision_check(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    step: &ActivePlanStepRecord,
    check: &AutoCheckSpec,
) -> PlanCheckResult {
    let decisions = match store
        .autopilot
        .list_decisions(Some(&plan.project_id), Some("all"))
    {
        Ok(decisions) => decisions,
        Err(error) => {
            return result(check, false, Value::Null, error.to_string());
        }
    };
    let hint = "Demandez une décision avec `active-planner block` (ou `autopilot decisions request`) puis attendez la validation humaine.";
    match step.linked_decision_id.as_deref() {
        Some(id) => {
            let decision = decisions.iter().find(|decision| decision.decision_id == id);
            let passed = decision.is_some_and(|decision| decision.status == "resolved");
            let status = decision.map(|decision| decision.status.clone());
            result(
                check,
                passed,
                json!({ "decisionId": id, "status": status }),
                if passed {
                    "Décision humaine résolue.".to_owned()
                } else {
                    hint.to_owned()
                },
            )
        }
        None => {
            let resolved = decisions.iter().any(|decision| {
                decision.status == "resolved"
                    && (decision.stage == step.phase || decision.title.contains(&step.step_key))
            });
            let blocking_pending = decisions.iter().any(|decision| {
                decision.blocking && decision.status == "pending" && decision.stage == step.phase
            });
            let passed = resolved && !blocking_pending;
            result(
                check,
                passed,
                json!({ "resolved": resolved, "blockingPending": blocking_pending }),
                if passed {
                    "Décision humaine correspondante résolue.".to_owned()
                } else {
                    hint.to_owned()
                },
            )
        }
    }
}

fn compare(measured: f64, operator: &str, expected: f64) -> Option<bool> {
    Some(match operator {
        "eq" => (measured - expected).abs() < 1e-6,
        "lte" => measured <= expected,
        "gte" => measured >= expected,
        _ => return None,
    })
}

fn metric_number(metrics: &Value, names: &[&str]) -> Option<f64> {
    names
        .iter()
        .find_map(|name| metrics.get(*name).and_then(Value::as_f64))
}

fn check_file(path: &str) -> Result<(), String> {
    let candidate = Path::new(path);
    if candidate.is_relative() && path.split(['/', '\\']).any(|segment| segment == "..") {
        return Err("chemin relatif contenant « .. »".to_owned());
    }
    let metadata =
        std::fs::metadata(candidate).map_err(|error| format!("fichier illisible : {error}"))?;
    if !metadata.is_file() {
        return Err("ce n'est pas un fichier".to_owned());
    }
    if metadata.len() == 0 {
        return Err("fichier vide".to_owned());
    }
    Ok(())
}

fn artifact_word_count(artifacts: &[String]) -> Option<f64> {
    let path = artifacts.first()?.trim();
    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > 512 * 1024 {
        return None;
    }
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.split_whitespace().count() as f64)
}
