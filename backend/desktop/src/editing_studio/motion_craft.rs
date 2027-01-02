//! Moteur natif LiveScene / Motion Craft 30 fps — 8 composants structurés + `custom_html`
//! libre (HTML/CSS/SVG/GSAP 3.14.2 + Three.js 0.180.0 opt-in), logos SVG/PNG, présence humaine,
//! overrides Canva/Figma persistés (`sceneOverrides`) sans rechargement, auto-bake transparent
//! à l'export/`fast-preview`, audit pré-rendu (`DomPreRenderAudit` + `BROKEN_IMAGE`),
//! cache SHA-256 et `sfxCues` déterministes (Lots MC1 → LS4 + CapCut Evolution).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use image::RgbaImage;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::brand_logos::{brand_logos_catalog_json, enrich_brand_object, resolve_brand_logo};
use super::composition::{
    AudioClip, Composition, CompositionAssetKind, CompositionTrack, VideoClip,
    import_composition_asset_with_id_from_store,
};
use super::motion_craft_audit::{
    build_renderer_audit_job_fields, validate_custom_html_static_blocking,
};
use super::motion_craft_presets::{compile_preset_if_requested, presets_catalog_json};
use super::motion_craft_recipes::{
    MotionCraftClipRecipe, MotionCraftRecipeStore, SceneWindow, is_motion_craft_asset_path, now_ms,
    resolve_recipe_in_composition, scene_window, write_companion_recipe,
};
use super::motion_craft_overrides::{
    OverrideMergePolicy, OverrideReconciliation, SceneDomElement, edited_element_ids,
    human_overrides_summary, merge_scene_overrides, missing_element_ids, reconcile_overrides,
    without_orphans,
};
use super::sfx_pack::{find_sfx_preset, materialize_sfx_file};
use super::store::StudioStore;
use super::write_guard::{begin_timeline_write, notify_agent_write};
use crate::niche_forge::store_skills::DesignTokens;

const MOTION_CRAFT_GENERATOR_VERSION: &str = "ls4a-v1";
const LIVE_BAKE_CANCELLED: &str = "Cuisson LiveScene annulée.";
const LIVE_BAKE_POLL: Duration = Duration::from_millis(100);
const LIVE_BAKE_SAVE_RETRIES: usize = 3;
const STAGE_TEMPLATE_HTML: &str =
    include_str!("../../resources/motion-runtimes/motion-craft-stage.html");
const LIVE_SCENE_RUNTIME_JS: &str =
    include_str!("../../resources/motion-runtimes/live-scene-runtime.js");
const GSAP_MIN_JS: &str =
    include_str!("../../resources/motion-runtimes/gsap-3.14.2/gsap.min.js");
const THREE_CORE_MIN_JS: &str =
    include_str!("../../resources/motion-runtimes/three-0.180.0/three.core.min.js");
const THREE_MODULE_MIN_JS: &str =
    include_str!("../../resources/motion-runtimes/three-0.180.0/three.module.min.js");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionCraftComponentId {
    KineticStatHero,
    ProportionalBarDuel,
    WorkflowPipelineFlow,
    UiZoomSpotlight,
    CleanTypoPunch,
    StackedUiCards,
    SplitVerdictMatrix,
    ChapterCardClean,
    CustomHtml,
}

impl MotionCraftComponentId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KineticStatHero => "kinetic_stat_hero",
            Self::ProportionalBarDuel => "proportional_bar_duel",
            Self::WorkflowPipelineFlow => "workflow_pipeline_flow",
            Self::UiZoomSpotlight => "ui_zoom_spotlight",
            Self::CleanTypoPunch => "clean_typo_punch",
            Self::StackedUiCards => "stacked_ui_cards",
            Self::SplitVerdictMatrix => "split_verdict_matrix",
            Self::ChapterCardClean => "chapter_card_clean",
            Self::CustomHtml => "custom_html",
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
    pub scene_overrides: Option<Value>,
    #[serde(default)]
    pub design_tokens_override: Option<DesignTokens>,
    /// Instant de la scène où commence le MP4 (clip coupé ou début rogné, Lot LS4-B).
    #[serde(default)]
    pub source_in_sec: Option<f64>,
    /// Durée de la scène entière quand `durationSec` n'en couvre qu'une partie.
    #[serde(default)]
    pub scene_duration_sec: Option<f64>,
    /// Geste humain dans le Studio : pas de réservation agent, audit d'éditabilité non bloquant.
    #[serde(skip)]
    pub from_studio_ui: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionCraftUpdateClipRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub clip_id: String,
    #[serde(default)]
    pub component: Option<MotionCraftComponentId>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default)]
    pub fps: Option<u32>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub channel_id: Option<String>,
    #[serde(default)]
    pub params: Option<Value>,
    #[serde(default)]
    pub scene_overrides: Option<Value>,
    #[serde(default)]
    pub design_tokens_override: Option<DesignTokens>,
    #[serde(default = "default_true")]
    pub sync_sfx: bool,
    #[serde(default)]
    pub force_rerender: bool,
    /// Sort des retouches humaines déjà enregistrées (`preserve_human` par défaut).
    #[serde(default)]
    pub override_policy: OverrideMergePolicy,
    /// Geste humain dans le Studio : pas de réservation agent, audit d'éditabilité non bloquant.
    #[serde(skip)]
    pub from_studio_ui: bool,
}

fn default_fps() -> u32 {
    30
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuiltMotionCraftScene {
    pub component: MotionCraftComponentId,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub duration_sec: f64,
    pub source_in_sec: f64,
    pub scene_duration_sec: Option<f64>,
    pub cache_key: String,
    pub design_tokens: DesignTokens,
    pub sfx_cues: Vec<MotionCraftSfxCue>,
    pub html: String,
    /// La scène porte des retouches `sceneOverrides` : l'audit DOM avertit au lieu de bloquer.
    pub has_human_overrides: bool,
    /// Scène livrée par un agent : une scène libre sans éléments éditables est refusée.
    pub strict_editability: bool,
    pub from_studio_ui: bool,
    pub overridden_element_ids: Vec<String>,
    pub full_bleed: bool,
    pub use_three: bool,
}

pub fn motion_craft_catalog_json() -> Value {
    json!({
        "schemaVersion": 4,
        "generatorVersion": MOTION_CRAFT_GENERATOR_VERSION,
        "availableBrandLogos": brand_logos_catalog_json(),
        "liveSceneContract": {
            "attributes": ["data-tc-id", "data-tc-label", "data-tc-kind", "data-tc-start", "data-tc-duration"],
            "gsapVersion": "3.14.2",
            "threeVersion": "0.180.0",
            "autoBakeOnExport": true
        },
        "humanPresenceOptions": {
            "backdrop": "params.backdrop = { mediaPath, dimOpacity?, blurPx?, kenBurns? }",
            "speakerOverlay": "params.speakerOverlay = { enabled?, name, role?, avatarPath?, position?: 'bottom_left'|'bottom_right', accentColorHex?, showWaveform? }",
            "handDrawn": "slides[].highlightStyle = 'hand_drawn'|'box', slides[].handNote, params.organicMotion"
        },
        "presets": presets_catalog_json(),
        "components": [
            {
                "id": "kinetic_stat_hero",
                "label": "Compteur Statistique Héro",
                "when": "Ouverture ou chiffre choc plein cadre : compteur roulant 0 -> N, date source et pastilles/logos de marques.",
                "params": ["eyebrow?", "targetValue", "prefix?", "suffix?", "unitLabel", "sourceDate?", "brands[{name,logoSlug?,logoPath?,colorHex?}]", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "proportional_bar_duel",
                "label": "Duel de Barres Proportionnelles",
                "when": "Comparer 2 à 5 prix/scores avec logos et barres qui poussent en direct au mot exact.",
                "params": ["title?", "subtitle?", "sourceTag?", "items[{name,logoSlug?,logoPath?,value,displayValue,colorHex?,note?,revealAtSec?}]", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "workflow_pipeline_flow",
                "label": "Schéma Pipeline ByteByteGo (Trim Path)",
                "when": "Expliquer un mécanisme étape par étape : nœuds SVG éditables + flèches tracées 1 par 1 + compteurs live avec logos.",
                "params": ["title?", "nodes[{label,sublabel?,colorHex?,stepTimeSec?}]", "counters[{name,logoSlug?,logoPath?,unit,colorHex?,mode}]", "conclusionBanner?", "conclusionAtSec?", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "ui_zoom_spotlight",
                "label": "Zoom & Surligneur Feutre sur Capture UI Réelle",
                "when": "Prouver un prix ou une interface officielle avec curseur animé, cercle main levée (hand_drawn) + handNote et caméra zoomant sur targetRectPx.",
                "params": ["slides[{imagePath,label?,sourceDate?,targetRectPx?,zoomScale?,highlightStyle?,handNote?,startSec?,durationSec?}]", "speakerOverlay?"]
            },
            {
                "id": "clean_typo_punch",
                "label": "Respiration Typographique Pure (0 boîte)",
                "when": "Punchline ou transition rythmique plein cadre sur fond mat ou B-roll intégré (pour un titre transparent sur B-roll, utiliser TextClip natif).",
                "params": ["kicker?", "lines[1..3]", "accentWord?", "accentColorHex?", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "stacked_ui_cards",
                "label": "Cartes UI Inclinées en Cascade (CodeHead)",
                "when": "Présenter 2 à 4 outils, fonctionnalités ou arguments qui claquent en cascade avec nom de marque, logo et légère inclinaison.",
                "params": ["eyebrow?", "title?", "cards[{name?,logoSlug?,logoPath?,title,badge?,metric?,detail?,colorHex?,revealAtSec?}]", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "split_verdict_matrix",
                "label": "Matrice Verdict Comparatif (ByteByteGo)",
                "when": "Comparer 2 à 4 outils sur 2 à 5 critères avec coches vertes, croix rouges ou valeurs révélées ligne par ligne.",
                "params": ["title?", "featureHeader?", "columns[{name,logoSlug?,logoPath?,colorHex?}]", "rows[{feature,revealAtSec?,cells[{status,text?}]}]", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "chapter_card_clean",
                "label": "Carte d'Ouverture de Chapitre Épurée",
                "when": "Marquer une transition d'acte ou de chapitre plein cadre avec numéro, logo optionnel, titre fort, fond B-roll optionnel et barre de progression.",
                "params": ["chapterLabel?", "chapterNumber", "title", "subtitle?", "logoSlug?", "logoPath?", "accentColorHex?", "backdrop?", "speakerOverlay?"]
            },
            {
                "id": "custom_html",
                "label": "Scène Libre HTML / CSS / SVG / GSAP / Three.js",
                "when": "Créer une mise en scène sur-mesure en HTML/CSS/SVG + GSAP 3.14.2 local (ou Three.js 0.180.0 opt-in via useThree:true + window.__tcOnSeek(t)) annotée data-tc-id pour rester 100 % manipulable à la souris.",
                "params": ["html", "css?", "script?", "fullBleed?", "useGsap?", "useThree?", "sfxCues?", "backdrop?", "speakerOverlay?"]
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
        return Err(format!("Chemin média invalide ou non sûr : {raw}"));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn resolve_media_path_for_browser(
    raw: &str,
    project_id: Option<&str>,
    require_exists: bool,
) -> Result<PathBuf, String> {
    let safe = validate_safe_image_path(raw)?;
    let direct = PathBuf::from(&safe);
    if direct.is_file() {
        return Ok(direct.canonicalize().unwrap_or(direct));
    }

    let mut search_bases: Vec<PathBuf> = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        search_bases.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Ok(dist_root) = crate::script_bridge::distribution_root(&exe)
    {
        search_bases.push(dist_root);
    }
    if let Some(pid) = project_id.map(str::trim).filter(|s| !s.is_empty())
        && let Ok(roots) = super::ProjectArtifactRoots::for_project_id(pid)
        && let Some(media_dir) = roots.media_directory
    {
        search_bases.push(media_dir);
    }

    for base in &search_bases {
        let cand = base.join(&safe);
        if cand.is_file() {
            return Ok(cand.canonicalize().unwrap_or(cand));
        }
    }

    if require_exists {
        return Err(format!(
            "Fichier média introuvable pour Motion Craft : '{safe}' (vérifiez le chemin absolu ou relatif au dépôt)."
        ));
    }
    Ok(if direct.is_absolute() {
        direct
    } else if let Some(first_base) = search_bases.first() {
        first_base.join(direct)
    } else {
        direct
    })
}

fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    let normalized = stripped.replace('\\', "/");
    if normalized.starts_with("file://") {
        normalized
    } else if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

fn percent_encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for b in input.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

fn validate_loopback_media_template(tpl: Option<&str>) -> Option<&str> {
    let raw = tpl?.trim();
    if !raw.contains("__PATH__") {
        return None;
    }
    if raw.starts_with("http://127.0.0.1:") || raw.starts_with("http://localhost:") {
        Some(raw)
    } else {
        None
    }
}

fn format_media_url(path: &Path, media_url_template: Option<&str>) -> String {
    if let Some(tpl) = validate_loopback_media_template(media_url_template) {
        let raw = path.to_string_lossy();
        let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
        return tpl.replace("__PATH__", &percent_encode_query(stripped));
    }
    path_to_file_url(path)
}

fn hash_optional_file(path: &Path) -> String {
    let Ok(bytes) = fs::read(path) else {
        return "missing".to_owned();
    };
    format!("{:x}", Sha256::digest(&bytes))
}

fn load_companion_ui_meta(image_path: &Path) -> Option<(Value, String)> {
    let mut candidates = vec![PathBuf::from(format!("{}.meta.json", image_path.to_string_lossy()))];
    if let Some(stem) = image_path.file_stem().and_then(|s| s.to_str()) {
        candidates.push(image_path.with_file_name(format!("{stem}.meta.json")));
    }
    for cand in candidates {
        if let Ok(raw) = fs::read_to_string(&cand)
            && let Ok(parsed) = serde_json::from_str::<Value>(&raw)
        {
            let hash = format!("{:x}", Sha256::digest(raw.as_bytes()));
            return Some((parsed, hash));
        }
    }
    None
}

fn enrich_scene_overrides_media(
    overrides: Option<&Value>,
    project_id: Option<&str>,
    require_exists: bool,
    media_url_template: Option<&str>,
    image_hashes: &mut Vec<String>,
) -> Result<Value, String> {
    let Some(raw) = overrides else {
        return Ok(json!({ "elements": {}, "added": [] }));
    };
    let mut val = raw.clone();
    if let Some(elems) = val.get_mut("elements").and_then(Value::as_object_mut) {
        for (_id, entry) in elems.iter_mut() {
            if let Some(obj) = entry.as_object_mut()
                && let Some(raw_img) = obj
                    .get("imagePath")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            {
                let resolved = resolve_media_path_for_browser(&raw_img, project_id, require_exists)?;
                image_hashes.push(hash_optional_file(&resolved));
                obj.insert(
                    "imageUrl".to_owned(),
                    Value::String(format_media_url(&resolved, media_url_template)),
                );
            }
        }
    }
    if let Some(added) = val.get_mut("added").and_then(Value::as_array_mut) {
        for item in added {
            if let Some(obj) = item.as_object_mut()
                && let Some(raw_img) = obj
                    .get("imagePath")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
            {
                let resolved = resolve_media_path_for_browser(&raw_img, project_id, require_exists)?;
                image_hashes.push(hash_optional_file(&resolved));
                obj.insert(
                    "imageUrl".to_owned(),
                    Value::String(format_media_url(&resolved, media_url_template)),
                );
            }
        }
    }
    Ok(val)
}

fn apply_logo_path_if_present(
    obj: &mut serde_json::Map<String, Value>,
    project_id: Option<&str>,
    require_exists: bool,
    media_url_template: Option<&str>,
    image_hashes: &mut Vec<String>,
) -> Result<(), String> {
    let Some(raw_logo_path) = obj
        .get("logoPath")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
    else {
        return Ok(());
    };
    let resolved = resolve_media_path_for_browser(&raw_logo_path, project_id, require_exists)?;
    image_hashes.push(hash_optional_file(&resolved));
    let lower = resolved.to_string_lossy().to_ascii_lowercase();
    if lower.ends_with(".svg") {
        if let Ok(raw_svg) = fs::read_to_string(&resolved) {
            let svg_lower = raw_svg.to_ascii_lowercase();
            if !svg_lower.contains("<script")
                && !svg_lower.contains("onload=")
                && !svg_lower.contains("onerror=")
                && !svg_lower.contains("javascript:")
                && let Some(start_idx) = raw_svg.find("<svg")
            {
                let trimmed_svg = raw_svg[start_idx..].trim().to_owned();
                obj.insert("logoSvg".to_owned(), Value::String(trimmed_svg));
            }
        }
    } else {
        obj.insert(
            "logoUrl".to_owned(),
            Value::String(format_media_url(&resolved, media_url_template)),
        );
    }
    Ok(())
}

fn enrich_array_field(
    params: &mut Value,
    field: &str,
    project_id: Option<&str>,
    require_exists: bool,
    media_url_template: Option<&str>,
    image_hashes: &mut Vec<String>,
) -> Result<(), String> {
    if let Some(arr) = params.get_mut(field).and_then(Value::as_array_mut) {
        for item in arr {
            if let Some(obj) = item.as_object_mut() {
                apply_logo_path_if_present(obj, project_id, require_exists, media_url_template, image_hashes)?;
                enrich_brand_object(obj);
            }
        }
    }
    Ok(())
}

fn enrich_human_presence_fields(
    params: &mut Value,
    project_id: Option<&str>,
    require_exists: bool,
    media_url_template: Option<&str>,
    image_hashes: &mut Vec<String>,
) -> Result<(), String> {
    if let Some(bd) = params.get_mut("backdrop").and_then(Value::as_object_mut)
        && let Some(raw_media) = bd
            .get("mediaPath")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    {
        let resolved = resolve_media_path_for_browser(&raw_media, project_id, require_exists)?;
        image_hashes.push(hash_optional_file(&resolved));
        let lower = resolved.to_string_lossy().to_ascii_lowercase();
        let is_video = lower.ends_with(".mp4") || lower.ends_with(".webm") || lower.ends_with(".mov");
        bd.insert(
            "mediaUrl".to_owned(),
            Value::String(format_media_url(&resolved, media_url_template)),
        );
        bd.insert("isVideo".to_owned(), Value::Bool(is_video));
    }

    if let Some(sp) = params.get_mut("speakerOverlay").and_then(Value::as_object_mut)
        && let Some(raw_avatar) = sp
            .get("avatarPath")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    {
        let resolved = resolve_media_path_for_browser(&raw_avatar, project_id, require_exists)?;
        image_hashes.push(hash_optional_file(&resolved));
        sp.insert(
            "avatarUrl".to_owned(),
            Value::String(format_media_url(&resolved, media_url_template)),
        );
    }
    Ok(())
}

fn sanitize_user_svgs(val: &mut Value) {
    match val {
        Value::Object(map) => {
            if let Some(Value::String(svg)) = map.get("logoSvg") {
                let lower = svg.to_ascii_lowercase();
                if lower.contains("<script")
                    || lower.contains("onload=")
                    || lower.contains("onerror=")
                    || lower.contains("javascript:")
                {
                    map.remove("logoSvg");
                }
            }
            for child in map.values_mut() {
                sanitize_user_svgs(child);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                sanitize_user_svgs(item);
            }
        }
        _ => {}
    }
}

fn build_sfx_cues(
    req: &MotionCraftRenderRequest,
    require_media_exists: bool,
    media_url_template: Option<&str>,
    tokens: &DesignTokens,
) -> Result<(Value, Vec<MotionCraftSfxCue>, Vec<String>), String> {
    let mut cues = Vec::new();
    let mut image_hashes = Vec::new();
    let dur = req.duration_sec;
    let pid = req.project_id.as_deref();
    let mut params = req.params.clone();
    sanitize_user_svgs(&mut params);
    enrich_human_presence_fields(&mut params, pid, require_media_exists, media_url_template, &mut image_hashes)?;

    match req.component {
        MotionCraftComponentId::KineticStatHero => {
            if params.get("targetValue").and_then(Value::as_f64).is_none() {
                return Err("kinetic_stat_hero exige params.targetValue (nombre).".to_owned());
            }
            enrich_array_field(&mut params, "brands", pid, require_media_exists, media_url_template, &mut image_hashes)?;
            cues.push(MotionCraftSfxCue {
                offset_ms: 0,
                sfx_id: "sfx:hit_editorial".to_owned(),
                gain: 0.62,
                reason: "Ouverture compteur statistique".to_owned(),
            });
            if params
                .get("brands")
                .and_then(Value::as_array)
                .is_some_and(|arr| !arr.is_empty())
            {
                cues.push(MotionCraftSfxCue {
                    offset_ms: 650,
                    sfx_id: "sfx:pop_badge".to_owned(),
                    gain: 0.64,
                    reason: "Apparition des logos de marque".to_owned(),
                });
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::ProportionalBarDuel => {
            enrich_array_field(&mut params, "items", pid, require_media_exists, media_url_template, &mut image_hashes)?;
            let items = params
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| "proportional_bar_duel exige params.items (2..=5 éléments).".to_owned())?;
            if !(2..=5).contains(&items.len()) {
                return Err("proportional_bar_duel exige entre 2 et 5 barres dans params.items.".to_owned());
            }
            cues.push(MotionCraftSfxCue {
                offset_ms: 0,
                sfx_id: "sfx:whoosh_soft".to_owned(),
                gain: 0.56,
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
                    gain: 0.65,
                    reason: format!("Révélation barre #{}", idx + 1),
                });
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::WorkflowPipelineFlow => {
            enrich_array_field(&mut params, "nodes", pid, require_media_exists, media_url_template, &mut image_hashes)?;
            enrich_array_field(&mut params, "counters", pid, require_media_exists, media_url_template, &mut image_hashes)?;
            let nodes = params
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
                    gain: 0.64,
                    reason: format!("Activation nœud #{}", idx + 1),
                });
            }
            if params
                .get("conclusionBanner")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.trim().is_empty())
            {
                let at = params
                    .get("conclusionAtSec")
                    .and_then(Value::as_f64)
                    .unwrap_or((dur * 0.78).max(0.4))
                    .clamp(0.0, dur);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (at * 1000.0).round() as u64,
                    sfx_id: "sfx:chime_insight".to_owned(),
                    gain: 0.58,
                    reason: "Apparition bandeau conclusion".to_owned(),
                });
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::UiZoomSpotlight => {
            let slides = params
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
                let resolved_path =
                    resolve_media_path_for_browser(raw_path, pid, require_media_exists)?;
                image_hashes.push(hash_optional_file(&resolved_path));
                let meta = load_companion_ui_meta(&resolved_path);
                if let Some((_, ref meta_hash)) = meta {
                    image_hashes.push(meta_hash.clone());
                }
                let start = slide
                    .get("startSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(idx as f64 * slot)
                    .clamp(0.0, dur);
                let mut cloned = slide.clone();
                if let Some(obj) = cloned.as_object_mut() {
                    obj.insert("imageUrl".to_owned(), json!(format_media_url(&resolved_path, media_url_template)));
                    obj.insert("startSec".to_owned(), json!(start));
                    if !obj.contains_key("durationSec") {
                        obj.insert("durationSec".to_owned(), json!(slot));
                    }
                    if let Some((ref meta_val, _)) = meta {
                        if !obj.contains_key("targetRectPx")
                            && let Some(rect) = meta_val.get("targetRectPx")
                        {
                            obj.insert("targetRectPx".to_owned(), rect.clone());
                        }
                        if !obj.contains_key("sourceDate")
                            && let Some(dt) = meta_val
                                .get("capturedDate")
                                .or_else(|| meta_val.get("capturedAt"))
                                .and_then(Value::as_str)
                        {
                            obj.insert("sourceDate".to_owned(), json!(dt));
                        }
                        if !obj.contains_key("label")
                            && let Some(lbl) = meta_val.get("label").and_then(Value::as_str)
                        {
                            obj.insert("label".to_owned(), json!(lbl));
                        }
                    }
                }
                normalized_slides.push(cloned);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (start * 1000.0).round() as u64,
                    sfx_id: "sfx:camera_shutter".to_owned(),
                    gain: 0.62,
                    reason: format!("Capture UI #{}", idx + 1),
                });
                let lock_ms = ((start + slot * 0.35).min(dur) * 1000.0).round() as u64;
                cues.push(MotionCraftSfxCue {
                    offset_ms: lock_ms,
                    sfx_id: "sfx:pop_badge".to_owned(),
                    gain: 0.60,
                    reason: format!("Surlignage cible UI #{}", idx + 1),
                });
            }
            if let Some(obj) = params.as_object_mut() {
                obj.insert("slides".to_owned(), Value::Array(normalized_slides));
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::CleanTypoPunch => {
            let lines = params
                .get("lines")
                .and_then(Value::as_array)
                .ok_or_else(|| "clean_typo_punch exige params.lines (1..=3 lignes).".to_owned())?;
            if !(1..=3).contains(&lines.len()) {
                return Err("clean_typo_punch exige entre 1 et 3 lignes courtes.".to_owned());
            }
            cues.push(MotionCraftSfxCue {
                offset_ms: 50,
                sfx_id: "sfx:hit_editorial".to_owned(),
                gain: 0.62,
                reason: "Impact typographique plein écran".to_owned(),
            });
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::StackedUiCards => {
            enrich_array_field(&mut params, "cards", pid, require_media_exists, media_url_template, &mut image_hashes)?;
            let cards = params
                .get("cards")
                .and_then(Value::as_array)
                .ok_or_else(|| "stacked_ui_cards exige params.cards (2..=4 cartes).".to_owned())?;
            if !(2..=4).contains(&cards.len()) {
                return Err("stacked_ui_cards exige entre 2 et 4 cartes dans params.cards.".to_owned());
            }
            let step = ((dur * 0.62) / cards.len() as f64).max(0.25);
            for (idx, card) in cards.iter().enumerate() {
                let at = card
                    .get("revealAtSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.2 + idx as f64 * step)
                    .clamp(0.0, dur);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (at * 1000.0).round() as u64,
                    sfx_id: "sfx:pop_badge".to_owned(),
                    gain: 0.66,
                    reason: format!("Apparition carte UI #{}", idx + 1),
                });
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::SplitVerdictMatrix => {
            enrich_array_field(&mut params, "columns", pid, require_media_exists, media_url_template, &mut image_hashes)?;
            let cols = params
                .get("columns")
                .and_then(Value::as_array)
                .ok_or_else(|| "split_verdict_matrix exige params.columns (2..=4 colonnes).".to_owned())?;
            let rows = params
                .get("rows")
                .and_then(Value::as_array)
                .ok_or_else(|| "split_verdict_matrix exige params.rows (2..=5 lignes).".to_owned())?;
            if !(2..=4).contains(&cols.len()) {
                return Err("split_verdict_matrix exige entre 2 et 4 colonnes.".to_owned());
            }
            if !(2..=5).contains(&rows.len()) {
                return Err("split_verdict_matrix exige entre 2 et 5 lignes.".to_owned());
            }
            let step = ((dur * 0.68) / rows.len() as f64).max(0.3);
            for (idx, row) in rows.iter().enumerate() {
                let at = row
                    .get("revealAtSec")
                    .and_then(Value::as_f64)
                    .unwrap_or(0.25 + idx as f64 * step)
                    .clamp(0.0, dur);
                cues.push(MotionCraftSfxCue {
                    offset_ms: (at * 1000.0).round() as u64,
                    sfx_id: "sfx:click_ui".to_owned(),
                    gain: 0.62,
                    reason: format!("Révélation ligne verdict #{}", idx + 1),
                });
            }
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::ChapterCardClean => {
            if params
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .is_none_or(str::is_empty)
            {
                return Err("chapter_card_clean exige params.title (non vide).".to_owned());
            }
            if let Some(obj) = params.as_object_mut() {
                apply_logo_path_if_present(obj, pid, require_media_exists, media_url_template, &mut image_hashes)?;
            }
            if let Some(obj) = params.as_object_mut()
                && let Some(slug) = obj
                    .get("logoSlug")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                && let Some(entry) = resolve_brand_logo(&slug)
            {
                if !obj.contains_key("logoSvg") {
                    obj.insert("logoSvg".to_owned(), Value::String(entry.svg.to_owned()));
                }
                if !obj.contains_key("accentColorHex") {
                    obj.insert(
                        "accentColorHex".to_owned(),
                        Value::String(entry.color_hex.to_owned()),
                    );
                }
            }
            cues.push(MotionCraftSfxCue {
                offset_ms: 0,
                sfx_id: "sfx:whoosh_soft".to_owned(),
                gain: 0.58,
                reason: "Ouverture de chapitre".to_owned(),
            });
            cues.push(MotionCraftSfxCue {
                offset_ms: 220,
                sfx_id: "sfx:chime_insight".to_owned(),
                gain: 0.56,
                reason: "Accent titre de chapitre".to_owned(),
            });
            Ok((params, cues, image_hashes))
        }
        MotionCraftComponentId::CustomHtml => {
            compile_preset_if_requested(&mut params, dur, tokens)?;
            if let Some(script_str) = params.get("script").and_then(Value::as_str) {
                validate_custom_html_static_blocking(script_str)?;
            }
            let html_str = params
                .get("html")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| "custom_html exige params.html (markup HTML/SVG non vide).".to_owned())?;
            if html_str.len() > 256_000 {
                return Err("custom_html : params.html dépasse la limite de 256 Ko.".to_owned());
            }
            if let Some(custom_cues) = params.get("sfxCues").and_then(Value::as_array) {
                for item in custom_cues {
                    if let Ok(parsed) = serde_json::from_value::<MotionCraftSfxCue>(item.clone()) {
                        cues.push(parsed);
                    }
                }
            }
            if cues.is_empty() {
                cues.push(MotionCraftSfxCue {
                    offset_ms: 0,
                    sfx_id: "sfx:whoosh_soft".to_owned(),
                    gain: 0.54,
                    reason: "Entrée scène HTML libre".to_owned(),
                });
            }
            Ok((params, cues, image_hashes))
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_motion_craft_html(
    component: MotionCraftComponentId,
    width: u32,
    height: u32,
    duration_sec: f64,
    tokens: &DesignTokens,
    params: &Value,
    scene_overrides: &Value,
    interactive: bool,
    initial_time_sec: f64,
) -> Result<String, String> {
    let config = json!({
        "component": component.as_str(),
        "width": width,
        "height": height,
        "durationSec": duration_sec,
        "tokens": tokens,
        "params": params,
        "sceneOverrides": scene_overrides,
        "interactive": interactive,
        "initialTimeSec": initial_time_sec.max(0.0),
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
    let speaker_bottom = tokens.bottom_safe_zone_px.saturating_add(16).to_string();
    let gsap_tag = if component == MotionCraftComponentId::CustomHtml
        && params.get("useGsap").and_then(Value::as_bool).unwrap_or(true)
    {
        format!("<script>{}</script>", GSAP_MIN_JS.replace("</", "<\\/"))
    } else {
        String::new()
    };
    let three_tag = if component == MotionCraftComponentId::CustomHtml
        && params.get("useThree").and_then(Value::as_bool).unwrap_or(false)
    {
        format!(
            "<script id=\"mc-three-core-src\" type=\"text/plain\">{}</script>\n<script id=\"mc-three-src\" type=\"text/plain\">{}</script>\n<script type=\"module\">\nconst coreSrc = document.getElementById('mc-three-core-src')?.textContent || '';\nconst moduleSrc = document.getElementById('mc-three-src')?.textContent || '';\nconst coreUrl = URL.createObjectURL(new Blob([coreSrc], {{ type: 'text/javascript' }}));\nlet moduleUrl = null;\ntry {{\n  const patchedModuleSrc = moduleSrc.replaceAll('\"./three.core.min.js\"', JSON.stringify(coreUrl));\n  moduleUrl = URL.createObjectURL(new Blob([patchedModuleSrc], {{ type: 'text/javascript' }}));\n  window.THREE = await import(moduleUrl);\n}} catch (err) {{\n  window.__tcErrors = window.__tcErrors || [];\n  window.__tcErrors.push({{ stage: 'three_import', message: String(err) }});\n}} finally {{\n  if (moduleUrl) URL.revokeObjectURL(moduleUrl);\n  URL.revokeObjectURL(coreUrl);\n}}\nwindow.__tcThreeReady = true;\nwindow.dispatchEvent(new Event('tc-three-ready'));\n</script>",
            THREE_CORE_MIN_JS.replace("</", "<\\/"),
            THREE_MODULE_MIN_JS.replace("</", "<\\/")
        )
    } else {
        String::new()
    };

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
        .replace("__MC_ACCENT_SECONDARY__", &tokens.accent_secondary_hex)
        .replace("__MC_ACCENT_DANGER__", &tokens.accent_danger_hex)
        .replace("__MC_BOTTOM_PAD__", &bottom_pad)
        .replace("__MC_SPEAKER_BOTTOM__", &speaker_bottom)
        .replace("__MC_GSAP_SCRIPT__", &gsap_tag)
        .replace("<!-- __MC_THREE_SCRIPT__ -->", &three_tag)
        .replace("__MC_CONFIG_JSON__", &cfg_json)
        .replace("__MC_LIVE_RUNTIME_JS__", &LIVE_SCENE_RUNTIME_JS.replace("</", "<\\/")))
}

/// Vrai si `sceneOverrides` contient au moins une retouche réelle : un élément au patch non vide
/// ou un élément ajouté (Lot LS4-A).
pub(crate) fn has_human_scene_overrides(overrides: Option<&Value>) -> bool {
    let Some(raw) = overrides else {
        return false;
    };
    let has_edited_element =
        raw.get("elements")
            .and_then(Value::as_object)
            .is_some_and(|elements| {
                elements
                    .values()
                    .any(|patch| patch.as_object().is_some_and(|fields| !fields.is_empty()))
            });
    let has_added_element = raw
        .get("added")
        .and_then(Value::as_array)
        .is_some_and(|added| !added.is_empty());
    has_edited_element || has_added_element
}

pub fn build_motion_craft_scene(
    req: &MotionCraftRenderRequest,
    tokens: &DesignTokens,
) -> Result<BuiltMotionCraftScene, String> {
    build_motion_craft_scene_with_mode(req, tokens, false)
}

fn build_motion_craft_scene_with_mode(
    req: &MotionCraftRenderRequest,
    tokens: &DesignTokens,
    require_media_exists: bool,
) -> Result<BuiltMotionCraftScene, String> {
    if !req.duration_sec.is_finite() || !(0.8..=20.0).contains(&req.duration_sec) {
        return Err("durationSec doit être compris entre 0.8 et 20.0 secondes.".to_owned());
    }
    if !matches!(req.fps, 24 | 30 | 60) {
        return Err("fps doit valoir 24, 30 ou 60.".to_owned());
    }
    let source_in_sec = req.source_in_sec.unwrap_or(0.0);
    if !source_in_sec.is_finite() || !(0.0..=20.0).contains(&source_in_sec) {
        return Err("sourceInSec doit être compris entre 0 et 20 secondes.".to_owned());
    }
    let source_in_sec = if source_in_sec > 0.001 {
        source_in_sec
    } else {
        0.0
    };
    // Une scène coupée garde son propre rythme : on la construit entière, puis on n'en cuit qu'une fenêtre.
    let window_end_sec = source_in_sec + req.duration_sec;
    let scene_sec = req
        .scene_duration_sec
        .filter(|scene| scene.is_finite())
        .map_or(window_end_sec, |scene| scene.max(window_end_sec));
    let is_partial = scene_sec - req.duration_sec > 0.001;

    let normalized_tokens = tokens.clone().normalize().map_err(|e| e.to_string())?;
    let (width, height) = resolve_dimensions(req)?;
    let scene_req = MotionCraftRenderRequest {
        duration_sec: scene_sec,
        ..req.clone()
    };
    let (normalized_params, mut sfx_cues, mut image_hashes) =
        build_sfx_cues(&scene_req, require_media_exists, None, &normalized_tokens)?;
    if is_partial {
        let start_ms = (source_in_sec * 1000.0).round() as u64;
        let end_ms = (window_end_sec * 1000.0).round() as u64;
        sfx_cues.retain(|cue| (start_ms..end_ms).contains(&cue.offset_ms));
        for cue in &mut sfx_cues {
            cue.offset_ms -= start_ms;
        }
    }
    let normalized_overrides = enrich_scene_overrides_media(
        req.scene_overrides.as_ref(),
        req.project_id.as_deref(),
        require_media_exists,
        None,
        &mut image_hashes,
    )
    .map(without_orphans)?;

    let mut hash_seed = json!({
        "v": MOTION_CRAFT_GENERATOR_VERSION,
        "component": req.component.as_str(),
        "width": width,
        "height": height,
        "fps": req.fps,
        "durationSec": (req.duration_sec * 1000.0).round() as i64,
        "tokens": &normalized_tokens,
        "params": &normalized_params,
        "sceneOverrides": &normalized_overrides,
        "imageHashes": image_hashes,
    });
    // Ajoutés seulement pour un clip partiel : les clés des scènes entières restent valides.
    if is_partial {
        hash_seed["sourceInSec"] = json!((source_in_sec * 1000.0).round() as i64);
        hash_seed["sceneDurationSec"] = json!((scene_sec * 1000.0).round() as i64);
    }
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
        scene_sec,
        &normalized_tokens,
        &normalized_params,
        &normalized_overrides,
        false,
        source_in_sec,
    )?;

    let full_bleed = normalized_params
        .get("fullBleed")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let use_three = req.component == MotionCraftComponentId::CustomHtml
        && normalized_params
            .get("useThree")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let mut overridden_element_ids = edited_element_ids(req.scene_overrides.as_ref());
    if let Some(added) = req
        .scene_overrides
        .as_ref()
        .and_then(|raw| raw.get("added"))
        .and_then(Value::as_array)
    {
        for item in added {
            if let Some(id) = item
                .get("id")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                && !overridden_element_ids.iter().any(|existing| existing == id)
            {
                overridden_element_ids.push(id.to_owned());
            }
        }
    }

    Ok(BuiltMotionCraftScene {
        component: req.component,
        width,
        height,
        fps: req.fps,
        duration_sec: req.duration_sec,
        source_in_sec,
        scene_duration_sec: is_partial.then_some(scene_sec),
        cache_key,
        design_tokens: normalized_tokens,
        sfx_cues,
        html,
        has_human_overrides: has_human_scene_overrides(req.scene_overrides.as_ref()),
        strict_editability: false,
        from_studio_ui: req.from_studio_ui,
        overridden_element_ids,
        full_bleed,
        use_three,
    })
}

fn resolve_runtime_and_renderer() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let executable = std::env::current_exe()
        .map_err(|e| format!("Impossible de localiser l'exécutable Desktop : {e}"))?;
    let dist_root = crate::runtime_paths::distribution_root(&executable)?;

    let runtime_dir = crate::runtime_paths::resolve_runtime_dir(&dist_root)
        .filter(|directory| directory.join("node.exe").is_file())
        .ok_or_else(|| "Dossier runtime local (node.exe + ffmpeg.exe) introuvable.".to_owned())?;

    let renderer = [
        crate::runtime_paths::desktop_path(
            &dist_root,
            "resources/motion-runtimes/studio-motion-craft-render.mjs",
        ),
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

/// FFmpeg livré avec le logiciel, sinon celui du système.
pub(super) fn local_ffmpeg_exe() -> PathBuf {
    resolve_runtime_and_renderer()
        .map(|(_, ffmpeg, _)| ffmpeg)
        .ok()
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("ffmpeg"))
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

fn place_sfx_cues_on_composition(
    store: &StudioStore,
    comp: &mut Composition,
    project_id: &str,
    start_us: i64,
    sfx_cues: &[MotionCraftSfxCue],
) -> Vec<String> {
    if sfx_cues.is_empty() {
        return Vec::new();
    }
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

    let mut placed_ids = Vec::new();
    for cue in sfx_cues {
        let slug = cue.sfx_id.strip_prefix("sfx:").unwrap_or(&cue.sfx_id);
        let Some(preset) = find_sfx_preset(slug) else {
            continue;
        };
        let Ok(sfx_path) = materialize_sfx_file(project_id, slug) else {
            continue;
        };
        let sfx_asset_id = uuid::Uuid::new_v4().to_string();
        let Ok(sfx_asset) = import_composition_asset_with_id_from_store(
            store,
            project_id,
            &comp.composition_id,
            &sfx_path,
            CompositionAssetKind::Audio,
            &sfx_asset_id,
        ) else {
            continue;
        };
        let asset_dur_us = sfx_asset.duration_us;
        comp.assets.push(sfx_asset);
        let desired_dur_us = ((preset.duration_sec * 1_000_000.0).round() as i64).max(100_000);
        let cue_dur_us = if asset_dur_us >= 100_000 {
            desired_dur_us.min(asset_dur_us)
        } else {
            asset_dur_us.max(50_000)
        };
        let cue_start_us = start_us.saturating_add((cue.offset_ms as i64).saturating_mul(1_000));
        let sfx_clip_id = format!("mc_sfx_{}", uuid::Uuid::new_v4().simple());
        if let Ok(audio_clip) = serde_json::from_value::<AudioClip>(json!({
            "clip_id": sfx_clip_id,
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
            placed_ids.push(audio_clip.clip_id.clone());
            comp.audio_clips.push(audio_clip);
        }
    }
    placed_ids
}

fn recipe_from_render(
    req: &MotionCraftRenderRequest,
    built: &BuiltMotionCraftScene,
    mp4_path: &Path,
    linked_sfx_clip_ids: Vec<String>,
) -> MotionCraftClipRecipe {
    MotionCraftClipRecipe {
        component: built.component,
        duration_sec: built.duration_sec,
        fps: built.fps,
        aspect_ratio: req
            .aspect_ratio
            .clone()
            .unwrap_or_else(|| if built.width >= built.height { "16:9" } else { "9:16" }.to_owned()),
        width: built.width,
        height: built.height,
        channel_id: req.channel_id.clone(),
        params: req.params.clone(),
        scene_overrides: req.scene_overrides.clone(),
        design_tokens_override: req.design_tokens_override.clone(),
        linked_sfx_clip_ids,
        output_mp4_path: mp4_path.to_string_lossy().to_string(),
        cache_key: built.cache_key.clone(),
        updated_at_ms: now_ms(),
        source_in_sec: built.source_in_sec,
        scene_duration_sec: built.scene_duration_sec,
        mp4_dirty: false,
    }
}

fn insert_rendered_clip_into_timeline(
    req: &MotionCraftRenderRequest,
    built: &BuiltMotionCraftScene,
    mp4_path: &Path,
) -> Result<(Composition, String, Vec<String>), String> {
    let project_id = req
        .project_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "projectId requis lorsque insertOnTimeline = true.".to_owned())?;
    let mut store = StudioStore::open()?;
    let mut comp = load_target_composition(&store, project_id, req.composition_id.as_deref())?;
    let before = comp.clone();
    let write_guard = if req.from_studio_ui {
        None
    } else {
        Some(begin_timeline_write(project_id, &before, "Insertion de scène")?)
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

    let linked_sfx = if req.auto_place_sfx {
        place_sfx_cues_on_composition(&store, &mut comp, project_id, start_us, &built.sfx_cues)
    } else {
        Vec::new()
    };

    let recipe = recipe_from_render(req, built, mp4_path, linked_sfx.clone());
    comp.motion_craft_recipes
        .insert(clip_id.clone(), recipe.clone());
    comp.validate()?;
    let saved = store.save_composition(&comp)?;
    if let Some(guard) = &write_guard {
        guard.finish(&saved);
        notify_agent_write(Some(&before), &saved, "Scène insérée", Some(&clip_id));
    }

    let _ = write_companion_recipe(mp4_path, &recipe);
    if let Ok(rec_store) = MotionCraftRecipeStore::open() {
        let _ = rec_store.upsert(project_id, &saved.composition_id, &clip_id, &recipe);
    }

    Ok((saved, clip_id, linked_sfx))
}

fn execute_headless_render(
    built: &BuiltMotionCraftScene,
    output_mp4: &Path,
    force_rerender: bool,
) -> Result<(bool, Value), String> {
    execute_headless_render_cancellable(built, output_mp4, force_rerender, None)
}

fn is_cancelled(cancel_flag: Option<&AtomicBool>) -> bool {
    cancel_flag.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

/// Attend la fin d'un sous-processus ; si l'annulation est demandée, tue tout son arbre
/// (Node, navigateur, FFmpeg).
fn run_cancellable(
    command: &mut Command,
    cancel_flag: Option<&AtomicBool>,
) -> Result<Output, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Lancement du moteur Motion Craft impossible : {e}"))?;
    // Lus en continu : un tuyau plein bloquerait le sous-processus.
    let drain = |pipe: Option<Box<dyn std::io::Read + Send>>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut pipe) = pipe {
                let _ = pipe.read_to_end(&mut bytes);
            }
            bytes
        })
    };
    let stdout = drain(child.stdout.take().map(|pipe| Box::new(pipe) as _));
    let stderr = drain(child.stderr.take().map(|pipe| Box::new(pipe) as _));
    let status = loop {
        if is_cancelled(cancel_flag) {
            #[cfg(windows)]
            let _ = crate::system_command::background_command("taskkill")
                .args(["/PID", &child.id().to_string(), "/T", "/F"])
                .output();
            let _ = child.kill();
            let _ = child.wait();
            return Err(LIVE_BAKE_CANCELLED.to_owned());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(LIVE_BAKE_POLL),
            Err(e) => return Err(format!("Suivi du moteur Motion Craft impossible : {e}")),
        }
    };
    Ok(Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// Dossier temporaire d'un passage du moteur, effacé à la sortie de portée.
struct SceneJobDir(PathBuf);

impl SceneJobDir {
    fn create() -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!("tc_mc_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&path)
            .map_err(|e| format!("Création dossier temporaire Motion Craft impossible : {e}"))?;
        Ok(Self(path))
    }
}

impl Drop for SceneJobDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Écrit la scène et son ordre de travail, lance le moteur et rend sa sortie JSON brute.
fn run_scene_engine(
    built: &BuiltMotionCraftScene,
    job_dir: &SceneJobDir,
    output_mp4: &Path,
    extra_args: &[String],
    cancel_flag: Option<&AtomicBool>,
) -> Result<String, String> {
    let (node_exe, ffmpeg_exe, renderer_mjs) = resolve_runtime_and_renderer()?;
    let html_path = job_dir.0.join("scene.html");
    let job_path = job_dir.0.join("job.json");
    fs::write(&html_path, built.html.as_bytes())
        .map_err(|e| format!("Écriture scene.html impossible : {e}"))?;
    let mut job = json!({
        "component": built.component,
        "htmlPath": html_path.to_string_lossy().to_string(),
        "outputMp4Path": output_mp4.to_string_lossy().to_string(),
        "width": built.width,
        "height": built.height,
        "fps": built.fps,
        "durationSec": built.duration_sec,
        "sourceInSec": built.source_in_sec,
        "ffmpegPath": ffmpeg_exe.to_string_lossy().to_string(),
    });
    let audit_fields = build_renderer_audit_job_fields(
        &built.design_tokens,
        built.from_studio_ui,
        &built.overridden_element_ids,
        built.strict_editability,
        built.full_bleed,
        built.use_three,
    );
    if let (Some(dst), Some(src)) = (job.as_object_mut(), audit_fields.as_object()) {
        for (k, v) in src {
            dst.insert(k.clone(), v.clone());
        }
    }
    fs::write(&job_path, serde_json::to_vec_pretty(&job).map_err(|e| e.to_string())?)
        .map_err(|e| format!("Écriture job.json impossible : {e}"))?;

    let out = run_cancellable(
        crate::system_command::background_command(&node_exe)
            .arg(&renderer_mjs)
            .arg("--job")
            .arg(&job_path)
            .args(extra_args),
        cancel_flag,
    )?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if out.status.success() {
        return Ok(stdout);
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    Err(format!(
        "Rendu Motion Craft refusé (code {:?}) : {}{}",
        out.status.code(),
        stdout,
        if stderr.is_empty() {
            String::new()
        } else {
            format!(" {stderr}")
        }
    ))
}

/// Images fixes d'une scène, en secondes de scène, sans encodage vidéo. Une liste vide ne lit que
/// les éléments présents dans la page.
fn capture_scene_frames(
    built: &BuiltMotionCraftScene,
    scene_times_sec: &[f64],
) -> Result<(Vec<RgbaImage>, Vec<SceneDomElement>), String> {
    let job_dir = SceneJobDir::create()?;
    let targets: Vec<PathBuf> = (0..scene_times_sec.len())
        .map(|index| job_dir.0.join(format!("frame_{index}.png")))
        .collect();
    let frames: Vec<Value> = scene_times_sec
        .iter()
        .zip(&targets)
        .map(|(sec, path)| json!({ "sec": sec, "outPng": path.to_string_lossy() }))
        .collect();
    let args = [
        "--single-frames-json".to_owned(),
        Value::Array(frames).to_string(),
    ];
    let stdout = run_scene_engine(built, &job_dir, Path::new(""), &args, None)?;
    let mut report: Value = serde_json::from_str(&stdout)
        .map_err(|e| format!("Réponse du moteur Motion Craft illisible : {e}"))?;
    let elements = serde_json::from_value(report["domElements"].take())
        .map_err(|e| format!("Liste des éléments de scène illisible : {e}"))?;
    let images = targets
        .iter()
        .map(|path| {
            image::open(path)
                .map(|decoded| decoded.to_rgba8())
                .map_err(|e| format!("Image de scène illisible : {e}"))
        })
        .collect::<Result<_, _>>()?;
    Ok((images, elements))
}

/// Vraies images d'une LiveScene dont le MP4 est périmé ou absent, aux instants donnés (en µs
/// depuis le début du clip). `None` si le MP4 du clip est à jour.
pub(super) fn rasterize_dirty_live_scene(
    comp: &Composition,
    clip: &VideoClip,
    clip_offsets_us: &[i64],
) -> Result<Option<Vec<RgbaImage>>, String> {
    let Some(dirty) =
        prepare_dirty_live_scene(&comp.project_id, comp, clip, &mut DesignTokensCache::new())?
    else {
        return Ok(None);
    };
    let scene_times: Vec<f64> = clip_offsets_us
        .iter()
        .map(|offset| dirty.built.source_in_sec + *offset as f64 / 1_000_000.0)
        .collect();
    capture_scene_frames(&dirty.built, &scene_times).map(|(images, _)| Some(images))
}

fn execute_headless_render_cancellable(
    built: &BuiltMotionCraftScene,
    output_mp4: &Path,
    force_rerender: bool,
    cancel_flag: Option<&AtomicBool>,
) -> Result<(bool, Value), String> {
    if is_cancelled(cancel_flag) {
        return Err(LIVE_BAKE_CANCELLED.to_owned());
    }
    if !force_rerender && output_mp4.is_file() {
        return Ok((true, json!({ "cached": true })));
    }
    let job_dir = SceneJobDir::create()?;

    // Le moteur écrit dans un fichier provisoire : un rendu interrompu ne laisse jamais un MP4
    // tronqué que le cache prendrait pour valide.
    let partial_mp4 =
        output_mp4.with_file_name(format!("{}.partial.mp4", uuid::Uuid::new_v4().simple()));
    struct Cleanup(PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            // Après un arrêt forcé, Windows libère le fichier avec un peu de retard.
            for _ in 0..20 {
                let _ = fs::remove_file(&self.0);
                if !self.0.exists() {
                    break;
                }
                std::thread::sleep(LIVE_BAKE_POLL);
            }
        }
    }
    let _cleanup = Cleanup(partial_mp4.clone());

    let stdout = run_scene_engine(built, &job_dir, &partial_mp4, &[], cancel_flag)?;
    fs::rename(&partial_mp4, output_mp4)
        .map_err(|e| format!("Mise en place du MP4 Motion Craft impossible : {e}"))?;
    let mut report: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|_| json!({ "raw": stdout }));
    if let Some(path) = report.get_mut("outputMp4Path") {
        *path = json!(output_mp4.to_string_lossy());
    }
    Ok((false, report))
}

/// Un fichier nommé par l'agent ne porte pas l'empreinte de la scène : sans ce contrôle, une scène
/// corrigée garderait l'ancienne vidéo tout en annonçant un rendu réussi.
fn named_output_is_stale(req: &MotionCraftRenderRequest, output_mp4: &Path, cache_key: &str) -> bool {
    let named = req
        .output_path
        .as_deref()
        .is_some_and(|path| !path.trim().is_empty());
    if !named || !output_mp4.is_file() {
        return false;
    }
    let rendered_key = fs::read_to_string(output_mp4.with_extension("recipe.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .and_then(|recipe| recipe.get("cacheKey")?.as_str().map(str::to_owned));
    rendered_key.as_deref() != Some(cache_key)
}

pub fn render_motion_craft_clip(
    req: &MotionCraftRenderRequest,
    dry_run: bool,
) -> Result<Value, String> {
    let tokens = resolve_design_tokens(req.channel_id.as_deref(), req.design_tokens_override.as_ref())?;
    let mut built = build_motion_craft_scene_with_mode(req, &tokens, !dry_run)?;
    built.from_studio_ui = req.from_studio_ui;
    built.strict_editability = !req.from_studio_ui;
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

    let (cache_hit, render_report) = execute_headless_render(
        &built,
        &output_mp4,
        req.force_rerender || named_output_is_stale(req, &output_mp4, &built.cache_key),
    )?;

    let companion_recipe = recipe_from_render(req, &built, &output_mp4, Vec::new());
    let recipe_path = write_companion_recipe(&output_mp4, &companion_recipe)
        .ok()
        .map(|p| p.to_string_lossy().to_string());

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
        "recipePath": recipe_path,
        "sfxCues": built.sfx_cues,
        "renderReport": render_report,
    });

    if req.insert_on_timeline {
        let (saved, clip_id, linked_sfx) =
            insert_rendered_clip_into_timeline(req, &built, &output_mp4)?;
        if let Some(obj) = payload.as_object_mut() {
            obj.insert("insertedClipId".to_owned(), json!(clip_id));
            obj.insert("sfxPlacedCount".to_owned(), json!(linked_sfx.len()));
            obj.insert("linkedSfxClipIds".to_owned(), json!(linked_sfx));
            obj.insert("compositionId".to_owned(), json!(saved.composition_id));
            obj.insert("revision".to_owned(), json!(saved.revision));
            obj.insert("composition".to_owned(), json!(saved));
        }
    }

    Ok(payload)
}

pub fn get_motion_craft_clip_recipe(
    project_id: &str,
    composition_id: Option<&str>,
    clip_id: &str,
) -> Result<Value, String> {
    let store = StudioStore::open()?;
    let comp = read_target_composition(&store, project_id, composition_id)?;

    let vclip = comp
        .video_clips
        .iter()
        .find(|c| c.clip_id == clip_id)
        .ok_or_else(|| format!("Clip vidéo introuvable : {clip_id}"))?;
    let asset = comp.assets.iter().find(|a| a.asset_id == vclip.asset_id);
    let is_mc_path = asset.is_some_and(|a| {
        is_motion_craft_asset_path(&a.path)
            || a.source_path.as_deref().is_some_and(is_motion_craft_asset_path)
    });
    let recipe = resolve_recipe_in_composition(&comp, project_id, clip_id);

    Ok(json!({
        "ok": true,
        "found": recipe.is_some(),
        "isMotionCraftAsset": is_mc_path || recipe.is_some(),
        "projectId": project_id,
        "compositionId": comp.composition_id,
        "clipId": clip_id,
        "clipStartUs": vclip.start_us,
        "clipDurationUs": vclip.duration_us,
        "assetPath": asset.map(|a| a.path.as_str()),
        "humanOverridesSummary": human_overrides_summary(
            recipe.as_ref().and_then(|r| r.scene_overrides.as_ref()),
        ),
        "recipe": recipe,
    }))
}

pub fn update_motion_craft_clip_on_timeline(
    req: &MotionCraftUpdateClipRequest,
) -> Result<Value, String> {
    let mut store = StudioStore::open()?;
    let comp = load_target_composition(&store, &req.project_id, req.composition_id.as_deref())?;
    let initial_clip = comp
        .video_clips
        .iter()
        .find(|c| c.clip_id == req.clip_id)
        .cloned()
        .ok_or_else(|| format!("Clip vidéo introuvable : {}", req.clip_id))?;
    let clip_dur_sec = (initial_clip.duration_us as f64 / 1_000_000.0).clamp(0.8, 20.0);
    let existing = resolve_recipe_in_composition(&comp, &req.project_id, &req.clip_id);
    let window = existing.as_ref().map(|recipe| {
        scene_window(recipe, initial_clip.source_in_us, initial_clip.duration_us)
    });

    let component = req
        .component
        .or_else(|| existing.as_ref().map(|r| r.component))
        .ok_or_else(|| "component requis pour mettre à jour ce clip Motion Craft.".to_owned())?;
    let explicit_duration_changed = req
        .duration_sec
        .is_some_and(|d| (d - clip_dur_sec).abs() >= 0.05);
    let duration_sec = if explicit_duration_changed {
        req.duration_sec.unwrap_or(clip_dur_sec)
    } else {
        clip_dur_sec
    };
    let fps = req
        .fps
        .or_else(|| existing.as_ref().map(|r| r.fps))
        .unwrap_or(30);
    let aspect_ratio = req
        .aspect_ratio
        .clone()
        .or_else(|| existing.as_ref().map(|r| r.aspect_ratio.clone()))
        .or_else(|| Some(if comp.width >= comp.height { "16:9" } else { "9:16" }.to_owned()));
    let width = req.width.or_else(|| existing.as_ref().map(|r| r.width));
    let height = req.height.or_else(|| existing.as_ref().map(|r| r.height));
    let channel_id = req
        .channel_id
        .clone()
        .or_else(|| existing.as_ref().and_then(|r| r.channel_id.clone()));
    let params = req
        .params
        .clone()
        .or_else(|| existing.as_ref().map(|r| r.params.clone()))
        .ok_or_else(|| "params requis pour recalculer le clip Motion Craft.".to_owned())?;
    let scene_overrides = merge_scene_overrides(
        existing.as_ref().and_then(|r| r.scene_overrides.as_ref()),
        req.scene_overrides.as_ref(),
        req.override_policy,
    );
    let design_tokens_override = req
        .design_tokens_override
        .clone()
        .or_else(|| existing.as_ref().and_then(|r| r.design_tokens_override.clone()));

    let mut render_req = MotionCraftRenderRequest {
        component,
        duration_sec,
        fps,
        aspect_ratio,
        width,
        height,
        channel_id,
        project_id: Some(req.project_id.clone()),
        composition_id: Some(comp.composition_id.clone()),
        track_id: Some(initial_clip.track_id.clone()),
        start_us: Some(initial_clip.start_us),
        insert_on_timeline: false,
        auto_place_sfx: req.sync_sfx,
        force_rerender: req.force_rerender,
        output_path: None,
        params,
        scene_overrides,
        design_tokens_override,
        source_in_sec: window.map(|w| w.source_in_sec),
        scene_duration_sec: window.and_then(|w| w.scene_duration_sec),
        from_studio_ui: req.from_studio_ui,
    };

    let tokens = resolve_design_tokens(
        render_req.channel_id.as_deref(),
        render_req.design_tokens_override.as_ref(),
    )?;
    let reconciliation = match &existing {
        Some(existing) if req.override_policy != OverrideMergePolicy::ResetAll => {
            reconcile_with_rendered_scene(&mut render_req, existing, &tokens)?
        }
        _ => OverrideReconciliation::default(),
    };
    let mut built = build_motion_craft_scene_with_mode(&render_req, &tokens, true)?;
    built.from_studio_ui = req.from_studio_ui;
    built.strict_editability = !req.from_studio_ui;
    let output_mp4 = resolve_output_mp4_path(&render_req, &built.cache_key)?;
    let (cache_hit, render_report) =
        execute_headless_render(&built, &output_mp4, req.force_rerender)?;

    // Le rendu peut durer près d'une minute : on n'écrit jamais la version lue avant lui.
    let new_asset = import_composition_asset_with_id_from_store(
        &store,
        &req.project_id,
        &comp.composition_id,
        &output_mp4,
        CompositionAssetKind::Video,
        &uuid::Uuid::new_v4().to_string(),
    )?;
    let rendered = RenderedClipUpdate {
        req,
        render_req: &render_req,
        built: &built,
        output_mp4: &output_mp4,
        asset: new_asset,
        initial_clip: &initial_clip,
        initial_recipe: existing.as_ref(),
        explicit_duration_changed,
    };
    let mut latest =
        load_target_composition(&store, &req.project_id, Some(&comp.composition_id))?;
    let write_guard = if req.from_studio_ui {
        None
    } else {
        Some(begin_timeline_write(
            &req.project_id,
            &latest,
            "Mise à jour de la scène",
        )?)
    };
    let mut retries = 0;
    let (saved, applied) = loop {
        let mut next = latest.clone();
        let applied = rendered.apply_to(&store, &mut next)?;
        next.validate()?;
        match store.save_composition(&next) {
            Ok(saved) => break (saved, applied),
            Err(err) => {
                let reloaded =
                    load_target_composition(&store, &req.project_id, Some(&comp.composition_id))?;
                if retries >= LIVE_BAKE_SAVE_RETRIES || reloaded.revision == latest.revision {
                    return Err(err);
                }
                retries += 1;
                latest = reloaded;
            }
        }
    };
    if let Some(guard) = &write_guard {
        guard.finish(&saved);
        notify_agent_write(
            Some(&latest),
            &saved,
            "Scène mise à jour",
            Some(&req.clip_id),
        );
    }

    let mut warnings: Vec<String> = reconciliation
        .orphaned
        .iter()
        .map(|id| format!("ORPHANED_HUMAN_OVERRIDE:{id}"))
        .collect();
    if applied.recipe.mp4_dirty {
        warnings.push(format!("EDITED_DURING_RENDER:{}", req.clip_id));
    } else {
        // Le fichier compagnon décrit ce MP4 : il ne reçoit que la recette qui l'a produit.
        let _ = write_companion_recipe(&output_mp4, &applied.recipe);
    }
    if let Ok(rec_store) = MotionCraftRecipeStore::open() {
        let _ = rec_store.upsert(
            &req.project_id,
            &saved.composition_id,
            &req.clip_id,
            &applied.recipe,
        );
    }

    Ok(json!({
        "ok": true,
        "updated": true,
        "cacheHit": cache_hit,
        "clipId": req.clip_id,
        "compositionId": saved.composition_id,
        "revision": saved.revision,
        "outputMp4Path": output_mp4.to_string_lossy().to_string(),
        "sfxPlacedCount": applied.sfx_placed_count,
        "migratedOverrides": reconciliation.migrated,
        "orphanedElements": reconciliation.orphaned,
        "warnings": warnings,
        "mp4Dirty": applied.recipe.mp4_dirty,
        "recipe": applied.recipe,
        "renderReport": render_report,
        "composition": saved,
    }))
}

/// Rattache les retouches humaines aux éléments réellement rendus par la nouvelle version de la
/// scène. Ne lance le navigateur que si le contenu change et porte des retouches.
fn reconcile_with_rendered_scene(
    render_req: &mut MotionCraftRenderRequest,
    existing: &MotionCraftClipRecipe,
    tokens: &DesignTokens,
) -> Result<OverrideReconciliation, String> {
    let content_unchanged =
        render_req.component == existing.component && render_req.params == existing.params;
    if content_unchanged || edited_element_ids(render_req.scene_overrides.as_ref()).is_empty() {
        return Ok(OverrideReconciliation::default());
    }
    // Lue sans retouche : un texte modifié à la main ne ressemblerait plus à l'original.
    let read_dom = |component: MotionCraftComponentId, params: &Value| {
        let bare = MotionCraftRenderRequest {
            component,
            params: params.clone(),
            scene_overrides: None,
            ..render_req.clone()
        };
        let built = build_motion_craft_scene_with_mode(&bare, tokens, true)?;
        capture_scene_frames(&built, &[]).map(|(_, elements)| elements)
    };
    let new_dom = read_dom(render_req.component, &render_req.params)?;
    if missing_element_ids(render_req.scene_overrides.as_ref(), &new_dom).is_empty() {
        return Ok(OverrideReconciliation::default());
    }
    // Ancienne version devenue illisible (image retirée…) : rien à comparer, on met de côté.
    let old_dom = read_dom(existing.component, &existing.params).unwrap_or_default();
    Ok(render_req
        .scene_overrides
        .as_mut()
        .map(|overrides| reconcile_overrides(overrides, &old_dom, &new_dom))
        .unwrap_or_default())
}

/// MP4 fraîchement rendu, prêt à remplacer celui d'un clip.
struct RenderedClipUpdate<'a> {
    req: &'a MotionCraftUpdateClipRequest,
    render_req: &'a MotionCraftRenderRequest,
    built: &'a BuiltMotionCraftScene,
    output_mp4: &'a Path,
    asset: super::composition::CompositionAsset,
    initial_clip: &'a VideoClip,
    initial_recipe: Option<&'a MotionCraftClipRecipe>,
    explicit_duration_changed: bool,
}

struct AppliedClipUpdate {
    recipe: MotionCraftClipRecipe,
    sfx_placed_count: usize,
}

impl RenderedClipUpdate<'_> {
    /// Pose le MP4 sur la composition telle qu'elle est maintenant. Ce que l'humain a changé
    /// pendant le rendu est gardé, et la scène est alors marquée à recuire.
    fn apply_to(
        &self,
        store: &StudioStore,
        comp: &mut Composition,
    ) -> Result<AppliedClipUpdate, String> {
        let current = resolve_recipe_in_composition(comp, &self.req.project_id, &self.req.clip_id);
        let clip = comp
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == self.req.clip_id)
            .ok_or_else(|| {
                format!(
                    "Le clip {} a été supprimé pendant le rendu : rien n'a été modifié.",
                    self.req.clip_id
                )
            })?;
        let trim_us = clip.source_in_us - self.initial_clip.source_in_us;
        let retimed = trim_us != 0 || clip.duration_us != self.initial_clip.duration_us;
        clip.asset_id = self.asset.asset_id.clone();
        clip.source_in_us = trim_us.max(0);
        if self.explicit_duration_changed {
            clip.duration_us = (self.built.duration_sec * 1_000_000.0).round() as i64;
        }
        let clip_start_us = clip.start_us;
        comp.assets.push(self.asset.clone());

        let old_sfx = current
            .as_ref()
            .map(|recipe| recipe.linked_sfx_clip_ids.clone())
            .unwrap_or_default();
        let linked_sfx = if self.req.sync_sfx {
            comp.audio_clips
                .retain(|audio| !old_sfx.contains(&audio.clip_id));
            place_sfx_cues_on_composition(
                store,
                comp,
                &self.req.project_id,
                clip_start_us,
                &self.built.sfx_cues,
            )
        } else {
            old_sfx
        };
        let sfx_placed_count = linked_sfx.len();

        let mut recipe =
            recipe_from_render(self.render_req, self.built, self.output_mp4, linked_sfx);
        if trim_us < 0 {
            recipe.source_in_sec =
                (recipe.source_in_sec + trim_us as f64 / 1_000_000.0).max(0.0);
        }
        let edited = current.as_ref() != self.initial_recipe;
        if edited && let Some(current) = current {
            if self.req.override_policy == OverrideMergePolicy::ResetAll {
                recipe.component = current.component;
                recipe.params = current.params;
                recipe.scene_overrides = current.scene_overrides;
            } else {
                recipe.scene_overrides = merge_scene_overrides(
                    current.scene_overrides.as_ref(),
                    recipe.scene_overrides.as_ref(),
                    OverrideMergePolicy::PreserveHuman,
                );
            }
        }
        recipe.mp4_dirty = edited || retimed;
        comp.motion_craft_recipes
            .insert(self.req.clip_id.clone(), recipe.clone());
        Ok(AppliedClipUpdate {
            recipe,
            sfx_placed_count,
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionCraftPreviewHtmlRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub clip_id: String,
    #[serde(default)]
    pub component: Option<MotionCraftComponentId>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default)]
    pub params: Option<Value>,
    #[serde(default)]
    pub scene_overrides: Option<Value>,
    #[serde(default)]
    pub initial_time_sec: Option<f64>,
    #[serde(default)]
    pub interactive: Option<bool>,
    #[serde(default)]
    pub media_url_template: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionCraftSaveRecipeRequest {
    pub project_id: String,
    #[serde(default)]
    pub composition_id: Option<String>,
    pub clip_id: String,
    #[serde(default)]
    pub component: Option<MotionCraftComponentId>,
    #[serde(default)]
    pub duration_sec: Option<f64>,
    #[serde(default)]
    pub params: Option<Value>,
    #[serde(default)]
    pub scene_overrides: Option<Value>,
}

/// Le Studio envoie le temps du clip ; un clip coupé doit montrer le temps de sa scène.
fn shift_preview_clock(html: String, source_in_sec: f64) -> String {
    if source_in_sec <= 0.001 {
        return html;
    }
    let shim = format!(
        "<script>window.addEventListener('message', (evt) => {{\n\
          const d = evt.data;\n\
          if (!d || d.tcSceneTime || (d.type !== 'ls-seek' && d.type !== 'mc-seek')) return;\n\
          evt.stopImmediatePropagation();\n\
          const timeSec = Number(d.timeSec || 0) + {source_in_sec:.6};\n\
          window.dispatchEvent(new MessageEvent('message', {{ data: {{ ...d, timeSec, tcSceneTime: true }} }}));\n\
        }}, true);</script></head>"
    );
    html.replacen("</head>", &shim, 1)
}

pub fn build_motion_craft_preview_html(
    req: &MotionCraftPreviewHtmlRequest,
) -> Result<Value, String> {
    let store = StudioStore::open()?;
    let comp = read_target_composition(&store, &req.project_id, req.composition_id.as_deref())?;

    let vclip = comp
        .video_clips
        .iter()
        .find(|c| c.clip_id == req.clip_id)
        .ok_or_else(|| format!("Clip vidéo introuvable : {}", req.clip_id))?;
    let existing = resolve_recipe_in_composition(&comp, &req.project_id, &req.clip_id);
    // Présent seulement si le clip ne montre qu'une partie de la scène.
    let partial = existing
        .as_ref()
        .map(|recipe| scene_window(recipe, vclip.source_in_us, vclip.duration_us))
        .filter(|window| window.scene_duration_sec.is_some());

    let Some(component) = req.component.or_else(|| existing.as_ref().map(|r| r.component)) else {
        return Ok(json!({
            "ok": true,
            "found": false,
            "clipId": req.clip_id,
            "compositionId": comp.composition_id,
            "html": Value::Null,
        }));
    };
    let duration_sec = req
        .duration_sec
        .or(partial.map(|window| window.duration_sec))
        .or_else(|| existing.as_ref().map(|r| r.duration_sec))
        .unwrap_or((vclip.duration_us as f64 / 1_000_000.0).clamp(0.8, 20.0));
    let params = req
        .params
        .clone()
        .or_else(|| existing.as_ref().map(|r| r.params.clone()))
        .unwrap_or_else(|| json!({}));
    let scene_overrides = req
        .scene_overrides
        .clone()
        .or_else(|| existing.as_ref().and_then(|r| r.scene_overrides.clone()));
    let width = existing.as_ref().map(|r| r.width).unwrap_or(comp.width.max(320));
    let height = existing.as_ref().map(|r| r.height).unwrap_or(comp.height.max(320));
    let channel_id = existing.as_ref().and_then(|r| r.channel_id.clone());
    let design_tokens_override = existing.as_ref().and_then(|r| r.design_tokens_override.clone());
    let tokens = resolve_design_tokens(channel_id.as_deref(), design_tokens_override.as_ref())?;

    let synthetic_req = MotionCraftRenderRequest {
        component,
        duration_sec,
        fps: 30,
        aspect_ratio: Some(if width >= height { "16:9" } else { "9:16" }.to_owned()),
        width: Some(width),
        height: Some(height),
        channel_id,
        project_id: Some(req.project_id.clone()),
        composition_id: Some(comp.composition_id.clone()),
        track_id: Some(vclip.track_id.clone()),
        start_us: Some(vclip.start_us),
        insert_on_timeline: false,
        auto_place_sfx: false,
        force_rerender: false,
        output_path: None,
        params: params.clone(),
        scene_overrides: scene_overrides.clone(),
        design_tokens_override,
        source_in_sec: partial.map(|window| window.source_in_sec),
        scene_duration_sec: partial.and_then(|window| window.scene_duration_sec),
        from_studio_ui: false,
    };

    let built_for_hash = build_motion_craft_scene_with_mode(&synthetic_req, &tokens, false)?;
    let mp4_dirty = existing
        .as_ref()
        .is_some_and(|r| !r.cache_key.is_empty() && r.cache_key != built_for_hash.cache_key);
    let (normalized_params, _cues, mut hashes) = build_sfx_cues(
        &synthetic_req,
        false,
        req.media_url_template.as_deref(),
        &tokens,
    )?;
    let normalized_overrides = enrich_scene_overrides_media(
        scene_overrides.as_ref(),
        Some(&req.project_id),
        false,
        req.media_url_template.as_deref(),
        &mut hashes,
    )?;
    let full_scene_duration_sec = built_for_hash.scene_duration_sec.unwrap_or(duration_sec);
    let html = render_motion_craft_html(
        component,
        width,
        height,
        full_scene_duration_sec,
        &tokens,
        &normalized_params,
        &normalized_overrides,
        req.interactive.unwrap_or(true),
        built_for_hash.source_in_sec + req.initial_time_sec.unwrap_or(0.0),
    )?;
    let html = shift_preview_clock(html, built_for_hash.source_in_sec);

    Ok(json!({
        "ok": true,
        "found": true,
        "mp4Dirty": mp4_dirty,
        "clipId": req.clip_id,
        "compositionId": comp.composition_id,
        "clipStartUs": vclip.start_us,
        "clipDurationUs": vclip.duration_us,
        "component": component,
        "durationSec": duration_sec,
        "sourceInSec": built_for_hash.source_in_sec,
        "sceneDurationSec": full_scene_duration_sec,
        "width": width,
        "height": height,
        "params": params,
        "sceneOverrides": normalized_overrides,
        "linkedSfxClipIds": existing.as_ref().map(|r| &r.linked_sfx_clip_ids),
        "html": html,
    }))
}

/// Enregistre la recette dans la composition, qui prend une nouvelle révision (Lot LS4-B).
/// Le fichier compagnon n'est jamais réécrit ici : une chronologie dupliquée partage le même MP4.
pub fn save_motion_craft_clip_recipe_only(
    req: &MotionCraftSaveRecipeRequest,
) -> Result<Value, String> {
    let mut store = StudioStore::open()?;
    let mut comp = load_target_composition(&store, &req.project_id, req.composition_id.as_deref())?;
    let mut retries = 0;
    let (saved, updated) = loop {
        let updated = embed_saved_recipe(&mut comp, req)?;
        match store.save_composition(&comp) {
            Ok(saved) => break (saved, updated),
            Err(err) => {
                // Une autre écriture a pu passer entre la lecture et l'enregistrement : on repart d'elle.
                let latest = load_target_composition(&store, &req.project_id, req.composition_id.as_deref())?;
                if retries >= 3 || latest.revision == comp.revision {
                    return Err(err);
                }
                retries += 1;
                comp = latest;
            }
        }
    };

    if let Ok(rec_store) = MotionCraftRecipeStore::open() {
        let _ = rec_store.upsert(
            &req.project_id,
            &saved.composition_id,
            &req.clip_id,
            &updated,
        );
    }

    Ok(json!({
        "ok": true,
        "saved": true,
        "mp4Dirty": true,
        "clipId": req.clip_id,
        "compositionId": saved.composition_id,
        "revision": saved.revision,
        "recipe": updated,
        "composition": saved,
    }))
}

/// Composition visée, ou la chronologie principale du projet, avec tous les médias du projet.
pub(super) fn load_target_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Composition, String> {
    let mut compositions = store.list_compositions(project_id)?.into_iter();
    match composition_id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => compositions
            .find(|composition| composition.composition_id == id)
            .ok_or_else(|| format!("Composition introuvable : {id}")),
        None => compositions
            .next()
            .ok_or_else(|| format!("Aucune composition trouvée pour {project_id}")),
    }
}

/// Même cible, pour une simple lecture : une seule ligne lue quand l'identifiant est connu.
fn read_target_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Composition, String> {
    match composition_id.map(str::trim).filter(|id| !id.is_empty()) {
        Some(id) => store
            .get_composition(project_id, id)?
            .ok_or_else(|| format!("Composition introuvable : {id}")),
        None => load_target_composition(store, project_id, None),
    }
}

fn embed_saved_recipe(
    comp: &mut Composition,
    req: &MotionCraftSaveRecipeRequest,
) -> Result<MotionCraftClipRecipe, String> {
    let vclip = comp
        .video_clips
        .iter()
        .find(|c| c.clip_id == req.clip_id)
        .ok_or_else(|| format!("Clip vidéo introuvable : {}", req.clip_id))?;
    let clip_dur_sec = (vclip.duration_us as f64 / 1_000_000.0).clamp(0.8, 20.0);
    let mut updated = match resolve_recipe_in_composition(comp, &req.project_id, &req.clip_id) {
        Some(existing) => existing,
        None => MotionCraftClipRecipe {
            component: req.component.ok_or_else(|| {
                "component requis pour sauvegarder la recette Motion Craft.".to_owned()
            })?,
            duration_sec: clip_dur_sec,
            fps: 30,
            aspect_ratio: if comp.width >= comp.height {
                "16:9"
            } else {
                "9:16"
            }
            .to_owned(),
            width: comp.width.max(320),
            height: comp.height.max(320),
            channel_id: None,
            params: json!({}),
            scene_overrides: None,
            design_tokens_override: None,
            linked_sfx_clip_ids: Vec::new(),
            output_mp4_path: comp
                .assets
                .iter()
                .find(|a| a.asset_id == vclip.asset_id)
                .map(|a| a.path.clone())
                .unwrap_or_default(),
            cache_key: String::new(),
            updated_at_ms: 0,
            source_in_sec: 0.0,
            scene_duration_sec: None,
            mp4_dirty: true,
        },
    };
    // La durée enregistrée est celle du clip : on fige d'abord celle de sa scène si le clip est coupé.
    updated.scene_duration_sec =
        scene_window(&updated, vclip.source_in_us, vclip.duration_us).scene_duration_sec;
    if let Some(component) = req.component {
        updated.component = component;
    }
    if let Some(duration_sec) = req.duration_sec {
        updated.duration_sec = duration_sec;
    }
    if let Some(params) = &req.params {
        updated.params = params.clone();
    }
    if let Some(scene_overrides) = &req.scene_overrides {
        updated.scene_overrides = Some(scene_overrides.clone());
    }
    updated.mp4_dirty = true;
    updated.updated_at_ms = now_ms();
    comp.motion_craft_recipes
        .insert(req.clip_id.clone(), updated.clone());
    Ok(updated)
}

/// Contrôle léger, sans navigateur : drapeau levé, recette jamais cuite, fenêtre modifiée
/// (coupe / étirement trim-right), ou MP4 absent ou vide.
fn live_scene_mp4_is_stale(
    comp: &Composition,
    clip: &super::composition::VideoClip,
    recipe: &MotionCraftClipRecipe,
) -> bool {
    recipe.mp4_dirty
        || recipe.cache_key.is_empty()
        || clip.source_in_us != 0
        || ((clip.duration_us as f64 / 1_000_000.0) - recipe.duration_sec).abs() >= 0.05
        || !comp
            .assets
            .iter()
            .find(|asset| asset.asset_id == clip.asset_id)
            .and_then(|asset| std::fs::metadata(&asset.path).ok())
            .is_some_and(|file| file.is_file() && file.len() > 0)
}

/// Liste tous les clips LiveScene d'une composition (pour rendu live permanent 60 fps dans UI v2,
/// même lorsqu'aucun clip n'est sélectionné ou pendant la lecture).
pub fn list_composition_live_scenes(
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Value, String> {
    let store = StudioStore::open()?;
    let comp = read_target_composition(&store, project_id, composition_id)?;

    let mut scenes = Vec::new();
    for vclip in &comp.video_clips {
        if let Some(rec) = resolve_recipe_in_composition(&comp, project_id, &vclip.clip_id) {
            scenes.push(json!({
                "clipId": vclip.clip_id,
                "trackId": vclip.track_id,
                "startUs": vclip.start_us,
                "durationUs": vclip.duration_us,
                "component": rec.component,
                "linkedSfxClipIds": rec.linked_sfx_clip_ids,
                "updatedAtMs": rec.updated_at_ms,
                "mp4Dirty": live_scene_mp4_is_stale(&comp, vclip, &rec),
            }));
        }
    }

    Ok(json!({
        "ok": true,
        "projectId": project_id,
        "compositionId": comp.composition_id,
        "scenes": scenes,
    }))
}

/// Avancement d'une cuisson, émis avant chaque scène.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSceneBakeProgress {
    pub index: usize,
    pub total: usize,
    pub clip_id: String,
    pub component: String,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSceneBakeSummary {
    pub baked_clip_ids: Vec<String>,
    pub warnings: Vec<Value>,
    pub cancelled: bool,
}

/// Scène dont le MP4 manque ou ne correspond plus à la recette.
struct DirtyLiveScene {
    render_req: MotionCraftRenderRequest,
    built: BuiltMotionCraftScene,
    linked_sfx_clip_ids: Vec<String>,
}

/// Scène cuite, pas encore enregistrée dans la composition.
struct BakedLiveScene {
    clip_id: String,
    asset: super::composition::CompositionAsset,
    recipe: MotionCraftClipRecipe,
    output_mp4: PathBuf,
}

impl BakedLiveScene {
    fn apply_to(&self, comp: &mut Composition) {
        let Some(clip) = comp
            .video_clips
            .iter_mut()
            .find(|clip| clip.clip_id == self.clip_id)
        else {
            return;
        };
        clip.asset_id = self.asset.asset_id.clone();
        // Le MP4 cuit commence déjà au bon instant de la scène.
        clip.source_in_us = 0;
        comp.assets.push(self.asset.clone());
        let mut recipe = self.recipe.clone();
        recipe.mp4_dirty = false;
        comp.motion_craft_recipes
            .insert(self.clip_id.clone(), recipe);
    }
}

/// Chartes déjà lues, par chaîne : chaque lecture ouvre plusieurs connexions à la base.
type DesignTokensCache = HashMap<Option<String>, DesignTokens>;

/// `None` si le clip n'est pas une LiveScene ou si son MP4 est à jour.
fn prepare_dirty_live_scene(
    project_id: &str,
    comp: &Composition,
    clip: &VideoClip,
    channel_tokens: &mut DesignTokensCache,
) -> Result<Option<DirtyLiveScene>, String> {
    let Some(existing) = resolve_recipe_in_composition(comp, project_id, &clip.clip_id) else {
        return Ok(None);
    };
    // Chaque moitié d'un clip coupé joue son vrai segment de la scène.
    let SceneWindow {
        source_in_sec,
        duration_sec,
        scene_duration_sec,
    } = scene_window(&existing, clip.source_in_us, clip.duration_us);
    let render_req = MotionCraftRenderRequest {
        component: existing.component,
        duration_sec,
        fps: existing.fps,
        aspect_ratio: Some(existing.aspect_ratio),
        width: Some(existing.width),
        height: Some(existing.height),
        channel_id: existing.channel_id,
        project_id: Some(project_id.to_owned()),
        composition_id: Some(comp.composition_id.clone()),
        track_id: Some(clip.track_id.clone()),
        start_us: Some(clip.start_us),
        insert_on_timeline: false,
        auto_place_sfx: false,
        force_rerender: false,
        output_path: None,
        params: existing.params,
        scene_overrides: existing.scene_overrides,
        design_tokens_override: existing.design_tokens_override,
        source_in_sec: Some(source_in_sec),
        scene_duration_sec,
        from_studio_ui: false,
    };
    let tokens = match channel_tokens.get(&render_req.channel_id) {
        Some(tokens) if render_req.design_tokens_override.is_none() => tokens.clone(),
        _ => {
            let tokens = resolve_design_tokens(
                render_req.channel_id.as_deref(),
                render_req.design_tokens_override.as_ref(),
            )?;
            if render_req.design_tokens_override.is_none() {
                channel_tokens.insert(render_req.channel_id.clone(), tokens.clone());
            }
            tokens
        }
    };
    let built = build_motion_craft_scene_with_mode(&render_req, &tokens, true)?;
    let asset_present = comp
        .assets
        .iter()
        .find(|asset| asset.asset_id == clip.asset_id)
        .is_some_and(|asset| Path::new(&asset.path).is_file());
    if asset_present && existing.cache_key == built.cache_key {
        return Ok(None);
    }
    Ok(Some(DirtyLiveScene {
        render_req,
        built,
        linked_sfx_clip_ids: existing.linked_sfx_clip_ids,
    }))
}

/// Clips LiveScene actifs à recuire (MP4 absent ou recette modifiée), sans rien écrire.
pub fn find_dirty_live_scene_clip_ids(
    project_id: &str,
    comp: &Composition,
    window_us: Option<(i64, i64)>,
) -> Result<Vec<String>, String> {
    let mut dirty = Vec::new();
    let mut channel_tokens = DesignTokensCache::new();
    for clip in &comp.video_clips {
        let outside = window_us.is_some_and(|(start, end)| {
            clip.start_us + clip.duration_us <= start || clip.start_us >= end
        });
        if outside || comp.disabled_clip_ids.contains(&clip.clip_id) {
            continue;
        }
        if prepare_dirty_live_scene(project_id, comp, clip, &mut channel_tokens)?.is_some() {
            dirty.push(clip.clip_id.clone());
        }
    }
    Ok(dirty)
}

/// Enregistre les scènes cuites. Si la composition a changé entre-temps, repart de la dernière
/// version et n'y pose que les scènes dont la recette est restée la même.
fn save_baked_live_scenes(
    store: &mut StudioStore,
    project_id: &str,
    comp: &mut Composition,
    baked: &mut Vec<BakedLiveScene>,
    warnings: &mut Vec<Value>,
) -> Result<(), String> {
    for scene in baked.iter() {
        scene.apply_to(comp);
    }
    let mut retries = 0;
    while !baked.is_empty() {
        comp.validate()?;
        let error = match store.save_composition(comp) {
            Ok(saved) => {
                *comp = saved;
                break;
            }
            Err(error) => error,
        };
        let latest = store
            .list_compositions(project_id)?
            .into_iter()
            .find(|candidate| candidate.composition_id == comp.composition_id);
        let Some(mut latest) = latest else {
            return Err(error);
        };
        if retries >= LIVE_BAKE_SAVE_RETRIES || latest.revision == comp.revision {
            return Err(error);
        }
        retries += 1;
        let mut kept = Vec::new();
        let mut channel_tokens = DesignTokensCache::new();
        for scene in std::mem::take(baked) {
            let clip = latest
                .video_clips
                .iter()
                .find(|clip| clip.clip_id == scene.clip_id);
            let current = match clip {
                Some(clip) => {
                    prepare_dirty_live_scene(project_id, &latest, clip, &mut channel_tokens)?
                }
                None => None,
            };
            // Clip supprimé, ou déjà recuit par une autre cuisson : rien à poser.
            let Some(current) = current else {
                continue;
            };
            if current.built.cache_key == scene.recipe.cache_key {
                scene.apply_to(&mut latest);
                kept.push(scene);
            } else {
                warnings.push(json!({
                    "clipId": scene.clip_id,
                    "component": scene.recipe.component.as_str(),
                    "warnings": [{
                        "code": "MODIFIED_DURING_BAKE",
                        "message": "Scène modifiée pendant la cuisson : son MP4 n'est pas à jour, relancer l'export.",
                    }],
                }));
            }
        }
        *baked = kept;
        *comp = latest;
    }

    // Miroirs écrits après coup : avant, un échec d'enregistrement ferait passer le clip pour cuit.
    let recipe_store = MotionCraftRecipeStore::open().ok();
    for scene in baked.iter() {
        let _ = write_companion_recipe(&scene.output_mp4, &scene.recipe);
        if let Some(recipe_store) = &recipe_store {
            let _ = recipe_store.upsert(
                project_id,
                &comp.composition_id,
                &scene.clip_id,
                &scene.recipe,
            );
        }
    }
    Ok(())
}

/// Recuit tout clip LiveScene modifié avant un aperçu ou un export (Lots LS1 et LS4-C), avec
/// avancement scène par scène et annulation. Les scènes finies avant l'annulation sont gardées.
pub fn ensure_dirty_live_scenes_baked_with_progress<F>(
    store: &mut StudioStore,
    project_id: &str,
    comp: &mut Composition,
    window_us: Option<(i64, i64)>,
    cancel_flag: Option<&AtomicBool>,
    mut on_progress: F,
) -> Result<LiveSceneBakeSummary, String>
where
    F: FnMut(LiveSceneBakeProgress),
{
    let dirty = find_dirty_live_scene_clip_ids(project_id, comp, window_us)?;
    let total = dirty.len();
    let mut summary = LiveSceneBakeSummary::default();
    let mut baked = Vec::new();
    let mut channel_tokens = DesignTokensCache::new();
    for (index, clip_id) in dirty.into_iter().enumerate() {
        if is_cancelled(cancel_flag) {
            summary.cancelled = true;
            break;
        }
        let Some(clip) = comp.video_clips.iter().find(|clip| clip.clip_id == clip_id) else {
            continue;
        };
        let Some(scene) = prepare_dirty_live_scene(project_id, comp, clip, &mut channel_tokens)?
        else {
            continue;
        };
        let component = scene.render_req.component.as_str().to_owned();
        on_progress(LiveSceneBakeProgress {
            index: index + 1,
            total,
            clip_id: clip_id.clone(),
            component: component.clone(),
        });

        let output_mp4 = resolve_output_mp4_path(&scene.render_req, &scene.built.cache_key)?;
        let rendered =
            execute_headless_render_cancellable(&scene.built, &output_mp4, false, cancel_flag);
        let (_, render_report) = match rendered {
            Ok(rendered) => rendered,
            Err(_) if is_cancelled(cancel_flag) => {
                summary.cancelled = true;
                break;
            }
            Err(error) => return Err(error),
        };
        if let Some(warnings) = render_report["audit"]["warnings"]
            .as_array()
            .filter(|warnings| !warnings.is_empty())
        {
            summary.warnings.push(json!({
                "clipId": clip_id,
                "component": component,
                "warnings": warnings,
            }));
        }
        let asset = import_composition_asset_with_id_from_store(
            store,
            project_id,
            &comp.composition_id,
            &output_mp4,
            CompositionAssetKind::Video,
            &uuid::Uuid::new_v4().to_string(),
        )?;
        baked.push(BakedLiveScene {
            clip_id,
            asset,
            recipe: recipe_from_render(
                &scene.render_req,
                &scene.built,
                &output_mp4,
                scene.linked_sfx_clip_ids,
            ),
            output_mp4,
        });
    }

    save_baked_live_scenes(store, project_id, comp, &mut baked, &mut summary.warnings)?;
    summary.baked_clip_ids = baked.into_iter().map(|scene| scene.clip_id).collect();
    Ok(summary)
}

/// Même cuisson, sans avancement ni annulation.
pub fn ensure_dirty_live_scenes_baked_for_composition(
    store: &mut StudioStore,
    project_id: &str,
    comp: &mut Composition,
    window_us: Option<(i64, i64)>,
) -> Result<Vec<String>, String> {
    ensure_dirty_live_scenes_baked_with_progress(store, project_id, comp, window_us, None, |_| {})
        .map(|summary| summary.baked_clip_ids)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_nine_components_including_custom_html_build_with_live_runtime_and_overrides_hash() {
        let tokens = DesignTokens::default();
        assert!(!tokens.allow_neon_glow);

        let tmp = std::env::temp_dir().join(format!("tc_ls1_meta_{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&tmp).unwrap();
        let custom_svg = tmp.join("custom_make.svg");
        fs::write(
            &custom_svg,
            r##"<?xml version="1.0" encoding="UTF-8"?><svg viewBox="0 0 24 24"><rect width="24" height="24" fill="#7C3AED"/></svg>"##,
        )
        .unwrap();
        let bg_img = tmp.join("dev_broll.png");
        fs::write(&bg_img, b"PNG_BG").unwrap();
        let avatar_img = tmp.join("kore_avatar.png");
        fs::write(&avatar_img, b"PNG_AVATAR").unwrap();
        let img_path = tmp.join("make_pricing.png");
        fs::write(&img_path, b"PNG_DUMMY").unwrap();
        let meta_path = tmp.join("make_pricing.meta.json");
        fs::write(
            &meta_path,
            r#"{"label":"Make · 10 000 crédits","capturedDate":"22.12.2026","targetRectPx":{"x":412,"y":310,"w":190,"h":68}}"#,
        )
        .unwrap();

        let cases = [
            (
                MotionCraftComponentId::KineticStatHero,
                json!({
                    "eyebrow": "BENCHLAB",
                    "targetValue": 10000,
                    "unitLabel": "UNITÉS / MOIS",
                    "sourceDate": "22.12.2026",
                    "brands": [{ "name": "Zapier" }, { "name": "Make" }, { "name": "n8n" }]
                }),
            ),
            (
                MotionCraftComponentId::ProportionalBarDuel,
                json!({
                    "title": "Coût affiché à 10 000 unités",
                    "sourceTag": "AFFICHÉ · 22.12.2026",
                    "items": [
                        { "name": "Zapier", "value": 129, "displayValue": "129 $", "revealAtSec": 0.4 },
                        { "name": "n8n", "value": 50, "displayValue": "50 €", "revealAtSec": 1.4 },
                        { "name": "Make", "value": 16, "displayValue": "16 $", "revealAtSec": 2.4 }
                    ]
                }),
            ),
            (
                MotionCraftComponentId::WorkflowPipelineFlow,
                json!({
                    "title": "Un même workflow de 5 étapes",
                    "nodes": [
                        { "label": "Webhook" }, { "label": "Filtre" }, { "label": "LLM" }, { "label": "CRM" }, { "label": "Slack" }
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
                    "slides": [{
                        "imagePath": img_path.to_string_lossy().to_string(),
                        "highlightStyle": "hand_drawn",
                        "handNote": "×5 par run !"
                    }]
                }),
            ),
            (
                MotionCraftComponentId::CleanTypoPunch,
                json!({
                    "kicker": "LE PIÈGE",
                    "lines": ["Même prix affiché.", "Pas le même compteur."],
                    "accentWord": "compteur",
                    "backdrop": { "mediaPath": bg_img.to_string_lossy().to_string(), "dimOpacity": 0.72, "blurPx": 5, "kenBurns": true },
                    "speakerOverlay": { "enabled": true, "name": "Fenrir", "role": "Co-hôte BenchLab", "avatarPath": avatar_img.to_string_lossy().to_string(), "position": "bottom_left", "showWaveform": true }
                }),
            ),
            (
                MotionCraftComponentId::StackedUiCards,
                json!({
                    "eyebrow": "3 MODÈLES",
                    "title": "Chaque plateforme compte autrement",
                    "cards": [
                        { "name": "Make", "title": "Facturé par opération", "badge": "CRÉDITS", "metric": "16 $", "detail": "1 opération = 1 crédit", "logoPath": custom_svg.to_string_lossy().to_string() },
                        { "name": "Zapier", "title": "Facturé par action", "badge": "TÂCHES", "metric": "129 $", "detail": "Facturé à chaque action réussie" },
                        { "name": "n8n", "title": "Facturé par workflow", "badge": "EXÉCUTIONS", "metric": "50 €", "detail": "1 exécution = tout le workflow" }
                    ]
                }),
            ),
            (
                MotionCraftComponentId::SplitVerdictMatrix,
                json!({
                    "title": "Verdict à 5 étapes par run",
                    "columns": [{ "name": "n8n" }, { "name": "Make" }, { "name": "Zapier" }],
                    "rows": [
                        { "feature": "Auto-hébergeable", "cells": [{ "status": "yes" }, { "status": "no" }, { "status": "no" }] },
                        { "feature": "1 run = 1 unité", "cells": [{ "status": "yes" }, { "status": "no", "text": "5 crédits" }, { "status": "no", "text": "5 tâches" }] }
                    ]
                }),
            ),
            (
                MotionCraftComponentId::ChapterCardClean,
                json!({
                    "chapterLabel": "CHAPITRE",
                    "chapterNumber": "02",
                    "title": "Le vrai coût à 10 000 runs",
                    "subtitle": "Simulation sur 3 workflows réels",
                    "logoSlug": "n8n"
                }),
            ),
            (
                MotionCraftComponentId::CustomHtml,
                json!({
                    "html": "<div data-tc-id='hero_card' data-tc-label='Carte Libre' data-tc-start='0.2' data-tc-duration='3.5'>HyperFrames Natif</div>",
                    "css": "[data-tc-id='hero_card'] { font-size: 64px; font-weight: 900; }",
                    "script": "gsap.from('[data-tc-id=\"hero_card\"]', { y: 40, opacity: 0, duration: 0.6 });"
                }),
            ),
        ];

        for (comp_id, params) in cases {
            let mut req = MotionCraftRenderRequest {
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
                scene_overrides: None,
                design_tokens_override: None,
                source_in_sec: None,
                scene_duration_sec: None,
                from_studio_ui: false,
            };
            let built1 = build_motion_craft_scene(&req, &tokens).expect("build scene 1");
            let built2 = build_motion_craft_scene(&req, &tokens).expect("build scene 2");
            assert_eq!(built1.cache_key, built2.cache_key);
            assert!(built1.html.contains("window.__tcSeek"));
            assert!(built1.html.contains("tc-live-scene"));
            assert!(!built1.sfx_cues.is_empty());

            if comp_id == MotionCraftComponentId::CustomHtml {
                assert!(built1.html.contains("HyperFrames Natif"));
                assert!(built1.html.contains("gsap"));
                assert!(!built1.html.contains("mc-three-src"));
                req.scene_overrides = Some(json!({
                    "elements": { "hero_card": { "dx": 50, "rotationDeg": 4.0 } },
                    "added": []
                }));
                let built3 = build_motion_craft_scene(&req, &tokens).expect("build scene with overrides");
                assert_ne!(built1.cache_key, built3.cache_key);
            }
        }

        let catalog = motion_craft_catalog_json();
        assert_eq!(catalog["components"].as_array().unwrap().len(), 9);
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn custom_html_three_js_injection_is_strictly_opt_in() {
        let tokens = DesignTokens::default();
        let make_req = |use_three: bool| -> MotionCraftRenderRequest {
            serde_json::from_value(json!({
                "component": "custom_html",
                "durationSec": 2.0,
                "params": {
                    "html": "<div data-tc-id='label'>3D</div>",
                    "useThree": use_three
                }
            }))
            .unwrap()
        };
        let without_three = build_motion_craft_scene(&make_req(false), &tokens).unwrap();
        let with_three = build_motion_craft_scene(&make_req(true), &tokens).unwrap();
        assert!(!without_three.html.contains("mc-three-core-src"));
        assert!(!without_three.html.contains("mc-three-src"));
        assert!(with_three.html.contains("mc-three-core-src"));
        assert!(with_three.html.contains("mc-three-src"));
        assert!(with_three.html.contains("replaceAll('\"./three.core.min.js\"', JSON.stringify(coreUrl))"));
        assert!(with_three.html.contains("URL.revokeObjectURL(moduleUrl)"));
        assert!(with_three.html.contains("URL.revokeObjectURL(coreUrl)"));
        assert!(with_three.html.contains("tc-three-ready"));
        assert_ne!(without_three.cache_key, with_three.cache_key);
    }

    #[test]
    fn has_human_scene_overrides_distinguishes_empty_and_edited_scenes() {
        let empty = json!({ "elements": {}, "added": [] });
        let moved = json!({ "elements": { "title": { "dy": -70 } }, "added": [] });
        let added = json!({ "elements": {}, "added": [{ "id": "a1", "kind": "text" }] });

        assert!(!has_human_scene_overrides(None));
        assert!(!has_human_scene_overrides(Some(&json!({}))));
        assert!(!has_human_scene_overrides(Some(&empty)));
        assert!(!has_human_scene_overrides(Some(
            &json!({ "elements": { "title": {} }, "added": [] })
        )));
        assert!(has_human_scene_overrides(Some(&moved)));
        assert!(has_human_scene_overrides(Some(&added)));

        let tokens = DesignTokens::default();
        for (scene_overrides, expected) in [
            (None, false),
            (Some(json!({})), false),
            (Some(empty), false),
            (Some(moved), true),
            (Some(added), true),
        ] {
            let req: MotionCraftRenderRequest = serde_json::from_value(json!({
                "component": "clean_typo_punch",
                "durationSec": 2.0,
                "params": { "lines": ["Première ligne", "Deuxième ligne"] },
                "sceneOverrides": scene_overrides,
            }))
            .expect("requête clean_typo_punch");
            let built = build_motion_craft_scene(&req, &tokens).expect("build scene");
            assert_eq!(
                built.has_human_overrides, expected,
                "sceneOverrides = {:?}",
                req.scene_overrides
            );
        }
    }

    #[test]
    fn source_in_sec_changes_cache_key_for_split_half() {
        let tokens = DesignTokens::default();
        let build = |source_in_sec: Option<f64>, scene_duration_sec: Option<f64>| {
            let req: MotionCraftRenderRequest = serde_json::from_value(json!({
                "component": "kinetic_stat_hero", "durationSec": 2.0,
                "params": { "targetValue": 10000 },
                "sourceInSec": source_in_sec, "sceneDurationSec": scene_duration_sec
            }))
            .unwrap();
            build_motion_craft_scene(&req, &tokens).unwrap()
        };
        let whole = build(None, None);
        let first_half = build(Some(0.0), Some(4.0));
        let second_half = build(Some(2.0), Some(4.0));

        assert_eq!(whole.cache_key, build(Some(0.0), None).cache_key);
        assert_eq!(whole.cache_key, build(Some(0.0), Some(2.0)).cache_key);
        assert_ne!(whole.cache_key, build(Some(2.0), None).cache_key);
        assert_ne!(whole.cache_key, first_half.cache_key);
        assert_ne!(first_half.cache_key, second_half.cache_key);

        // La scène garde sa durée de 4 s ; seule la fenêtre cuite change.
        assert!(whole.html.contains(r#""durationSec":2.0"#));
        assert!(second_half.html.contains(r#""durationSec":4.0"#));
        assert_eq!(
            (second_half.duration_sec, second_half.source_in_sec),
            (2.0, 2.0)
        );
        // Le bruitage d'ouverture (0 s) appartient à la première moitié seulement.
        assert!(first_half.sfx_cues.iter().any(|cue| cue.offset_ms == 0));
        assert!(second_half.sfx_cues.is_empty());

        assert_eq!(
            shift_preview_clock("<head></head>".to_owned(), 0.0),
            "<head></head>"
        );
        assert!(shift_preview_clock("<head></head>".to_owned(), 2.0).contains("+ 2.000000"));
    }

    #[test]
    fn cancelled_bake_kills_the_child_process_without_waiting_for_it() {
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let trigger = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(400));
            trigger.store(true, Ordering::Relaxed);
        });
        let started = std::time::Instant::now();
        let result = run_cancellable(
            crate::system_command::background_command("ping").args(["-n", "30", "127.0.0.1"]),
            Some(&cancel),
        );
        assert_eq!(result.unwrap_err(), LIVE_BAKE_CANCELLED);
        assert!(started.elapsed() < Duration::from_secs(10));

        // Déjà annulé : aucun rendu lancé, aucun fichier créé.
        let dir = std::env::temp_dir().join(format!("tc_ls4c_{}", uuid::Uuid::new_v4().simple()));
        let req: MotionCraftRenderRequest = serde_json::from_value(json!({
            "component": "clean_typo_punch", "durationSec": 1.0, "params": { "lines": ["A"] }
        }))
        .unwrap();
        let built = build_motion_craft_scene(&req, &DesignTokens::default()).unwrap();
        let output = dir.join("scene.mp4");
        let result = execute_headless_render_cancellable(&built, &output, false, Some(&cancel));
        assert_eq!(result.unwrap_err(), LIVE_BAKE_CANCELLED);
        assert!(!dir.exists());
    }

    #[test]
    fn baked_scenes_merge_into_a_composition_edited_during_the_bake() {
        let dir = std::env::temp_dir().join(format!("tc_ls4c_{}", uuid::Uuid::new_v4().simple()));
        let desktop_root = dir.join("app").join("desktop");
        fs::create_dir_all(&desktop_root).unwrap();
        let mut store = StudioStore::from_root(&desktop_root).unwrap();
        let project = crate::storage::ProjectRegistryProjection {
            folder_id: "00000001".to_owned(),
            project_id: format!("projet-{}", uuid::Uuid::new_v4()),
            title: "Cuisson".to_owned(),
            draft_id: None,
            archived: false,
            link_status: Default::default(),
            observed_capcut_title: None,
            link_issue: None,
        };
        store
            .database
            .ensure_local_quiz_test_project_registry(&project, &"0".repeat(64))
            .unwrap();
        let mp4 = dir.join("scene.mp4");
        let made = crate::system_command::background_command(local_ffmpeg_exe())
            .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
            .arg("color=c=0x00D040:s=160x90:d=2:r=10")
            .args(["-c:v", "libopenh264", "-pix_fmt", "yuv420p"])
            .arg(&mp4)
            .output()
            .unwrap();
        assert!(
            made.status.success(),
            "{}",
            String::from_utf8_lossy(&made.stderr)
        );

        let mut comp = Composition::blank(&project.project_id, "Cuisson");
        let import = |comp: &Composition| {
            import_composition_asset_with_id_from_store(
                &store,
                &project.project_id,
                &comp.composition_id,
                &mp4,
                CompositionAssetKind::Video,
                &uuid::Uuid::new_v4().to_string(),
            )
            .unwrap()
        };
        let old_asset = import(&comp);
        let new_assets = [import(&comp), import(&comp)];
        for (index, clip_id) in ["a", "b"].into_iter().enumerate() {
            comp.video_clips.push(VideoClip {
                clip_id: clip_id.to_owned(),
                asset_id: old_asset.asset_id.clone(),
                track_id: comp.tracks[0].track_id.clone(),
                start_us: index as i64 * 2_000_000,
                duration_us: 2_000_000,
                source_in_us: 0,
            });
            let recipe = serde_json::from_value(json!({
                "component": "clean_typo_punch", "durationSec": 2.0, "fps": 30,
                "aspectRatio": "16:9", "width": 1920, "height": 1080,
                "params": { "lines": [clip_id] }, "cacheKey": "ancienne"
            }))
            .unwrap();
            comp.motion_craft_recipes.insert(clip_id.to_owned(), recipe);
        }
        comp.assets.push(old_asset.clone());
        let mut comp = store.save_composition(&comp).unwrap();
        let pid = project.project_id.as_str();
        assert_eq!(
            find_dirty_live_scene_clip_ids(pid, &comp, None).unwrap(),
            ["a", "b"]
        );

        let mut baked: Vec<BakedLiveScene> = comp
            .video_clips
            .iter()
            .zip(&new_assets)
            .map(|(clip, asset)| {
                let scene =
                    prepare_dirty_live_scene(pid, &comp, clip, &mut DesignTokensCache::new())
                        .unwrap()
                        .unwrap();
                BakedLiveScene {
                    clip_id: clip.clip_id.clone(),
                    asset: asset.clone(),
                    recipe: recipe_from_render(&scene.render_req, &scene.built, &mp4, Vec::new()),
                    output_mp4: dir.join(format!("{}.mp4", clip.clip_id)),
                }
            })
            .collect();

        // Pendant la cuisson, quelqu'un renomme le montage et retouche la scène « b ».
        let mut edited = comp.clone();
        edited.name = "Renommé".to_owned();
        edited.motion_craft_recipes.get_mut("b").unwrap().params = json!({ "lines": ["neuf"] });
        store.save_composition(&edited).unwrap();

        let mut warnings = Vec::new();
        save_baked_live_scenes(&mut store, pid, &mut comp, &mut baked, &mut warnings).unwrap();

        let stored = store.list_compositions(pid).unwrap().remove(0);
        assert_eq!(stored.name, "Renommé");
        assert_eq!(stored.video_clips[0].asset_id, new_assets[0].asset_id);
        assert_eq!(stored.video_clips[1].asset_id, old_asset.asset_id);
        assert_eq!(
            stored.motion_craft_recipes["b"].params,
            json!({ "lines": ["neuf"] })
        );
        assert_eq!(baked.len(), 1);
        assert_eq!(warnings[0]["clipId"], "b");
        assert_eq!(
            find_dirty_live_scene_clip_ids(pid, &stored, None).unwrap(),
            ["b"]
        );
        drop(store);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_live_scene_is_stale_until_its_mp4_really_exists() {
        let dir = std::env::temp_dir().join(format!("tc-ls-stale-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("scene.mp4");
        let mut comp: Composition = Composition::blank("projet", "Scènes");
        let mut clip: super::super::composition::VideoClip = serde_json::from_value(json!({
            "clip_id": "scene", "asset_id": "scene", "track_id": comp.tracks[0].track_id,
            "start_us": 0, "source_in_us": 0, "duration_us": 2_000_000
        }))
        .unwrap();
        let mut recipe: MotionCraftClipRecipe = serde_json::from_value(json!({
            "component": "clean_typo_punch", "durationSec": 2.0, "fps": 30, "aspectRatio": "16:9",
            "width": 1920, "height": 1080, "params": {}, "cacheKey": "abc"
        }))
        .unwrap();
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "média absent du montage");
        let path = mp4.to_string_lossy();
        comp.assets.push(
            serde_json::from_value(json!({
                "asset_id": "scene", "kind": "video", "name": "scene", "path": path,
                "sha256": "0".repeat(64), "duration_us": 2_000_000
            }))
            .unwrap(),
        );
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "fichier absent du disque");
        fs::write(&mp4, b"").unwrap();
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "fichier vide");
        fs::write(&mp4, b"mp4").unwrap();
        assert!(!live_scene_mp4_is_stale(&comp, &clip, &recipe));
        recipe.mp4_dirty = true;
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "retouche non cuite");
        recipe.mp4_dirty = false;
        recipe.cache_key.clear();
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "recette jamais cuite");
        recipe.cache_key = "abc".to_owned();
        assert!(!live_scene_mp4_is_stale(&comp, &clip, &recipe));
        clip.source_in_us = 500_000;
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "scène coupée (source_in_us != 0)");
        clip.source_in_us = 0;
        clip.duration_us = 2_040_000;
        assert!(!live_scene_mp4_is_stale(&comp, &clip, &recipe), "tolérance < 50 ms");
        clip.duration_us = 2_100_000;
        assert!(live_scene_mp4_is_stale(&comp, &clip, &recipe), "scène étirée (>= 50 ms)");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn overridden_element_ids_includes_edited_and_added_elements() {
        let tokens = DesignTokens::default();
        let req = MotionCraftRenderRequest {
            component: MotionCraftComponentId::CleanTypoPunch,
            duration_sec: 3.0,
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
            params: json!({ "lines": ["Test"] }),
            scene_overrides: Some(json!({
                "elements": {
                    "line_0": { "dx": 12 },
                    "empty_patch": {}
                },
                "added": [
                    { "id": "added_badge_1", "kind": "badge", "text": "NOUVEAU" },
                    { "id": "line_0", "kind": "text", "text": "Doublon" },
                    { "id": "   ", "kind": "text", "text": "Vide" }
                ]
            })),
            design_tokens_override: None,
            source_in_sec: None,
            scene_duration_sec: None,
            from_studio_ui: true,
        };
        let built = build_motion_craft_scene(&req, &tokens).expect("build scene");
        assert!(built.from_studio_ui);
        assert_eq!(built.overridden_element_ids, vec!["line_0", "added_badge_1"]);
    }

    #[test]
    fn a_corrected_scene_never_keeps_the_old_named_video() {
        let dir = std::env::temp_dir().join(format!("tc-mc-stale-{}", uuid::Uuid::new_v4().simple()));
        fs::create_dir_all(&dir).unwrap();
        let mp4 = dir.join("scene.mp4");
        let mut req: MotionCraftRenderRequest = serde_json::from_value(json!({
            "component": "custom_html",
            "durationSec": 2.0,
            "params": { "html": "<p>a</p>" },
            "outputPath": mp4.to_string_lossy(),
        }))
        .unwrap();
        assert!(!named_output_is_stale(&req, &mp4, "new"));
        fs::write(&mp4, b"old video").unwrap();
        assert!(named_output_is_stale(&req, &mp4, "new"));
        fs::write(mp4.with_extension("recipe.json"), r#"{"cacheKey":"old"}"#).unwrap();
        assert!(named_output_is_stale(&req, &mp4, "new"));
        fs::write(mp4.with_extension("recipe.json"), r#"{"cacheKey":"new"}"#).unwrap();
        assert!(!named_output_is_stale(&req, &mp4, "new"));
        req.output_path = None;
        assert!(!named_output_is_stale(&req, &mp4, "other"));
        fs::remove_dir_all(dir).ok();
    }
}
