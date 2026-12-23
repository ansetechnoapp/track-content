use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::agent_runtime::contract::validate_id;
use crate::editing_studio::{
    CodeMotionSpec, Composition, CompositionAspectRatio, CompositionClipEffectKind,
    CompositionRenderEngine, GraphicClip, MAX_COMPOSITION_DURATION_US, ProjectArtifactRoots,
    StudioStore, TextClipBoxStyle, code_motion_runtimes_summary, normalize_code_motion,
    validate_code_motion, vector_rig::{VectorRigSpec, validate_vector_rig},
};

pub const COMMANDS: &[&str] = &[
    "editing-studio motion capabilities",
    "editing-studio motion validate <spec-or-request.json>",
    "editing-studio motion preview-frames <request.json>",
    "editing-studio motion craft-catalog",
    "editing-studio motion craft-render <request.json> [--dry-run]",
    "editing-studio motion craft-recipe <project-id> <clip-id> [--composition <id>]",
    "editing-studio motion craft-update <request.json>",
    "editing-studio motion craft-unpack <request.json>",
    "editing-studio motion fast-preview [<request.json> | --project <id> --start-sec 0 --end-sec 30 --measure-audio-only]",
    "editing-studio motion scene-export <project-id> <composition-id>",
    "editing-studio motion scene-apply <request.json>",
    "editing-studio motion bake-audio-reactive <request.json>",
    "editing-studio motion camera-25d <request.json>",
    "editing-studio motion import-svg <request.json>",
    "editing-studio motion combine-graphics <request.json>",
    "editing-studio motion align-clips <request.json>",
    "editing-studio motion upsert-transform-group <request.json>",
    "editing-studio motion batch-keyframes <request.json>",
];

const DEFAULT_PREVIEW_DURATION_US: i64 = 2_000_000;
const MAX_PREVIEW_DURATION_US: i64 = 30_000_000;
const MAX_PREVIEW_FRAMES: usize = 12;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ValidateMotionRequest {
    #[serde(default)]
    code_motion: Option<CodeMotionSpec>,
    #[serde(default)]
    vector_rig: Option<VectorRigSpec>,
    #[serde(default)]
    box_style: Option<TextClipBoxStyle>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewFramesRequest {
    project_id: String,
    #[serde(default)]
    composition_id: Option<String>,
    #[serde(default)]
    duration_us: Option<i64>,
    #[serde(default)]
    width: Option<u32>,
    #[serde(default)]
    height: Option<u32>,
    #[serde(default)]
    fps_num: Option<u32>,
    #[serde(default)]
    fps_den: Option<u32>,
    #[serde(default)]
    frame_times_us: Option<Vec<i64>>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    color_hex: Option<String>,
    #[serde(default)]
    box_style: Option<TextClipBoxStyle>,
    #[serde(default)]
    code_motion: Option<CodeMotionSpec>,
    #[serde(default)]
    vector_rig: Option<VectorRigSpec>,
}

#[derive(Debug, Serialize)]
struct RenderedPreviewFrame {
    time_us: i64,
    frame_index: usize,
    path: String,
    size_bytes: u64,
    sha256: String,
}

pub fn capabilities() -> Result<(), String> {
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "commands": COMMANDS,
        "creative_ladder": [
            {
                "level": 1,
                "name": "Montage & habillage natif",
                "when": "Coupes, B-roll, rythme, sous-titres, zooms/pans, transitions, étalonnage ou effets simples sur clips existants.",
                "contract": "editing-studio timeline edit <request.json> (VideoClip, ImageClip, TextClip, GraphicClip, AudioClip, keyframes Bézier, clip_effects, set_clip_blend_mode, set_clip_mask, create_transform_group)",
                "native_effects": CompositionClipEffectKind::ALL.iter().map(|effect| json!({
                    "kind": effect,
                    "label": effect.label(),
                    "category": effect.category(),
                })).collect::<Vec<_>>(),
                "blend_modes": ["normal", "add", "multiply", "screen", "darken", "lighten"],
                "clip_mask_shapes": ["rectangle", "rounded_rect", "ellipse"],
                "transform_groups": "create_transform_group {group_id, name, member_clip_ids} puis set_keyframe sur clip_id = group_id",
                "animation_properties": ["position_x", "position_y", "scale_x", "scale_y", "rotation_degrees", "opacity"],
                "interpolations": ["hold", "linear", "cubic_bezier"]
            },
            {
                "level": 2,
                "name": "Vectoriel paramétrique (Illustrator léger)",
                "when": "Formes géométriques, grilles, jauges, viseurs caméra, icônes ou illustrations vectorielles légères.",
                "contract": "GraphicClip.box_style.vector_rig (VectorRig v1) ou asset .svg importé sur piste",
                "vector_rig_elements": ["rect", "circle", "line", "grid", "bars", "nodes", "viewfinder", "split_backdrop", "path"],
                "vector_rig_easings": ["linear", "ease_out", "snappy", "spring"]
            },
            {
                "level": 3,
                "name": "Motion & compositing avancé (After Effects + Illustrator multicouche)",
                "when": "SVG multicouche animé, Trim Paths, stagger, fausse interface UI animée, data-viz, morph/masques complexes ou scène 3D produit.",
                "contract": "editing-studio motion craft-render <request.json> (8 composants 30 fps natifs ré-éditables + présence humaine + 20 glyphes/logoPath) ou GraphicClip.box_style.code_motion",
                "auto_resolved_runtime_fields": ["runtimeVersion", "runtimeSha256"],
                "runtimes": code_motion_runtimes_summary()
            },
            {
                "level": 4,
                "name": "Pipelines spécialisés externes",
                "when": "Illustrations réalistes/stylisées à générer, retouche photo destructive ou personnage 2D articulé.",
                "tools": [
                    {"name": "Google Flow", "use": "Génération d'images contextuelles"},
                    {"name": "GIMP", "use": "Retouche photo lossless + XCF (video.gimp-image-treatment-*)"},
                    {"name": "VTracer", "use": "Vectorisation d'image en 3 couches SVG (background/character/prop)"},
                    {"name": "OpenToonz", "use": "Personnages 2D découpés exportés en WebM VP9 avec canal alpha"}
                ]
            }
        ],
        "motion_workspace_v2": {
            "schema_version": "motion-scene-patch.v1",
            "schema_path": "schemas/motion-scene-patch.v1.schema.json",
            "rpc_methods": [
                "studio.motion.craft.catalog",
                "studio.motion.craft.render",
                "studio.motion.craft.get_recipe",
                "studio.motion.craft.preview_html",
                "studio.motion.craft.save_recipe",
                "studio.motion.craft.update_clip",
                "studio.motion.craft.unpack_layers",
                "studio.motion.craft.fast_preview",
                "studio.composition.import_svg_graphic",
                "studio.composition.combine_graphics",
                "studio.composition.bake_audio_reactive",
                "studio.composition.apply_camera_25d",
                "studio.composition.export_motion_scene_json",
                "studio.composition.apply_motion_scene_json"
            ]
        },
        "recommended_agent_loop": [
            "1. Consulter les composants 30 fps natifs : `editing-studio motion craft-catalog`.",
            "2. Rendre via `editing-studio motion craft-render <request.json> [--dry-run]` (avec DesignTokens + DomPreRenderAudit).",
            "3. Ajuster un clip existant via `editing-studio motion craft-recipe` + `craft-update` (ou depuis l'onglet Scène de l'Inspecteur).",
            "4. Poser sur la timeline via `insertOnTimeline: true` ou `editing-studio timeline edit`."
        ],
        "examples": {
            "gsap_svg_clip": {
                "action": "add_graphic_clip",
                "track_id": "track-overlay",
                "start_us": 0,
                "duration_us": 3_000_000,
                "label": "Schéma SVG animé",
                "color_hex": "#38BDF8",
                "x_percent": 50.0,
                "y_percent": 50.0,
                "box_style": {
                    "width_percent": 100.0,
                    "height_percent": 100.0,
                    "code_motion": {
                        "engine": "gsap_local",
                        "entrySource": "globalThis.init = (stage, width, height) => { stage.innerHTML = '<svg viewBox=\"0 0 100 100\" style=\"width:100%;height:100%\"><path id=\"arc\" d=\"M15 70 Q50 15 85 70\" fill=\"none\" stroke=\"#38BDF8\" stroke-width=\"4\" stroke-dasharray=\"120\" stroke-dashoffset=\"120\"/></svg>'; gsap.to('#arc', { strokeDashoffset: 0, duration: 1.4, ease: 'power2.out' }); };"
                    }
                }
            }
        }
    }))
}

pub fn validate(request_path: &str) -> Result<(), String> {
    let raw_value: Value = read_json(request_path, MAX_REQUEST_BYTES)?;
    if let Ok(mut spec) = serde_json::from_value::<CodeMotionSpec>(raw_value.clone()) {
        normalize_code_motion(&mut spec);
        validate_code_motion(&spec)?;
        return print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "valid": true,
            "kind": "code_motion",
            "normalized": spec,
        }));
    }
    if let Ok(rig) = serde_json::from_value::<VectorRigSpec>(raw_value.clone()) {
        validate_vector_rig(&rig)?;
        return print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "valid": true,
            "kind": "vector_rig",
            "normalized": rig,
        }));
    }
    let request: ValidateMotionRequest = serde_json::from_value(raw_value).map_err(|error| {
        format!(
            "Spécification motion invalide (attendu CodeMotionSpec, VectorRigSpec ou objet {{code_motion, vector_rig, box_style}}) : {error}"
        )
    })?;
    if request.code_motion.is_none()
        && request.vector_rig.is_none()
        && request.box_style.is_none()
    {
        return Err("Fournis au moins `code_motion`, `vector_rig` ou `box_style`.".into());
    }
    let mut normalized_code_motion = request.code_motion;
    if let Some(spec) = normalized_code_motion.as_mut() {
        normalize_code_motion(spec);
        validate_code_motion(spec)?;
    }
    if let Some(rig) = &request.vector_rig {
        validate_vector_rig(rig)?;
    }
    let mut normalized_box_style = request.box_style;
    if let Some(style) = normalized_box_style.as_mut() {
        if let Some(spec) = style.code_motion.as_mut() {
            normalize_code_motion(spec);
        }
        crate::editing_studio::validate_clip_box_style(style)?;
    }
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "valid": true,
        "kind": "motion_bundle",
        "normalized": {
            "code_motion": normalized_code_motion,
            "vector_rig": request.vector_rig,
            "box_style": normalized_box_style,
        }
    }))
}

pub fn preview_frames(request_path: &str) -> Result<(), String> {
    let request: PreviewFramesRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    validate_id(&request.project_id, "project_id")?;

    let desktop_root = crate::desktop_data::root()?;
    let executable = std::env::current_exe()
        .map_err(|error| format!("Impossible de localiser l’exécutable Desktop : {error}"))?;
    let distribution_root = crate::script_bridge::distribution_root(&executable)?;
    let runner = distribution_root.join("tools/studio-hyperframes-composition-render.mjs");
    if !runner.is_file() {
        return Err(format!("Runner de rendu natif absent : {}", runner.display()));
    }
    let runtime_dir = resolve_runtime_dir(&distribution_root)?;
    let node_exe = runtime_dir.join("node.exe");
    if !node_exe.is_file() {
        return Err(format!("Runtime node.exe absent : {}", node_exe.display()));
    }

    let (composition, preview_start_us, preview_end_us, frame_times_us) =
        build_preview_composition(&request)?;

    let run_id = uuid::Uuid::new_v4().to_string();
    let temp_comp_dir = desktop_root
        .join("editing-studio")
        .join(&request.project_id)
        .join("compositions")
        .join(&composition.composition_id);
    let preview_dir = temp_comp_dir.join("previews").join(&run_id);
    fs::create_dir_all(&preview_dir)
        .map_err(|error| format!("Impossible de préparer le dossier de preview : {error}"))?;

    let manifest_path = preview_dir.join("manifest.json");
    let raw_path = preview_dir.join("preview.h264");
    let output_path = preview_dir.join("preview.mp4");
    let report_path = preview_dir.join("report.json");

    let manifest_bytes = serde_json::to_vec_pretty(&composition)
        .map_err(|error| format!("Sérialisation du manifeste de preview impossible : {error}"))?;
    fs::write(&manifest_path, manifest_bytes)
        .map_err(|error| format!("Écriture du manifeste de preview impossible : {error}"))?;

    let frame_times_json = serde_json::to_string(&frame_times_us)
        .map_err(|error| format!("Sérialisation des instants de preview impossible : {error}"))?;

    let output = crate::system_command::background_command(&node_exe)
        .current_dir(&distribution_root)
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", &runtime_dir)
        .args([
            runner.to_string_lossy().as_ref(),
            "--manifest",
            manifest_path.to_string_lossy().as_ref(),
            "--raw",
            raw_path.to_string_lossy().as_ref(),
            "--output",
            output_path.to_string_lossy().as_ref(),
            "--report",
            report_path.to_string_lossy().as_ref(),
            "--run-id",
            &run_id,
            "--preview-start-us",
            &preview_start_us.to_string(),
            "--preview-end-us",
            &preview_end_us.to_string(),
            "--preview-frame-times-us",
            &frame_times_json,
        ])
        .output()
        .map_err(|error| format!("Lancement du rendu preview-frames impossible : {error}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let _ = fs::remove_dir_all(&temp_comp_dir);
        return Err(format!(
            "Le rendu preview-frames a échoué (code {:?}) : {}{}",
            output.status.code(),
            stderr.trim(),
            if stdout.trim().is_empty() {
                String::new()
            } else {
                format!("\n{}", stdout.trim())
            }
        ));
    }

    let report_bytes = fs::read(&report_path)
        .map_err(|error| format!("Rapport preview-frames illisible : {error}"))?;
    let report: Value = serde_json::from_slice(&report_bytes)
        .map_err(|error| format!("JSON preview-frames invalide : {error}"))?;

    let staging_frames_dir = resolve_staging_frames_dir(&request.project_id, &desktop_root, &run_id)?;
    fs::create_dir_all(&staging_frames_dir)
        .map_err(|error| format!("Impossible de créer le dossier de frames : {error}"))?;

    let mut frames = Vec::new();
    for (idx, frame) in report["targetFrames"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let source_path = frame["path"]
            .as_str()
            .map(PathBuf::from)
            .ok_or("Une frame rendue ne contient pas son chemin.")?;
        let dest_name = format!("frame-{:03}.png", idx + 1);
        let dest_path = staging_frames_dir.join(dest_name);
        fs::copy(&source_path, &dest_path)
            .map_err(|error| format!("Copie de frame impossible : {error}"))?;
        let bytes = fs::read(&dest_path)
            .map_err(|error| format!("Lecture de frame impossible : {error}"))?;
        let sha = format!("{:x}", Sha256::digest(&bytes));
        frames.push(RenderedPreviewFrame {
            time_us: frame["timeUs"].as_i64().unwrap_or(0),
            frame_index: frame["frameIndex"].as_u64().unwrap_or(idx as u64) as usize,
            path: dest_path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            sha256: sha,
        });
    }

    let _ = fs::remove_dir_all(&temp_comp_dir);

    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "run_id": run_id,
        "project_id": request.project_id,
        "composition_id": composition.composition_id,
        "duration_us": preview_end_us,
        "width": composition.width,
        "height": composition.height,
        "frames_dir": staging_frames_dir.to_string_lossy(),
        "frames": frames,
    }))
}

fn resolve_runtime_dir(distribution_root: &Path) -> Result<PathBuf, String> {
    for candidate in [
        distribution_root.join("runtime"),
        distribution_root.join("native/track-content-desktop/runtime"),
    ] {
        if candidate.join("node.exe").is_file() {
            return candidate
                .canonicalize()
                .map_err(|error| format!("Impossible de résoudre le runtime Desktop : {error}"));
        }
    }
    Err("Le dossier runtime local (node.exe + ffmpeg) est introuvable.".into())
}

fn resolve_staging_frames_dir(
    project_id: &str,
    desktop_root: &Path,
    run_id: &str,
) -> Result<PathBuf, String> {
    if let Ok(roots) = ProjectArtifactRoots::for_project_id(project_id)
        && let Some(media_dir) = roots.media_directory
    {
        return Ok(media_dir
            .join(".staging")
            .join(format!("motion-preview-{run_id}")));
    }
    Ok(desktop_root
        .join("editing-studio")
        .join(project_id)
        .join("motion-previews")
        .join(run_id))
}

fn build_preview_composition(
    request: &PreviewFramesRequest,
) -> Result<(Composition, i64, i64, Vec<i64>), String> {
    let composition = if let Some(composition_id) = request.composition_id.as_deref()
        && request.box_style.is_none()
        && request.code_motion.is_none()
        && request.vector_rig.is_none()
    {
        let store = StudioStore::open()?;
        let mut loaded = super::timeline::find_composition(&store, &request.project_id, composition_id)?;
        loaded.render_engine = CompositionRenderEngine::Hyperframes;
        loaded
    } else {
        let mut style = request.box_style.clone().unwrap_or_default();
        if let Some(code_motion) = request.code_motion.clone() {
            style.code_motion = Some(code_motion);
        }
        if let Some(vector_rig) = request.vector_rig.clone() {
            style.vector_rig = Some(vector_rig);
        }
        if let Some(spec) = style.code_motion.as_mut() {
            normalize_code_motion(spec);
        }
        if style.width_percent.is_none() {
            style.width_percent = Some(100.0);
        }
        if style.height_percent.is_none() {
            style.height_percent = Some(100.0);
        }
        crate::editing_studio::validate_clip_box_style(&style)?;

        let duration_us = request.duration_us.unwrap_or(DEFAULT_PREVIEW_DURATION_US);
        if !(100_000..=MAX_COMPOSITION_DURATION_US).contains(&duration_us)
            || duration_us > MAX_PREVIEW_DURATION_US
        {
            return Err("duration_us doit être compris entre 100 ms et 30 s pour preview-frames.".into());
        }
        let width = request.width.unwrap_or(540);
        let height = request.height.unwrap_or(960);
        if !(16..=3840).contains(&width)
            || !(16..=3840).contains(&height)
            || !width.is_multiple_of(2)
            || !height.is_multiple_of(2)
        {
            return Err("Les dimensions preview doivent être paires entre 16 et 3840 px.".into());
        }
        let fps_num = request.fps_num.unwrap_or(30);
        let fps_den = request.fps_den.unwrap_or(1);
        if fps_num == 0 || fps_den == 0 || fps_num / fps_den > 60 {
            return Err("La cadence preview-frames doit être comprise entre 1 et 60 i/s.".into());
        }

        let mut comp = Composition::blank(&request.project_id, "Motion Preview");
        comp.composition_id = format!("motion-preview-{}", uuid::Uuid::new_v4());
        comp.aspect_ratio = if width > height {
            Some(CompositionAspectRatio::Landscape16x9)
        } else {
            Some(CompositionAspectRatio::Portrait9x16)
        };
        comp.width = width;
        comp.height = height;
        comp.fps_num = fps_num;
        comp.fps_den = fps_den;
        comp.render_engine = CompositionRenderEngine::Hyperframes;
        let track_id = comp.tracks[0].track_id.clone();
        comp.graphic_clips.push(GraphicClip {
            clip_id: "motion-preview-clip".into(),
            track_id,
            start_us: 0,
            duration_us,
            label: request
                .label
                .clone()
                .unwrap_or_else(|| "Motion Preview".to_owned()),
            color_hex: request
                .color_hex
                .clone()
                .unwrap_or_else(|| "#38BDF8".to_owned()),
            x_percent: 50.0,
            y_percent: 50.0,
            box_style: style,
            placeholder_label: None,
        });
        comp
    };

    composition.validate()?;
    let total_duration = composition.duration_us();
    if total_duration <= 0 {
        return Err("La composition à prévisualiser a une durée nulle.".into());
    }
    let preview_end_us = total_duration.min(MAX_PREVIEW_DURATION_US);
    let frame_step_us = ((1_000_000 * i64::from(composition.fps_den))
        / i64::from(composition.fps_num.max(1)))
    .max(1);
    let max_time_us = (preview_end_us - 1).max(0);
    let frame_times_us = match &request.frame_times_us {
        Some(times) if !times.is_empty() => {
            if times.len() > MAX_PREVIEW_FRAMES {
                return Err(format!(
                    "preview-frames accepte au plus {MAX_PREVIEW_FRAMES} instants par appel."
                ));
            }
            for &t in times {
                if t < 0 || t >= preview_end_us {
                    return Err("Un instant demandé sort de la plage de preview.".into());
                }
            }
            times.clone()
        }
        _ => {
            let last = (preview_end_us - frame_step_us).max(0).min(max_time_us);
            let mut defaults = vec![
                0,
                (preview_end_us / 4).min(max_time_us),
                (preview_end_us / 2).min(max_time_us),
                ((preview_end_us * 3) / 4).min(max_time_us),
                last,
            ];
            defaults.sort_unstable();
            defaults.dedup();
            defaults
        }
    };

    Ok((composition, 0, preview_end_us, frame_times_us))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_composition_auto_resolves_gsap_runtime_and_default_frames() {
        let req: PreviewFramesRequest = serde_json::from_str(
            r#"{
                "project_id": "cli-local",
                "duration_us": 2000000,
                "code_motion": {
                    "engine": "gsap_local",
                    "entrySource": "globalThis.init = (stage) => { gsap.to(stage, { opacity: 1, duration: 1 }); };"
                }
            }"#,
        )
        .unwrap();
        let (comp, start, end, frames) = build_preview_composition(&req).unwrap();
        assert_eq!(start, 0);
        assert_eq!(end, 2_000_000);
        assert_eq!(frames.len(), 5);
        assert_eq!(
            comp.graphic_clips[0]
                .box_style
                .code_motion
                .as_ref()
                .unwrap()
                .runtime_version,
            "gsap-3.14.2"
        );
    }
}

pub fn handle_motion_cli(args: &[String]) -> Result<(), String> {
    use crate::ui_bridge::studio_motion_ops as ops;

    let read_json_val = |path: &str| -> Result<Value, String> {
        let raw = fs::read_to_string(path).map_err(|e| format!("Lecture {path} : {e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("JSON invalide {path} : {e}"))
    };
    let get_str = |v: &Value, a: &str, b: &str| -> Option<String> {
        v.get(a).or_else(|| v.get(b)).and_then(Value::as_str).map(str::to_owned)
    };
    let get_i64 = |v: &Value, a: &str, b: &str| -> Option<i64> {
        v.get(a).or_else(|| v.get(b)).and_then(Value::as_i64)
    };
    let get_f32 = |v: &Value, a: &str, b: &str| -> Option<f32> {
        v.get(a).or_else(|| v.get(b)).and_then(Value::as_f64).map(|x| x as f32)
    };
    let get_str_vec = |v: &Value, a: &str, b: &str| -> Vec<String> {
        v.get(a)
            .or_else(|| v.get(b))
            .and_then(Value::as_array)
            .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default()
    };

    let apply_op = |req_path: &str,
                    op: &dyn Fn(&mut Composition, &Value) -> Result<Value, String>|
     -> Result<(), String> {
        let req = read_json_val(req_path)?;
        let pid = get_str(&req, "project_id", "projectId").unwrap_or_default();
        let cid = get_str(&req, "composition_id", "compositionId").unwrap_or_default();
        let rev = req
            .get("expected_revision")
            .or_else(|| req.get("expectedRevision"))
            .and_then(Value::as_u64)
            .ok_or_else(|| "expected_revision est requis.".to_owned())?;
        let mut store = StudioStore::open()?;
        let mut comp = store
            .list_compositions(&pid)?
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable : {cid}"))?;
        if comp.revision != rev {
            return Err(format!("STALE_REVISION: attendu {rev}, courant {}", comp.revision));
        }
        let detail = op(&mut comp, &req)?;
        comp.validate()?;
        let saved = store.save_composition(&comp)?;
        crate::ui_bridge::cli_notify::notify_composition_changed(
            &pid,
            &saved.composition_id,
            saved.revision,
            false,
        );
        print_json(&json!({
            "ok": true,
            "composition_id": saved.composition_id,
            "revision": saved.revision,
            "detail": detail,
        }))
    };

    match args {
        [sub] if sub == "craft-catalog" => {
            print_json(&crate::editing_studio::motion_craft::motion_craft_catalog_json())
        }
        [sub, rest @ ..] if sub == "craft-render" => {
            let dry_run = rest.iter().any(|flag| flag == "--dry-run");
            let req_path = rest
                .iter()
                .find(|arg| !arg.starts_with("--"))
                .ok_or_else(|| {
                    "Usage: editing-studio motion craft-render <request.json> [--dry-run]"
                        .to_owned()
                })?;
            let req: crate::editing_studio::motion_craft::MotionCraftRenderRequest =
                read_json(req_path, MAX_REQUEST_BYTES)?;
            let res = crate::editing_studio::motion_craft::render_motion_craft_clip(&req, dry_run)?;
            if !dry_run
                && let Some(pid) = req.project_id.as_deref().filter(|s| !s.trim().is_empty())
                && let Some(cid) = res.get("compositionId").and_then(Value::as_str)
                && let Some(rev) = res.get("revision").and_then(Value::as_u64)
            {
                crate::ui_bridge::cli_notify::notify_composition_changed(pid, cid, rev, false);
            }
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "craft-recipe" => {
            if rest.len() < 2 {
                return Err(
                    "Usage: editing-studio motion craft-recipe <project-id> <clip-id> [--composition <id>]"
                        .to_owned(),
                );
            }
            let pid = &rest[0];
            let clip_id = &rest[1];
            let mut comp_id: Option<&str> = None;
            let mut i = 2usize;
            while i < rest.len() {
                match rest[i].as_str() {
                    "--composition" | "--composition-id" => {
                        comp_id = Some(
                            rest.get(i + 1)
                                .ok_or("Valeur manquante après --composition.")?
                                .as_str(),
                        );
                        i += 2;
                    }
                    other => {
                        return Err(format!("Option inconnue pour motion craft-recipe : {other}"));
                    }
                }
            }
            let res = crate::editing_studio::motion_craft::get_motion_craft_clip_recipe(
                pid, comp_id, clip_id,
            )?;
            print_json(&res)
        }
        [sub, req_path] if sub == "craft-update" => {
            let req: crate::editing_studio::motion_craft::MotionCraftUpdateClipRequest =
                read_json(req_path, MAX_REQUEST_BYTES)?;
            let res = crate::editing_studio::motion_craft::update_motion_craft_clip_on_timeline(&req)?;
            if let Some(cid) = res.get("compositionId").and_then(Value::as_str)
                && let Some(rev) = res.get("revision").and_then(Value::as_u64)
            {
                crate::ui_bridge::cli_notify::notify_composition_changed(
                    &req.project_id,
                    cid,
                    rev,
                    false,
                );
            }
            print_json(&res)
        }
        [sub, req_path] if sub == "craft-unpack" => {
            let req: crate::editing_studio::motion_craft_unpack::MotionCraftUnpackRequest =
                read_json(req_path, MAX_REQUEST_BYTES)?;
            let res =
                crate::editing_studio::motion_craft_unpack::unpack_motion_craft_clip_on_timeline(
                    &req,
                )?;
            if let Some(cid) = res.get("compositionId").and_then(Value::as_str)
                && let Some(rev) = res.get("revision").and_then(Value::as_u64)
            {
                crate::ui_bridge::cli_notify::notify_composition_changed(
                    &req.project_id,
                    cid,
                    rev,
                    false,
                );
            }
            print_json(&res)
        }
        [sub, rest @ ..] if sub == "fast-preview" => {
            let req = parse_fast_preview_cli_args(rest)?;
            let res = crate::editing_studio::fast_preview::run_fast_preview(&req)?;
            print_json(&res)
        }
        [sub, pid, cid] if sub == "scene-export" => {
            let store = StudioStore::open()?;
            let comp = store
                .list_compositions(pid)?
                .into_iter()
                .find(|c| c.composition_id == *cid)
                .ok_or_else(|| format!("Composition introuvable : {cid}"))?;
            let scene = ops::build_motion_scene_json(&comp);
            print_json(&json!({
                "project_id": pid,
                "composition_id": comp.composition_id,
                "revision": comp.revision,
                "scene": scene,
            }))
        }
        [sub, p] if sub == "scene-apply" => apply_op(p, &|comp, req| {
            let patch = req.get("patch").unwrap_or(req);
            ops::apply_motion_scene_json(comp, patch)
        }),
        [sub, p] if sub == "bake-audio-reactive" => apply_op(p, &|comp, req| {
            let target_clip_id = get_str(req, "target_clip_id", "targetClipId")
                .ok_or_else(|| "target_clip_id requis.".to_owned())?;
            let audio_clip_id = get_str(req, "audio_clip_id", "audioClipId")
                .ok_or_else(|| "audio_clip_id requis.".to_owned())?;
            let audio_clip = comp
                .audio_clips
                .iter()
                .find(|c| c.clip_id == audio_clip_id)
                .ok_or_else(|| format!("Clip audio introuvable : {audio_clip_id}"))?;
            let asset = comp
                .assets
                .iter()
                .find(|a| a.asset_id == audio_clip.asset_id)
                .ok_or_else(|| format!("Asset audio introuvable : {}", audio_clip.asset_id))?;
            let profile = crate::editing_studio::peak_profile::load_or_build(
                Path::new(&asset.path),
                audio_clip.duration_us,
            )?;
            let opts = ops::AudioReactiveBakeOptions {
                property: get_str(req, "property", "property")
                    .unwrap_or_else(|| "scale_x".to_owned()),
                amplitude: req
                    .get("amplitude")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.25),
                base_value: req
                    .get("base_value")
                    .or_else(|| req.get("baseValue"))
                    .and_then(Value::as_f64),
                smoothing: req
                    .get("smoothing")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.35),
                threshold: req
                    .get("threshold")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.05),
                step_frames: req
                    .get("step_frames")
                    .or_else(|| req.get("stepFrames"))
                    .and_then(Value::as_u64)
                    .unwrap_or(2) as u32,
                replace_existing: req
                    .get("replace_existing")
                    .or_else(|| req.get("replaceExisting"))
                    .and_then(Value::as_bool)
                    .unwrap_or(true),
            };
            let count = ops::apply_bake_audio_reactive(comp, &target_clip_id, &audio_clip_id, &profile, &opts)?;
            Ok(json!({ "keyframes_written": count }))
        }),
        [sub, p] if sub == "camera-25d" => apply_op(p, &|comp, req| {
            let opts = ops::Camera25dOptions {
                start_us: get_i64(req, "start_us", "startUs").unwrap_or(0),
                duration_us: get_i64(req, "duration_us", "durationUs").unwrap_or(2_000_000),
                zoom: req.get("zoom").and_then(Value::as_f64).unwrap_or(1.12),
                pan_x: req.get("pan_x").or_else(|| req.get("panX")).and_then(Value::as_f64).unwrap_or(0.0),
                pan_y: req.get("pan_y").or_else(|| req.get("panY")).and_then(Value::as_f64).unwrap_or(0.0),
                tilt_deg: req.get("tilt_deg").or_else(|| req.get("tiltDeg")).and_then(Value::as_f64).unwrap_or(0.0),
                easing: get_str(req, "easing", "easing").unwrap_or_else(|| "ease_in_out".to_owned()),
                track_depths: parse_track_depths(req),
                clip_ids: {
                    let ids = get_str_vec(req, "clip_ids", "clipIds");
                    if ids.is_empty() { None } else { Some(ids) }
                },
            };
            let count = ops::apply_camera_25d(comp, &opts)?;
            Ok(json!({ "clips_affected": count }))
        }),
        [sub, p] if sub == "import-svg" => apply_op(p, &|comp, req| {
            let markup = if let Some(m) = get_str(req, "svg_markup", "svgMarkup") {
                m
            } else if let Some(svg_path) = get_str(req, "svg_path", "svgPath") {
                let path = Path::new(&svg_path);
                if !crate::project_media_paths::is_allowed_media_path(path) {
                    return Err(format!("Chemin SVG refusé : {svg_path}"));
                }
                fs::read_to_string(path).map_err(|e| format!("Lecture SVG {svg_path} : {e}"))?
            } else {
                return Err("svg_markup ou svg_path requis.".to_owned());
            };
            let clip_id = get_str(req, "clip_id", "clipId")
                .unwrap_or_else(|| format!("svg-{}", comp.graphic_clips.len() + 1));
            let label = get_str(req, "label", "label").unwrap_or_else(|| "SVG".to_owned());
            let start_us = get_i64(req, "start_us", "startUs").unwrap_or(0);
            let duration_us = get_i64(req, "duration_us", "durationUs").unwrap_or(3_000_000);
            let x_percent = get_f32(req, "x_percent", "xPercent").unwrap_or(50.0);
            let y_percent = get_f32(req, "y_percent", "yPercent").unwrap_or(50.0);
            let width_percent = get_f32(req, "width_percent", "widthPercent");
            let height_percent = get_f32(req, "height_percent", "heightPercent");
            let requested_track = get_str(req, "track_id", "trackId");
            let count = ops::apply_import_svg_graphic(
                comp,
                clip_id.clone(),
                &markup,
                label,
                start_us,
                duration_us,
                x_percent,
                y_percent,
                width_percent,
                height_percent,
                requested_track,
            )?;
            Ok(json!({ "clip_id": clip_id, "elements": count }))
        }),
        [sub, p] if sub == "combine-graphics" => apply_op(p, &|comp, req| {
            let clip_ids = get_str_vec(req, "clip_ids", "clipIds");
            let operation = get_str(req, "operation", "operation")
                .unwrap_or_else(|| "merge".to_owned());
            let new_clip_id = get_str(req, "new_clip_id", "newClipId")
                .unwrap_or_else(|| format!("combined-{}", comp.graphic_clips.len() + 1));
            ops::apply_combine_graphics(comp, &clip_ids, &operation, new_clip_id.clone())?;
            Ok(json!({ "new_clip_id": new_clip_id }))
        }),
        [sub, p] if sub == "align-clips" => apply_op(p, &|comp, req| {
            let clip_ids = get_str_vec(req, "clip_ids", "clipIds");
            let alignment = get_str(req, "alignment", "alignment")
                .ok_or_else(|| "alignment requis.".to_owned())?;
            let playhead_us = get_i64(req, "playhead_us", "playheadUs").unwrap_or(0);
            ops::apply_align_clips(comp, &clip_ids, &alignment, playhead_us)?;
            Ok(json!({ "aligned": clip_ids.len() }))
        }),
        [sub, p] if sub == "upsert-transform-group" => apply_op(p, &|comp, req| {
            let group_id = get_str(req, "group_id", "groupId");
            let name = get_str(req, "name", "name");
            let member_clip_ids = get_str_vec(req, "member_clip_ids", "memberClipIds");
            let gid = ops::apply_upsert_transform_group(
                comp,
                group_id.as_deref(),
                name.as_deref(),
                &member_clip_ids,
            )?;
            Ok(json!({ "group_id": gid }))
        }),
        [sub, p] if sub == "batch-keyframes" => apply_op(p, &|comp, req| {
            let clip_id = get_str(req, "clip_id", "clipId")
                .ok_or_else(|| "clip_id requis.".to_owned())?;
            let remove = req.get("remove").and_then(Value::as_array).cloned().unwrap_or_default();
            let upsert = req.get("upsert").and_then(Value::as_array).cloned().unwrap_or_default();
            ops::apply_batch_update_keyframes(comp, &clip_id, &remove, &upsert)?;
            Ok(json!({ "updated": true }))
        }),
        _ => Err("Usage: editing-studio motion <craft-catalog|craft-render|craft-recipe|craft-update|craft-unpack|fast-preview|scene-export|scene-apply|bake-audio-reactive|camera-25d|import-svg|combine-graphics|align-clips|upsert-transform-group|batch-keyframes>".to_owned()),
    }
}

fn parse_fast_preview_cli_args(
    args: &[String],
) -> Result<crate::editing_studio::fast_preview::FastPreviewRequest, String> {
    if let Some(first) = args.first()
        && !first.starts_with("--")
    {
        return read_json(first, MAX_REQUEST_BYTES);
    }
    let mut obj = serde_json::Map::new();
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--project" | "--project-id" => {
                let v = args.get(i + 1).ok_or("Valeur manquante après --project.")?;
                obj.insert("projectId".to_owned(), json!(v));
                i += 2;
            }
            "--composition" | "--composition-id" => {
                let v = args.get(i + 1).ok_or("Valeur manquante après --composition.")?;
                obj.insert("compositionId".to_owned(), json!(v));
                i += 2;
            }
            "--start-sec" => {
                let v: f64 = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --start-sec.")?
                    .parse()
                    .map_err(|_| "--start-sec doit être un nombre.".to_owned())?;
                obj.insert("startSec".to_owned(), json!(v));
                i += 2;
            }
            "--end-sec" => {
                let v: f64 = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --end-sec.")?
                    .parse()
                    .map_err(|_| "--end-sec doit être un nombre.".to_owned())?;
                obj.insert("endSec".to_owned(), json!(v));
                i += 2;
            }
            "--width" => {
                let v: u32 = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --width.")?
                    .parse()
                    .map_err(|_| "--width doit être un entier.".to_owned())?;
                obj.insert("width".to_owned(), json!(v));
                i += 2;
            }
            "--height" => {
                let v: u32 = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --height.")?
                    .parse()
                    .map_err(|_| "--height doit être un entier.".to_owned())?;
                obj.insert("height".to_owned(), json!(v));
                i += 2;
            }
            "--fps" => {
                let v: u32 = args
                    .get(i + 1)
                    .ok_or("Valeur manquante après --fps.")?
                    .parse()
                    .map_err(|_| "--fps doit être un entier.".to_owned())?;
                obj.insert("fps".to_owned(), json!(v));
                i += 2;
            }
            "--out" | "--output" => {
                let v = args.get(i + 1).ok_or("Valeur manquante après --out.")?;
                obj.insert("outputPath".to_owned(), json!(v));
                i += 2;
            }
            "--measure-audio-only" => {
                obj.insert("measureAudioOnly".to_owned(), json!(true));
                i += 1;
            }
            other => return Err(format!("Option inconnue pour motion fast-preview : {other}")),
        }
    }
    serde_json::from_value(Value::Object(obj))
        .map_err(|e| format!("Paramètres fast-preview invalides : {e}"))
}

fn parse_track_depths(req: &Value) -> std::collections::HashMap<String, f64> {
    req.get("track_depths")
        .or_else(|| req.get("trackDepths"))
        .and_then(Value::as_object)
        .map(|obj| {
            obj.iter()
                .filter_map(|(k, v)| v.as_f64().filter(|n| n.is_finite()).map(|n| (k.clone(), n)))
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod c3_tests {
    #[test]
    fn cli_motion_scene_export_and_apply_roundtrip() {
        let mut comp = crate::editing_studio::Composition::blank("proj-c3", "comp-c3");
        comp.composition_id = "comp-c3".to_owned();
        let scene = crate::ui_bridge::studio_motion_ops::build_motion_scene_json(&comp);
        assert_eq!(
            scene.get("schema_version").and_then(serde_json::Value::as_str),
            Some("motion-scene-patch.v1")
        );
        let applied = crate::ui_bridge::studio_motion_ops::apply_motion_scene_json(&mut comp, &scene)
            .expect("apply_motion_scene_json roundtrip");
        assert!(applied.is_object());
        let err = super::handle_motion_cli(&[]).unwrap_err();
        assert!(err.contains("scene-export"));
        assert!(err.contains("scene-apply"));
    }

    #[test]
    fn parse_track_depths_handles_snake_camel_non_finite_and_absent() {
        let snake = serde_json::json!({
            "track_depths": { "bg": 0.25, "fg": 1.5 }
        });
        let parsed_snake = super::parse_track_depths(&snake);
        assert_eq!(parsed_snake.get("bg").copied(), Some(0.25));
        assert_eq!(parsed_snake.get("fg").copied(), Some(1.5));

        let camel = serde_json::json!({
            "trackDepths": { "mid": 0.75, "bad": "nan", "nullv": null }
        });
        let parsed_camel = super::parse_track_depths(&camel);
        assert_eq!(parsed_camel.len(), 1);
        assert_eq!(parsed_camel.get("mid").copied(), Some(0.75));

        let absent = serde_json::json!({});
        assert!(super::parse_track_depths(&absent).is_empty());
    }
}
