use serde_json::{Value, json};

use super::super::store::ActivePlannerStore;
use super::super::{ActivePlanRecord, PlanCheckResult};
use super::{CompleteStepRequest, compare, result};
use crate::editing_studio::Composition;
use crate::editing_studio::ai_video_pool::provenance_store::load_provenance_map_for_hashes;
use crate::editing_studio::copyright_audit::audit_composition_copyright_with_context;
use crate::editing_studio::packaging_audit::{
    PACKAGING_READY_DEFAULT_THRESHOLD, PackagingDraft, audit_packaging_from_db,
};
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

/// Premier texte non vide trouvé sous l'une des clés, dans `flags` puis `metrics`.
fn request_text(request: &CompleteStepRequest, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| {
            request
                .flags
                .get(*key)
                .or_else(|| request.metrics.get(*key))
                .and_then(Value::as_str)
        })
        .unwrap_or_default()
        .trim()
        .to_owned()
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

fn audit_copyright_with_store(
    store: &ActivePlannerStore,
    comp: &Composition,
) -> crate::editing_studio::copyright_audit::CopyrightAuditReport {
    let hashes: Vec<String> = comp
        .assets
        .iter()
        .map(|a| a.sha256.clone())
        .filter(|h| !h.trim().is_empty())
        .collect();
    let prov_map = load_provenance_map_for_hashes(&store.database.connection, &hashes)
        .unwrap_or_default();
    audit_composition_copyright_with_context(comp, &prov_map, true)
}

fn load_shot_list_json(plan: &ActivePlanRecord, request: &CompleteStepRequest) -> Option<Value> {
    if let Some(candidate) = request
        .artifacts
        .iter()
        .find(|p| p.ends_with("shot-list.v1.json") || p.contains("shot-list"))
        && let Ok(raw) = std::fs::read_to_string(candidate)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
    {
        return Some(val);
    }
    if let Ok(media_paths) =
        crate::project_media_paths::ProjectMediaPaths::for_project_id(&plan.project_id)
        && let Ok(roots) =
            crate::google_drive::scope::ProjectLocalRoots::discover_for_folder(&media_paths.folder_id)
    {
        let canonical = roots
            .project_dir
            .join("production")
            .join("visuals")
            .join("shot-list.v1.json");
        if let Ok(raw) = std::fs::read_to_string(&canonical)
            && let Ok(val) = serde_json::from_str::<Value>(&raw)
        {
            return Some(val);
        }
    }
    let fallback = std::path::Path::new("docs").join("shot-list.v1.json");
    if let Ok(raw) = std::fs::read_to_string(&fallback)
        && let Ok(val) = serde_json::from_str::<Value>(&raw)
    {
        return Some(val);
    }
    None
}

pub(super) fn evaluate_quality_check(
    store: &ActivePlannerStore,
    plan: &ActivePlanRecord,
    request: &CompleteStepRequest,
    composition: Option<&Composition>,
    check: &AutoCheckSpec,
) -> Option<PlanCheckResult> {
    match check.kind.as_str() {
        "shot_list_format_diversity" => {
            let shot_list = load_shot_list_json(plan, request);
            let Some(doc) = shot_list else {
                return Some(result(
                    check,
                    false,
                    json!({ "error": "shot_list_missing" }),
                    "Fichier shot-list.v1.json introuvable dans artifactPaths.",
                ));
            };
            let domain = doc
                .get("domainArchetype")
                .and_then(Value::as_str)
                .unwrap_or("custom");
            let scenes = doc.get("scenes").and_then(Value::as_array);
            let Some(scenes) = scenes.filter(|s| !s.is_empty()) else {
                return Some(result(
                    check,
                    false,
                    json!({ "error": "scenes_empty" }),
                    "shot-list.v1.json doit contenir au moins une scène valide.",
                ));
            };
            let mut distinct = std::collections::BTreeSet::new();
            let mut max_run = 0usize;
            let mut cur_run = 0usize;
            let mut prev_fmt = "";
            let mut bad_scene: Option<String> = None;
            let mut all_contemplative = true;
            for (idx, scene) in scenes.iter().enumerate() {
                let sid = scene
                    .get("sceneId")
                    .and_then(Value::as_str)
                    .unwrap_or("?");
                let fmt = scene
                    .get("formatId")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let intent = scene
                    .get("sceneIntent")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let justif = scene
                    .get("oneLineJustification")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let start_us = scene.get("startUs").and_then(Value::as_u64).unwrap_or(0);
                let end_us = scene.get("endUs").and_then(Value::as_u64).unwrap_or(0);
                if fmt.is_empty() || intent.is_empty() || justif.is_empty() || end_us <= start_us {
                    bad_scene = Some(format!("scène #{idx} ({sid}) incomplète ou endUs <= startUs"));
                    break;
                }
                if fmt != "contemplative_ambient_quote" {
                    all_contemplative = false;
                }
                distinct.insert(fmt.to_owned());
                if fmt == prev_fmt {
                    cur_run += 1;
                } else {
                    cur_run = 1;
                    prev_fmt = fmt;
                }
                if cur_run > max_run {
                    max_run = cur_run;
                }
            }
            if let Some(msg) = bad_scene {
                return Some(result(check, false, json!({ "invalidScene": msg }), msg));
            }
            let min_required = check
                .value
                .as_f64()
                .unwrap_or(3.0)
                .min(scenes.len() as f64);
            let max_allowed_run = if domain == "lifestyle_wellness_mindset" && all_contemplative {
                4
            } else {
                2
            };
            let distinct_ok = compare(distinct.len() as f64, &check.operator, min_required)
                .unwrap_or(false);
            let run_ok = max_run <= max_allowed_run;
            let passed = distinct_ok && run_ok;
            Some(result(
                check,
                passed,
                json!({
                    "distinctFormats": distinct.len(),
                    "minRequired": min_required,
                    "maxConsecutiveSameFormat": max_run,
                    "maxAllowedRun": max_allowed_run,
                    "sceneCount": scenes.len()
                }),
                if passed {
                    format!(
                        "{} formats distincts sur {} scènes (max consécutif {max_run}/{max_allowed_run}).",
                        distinct.len(),
                        scenes.len()
                    )
                } else {
                    format!(
                        "Diversité insuffisante ({} formats, max consécutif {max_run}/{max_allowed_run}). Utilisez editing-studio visual-formats recommend --recent.",
                        distinct.len()
                    )
                },
            ))
        }
        "shot_list_zero_cost_discipline" => {
            let shot_list = load_shot_list_json(plan, request);
            let Some(doc) = shot_list else {
                return Some(result(
                    check,
                    false,
                    json!({ "error": "shot_list_missing" }),
                    "Fichier shot-list.v1.json introuvable dans artifactPaths.",
                ));
            };
            let domain = doc
                .get("domainArchetype")
                .and_then(Value::as_str)
                .unwrap_or("custom");
            let Some(scenes) = doc.get("scenes").and_then(Value::as_array).filter(|s| !s.is_empty())
            else {
                return Some(result(
                    check,
                    false,
                    json!({ "error": "scenes_empty" }),
                    "shot-list.v1.json ne contient aucune scène.",
                ));
            };
            let scene_duration_us = |s: &Value| -> i64 {
                if let Some(us) = s.get("durationUs").and_then(Value::as_i64)
                    && us > 0
                {
                    return us;
                }
                if let Some(sec) = s.get("durationSec").and_then(Value::as_f64)
                    && sec.is_finite()
                    && sec > 0.0
                {
                    return (sec * 1_000_000.0).round() as i64;
                }
                if let (Some(start), Some(end)) = (
                    s.get("startUs").and_then(Value::as_i64),
                    s.get("endUs").and_then(Value::as_i64),
                ) && end > start
                {
                    return end - start;
                }
                0
            };
            let mut total_duration_us = 0i64;
            let mut ai_duration_us = 0i64;
            let mut ai_count = 0usize;
            for s in scenes {
                let dur = scene_duration_us(s);
                total_duration_us += dur;
                if s.get("generationMethod").and_then(Value::as_str) == Some("ai_generative") {
                    ai_count += 1;
                    ai_duration_us += dur;
                }
            }
            let (ai_pct, metric_mode) = if total_duration_us > 0 {
                (
                    (ai_duration_us as f64 * 100.0) / (total_duration_us as f64),
                    "duration",
                )
            } else {
                ((ai_count as f64 * 100.0) / (scenes.len() as f64), "count")
            };
            let threshold = check.value.as_f64().unwrap_or_else(|| {
                if domain == "storytelling_fiction" {
                    60.0
                } else {
                    25.0
                }
            });
            let passed = compare(ai_pct, &check.operator, threshold).unwrap_or(false);
            Some(result(
                check,
                passed,
                json!({
                    "aiSceneCount": ai_count,
                    "sceneCount": scenes.len(),
                    "aiDurationUs": ai_duration_us,
                    "totalDurationUs": total_duration_us,
                    "metricMode": metric_mode,
                    "aiPct": ai_pct,
                    "threshold": threshold,
                    "domainArchetype": domain
                }),
                format!(
                    "{ai_count}/{} scènes IA ({ai_pct:.1}% [{metric_mode}] vs seuil {threshold:.1}%).",
                    scenes.len()
                ),
            ))
        }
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
            // L'alerte ignore les keyframes des images. La porte ne laisse passer un hook d'images que
            // si chacune bouge vraiment (zoom ou déplacement animé).
            let has_slideshow_blocker = report
                .hotspots
                .iter()
                .any(|hotspot| hotspot.code == "SLIDESHOW_HOOK_NO_MOTION")
                && hook_has_still_image(comp, report.hook_window_sec);
            let quality_blockers: Vec<&str> = report
                .hotspots
                .iter()
                .filter(|hotspot| hotspot.severity == "error")
                .map(|hotspot| hotspot.code.as_str())
                .collect();
            let has_quality_blocker = !quality_blockers.is_empty();
            let passed = !has_slideshow_blocker
                && !has_quality_blocker
                && compare(measured, &check.operator, expected).unwrap_or(false);
            let detail = if has_slideshow_blocker {
                "Hook diaporama sans mouvement détecté (SLIDESHOW_HOOK_NO_MOTION) : remplacer les PNG fixes par des scènes LiveScene 30 fps ou clips animés."
                    .to_owned()
            } else if has_quality_blocker {
                format!(
                    "Bloqueur(s) qualité visuelle détecté(s) ({}) : corriger le corps du montage avant de clôturer.",
                    quality_blockers.join(", ")
                )
            } else {
                format!(
                    "Score de rétention {}/100 (seuil {}, maxStaticSpanSec={} s).",
                    report.retention_score, expected, report.max_static_span_sec
                )
            };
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
                    "slideshowHookBlocker": has_slideshow_blocker,
                    "qualityBlockers": quality_blockers,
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
            let cr = audit_copyright_with_store(store, comp);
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
            let cr = audit_copyright_with_store(store, comp);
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
            let cr = audit_copyright_with_store(store, comp);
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
        "packaging_audit_ready" => {
            let draft = PackagingDraft {
                title: request_text(request, &["title"]),
                thumbnail_headline: request_text(request, &["thumbnailHeadline", "thumbnail_headline"]),
                badge: request_text(request, &["badge"]),
                max_words: None,
            };
            let threshold = check
                .value
                .as_f64()
                .unwrap_or(PACKAGING_READY_DEFAULT_THRESHOLD);
            match audit_packaging_from_db(
                &store.database.connection,
                Some(plan.project_id.as_str()),
                Some(plan.channel_id.as_str()),
                &draft,
            ) {
                Ok(report) => {
                    let passed = report.blocker_count == 0
                        && f64::from(report.packaging_score) >= threshold;
                    let detail = format!(
                        "Packaging {}/100 (seuil {threshold}), {} blocage(s) : {}.",
                        report.packaging_score, report.blocker_count, report.verdict
                    );
                    Some(result(
                        check,
                        passed,
                        json!({
                            "packagingScore": report.packaging_score,
                            "threshold": threshold,
                            "blockerCount": report.blocker_count,
                            "warningCount": report.warning_count,
                            "verdict": report.verdict,
                            "findings": report.findings,
                        }),
                        detail,
                    ))
                }
                Err(error) => Some(result(
                    check,
                    false,
                    json!({ "error": error }),
                    format!("Audit packaging impossible : {error}"),
                )),
            }
        }
        _ => None,
    }
}

/// Vrai si une image du hook reste immobile : aucune de ses propriétés animées ne change de valeur.
fn hook_has_still_image(comp: &Composition, hook_window_sec: f64) -> bool {
    let hook_end_us = (hook_window_sec * 1_000_000.0) as i64;
    comp.image_clips
        .iter()
        .filter(|clip| {
            clip.start_us < hook_end_us && !comp.disabled_clip_ids.contains(&clip.clip_id)
        })
        .any(|clip| {
            let keyframes = || comp.keyframes.iter().filter(|k| k.clip_id == clip.clip_id);
            !keyframes()
                .any(|a| keyframes().any(|b| a.property == b.property && a.value != b.value))
        })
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
        let schemas_dir = crate::workspace_root().join("schemas");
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

    #[test]
    fn quality_checks_enforce_packaging_audit_ready_pass_and_fail() {
        let (dir, store, plan) = temp_store_and_plan("packaging");
        let comp = Composition::blank("proj-qrm1", "Packaging");
        let check = spec("packaging_audit_ready", "gte", json!(75.0));

        let clean = req_with_flags(
            json!({
                "title": "n8n vs Make vs Zapier : le test sur 10 000 taches",
                "thumbnailHeadline": "10x MOINS CHER"
            })
            .as_object()
            .unwrap()
            .clone(),
        );
        let pass = evaluate_quality_check(&store, &plan, &clean, Some(&comp), &check).unwrap();
        assert!(pass.passed);

        let overloaded = req_with_flags(
            json!({
                "title": "Pourquoi cette automatisation ruine votre budget marketing en 2026 pour toutes les PME",
                "thumbnailHeadline": "budget marketing ruine automatisation PME toutes ici maintenant"
            })
            .as_object()
            .unwrap()
            .clone(),
        );
        let fail = evaluate_quality_check(&store, &plan, &overloaded, Some(&comp), &check).unwrap();
        assert!(!fail.passed);

        let untitled = req_with_flags(serde_json::Map::new());
        let empty = evaluate_quality_check(&store, &plan, &untitled, Some(&comp), &check).unwrap();
        assert!(!empty.passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn req_with_artifacts(artifacts: Vec<String>) -> CompleteStepRequest {
        CompleteStepRequest {
            agent_id: "test-agent".to_owned(),
            summary: "ok".to_owned(),
            artifacts,
            metrics: json!({}),
            flags: json!({}),
            preview_meta: json!({}),
            composition_id: None,
        }
    }

    fn write_shot_list(tag: &str, domain: &str, items: &[(&str, &str)]) -> (std::path::PathBuf, String) {
        let dir = std::env::temp_dir().join(format!(
            "tc-ql-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let scenes: Vec<Value> = items
            .iter()
            .enumerate()
            .map(|(i, (fmt, method))| {
                json!({
                    "sceneId": format!("S{:02}", i + 1),
                    "startUs": (i as u64) * 3_000_000,
                    "endUs": ((i + 1) as u64) * 3_000_000,
                    "narrationExcerpt": "Extrait",
                    "sceneIntent": "explain_mechanism",
                    "formatId": fmt,
                    "generationMethod": method,
                    "assetCount": 1,
                    "oneLineJustification": "Justification claire."
                })
            })
            .collect();
        let path = dir.join("shot-list.v1.json");
        let doc = json!({
            "schemaVersion": 1,
            "projectId": "proj-test",
            "domainArchetype": domain,
            "aspectRatio": "16:9",
            "scenes": scenes
        });
        std::fs::write(&path, serde_json::to_string(&doc).unwrap()).unwrap();
        (dir, path.to_string_lossy().into_owned())
    }

    #[test]
    fn quality_checks_enforce_shot_list_format_diversity_pass_and_fail() {
        let (dir_db, store, _plan) = temp_store_and_plan("div");
        let check = AutoCheckSpec {
            kind: "shot_list_format_diversity".to_owned(),
            operator: "gte".to_owned(),
            value: json!(3),
            label: "Diversité".to_owned(),
        };

        // (a) PASS: 4 scenes / 3 distinct formats, max run 1
        let (d1, p1) = write_shot_list(
            "div-ok",
            "documentary_investigation",
            &[
                ("press_clipping_highlight", "template_svg_html"),
                ("kpi_counter_card", "template_svg_html"),
                ("broll_atmospheric_real", "video_broll"),
                ("press_clipping_highlight", "template_svg_html"),
            ],
        );
        let r1 = evaluate_quality_check(&store, &_plan, &req_with_artifacts(vec![p1]), None, &check)
            .expect("handled");
        assert!(r1.passed, "{r1:?}");

        // (b) FAIL: 3 consecutive identical formats
        let (d2, p2) = write_shot_list(
            "div-fail",
            "documentary_investigation",
            &[
                ("kpi_counter_card", "template_svg_html"),
                ("kpi_counter_card", "template_svg_html"),
                ("kpi_counter_card", "template_svg_html"),
                ("broll_atmospheric_real", "video_broll"),
            ],
        );
        let r2 = evaluate_quality_check(&store, &_plan, &req_with_artifacts(vec![p2]), None, &check)
            .expect("handled");
        assert!(!r2.passed, "{r2:?}");
        assert_eq!(r2.measured["maxConsecutiveSameFormat"], json!(3));

        // (c) PASS: lifestyle_wellness_mindset with 3 contemplative_ambient_quote
        let (d3, p3) = write_shot_list(
            "div-cont",
            "lifestyle_wellness_mindset",
            &[
                ("contemplative_ambient_quote", "template_svg_html"),
                ("contemplative_ambient_quote", "template_svg_html"),
                ("contemplative_ambient_quote", "template_svg_html"),
            ],
        );
        let check_c = AutoCheckSpec {
            kind: "shot_list_format_diversity".to_owned(),
            operator: "gte".to_owned(),
            value: json!(1),
            label: "Contemplatif".to_owned(),
        };
        let r3 = evaluate_quality_check(&store, &_plan, &req_with_artifacts(vec![p3]), None, &check_c)
            .expect("handled");
        assert!(r3.passed, "{r3:?}");
        assert_eq!(r3.measured["maxAllowedRun"], json!(4));

        for d in [d1, d2, d3, dir_db] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn quality_checks_enforce_shot_list_zero_cost_discipline_pass_and_fail() {
        let (dir_db, store, plan) = temp_store_and_plan("zc");
        let check = AutoCheckSpec {
            kind: "shot_list_zero_cost_discipline".to_owned(),
            operator: "lte".to_owned(),
            value: json!(25),
            label: "Quota IA".to_owned(),
        };

        // (a) PASS: 1/4 ai_generative (25% <= 25%)
        let (d1, p1) = write_shot_list(
            "zc-ok",
            "documentary_investigation",
            &[
                ("cinematic_ai_hero_shot", "ai_generative"),
                ("broll_atmospheric_real", "video_broll"),
                ("kpi_counter_card", "template_svg_html"),
                ("real_archive_clip", "reuse_archive"),
            ],
        );
        let r1 = evaluate_quality_check(&store, &plan, &req_with_artifacts(vec![p1]), None, &check)
            .expect("handled");
        assert!(r1.passed, "{r1:?}");

        // (b) FAIL: 2/4 ai_generative (50% > 25%)
        let (d2, p2) = write_shot_list(
            "zc-fail",
            "documentary_investigation",
            &[
                ("cinematic_ai_hero_shot", "ai_generative"),
                ("cinematic_ai_hero_shot", "ai_generative"),
                ("kpi_counter_card", "template_svg_html"),
                ("real_archive_clip", "reuse_archive"),
            ],
        );
        let r2 = evaluate_quality_check(&store, &plan, &req_with_artifacts(vec![p2]), None, &check)
            .expect("handled");
        assert!(!r2.passed, "{r2:?}");

        // (c) PASS: storytelling_fiction with Value::Null default threshold (60%)
        let (d3, p3) = write_shot_list(
            "zc-fic",
            "storytelling_fiction",
            &[
                ("cinematic_ai_hero_shot", "ai_generative"),
                ("cinematic_ai_hero_shot", "ai_generative"),
                ("stage_25d_puppet_scene", "stage_25d"),
                ("comic_manga_panel_flow", "template_svg_html"),
            ],
        );
        let check_fic = AutoCheckSpec {
            kind: "shot_list_zero_cost_discipline".to_owned(),
            operator: "lte".to_owned(),
            value: Value::Null,
            label: "Quota IA fiction".to_owned(),
        };
        let r3 = evaluate_quality_check(&store, &plan, &req_with_artifacts(vec![p3]), None, &check_fic)
            .expect("handled");
        assert!(r3.passed, "{r3:?}");

        for d in [d1, d2, d3, dir_db] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn min_retention_score_rejects_a_pure_slideshow_even_above_the_threshold() {
        let (dir, store, plan) = temp_store_and_plan("slideshow");
        let mut comp = Composition::blank("proj-qrm1", "Diaporama");
        let track_id = comp.tracks[0].track_id.clone();
        for index in 0..3 {
            comp.image_clips.push(
                serde_json::from_value(json!({
                    "clip_id": format!("im_{index}"), "track_id": track_id,
                    "asset_id": format!("a_{index}"),
                    "start_us": index * 3_000_000, "duration_us": 3_000_000
                }))
                .unwrap(),
            );
        }
        let req = req_with_flags(serde_json::Map::new());
        let check = |comp: &Composition| {
            evaluate_quality_check(
                &store,
                &plan,
                &req,
                Some(comp),
                &spec("min_retention_score", "gte", json!(1)),
            )
            .expect("contrôle évalué")
        };
        let slideshow = check(&comp);
        assert!(slideshow.measured["retentionScore"].as_f64().unwrap() >= 1.0);
        assert_eq!(slideshow.measured["slideshowHookBlocker"], true);
        assert!(!slideshow.passed);
        assert!(slideshow.message.contains("SLIDESHOW_HOOK_NO_MOTION"));

        // Des keyframes sans variation, ou une seule image animée, ne suffisent pas.
        let zoom = |clip: &str, to: f64| -> Vec<serde_json::Value> {
            [(0, 1.0), (60, to)]
                .map(|(frame, value)| {
                    json!({
                        "keyframe_id": format!("{clip}_{frame}"), "clip_id": clip,
                        "property": "scale_x", "frame": frame, "value": value
                    })
                })
                .to_vec()
        };
        let mut zoomed = comp.clone();
        for (targets, blocked) in [
            ([1.0, 1.0, 1.0], true),
            ([1.1, 1.0, 1.0], true),
            ([1.1, 1.1, 1.1], false),
        ] {
            let keyframes = (0..3)
                .flat_map(|index| zoom(&format!("im_{index}"), targets[index]))
                .collect();
            zoomed.keyframes = serde_json::from_value(serde_json::Value::Array(keyframes)).unwrap();
            assert_eq!(check(&zoomed).measured["slideshowHookBlocker"], blocked);
        }

        comp.video_clips.push(
            serde_json::from_value(json!({
                "clip_id": "v1", "track_id": track_id, "asset_id": "a_video",
                "start_us": 0, "duration_us": 9_000_000, "source_in_us": 0
            }))
            .unwrap(),
        );
        let animated = check(&comp);
        assert_eq!(animated.measured["slideshowHookBlocker"], false);
        assert!(animated.passed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn min_retention_score_blocks_body_slideshow_after_30s_even_with_30fps_hook() {
        let (dir, store, plan) = temp_store_and_plan("body_slideshow");
        let mut comp = Composition::blank("proj-qrm1", "BodyDiaporama");
        let track_id = comp.tracks[0].track_id.clone();
        comp.assets.push(serde_json::from_value(json!({
            "asset_id": "a_hook", "kind": "video", "name": "hook_30fps.mp4",
            "path": "medias/x/motion_craft/hook_30fps.mp4", "sha256": "h".repeat(64),
            "duration_us": 30_000_000, "width": 1920, "height": 1080, "fps_num": 30, "fps_den": 1
        })).unwrap());
        comp.video_clips.push(serde_json::from_value(json!({
            "clip_id": "v_hook", "track_id": track_id, "asset_id": "a_hook",
            "start_us": 0, "duration_us": 30_000_000, "source_in_us": 0
        })).unwrap());
        for i in 0..16 {
            let cid = format!("im_body_{i}");
            let aid = format!("a_body_{i}");
            comp.assets.push(serde_json::from_value(json!({
                "asset_id": aid, "kind": "image", "name": format!("Slide {i}"),
                "path": format!("visuals/slide_{i}.png"), "sha256": format!("{i:064}"),
                "duration_us": 3_000_000, "width": 1920, "height": 1080
            })).unwrap());
            comp.image_clips.push(serde_json::from_value(json!({
                "clip_id": cid, "track_id": track_id, "asset_id": format!("a_body_{i}"),
                "start_us": 30_000_000 + i * 3_000_000, "duration_us": 3_000_000
            })).unwrap());
        }

        let res = evaluate_quality_check(
            &store,
            &plan,
            &req_with_flags(serde_json::Map::new()),
            Some(&comp),
            &spec("min_retention_score", "gte", json!(1)),
        )
        .expect("contrôle évalué");
        assert!(!res.passed, "le corps diaporama doit bloquer min_retention_score");
        assert!(res.message.contains("SLIDESHOW_BODY_NO_MOTION"), "{}", res.message);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
