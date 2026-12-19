use serde_json::{Value, json};

use super::super::store::ActivePlannerStore;
use super::super::{ActivePlanRecord, PlanCheckResult};
use super::{CompleteStepRequest, compare, result};
use crate::editing_studio::Composition;
use crate::editing_studio::copyright_audit::audit_composition_copyright;
use crate::editing_studio::retention_audit::{
    DEFAULT_RETENTION_HOOK_WINDOW_SEC, DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC, RetentionAuditConfig,
    audit_composition_retention_with_config,
};
use crate::niche_forge::AutoCheckSpec;

pub(super) fn resolve_niche_retention_config(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
) -> RetentionAuditConfig {
    let conn = &store.database.connection;
    let pacing_json: Option<String> = conn
        .query_row(
            "SELECT pacing_rules_json FROM niche_style_profiles WHERE account_id=?1 AND channel_id=?2 LIMIT 1",
            rusqlite::params![plan.account_id, plan.channel_id],
            |row| row.get(0),
        )
        .ok();
    let max_static_span_sec = pacing_json
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|v| v.get("maxStaticSpanSec").and_then(|n| n.as_f64()))
        .filter(|v| v.is_finite())
        .map(|v| v.clamp(1.0, 30.0))
        .unwrap_or(DEFAULT_RETENTION_MAX_STATIC_SPAN_SEC);

    RetentionAuditConfig {
        max_static_span_sec,
        hook_window_sec: DEFAULT_RETENTION_HOOK_WINDOW_SEC,
    }
}

fn read_synthetic_disclosure_flag(request: &CompleteStepRequest) -> bool {
    let from_flags = request
        .flags
        .get("syntheticDisclosureChecked")
        .or_else(|| request.flags.get("synthetic_disclosure_checked"))
        .and_then(Value::as_bool);
    if let Some(v) = from_flags {
        return v;
    }
    request
        .metrics
        .get("syntheticDisclosureChecked")
        .or_else(|| request.metrics.get("synthetic_disclosure_checked"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub(super) fn evaluate_quality_check(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    request: &CompleteStepRequest,
    composition: Option<&Composition>,
    check: &AutoCheckSpec,
) -> Option<PlanCheckResult> {
    match check.kind.as_str() {
        "min_frame_studio_parallax_shots" => {
            let conn = &store.database.connection;
            let _ = crate::editing_studio::frame_studio::store::ensure_schema(conn);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM studio_frame_documents WHERE project_id=?1 AND materialized_count >= 1 AND parallax_grid_verified = 1 AND overscan_safe = 1",
                    rusqlite::params![plan.project_id],
                    |row| row.get(0),
                )
                .unwrap_or(0);
            let expected = check.value.as_f64().unwrap_or(1.0);
            let passed = compare(count as f64, &check.operator, expected).unwrap_or(false);
            Some(result(
                check,
                passed,
                json!({ "verifiedParallaxShots": count, "threshold": expected }),
                format!("{count} plan(s) parallaxe 2.5D matérialisé(s) et vérifié(s) (seuil {expected})."),
            ))
        }
        "frame_studio_zero_uninspected_materializations" => {
            let conn = &store.database.connection;
            let _ = crate::editing_studio::frame_studio::store::ensure_schema(conn);
            let bad: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM studio_frame_documents WHERE project_id=?1 AND materialized_count >= 1 AND (parallax_grid_verified = 0 OR overscan_safe = 0)",
                    rusqlite::params![plan.project_id],
                    |row| row.get(0),
                )
                .unwrap_or(0);
            let passed = bad == 0;
            Some(result(
                check,
                passed,
                json!({ "uninspectedMaterializations": bad }),
                if passed {
                    "Aucun plan parallaxe matérialisé sans inspection 3 angles.".to_string()
                } else {
                    format!("{bad} plan(s) parallaxe matérialisé(s) sans vérification 3 angles ou overscan.")
                },
            ))
        }
        "min_retention_score" => {
            let Some(comp) = composition else {
                return Some(result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition active pour auditer la rétention.".to_string(),
                ));
            };
            let cfg = resolve_niche_retention_config(store, plan);
            let report = audit_composition_retention_with_config(comp, &cfg);
            let measured = f64::from(report.retention_score);
            let expected = check.value.as_f64().unwrap_or(75.0);
            let passed = compare(measured, &check.operator, expected).unwrap_or(false);
            let detail = format!(
                "Score de rétention {}/100 (seuil {}, maxStaticSpanSec={} s).",
                report.retention_score, expected, report.max_static_span_sec
            );
            Some(result(
                check,
                passed,
                json!({
                    "retentionScore": report.retention_score,
                    "threshold": expected,
                    "maxStaticSpanSec": report.max_static_span_sec,
                    "hookWindowSec": report.hook_window_sec,
                    "hookScore": report.hook_score,
                    "pacingScore": report.pacing_score,
                    "audioScore": report.audio_score,
                    "captionsScore": report.captions_score,
                    "monetizationScore": report.monetization_score,
                    "hotspotCount": report.hotspots.len(),
                }),
                detail,
            ))
        }
        "min_monetization_score" => {
            let Some(comp) = composition else {
                return Some(result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition active pour auditer la monétisation.".to_string(),
                ));
            };
            let cr = audit_composition_copyright(comp);
            let measured = f64::from(cr.monetization_score);
            let expected = check.value.as_f64().unwrap_or(80.0);
            let passed = compare(measured, &check.operator, expected).unwrap_or(false);
            let detail = format!(
                "Score monétisation YPP {}/100 (seuil {}, verdict {}).",
                cr.monetization_score, expected, cr.verdict
            );
            Some(result(
                check,
                passed,
                json!({
                    "monetizationScore": cr.monetization_score,
                    "threshold": expected,
                    "verdict": cr.verdict,
                    "blockerCount": cr.blocker_count,
                    "warningCount": cr.warning_count,
                }),
                detail,
            ))
        }
        "zero_copyright_blockers" => {
            let Some(comp) = composition else {
                return Some(result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition active pour vérifier les bloqueurs droit d'auteur.".to_string(),
                ));
            };
            let cr = audit_composition_copyright(comp);
            let passed = cr.blocker_count == 0;
            let detail = if passed {
                "Zéro bloqueur droit d'auteur.".to_string()
            } else {
                format!("{} bloqueur(s) droit d'auteur détecté(s).", cr.blocker_count)
            };
            Some(result(
                check,
                passed,
                json!({
                    "blockerCount": cr.blocker_count,
                    "warningCount": cr.warning_count,
                    "verdict": cr.verdict,
                }),
                detail,
            ))
        }
        "synthetic_disclosure_checked" => {
            let Some(comp) = composition else {
                return Some(result(
                    check,
                    false,
                    Value::Null,
                    "Aucune composition active pour vérifier la déclaration IA.".to_string(),
                ));
            };
            let cr = audit_composition_copyright(comp);
            if !cr.synthetic_disclosure_recommended {
                return Some(result(
                    check,
                    true,
                    json!({
                        "syntheticDisclosureRecommended": false,
                        "required": false,
                        "checked": false,
                    }),
                    "Aucun média synthétique IA détecté.".to_string(),
                ));
            }
            let checked = read_synthetic_disclosure_flag(request);
            let detail = if checked {
                "Déclaration contenu synthétique IA vérifiée.".to_string()
            } else {
                "Contenu synthétique IA détecté : vérifiez la déclaration contenu modifié/synthétique dans YouTube Studio puis passez flags.syntheticDisclosureChecked: true.".to_string()
            };
            Some(result(
                check,
                checked,
                json!({
                    "syntheticDisclosureRecommended": true,
                    "required": true,
                    "checked": checked,
                }),
                detail,
            ))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::Composition;
    use crate::niche_forge::AUTO_CHECK_KINDS;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_store_and_plan(tag: &str) -> (PathBuf, ActivePlannerStore, ActivePlanRecord) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "qrm1_quality_test_{tag}_{}_{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let store = ActivePlannerStore::from_path(&dir).unwrap();
        let plan: ActivePlanRecord = serde_json::from_value(json!({
            "planId": "plan-qrm1",
            "runId": "run-qrm1",
            "accountId": "acc-qrm1",
            "channelId": "ch-qrm1",
            "projectId": "proj-qrm1",
            "templateId": "tpl-qrm1",
            "templateVersion": 1,
            "styleProfileVersion": 1,
            "title": "QRM1 Test",
            "status": "active",
            "totalSteps": 18,
            "completedSteps": 0,
            "currentStepId": "step-15",
            "lastAgentId": "agent-1",
            "lastNote": "",
            "createdAtMs": 0,
            "updatedAtMs": 0
        }))
        .unwrap();
        (dir, store, plan)
    }

    fn req_with_flags(flags: serde_json::Map<String, Value>) -> CompleteStepRequest {
        serde_json::from_value(json!({
            "summary": "ok",
            "flags": flags
        }))
        .unwrap()
    }

    fn spec(kind: &str, operator: &str, value: Value) -> AutoCheckSpec {
        AutoCheckSpec {
            kind: kind.to_owned(),
            operator: operator.to_owned(),
            value,
            label: kind.to_owned(),
        }
    }

    #[test]
    fn quality_checks_block_unverified_music_and_missing_audio_blocker() {
        let (dir, store, plan) = temp_store_and_plan("block_audio");
        let mut comp = Composition::blank("proj-qrm1", "BlockAudio");
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "ac_missing", "track_id": "Audio", "asset_id": "missing_id",
            "kind": "voiceover", "start_us": 0, "duration_us": 2_000_000,
            "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());
        let req = req_with_flags(serde_json::Map::new());
        let blocker_res = evaluate_quality_check(
            &store,
            &plan,
            &req,
            Some(&comp),
            &spec("zero_copyright_blockers", "eq", json!(true)),
        )
        .unwrap();
        assert!(!blocker_res.passed);

        let mon_res = evaluate_quality_check(
            &store,
            &plan,
            &req,
            Some(&comp),
            &spec("min_monetization_score", "gte", json!(80)),
        )
        .unwrap();
        assert!(!mon_res.passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quality_checks_enforce_synthetic_disclosure_flag_when_ai_media_present() {
        let (dir, store, plan) = temp_store_and_plan("synth");
        let mut comp = Composition::blank("proj-qrm1", "Synth");
        comp.assets.push(serde_json::from_value(json!({
            "asset_id": "a_vo", "kind": "audio", "name": "gemini_tts_voice.wav",
            "path": "media/gemini_tts_voice.wav", "sha256": "1",
            "duration_us": 3_000_000, "width": 0, "height": 0
        })).unwrap());
        comp.audio_clips.push(serde_json::from_value(json!({
            "clip_id": "ac_vo", "track_id": "Audio", "asset_id": "a_vo",
            "kind": "voiceover", "start_us": 0, "duration_us": 3_000_000,
            "source_in_us": 0, "gain": 1.0, "fade_in_us": 0, "fade_out_us": 0
        })).unwrap());

        let chk = spec("synthetic_disclosure_checked", "eq", json!(true));
        let fail_res = evaluate_quality_check(
            &store,
            &plan,
            &req_with_flags(serde_json::Map::new()),
            Some(&comp),
            &chk,
        )
        .unwrap();
        assert!(!fail_res.passed);

        let mut flags = serde_json::Map::new();
        flags.insert("syntheticDisclosureChecked".to_owned(), json!(true));
        let pass_res = evaluate_quality_check(
            &store,
            &plan,
            &req_with_flags(flags),
            Some(&comp),
            &chk,
        )
        .unwrap();
        assert!(pass_res.passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quality_checks_resolve_niche_max_static_span_from_style_profile() {
        let (dir, store, plan) = temp_store_and_plan("niche_span");
        store
            .database
            .connection
            .execute(
                "INSERT INTO niche_style_profiles (account_id, channel_id, title, pacing_rules_json, created_at_ms, updated_at_ms)
                 VALUES (?1, ?2, 'Test Style', ?3, 0, 0)",
                rusqlite::params![
                    plan.account_id,
                    plan.channel_id,
                    r#"{"maxStaticSpanSec":4.0}"#,
                ],
            )
            .unwrap();
        let cfg_4 = resolve_niche_retention_config(&store, &plan);
        assert_eq!(cfg_4.max_static_span_sec, 4.0);

        let mut comp = Composition::blank("proj-qrm1", "SplitSpan");
        let track_id = comp.tracks[0].track_id.clone();
        comp.image_clips.push(serde_json::from_value(json!({
            "clip_id": "im1", "track_id": track_id, "asset_id": "a_img",
            "start_us": 0, "duration_us": 2_500_000
        })).unwrap());
        comp.image_clips.push(serde_json::from_value(json!({
            "clip_id": "im2", "track_id": track_id, "asset_id": "a_img",
            "start_us": 2_500_000, "duration_us": 2_500_000
        })).unwrap());

        let rep_4 = audit_composition_retention_with_config(&comp, &cfg_4);
        assert!(rep_4.hotspots.iter().any(|h| h.code == "STATIC_HOLD_TOO_LONG"));

        store
            .database
            .connection
            .execute(
                "UPDATE niche_style_profiles SET pacing_rules_json=?1 WHERE account_id=?2 AND channel_id=?3",
                rusqlite::params![r#"{"maxStaticSpanSec":6.0}"#, plan.account_id, plan.channel_id],
            )
            .unwrap();
        let cfg_6 = resolve_niche_retention_config(&store, &plan);
        assert_eq!(cfg_6.max_static_span_sec, 6.0);
        let rep_6 = audit_composition_retention_with_config(&comp, &cfg_6);
        assert!(!rep_6.hotspots.iter().any(|h| h.code == "STATIC_HOLD_TOO_LONG"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn find_kind_enum(val: &Value) -> Option<Vec<String>> {
        match val {
            Value::Object(map) => {
                if let Some(arr) = map
                    .get("kind")
                    .and_then(|k| k.get("enum"))
                    .and_then(Value::as_array)
                {
                    return Some(
                        arr.iter()
                            .filter_map(|v| v.as_str().map(str::to_owned))
                            .collect(),
                    );
                }
                for v in map.values() {
                    if let Some(found) = find_kind_enum(v) {
                        return Some(found);
                    }
                }
                None
            }
            Value::Array(arr) => arr.iter().find_map(find_kind_enum),
            _ => None,
        }
    }

    #[test]
    fn qrm1_schema_enum_parity_across_all_six_request_schemas() {
        let schemas_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas");
        let files = [
            "niche-forge-skill-request.v1.schema.json",
            "niche-forge-template-request.v1.schema.json",
            "active-planner-project-skill-request.v1.schema.json",
            "active-planner-update-step-request.v1.schema.json",
            "active-planner-insert-step-request.v1.schema.json",
            "channel-plan-item-request.v1.schema.json",
        ];
        let expected: Vec<String> = AUTO_CHECK_KINDS.iter().map(|s| (*s).to_owned()).collect();
        for f in files {
            let raw = std::fs::read_to_string(schemas_dir.join(f)).unwrap();
            let val: Value = serde_json::from_str(&raw).unwrap();
            let enum_vals = find_kind_enum(&val)
                .unwrap_or_else(|| panic!("missing enum in {f}"));
            assert_eq!(enum_vals, expected, "schema mismatch in {f}");
        }
    }
}
