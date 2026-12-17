use serde_json::{Value, json};

use crate::agent_cli::print_json;
use crate::editing_studio::StudioStore;
use crate::editing_studio::visual_fx_ir::{
    ColorGradeSpec, ColorLutPreset, TransitionKind, apply_grade_in_comp, clear_grade_in_comp,
    compile_visual_fx_ir, create_adjustment_layer_in_comp, delete_adjustment_layer_in_comp,
    remove_transition_in_comp, upsert_transition_in_comp,
};

fn take_flag(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i + 1 < args.len() {
        if args[i] == name {
            return Some(args[i + 1].clone());
        }
        i += 1;
    }
    None
}

fn resolve_project_id(args: &[String]) -> Result<String, String> {
    if let Some(pid) = take_flag(args, "--project")
        && !pid.trim().is_empty()
    {
        return Ok(pid);
    }
    let db = crate::storage::Database::open()?;
    if let Ok(Some(active_val)) = db.setting_value("active_project_id")
        && let Some(active) = active_val.as_str()
        && !active.trim().is_empty()
    {
        return Ok(active.trim().to_string());
    }
    Err("Aucun projet actif trouvé (préciser --project <id>).".to_string())
}

fn load_comp(
    args: &[String],
) -> Result<(StudioStore, crate::editing_studio::Composition), String> {
    let project_id = resolve_project_id(args)?;
    let comp_id = take_flag(args, "--composition");
    let store = StudioStore::open()?;
    let comps = store.list_compositions(&project_id)?;
    let comp = if let Some(cid) = comp_id.as_deref() {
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
    Ok((store, comp))
}

pub fn run_visual_fx_ir(args: &[String]) -> Result<(), String> {
    let (_store, comp) = load_comp(args)?;
    let ir = compile_visual_fx_ir(&comp);
    let val = serde_json::to_value(ir).map_err(|e| e.to_string())?;
    print_json(&val)
}

pub fn run_transitions(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "list" => {
            let (_store, comp) = load_comp(args)?;
            let available: Vec<Value> = TransitionKind::all()
                .iter()
                .map(|k| json!({ "kind": k.slug(), "label": k.label_fr(), "category": k.category() }))
                .collect();
            print_json(&json!({ "transitions": comp.clip_transitions, "available": available }))
        }
        "set" => {
            let (mut store, mut comp) = load_comp(args)?;
            let kind_raw = take_flag(args, "--kind").ok_or("--kind requis")?;
            let kind = TransitionKind::from_slug(&kind_raw)?;
            let dur_us = take_flag(args, "--duration-ms")
                .and_then(|v| v.parse::<i64>().ok())
                .map(|ms| ms.saturating_mul(1000))
                .unwrap_or_else(|| kind.default_duration_us());
            let playhead_us = take_flag(args, "--playhead-us")
                .and_then(|v| v.parse::<i64>().ok())
                .unwrap_or(0);
            let from_clip = take_flag(args, "--from-clip");
            let to_clip = take_flag(args, "--to-clip");
            let tr = upsert_transition_in_comp(
                &mut comp,
                from_clip.as_deref(),
                to_clip.as_deref(),
                kind,
                dur_us,
                playhead_us,
            )?;
            comp.revision = comp.revision.saturating_add(1);
            store.save_composition(&comp)?;
            print_json(&json!({ "transition": tr, "revision": comp.revision }))
        }
        "remove" => {
            let (mut store, mut comp) = load_comp(args)?;
            let id = take_flag(args, "--id").ok_or("--id requis")?;
            let removed = remove_transition_in_comp(&mut comp, &id)?;
            comp.revision = comp.revision.saturating_add(1);
            store.save_composition(&comp)?;
            print_json(&json!({ "removed": removed, "revision": comp.revision }))
        }
        _ => Err(format!("Sous-commande transitions inconnue : {subcommand}")),
    }
}

pub fn run_grade(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "apply" => {
            let (mut store, mut comp) = load_comp(args)?;
            let clip_id = take_flag(args, "--clip-id");
            let mut grade = if let Some(lut) = take_flag(args, "--lut") {
                ColorGradeSpec::from_lut_preset(ColorLutPreset::from_slug(&lut)?)
            } else {
                ColorGradeSpec::default()
            };
            if let Some(v) = take_flag(args, "--exposure").and_then(|s| s.parse::<f32>().ok()) {
                grade.exposure = v;
            }
            if let Some(v) = take_flag(args, "--contrast").and_then(|s| s.parse::<f32>().ok()) {
                grade.contrast = v;
            }
            if let Some(v) = take_flag(args, "--saturation").and_then(|s| s.parse::<f32>().ok()) {
                grade.saturation = v;
            }
            if let Some(v) = take_flag(args, "--temperature").and_then(|s| s.parse::<f32>().ok()) {
                grade.temperature = v;
            }
            if let Some(v) = take_flag(args, "--vignette").and_then(|s| s.parse::<f32>().ok()) {
                grade.vignette = v;
            }
            if let Some(v) = take_flag(args, "--intensity").and_then(|s| s.parse::<f32>().ok()) {
                grade.intensity = v;
            }
            let target = apply_grade_in_comp(&mut comp, clip_id.as_deref(), grade.sanitized())?;
            comp.revision = comp.revision.saturating_add(1);
            store.save_composition(&comp)?;
            print_json(&json!({ "clipId": target, "grade": grade.sanitized(), "revision": comp.revision }))
        }
        "clear" => {
            let (mut store, mut comp) = load_comp(args)?;
            let id = take_flag(args, "--clip-id").ok_or("--clip-id requis")?;
            let cleared = clear_grade_in_comp(&mut comp, &id);
            comp.revision = comp.revision.saturating_add(1);
            store.save_composition(&comp)?;
            print_json(&json!({ "cleared": cleared, "revision": comp.revision }))
        }
        _ => Err(format!("Sous-commande grade inconnue : {subcommand}")),
    }
}

pub fn run_adjustment_layer(subcommand: &str, args: &[String]) -> Result<(), String> {
    match subcommand {
        "list" => {
            let (_store, comp) = load_comp(args)?;
            print_json(&json!({ "adjustmentLayers": comp.adjustment_layers }))
        }
        "create" => {
            let (mut store, mut comp) = load_comp(args)?;
            let name = take_flag(args, "--name").ok_or("--name requis")?;
            let start_us = take_flag(args, "--start-us")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(0);
            let duration_us = take_flag(args, "--duration-us")
                .and_then(|s| s.parse::<i64>().ok())
                .unwrap_or(5_000_000);
            let grade = if let Some(lut) = take_flag(args, "--lut") {
                ColorGradeSpec::from_lut_preset(ColorLutPreset::from_slug(&lut)?)
            } else {
                ColorGradeSpec::default()
            };
            let layer = create_adjustment_layer_in_comp(
                &mut comp,
                &name,
                start_us,
                duration_us,
                grade,
            )?;
            comp.revision = comp.revision.saturating_add(1);
            store.save_composition(&comp)?;
            print_json(&json!({ "layer": layer, "revision": comp.revision }))
        }
        "delete" => {
            let (mut store, mut comp) = load_comp(args)?;
            let id = take_flag(args, "--id").ok_or("--id requis")?;
            let deleted = delete_adjustment_layer_in_comp(&mut comp, &id);
            comp.revision = comp.revision.saturating_add(1);
            store.save_composition(&comp)?;
            print_json(&json!({ "deleted": deleted, "revision": comp.revision }))
        }
        _ => Err(format!("Sous-commande adjustment-layer inconnue : {subcommand}")),
    }
}
