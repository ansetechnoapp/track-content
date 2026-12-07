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
                "contract": "GraphicClip.box_style.code_motion (CodeMotionSpec déterministe) suivi dans Code & Artefacts",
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
                "studio.composition.import_svg_graphic",
                "studio.composition.combine_graphics",
                "studio.composition.bake_audio_reactive",
                "studio.composition.apply_camera_25d",
                "studio.composition.export_motion_scene_json",
                "studio.composition.apply_motion_scene_json"
            ]
        },
        "recommended_agent_loop": [
            "1. Choisir le niveau minimal adapté (Natif -> VectorRig -> CodeMotion/GSAP/Three -> Externe).",
            "2. Valider la spec avant insertion : `editing-studio motion validate <spec.json>`.",
            "3. Inspecter visuellement 3 à 5 instants clés : `editing-studio motion preview-frames <request.json>`.",
            "4. Poser sur la timeline via `editing-studio timeline edit` (`add_graphic_clip` / `add_text_clip`)."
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
        return Err(format!("Runner HyperFrames absent : {}", runner.display()));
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
    Err("Le dossier runtime (node.exe + hyperframes + ffmpeg) est introuvable.".into())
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
