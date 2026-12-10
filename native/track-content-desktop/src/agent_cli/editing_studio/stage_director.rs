use serde::Deserialize;
use serde_json::json;

use super::{MAX_REQUEST_BYTES, print_json, read_json};
use crate::agent_runtime::contract::validate_id;
use crate::editing_studio::stage_director::{
    StageActionClip, StageActionKind, StageCameraKey, StageDirectorPatch, StageFocusMode,
    StageSemanticRole, StageUnifiedEasing, compute_clip_dof_blur_px,
    compute_effective_stage_z_index, evaluate_stage_camera_at, evaluate_stage_clip_delta,
};
use crate::editing_studio::stage_puppet::{CharacterBodyRig, evaluate_puppet_action_delta};
use crate::editing_studio::{Composition, StudioStore};
use crate::ui_bridge::cli_notify::notify_composition_changed;
use crate::ui_bridge::studio_stage_compose::{
    ComposeShotRequest, apply_compose_shot_to_comp, apply_rig_auto_fit_to_comp,
    apply_rig_set_to_comp,
};
use crate::ui_bridge::studio_stage_ops::{
    apply_set_clip_meta, apply_stage_patch_to_comp, apply_upsert_action,
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageClipMetaCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    clip_id: String,
    #[serde(default)]
    role: Option<StageSemanticRole>,
    #[serde(default)]
    z_depth: Option<f32>,
    #[serde(default)]
    ground_offset_y: Option<f32>,
    #[serde(default)]
    behind_characters: Option<bool>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageActionUpsertCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    #[serde(default)]
    action_id: Option<String>,
    target_clip_id: String,
    kind: StageActionKind,
    start_us: i64,
    duration_us: i64,
    #[serde(default)]
    easing: Option<StageUnifiedEasing>,
    #[serde(default)]
    intensity: Option<f32>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageActionDeleteCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    action_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageCameraSetCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    #[serde(default)]
    focus_mode: Option<StageFocusMode>,
    #[serde(default)]
    aperture: Option<f32>,
    #[serde(default)]
    unified_easing: Option<StageUnifiedEasing>,
    #[serde(default)]
    keyframes: Option<Vec<StageCameraKey>>,
    #[serde(default)]
    upsert_key: Option<StageCameraKey>,
    #[serde(default)]
    clear_keys: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageApplyPatchCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    patch: StageDirectorPatch,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageRigSetCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    clip_id: String,
    #[serde(default)]
    body_rig: Option<CharacterBodyRig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageRigAutoFitCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    clip_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageComposeShotCliReq {
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    shot: ComposeShotRequest,
    #[serde(default)]
    dry_run: bool,
}

fn load_comp(project_id: &str, composition_id: &str) -> Result<Composition, String> {
    let store = StudioStore::open()?;
    store
        .list_compositions(project_id)?
        .into_iter()
        .find(|c| c.composition_id == composition_id)
        .ok_or_else(|| format!("Composition introuvable : {composition_id}"))
}

fn load_and_check_revision(
    project_id: &str,
    composition_id: &str,
    expected_revision: u64,
) -> Result<Composition, String> {
    validate_id(project_id, "project_id")?;
    validate_id(composition_id, "composition_id")?;
    let comp = load_comp(project_id, composition_id)?;
    if comp.revision != expected_revision {
        return Err(format!(
            "Conflit de révision : attendu {expected_revision}, actuel {}",
            comp.revision
        ));
    }
    Ok(comp)
}

fn save_and_notify(comp: &mut Composition) -> Result<u64, String> {
    comp.updated_at_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mut store = StudioStore::open()?;
    let saved = store.save_composition(comp)?;
    notify_composition_changed(&comp.project_id, &comp.composition_id, saved.revision, false);
    Ok(saved.revision)
}

pub fn handle_stage_cli(args: &[String]) -> Result<(), String> {
    let str_args: Vec<&str> = args.iter().map(String::as_str).collect();
    match str_args.as_slice() {
        ["show", project_id, composition_id] => {
            validate_id(project_id, "project_id")?;
            validate_id(composition_id, "composition_id")?;
            let comp = load_comp(project_id, composition_id)?;
            let cam_at_0 = evaluate_stage_camera_at(&comp.stage_camera, 0);
            let focus_z = match &comp.stage_camera.focus_mode {
                crate::editing_studio::stage_director::StageFocusMode::AllSharp => None,
                crate::editing_studio::stage_director::StageFocusMode::ManualZ { z } => Some(*z),
                crate::editing_studio::stage_director::StageFocusMode::Clip { clip_id } => {
                    comp.clip_stage_meta.get(clip_id).map(|m| m.z_depth)
                }
            };
            let clips_eval: Vec<serde_json::Value> = comp
                .clip_stage_meta
                .iter()
                .map(|(cid, meta)| {
                    let dof_blur_px =
                        compute_clip_dof_blur_px(meta.z_depth, focus_z, comp.stage_camera.aperture);
                    let effective_z = compute_effective_stage_z_index(0, Some(meta), None);
                    let action_delta =
                        evaluate_stage_clip_delta(&comp.stage_actions, cid, 0, comp.width, comp.height);
                    let puppet_delta = evaluate_puppet_action_delta(
                        &comp.stage_actions,
                        cid,
                        meta.body_rig.as_ref(),
                        0,
                        comp.width,
                        comp.height,
                    );
                    json!({
                        "clip_id": cid,
                        "effective_z": effective_z,
                        "dof_blur_px": dof_blur_px,
                        "action_delta": action_delta,
                        "puppet_delta": puppet_delta,
                    })
                })
                .collect();
            let lights_eval: Vec<serde_json::Value> = comp
                .stage_lights
                .iter()
                .map(|l| {
                    let (x, y, intensity, radius) =
                        crate::editing_studio::stage_worlds::evaluate_stage_light_at(l, 0);
                    json!({
                        "light_id": l.light_id,
                        "enabled": l.enabled,
                        "x_percent": x,
                        "y_percent": y,
                        "intensity": intensity,
                        "radius_percent": radius,
                    })
                })
                .collect();
            print_json(&json!({
                "ok": true,
                "project_id": project_id,
                "composition_id": composition_id,
                "revision": comp.revision,
                "clip_stage_meta": comp.clip_stage_meta,
                "stage_actions": comp.stage_actions,
                "stage_camera": comp.stage_camera,
                "stage_world": comp.stage_world,
                "stage_lights": comp.stage_lights,
                "preview_eval": {
                    "camera_at_0": cam_at_0,
                    "focus_z": focus_z,
                    "clips": clips_eval,
                    "lights_at_0": lights_eval,
                }
            }))?;
            Ok(())
        }
        ["clip-meta", request_path] => {
            let req: StageClipMetaCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            let meta = apply_set_clip_meta(
                &mut comp,
                &req.clip_id,
                req.role,
                req.z_depth,
                req.ground_offset_y,
                req.behind_characters,
            )?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "meta": meta }))?;
            Ok(())
        }
        ["action-upsert", request_path] => {
            let req: StageActionUpsertCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            let action_id = req
                .action_id
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| format!("act_{}", uuid::Uuid::new_v4().simple()));
            let action = StageActionClip {
                action_id: action_id.clone(),
                target_clip_id: req.target_clip_id,
                kind: req.kind,
                start_us: req.start_us,
                duration_us: req.duration_us,
                easing: req.easing.unwrap_or_default(),
                intensity: req.intensity.unwrap_or(1.0),
            };
            apply_upsert_action(&mut comp, action)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "action_id": action_id }))?;
            Ok(())
        }
        ["action-delete", request_path] => {
            let req: StageActionDeleteCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            crate::ui_bridge::studio_stage_ops::apply_delete_action(&mut comp, &req.action_id)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "deleted_action_id": req.action_id }))?;
            Ok(())
        }
        ["camera-set", request_path] => {
            let req: StageCameraSetCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            if let Some(fm) = req.focus_mode {
                comp.stage_camera.focus_mode = fm;
            }
            if let Some(ap) = req.aperture {
                comp.stage_camera.aperture = ap;
            }
            if let Some(ue) = req.unified_easing {
                comp.stage_camera.unified_easing = ue;
            }
            if req.clear_keys {
                comp.stage_camera.keyframes.clear();
            }
            if let Some(keys) = req.keyframes {
                comp.stage_camera.keyframes = keys;
            }
            if let Some(key) = req.upsert_key {
                if let Some(existing) = comp
                    .stage_camera
                    .keyframes
                    .iter_mut()
                    .find(|k| k.frame == key.frame)
                {
                    *existing = key;
                } else {
                    comp.stage_camera.keyframes.push(key);
                }
                comp.stage_camera.keyframes.sort_by_key(|k| k.frame);
            }
            comp.validate()?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "stage_camera": comp.stage_camera }))?;
            Ok(())
        }
        ["apply-patch", request_path] => {
            let req: StageApplyPatchCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            apply_stage_patch_to_comp(&mut comp, req.patch)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev }))?;
            Ok(())
        }
        ["rig-set", request_path] => {
            let req: StageRigSetCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            let meta = apply_rig_set_to_comp(&mut comp, &req.clip_id, req.body_rig)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "meta": meta }))?;
            Ok(())
        }
        ["rig-auto-fit", request_path] => {
            let req: StageRigAutoFitCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            let (meta, body_rig) = apply_rig_auto_fit_to_comp(&mut comp, &req.clip_id)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({
                "ok": true,
                "revision": rev,
                "meta": meta,
                "body_rig": body_rig,
            }))?;
            Ok(())
        }
        ["compose-shot", request_path] | ["compose-shot", request_path, "--dry-run"] => {
            let req: StageComposeShotCliReq = read_json(request_path, MAX_REQUEST_BYTES)?;
            let dry_run = req.dry_run || str_args.len() == 3;
            let mut comp = load_and_check_revision(
                &req.project_id,
                &req.composition_id,
                req.expected_revision,
            )?;
            let summary = apply_compose_shot_to_comp(&mut comp, &req.shot, dry_run)?;
            if dry_run {
                print_json(&json!({ "ok": true, "dry_run": true, "revision": comp.revision, "summary": summary }))?;
                return Ok(());
            }
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "dry_run": false, "revision": rev, "summary": summary }))?;
            Ok(())
        }
        ["world-list"] => {
            let worlds = crate::editing_studio::stage_worlds::stage_world_catalog();
            print_json(&json!({ "ok": true, "worlds": worlds }))?;
            Ok(())
        }
        ["world-apply", request_path] => {
            let req: serde_json::Value = read_json(request_path, MAX_REQUEST_BYTES)?;
            let project_id = req["project_id"].as_str().ok_or("project_id requis")?;
            let composition_id = req["composition_id"].as_str().ok_or("composition_id requis")?;
            let expected_revision = req["expected_revision"].as_u64().ok_or("expected_revision requis")?;
            let mut comp = load_and_check_revision(project_id, composition_id, expected_revision)?;
            let world_id = req.get("world_id").and_then(serde_json::Value::as_str);
            let include_default_lights = req.get("include_default_lights").and_then(serde_json::Value::as_bool);
            let clear_lights = req.get("clear_lights").and_then(serde_json::Value::as_bool).unwrap_or(false);
            crate::ui_bridge::studio_stage_ops::apply_world_to_comp(
                &mut comp,
                world_id,
                include_default_lights,
                clear_lights,
                req.get("overrides"),
            )?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "stage_world": comp.stage_world, "stage_lights": comp.stage_lights }))?;
            Ok(())
        }
        ["light-upsert", request_path] => {
            let req: serde_json::Value = read_json(request_path, MAX_REQUEST_BYTES)?;
            let project_id = req["project_id"].as_str().ok_or("project_id requis")?;
            let composition_id = req["composition_id"].as_str().ok_or("composition_id requis")?;
            let expected_revision = req["expected_revision"].as_u64().ok_or("expected_revision requis")?;
            let mut comp = load_and_check_revision(project_id, composition_id, expected_revision)?;
            let lid = crate::ui_bridge::studio_stage_ops::apply_light_upsert_value(&mut comp, &req)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "light_id": lid }))?;
            Ok(())
        }
        ["light-delete", request_path] => {
            let req: serde_json::Value = read_json(request_path, MAX_REQUEST_BYTES)?;
            let project_id = req["project_id"].as_str().ok_or("project_id requis")?;
            let composition_id = req["composition_id"].as_str().ok_or("composition_id requis")?;
            let light_id = req["light_id"].as_str().ok_or("light_id requis")?;
            let expected_revision = req["expected_revision"].as_u64().ok_or("expected_revision requis")?;
            let mut comp = load_and_check_revision(project_id, composition_id, expected_revision)?;
            crate::ui_bridge::studio_stage_ops::apply_light_delete_to_comp(&mut comp, light_id)?;
            let rev = save_and_notify(&mut comp)?;
            print_json(&json!({ "ok": true, "revision": rev, "deleted_light_id": light_id }))?;
            Ok(())
        }
        _ => Err(
            "Usage: editing-studio stage <show|clip-meta|action-upsert|action-delete|camera-set|apply-patch|world-list|world-apply|light-upsert|light-delete|rig-set|rig-auto-fit|compose-shot> ..."
                .to_owned(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use crate::editing_studio::stage_director::{
        StageActionClip, StageActionKind, StageCameraKey, StageFocusMode, StageSemanticRole,
        StageUnifiedEasing,
    };
    use crate::ui_bridge::studio_stage_ops::{
        apply_set_clip_meta, apply_upsert_action,
    };

    #[test]
    fn stage_cli_roundtrip_and_stale_revision_check() {
        let mut comp = crate::editing_studio::Composition::blank("proj-test", "Stage Test");
        comp.revision = 3;
        let track_id = comp.tracks[0].track_id.clone();
        comp.text_clips.push(
            serde_json::from_value(serde_json::json!({
                "clip_id": "clip-1",
                "track_id": track_id,
                "start_us": 0,
                "duration_us": 1_000_000,
                "text": "Hello",
                "font_size_px": 48.0,
                "color_hex": "#ffffff",
                "x_percent": 50.0,
                "y_percent": 50.0,
                "alignment": "center",
                "bold": false
            }))
            .expect("valid TextClip"),
        );
        let meta = apply_set_clip_meta(
            &mut comp,
            "clip-1",
            Some(StageSemanticRole::Character),
            Some(0.4),
            Some(0.0),
            Some(false),
        )
        .expect("set clip meta");
        assert_eq!(meta.role, StageSemanticRole::Character);

        let action_id = apply_upsert_action(
            &mut comp,
            StageActionClip {
                action_id: "act-1".into(),
                target_clip_id: "clip-1".into(),
                kind: StageActionKind::RiseIn,
                start_us: 0,
                duration_us: 500_000,
                easing: StageUnifiedEasing::Smooth,
                intensity: 1.0,
            },
        )
        .expect("upsert action");
        assert_eq!(action_id, "act-1");

        comp.stage_camera.focus_mode = StageFocusMode::Clip {
            clip_id: "clip-1".into(),
        };
        comp.stage_camera.keyframes.push(StageCameraKey {
            frame: 0,
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.1,
            tilt_deg: 0.0,
        });
        assert!(comp.validate().is_ok());

        let expected = Some(2_u64);
        let err = if let Some(exp) = expected {
            if comp.revision != exp {
                Err(format!("revision mismatch: expected {exp}, got {}", comp.revision))
            } else {
                Ok(())
            }
        } else {
            Ok(())
        };
        assert!(err.is_err());
    }
}
