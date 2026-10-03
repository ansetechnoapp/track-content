use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct FrameAnimationTemplate {
    pub version: u32,
    pub id: String,
    pub name: String,
    pub layout: String,
    pub order: String,
    pub motion: String,
    pub transition: String,
    pub intensity: f64,
    pub background: String,
    pub accent: String,
    pub gap: u32,
    pub hero_count: u32,
}

impl FrameAnimationTemplate {
    fn preset(
        id: &str,
        name: &str,
        layout: &str,
        order: &str,
        motion: &str,
        transition: &str,
        intensity: f64,
        background: &str,
        accent: &str,
        gap: u32,
        hero_count: u32,
    ) -> Self {
        Self {
            version: 1,
            id: id.into(),
            name: name.into(),
            layout: layout.into(),
            order: order.into(),
            motion: motion.into(),
            transition: transition.into(),
            intensity,
            background: background.into(),
            accent: accent.into(),
            gap,
            hero_count,
        }
    }

    pub fn builtins() -> Vec<Self> {
        vec![
            Self::preset(
                "flipbook",
                "Flipbook rapide",
                "flipbook",
                "chronological",
                "none",
                "cut",
                0.8,
                "#09090b",
                "#f8fafc",
                0,
                12,
            ),
            Self::preset(
                "photo-montage",
                "Montage photo animé",
                "photo-montage",
                "chronological",
                "zoom-in",
                "crossfade",
                0.55,
                "#111827",
                "#fbbf24",
                10,
                12,
            ),
            Self::preset(
                "collage",
                "Collage animé",
                "collage",
                "ping-pong",
                "pan",
                "slide",
                0.7,
                "#18181b",
                "#67e8f9",
                18,
                9,
            ),
            Self::preset(
                "filmstrip",
                "Pellicule",
                "filmstrip",
                "chronological",
                "zoom-out",
                "cut",
                0.4,
                "#020617",
                "#f8fafc",
                6,
                15,
            ),
            Self::preset(
                "cards",
                "Cartes éditoriales",
                "cards",
                "chronological",
                "pan",
                "flash",
                0.6,
                "#0f172a",
                "#a7f3d0",
                22,
                8,
            ),
            Self::preset(
                "grid",
                "Grille dynamique",
                "grid",
                "chronological",
                "none",
                "crossfade",
                0.35,
                "#030712",
                "#c4b5fd",
                12,
                16,
            ),
        ]
    }

    pub fn clamp(&mut self) {
        self.version = 1;
        self.id = self.id.chars().take(80).collect();
        self.name = self.name.trim().chars().take(80).collect();
        if self.name.is_empty() {
            self.name = "Template personnalisé".into();
        }
        if ![
            "flipbook",
            "photo-montage",
            "collage",
            "filmstrip",
            "cards",
            "grid",
        ]
        .contains(&self.layout.as_str())
        {
            self.layout = "flipbook".into();
        }
        if !["chronological", "reverse", "ping-pong"].contains(&self.order.as_str()) {
            self.order = "chronological".into();
        }
        if !["none", "zoom-in", "zoom-out", "pan"].contains(&self.motion.as_str()) {
            self.motion = "none".into();
        }
        if !["cut", "crossfade", "flash", "slide"].contains(&self.transition.as_str()) {
            self.transition = "cut".into();
        }
        self.intensity = if self.intensity.is_finite() {
            self.intensity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if !valid_color(&self.background) {
            self.background = "#09090b".into();
        }
        if !valid_color(&self.accent) {
            self.accent = "#f8fafc".into();
        }
        self.gap = self.gap.min(80);
        self.hero_count = self.hero_count.clamp(4, 30);
    }

    pub fn to_engine_json(&self) -> Value {
        serde_json::json!({
            "version": self.version, "id": self.id, "name": self.name, "layout": self.layout,
            "order": self.order, "motion": self.motion, "transition": self.transition,
            "intensity": self.intensity, "background": self.background, "accent": self.accent,
            "gap": self.gap, "heroCount": self.hero_count,
        })
    }
}

pub fn from_engine_json(value: &Value) -> Result<FrameAnimationTemplate, String> {
    let mut candidate: FrameAnimationTemplate = serde_json::from_value(serde_json::json!({
        "version": value.get("version").and_then(Value::as_u64).unwrap_or(1),
        "id": value.get("id").and_then(Value::as_str).unwrap_or("custom-import"),
        "name": value.get("name").and_then(Value::as_str).unwrap_or("Template personnalisé"),
        "layout": value.get("layout").and_then(Value::as_str).unwrap_or("flipbook"),
        "order": value.get("order").and_then(Value::as_str).unwrap_or("chronological"),
        "motion": value.get("motion").and_then(Value::as_str).unwrap_or("none"),
        "transition": value.get("transition").and_then(Value::as_str).unwrap_or("cut"),
        "intensity": value.get("intensity").and_then(Value::as_f64).unwrap_or(0.0),
        "background": value.get("background").and_then(Value::as_str).unwrap_or("#09090b"),
        "accent": value.get("accent").and_then(Value::as_str).unwrap_or("#f8fafc"),
        "gap": value.get("gap").and_then(Value::as_u64).unwrap_or(0),
        "hero_count": value.get("heroCount").or_else(|| value.get("hero_count")).and_then(Value::as_u64).unwrap_or(12),
    })).map_err(|error| format!("Template JSON invalide : {error}"))?;
    candidate.clamp();
    Ok(candidate)
}

fn valid_color(value: &str) -> bool {
    value.len() == 7
        && value.starts_with('#')
        && value[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_six_web_presets_round_trip_with_every_engine_setting() {
        let builtins = FrameAnimationTemplate::builtins();
        assert_eq!(builtins.len(), 6);
        for template in builtins {
            let decoded = from_engine_json(&template.to_engine_json()).unwrap();
            assert_eq!(decoded, template);
        }
    }

    #[test]
    fn imported_custom_template_is_bounded_and_keeps_supported_options() {
        let mut value = FrameAnimationTemplate::builtins()
            .remove(2)
            .to_engine_json();
        value["id"] = "x".repeat(100).into();
        value["name"] = "   ".into();
        value["intensity"] = 3.5.into();
        value["background"] = "#xyzxyz".into();
        value["gap"] = 100.into();
        value["heroCount"] = 2.into();
        let template = from_engine_json(&value).unwrap();
        assert_eq!(template.id.chars().count(), 80);
        assert_eq!(template.name, "Template personnalisé");
        assert_eq!(template.intensity, 1.0);
        assert_eq!(template.background, "#09090b");
        assert_eq!(template.gap, 80);
        assert_eq!(template.hero_count, 4);
    }
}
