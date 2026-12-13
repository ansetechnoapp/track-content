//! Atelier Audio CLI (`editing-studio audio *`).

#[path = "voice_ops.rs"]
pub mod voice_ops;

use crate::agent_cli::print_json;
use crate::editing_studio::{StudioStore, build_track_ducking_edits, load_project_audio_results};
use crate::ui_bridge::cli_notify::notify_composition_changed;
use serde_json::{Value, json};

fn read_json_file(path: &str) -> Result<Value, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Impossible de lire {path} : {e}"))?;
    serde_json::from_str(&raw).map_err(|e| format!("JSON invalide dans {path} : {e}"))
}

fn require_str<'a>(val: &'a Value, key: &str) -> Result<&'a str, String> {
    val.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Champ requis manquant : {key}"))
}

pub fn handle_audio_cli(args: &[String]) -> Result<(), String> {
    match args {
        [sub, rest @ ..] if sub == "voice" => voice_ops::handle_voice_cli(rest),
        [sub, project_id] if sub == "results" => {
            let results = load_project_audio_results(project_id)?;
            print_json(&json!({ "project_id": project_id, "results": results }))
        }
        [sub, req_path] if sub == "review-result" => {
            let req = read_json_file(req_path)?;
            let project_id = require_str(&req, "project_id")
                .or_else(|_| require_str(&req, "projectId"))?;
            let request_id = require_str(&req, "request_id")
                .or_else(|_| require_str(&req, "requestId"))?;
            let _composition_id = req
                .get("composition_id")
                .or_else(|| req.get("compositionId"))
                .and_then(Value::as_str);
            let status = require_str(&req, "review_status")
                .or_else(|_| require_str(&req, "reviewStatus"))?;
            let results = load_project_audio_results(project_id)?;
            let result = results
                .iter()
                .find(|r| r.request_id == request_id)
                .ok_or_else(|| format!("Résultat audio introuvable : {request_id}"))?;
            let updated = crate::editing_studio::record_project_audio_decision(
                result,
                request_id,
                project_id,
                status,
            )?;
            print_json(&json!({
                "ok": true,
                "project_id": project_id,
                "request_id": request_id,
                "review_status": status,
                "result": updated,
            }))
        }
        [sub, req_path] if sub == "duck" => {
            let req = read_json_file(req_path)?;
            let project_id = require_str(&req, "project_id")?;
            let composition_id = require_str(&req, "composition_id")?;
            let mut store = StudioStore::open()?;
            let mut comp = store
                .list_compositions(project_id)?
                .into_iter()
                .find(|c| c.composition_id == composition_id)
                .ok_or_else(|| format!("Composition introuvable : {composition_id}"))?;
            if let Some(rev) = req.get("expected_revision").and_then(Value::as_u64)
                && comp.revision != rev
            {
                return Err(format!("STALE_REVISION: attendu {rev}, courant {}", comp.revision));
            }
            let edits = build_track_ducking_edits(
                &comp,
                crate::editing_studio::AudioClipKind::Music,
                req.get("enabled").and_then(Value::as_bool).unwrap_or(true),
                req.get("target_gain").and_then(Value::as_f64).unwrap_or(0.25) as f32,
            );
            for edit in &edits {
                comp.apply_text_audio_edit(edit)?;
            }
            comp.validate()?;
            let saved = store.save_composition(&comp)?;
            notify_composition_changed(project_id, &saved.composition_id, saved.revision, false);
            print_json(&json!({ "ok": true, "revision": saved.revision, "edits": edits }))
        }
        [sub, req_path] if sub == "track-flags" => {
            let req = read_json_file(req_path)?;
            let project_id = require_str(&req, "project_id")?;
            let composition_id = require_str(&req, "composition_id")?;
            let track_id = require_str(&req, "track_id")?;
            let mut store = StudioStore::open()?;
            let mut comp = store
                .list_compositions(project_id)?
                .into_iter()
                .find(|c| c.composition_id == composition_id)
                .ok_or_else(|| format!("Composition introuvable : {composition_id}"))?;
            if let Some(rev) = req.get("expected_revision").and_then(Value::as_u64)
                && comp.revision != rev
            {
                return Err(format!("STALE_REVISION: attendu {rev}, courant {}", comp.revision));
            }
            let track = comp
                .tracks
                .iter_mut()
                .find(|t| t.track_id == track_id)
                .ok_or_else(|| format!("Piste introuvable : {track_id}"))?;
            if let Some(m) = req.get("muted").and_then(Value::as_bool) {
                track.muted = m;
            }
            if let Some(v) = req.get("visible").and_then(Value::as_bool) {
                track.visible = v;
            }
            if let Some(l) = req.get("locked").and_then(Value::as_bool) {
                track.locked = l;
            }
            comp.validate()?;
            let saved = store.save_composition(&comp)?;
            notify_composition_changed(project_id, &saved.composition_id, saved.revision, false);
            print_json(&json!({ "ok": true, "track_id": track_id, "revision": saved.revision }))
        }
        [sub, req_path] if sub == "clip-update" => {
            let req = read_json_file(req_path)?;
            let project_id = require_str(&req, "project_id")?;
            let composition_id = require_str(&req, "composition_id")?;
            let clip_id = require_str(&req, "clip_id")?;
            let mut store = StudioStore::open()?;
            let mut comp = store
                .list_compositions(project_id)?
                .into_iter()
                .find(|c| c.composition_id == composition_id)
                .ok_or_else(|| format!("Composition introuvable : {composition_id}"))?;
            if let Some(rev) = req.get("expected_revision").and_then(Value::as_u64)
                && comp.revision != rev
            {
                return Err(format!("STALE_REVISION: attendu {rev}, courant {}", comp.revision));
            }
            let clip = comp
                .audio_clips
                .iter_mut()
                .find(|c| c.clip_id == clip_id)
                .ok_or_else(|| format!("Clip audio introuvable : {clip_id}"))?;
            if let Some(g) = req.get("gain").and_then(Value::as_f64) {
                clip.gain = g as f32;
            }
            if let Some(s) = req.get("start_us").and_then(Value::as_i64) {
                clip.start_us = s;
            }
            if let Some(d) = req.get("duration_us").and_then(Value::as_i64) {
                clip.duration_us = d;
            }
            if let Some(fi) = req.get("fade_in_us").and_then(Value::as_i64) {
                clip.fade_in_us = fi;
            }
            if let Some(fo) = req.get("fade_out_us").and_then(Value::as_i64) {
                clip.fade_out_us = fo;
            }
            comp.validate()?;
            let saved = store.save_composition(&comp)?;
            notify_composition_changed(project_id, &saved.composition_id, saved.revision, false);
            print_json(&json!({ "ok": true, "clip_id": clip_id, "revision": saved.revision }))
        }
        _ => Err(
            "Usage: editing-studio audio <duck|track-flags|clip-update|review-result <request.json> | results <project-id>>"
                .to_owned(),
        ),
    }
}
