use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::PathBuf;

use super::{CompositionAspectRatio, TextAlignment};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TemplateParameterKind {
    Text,
    StringList,
    Integer,
    Number,
    Boolean,
    Enum,
    AssetId,
    ColorHex,
}

/// Comportement d'un slot média dont la valeur reste absente.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TemplateMediaFallback {
    /// Le clip correspondant n'est simplement pas créé.
    #[default]
    OmitClip,
    /// Un cadre de réserve est posé pour préserver la mise en page.
    PlaceholderBox,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TemplateTimingAnchor {
    #[default]
    Proportional,
    FromStart,
    FromEnd,
    Stretch,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateParameter {
    pub key: String,
    #[serde(rename = "type")]
    pub kind: TemplateParameterKind,
    pub label: String,
    #[serde(default)]
    pub default: Value,
    #[serde(default = "required_by_default")]
    pub required: bool,
    #[serde(default)]
    pub target_clip_role: Option<String>,
    #[serde(default)]
    pub max_chars: Option<usize>,
    #[serde(default)]
    pub min_items: Option<usize>,
    #[serde(default)]
    pub max_items: Option<usize>,
    #[serde(default)]
    pub minimum: Option<i64>,
    #[serde(default)]
    pub maximum: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_number: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optional_media_fallback: Option<TemplateMediaFallback>,
}

fn required_by_default() -> bool {
    true
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateBeatMarker {
    pub id: String,
    pub label: String,
    pub offset_us: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum TemplateKeyframeInterpolation {
    Preset(String),
    CubicBezier {
        kind: String,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
    },
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateManifest {
    #[serde(default, rename = "$schema")]
    pub schema: Option<String>,
    pub id: String,
    pub version: u32,
    pub category: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub duration_seconds_default: u32,
    #[serde(default)]
    pub duration_seconds_range: [u32; 2],
    /// Optional frame-accurate duration contract. When absent, legacy seconds fields remain authoritative.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_us_default: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_us_range: Option<[i64; 2]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_fallbacks: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taxonomy_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity: Option<String>,
    pub supported_aspect_ratios: Vec<String>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub skill_id: Option<String>,
    /// Version reported by the linked skill's rules file when the manifest pins it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_version: Option<String>,
    /// SHA-256 of the linked skill Markdown and canonical rules JSON together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_sha256: Option<String>,
    #[serde(default)]
    pub tone_tags: Vec<String>,
    #[serde(default)]
    pub intent_tags: Vec<String>,
    #[serde(default)]
    pub beat_markers: Vec<TemplateBeatMarker>,
    #[serde(default)]
    pub board_sha256: Option<String>,
    /// Optional zero-based row-major focus tile used by board previews.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub board_focus: Option<TemplateBoardFocus>,
    #[serde(default)]
    pub board_urls: Vec<String>,
    /// Versioned pointer to shared source provenance; the source media itself is never embedded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<TemplateReferenceLink>,
    pub parameters: Vec<TemplateParameter>,
    pub timeline_recipe: TemplateTimelineRecipe,
}

impl TemplateManifest {
    pub fn default_duration_us(&self) -> i64 {
        self.duration_us_default
            .unwrap_or_else(|| i64::from(self.duration_seconds_default) * 1_000_000)
    }

    pub fn duration_range_us(&self) -> [i64; 2] {
        self.duration_us_range.unwrap_or_else(|| {
            [
                i64::from(self.duration_seconds_range[0]) * 1_000_000,
                i64::from(self.duration_seconds_range[1]) * 1_000_000,
            ]
        })
    }

    pub fn declared_fonts(&self) -> Vec<String> {
        let mut fonts = BTreeSet::new();
        fonts.extend(
            self.font_fallbacks
                .iter()
                .map(|font| font.trim().to_owned())
                .filter(|font| !font.is_empty()),
        );
        for clip in &self.timeline_recipe.clips {
            fonts.extend(
                clip.style
                    .font_family
                    .iter()
                    .chain(
                        clip.aspect_ratio_styles
                            .values()
                            .filter_map(|style| style.font_family.as_ref()),
                    )
                    .map(|font| font.trim().to_owned())
                    .filter(|font| !font.is_empty()),
            );
        }
        fonts.into_iter().collect()
    }
}

fn rounded_duration_seconds(duration_us: i64) -> u32 {
    ((duration_us + 500_000) / 1_000_000).max(1) as u32
}

pub fn normalized_manifest(
    mut manifest: TemplateManifest,
) -> Result<TemplateManifest, String> {
    validate_manifest(&manifest)?;
    if manifest.duration_us_default.is_some() {
        manifest.duration_seconds_default =
            rounded_duration_seconds(manifest.default_duration_us());
        let [minimum_us, maximum_us] = manifest.duration_range_us();
        let minimum_seconds = rounded_duration_seconds(minimum_us);
        manifest.duration_seconds_range = [
            minimum_seconds,
            minimum_seconds.max(rounded_duration_seconds(maximum_us)),
        ];
    }
    Ok(manifest)
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateReferenceLink {
    pub id: String,
    pub version: u32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateBoardFocus {
    pub index: u8,
    pub columns: u8,
    pub rows: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timecode_us: Option<i64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateTimelineRecipe {
    pub tracks: Vec<TemplateRecipeTrack>,
    pub clips: Vec<TemplateRecipeClip>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateRecipeTrack {
    pub name: String,
    pub kind: TemplateRecipeTrackKind,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TemplateRecipeTrackKind {
    Video,
    Audio,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateRecipeClip {
    pub role: String,
    /// Optional user-facing label for native layers; defaults to the role.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub kind: TemplateRecipeClipKind,
    pub track: String,
    pub offset_us: i64,
    pub duration_us: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing_anchor: Option<TemplateTimingAnchor>,
    #[serde(default)]
    pub text_template: String,
    #[serde(default)]
    pub parameter_key: Option<String>,
    #[serde(default)]
    pub list_index: Option<usize>,
    #[serde(default)]
    pub source_in_us: i64,
    #[serde(default)]
    pub audio_kind: Option<TemplateAudioKind>,
    #[serde(default)]
    pub style: TemplateRecipeStyle,
    #[serde(default)]
    pub aspect_ratio_styles: BTreeMap<String, TemplateRecipeStyle>,
    #[serde(default)]
    pub keyframes: Vec<TemplateRecipeKeyframe>,
}

impl TemplateRecipeClip {
    pub fn effective_style_for(&self, aspect_ratio: &str) -> TemplateRecipeStyle {
        let mut style = self.style.clone();
        let Some(override_style) = self.aspect_ratio_styles.get(aspect_ratio) else {
            return style;
        };

        macro_rules! override_if_present {
            ($field:ident) => {
                if override_style.$field.is_some() {
                    style.$field.clone_from(&override_style.$field);
                }
            };
        }

        override_if_present!(font_size_px);
        override_if_present!(line_height);
        override_if_present!(color_hex);
        override_if_present!(color_parameter);
        override_if_present!(x_percent);
        override_if_present!(y_percent);
        override_if_present!(align);
        override_if_present!(font_weight);
        override_if_present!(bold);
        override_if_present!(font_family);
        override_if_present!(letter_spacing_px);
        override_if_present!(uppercase);
        override_if_present!(auto_shrink_min_px);

        if let Some(override_box_style) = &override_style.box_style {
            let box_style = style
                .box_style
                .get_or_insert_with(TemplateRecipeBoxStyle::default);
            macro_rules! override_box_if_present {
                ($field:ident) => {
                    if override_box_style.$field.is_some() {
                        box_style.$field.clone_from(&override_box_style.$field);
                    }
                };
            }
            override_box_if_present!(width_percent);
            override_box_if_present!(height_percent);
            override_box_if_present!(background_color_hex);
            override_box_if_present!(background_color_parameter);
            override_box_if_present!(border_color_hex);
            override_box_if_present!(border_color_parameter);
            override_box_if_present!(border_width_px);
            override_box_if_present!(corner_radius_px);
            override_box_if_present!(padding_x_px);
            override_box_if_present!(padding_y_px);
            override_box_if_present!(procedural_flag_pattern_parameter);
            override_box_if_present!(procedural_pattern);
            override_box_if_present!(procedural_pattern_parameter);
            override_box_if_present!(vector_rig);
            override_box_if_present!(html_widget);
        }

        style
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum TemplateRecipeClipKind {
    Text,
    Graphic,
    Image,
    Video,
    Audio,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TemplateAudioKind {
    Voiceover,
    Music,
    Effect,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateRecipeStyle {
    pub font_size_px: Option<f32>,
    #[serde(rename = "lineHeight")]
    pub line_height: Option<f32>,
    pub color_hex: Option<String>,
    pub color_parameter: Option<String>,
    pub x_percent: Option<f32>,
    pub y_percent: Option<f32>,
    pub align: Option<TextAlignment>,
    pub font_weight: Option<String>,
    pub bold: Option<bool>,
    pub font_family: Option<String>,
    pub letter_spacing_px: Option<f32>,
    pub uppercase: Option<bool>,
    pub auto_shrink_min_px: Option<f32>,
    pub box_style: Option<TemplateRecipeBoxStyle>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateRecipeBoxStyle {
    pub width_percent: Option<f32>,
    pub height_percent: Option<f32>,
    pub background_color_hex: Option<String>,
    pub background_color_parameter: Option<String>,
    pub border_color_hex: Option<String>,
    pub border_color_parameter: Option<String>,
    pub border_width_px: Option<f32>,
    pub corner_radius_px: Option<f32>,
    pub padding_x_px: Option<f32>,
    pub padding_y_px: Option<f32>,
    pub procedural_flag_pattern_parameter: Option<String>,
    /// Motif motion littéral, gardé à côté de la forme paramétrée pour qu’une recette fige un rendu.
    pub procedural_pattern: Option<String>,
    pub procedural_pattern_parameter: Option<String>,
    /// DSL vectoriel déclaratif optionnel (`VectorRig v1`).
    pub vector_rig: Option<super::vector_rig::VectorRigSpec>,
    /// Widget HTML/CSS paramétré optionnel.
    pub html_widget: Option<super::vector_rig::HtmlWidgetSpec>,
    /// Animation riche déclarative (`CodeMotionSpec`) rendue hors Rust.
    pub code_motion: Option<super::code_motion::CodeMotionSpec>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateRecipeKeyframe {
    pub property: String,
    pub offset_us: i64,
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timing_anchor: Option<TemplateTimingAnchor>,
    #[serde(default)]
    pub interpolation: Option<TemplateKeyframeInterpolation>,
}

const BUILTIN_MANIFESTS: &[(&str, &str)] = &[
    (
        "quiz-scanner-dynamic",
        include_str!("../../resources/editing-studio/template-manifests/quiz-scanner.v1.json"),
    ),
    (
        "quiz-mosaic-pop",
        include_str!("../../resources/editing-studio/template-manifests/quiz-mosaic-pop.v1.json"),
    ),
    (
        "quiz-scoreboard-express",
        include_str!(
            "../../resources/editing-studio/template-manifests/quiz-scoreboard-express.v1.json"
        ),
    ),
    (
        "title-card-basic",
        include_str!("../../resources/editing-studio/template-manifests/title-card.v1.json"),
    ),
    (
        "tech-terminal-punch",
        include_str!(
            "../../resources/editing-studio/template-manifests/tech-terminal-punch.v1.json"
        ),
    ),
    (
        "agent-tree-minimal",
        include_str!(
            "../../resources/editing-studio/template-manifests/agent-tree-minimal.v1.json"
        ),
    ),
    (
        "product-tilt-sphere",
        include_str!(
            "../../resources/editing-studio/template-manifests/product-tilt-sphere.v1.json"
        ),
    ),
    (
        "neural-metric-explainer",
        include_str!(
            "../../resources/editing-studio/template-manifests/neural-metric-explainer.v1.json"
        ),
    ),
    (
        "epic-chronology-glow",
        include_str!(
            "../../resources/editing-studio/template-manifests/epic-chronology-glow.v1.json"
        ),
    ),
    (
        "bento-spec-scorecard",
        include_str!(
            "../../resources/editing-studio/template-manifests/bento-spec-scorecard.v1.json"
        ),
    ),
    (
        "data-chart-reveal",
        include_str!(
            "../../resources/editing-studio/template-manifests/data-chart-reveal.v1.json"
        ),
    ),
    (
        "map-route-callout",
        include_str!(
            "../../resources/editing-studio/template-manifests/map-route-callout.v1.json"
        ),
    ),
    (
        "press-clipping-highlight",
        include_str!(
            "../../resources/editing-studio/template-manifests/press-clipping-highlight.v1.json"
        ),
    ),
    (
        "ranking-comic-panel-flow",
        include_str!(
            "../../resources/editing-studio/template-manifests/ranking-comic-panel-flow.v1.json"
        ),
    ),
    (
        "ui-social-chat-mockup",
        include_str!(
            "../../resources/editing-studio/template-manifests/ui-social-chat-mockup.v1.json"
        ),
    ),
];

pub fn bundled_manifests() -> Result<Vec<TemplateManifest>, String> {
    let mut manifests = Vec::with_capacity(BUILTIN_MANIFESTS.len());
    let mut ids = HashSet::<String>::new();
    for (expected_id, source) in BUILTIN_MANIFESTS {
        let manifest: TemplateManifest = serde_json::from_str(source).map_err(|error| {
            format!("Le manifeste de template intégré {expected_id} est invalide : {error}")
        })?;
        let manifest = normalized_manifest(manifest).map_err(|error| {
            format!("Le manifeste de template intégré {expected_id} est invalide : {error}")
        })?;
        if manifest.id != *expected_id || !ids.insert(manifest.id.clone()) {
            return Err("Les manifestes intégrés doivent avoir des identifiants uniques.".into());
        }
        manifests.push(manifest);
    }
    Ok(manifests)
}

pub fn find_manifest(template_id: &str) -> Result<TemplateManifest, String> {
    bundled_manifests()?
        .into_iter()
        .find(|manifest| manifest.id == template_id)
        .ok_or_else(|| format!("Aucun template intégré ne porte l’identifiant « {template_id} »."))
}

/// Dossier où l’utilisateur et les agents enregistrent leurs propres manifestes, à côté du catalogue livré.
pub fn custom_templates_dir() -> Option<PathBuf> {
    Some(
        crate::desktop_data::root()
            .ok()?
            .join("editing-studio")
            .join("custom-templates"),
    )
}

/// Dossier partagé des gabarits/briques dans `templates-hub/` (hors Git).
pub fn templates_hub_manifests_dirs() -> Vec<PathBuf> {
    let Ok(hub) = crate::worktree_runtime::templates_hub_dir() else {
        return Vec::new();
    };
    vec![hub.join("manifests"), hub.join("bricks")]
}

fn collect_manifests_recursive(
    dir: &std::path::Path,
    depth: usize,
    bundled_ids: &HashSet<String>,
    manifests: &mut Vec<TemplateManifest>,
) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths = entries
        .flatten()
        .map(|entry| entry.path())
        .collect::<Vec<_>>();
    // `read_dir` order is filesystem-dependent. Sort so equal-version legacy
    // duplicates have a deterministic first winner while version numbers decide
    // which manifest is active for each custom template ID.
    paths.sort();
    for path in paths {
        if path.is_dir() {
            collect_manifests_recursive(&path, depth + 1, bundled_ids, manifests);
            continue;
        }
        let is_json = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".json"));
        if !is_json {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(&path) else {
            continue;
        };
        let manifest = serde_json::from_str::<TemplateManifest>(&source)
            .ok()
            .and_then(|manifest| normalized_manifest(manifest).ok());
        let Some(manifest) = manifest else {
            continue;
        };
        if bundled_ids.contains(&manifest.id) {
            continue;
        }
        if let Some(current) = manifests
            .iter_mut()
            .find(|current| current.id == manifest.id)
        {
            if manifest.version > current.version {
                *current = manifest;
            }
        } else {
            manifests.push(manifest);
        }
    }
}

pub fn custom_manifests() -> Vec<TemplateManifest> {
    let bundled_ids = bundled_manifests()
        .map(|manifests| {
            manifests
                .into_iter()
                .map(|manifest| manifest.id)
                .collect::<HashSet<String>>()
        })
        .unwrap_or_default();
    let mut manifests = Vec::new();
    if let Some(dir) = custom_templates_dir() {
        collect_manifests_recursive(&dir, 0, &bundled_ids, &mut manifests);
    }
    for dir in templates_hub_manifests_dirs() {
        collect_manifests_recursive(&dir, 0, &bundled_ids, &mut manifests);
    }
    manifests
}

/// Un playbook compile peut fondre ses fonds dans `V_Fond`, `G_Fond` ou `T_Fond`
/// selon le type natif des calques d'arrière-plan de chaque scène.
pub fn is_backdrop_track_name(track_name: &str) -> bool {
    matches!(track_name, "V_Fond" | "T_Fond" | "G_Fond")
}

/// Renvoie le nom et l'identifiant natif de la piste de fond d'une instance, quel que soit son type.
pub fn find_backdrop_track_entry(
    instance: &super::TemplateInstanceMetadata,
) -> Option<(&str, &str)> {
    ["V_Fond", "G_Fond", "T_Fond"].into_iter().find_map(|name| {
        instance
            .track_ids
            .get_key_value(name)
            .map(|(key, id)| (key.as_str(), id.as_str()))
    })
}

pub struct TemplateCatalog {
    pub manifests: Vec<TemplateManifest>,
    pub playbook_members: HashSet<String>,
}

impl TemplateCatalog {
    pub fn visible_manifests(&self) -> Vec<TemplateManifest> {
        self.manifests
            .iter()
            .filter(|manifest| !self.playbook_members.contains(&manifest.id))
            .cloned()
            .collect()
    }
}

pub fn load_template_catalog() -> Result<TemplateCatalog, String> {
    let mut manifests = bundled_manifests()?;
    manifests.extend(custom_manifests());
    let (builtin_playbooks, mut playbook_members) =
        super::template_playbook::load_builtin_playbooks(&manifests)?;
    manifests.extend(builtin_playbooks);
    if let Ok(hub) = crate::worktree_runtime::templates_hub_dir() {
        let (playbooks, members) = super::template_playbook::load_playbooks(&hub, &manifests);
        manifests.extend(playbooks);
        playbook_members.extend(members);
    }
    Ok(TemplateCatalog {
        manifests,
        playbook_members,
    })
}

pub fn all_manifests() -> Result<Vec<TemplateManifest>, String> {
    Ok(load_template_catalog()?.manifests)
}

pub fn find_any_manifest(template_id: &str) -> Result<TemplateManifest, String> {
    all_manifests()?
        .into_iter()
        .find(|manifest| manifest.id == template_id)
        .ok_or_else(|| format!("Aucun template ne porte l’identifiant « {template_id} »."))
}

fn find_manifest_version_in_dir(
    dir: &std::path::Path,
    template_id: &str,
    version: u32,
    depth: usize,
) -> Option<TemplateManifest> {
    if depth > 4 {
        return None;
    }
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if let Some(manifest) =
                find_manifest_version_in_dir(&path, template_id, version, depth + 1)
            {
                return Some(manifest);
            }
            continue;
        }
        if !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(".json"))
        {
            continue;
        }
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };
        let Some(manifest) = serde_json::from_str::<TemplateManifest>(&source)
            .ok()
            .and_then(|manifest| normalized_manifest(manifest).ok())
        else {
            continue;
        };
        if manifest.id == template_id && manifest.version == version {
            return Some(manifest);
        }
    }
    None
}

pub fn find_manifest_version(template_id: &str, version: u32) -> Option<TemplateManifest> {
    bundled_manifests()
        .ok()?
        .into_iter()
        .find(|manifest| manifest.id == template_id && manifest.version == version)
        .or_else(|| {
            custom_templates_dir()
                .and_then(|dir| find_manifest_version_in_dir(&dir, template_id, version, 0))
        })
        .or_else(|| {
            templates_hub_manifests_dirs()
                .into_iter()
                .find_map(|dir| find_manifest_version_in_dir(&dir, template_id, version, 0))
        })
        .or_else(|| {
            all_manifests()
                .ok()?
                .into_iter()
                .find(|manifest| manifest.id == template_id && manifest.version == version)
        })
}

pub fn save_custom_manifest(manifest: &TemplateManifest) -> Result<PathBuf, String> {
    let manifest = normalized_manifest(manifest.clone())?;
    if find_manifest(&manifest.id).is_ok() {
        return Err(format!(
            "L’identifiant « {} » appartient déjà à un template intégré.",
            manifest.id
        ));
    }
    let dir = custom_templates_dir().ok_or("Le dossier des données Desktop est indisponible.")?;
    std::fs::create_dir_all(&dir)
        .map_err(|error| format!("Impossible de créer le dossier des templates : {error}"))?;
    let file_name = format!("{}.v{}.json", manifest.id, manifest.version);
    let destination = dir.join(&file_name);
    let staging = dir.join(format!("{file_name}.staging"));
    let serialized = serde_json::to_string_pretty(&manifest)
        .map_err(|error| format!("Le manifeste ne peut pas être sérialisé : {error}"))?;
    std::fs::write(&staging, format!("{serialized}\n"))
        .map_err(|error| format!("Impossible d’écrire le template : {error}"))?;
    match std::fs::rename(&staging, &destination) {
        Ok(()) => Ok(destination),
        Err(error) => {
            let _ = std::fs::remove_file(&staging);
            Err(format!("Impossible d’enregistrer le template : {error}"))
        }
    }
}

pub fn validate_manifest(manifest: &TemplateManifest) -> Result<(), String> {
    match (
        manifest.skill_version.as_deref(),
        manifest.skill_sha256.as_deref(),
    ) {
        (None, None) => {}
        (Some(version), Some(sha256))
            if manifest
                .skill_id
                .as_deref()
                .is_some_and(|id| !id.trim().is_empty())
                && !version.trim().is_empty()
                && version.len() <= 64
                && sha256.len() == 64
                && sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) => {}
        _ => {
            return Err(
                "Le pin du skill doit déclarer skillId, skillVersion et un skillSha256 SHA-256 valide.".into(),
            );
        }
    }
    if manifest.id.trim().is_empty()
        || manifest.id.len() > 120
        || !manifest
            .id
            .as_bytes()
            .first()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        || !manifest
            .id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || manifest.version == 0
        || manifest.reference.as_ref().is_some_and(|reference| {
            reference.version == 0
                || reference.id.is_empty()
                || reference.id.len() > 120
                || !reference
                    .id
                    .as_bytes()
                    .first()
                    .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
                || !reference
                    .id
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
        || manifest.category.trim().is_empty()
        || manifest.name.trim().is_empty()
        || manifest.description.trim().is_empty()
        || manifest.parameters.len() > 128
        || manifest.timeline_recipe.clips.len() < 2
    {
        return Err("L’en-tête du manifeste ou sa recette est incomplet.".into());
    }
    if manifest.taxonomy_version == Some(0)
        || manifest.font_fallbacks.len() > 8
        || manifest
            .font_fallbacks
            .iter()
            .any(|font| font.trim().is_empty() || font.len() > 120)
    {
        return Err("La taxonomie ou la liste de polices de secours est invalide.".into());
    }
    if manifest.duration_us_default.is_some() != manifest.duration_us_range.is_some() {
        return Err(
            "Les champs durationUsDefault et durationUsRange doivent être déclarés ensemble."
                .into(),
        );
    }
    if manifest.duration_us_default.is_none() {
        let [minimum_duration, maximum_duration] = manifest.duration_seconds_range;
        if minimum_duration == 0
            || minimum_duration > manifest.duration_seconds_default
            || manifest.duration_seconds_default > maximum_duration
            || u64::from(maximum_duration) * 1_000_000 > super::MAX_COMPOSITION_DURATION_US as u64
        {
            return Err("La plage de durée du manifeste est invalide.".into());
        }
    }
    let default_duration_us = manifest.default_duration_us();
    let [minimum_duration_us, maximum_duration_us] = manifest.duration_range_us();
    if !(100_000..=super::MAX_COMPOSITION_DURATION_US).contains(&default_duration_us)
        || !(100_000..=super::MAX_COMPOSITION_DURATION_US).contains(&minimum_duration_us)
        || minimum_duration_us > default_duration_us
        || default_duration_us > maximum_duration_us
        || maximum_duration_us > super::MAX_COMPOSITION_DURATION_US
    {
        return Err("La plage de durée précise du manifeste est invalide.".into());
    }
    if manifest.board_focus.is_some_and(|focus| {
        focus.columns == 0
            || focus.columns > 16
            || focus.rows == 0
            || focus.rows > 16
            || focus.index >= focus.columns.saturating_mul(focus.rows)
            || focus
                .timecode_us
                .is_some_and(|time_us| !(0..=super::MAX_COMPOSITION_DURATION_US).contains(&time_us))
    }) {
        return Err("Le recadrage du board doit viser une case existante dans une grille de 1 à 16 colonnes et lignes.".into());
    }
    if manifest.supported_aspect_ratios.is_empty()
        || manifest
            .supported_aspect_ratios
            .iter()
            .any(|ratio| !is_supported_ratio(ratio))
    {
        return Err("Le manifeste doit déclarer au moins un format parmi 9:16, 16:9, 1:1 et 4:5.".into());
    }

    let mut parameter_keys = HashSet::new();
    for parameter in &manifest.parameters {
        if parameter.key.trim().is_empty()
            || parameter.key.len() > 120
            || parameter.label.trim().is_empty()
            || !parameter_keys.insert(parameter.key.as_str())
        {
            return Err(
                "Les clés de paramètres du manifeste doivent être uniques et renseignées.".into(),
            );
        }
        if let Some(role) = &parameter.target_clip_role
            && role.trim().is_empty()
        {
            return Err("Un rôle de clip associé à un paramètre ne peut pas être vide.".into());
        }
        if parameter
            .min_items
            .zip(parameter.max_items)
            .is_some_and(|(min, max)| min > max)
            || parameter
                .minimum
                .zip(parameter.maximum)
                .is_some_and(|(min, max)| min > max)
        {
            return Err(format!(
                "Les bornes du paramètre « {} » sont inversées.",
                parameter.key
            ));
        }
        if !parameter.default.is_null() {
            validate_parameter_value(parameter, &parameter.default)?;
        }
    }

    let mut track_names = HashSet::new();
    if manifest.timeline_recipe.tracks.is_empty()
        || manifest.timeline_recipe.tracks.len() > super::MAX_COMPOSITION_TRACKS
    {
        return Err(format!(
            "La recette doit déclarer de 1 à {} pistes.",
            super::MAX_COMPOSITION_TRACKS
        ));
    }
    for track in &manifest.timeline_recipe.tracks {
        if track.name.trim().is_empty() || !track_names.insert(track.name.as_str()) {
            return Err("Les noms de pistes de la recette doivent être uniques.".into());
        }
    }
    let mut roles = HashSet::new();
    for clip in &manifest.timeline_recipe.clips {
        let track_kind = manifest
            .timeline_recipe
            .tracks
            .iter()
            .find(|track| track.name == clip.track)
            .map(|track| track.kind);
        let expected_track_kind = if clip.kind == TemplateRecipeClipKind::Audio {
            TemplateRecipeTrackKind::Audio
        } else {
            TemplateRecipeTrackKind::Video
        };
        if clip.role.trim().is_empty()
            || clip
                .label
                .as_ref()
                .is_some_and(|label| label.trim().is_empty() || label.len() > 120)
            || !track_names.contains(clip.track.as_str())
            || track_kind != Some(expected_track_kind)
            || clip.offset_us < 0
            || clip.duration_us <= 0
            || clip.offset_us.saturating_add(clip.duration_us) > manifest.default_duration_us()
            || clip.source_in_us < 0
        {
            return Err(
                "Une occurrence de clip contient un rôle, une piste ou un minutage invalide."
                    .into(),
            );
        }
        if clip.kind == TemplateRecipeClipKind::Graphic
            && (!clip.text_template.is_empty()
                || clip.parameter_key.is_some()
                || clip.list_index.is_some())
        {
            return Err(format!(
                "Le rôle graphique « {} » ne peut pas porter de texte ni de paramètre texte.",
                clip.role
            ));
        }
        if let Some(parameter_key) = &clip.parameter_key {
            let definition = manifest
                .parameters
                .iter()
                .find(|parameter| parameter.key == *parameter_key);
            if matches!(
                clip.kind,
                TemplateRecipeClipKind::Image
                    | TemplateRecipeClipKind::Video
                    | TemplateRecipeClipKind::Audio
            ) && definition
                .is_none_or(|parameter| parameter.kind != TemplateParameterKind::AssetId)
            {
                return Err(format!(
                    "Le paramètre média du rôle « {} » doit être de type asset_id.",
                    clip.role
                ));
            }
        }
        if let Some(list_index) = clip.list_index {
            let Some((key, template_index)) = manifest_list_token(&clip.text_template) else {
                return Err(format!(
                    "Le rôle « {} » déclare listIndex sans placeholder de liste.",
                    clip.role
                ));
            };
            let parameter_is_list = manifest.parameters.iter().any(|parameter| {
                parameter.key == key && parameter.kind == TemplateParameterKind::StringList
            });
            if !parameter_is_list || list_index != template_index {
                return Err(format!(
                    "Le rôle « {} » a un listIndex ou un paramètre de liste invalide.",
                    clip.role
                ));
            }
        }
        validate_recipe_style(manifest, clip, &clip.style)?;
        for (ratio, style) in &clip.aspect_ratio_styles {
            if !is_supported_ratio(ratio)
                || !manifest
                    .supported_aspect_ratios
                    .iter()
                    .any(|supported| supported == ratio)
            {
                return Err(format!(
                    "Le rôle « {} » définit un style pour un ratio absent ou non pris en charge.",
                    clip.role
                ));
            }
            validate_recipe_style(manifest, clip, style)?;
        }
        for ratio in &manifest.supported_aspect_ratios {
            let effective_style = clip.effective_style_for(ratio);
            if effective_style.line_height.is_some_and(|line_height| {
                let font_size = effective_style.font_size_px.unwrap_or(32.0).max(1.0);
                !((0.5..=3.0).contains(&(line_height / font_size)))
            }) {
                return Err(format!(
                    "La hauteur de ligne du rôle « {} » doit représenter entre 0,5 et 3 fois sa taille de police.",
                    clip.role
                ));
            }
        }
        roles.insert(clip.role.as_str());
        if matches!(
            clip.kind,
            TemplateRecipeClipKind::Image
                | TemplateRecipeClipKind::Video
                | TemplateRecipeClipKind::Audio
        ) && clip
            .parameter_key
            .as_ref()
            .is_none_or(|key| !parameter_keys.contains(key.as_str()))
        {
            return Err(format!(
                "Le média du rôle « {} » doit pointer vers un paramètre de manifeste.",
                clip.role
            ));
        }
        for keyframe in &clip.keyframes {
            if keyframe.timing_anchor == Some(TemplateTimingAnchor::Stretch) {
                return Err(format!(
                    "Une image clé du rôle « {} » ne peut pas utiliser l’ancrage stretch.",
                    clip.role
                ));
            }
            if keyframe.offset_us < 0
                || keyframe.offset_us >= clip.duration_us
                || !keyframe.value.is_finite()
                || !matches!(
                    keyframe.property.as_str(),
                    "position_x"
                        | "position_y"
                        | "scale_x"
                        | "scale_y"
                        | "rotation_degrees"
                        | "opacity"
                )
            {
                return Err(format!(
                    "Une image clé du rôle « {} » est invalide.",
                    clip.role
                ));
            }
            if let Some(interpolation) = &keyframe.interpolation {
                match interpolation {
                    TemplateKeyframeInterpolation::Preset(name) => {
                        if !matches!(
                            name.as_str(),
                            "linear" | "hold" | "ease_out" | "snappy" | "spring_overshoot"
                        ) {
                            return Err(format!(
                                "Le mode d’interpolation « {name} » du rôle « {} » est inconnu.",
                                clip.role
                            ));
                        }
                    }
                    TemplateKeyframeInterpolation::CubicBezier {
                        kind,
                        x1,
                        y1,
                        x2,
                        y2,
                    } => {
                        if kind != "cubic_bezier"
                            || ![*x1, *y1, *x2, *y2].iter().all(|v| v.is_finite())
                            || !(0.0..=1.0).contains(x1)
                            || !(0.0..=1.0).contains(x2)
                            || !(-8.0..=8.0).contains(y1)
                            || !(-8.0..=8.0).contains(y2)
                        {
                            return Err(format!(
                                "Les poignées Bézier du rôle « {} » sont invalides.",
                                clip.role
                            ));
                        }
                    }
                }
            }
        }
    }
    if roles.len() < 2 {
        return Err("La recette doit créer au moins deux rôles de clips.".into());
    }
    if manifest.parameters.iter().any(|parameter| {
        parameter
            .target_clip_role
            .as_ref()
            .is_some_and(|role| role != "timeline_duration" && !roles.contains(role.as_str()))
    }) {
        return Err("Un paramètre cible un rôle de clip absent de la recette.".into());
    }
    Ok(())
}

fn validate_recipe_style(
    manifest: &TemplateManifest,
    clip: &TemplateRecipeClip,
    style: &TemplateRecipeStyle,
) -> Result<(), String> {
    let invalid_style = || {
        format!(
            "Le style du rôle « {} » contient une taille ou position invalide.",
            clip.role
        )
    };
    if style
        .font_weight
        .as_deref()
        .is_some_and(|weight| !matches!(weight, "normal" | "bold"))
    {
        return Err(format!(
            "La graisse typographique du rôle « {} » doit être normal ou bold.",
            clip.role
        ));
    }
    if style
        .font_size_px
        .is_some_and(|value| !value.is_finite() || !(8.0..=512.0).contains(&value))
        || style
            .line_height
            .is_some_and(|value| !value.is_finite() || !(8.0..=1024.0).contains(&value))
        || style
            .x_percent
            .is_some_and(|value| !value.is_finite() || !(0.0..=100.0).contains(&value))
        || style
            .y_percent
            .is_some_and(|value| !value.is_finite() || !(0.0..=100.0).contains(&value))
    {
        return Err(invalid_style());
    }
    if style.color_parameter.as_ref().is_some_and(|key| {
        !manifest.parameters.iter().any(|parameter| {
            parameter.key == *key && parameter.kind == TemplateParameterKind::ColorHex
        })
    }) {
        return Err(format!(
            "La couleur du rôle « {} » pointe vers un paramètre absent.",
            clip.role
        ));
    }
    for color in [style.color_hex.as_deref()].into_iter().flatten() {
        if super::parse_color(color).is_none() {
            return Err(format!(
                "La couleur du rôle « {} » doit utiliser #RRGGBB.",
                clip.role
            ));
        }
    }
    if let Some(box_style) = &style.box_style {
        if box_style
            .width_percent
            .is_some_and(|value| !value.is_finite() || value <= 0.0 || value > 100.0)
            || box_style
                .height_percent
                .is_some_and(|value| !value.is_finite() || value <= 0.0 || value > 100.0)
            || box_style
                .border_width_px
                .is_some_and(|value| !value.is_finite() || !(0.0..=64.0).contains(&value))
            || box_style
                .corner_radius_px
                .is_some_and(|value| !value.is_finite() || !(0.0..=512.0).contains(&value))
            || box_style
                .padding_x_px
                .is_some_and(|value| !value.is_finite() || !(0.0..=512.0).contains(&value))
            || box_style
                .padding_y_px
                .is_some_and(|value| !value.is_finite() || !(0.0..=512.0).contains(&value))
        {
            return Err(format!(
                "Le cadre du rôle « {} » contient des dimensions invalides.",
                clip.role
            ));
        }
        for color in [
            box_style.background_color_hex.as_deref(),
            box_style.border_color_hex.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if super::parse_color(color).is_none() {
                return Err(format!(
                    "La couleur du cadre du rôle « {} » doit utiliser #RRGGBB.",
                    clip.role
                ));
            }
        }
        for key in [
            box_style.background_color_parameter.as_ref(),
            box_style.border_color_parameter.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if !manifest.parameters.iter().any(|parameter| {
                parameter.key == *key && parameter.kind == TemplateParameterKind::ColorHex
            }) {
                return Err(format!(
                    "Le cadre du rôle « {} » pointe vers un paramètre absent.",
                    clip.role
                ));
            }
        }
        if let Some(key) = box_style.procedural_flag_pattern_parameter.as_ref()
            && (clip.kind != TemplateRecipeClipKind::Text
                || !manifest.parameters.iter().any(|parameter| {
                    parameter.key == *key && parameter.kind == TemplateParameterKind::Text
                }))
        {
            return Err(format!(
                "Le motif de drapeau du rôle « {} » doit pointer vers un paramètre texte.",
                clip.role
            ));
        }
        if let Some(pattern) = box_style.procedural_pattern.as_ref()
            && (!matches!(
                clip.kind,
                TemplateRecipeClipKind::Text | TemplateRecipeClipKind::Graphic
            ) || !super::composition::is_supported_procedural_motion_pattern(pattern))
        {
            return Err(format!(
                "Le motif motion du rôle « {} » n’est pas pris en charge.",
                clip.role
            ));
        }
        if let Some(key) = box_style.procedural_pattern_parameter.as_ref()
            && (clip.kind != TemplateRecipeClipKind::Text
                || !manifest.parameters.iter().any(|parameter| {
                    parameter.key == *key && parameter.kind == TemplateParameterKind::Text
                }))
        {
            return Err(format!(
                "Le motif motion du rôle « {} » doit pointer vers un paramètre texte.",
                clip.role
            ));
        }
        if let Some(rig) = &box_style.vector_rig {
            super::vector_rig::validate_vector_rig(rig)?;
        }
        if let Some(widget) = &box_style.html_widget {
            super::vector_rig::validate_html_widget(widget)?;
        }
        if let Some(code_motion) = &box_style.code_motion {
            super::code_motion::validate_code_motion(code_motion)?;
        }
    }
    Ok(())
}

pub fn resolve_parameters(
    manifest: &TemplateManifest,
    provided: &Map<String, Value>,
) -> Result<BTreeMap<String, Value>, String> {
    let definitions = manifest
        .parameters
        .iter()
        .map(|parameter| (parameter.key.as_str(), parameter))
        .collect::<BTreeMap<_, _>>();
    if provided
        .keys()
        .any(|key| !definitions.contains_key(key.as_str()))
    {
        let Some(unknown) = provided
            .keys()
            .find(|key| !definitions.contains_key(key.as_str()))
        else {
            return Err("Un paramètre fourni ne correspond pas au manifeste.".into());
        };
        return Err(format!(
            "Le paramètre « {unknown} » n’existe pas dans ce template."
        ));
    }

    let mut values = BTreeMap::new();
    for parameter in &manifest.parameters {
        let value = provided
            .get(&parameter.key)
            .cloned()
            .unwrap_or_else(|| parameter.default.clone());
        if value.is_null() && !parameter.required {
            values.insert(parameter.key.clone(), value);
            continue;
        }
        validate_parameter_value(parameter, &value)?;
        values.insert(parameter.key.clone(), value);
    }
    if let (Some(options), Some(correct_index)) =
        (values.get("options"), values.get("correctIndex"))
        && let (Some(options), Some(correct_index)) = (options.as_array(), correct_index.as_u64())
        && correct_index as usize >= options.len()
    {
        return Err("L’index de la bonne réponse doit désigner un choix existant.".into());
    }
    Ok(values)
}

fn manifest_list_token(template: &str) -> Option<(String, usize)> {
    let open = template.find("{{")?;
    let token_start = open + 2;
    let token_end = template[token_start..].find("}}")? + token_start;
    let token = &template[token_start..token_end];
    let (key, index) = token.split_once('[')?;
    let index = index.strip_suffix(']')?.parse::<usize>().ok()?;
    Some((key.to_owned(), index))
}

pub fn validate_parameter_value(
    parameter: &TemplateParameter,
    value: &Value,
) -> Result<(), String> {
    let invalid = || {
        format!(
            "La valeur du paramètre « {} » ne respecte pas son type ou ses limites.",
            parameter.key
        )
    };
    match parameter.kind {
        TemplateParameterKind::Text => {
            let Some(text) = value.as_str() else {
                return Err(invalid());
            };
            if (parameter.required && text.trim().is_empty())
                || parameter
                    .max_chars
                    .is_some_and(|max| text.chars().count() > max)
            {
                return Err(invalid());
            }
        }
        TemplateParameterKind::StringList => {
            let Some(items) = value.as_array() else {
                return Err(invalid());
            };
            if parameter.min_items.is_some_and(|min| items.len() < min)
                || parameter.max_items.is_some_and(|max| items.len() > max)
                || items.iter().any(|item| {
                    item.as_str().is_none_or(|text| {
                        text.trim().is_empty()
                            || parameter
                                .max_chars
                                .is_some_and(|max| text.chars().count() > max)
                    })
                })
            {
                return Err(invalid());
            }
        }
        TemplateParameterKind::Integer => {
            let Some(number) = value.as_i64() else {
                return Err(invalid());
            };
            if parameter.minimum.is_some_and(|min| number < min)
                || parameter.maximum.is_some_and(|max| number > max)
            {
                return Err(invalid());
            }
        }
        TemplateParameterKind::Number => {
            let Some(number) = value.as_f64() else {
                return Err(invalid());
            };
            if !number.is_finite()
                || parameter.min_number.is_some_and(|min| number < min)
                || parameter.max_number.is_some_and(|max| number > max)
                || parameter.minimum.is_some_and(|min| number < min as f64)
                || parameter.maximum.is_some_and(|max| number > max as f64)
            {
                return Err(invalid());
            }
        }
        TemplateParameterKind::Boolean => {
            if !value.is_boolean() {
                return Err(invalid());
            }
        }
        TemplateParameterKind::Enum => {
            let Some(choice) = value.as_str() else {
                return Err(invalid());
            };
            if !parameter
                .options
                .as_ref()
                .is_some_and(|opts| opts.iter().any(|opt| opt == choice))
            {
                return Err(invalid());
            }
        }
        TemplateParameterKind::AssetId => {
            if value.as_str().is_none_or(|text| text.trim().is_empty()) {
                return Err(invalid());
            }
        }
        TemplateParameterKind::ColorHex => {
            if value
                .as_str()
                .is_none_or(|color| super::parse_color(color).is_none())
            {
                return Err(invalid());
            }
        }
    }
    Ok(())
}

fn is_supported_ratio(ratio: &str) -> bool {
    matches!(ratio, "9:16" | "16:9" | "1:1" | "4:5")
}

pub fn aspect_ratio_allowed(manifest: &TemplateManifest, ratio: CompositionAspectRatio) -> bool {
    let ratio = match ratio {
        CompositionAspectRatio::Landscape16x9 => "16:9",
        CompositionAspectRatio::Portrait9x16 => "9:16",
    };
    manifest
        .supported_aspect_ratios
        .iter()
        .any(|supported| supported == ratio)
}

pub fn parameter_object(values: &BTreeMap<String, Value>) -> Value {
    Value::Object(
        values
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::{
        TemplateManifest, bundled_manifests, find_manifest, normalized_manifest, validate_manifest,
    };

    #[test]
    fn linked_skill_pin_is_optional_but_requires_version_and_valid_digest() {
        let mut manifest = bundled_manifests().unwrap().remove(0);
        validate_manifest(&manifest).expect("legacy manifest remains valid without a pin");

        manifest.skill_id = Some("fable-kinetic-tech".into());
        manifest.skill_version = Some("1.2.0".into());
        assert!(
            validate_manifest(&manifest).is_err(),
            "a half pin is invalid"
        );

        manifest.skill_sha256 = Some("a".repeat(64));
        validate_manifest(&manifest).expect("complete skill pin is valid");

        manifest.skill_sha256 = Some("not-a-digest".into());
        assert!(
            validate_manifest(&manifest).is_err(),
            "digest must be SHA-256 hex"
        );
    }

    #[test]
    fn manifest_accepts_subsecond_and_microsecond_duration_contract() {
        let path = crate::workspace_root()
            .join("../../templates-hub/manifests/fable-css-wave-card.v3.json");
        let mut value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let object = value.as_object_mut().unwrap();
        object.remove("durationSecondsDefault");
        object.remove("durationSecondsRange");
        object.insert("durationUsDefault".into(), serde_json::json!(1_600_000));
        object.insert(
            "durationUsRange".into(),
            serde_json::json!([500_000, 8_000_000]),
        );
        let manifest: TemplateManifest = serde_json::from_value(value).unwrap();
        validate_manifest(&manifest).unwrap();
        let normalized = normalized_manifest(manifest).unwrap();
        assert_eq!(normalized.default_duration_us(), 1_600_000);
        assert_eq!(normalized.duration_seconds_default, 2);
        assert_eq!(normalized.duration_seconds_range, [1, 8]);
    }

    #[test]
    fn fable_css_wave_card_v3_validates_against_schema_and_rust_rules() {
        let path = crate::workspace_root()
            .join("../../templates-hub/manifests/fable-css-wave-card.v3.json");
        let manifest: TemplateManifest =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        validate_manifest(&manifest).unwrap();
        assert_eq!(manifest.default_duration_us(), 1_600_000);
        assert_eq!(manifest.duration_range_us(), [1_000_000, 8_000_000]);
    }

    #[test]
    fn quiz_catalog_bundles_three_responsive_templates_for_both_canvas_ratios() {
        let manifests = bundled_manifests().unwrap();
        let quiz_ids = manifests
            .iter()
            .filter(|manifest| manifest.category == "quiz")
            .map(|manifest| manifest.id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            quiz_ids,
            [
                "quiz-scanner-dynamic",
                "quiz-mosaic-pop",
                "quiz-scoreboard-express"
            ]
        );

        for quiz_id in quiz_ids {
            let manifest = find_manifest(quiz_id).unwrap();
            assert_eq!(manifest.supported_aspect_ratios, ["9:16", "16:9"]);
            assert_eq!(manifest.duration_seconds_default, 9);
            assert_eq!(manifest.duration_seconds_range, [5, 15]);
        }

        for overlay_capable in ["quiz-mosaic-pop", "quiz-scoreboard-express"] {
            let manifest = find_manifest(overlay_capable).unwrap();
            assert!(
                manifest
                    .timeline_recipe
                    .tracks
                    .first()
                    .is_some_and(|track| track.name == "V_Fond"),
                "{overlay_capable} doit ouvrir sa recette sur V_Fond pour l'overlay transparent"
            );
        }
    }

    #[test]
    fn vd4_manifests_are_bundled_and_centered_blocks_stay_in_frame() {
        let manifests = bundled_manifests().unwrap();
        for id in [
            "bento-spec-scorecard",
            "data-chart-reveal",
            "map-route-callout",
            "press-clipping-highlight",
            "ranking-comic-panel-flow",
            "ui-social-chat-mockup",
        ] {
            let manifest = manifests
                .iter()
                .find(|manifest| manifest.id == id)
                .unwrap_or_else(|| panic!("{id} absent du catalogue intégré"));
            validate_manifest(manifest).unwrap_or_else(|error| panic!("{id} : {error}"));
            assert!(manifest.supported_aspect_ratios.iter().any(|r| r == "1:1"));
        }
        let bento = find_manifest("bento-spec-scorecard").unwrap();
        for clip in &bento.timeline_recipe.clips {
            let x = clip.style.x_percent.unwrap_or(50.0);
            let width = clip
                .style
                .box_style
                .as_ref()
                .and_then(|style| style.width_percent)
                .unwrap_or(0.0);
            assert!(
                x - width / 2.0 >= 0.0 && x + width / 2.0 <= 100.0,
                "{} déborde du cadre",
                clip.role
            );
        }
    }
}
