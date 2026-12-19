//! Matérialisation atomique réelle d'un `FrameCanvasDocument` en plan parallaxe 2.5D dans SQLite.

use super::{
    FrameCanvasDocument, FrameLayer, FrameLayerKind, StageSemanticRole, components, store,
};
use crate::editing_studio::animation::{AnimationProperty, CompositionKeyframe, KeyframeInterpolation};
use crate::editing_studio::composition::{
    Composition, CompositionAssetKind, CompositionTrack, ImageClip, TextAlignment, TextClip,
};
use crate::editing_studio::stage_director::{
    ClipStageMeta, StageCameraKey, StageFocusMode, StageSemanticRole as CompStageRole,
};
use crate::editing_studio::store::StudioStore;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterializeRequest {
    pub doc_id: String,
    #[serde(default = "default_duration_sec")]
    pub duration_sec: f64,
    #[serde(default)]
    pub start_timecode_sec: Option<f64>,
    #[serde(default = "default_camera_preset")]
    pub camera_preset: String,
    #[serde(default = "default_true")]
    pub as_subproject: bool,
    #[serde(default)]
    pub subproject_name: Option<String>,
    #[serde(default)]
    pub dry_run: bool,
}

fn default_duration_sec() -> f64 {
    4.5
}
fn default_camera_preset() -> String {
    "parallax_push_in".to_owned()
}
fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterializeResult {
    pub ok: bool,
    pub dry_run: bool,
    pub doc_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub start_us: i64,
    pub duration_us: i64,
    pub camera_preset: String,
    pub applied_overscan_scale: f32,
    pub created_clip_ids: Vec<String>,
    pub subproject_id: Option<String>,
}

fn to_comp_stage_role(role: &StageSemanticRole) -> CompStageRole {
    match role {
        StageSemanticRole::Background => CompStageRole::Background,
        StageSemanticRole::Prop => CompStageRole::Prop,
        StageSemanticRole::Character => CompStageRole::Character,
        StageSemanticRole::Title => CompStageRole::Title,
    }
}

fn ensure_track(comp: &mut Composition, name: &str) -> String {
    if let Some(t) = comp.tracks.iter().find(|t| t.name == name) {
        return t.track_id.clone();
    }
    let track_id = format!("trk_fd_{}", uuid::Uuid::new_v4().simple());
    comp.tracks.push(CompositionTrack {
        track_id: track_id.clone(),
        name: name.to_owned(),
        locked: false,
        visible: true,
        muted: false,
    });
    track_id
}

fn track_name_for_layer(layer: &FrameLayer) -> &'static str {
    match layer.role {
        StageSemanticRole::Background => "FD · Décor",
        StageSemanticRole::Prop => "FD · Plan moyen",
        StageSemanticRole::Character => "FD · Sujet",
        StageSemanticRole::Title => "FD · Titres/Callouts",
    }
}

pub fn materialize_frame_document(req: &MaterializeRequest) -> Result<MaterializeResult, String> {
    let mut doc = store::load_document(&req.doc_id)?;
    if req.dry_run {
        let mut preview_doc = doc.clone();
        preview_doc.camera_preview.camera_preset = req.camera_preset.clone();
        preview_doc.recompute_overscan();
        let duration_us = (req.duration_sec.clamp(0.5, 60.0) * 1_000_000.0).round() as i64;
        let start_us = req
            .start_timecode_sec
            .map(|s| (s.max(0.0) * 1_000_000.0).round() as i64)
            .unwrap_or(preview_doc.timecode_us);
        let created_clip_ids = preview_doc
            .layers
            .iter()
            .filter(|l| l.visible)
            .map(|l| format!("fd_dry_{}", l.layer_id))
            .collect();
        return Ok(MaterializeResult {
            ok: true,
            dry_run: true,
            doc_id: preview_doc.doc_id,
            project_id: preview_doc.project_id,
            composition_id: preview_doc.composition_id,
            start_us,
            duration_us,
            camera_preset: req.camera_preset.clone(),
            applied_overscan_scale: preview_doc.overscan.required_scale,
            created_clip_ids,
            subproject_id: None,
        });
    }

    let mut studio_store = StudioStore::open()?;
    let frame_conn = store::open_db()?;
    let res = materialize_document_into_store(&mut studio_store, &frame_conn, &mut doc, req)?;
    store::save_document_in_conn(&frame_conn, &doc)?;
    Ok(res)
}

pub fn materialize_document_into_store(
    studio_store: &mut StudioStore,
    subproj_conn: &Connection,
    doc: &mut FrameCanvasDocument,
    req: &MaterializeRequest,
) -> Result<MaterializeResult, String> {
    let duration_sec = req.duration_sec.clamp(0.5, 60.0);
    let duration_us = (duration_sec * 1_000_000.0).round() as i64;
    let start_us = req
        .start_timecode_sec
        .map(|s| (s.max(0.0) * 1_000_000.0).round() as i64)
        .unwrap_or(doc.timecode_us);

    doc.camera_preview.camera_preset = req.camera_preset.clone();
    doc.recompute_overscan();
    let required_overscan = doc.overscan.required_scale.max(1.06);
    for layer in &mut doc.layers {
        if layer.role == StageSemanticRole::Background {
            if layer.scale_x < required_overscan {
                layer.scale_x = required_overscan;
            }
            if layer.scale_y < required_overscan {
                layer.scale_y = required_overscan;
            }
        }
    }
    doc.recompute_overscan();

    let comps = studio_store.list_compositions(&doc.project_id)?;
    let mut comp = comps
        .iter()
        .find(|c| c.composition_id == doc.composition_id)
        .or_else(|| {
            if doc.composition_id.is_empty() || doc.composition_id == "main" {
                comps.first()
            } else {
                None
            }
        })
        .cloned()
        .ok_or_else(|| format!("Composition introuvable pour matérialisation : {}", doc.composition_id))?;

    let doc_dir = store::frame_doc_media_dir(&doc.project_id, &doc.doc_id)?;
    let fps = (comp.fps_num.max(1) as f64) / (comp.fps_den.max(1) as f64);
    let start_frame = ((start_us as f64 / 1_000_000.0) * fps).round() as u32;
    let end_frame = (((start_us + duration_us) as f64 / 1_000_000.0) * fps).round().max((start_frame + 1) as f64) as u32;

    let mut created_clip_ids = Vec::new();
    let mut subject_clip_id: Option<String> = None;

    for (idx, layer) in doc.layers.iter().enumerate() {
        if !layer.visible {
            continue;
        }
        let track_id = ensure_track(&mut comp, track_name_for_layer(layer));
        let clip_id = format!("fd_{}_{}", idx, uuid::Uuid::new_v4().simple());

        if layer.kind == FrameLayerKind::TextLayer
            && let Some(txt) = &layer.text
        {
            comp.text_clips.push(TextClip {
                clip_id: clip_id.clone(),
                track_id,
                start_us,
                duration_us,
                text: txt.content.clone(),
                font_size_px: txt.font_size_px.max(12.0),
                color_hex: txt.color_hex.clone(),
                x_percent: ((layer.x_norm + layer.w_norm * 0.5) * 100.0).clamp(0.0, 100.0),
                y_percent: ((layer.y_norm + layer.h_norm * 0.5) * 100.0).clamp(0.0, 100.0),
                alignment: TextAlignment::Center,
                bold: txt.font_weight >= 600,
                box_style: None,
            });
            comp.clip_stage_meta.insert(
                clip_id.clone(),
                ClipStageMeta {
                    role: to_comp_stage_role(&layer.role),
                    z_depth: layer.z_depth,
                    ground_offset_y: 0.0,
                    behind_characters: layer.behind_characters,
                    body_rig: None,
                },
            );
            created_clip_ids.push(clip_id);
            continue;
        }

        let resolved_asset_path = if layer.kind == FrameLayerKind::CalloutComponent
            && let Some(spec) = &layer.component
        {
            let lw = (layer.w_norm * doc.width as f32).max(160.0) as u32;
            let lh = (layer.h_norm * doc.height as f32).max(64.0) as u32;
            let svg = components::render_component_svg(spec, lw, lh);
            let svg_path = doc_dir.join(format!("mat_comp_{idx}_{}.svg", layer.layer_id));
            std::fs::write(&svg_path, svg).map_err(|e| format!("Écriture SVG composant impossible : {e}"))?;
            Some(svg_path.to_string_lossy().to_string())
        } else if layer.kind == FrameLayerKind::VectorShape
            && let Some(vs) = &layer.vector
        {
            let lw = (layer.w_norm * doc.width as f32).max(120.0) as u32;
            let lh = (layer.h_norm * doc.height as f32).max(80.0) as u32;
            let fill = vs.fill_hex.as_deref().unwrap_or("#38bdf8");
            let stroke = vs.stroke_hex.as_deref().unwrap_or("#38bdf8");
            let svg = match vs.shape.as_str() {
                "ellipse" | "circle" => format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{lw}" height="{lh}" viewBox="0 0 100 100"><ellipse cx="50" cy="50" rx="46" ry="46" fill="{fill}" stroke="{stroke}" stroke-width="{}"/></svg>"#,
                    vs.stroke_width
                ),
                "arrow" => format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{lw}" height="{lh}" viewBox="0 0 100 100"><path d="M 8 72 Q 50 10 88 50 M 72 34 L 88 50 L 68 58" fill="none" stroke="{stroke}" stroke-width="{}" stroke-linecap="round" stroke-linejoin="round"/></svg>"#,
                    vs.stroke_width
                ),
                _ => format!(
                    r#"<svg xmlns="http://www.w3.org/2000/svg" width="{lw}" height="{lh}" viewBox="0 0 100 100"><rect x="4" y="4" width="92" height="92" rx="10" fill="{fill}" stroke="{stroke}" stroke-width="{}"/></svg>"#,
                    vs.stroke_width
                ),
            };
            let svg_path = doc_dir.join(format!("mat_vec_{idx}_{}.svg", layer.layer_id));
            std::fs::write(&svg_path, svg).map_err(|e| format!("Écriture SVG vecteur impossible : {e}"))?;
            Some(svg_path.to_string_lossy().to_string())
        } else {
            layer.asset_path.clone()
        };

        if let Some(asset_path_str) = resolved_asset_path
            && Path::new(&asset_path_str).is_file()
        {
            let asset_id = format!("ast_fd_{idx}_{}", &uuid::Uuid::new_v4().simple().to_string()[..10]);
            let asset = crate::editing_studio::composition::import_composition_asset_with_id_from_store(
                studio_store,
                &doc.project_id,
                &comp.composition_id,
                Path::new(&asset_path_str),
                CompositionAssetKind::Image,
                &asset_id,
            )?;
            comp.assets.push(asset);
            comp.image_clips.push(ImageClip {
                clip_id: clip_id.clone(),
                asset_id,
                track_id,
                start_us,
                duration_us,
                design_frame_id: Some(doc.doc_id.clone()),
                scene_id: None,
                auto_timing: false,
            });
            comp.clip_stage_meta.insert(
                clip_id.clone(),
                ClipStageMeta {
                    role: to_comp_stage_role(&layer.role),
                    z_depth: layer.z_depth,
                    ground_offset_y: 0.0,
                    behind_characters: layer.behind_characters,
                    body_rig: None,
                },
            );
            if layer.role == StageSemanticRole::Background {
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: format!("kf_fd_{idx}_sx"),
                    clip_id: clip_id.clone(),
                    property: AnimationProperty::ScaleX,
                    frame: start_frame,
                    value: required_overscan as f64,
                    interpolation: KeyframeInterpolation::Linear,
                });
                comp.keyframes.push(CompositionKeyframe {
                    keyframe_id: format!("kf_fd_{idx}_sy"),
                    clip_id: clip_id.clone(),
                    property: AnimationProperty::ScaleY,
                    frame: start_frame,
                    value: required_overscan as f64,
                    interpolation: KeyframeInterpolation::Linear,
                });
            }
            if layer.role == StageSemanticRole::Character {
                subject_clip_id = Some(clip_id.clone());
            }
            created_clip_ids.push(clip_id);
        }
    }

    let (k0, k1) = match req.camera_preset.as_str() {
        "parallax_drift_lr" => (
            StageCameraKey { frame: start_frame, pan_x: -36.0, pan_y: 0.0, zoom: 1.04, tilt_deg: 0.0 },
            StageCameraKey { frame: end_frame, pan_x: 36.0, pan_y: 0.0, zoom: 1.04, tilt_deg: 0.0 },
        ),
        "dramatic_reveal" => (
            StageCameraKey { frame: start_frame, pan_x: 0.0, pan_y: 18.0, zoom: 1.12, tilt_deg: 0.0 },
            StageCameraKey { frame: end_frame, pan_x: 0.0, pan_y: 0.0, zoom: 1.0, tilt_deg: 0.0 },
        ),
        "static_clean" => (
            StageCameraKey { frame: start_frame, pan_x: 0.0, pan_y: 0.0, zoom: 1.0, tilt_deg: 0.0 },
            StageCameraKey { frame: end_frame, pan_x: 0.0, pan_y: 0.0, zoom: 1.0, tilt_deg: 0.0 },
        ),
        _ => (
            StageCameraKey { frame: start_frame, pan_x: 0.0, pan_y: 0.0, zoom: 1.0, tilt_deg: 0.0 },
            StageCameraKey { frame: end_frame, pan_x: 0.0, pan_y: 0.0, zoom: 1.08, tilt_deg: 0.0 },
        ),
    };
    comp.stage_camera.keyframes.push(k0);
    comp.stage_camera.keyframes.push(k1);
    if req.camera_preset == "rack_focus_subject"
        && let Some(cid) = subject_clip_id
    {
        comp.stage_camera.focus_mode = StageFocusMode::Clip { clip_id: cid };
    }

    comp.revision = comp.revision.saturating_add(1);
    let saved = studio_store.save_composition(&comp)?;

    let subproject_id = if req.as_subproject && !created_clip_ids.is_empty() {
        let name = req
            .subproject_name
            .clone()
            .unwrap_or_else(|| format!("Frame & Design · {}", doc.title));
        let summary = crate::editing_studio::subprojects::create_subproject_in_conn(
            subproj_conn,
            &saved,
            None,
            &name,
            &created_clip_ids,
        )?;
        Some(summary.subproject_id)
    } else {
        None
    };

    doc.materialized_clip_ids = created_clip_ids.clone();
    doc.materialized_subproject_id = subproject_id.clone();
    doc.touch_mutation(false);

    Ok(MaterializeResult {
        ok: true,
        dry_run: false,
        doc_id: doc.doc_id.clone(),
        project_id: doc.project_id.clone(),
        composition_id: saved.composition_id,
        start_us,
        duration_us,
        camera_preset: req.camera_preset.clone(),
        applied_overscan_scale: doc.overscan.applied_background_scale,
        created_clip_ids,
        subproject_id,
    })
}
