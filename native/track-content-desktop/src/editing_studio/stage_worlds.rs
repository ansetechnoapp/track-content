use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::composition::Composition;
use super::stage_director::StageUnifiedEasing;

pub const MAX_STAGE_LIGHTS: usize = 8;

fn default_light_intensity() -> f32 {
    0.65
}

fn default_light_radius() -> f32 {
    46.0
}

fn default_light_softness() -> f32 {
    0.72
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageTextureKind {
    #[default]
    None,
    PaperGrain,
    FilmGrain,
    SubtleGrid,
    Halftone,
    Scanlines,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageLightPreset {
    #[default]
    WarmKey,
    CoolRim,
    DramaticSpot,
    AmbientPaper,
    NeonAccent,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum StageLightBlendMode {
    #[default]
    Screen,
    Overlay,
    SoftLight,
    Add,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageLightKey {
    pub frame: u32,
    pub x_percent: f32,
    pub y_percent: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intensity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius_percent: Option<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageLight {
    pub light_id: String,
    pub name: String,
    #[serde(default)]
    pub preset: StageLightPreset,
    pub color_hex: String,
    #[serde(default = "default_light_intensity")]
    pub intensity: f32,
    #[serde(default = "default_light_radius")]
    pub radius_percent: f32,
    #[serde(default = "default_light_softness")]
    pub softness: f32,
    #[serde(default)]
    pub blend_mode: StageLightBlendMode,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub unified_easing: StageUnifiedEasing,
    #[serde(default)]
    pub keyframes: Vec<StageLightKey>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageWorldConfig {
    pub world_id: String,
    pub background_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient_hex: Option<String>,
    #[serde(default)]
    pub texture_kind: StageTextureKind,
    #[serde(default)]
    pub texture_opacity: f32,
    #[serde(default)]
    pub blend_with_original: f32,
    #[serde(default)]
    pub warmth: f32,
    #[serde(default)]
    pub contrast: f32,
    #[serde(default)]
    pub saturation: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub grain: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct StageWorldPresetInfo {
    pub world_id: String,
    pub title: String,
    pub category: String,
    pub summary: String,
    pub config: StageWorldConfig,
    pub default_lights: Vec<StageLight>,
}

fn make_light(
    light_id: &str,
    name: &str,
    preset: StageLightPreset,
    color_hex: &str,
    x: f32,
    y: f32,
    intensity: f32,
    radius_percent: f32,
    blend_mode: StageLightBlendMode,
) -> StageLight {
    StageLight {
        light_id: light_id.to_owned(),
        name: name.to_owned(),
        preset,
        color_hex: color_hex.to_owned(),
        intensity,
        radius_percent,
        softness: default_light_softness(),
        blend_mode,
        enabled: true,
        unified_easing: StageUnifiedEasing::Smooth,
        keyframes: vec![StageLightKey {
            frame: 0,
            x_percent: x,
            y_percent: y,
            intensity: Some(intensity),
            radius_percent: Some(radius_percent),
        }],
    }
}

pub fn stage_world_catalog() -> Vec<StageWorldPresetInfo> {
    vec![
        StageWorldPresetInfo {
            world_id: "doc_old_paper".to_owned(),
            title: "Documentaire Papier Ancien".to_owned(),
            category: "Documentaire".to_owned(),
            summary: "Fond parchemin chaud, grain papier et lumière clé dorée.".to_owned(),
            config: StageWorldConfig {
                world_id: "doc_old_paper".to_owned(),
                background_hex: "#efe6d5".to_owned(),
                gradient_hex: Some("#dfd2b8".to_owned()),
                texture_kind: StageTextureKind::PaperGrain,
                texture_opacity: 0.32,
                blend_with_original: 0.0,
                warmth: 0.28,
                contrast: 0.0,
                saturation: 0.0,
                vignette: 0.35,
                grain: 0.24,
            },
            default_lights: vec![make_light(
                "light_doc_warm_key",
                "Clé dorée",
                StageLightPreset::WarmKey,
                "#ffcf87",
                76.0,
                24.0,
                0.55,
                46.0,
                StageLightBlendMode::Screen,
            )],
        },
        StageWorldPresetInfo {
            world_id: "noir_investigation".to_owned(),
            title: "Enquête Noir".to_owned(),
            category: "Cinéma".to_owned(),
            summary: "Contraste marqué, désaturation froide, vignettage fort et spot dramatique.".to_owned(),
            config: StageWorldConfig {
                world_id: "noir_investigation".to_owned(),
                background_hex: "#0e1116".to_owned(),
                gradient_hex: Some("#171c24".to_owned()),
                texture_kind: StageTextureKind::FilmGrain,
                texture_opacity: 0.26,
                blend_with_original: 0.0,
                warmth: 0.0,
                contrast: 0.22,
                saturation: -0.45,
                vignette: 0.55,
                grain: 0.30,
            },
            default_lights: vec![make_light(
                "light_noir_spot",
                "Spot enquête",
                StageLightPreset::DramaticSpot,
                "#dbeafe",
                52.0,
                26.0,
                0.68,
                38.0,
                StageLightBlendMode::Screen,
            )],
        },
        StageWorldPresetInfo {
            world_id: "tech_neon".to_owned(),
            title: "Tech Néon".to_owned(),
            category: "Tech".to_owned(),
            summary: "Nuit bleu profond, grille subtile et double éclairage cyan/indigo.".to_owned(),
            config: StageWorldConfig {
                world_id: "tech_neon".to_owned(),
                background_hex: "#090e1a".to_owned(),
                gradient_hex: Some("#111b33".to_owned()),
                texture_kind: StageTextureKind::SubtleGrid,
                texture_opacity: 0.24,
                blend_with_original: 0.0,
                warmth: 0.0,
                contrast: 0.16,
                saturation: 0.0,
                vignette: 0.28,
                grain: 0.08,
            },
            default_lights: vec![
                make_light(
                    "light_tech_cyan",
                    "Rim Cyan",
                    StageLightPreset::CoolRim,
                    "#22d3ee",
                    20.0,
                    28.0,
                    0.65,
                    46.0,
                    StageLightBlendMode::Screen,
                ),
                make_light(
                    "light_tech_indigo",
                    "Accent Indigo",
                    StageLightPreset::NeonAccent,
                    "#818cf8",
                    82.0,
                    74.0,
                    0.65,
                    46.0,
                    StageLightBlendMode::Add,
                ),
            ],
        },
        StageWorldPresetInfo {
            world_id: "press_archive".to_owned(),
            title: "Archive Presse".to_owned(),
            category: "Documentaire".to_owned(),
            summary: "Trame halftone journal, teinte sépia légère et lumière diffuse.".to_owned(),
            config: StageWorldConfig {
                world_id: "press_archive".to_owned(),
                background_hex: "#e5dfd0".to_owned(),
                gradient_hex: Some("#d4cbb6".to_owned()),
                texture_kind: StageTextureKind::Halftone,
                texture_opacity: 0.28,
                blend_with_original: 0.0,
                warmth: 0.18,
                contrast: 0.0,
                saturation: -0.30,
                vignette: 0.40,
                grain: 0.32,
            },
            default_lights: vec![make_light(
                "light_press_ambient",
                "Papier diffus",
                StageLightPreset::AmbientPaper,
                "#fef3c7",
                50.0,
                42.0,
                0.42,
                68.0,
                StageLightBlendMode::SoftLight,
            )],
        },
        StageWorldPresetInfo {
            world_id: "warm_cinema".to_owned(),
            title: "Cinéma Chaud".to_owned(),
            category: "Cinéma".to_owned(),
            summary: "Ambre cinématographique, grain pellicule et contre-jour bleu.".to_owned(),
            config: StageWorldConfig {
                world_id: "warm_cinema".to_owned(),
                background_hex: "#14100d".to_owned(),
                gradient_hex: Some("#241912".to_owned()),
                texture_kind: StageTextureKind::FilmGrain,
                texture_opacity: 0.20,
                blend_with_original: 0.0,
                warmth: 0.35,
                contrast: 0.15,
                saturation: 0.0,
                vignette: 0.42,
                grain: 0.16,
            },
            default_lights: vec![
                make_light(
                    "light_cinema_warm",
                    "Clé Ambre",
                    StageLightPreset::WarmKey,
                    "#ffb366",
                    72.0,
                    24.0,
                    0.65,
                    46.0,
                    StageLightBlendMode::Screen,
                ),
                make_light(
                    "light_cinema_rim",
                    "Contre-jour Bleu",
                    StageLightPreset::CoolRim,
                    "#38bdf8",
                    18.0,
                    65.0,
                    0.38,
                    46.0,
                    StageLightBlendMode::Screen,
                ),
            ],
        },
        StageWorldPresetInfo {
            world_id: "clean_studio".to_owned(),
            title: "Studio Épuré".to_owned(),
            category: "Studio".to_owned(),
            summary: "Ardoise neutre sans texture, contraste doux et halo zénithal.".to_owned(),
            config: StageWorldConfig {
                world_id: "clean_studio".to_owned(),
                background_hex: "#181c24".to_owned(),
                gradient_hex: Some("#202632".to_owned()),
                texture_kind: StageTextureKind::None,
                texture_opacity: 0.0,
                blend_with_original: 0.0,
                warmth: 0.0,
                contrast: 0.06,
                saturation: 0.0,
                vignette: 0.14,
                grain: 0.0,
            },
            default_lights: vec![make_light(
                "light_studio_top",
                "Douceur Studio",
                StageLightPreset::AmbientPaper,
                "#f8fafc",
                50.0,
                30.0,
                0.35,
                64.0,
                StageLightBlendMode::Screen,
            )],
        },
        StageWorldPresetInfo {
            world_id: "cartoon_pop".to_owned(),
            title: "Cartoon Pop".to_owned(),
            category: "Stylisé".to_owned(),
            summary: "Crème lumineux, trame pop, saturation vive et soleil jaune.".to_owned(),
            config: StageWorldConfig {
                world_id: "cartoon_pop".to_owned(),
                background_hex: "#fff3d6".to_owned(),
                gradient_hex: Some("#ffe2a8".to_owned()),
                texture_kind: StageTextureKind::Halftone,
                texture_opacity: 0.18,
                blend_with_original: 0.0,
                warmth: 0.0,
                contrast: 0.12,
                saturation: 0.28,
                vignette: 0.10,
                grain: 0.04,
            },
            default_lights: vec![make_light(
                "light_cartoon_sun",
                "Soleil Pop",
                StageLightPreset::WarmKey,
                "#fde047",
                78.0,
                22.0,
                0.48,
                46.0,
                StageLightBlendMode::Screen,
            )],
        },
        StageWorldPresetInfo {
            world_id: "pixel_retro".to_owned(),
            title: "Pixel Rétro".to_owned(),
            category: "Stylisé".to_owned(),
            summary: "Nuit arcade, scanlines CRT et néon magenta.".to_owned(),
            config: StageWorldConfig {
                world_id: "pixel_retro".to_owned(),
                background_hex: "#101322".to_owned(),
                gradient_hex: Some("#1b1433".to_owned()),
                texture_kind: StageTextureKind::Scanlines,
                texture_opacity: 0.30,
                blend_with_original: 0.0,
                warmth: 0.0,
                contrast: 0.0,
                saturation: 0.18,
                vignette: 0.35,
                grain: 0.18,
            },
            default_lights: vec![make_light(
                "light_retro_magenta",
                "Néon Magenta",
                StageLightPreset::NeonAccent,
                "#f472b6",
                28.0,
                32.0,
                0.60,
                46.0,
                StageLightBlendMode::Add,
            )],
        },
    ]
}

pub fn find_stage_world_preset(world_id: &str) -> Option<StageWorldPresetInfo> {
    stage_world_catalog()
        .into_iter()
        .find(|w| w.world_id == world_id)
}

pub fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let s = hex.strip_prefix('#')?;
    if s.len() != 6 && s.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    if s.len() == 8 {
        let _a = u8::from_str_radix(&s[6..8], 16).ok()?;
    }
    Some((r, g, b))
}

fn check_range(val: f32, min: f32, max: f32, label: &str) -> Result<(), String> {
    if !val.is_finite() || val < min || val > max {
        return Err(format!(
            "{label} invalide ({val}) : attendu dans [{min}, {max}]"
        ));
    }
    Ok(())
}

pub fn validate_stage_worlds_and_lights(comp: &Composition) -> Result<(), String> {
    if let Some(w) = &comp.stage_world {
        if find_stage_world_preset(&w.world_id).is_none() {
            return Err(format!("World inconnu : {}", w.world_id));
        }
        if parse_hex_color(&w.background_hex).is_none() {
            return Err(format!("background_hex invalide : {}", w.background_hex));
        }
        if let Some(g) = &w.gradient_hex
            && parse_hex_color(g).is_none()
        {
            return Err(format!("gradient_hex invalide : {g}"));
        }
        check_range(w.texture_opacity, 0.0, 1.0, "texture_opacity")?;
        check_range(w.blend_with_original, 0.0, 1.0, "blend_with_original")?;
        check_range(w.vignette, 0.0, 1.0, "vignette")?;
        check_range(w.grain, 0.0, 1.0, "grain")?;
        check_range(w.warmth, -1.0, 1.0, "warmth")?;
        check_range(w.saturation, -1.0, 1.0, "saturation")?;
        check_range(w.contrast, -0.5, 0.5, "contrast")?;
    }

    if comp.stage_lights.len() > MAX_STAGE_LIGHTS {
        return Err(format!(
            "Trop de lumières ({}) : maximum {MAX_STAGE_LIGHTS}",
            comp.stage_lights.len()
        ));
    }

    let mut seen_ids = HashSet::new();
    for light in &comp.stage_lights {
        if light.light_id.trim().is_empty() {
            return Err("light_id vide".to_owned());
        }
        if !seen_ids.insert(light.light_id.as_str()) {
            return Err(format!("light_id dupliqué : {}", light.light_id));
        }
        let name_len = light.name.chars().count();
        if light.name.trim().is_empty() || name_len > 80 {
            return Err(format!("Nom de lumière invalide : {}", light.name));
        }
        if parse_hex_color(&light.color_hex).is_none() {
            return Err(format!("color_hex invalide : {}", light.color_hex));
        }
        check_range(light.intensity, 0.0, 1.5, "light.intensity")?;
        check_range(light.radius_percent, 8.0, 120.0, "light.radius_percent")?;
        check_range(light.softness, 0.0, 1.0, "light.softness")?;

        for k in &light.keyframes {
            check_range(k.x_percent, -20.0, 120.0, "key.x_percent")?;
            check_range(k.y_percent, -20.0, 120.0, "key.y_percent")?;
            if let Some(i) = k.intensity {
                check_range(i, 0.0, 1.5, "key.intensity")?;
            }
            if let Some(r) = k.radius_percent {
                check_range(r, 8.0, 120.0, "key.radius_percent")?;
            }
        }
    }

    Ok(())
}

pub fn evaluate_stage_light_at(light: &StageLight, frame: u32) -> (f32, f32, f32, f32) {
    if light.keyframes.is_empty() {
        return (50.0, 35.0, light.intensity, light.radius_percent);
    }
    let mut keys = light.keyframes.clone();
    keys.sort_by_key(|k| k.frame);

    let first = &keys[0];
    if frame <= first.frame {
        return (
            first.x_percent,
            first.y_percent,
            first.intensity.unwrap_or(light.intensity),
            first.radius_percent.unwrap_or(light.radius_percent),
        );
    }
    let last = &keys[keys.len() - 1];
    if frame >= last.frame {
        return (
            last.x_percent,
            last.y_percent,
            last.intensity.unwrap_or(light.intensity),
            last.radius_percent.unwrap_or(light.radius_percent),
        );
    }

    for pair in keys.windows(2) {
        let a = &pair[0];
        let b = &pair[1];
        if frame >= a.frame && frame <= b.frame {
            if b.frame == a.frame {
                return (
                    b.x_percent,
                    b.y_percent,
                    b.intensity.unwrap_or(light.intensity),
                    b.radius_percent.unwrap_or(light.radius_percent),
                );
            }
            let raw_t = (frame - a.frame) as f32 / (b.frame - a.frame) as f32;
            let t = light.unified_easing.eval_eased(raw_t as f64) as f32;
            let lerp = |u: f32, v: f32| u + (v - u) * t;
            let ai = a.intensity.unwrap_or(light.intensity);
            let bi = b.intensity.unwrap_or(light.intensity);
            let ar = a.radius_percent.unwrap_or(light.radius_percent);
            let br = b.radius_percent.unwrap_or(light.radius_percent);
            return (
                lerp(a.x_percent, b.x_percent),
                lerp(a.y_percent, b.y_percent),
                lerp(ai, bi),
                lerp(ar, br),
            );
        }
    }

    (50.0, 35.0, light.intensity, light.radius_percent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_has_8_canonical_worlds() {
        let cat = stage_world_catalog();
        assert_eq!(cat.len(), 8);
        let ids: Vec<&str> = cat.iter().map(|w| w.world_id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "doc_old_paper",
                "noir_investigation",
                "tech_neon",
                "press_archive",
                "warm_cinema",
                "clean_studio",
                "cartoon_pop",
                "pixel_retro",
            ]
        );
    }

    #[test]
    fn validate_rejects_unknown_world_and_too_many_lights() {
        let mut comp = Composition::blank("proj_1", "Test");
        let mut world = find_stage_world_preset("doc_old_paper").unwrap().config;
        world.world_id = "unknown_world".to_owned();
        comp.stage_world = Some(world);
        assert!(validate_stage_worlds_and_lights(&comp).is_err());

        comp.stage_world = Some(find_stage_world_preset("tech_neon").unwrap().config);
        assert!(validate_stage_worlds_and_lights(&comp).is_ok());

        for i in 0..=MAX_STAGE_LIGHTS {
            comp.stage_lights.push(make_light(
                &format!("l_{i}"),
                &format!("Light {i}"),
                StageLightPreset::WarmKey,
                "#ffffff",
                50.0,
                50.0,
                0.5,
                40.0,
                StageLightBlendMode::Screen,
            ));
        }
        assert!(validate_stage_worlds_and_lights(&comp).is_err());
    }

    #[test]
    fn evaluate_stage_light_at_interpolates_and_clamps() {
        let mut light = make_light(
            "l1",
            "Key",
            StageLightPreset::WarmKey,
            "#ffcf87",
            20.0,
            20.0,
            0.4,
            30.0,
            StageLightBlendMode::Screen,
        );
        light.unified_easing = StageUnifiedEasing::Linear;
        light.keyframes.push(StageLightKey {
            frame: 100,
            x_percent: 80.0,
            y_percent: 60.0,
            intensity: Some(1.0),
            radius_percent: Some(50.0),
        });

        let (x0, y0, i0, r0) = evaluate_stage_light_at(&light, 0);
        assert!((x0 - 20.0).abs() < 1e-4 && (y0 - 20.0).abs() < 1e-4);
        assert!((i0 - 0.4).abs() < 1e-4 && (r0 - 30.0).abs() < 1e-4);

        let (xm, ym, im, rm) = evaluate_stage_light_at(&light, 50);
        assert!((xm - 50.0).abs() < 1e-4 && (ym - 40.0).abs() < 1e-4);
        assert!((im - 0.7).abs() < 1e-4 && (rm - 40.0).abs() < 1e-4);

        let (x1, _, _, _) = evaluate_stage_light_at(&light, 200);
        assert!((x1 - 80.0).abs() < 1e-4);
    }
}
