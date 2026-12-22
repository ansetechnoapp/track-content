//! Moteur natif Motion Craft 30 fps — 5 composants paramétriques niveau ByteByteGo / CodeHead,
//! pilotés par les DesignTokens de la niche, audités pré-rendu (DomPreRenderAudit), mis en cache SHA-256
//! et accompagnés de sfxCues déterministes (Lot MC1).

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::composition::{
    AudioClip, Composition, CompositionAssetKind, CompositionTrack, VideoClip,
    import_composition_asset_with_id_from_store,
};
use super::sfx_pack::{find_sfx_preset, materialize_sfx_file};
use super::store::StudioStore;
use crate::niche_forge::store_skills::DesignTokens;

const MOTION_CRAFT_GENERATOR_VERSION: &str = "mc1-v1";
const STAGE_TEMPLATE_HTML: &str =
    include_str!("../../resources/motion-runtimes/motion-craft-stage.html");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionCraftComponentId {
    KineticStatHero,
    ProportionalBarDuel,
    WorkflowPipelineFlow,
    UiZoomSpotlight,
    CleanTypoPunch,
}

impl MotionCraftComponentId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KineticStatHero => "kinetic_stat_hero",
            Self::ProportionalBarDuel => "proportional_bar_duel",
            Self::WorkflowPipelineFlow => "workflow_pipeline_flow",
            Self::UiZoomSpotlight => "ui_zoom_spotlight",
            Self::CleanTypoPunch => "clean_typo_punch",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionCraftSfxCue {
    pub offset_ms: u64,
    pub sfx_id: String,
    pub gain: f32,
    pub reason: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionCraftRenderRequest {
    pub component: MotionCraftComponentId,
    pub duration_sec: f64,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub composition_id: Option<String>,
    #[serde(default)]
    pub track_id: Option<String>,
    #[serde(default)]
    pub start_us: Option<i64>,
    #[serde(default)]
    pub insert_on_timeline: bool,
    #[serde(default)]
    pub auto_place_sfx: bool,
    #[serde(default)]
    pub force_rerender: bool,
    #[serde(default)]
    pub output_path: Option<String>,
    pub params: Value,
    #[serde(default)]
    pub design_tokens_override: Option<DesignTokens>,
}

fn default_fps() -> u32 {
    30
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltMotionCraftScene {
    pub component: MotionCraftComponentId,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_sec: f64,
    pub cache_key: String,
    pub design_tokens: DesignTokens,
    pub sfx_cues: Vec<MotionCraftSfxCue>,
    pub html: String,
}

pub fn motion_craft_catalog_json() -> Value {
    json!({
        "schemaVersion": 1,
        "generatorVersion": MOTION_CRAFT_GENERATOR_VERSION,
        "components": [
            {
                "id": "kinetic_stat_hero",
                "label": "Compteur Statistique Héro",
                "when": "Ouverture ou chiffre choc : compteur roulant 0 -> N, date source et pastilles de marques.",
                "params": ["eyebrow?", "targetValue", "prefix?", "suffix?", "unitLabel", "sourceDate?", "brands[]"]
            },
            {
                "id": "proportional_bar_duel",
                "label": "Duel de Barres Proportionnelles",
                "when": "Comparer 2 à 5 prix/scores avec barres qui poussent en direct au mot exact.",
                "params": ["title?", "subtitle?", "sourceTag?", "items[{name,value,displayValue,colorHex?,note?,revealAtSec?}]"]
            },
            {
                "id": "workflow_pipeline_flow",
                "label": "Schéma Pipeline ByteByteGo (Trim Path)",
                "when": "Expliquer un mécanisme étape par étape : nœuds + flèches tracées 1 par 1 + compteurs live.",
                "params": ["title?", "nodes[{label,sublabel?,colorHex?,stepTimeSec?}]", "counters[{name,unit,colorHex?,mode}]", "conclusionBanner?", "conclusionAtSec?"]
            },
            {
                "id": "ui_zoom_spotlight",
                "label": "Zoom & Surligneur sur Capture UI Réelle",
                "when": "Prouver un prix ou une interface officielle avec caméra zoomant sur targetRectPx.",
                "params": ["slides[{imagePath,label,sourceDate?,targetRectPx?,zoomScale?,startSec?,durationSec?}]"]
            },
            {
                "id": "clean_typo_punch",
                "label": "Respiration Typographique Pure (0 boîte)",
                "when": "Punchline ou transition rythmique façon Fireship / CodeHead sur fond mat épuré.",
                "params": ["kicker?", "lines[1..3]", "accentWord?", "accentColorHex?"]
            }
        ]
    })
}

pub fn resolve_design_tokens(
    channel_id: Option<&str>,
    override_tokens: Option<&DesignTokens>,
) -> Result<DesignTokens, String> {
    if let Some(ov) = override_tokens {
        return ov.clone().normalize().map_err(|e| e.to_string());
    }
    let from_niche = crate::niche_forge::store::NicheForgeStore::open()
        .ok()
        .and_then(|nf| nf.style_get(channel_id).ok().flatten())
        .map(|style| style.visual_grammar.design_tokens)
        .unwrap_or_default();
    from_niche.normalize().map_err(|e| e.to_string())
}

fn resolve_dimensions(req: &MotionCraftRenderRequest) -> Result<(u32, u32), String> {
    let (def_w, def_h) = match req.aspect_ratio.as_deref().unwrap_or("16:9") {
        "9:16" => (1080u32, 1920u32),
        "16:9" => (1920u32, 1080u32),
        other => return Err(format!("aspectRatio invalide : {other} (attendu 16:9 ou 9:16).")),
    };
    let w = req.width.unwrap_or(def_w);
    let h = req.height.unwrap_or(def_h);
    if !(320..=3840).contains(&w)
        || !(320..=3840).contains(&h)
        || !w.is_multiple_of(2)
        || !h.is_multiple_of(2)
    {
        return Err("width et height doivent être pairs et compris entre 320 et 3840 px.".to_owned());
    }
    Ok((w, h))
}

fn validate_safe_image_path(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains("..") {
        return Err(format!("Chemin d'image invalide ou non sûr : {raw}"));
    }
    Ok(trimmed.to_owned())
}

fn path_to_file_url(raw: &str) -> String {
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with("file://") {
        normalized
    } else if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

fn hash_optional_file(path: &str) -> String {
    let Ok(bytes) = fs::read(path) else {
        return "missing".to_owned();
    };
    format!("{:x}", Sha256::digest(&bytes))
}

fn build_sfx_cues(
    req: &MotionCraftRenderRequest,
) -> Result<(Value, Vec<MotionCraftSfxCue>, Vec<String>), String> {
    let mut cues = Vec::new();
    let mut image_hashes = Vec::new();
    let dur = req.duration_sec;

    match req.component {
        MotionCraftComponentId::KineticStatHero => {
            if req.params.get("targetValue").and_then(Value::as_f64).is_none() {
                return Err("kinetic_stat_hero exige params.targetValue (nombre).".to_owned());
            }
            cues.push(MotionCraftSfxCue {
                offset_ms: 0,
                sfx_id: "sfx:hit_editorial".to_owned(),
                gain: 0.52,
                reason: "Ouverture compteur statistique".to_owned(),
            });
            if req
                .params
                .get("brands")
                .and_then(Value::as_array)
                .is_some_and(|arr| !arr.is_empty())
            {
                cues.push(MotionCraftSfxCue {
                    offset_ms: 650,
                    sfx_id: "sfx:pop_badge".to_owned(),
                    gain: 0.50,
                    reason: "Apparition des pastilles de marque".to_owned(),
                });
            }
            Ok((req.params.clone(), cues, image_hashes))
        }
        MotionCraftComponentId::ProportionalBarDuel => {
            let items = req
                .params
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| "proportional_bar_duel exige params.items (2..=5 éléments).".to_owned())?;
            if !(2..=5).contains(&items.len()) {
                return Err("proportional_bar_duel exige entre 2 et 5 barres dans params.items.".to_owned());
            }
            cues.push(MotionCraftSfxCue {
                offset_ms: 0,
                sfx_id: "sfx:whoosh_soft".to_owned(),
                gain: 0.48,
                reason: "Entrée du duel de barres".to_owned(),
            });
            let step = ((dur * 0.65) / items.len() as f64).max(0.25);
            for (idx, item) in items.iter().enumerate() {
                let reveal = item
                    .get("revealAtSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.25 + idx as f64 * step)
                    .clamp(0.0, dur);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (reveal * 1000.0).round() as u64,
                    sfx_id: "sfx:pop_badge".to_owned(),
                    gain: 0.54,
                    reason: format!("Révélation barre #{}", idx + 1),
                });
            }
            Ok((req.params.clone(), cues, image_hashes))
        }
        MotionCraftComponentId::WorkflowPipelineFlow => {
            let nodes = req
                .params
                .get("nodes")
                .and_then(Value::as_array)
                .ok_or_else(|| "workflow_pipeline_flow exige params.nodes (2..=6 nœuds).".to_owned())?;
            if !(2..=6).contains(&nodes.len()) {
                return Err("workflow_pipeline_flow exige entre 2 et 6 nœuds.".to_owned());
            }
            let step = ((dur * 0.68) / nodes.len() as f64).max(0.35);
            for (idx, node) in nodes.iter().enumerate() {
                let at = node
                    .get("stepTimeSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.25 + idx as f64 * step)
                    .clamp(0.0, dur);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (at * 1000.0).round() as u64,
                    sfx_id: "sfx:click_ui".to_owned(),
                    gain: 0.52,
                    reason: format!("Activation nœud #{}", idx + 1),
                });
            }
            if req
                .params
                .get("conclusionBanner")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
            {
                let at = req
                    .params
                    .get("conclusionAtSec")
                    .and_then(Value::as_f64)
                    .unwrap_or((dur * 0.78).max(0.4))
                    .clamp(0.0, dur);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (at * 1000.0).round() as u64,
                    sfx_id: "sfx:chime_insight".to_owned(),
                    gain: 0.50,
                    reason: "Apparition bandeau conclusion".to_owned(),
                });
            }
            Ok((req.params.clone(), cues, image_hashes))
        }
        MotionCraftComponentId::UiZoomSpotlight => {
            let slides = req
                .params
                .get("slides")
                .and_then(Value::as_array)
                .ok_or_else(|| "ui_zoom_spotlight exige params.slides (1..=3 captures).".to_owned())?;
            if !(1..=3).contains(&slides.len()) {
                return Err("ui_zoom_spotlight exige entre 1 et 3 captures dans params.slides.".to_owned());
            }
            let mut normalized_slides = Vec::with_capacity(slides.len());
            let slot = dur / slides.len() as f64;
            for (idx, slide) in slides.iter().enumerate() {
                let raw_path = slide
                    .get("imagePath")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("slides[{idx}].imagePath requis."))?;
                let safe_path = validate_safe_image_path(raw_path)?;
                image_hashes.push(hash_optional_file(&safe_path));
                let start = slide
                    .get("startSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(idx as f64 * slot)
                    .clamp(0.0, dur);
                let mut cloned = slide.clone();
                if let Some(obj) = cloned.as_object_mut() {
                    obj.insert("imageUrl".to_owned(), json!(path_to_file_url(&safe_path)));
                    obj.insert("startSec".to_owned(), json!(start));
                    if !obj.contains_key("durationSec") {
                        obj.insert("durationSec".to_owned(), json!(slot));
                    }
                }
                normalized_slides.push(cloned);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (start * 1000.0).round() as u64,
                    sfx_id: "sfx:camera_shutter".to_owned(),
                    gain: 0.52,
                    reason: format!("Capture UI #{}", idx + 1),
                });
                let lock_ms = ((start + slot * 0.35).min(dur) * 1000.0).round() as u64;
                cues.push(MotionCraftSfxCue {
                    offset_ms: lock_ms,
                    sfx_id: "sfx:pop_badge".to_owned(),
                    gain: 0.48,
                    reason: format!("Surlignage cible UI #{}", idx + 1),
                });
            }
            let mut params = req.params.clone();
            if let Some(obj) = params.as_object_mut() {
                obj.insert("slides".to_owned(), Value::Array(normalized_slides));
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::CleanTypoPunch => {
            let lines = req
                .params
                .get("lines")
                .and_then(Value::as_array)
                .ok_or_else(|| "clean_typo_punch exige params.lines (1..=3 lignes).".to_owned())?;
            if !(1..=3).contains(&lines.len()) {
                return Err("clean_typo_punch exige entre 1 et 3 lignes courtes.".to_owned());
            }
            cues.push(MotionCraftSfxCue {
                offset_ms: 50,
                sfx_id: "sfx:hit_editorial".to_owned(),
                gain: 0.54,
                reason: "Impact typographique plein écran".to_owned(),
            });
            Ok((req.params.clone(), cues, image_hashes))
        }
    }
}

fn render_motion_craft_html(
    component: MotionCraftComponentId,
    width: u32,
    height: u32,
    duration_sec: f64,
    tokens: &DesignTokens,
    params: &Value,
) -> Result<String, String> {
    let config = json!({
        "component": component.as_str(),
        "width": width,
        "height": height,
        "durationSec": duration_sec,
        "tokens": tokens,
        "params": params,
    });
    let cfg_json = serde_json::to_string(&config)
        .map_err(|e| format!("Sérialisation config Motion Craft impossible : {e}"))?
        .replace("</", "<\\/");

    let bg_glow = if tokens.allow_neon_glow {
        format!(
            "radial-gradient(circle at 50% 35%, {}22 0%, transparent 62%)",
            tokens.accent_primary_hex
        )
    } else {
        "none".to_owned()
    };
    let bottom_pad = tokens.bottom_safe_zone_px.saturating_add(48).to_string();

    Ok(STAGE_TEMPLATE_HTML
        .replace("__MC_WIDTH__", &width.to_string())
        .replace("__MC_HEIGHT__", &height.to_string())
        .replace("__MC_CANVAS_BG__", &tokens.canvas_bg_hex)
        .replace("__MC_BG_GLOW__", &bg_glow)
        .replace("__MC_TEXT_PRIMARY__", &tokens.text_primary_hex)
        .replace("__MC_TEXT_MUTED__", &tokens.text_muted_hex)
        .replace("__MC_SURFACE_BG__", &tokens.surface_bg_hex)
        .replace("__MC_BORDER_SUBTLE__", &tokens.border_subtle_hex)
        .replace("__MC_ACCENT_PRIMARY__", &tokens.accent_primary_hex)
        .replace("__MC_BOTTOM_PAD__", &bottom_pad)
        .replace("__MC_CONFIG_JSON__", &cfg_json))
}

pub fn build_motion_craft_scene(
    req: &MotionCraftRenderRequest,
    tokens: &DesignTokens,
) -> Result<BuiltMotionCraftScene, String> {
    if !req.duration_sec.is_finite() || !(0.8..=20.0).contains(&req.duration_sec) {
        return Err("durationSec doit être compris entre 0.8 et 20.0 secondes.".to_owned());
    }
    if !matches!(req.fps, 24 | 30 | 60) {
        return Err("fps doit valoir 24, 30 ou 60.".to_owned());
    }
    let normalized_tokens = tokens.clone().normalize().map_err(|e| e.to_string())?;
    let (width, height) = resolve_dimensions(req)?;
    let (normalized_params, sfx_cues, image_hashes) = build_sfx_cues(req)?;

    let hash_seed = json!({
        "v": MOTION_CRAFT_GENERATOR_VERSION,
        "component": req.component.as_str(),
        "width": width,
        "height": height,
        "fps": req.fps,
        "durationSec": (req.duration_sec * 1000.0).round() as i64,
        "tokens": &normalized_tokens,
        "params": &normalized_params,
        "imageHashes": image_hashes,
    });
    let cache_key = format!(
        "{:x}",
        Sha256::digest(
            serde_json::to_string(&hash_seed)
                .map_err(|e| format!("Hash Motion Craft impossible : {e}"))?
                .as_bytes()
        )
    );
    let html = render_motion_craft_html(
        req.component,
        width,
        height,
        req.duration_sec,
        &normalized_tokens,
        &normalized_params,
    )?;

    Ok(BuiltMotionCraftScene {
        component: req.component,
        width,
        height,
        fps: req.fps,
        duration_sec: req.duration_sec,
        cache_key,
        design_tokens: normalized_tokens,
        sfx_cues,
        html,
    })
}

fn resolve_runtime_and_renderer() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let executable = std::env::current_exe()
        .map_err(|e| format!("Impossible de localiser l'exécutable Desktop : {e}"))?;
    let dist_root = crate::script_bridge::distribution_root(&executable)?;

    let runtime_dir = [
        dist_root.join("runtime"),
        dist_root.join("native/track-content-desktop/runtime"),
    ]
    .into_iter()
    .find(|d| d.join("node.exe").is_file())
    .ok_or_else(|| "Dossier runtime local (node.exe + ffmpeg.exe) introuvable.".to_owned())?;

    let renderer = [
        dist_root.join("native/track-content-desktop/resources/motion-runtimes/studio-motion-craft-render.mjs"),
        dist_root.join("resources/motion-runtimes/studio-motion-craft-render.mjs"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources/motion-runtimes/studio-motion-craft-render.mjs"),
    ]
    .into_iter()
    .find(|p| p.is_file())
    .ok_or_else(|| "Script studio-motion-craft-render.mjs introuvable.".to_owned())?;

    let ffmpeg = runtime_dir.join("ffmpeg.exe");
    Ok((runtime_dir.join("node.exe"), ffmpeg, renderer))
}

fn resolve_output_mp4_path(req: &MotionCraftRenderRequest, cache_key: &str) -> Result<PathBuf, String> {
    if let Some(raw) = req.output_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        if raw.contains("..") {
            return Err("outputPath ne peut pas contenir '..'.".to_owned());
        }
        return Ok(PathBuf::from(raw));
    }
    let short_hash = &cache_key[..12.min(cache_key.len())];
    let filename = format!("{}_{}.mp4", req.component.as_str(), short_hash);
    if let Some(pid) = req.project_id.as_deref().map(str::trim).filter(|s| !s.is_empty())
        && let Ok(roots) = super::ProjectArtifactRoots::for_project_id(pid)
        && let Some(media_dir) = roots.media_directory
    {
        return Ok(media_dir.join("01_sources").join("motion_craft").join(filename));
    }
    let root = crate::desktop_data::root()?;
    Ok(root.join("editing-studio").join("motion-craft-cache").join(filename))
}

fn insert_rendered_clip_into_timeline(
    req: &MotionCraftRenderRequest,
    built: &BuiltMotionCraftScene,
    mp4_path: &Path,
) -> Result<(Composition, String, usize), String> {
    let project_id = req
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "projectId requis lorsque insertOnTimeline = true.".to_owned())?;
    let mut store = StudioStore::open()?;
    let comps = store.list_compositions(project_id)?;
    let mut comp = if let Some(cid) = req.composition_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        comps
            .into_iter()
            .find(|c| c.composition_id == cid)
            .ok_or_else(|| format!("Composition introuvable : {cid}"))?
    } else {
        comps
            .into_iter()
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}"))?
    };

    let track_id = if let Some(tid) = req.track_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        tid.to_owned()
    } else if let Some(t) = comp.tracks.iter().find(|t| {
        t.name != "Légendes Auto" && !t.name.contains("Audio") && !t.name.contains("SFX")
    }) {
        t.track_id.clone()
    } else {
        let tid = format!("track_mc_{}", uuid::Uuid::new_v4().simple());
        comp.tracks.push(CompositionTrack {
            track_id: tid.clone(),
            name: "Motion Craft".to_owned(),
            locked: false,
            visible: true,
            muted: false,
        });
        tid
    };

    let asset_id = uuid::Uuid::new_v4().to_string();
    let asset = import_composition_asset_with_id_from_store(
        &store,
        project_id,
        &comp.composition_id,
        mp4_path,
        CompositionAssetKind::Video,
        &asset_id,
    )?;
    comp.assets.push(asset);

    let start_us = req.start_us.unwrap_or(0).max(0);
    let duration_us = (built.duration_sec * 1_000_000.0).round() as i64;
    let clip_id = format!("mc_clip_{}", uuid::Uuid::new_v4().simple());
    comp.video_clips.push(VideoClip {
        clip_id: clip_id.clone(),
        asset_id,
        track_id,
        start_us,
        duration_us,
        source_in_us: 0,
    });

    let mut sfx_placed = 0usize;
    if req.auto_place_sfx && !built.sfx_cues.is_empty() {
        let sfx_track_id = if let Some(t) = comp.tracks.iter().find(|t| t.name == "Effets SFX") {
            t.track_id.clone()
        } else {
            let tid = format!("track_sfx_{}", uuid::Uuid::new_v4().simple());
            comp.tracks.push(CompositionTrack {
                track_id: tid.clone(),
                name: "Effets SFX".to_owned(),
                locked: false,
                visible: true,
                muted: false,
            });
            tid
        };

        for cue in &built.sfx_cues {
            let slug = cue.sfx_id.strip_prefix("sfx:").unwrap_or(&cue.sfx_id);
            let Some(preset) = find_sfx_preset(slug) else {
                continue;
            };
            let Ok(sfx_path) = materialize_sfx_file(project_id, slug) else {
                continue;
            };
            let sfx_asset_id = uuid::Uuid::new_v4().to_string();
            let Ok(sfx_asset) = import_composition_asset_with_id_from_store(
                &store,
                project_id,
                &comp.composition_id,
                &sfx_path,
                CompositionAssetKind::Audio,
                &sfx_asset_id,
            ) else {
                continue;
            };
            comp.assets.push(sfx_asset);
            let cue_dur_us = ((preset.duration_sec * 1_000_000.0).round() as i64).max(100_000);
            let cue_start_us = start_us.saturating_add((cue.offset_ms as i64).saturating_mul(1_000));
            if let Ok(audio_clip) = serde_json::from_value::<AudioClip>(json!({
                "clip_id": format!("mc_sfx_{}", uuid::Uuid::new_v4().simple()),
                "asset_id": sfx_asset_id,
                "track_id": sfx_track_id,
                "kind": "effect",
                "start_us": cue_start_us,
                "duration_us": cue_dur_us,
                "source_in_us": 0,
                "gain": cue.gain,
                "fade_in_us": 0,
                "fade_out_us": 0,
                "muted": false,
                "speed": 1.0,
                "pan": 0.0
            })) {
                comp.audio_clips.push(audio_clip);
                sfx_placed += 1;
            }
        }
    }

    comp.validate()?;
    let saved = store.save_composition(&comp)?;
    Ok((saved, clip_id, sfx_placed))
}

pub fn render_motion_craft_clip(
    req: &MotionCraftRenderRequest,
    dry_run: bool,
) -> Result<Value, String> {
    let tokens = resolve_design_tokens(req.channel_id.as_deref(), req.design_tokens_override.as_ref())?;
    let built = build_motion_craft_scene(req, &tokens)?;
    let output_mp4 = resolve_output_mp4_path(req, &built.cache_key)?;

    if dry_run {
        return Ok(json!({
            "ok": true,
            "dryRun": true,
            "component": built.component,
            "width": built.width,
            "height": built.height,
            "fps": built.fps,
            "durationSec": built.duration_sec,
            "cacheKey": built.cache_key,
            "outputMp4Path": output_mp4.to_string_lossy().to_string(),
            "designTokens": built.design_tokens,
            "sfxCues": built.sfx_cues,
            "htmlBytes": built.html.len(),
        }));
    }

    let mut cache_hit = false;
    let mut render_report = json!({ "cached": true });

    if !req.force_rerender && output_mp4.is_file() {
        cache_hit = true;
    } else {
        let (node_exe, ffmpeg_exe, renderer_mjs) = resolve_runtime_and_renderer()?;
        let tmp_dir = std::env::temp_dir().join(format!("tc_mc_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&tmp_dir)
            .map_err(|e| format!("Création dossier temporaire Motion Craft impossible : {e}"))?;

        struct Cleanup(PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let _cleanup = Cleanup(tmp_dir.clone());

        let html_path = tmp_dir.join("scene.html");
        let job_path = tmp_dir.join("job.json");
        fs::write(&html_path, built.html.as_bytes())
            .map_err(|e| format!("Écriture scene.html impossible : {e}"))?;

        let job = json!({
            "htmlPath": html_path.to_string_lossy().to_string(),
            "outputMp4Path": output_mp4.to_string_lossy().to_string(),
            "width": built.width,
            "height": built.height,
            "fps": built.fps,
            "durationSec": built.duration_sec,
            "bottomSafeZonePx": built.design_tokens.bottom_safe_zone_px,
            "ffmpegPath": ffmpeg_exe.to_string_lossy().to_string(),
        });
        fs::write(&job_path, serde_json::to_vec_pretty(&job).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Écriture job.json impossible : {e}"))?;

        let out = crate::system_command::background_command(&node_exe)
            .arg(&renderer_mjs)
            .arg("--job")
            .arg(&job_path)
            .output()
            .map_err(|e| format!("Lancement du moteur Motion Craft impossible : {e}"))?;

        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        if !out.status.success() {
            return Err(format!(
                "Rendu Motion Craft refusé (code {:?}) : {}{}",
                out.status.code(),
                if stdout.is_empty() { "" } else { &stdout },
                if stderr.is_empty() {
                    String::new()
                } else {
                    format!(" {stderr}")
                }
            ));
        }
        render_report = serde_json::from_str(&stdout).unwrap_or_else(|_| json!({ "raw": stdout }));
    }

    let mut payload = json!({
        "ok": true,
        "dryRun": false,
        "cacheHit": cache_hit,
        "component": built.component,
        "width": built.width,
        "height": built.height,
        "fps": built.fps,
        "durationSec": built.duration_sec,
        "cacheKey": built.cache_key,
        "outputMp4Path": output_mp4.to_string_lossy().to_string(),
        "sfxCues": built.sfx_cues,
        "renderReport": render_report,
    });

    if req.insert_on_timeline {
        let (saved, clip_id, sfx_placed) =
            insert_rendered_clip_into_timeline(req, &built, &output_mp4)?;
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("insertedClipId".to_owned(), json!(clip_id));
            obj.insert("sfxPlacedCount".to_owned(), json!(sfx_placed));
            obj.insert("compositionId".to_owned(), json!(saved.composition_id));
            obj.insert("revision".to_owned(), json!(saved.revision));
            obj.insert("composition".to_owned(), json!(saved));
        }
    }

    Ok(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_components_build_deterministic_html_and_sfx_cues() {
        let tokens = DesignTokens::default();
        assert!(!tokens.allow_neon_glow);

        let cases = [
            (
                MotionCraftComponentId::KineticStatHero,
                json!({
                    "eyebrow": "BENCHLAB",
                    "targetValue": 10000,
                    "unitLabel": "UNITÉS / MOIS",
                    "sourceDate": "21.12.2026",
                    "brands": [
                        { "name": "Zapier", "colorHex": "#FF4F00" },
                        { "name": "Make", "colorHex": "#7C3AED" },
                        { "name": "n8n", "colorHex": "#EA4B71" }
                    ]
                }),
            ),
            (
                MotionCraftComponentId::ProportionalBarDuel,
                json!({
                    "title": "Coût affiché à 10 000 unités",
                    "sourceTag": "AFFICHÉ · 21.12.2026",
                    "items": [
                        { "name": "Zapier", "value": 129, "displayValue": "129 $", "colorHex": "#FF4F00", "revealAtSec": 0.4 },
                        { "name": "n8n", "value": 50, "displayValue": "50 €", "colorHex": "#EA4B71", "revealAtSec": 1.4 },
                        { "name": "Make", "value": 16, "displayValue": "16 $", "colorHex": "#7C3AED", "revealAtSec": 2.4 }
                    ]
                }),
            ),
            (
                MotionCraftComponentId::WorkflowPipelineFlow,
                json!({
                    "title": "Un même workflow de 5 étapes",
                    "nodes": [
                        { "label": "Webhook" },
                        { "label": "Filtre" },
                        { "label": "LLM" },
                        { "label": "CRM" },
                        { "label": "Slack" }
                    ],
                    "counters": [
                        { "name": "n8n", "unit": "exécution", "mode": "fixed_one" },
                        { "name": "Zapier", "unit": "tâches", "mode": "per_step" }
                    ],
                    "conclusionBanner": "EXÉCUTION ≠ TÂCHE ≠ CRÉDIT"
                }),
            ),
            (
                MotionCraftComponentId::UiZoomSpotlight,
                json!({
                    "slides": [
                        {
                            "imagePath": "medias/00000020/01_sources/ui_captures/zapier.png",
                            "label": "Zapier · 10 000 tâches",
                            "sourceDate": "21.12.2026",
                            "targetRectPx": { "x": 400, "y": 260, "w": 220, "h": 80 }
                        }
                    ]
                }),
            ),
            (
                MotionCraftComponentId::CleanTypoPunch,
                json!({
                    "kicker": "LE PIÈGE",
                    "lines": ["Même prix affiché.", "Pas le même compteur."],
                    "accentWord": "compteur"
                }),
            ),
        ];

        for (comp_id, params) in cases {
            let req = MotionCraftRenderRequest {
                component: comp_id,
                duration_sec: 4.0,
                fps: 30,
                aspect_ratio: Some("16:9".to_owned()),
                width: None,
                height: None,
                channel_id: None,
                project_id: None,
                composition_id: None,
                track_id: None,
                start_us: None,
                insert_on_timeline: false,
                auto_place_sfx: false,
                force_rerender: false,
                output_path: None,
                params,
                design_tokens_override: None,
            };
            let built1 = build_motion_craft_scene(&req, &tokens).expect("build scene 1");
            let built2 = build_motion_craft_scene(&req, &tokens).expect("build scene 2");
            assert_eq!(built1.cache_key, built2.cache_key);
            assert!(built1.html.contains("window.__tcSeek"));
            assert!(built1.html.contains("window.__tcReady = true"));
            assert!(built1.html.contains(&tokens.canvas_bg_hex));
            assert!(built1.html.contains("background-image: none;"));
            assert!(!built1.sfx_cues.is_empty());
        }
    }
}
