//! STATUT (Lot M3-v1) : helper OSR isolé, NON branché sur le moteur de production `craft-render`.
//! Le véritable audit DOM bloquant en production tourne dans :
//! - `backend/desktop/src/editing_studio/motion_craft_audit.rs` (pré-filtre statique Rust < 1 ms)
//! - `backend/desktop/resources/motion-runtimes/dom-pre-render-audit.mjs` (audit CDP pré-encodage)
//!
//! Ne pas ajouter ici de nouvelles règles en pensant qu'elles bloqueront `editing-studio motion craft-render`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const NATIVE_SCENE_BRIDGE_JS_PATH: &str = "resources/motion-runtimes/native-scene-bridge.js";
pub const GSAP_RUNTIME_REL_PATH: &str = "resources/motion-runtimes/gsap-3.14.2/gsap.min.js";
pub const THREE_RUNTIME_REL_PATH: &str = "resources/motion-runtimes/three-0.180.0/three.module.js";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RenderEngineKind {
    #[default]
    NativeUnified,
}

impl Serialize for RenderEngineKind {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str("native_unified")
    }
}

impl<'de> Deserialize<'de> for RenderEngineKind {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        match raw.trim().to_ascii_lowercase().as_str() {
            "native_unified" | "pixi_webcodecs" | "pixi" | "hyperframes" | "" => {
                Ok(Self::NativeUnified)
            }
            other => Err(serde::de::Error::unknown_variant(
                other,
                &["native_unified", "pixi_webcodecs", "hyperframes"],
            )),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NativeHtmlMotionScene {
    pub scene_id: String,
    pub html: String,
    #[serde(default)]
    pub css: String,
    #[serde(default)]
    pub js: String,
    pub duration_secs: f64,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default)]
    pub uses_gsap: bool,
    #[serde(default)]
    pub uses_three: bool,
}

const fn default_width() -> u32 {
    1920
}

const fn default_height() -> u32 {
    1080
}

impl NativeHtmlMotionScene {
    /// Produces a deterministic cache key for OSR block caching.
    pub fn block_cache_key(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= b as u64;
                *h = h.wrapping_mul(0x100000001b3);
            }
        };
        feed(&mut hash, self.scene_id.as_bytes());
        feed(&mut hash, b"|");
        feed(&mut hash, self.html.as_bytes());
        feed(&mut hash, b"|");
        feed(&mut hash, self.css.as_bytes());
        feed(&mut hash, b"|");
        feed(&mut hash, self.js.as_bytes());
        feed(&mut hash, b"|");
        feed(&mut hash, &self.duration_secs.to_bits().to_le_bytes());
        feed(&mut hash, &self.width.to_le_bytes());
        feed(&mut hash, &self.height.to_le_bytes());
        feed(&mut hash, &[self.uses_gsap as u8, self.uses_three as u8]);
        format!("tc-scene-{hash:016x}")
    }

    /// Injects the offline native-scene-bridge harness (and optional local GSAP/Three tags).
    pub fn build_sandboxed_html(&self, bridge_script: &str) -> String {
        let mut head_scripts = String::new();
        if self.uses_gsap {
            head_scripts.push_str(&format!(
                "<script src=\"/{GSAP_RUNTIME_REL_PATH}\"></script>\n"
            ));
        }
        if self.uses_three {
            head_scripts.push_str(&format!(
                "<script type=\"module\" src=\"/{THREE_RUNTIME_REL_PATH}\"></script>\n"
            ));
        }
        head_scripts.push_str("<script>\n");
        head_scripts.push_str(bridge_script);
        head_scripts.push_str("\n</script>\n");

        format!(
            "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\" />\n{head_scripts}<style>\nhtml,body{{margin:0;padding:0;overflow:hidden;width:{w}px;height:{h}px;background:transparent;}}\n{css}\n</style>\n</head>\n<body>\n{html}\n<script>\n{js}\n</script>\n</body>\n</html>",
            w = self.width,
            h = self.height,
            css = self.css,
            html = self.html,
            js = self.js,
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomAuditIssue {
    pub code: String,
    pub message: String,
    pub element_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DomPreRenderAudit {
    pub ok: bool,
    pub issues: Vec<DomAuditIssue>,
}

#[derive(Debug, Clone, Copy)]
struct Rect2D {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect2D {
    fn from_value(v: &Value) -> Option<Self> {
        Some(Self {
            x: v.get("x")?.as_f64()?,
            y: v.get("y")?.as_f64()?,
            w: v.get("w").or_else(|| v.get("width"))?.as_f64()?,
            h: v.get("h").or_else(|| v.get("height"))?.as_f64()?,
        })
    }

    fn intersects(&self, other: &Self) -> bool {
        self.x < other.x + other.w
            && self.x + self.w > other.x
            && self.y < other.y + other.h
            && self.y + self.h > other.y
    }
}

/// Helper OSR isolé (tests unitaires uniquement, non appelé par `craft-render`).
pub fn audit_dom_snapshot_json(report: &Value) -> DomPreRenderAudit {
    let mut issues = Vec::new();
    let viewport_w = report
        .get("viewport")
        .and_then(|v| v.get("width"))
        .and_then(Value::as_f64)
        .unwrap_or(1920.0);
    let viewport_h = report
        .get("viewport")
        .and_then(|v| v.get("height"))
        .and_then(Value::as_f64)
        .unwrap_or(1080.0);

    let mut text_boxes: Vec<(Option<String>, Rect2D)> = Vec::new();

    if let Some(elements) = report.get("elements").and_then(Value::as_array) {
        for el in elements {
            let id = el.get("id").and_then(Value::as_str).map(ToString::to_string);
            let is_text = el
                .get("kind")
                .and_then(Value::as_str)
                .is_some_and(|k| k == "text");
            if let Some(rect) = Rect2D::from_value(el)
                && is_text
            {
                if rect.x < 0.0
                    || rect.y < 0.0
                    || rect.x + rect.w > viewport_w
                    || rect.y + rect.h > viewport_h
                {
                    issues.push(DomAuditIssue {
                        code: "offscreen_text".to_string(),
                        message: "Text element extends outside the viewport bounds.".to_string(),
                        element_id: id.clone(),
                    });
                }
                text_boxes.push((id.clone(), rect));
            }
            if let Some(contrast) = el.get("contrastRatio").and_then(Value::as_f64)
                && contrast < 3.0
            {
                issues.push(DomAuditIssue {
                    code: "low_contrast".to_string(),
                    message: format!("Contrast ratio {contrast:.2} is below 3.0 minimum."),
                    element_id: id,
                });
            }
        }
    }

    for i in 0..text_boxes.len() {
        for j in (i + 1)..text_boxes.len() {
            if text_boxes[i].1.intersects(&text_boxes[j].1) {
                issues.push(DomAuditIssue {
                    code: "text_collision".to_string(),
                    message: "Two text bounding boxes overlap.".to_string(),
                    element_id: text_boxes[i].0.clone(),
                });
            }
        }
    }

    if let Some(dead_zones) = report.get("deadZones").and_then(Value::as_array) {
        for zone in dead_zones {
            let duration = zone.get("durationSecs").and_then(Value::as_f64).unwrap_or(0.0);
            if duration > 1.0 {
                issues.push(DomAuditIssue {
                    code: "dead_zone".to_string(),
                    message: format!("Static dead zone lasts {duration:.2}s (> 1.0s)."),
                    element_id: None,
                });
            }
        }
    }

    DomPreRenderAudit {
        ok: issues.is_empty(),
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn injects_offline_bridge_and_optional_runtimes() {
        let scene = NativeHtmlMotionScene {
            scene_id: "intro".to_string(),
            html: "<div data-start=\"0\" data-duration=\"3\">Hello</div>".to_string(),
            css: "body{color:white;}".to_string(),
            js: "window.__timelines={};".to_string(),
            duration_secs: 3.0,
            width: 1280,
            height: 720,
            uses_gsap: true,
            uses_three: false,
        };
        let html = scene.build_sandboxed_html("window.__tcSeek=function(){};");
        assert!(html.contains(GSAP_RUNTIME_REL_PATH));
        assert!(!html.contains(THREE_RUNTIME_REL_PATH));
        assert!(html.contains("window.__tcSeek=function(){};"));
    }

    #[test]
    fn deserializes_legacy_render_engine_variants_to_native_unified() {
        let pixi: RenderEngineKind = serde_json::from_str("\"pixi_webcodecs\"").unwrap();
        let hf: RenderEngineKind = serde_json::from_str("\"hyperframes\"").unwrap();
        let native: RenderEngineKind = serde_json::from_str("\"native_unified\"").unwrap();
        assert_eq!(pixi, RenderEngineKind::NativeUnified);
        assert_eq!(hf, RenderEngineKind::NativeUnified);
        assert_eq!(native, RenderEngineKind::NativeUnified);
    }

    #[test]
    fn audit_detects_offscreen_collision_contrast_and_dead_zone() {
        let report = json!({
            "viewport": { "width": 1920, "height": 1080 },
            "elements": [
                { "id": "t1", "kind": "text", "x": 10, "y": 10, "w": 200, "h": 50, "contrastRatio": 2.1 },
                { "id": "t2", "kind": "text", "x": 100, "y": 20, "w": 200, "h": 50 },
                { "id": "t3", "kind": "text", "x": 1850, "y": 10, "w": 200, "h": 50 }
            ],
            "deadZones": [
                { "startSecs": 2.0, "durationSecs": 1.5 }
            ]
        });
        let audit = audit_dom_snapshot_json(&report);
        assert!(!audit.ok);
        let codes: Vec<&str> = audit.issues.iter().map(|i| i.code.as_str()).collect();
        assert!(codes.contains(&"offscreen_text"));
        assert!(codes.contains(&"low_contrast"));
        assert!(codes.contains(&"text_collision"));
        assert!(codes.contains(&"dead_zone"));
    }

    #[test]
    fn block_cache_key_is_deterministic() {
        let scene = NativeHtmlMotionScene {
            scene_id: "card-1".to_string(),
            html: "<div>Card</div>".to_string(),
            css: String::new(),
            js: String::new(),
            duration_secs: 2.5,
            width: 1920,
            height: 1080,
            uses_gsap: true,
            uses_three: false,
        };
        let key1 = scene.block_cache_key();
        let key2 = scene.block_cache_key();
        assert_eq!(key1, key2);
        assert!(key1.starts_with("tc-scene-"));
    }
}
