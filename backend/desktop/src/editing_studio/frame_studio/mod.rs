//! Atelier Instant `t` — Frame & Design (0 EUR · Zéro IA Locale · Pur Rust + Gemini Free Vision + Google Flow CEF).

pub mod cloud;
pub mod cloud_http;
pub mod components;
pub mod creative_cloud;
pub mod creative_quota;
pub mod decompose;
pub mod ephemeral_enhance;
pub mod ephemeral_media;
pub mod inspect;
pub mod materialize;
pub mod ops;
pub mod store;
#[cfg(test)]
mod creative_cloud_tests;
#[cfg(test)]
mod ephemeral_media_tests;
#[cfg(test)]
mod ephemeral_test_support;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FRAME_CANVAS_SCHEMA_VERSION: &str = "frame-canvas-document.v1";

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FrameLayerKind {
    BackgroundCleanPlate,
    SubjectCutout,
    MidgroundCutout,
    ImageLayer,
    VectorShape,
    TextLayer,
    CalloutComponent,
    AdjustmentLayer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageSemanticRole {
    Background,
    Prop,
    Character,
    Title,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameLayerGrade {
    #[serde(default)]
    pub brightness: f32,
    #[serde(default)]
    pub contrast: f32,
    #[serde(default)]
    pub saturation: f32,
    #[serde(default)]
    pub blur_px: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameTextSpec {
    pub content: String,
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_size")]
    pub font_size_px: f32,
    #[serde(default = "default_text_color")]
    pub color_hex: String,
    #[serde(default)]
    pub background_hex: Option<String>,
    #[serde(default = "default_font_weight")]
    pub font_weight: u32,
    #[serde(default = "default_align")]
    pub align: String,
}

fn default_font_family() -> String {
    "Inter".to_owned()
}
fn default_font_size() -> f32 {
    64.0
}
fn default_text_color() -> String {
    "#f8fafc".to_owned()
}
fn default_font_weight() -> u32 {
    800
}
fn default_align() -> String {
    "center".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameVectorSpec {
    #[serde(default = "default_shape")]
    pub shape: String,
    #[serde(default)]
    pub fill_hex: Option<String>,
    #[serde(default)]
    pub stroke_hex: Option<String>,
    #[serde(default = "default_stroke_width")]
    pub stroke_width: f32,
    #[serde(default)]
    pub svg_path: Option<String>,
}

fn default_shape() -> String {
    "rect".to_owned()
}
fn default_stroke_width() -> f32 {
    4.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameComponentSpec {
    pub component_id: String,
    #[serde(default)]
    pub props: serde_json::Value,
    #[serde(default)]
    pub accent_hex: Option<String>,
    #[serde(default)]
    pub surface_hex: Option<String>,
    #[serde(default)]
    pub text_hex: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameLayer {
    pub layer_id: String,
    pub name: String,
    pub kind: FrameLayerKind,
    pub role: StageSemanticRole,
    pub z_depth: f32,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "default_one")]
    pub opacity: f32,
    #[serde(default = "default_blend_mode")]
    pub blend_mode: String,
    #[serde(default)]
    pub clip_to_below: bool,
    #[serde(default)]
    pub behind_characters: bool,
    #[serde(default)]
    pub x_norm: f32,
    #[serde(default)]
    pub y_norm: f32,
    #[serde(default = "default_one")]
    pub w_norm: f32,
    #[serde(default = "default_one")]
    pub h_norm: f32,
    #[serde(default = "default_one")]
    pub scale_x: f32,
    #[serde(default = "default_one")]
    pub scale_y: f32,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default)]
    pub asset_path: Option<String>,
    #[serde(default)]
    pub mask_path: Option<String>,
    #[serde(default)]
    pub text: Option<FrameTextSpec>,
    #[serde(default)]
    pub vector: Option<FrameVectorSpec>,
    #[serde(default)]
    pub component: Option<FrameComponentSpec>,
    #[serde(default)]
    pub grade: FrameLayerGrade,
}

fn default_true() -> bool {
    true
}
fn default_one() -> f32 {
    1.0
}
fn default_blend_mode() -> String {
    "normal".to_owned()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameCameraPreview {
    #[serde(default)]
    pub pan_x: f64,
    #[serde(default)]
    pub pan_y: f64,
    #[serde(default = "default_zoom")]
    pub zoom: f64,
    #[serde(default)]
    pub tilt_deg: f64,
    #[serde(default)]
    pub aperture: f32,
    #[serde(default)]
    pub focus_layer_id: Option<String>,
    #[serde(default = "default_camera_preset")]
    pub camera_preset: String,
}

fn default_zoom() -> f64 {
    1.0
}
fn default_camera_preset() -> String {
    "parallax_push_in".to_owned()
}

impl Default for FrameCameraPreview {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            tilt_deg: 0.0,
            aperture: 0.0,
            focus_layer_id: None,
            camera_preset: default_camera_preset(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverscanReport {
    pub required_scale: f32,
    pub applied_background_scale: f32,
    pub overscan_safe: bool,
    pub max_parallax_shift_px: f32,
}

impl Default for OverscanReport {
    fn default() -> Self {
        Self {
            required_scale: 1.08,
            applied_background_scale: 1.0,
            overscan_safe: false,
            max_parallax_shift_px: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameCanvasDocument {
    pub schema_version: String,
    pub doc_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub timecode_us: i64,
    pub width: u32,
    pub height: u32,
    pub title: String,
    pub source_frame_path: String,
    #[serde(default)]
    pub clean_plate_path: Option<String>,
    #[serde(default)]
    pub flow_handoff_path: Option<String>,
    #[serde(default)]
    pub vision_analysis_summary: Option<String>,
    pub strategy_used: String,
    pub layers: Vec<FrameLayer>,
    #[serde(default)]
    pub camera_preview: FrameCameraPreview,
    #[serde(default)]
    pub overscan: OverscanReport,
    #[serde(default)]
    pub parallax_grid_verified: bool,
    #[serde(default)]
    pub last_inspect_path: Option<String>,
    #[serde(default)]
    pub materialized_clip_ids: Vec<String>,
    #[serde(default)]
    pub materialized_subproject_id: Option<String>,
    pub revision: u64,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

impl FrameCanvasDocument {
    pub fn recompute_overscan(&mut self) {
        self.overscan = inspect::compute_required_overscan(self);
    }

    pub fn touch_mutation(&mut self, invalidate_grid: bool) {
        self.revision = self.revision.saturating_add(1);
        self.updated_at_ms = now_ms();
        if invalidate_grid {
            self.parallax_grid_verified = false;
        }
        self.recompute_overscan();
    }
}

pub fn new_doc_id() -> String {
    format!("fdoc_{}", uuid::Uuid::new_v4().simple())
}

pub fn new_layer_id(prefix: &str) -> String {
    let short = uuid::Uuid::new_v4().simple().to_string();
    format!("{prefix}_{}", &short[..8])
}

pub fn parse_hex_rgba(hex: &str) -> [u8; 4] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return [r, g, b, 255];
    }
    if clean.len() == 8
        && let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
            u8::from_str_radix(&clean[6..8], 16),
        )
    {
        return [r, g, b, a];
    }
    [0, 255, 0, 255]
}
