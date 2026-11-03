use serde::de::{self, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashSet;
use std::fmt;
use std::sync::OnceLock;

use super::composition::{Composition, CompositionRenderEngine, MAX_COMPOSITION_DURATION_US};
use super::text_audio::{TextAnimationKey, TextAnimationProperty};

pub const CREATIVE_CATALOG_SCHEMA_VERSION: u32 = 1;
pub const MAX_CATALOG_DIRECTIONS: usize = 12;
pub const MAX_CATALOG_PACKS: usize = 24;
pub const MAX_CATALOG_DEMOS: usize = 24;
pub const MAX_PACK_ELEMENTS: usize = 12;
pub const MAX_MOTION_ELEMENTS: usize = 256;
pub const MAX_ELEMENT_KEYS: usize = 4_000;
pub const MAX_TOTAL_MOTION_KEYS: usize = 4_000;
pub const MAX_MOTION_RENDER_NODES: usize = 4_096;
pub const MAX_DEPTH_TEXT_LAYERS: usize = 8;
pub const MAX_CHECKLIST_ITEMS: usize = 24;

const MOTION_RECIPES: [&str; 6] = [
    "fade",
    "slide",
    "group_reveal",
    "word_reveal",
    "word_emphasis",
    "frame_reveal",
];
const MOTION_TEMPOS: [&str; 3] = ["quick", "measured", "slow"];

const CATALOG_JSON: &str =
    include_str!("../../resources/editing-studio/text-audio-creative-catalog.json");

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeDirection {
    #[serde(default)]
    pub intention: String,
    #[serde(default)]
    pub pack_id: Option<String>,
    #[serde(default)]
    pub constraints: Vec<String>,
    #[serde(default)]
    pub cost_profile: CreativeCostProfile,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum CreativeCostProfile {
    Light,
    #[default]
    Balanced,
    Cinematic,
}

impl CreativeCostProfile {
    pub const ALL: [Self; 3] = [Self::Light, Self::Balanced, Self::Cinematic];

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Léger",
            Self::Balanced => "Équilibré",
            Self::Cinematic => "Cinématique",
        }
    }

    pub fn preview_short_side_px(self) -> u32 {
        match self {
            Self::Light => 360,
            Self::Balanced => 450,
            Self::Cinematic => 540,
        }
    }

    pub fn max_active_motion_elements(self) -> usize {
        match self {
            Self::Light => 24,
            Self::Balanced => 64,
            Self::Cinematic => 128,
        }
    }

    pub fn max_active_motion_render_nodes(self) -> usize {
        match self {
            Self::Light => 192,
            Self::Balanced => 512,
            Self::Cinematic => 1_024,
        }
    }

    pub fn max_depth_text_layers(self) -> usize {
        match self {
            Self::Light => 2,
            Self::Balanced => 4,
            Self::Cinematic => MAX_DEPTH_TEXT_LAYERS,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, Default)]
#[serde(rename_all = "snake_case")]
pub enum MotionElementKind {
    #[default]
    Frame,
    Badge,
    Checklist,
    Accent,
    DepthText,
}

impl MotionElementKind {
    pub const ALL: [Self; 5] = [
        Self::Frame,
        Self::Badge,
        Self::Checklist,
        Self::Accent,
        Self::DepthText,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Frame => "Cadre",
            Self::Badge => "Badge",
            Self::Checklist => "Liste",
            Self::Accent => "Accent graphique",
            Self::DepthText => "Texte en profondeur",
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum MotionAnchorKind {
    #[default]
    Clip,
    Passage,
    Token,
    Time,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MotionAnchor {
    pub kind: MotionAnchorKind,
    #[serde(default)]
    pub clip_id: Option<String>,
    #[serde(default)]
    pub passage_id: Option<String>,
    #[serde(default)]
    pub token_id: Option<String>,
    #[serde(default)]
    pub start_us: Option<i64>,
    #[serde(default)]
    pub end_us: Option<i64>,
    #[serde(default)]
    pub offset_us: i64,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BadgeCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ChecklistMarker {
    Check,
    Number,
    Dot,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AccentShape {
    Line,
    Circle,
    Highlight,
    Bracket,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MotionChecklistItem {
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MotionElementStyle {
    Frame {
        color_hex: String,
        width_px: f32,
        padding_px: f32,
        radius_px: f32,
        #[serde(default)]
        fill_color_hex: Option<String>,
    },
    Badge {
        text: String,
        color_hex: String,
        text_color_hex: String,
        font_size_px: f32,
        padding_px: f32,
        radius_px: f32,
        corner: BadgeCorner,
    },
    Checklist {
        #[serde(deserialize_with = "deserialize_checklist_items")]
        items: Vec<MotionChecklistItem>,
        marker: ChecklistMarker,
        text_color_hex: String,
        font_size_px: f32,
        row_gap_px: f32,
    },
    Accent {
        shape: AccentShape,
        color_hex: String,
        thickness_px: f32,
        length_percent: f32,
    },
    DepthText {
        text: String,
        font_size_px: f32,
        color_hex: String,
        extrusion_color_hex: String,
        depth_px: f32,
        rotation_x_deg: f32,
        rotation_y_deg: f32,
        perspective_px: f32,
    },
}

impl MotionElementStyle {
    pub fn kind(&self) -> MotionElementKind {
        match self {
            Self::Frame { .. } => MotionElementKind::Frame,
            Self::Badge { .. } => MotionElementKind::Badge,
            Self::Checklist { .. } => MotionElementKind::Checklist,
            Self::Accent { .. } => MotionElementKind::Accent,
            Self::DepthText { .. } => MotionElementKind::DepthText,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MotionElement {
    pub element_id: String,
    pub label: String,
    pub anchor: MotionAnchor,
    pub style: MotionElementStyle,
    #[serde(default = "default_element_position")]
    pub x_percent: f32,
    #[serde(default = "default_element_position")]
    pub y_percent: f32,
    #[serde(default, deserialize_with = "deserialize_motion_keys")]
    pub keys: Vec<TextAnimationKey>,
    #[serde(default)]
    pub note: String,
}

fn deserialize_motion_keys<'de, D>(deserializer: D) -> Result<Vec<TextAnimationKey>, D::Error>
where
    D: Deserializer<'de>,
{
    struct KeysVisitor;

    impl<'de> Visitor<'de> for KeysVisitor {
        type Value = Vec<TextAnimationKey>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                formatter,
                "au plus {MAX_ELEMENT_KEYS} images clés par élément motion"
            )
        }

        fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            if sequence
                .size_hint()
                .is_some_and(|size| size > MAX_ELEMENT_KEYS)
            {
                return Err(de::Error::custom(format!(
                    "Un élément motion dépasse {MAX_ELEMENT_KEYS} images clés."
                )));
            }
            let mut keys =
                Vec::with_capacity(sequence.size_hint().unwrap_or(0).min(MAX_ELEMENT_KEYS));
            while let Some(key) = sequence.next_element()? {
                if keys.len() >= MAX_ELEMENT_KEYS {
                    return Err(de::Error::custom(format!(
                        "Un élément motion dépasse {MAX_ELEMENT_KEYS} images clés."
                    )));
                }
                keys.push(key);
            }
            Ok(keys)
        }
    }

    deserializer.deserialize_seq(KeysVisitor)
}

fn deserialize_checklist_items<'de, D>(
    deserializer: D,
) -> Result<Vec<MotionChecklistItem>, D::Error>
where
    D: Deserializer<'de>,
{
    struct ChecklistItemsVisitor;

    impl<'de> Visitor<'de> for ChecklistItemsVisitor {
        type Value = Vec<MotionChecklistItem>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                formatter,
                "au plus {MAX_CHECKLIST_ITEMS} lignes de checklist"
            )
        }

        fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            if sequence
                .size_hint()
                .is_some_and(|size| size > MAX_CHECKLIST_ITEMS)
            {
                return Err(de::Error::custom(format!(
                    "Une checklist dépasse {MAX_CHECKLIST_ITEMS} lignes."
                )));
            }
            let mut items =
                Vec::with_capacity(sequence.size_hint().unwrap_or(0).min(MAX_CHECKLIST_ITEMS));
            while let Some(item) = sequence.next_element()? {
                if items.len() >= MAX_CHECKLIST_ITEMS {
                    return Err(de::Error::custom(format!(
                        "Une checklist dépasse {MAX_CHECKLIST_ITEMS} lignes."
                    )));
                }
                items.push(item);
            }
            Ok(items)
        }
    }

    deserializer.deserialize_seq(ChecklistItemsVisitor)
}

pub fn deserialize_motion_elements<'de, D>(deserializer: D) -> Result<Vec<MotionElement>, D::Error>
where
    D: Deserializer<'de>,
{
    struct ElementsVisitor;

    impl<'de> Visitor<'de> for ElementsVisitor {
        type Value = Vec<MotionElement>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                formatter,
                "au plus {MAX_MOTION_ELEMENTS} éléments motion dans la composition"
            )
        }

        fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            if sequence
                .size_hint()
                .is_some_and(|size| size > MAX_MOTION_ELEMENTS)
            {
                return Err(de::Error::custom(format!(
                    "La composition dépasse {MAX_MOTION_ELEMENTS} éléments motion."
                )));
            }
            let mut elements =
                Vec::with_capacity(sequence.size_hint().unwrap_or(0).min(MAX_MOTION_ELEMENTS));
            let mut total_keys = 0usize;
            let mut total_nodes = 0usize;
            while let Some(element) = sequence.next_element::<MotionElement>()? {
                if elements.len() >= MAX_MOTION_ELEMENTS {
                    return Err(de::Error::custom(format!(
                        "La composition dépasse {MAX_MOTION_ELEMENTS} éléments motion."
                    )));
                }
                total_keys = total_keys
                    .checked_add(element.keys.len())
                    .ok_or_else(|| de::Error::custom("Le budget d’images clés motion déborde."))?;
                if total_keys > MAX_TOTAL_MOTION_KEYS {
                    return Err(de::Error::custom(format!(
                        "Le motion design dépasse {MAX_TOTAL_MOTION_KEYS} images clés au total."
                    )));
                }
                total_nodes = total_nodes
                    .checked_add(motion_render_nodes(&element))
                    .ok_or_else(|| {
                        de::Error::custom("Le budget d’objets visuels motion déborde.")
                    })?;
                if total_nodes > MAX_MOTION_RENDER_NODES {
                    return Err(de::Error::custom(format!(
                        "Le motion design dépasse le budget de {MAX_MOTION_RENDER_NODES} objets visuels."
                    )));
                }
                elements.push(element);
            }
            Ok(elements)
        }
    }

    deserializer.deserialize_seq(ElementsVisitor)
}

fn motion_render_nodes(element: &MotionElement) -> usize {
    let style_nodes = match &element.style {
        MotionElementStyle::Badge { .. } => 1,
        MotionElementStyle::Checklist { items, .. } => items.len().saturating_mul(3),
        MotionElementStyle::DepthText { depth_px, .. } => {
            depth_px.ceil().max(1.0).min(MAX_DEPTH_TEXT_LAYERS as f32) as usize + 1
        }
        MotionElementStyle::Frame { .. } | MotionElementStyle::Accent { .. } => 0,
    };
    // Chaque élément possède un root, un Graphics et un Container de contenu.
    3usize.saturating_add(style_nodes)
}

pub fn validate_motion_budget(elements: &[MotionElement]) -> Result<(), String> {
    if elements.len() > MAX_MOTION_ELEMENTS {
        return Err(format!(
            "La composition dépasse {MAX_MOTION_ELEMENTS} éléments motion."
        ));
    }
    let mut total_keys = 0usize;
    let mut total_nodes = 0usize;
    for element in elements {
        total_keys = total_keys.saturating_add(element.keys.len());
        total_nodes = total_nodes.saturating_add(motion_render_nodes(element));
    }
    if total_keys > MAX_TOTAL_MOTION_KEYS {
        return Err(format!(
            "Le motion design dépasse {MAX_TOTAL_MOTION_KEYS} images clés au total; réduis ou simplifie les animations."
        ));
    }
    if total_nodes > MAX_MOTION_RENDER_NODES {
        return Err(format!(
            "Le motion design dépasse le budget de {MAX_MOTION_RENDER_NODES} objets visuels; réduis les éléments, listes ou profondeurs."
        ));
    }
    Ok(())
}

pub fn validate_motion_budget_for_profile(
    elements: &[MotionElement],
    profile: CreativeCostProfile,
) -> Result<(), String> {
    validate_motion_budget(elements)?;
    let max_depth_layers = profile.max_depth_text_layers();
    for element in elements {
        if let MotionElementStyle::DepthText { depth_px, .. } = &element.style {
            let requested_layers = (depth_px.ceil().max(1.0) as usize).min(MAX_DEPTH_TEXT_LAYERS);
            if requested_layers > max_depth_layers {
                return Err(format!(
                    "Le profil {} limite la profondeur typographique à {max_depth_layers} couches; l’élément « {} » en demande {requested_layers}.",
                    profile.label(),
                    element.label
                ));
            }
        }
    }
    Ok(())
}

fn default_element_position() -> f32 {
    50.0
}

impl MotionElement {
    pub fn kind(&self) -> MotionElementKind {
        self.style.kind()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeTypographyPreset {
    pub font_weight: u16,
    pub line_height: f32,
    pub letter_spacing_px: f32,
    pub title_size_px: f32,
    pub subtitle_size_px: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeMotionPreset {
    pub entry_recipe: String,
    pub exit_recipe: String,
    pub tempo: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeDirectionPreset {
    pub direction_id: String,
    pub title: String,
    pub summary: String,
    pub default_engine: CompositionRenderEngine,
    pub palette: Vec<String>,
    pub typography: CreativeTypographyPreset,
    pub motion: CreativeMotionPreset,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativePackElement {
    pub kind: MotionElementKind,
    pub label: String,
    pub note: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativePack {
    pub pack_id: String,
    pub direction_id: String,
    pub title: String,
    pub summary: String,
    pub elements: Vec<CreativePackElement>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeDemo {
    pub demo_id: String,
    pub pack_id: String,
    pub title: String,
    pub summary: String,
    pub duration_us: i64,
    pub synthetic: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct CreativeCatalog {
    pub schema_version: u32,
    pub source: String,
    pub directions: Vec<CreativeDirectionPreset>,
    pub packs: Vec<CreativePack>,
    pub demos: Vec<CreativeDemo>,
}

pub fn creative_catalog() -> Result<&'static CreativeCatalog, String> {
    static CATALOG: OnceLock<Result<CreativeCatalog, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            serde_json::from_str::<CreativeCatalog>(CATALOG_JSON)
                .map_err(|error| format!("Le catalogue créatif intégré est invalide : {error}"))
                .and_then(|catalog| validate_catalog(&catalog).map(|_| catalog))
        })
        .as_ref()
        .map_err(|error| error.clone())
}

pub fn creative_pack(
    pack_id: &str,
) -> Result<(&'static CreativePack, &'static CreativeDirectionPreset), String> {
    let catalog = creative_catalog()?;
    let pack = catalog
        .packs
        .iter()
        .find(|pack| pack.pack_id == pack_id)
        .ok_or_else(|| format!("Le pack créatif « {pack_id} » est absent du catalogue."))?;
    let direction = catalog
        .directions
        .iter()
        .find(|direction| direction.direction_id == pack.direction_id)
        .ok_or_else(|| {
            format!(
                "Le pack « {} » pointe vers une direction absente du catalogue.",
                pack.pack_id
            )
        })?;
    Ok((pack, direction))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EngineCapabilities {
    pub engine: CompositionRenderEngine,
    /// Rendu des compositions standard disponible (sémantique historique); ne garantit pas le rendu motion.
    pub render_available: bool,
    /// Moteur branché à l’aperçu local du Studio.
    pub preview_available: bool,
    /// Le parcours d’export motion est raccordé pour ce moteur.
    pub motion_export_available: bool,
    /// Types d'éléments que l'agent peut créer dans le modèle de composition.
    pub element_kinds: Vec<MotionElementKind>,
    /// Types effectivement dessinés par le moteur d’aperçu courant.
    pub rendered_element_kinds: Vec<MotionElementKind>,
    /// Techniques visées par le moteur; leur disponibilité réelle est indiquée séparément ci-dessus.
    pub features: Vec<String>,
    pub max_motion_elements_per_composition: usize,
    pub max_motion_keys_per_composition: usize,
    pub max_motion_render_nodes_per_composition: usize,
    pub max_active_motion_elements: usize,
    pub max_active_motion_render_nodes: usize,
    pub max_depth_text_layers: usize,
}

pub fn engine_capabilities(engine: CompositionRenderEngine) -> EngineCapabilities {
    let (element_kinds, rendered_element_kinds, features): (
        &[MotionElementKind],
        &[MotionElementKind],
        &[&str],
    ) = match engine {
        CompositionRenderEngine::PixiWebcodecs => (
            MotionElementKind::ALL.as_slice(),
            MotionElementKind::ALL.as_slice(),
            &[
                "text_treatments",
                "text_decorations",
                "keyframe_animations",
                "motion_elements",
                "audio_sync",
                "webgl2_rendering",
                "webcodecs_encode",
            ],
        ),
        CompositionRenderEngine::Hyperframes => (
            MotionElementKind::ALL.as_slice(),
            MotionElementKind::ALL.as_slice(),
            &[
                "text_treatments",
                "text_decorations",
                "keyframe_animations",
                "motion_elements",
                "audio_sync",
                "html_components",
                "css_3d_typography",
                "deterministic_capture",
            ],
        ),
    };
    EngineCapabilities {
        engine,
        preview_available: true,
        render_available: true,
        motion_export_available: engine == CompositionRenderEngine::Hyperframes,
        element_kinds: element_kinds.to_vec(),
        rendered_element_kinds: rendered_element_kinds.to_vec(),
        features: features
            .iter()
            .map(|feature| (*feature).to_owned())
            .collect(),
        max_motion_elements_per_composition: MAX_MOTION_ELEMENTS,
        max_motion_keys_per_composition: MAX_TOTAL_MOTION_KEYS,
        max_motion_render_nodes_per_composition: MAX_MOTION_RENDER_NODES,
        max_active_motion_elements: 128,
        max_active_motion_render_nodes: 1024,
        max_depth_text_layers: MAX_DEPTH_TEXT_LAYERS,
    }
}

pub fn engine_supports_element(engine: CompositionRenderEngine, kind: MotionElementKind) -> bool {
    engine_capabilities(engine)
        .rendered_element_kinds
        .contains(&kind)
}

pub fn engine_supports_feature(engine: CompositionRenderEngine, feature: &str) -> bool {
    engine_capabilities(engine)
        .features
        .iter()
        .any(|item| item == feature)
}

pub fn validate_creative_direction(direction: &CreativeDirection) -> Result<(), String> {
    check_length(&direction.intention, 2_000, "L’intention créative")?;
    if direction.constraints.len() > 10 {
        return Err("Au plus 10 contraintes éditoriales par direction créative.".into());
    }
    for constraint in &direction.constraints {
        check_length(constraint, 500, "Une contrainte éditoriale")?;
    }
    if let Some(pack_id) = &direction.pack_id {
        creative_pack(pack_id)?;
    }
    Ok(())
}

pub fn validate_motion_element(element: &MotionElement) -> Result<(), String> {
    if element.element_id.trim().is_empty() || element.element_id.len() > 160 {
        return Err(
            "L’identifiant d’un élément de motion design est obligatoire (160 caractères maximum)."
                .into(),
        );
    }
    check_length(&element.label, 160, "Le libellé de l’élément")?;
    if element.label.trim().is_empty() {
        return Err("Le libellé d’un élément de motion design est obligatoire.".into());
    }
    check_length(&element.note, 1_000, "La note de l’élément")?;
    if !element.x_percent.is_finite()
        || !element.y_percent.is_finite()
        || !(0.0..=100.0).contains(&element.x_percent)
        || !(0.0..=100.0).contains(&element.y_percent)
    {
        return Err("La position d’un élément de motion design doit rester dans l’image.".into());
    }
    validate_motion_anchor(&element.anchor)?;
    validate_motion_style(&element.style)?;
    validate_motion_keys(&element.keys, &element.element_id)?;
    Ok(())
}

pub fn validate_motion_anchor(anchor: &MotionAnchor) -> Result<(), String> {
    if anchor.offset_us.unsigned_abs() > 30_000_000 {
        return Err(
            "Le décalage de l’ancrage d’un élément doit rester entre −30 et 30 secondes.".into(),
        );
    }
    match anchor.kind {
        MotionAnchorKind::Clip => {
            if anchor
                .clip_id
                .as_deref()
                .is_none_or(|clip_id| clip_id.trim().is_empty())
            {
                return Err("Un élément ancré à un clip doit désigner ce clip.".into());
            }
        }
        MotionAnchorKind::Passage => {
            if anchor
                .passage_id
                .as_deref()
                .is_none_or(|passage_id| passage_id.trim().is_empty())
            {
                return Err("Un élément ancré à un passage doit désigner ce passage.".into());
            }
        }
        MotionAnchorKind::Token => {
            if anchor
                .token_id
                .as_deref()
                .is_none_or(|token_id| token_id.trim().is_empty())
            {
                return Err("Un élément ancré à un mot doit désigner ce mot.".into());
            }
        }
        MotionAnchorKind::Time => {
            let (Some(start_us), Some(end_us)) = (anchor.start_us, anchor.end_us) else {
                return Err(
                    "Un élément ancré au temps doit fournir un intervalle start_us/end_us.".into(),
                );
            };
            if start_us < 0 || end_us <= start_us || end_us > MAX_COMPOSITION_DURATION_US {
                return Err("L’intervalle temporel d’un élément est invalide.".into());
            }
        }
    }
    Ok(())
}

fn validate_motion_style(style: &MotionElementStyle) -> Result<(), String> {
    match style {
        MotionElementStyle::Frame {
            color_hex,
            width_px,
            padding_px,
            radius_px,
            fill_color_hex,
        } => {
            require_color(color_hex, "Le cadre")?;
            if !in_f32_range(*width_px, 0.0, 64.0)
                || !in_f32_range(*padding_px, 0.0, 512.0)
                || !in_f32_range(*radius_px, 0.0, 256.0)
            {
                return Err("Les dimensions du cadre sont hors limites (largeur 0-64 px, marge 0-512 px, rayon 0-256 px).".into());
            }
            if let Some(fill) = fill_color_hex {
                require_color(fill, "Le remplissage du cadre")?;
            }
        }
        MotionElementStyle::Badge {
            text,
            color_hex,
            text_color_hex,
            font_size_px,
            padding_px,
            radius_px,
            ..
        } => {
            check_length(text, 200, "Le texte du badge")?;
            if text.trim().is_empty() {
                return Err("Le texte du badge est obligatoire.".into());
            }
            require_color(color_hex, "Le badge")?;
            require_color(text_color_hex, "Le texte du badge")?;
            if !in_f32_range(*font_size_px, 8.0, 512.0)
                || !in_f32_range(*padding_px, 0.0, 256.0)
                || !in_f32_range(*radius_px, 0.0, 256.0)
            {
                return Err("Les dimensions du badge sont hors limites (taille 8-512 px, marge 0-256 px, rayon 0-256 px).".into());
            }
        }
        MotionElementStyle::Checklist {
            items,
            text_color_hex,
            font_size_px,
            row_gap_px,
            ..
        } => {
            if items.is_empty() || items.len() > MAX_CHECKLIST_ITEMS {
                return Err(format!(
                    "Une checklist doit contenir de 1 à {MAX_CHECKLIST_ITEMS} lignes."
                ));
            }
            for item in items {
                check_length(&item.text, 200, "Une ligne de checklist")?;
                if item.text.trim().is_empty() {
                    return Err("Une ligne de checklist est vide.".into());
                }
            }
            require_color(text_color_hex, "La checklist")?;
            if !in_f32_range(*font_size_px, 8.0, 512.0) || !in_f32_range(*row_gap_px, 0.0, 256.0) {
                return Err("Les dimensions de la checklist sont hors limites (taille 8-512 px, écart 0-256 px).".into());
            }
        }
        MotionElementStyle::Accent {
            color_hex,
            thickness_px,
            length_percent,
            ..
        } => {
            require_color(color_hex, "L’accent graphique")?;
            if !in_f32_range(*thickness_px, 0.1, 128.0)
                || !in_f32_range(*length_percent, 1.0, 100.0)
            {
                return Err("Les dimensions de l’accent graphique sont hors limites (épaisseur 0,1-128 px, longueur 1-100 %).".into());
            }
        }
        MotionElementStyle::DepthText {
            text,
            font_size_px,
            color_hex,
            extrusion_color_hex,
            depth_px,
            rotation_x_deg,
            rotation_y_deg,
            perspective_px,
        } => {
            check_length(text, 2_000, "Le texte en profondeur")?;
            if text.trim().is_empty() {
                return Err("Le texte en profondeur est obligatoire.".into());
            }
            require_color(color_hex, "Le texte en profondeur")?;
            require_color(extrusion_color_hex, "L’extrusion du texte en profondeur")?;
            if !in_f32_range(*font_size_px, 8.0, 512.0)
                || !in_f32_range(*depth_px, 0.0, 256.0)
                || !in_f32_range(*rotation_x_deg, -80.0, 80.0)
                || !in_f32_range(*rotation_y_deg, -80.0, 80.0)
                || !in_f32_range(*perspective_px, 200.0, 8_000.0)
            {
                return Err(
                    "Les paramètres de profondeur du texte sont hors limites (taille 8-512 px, profondeur 0-256 px, rotations ±80°, perspective 200-8000 px).".into(),
                );
            }
        }
    }
    Ok(())
}

pub fn validate_motion_keys(keys: &[TextAnimationKey], label: &str) -> Result<(), String> {
    if keys.len() > MAX_ELEMENT_KEYS {
        return Err(format!(
            "L’élément « {label} » dépasse la limite de {MAX_ELEMENT_KEYS} images clés."
        ));
    }
    let mut positions = HashSet::new();
    for key in keys {
        if !key.value.is_finite()
            || !positions.insert((key.property, key.frame))
            || !matches!(
                key.interpolation.as_str(),
                "linear" | "hold" | "cubic_bezier"
            )
            || (key.property == TextAnimationProperty::Opacity && !(0.0..=1.0).contains(&key.value))
            || (key.property == TextAnimationProperty::RevealProgress
                && !(0.0..=1.0).contains(&key.value))
            || (matches!(
                key.property,
                TextAnimationProperty::ScaleX | TextAnimationProperty::ScaleY
            ) && !(0.0..=20.0).contains(&key.value))
            || key.frame > 1_000_000
        {
            return Err(format!(
                "Une image clé de l’élément « {label} » est invalide."
            ));
        }
    }
    Ok(())
}

/// Résout l'ancrage d'un élément contre l'état courant de la composition.
pub fn validate_motion_element_against(
    composition: &Composition,
    element: &MotionElement,
) -> Result<(), String> {
    let anchor = &element.anchor;
    let anchor_exists = match anchor.kind {
        MotionAnchorKind::Clip => anchor
            .clip_id
            .as_deref()
            .is_some_and(|clip_id| composition.clip_exists(clip_id)),
        MotionAnchorKind::Passage => anchor.passage_id.as_deref().is_some_and(|passage_id| {
            composition
                .text_audio
                .passages
                .iter()
                .any(|passage| passage.passage_id == passage_id)
        }),
        MotionAnchorKind::Token => anchor.token_id.as_deref().is_some_and(|token_id| {
            composition.text_audio.passages.iter().any(|passage| {
                passage
                    .tokens
                    .iter()
                    .any(|token| token.token_id == token_id)
            })
        }),
        MotionAnchorKind::Time => {
            let duration = composition.duration_us();
            anchor
                .start_us
                .zip(anchor.end_us)
                .is_some_and(|(start_us, end_us)| {
                    end_us > start_us && (duration == 0 || end_us <= duration)
                })
        }
    };
    if !anchor_exists {
        return Err(format!(
            "L’ancrage de l’élément « {} » ne peut pas être résolu dans la composition.",
            element.element_id
        ));
    }
    Ok(())
}

fn validate_catalog(catalog: &CreativeCatalog) -> Result<(), String> {
    if catalog.schema_version != CREATIVE_CATALOG_SCHEMA_VERSION {
        return Err(format!(
            "Le catalogue créatif intégré attend le schéma {CREATIVE_CATALOG_SCHEMA_VERSION}."
        ));
    }
    if catalog.directions.is_empty()
        || catalog.directions.len() > MAX_CATALOG_DIRECTIONS
        || catalog.packs.len() > MAX_CATALOG_PACKS
        || catalog.demos.len() > MAX_CATALOG_DEMOS
    {
        return Err("Le catalogue créatif dépasse ses limites de taille.".into());
    }
    check_length(&catalog.source, 160, "La source du catalogue")?;
    let mut direction_ids = HashSet::new();
    for direction in &catalog.directions {
        require_id(&direction.direction_id, "direction_id")?;
        if !direction_ids.insert(direction.direction_id.as_str()) {
            return Err(format!(
                "La direction « {} » est en double dans le catalogue.",
                direction.direction_id
            ));
        }
        check_length(&direction.title, 120, "Le titre d’une direction")?;
        check_length(&direction.summary, 600, "Le résumé d’une direction")?;
        if direction.palette.is_empty() || direction.palette.len() > 8 {
            return Err(format!(
                "La direction « {} » doit déclarer de 1 à 8 couleurs.",
                direction.direction_id
            ));
        }
        for color in &direction.palette {
            require_color(color, "La palette d’une direction")?;
        }
        let typography = &direction.typography;
        if !(100..=900).contains(&typography.font_weight)
            || !in_f32_range(typography.line_height, 0.5, 3.0)
            || !in_f32_range(typography.letter_spacing_px, -100.0, 100.0)
            || !in_f32_range(typography.title_size_px, 8.0, 512.0)
            || !in_f32_range(typography.subtitle_size_px, 8.0, 512.0)
        {
            return Err(format!(
                "La typographie de la direction « {} » est hors limites.",
                direction.direction_id
            ));
        }
        if !MOTION_RECIPES.contains(&direction.motion.entry_recipe.as_str())
            || !MOTION_RECIPES.contains(&direction.motion.exit_recipe.as_str())
            || !MOTION_TEMPOS.contains(&direction.motion.tempo.as_str())
        {
            return Err(format!(
                "Le mouvement de la direction « {} » déclare une recette ou un tempo inconnu.",
                direction.direction_id
            ));
        }
    }
    let mut pack_ids = HashSet::new();
    for pack in &catalog.packs {
        require_id(&pack.pack_id, "pack_id")?;
        if !pack_ids.insert(pack.pack_id.as_str()) {
            return Err(format!(
                "Le pack « {} » est en double dans le catalogue.",
                pack.pack_id
            ));
        }
        if !direction_ids.contains(pack.direction_id.as_str()) {
            return Err(format!(
                "Le pack « {} » pointe vers une direction inconnue.",
                pack.pack_id
            ));
        }
        check_length(&pack.title, 120, "Le titre d’un pack")?;
        check_length(&pack.summary, 600, "Le résumé d’un pack")?;
        if pack.elements.is_empty() || pack.elements.len() > MAX_PACK_ELEMENTS {
            return Err(format!(
                "Le pack « {} » doit déclarer de 1 à {MAX_PACK_ELEMENTS} éléments.",
                pack.pack_id
            ));
        }
        for element in &pack.elements {
            check_length(&element.label, 120, "Le libellé d’un élément de pack")?;
            check_length(&element.note, 600, "La note d’un élément de pack")?;
        }
    }
    let mut demo_ids = HashSet::new();
    for demo in &catalog.demos {
        require_id(&demo.demo_id, "demo_id")?;
        if !demo_ids.insert(demo.demo_id.as_str()) {
            return Err(format!(
                "La démonstration « {} » est en double dans le catalogue.",
                demo.demo_id
            ));
        }
        if !pack_ids.contains(demo.pack_id.as_str()) {
            return Err(format!(
                "La démonstration « {} » pointe vers un pack inconnu.",
                demo.demo_id
            ));
        }
        check_length(&demo.title, 120, "Le titre d’une démonstration")?;
        check_length(&demo.summary, 600, "Le résumé d’une démonstration")?;
        if demo.duration_us <= 0 || demo.duration_us > MAX_COMPOSITION_DURATION_US {
            return Err(format!(
                "La durée de la démonstration « {} » est invalide.",
                demo.demo_id
            ));
        }
        if !demo.synthetic {
            return Err(format!(
                "La démonstration « {} » doit rester synthétique dans cette version.",
                demo.demo_id
            ));
        }
    }
    Ok(())
}

fn require_id(value: &str, name: &str) -> Result<(), String> {
    if value.trim().is_empty() || value.len() > 160 {
        return Err(format!(
            "L’identifiant {name} du catalogue est obligatoire (160 caractères maximum)."
        ));
    }
    Ok(())
}

fn require_color(color: &str, label: &str) -> Result<(), String> {
    if !super::text_audio::valid_text_color(color) {
        return Err(format!(
            "{label} doit utiliser une couleur #RRGGBB ou #RRGGBBAA valide."
        ));
    }
    Ok(())
}

fn in_f32_range(value: f32, minimum: f32, maximum: f32) -> bool {
    value.is_finite() && (minimum..=maximum).contains(&value)
}

fn check_length(text: &str, limit: usize, label: &str) -> Result<(), String> {
    if text.chars().count() > limit {
        Err(format!("{label} dépasse la limite de {limit} caractères."))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_parses_and_passes_validation() {
        let catalog = creative_catalog().expect("catalogue créatif valide");
        assert_eq!(catalog.schema_version, CREATIVE_CATALOG_SCHEMA_VERSION);
        assert!(catalog.directions.len() >= 3);
        let direction_ids = catalog
            .directions
            .iter()
            .map(|direction| direction.direction_id.as_str())
            .collect::<Vec<_>>();
        assert!(direction_ids.contains(&"dynamique"));
        assert!(direction_ids.contains(&"epuree"));
        assert!(direction_ids.contains(&"cinematique"));
    }

    #[test]
    fn every_pack_and_demo_resolves_to_a_declared_direction() {
        let catalog = creative_catalog().unwrap();
        assert!(!catalog.packs.is_empty());
        for pack in &catalog.packs {
            let (_, direction) = creative_pack(&pack.pack_id).unwrap();
            assert_eq!(direction.direction_id, pack.direction_id);
        }
        for demo in &catalog.demos {
            assert!(
                catalog
                    .packs
                    .iter()
                    .any(|pack| pack.pack_id == demo.pack_id)
            );
            assert!(demo.synthetic);
        }
    }

    #[test]
    fn engine_capabilities_cover_all_element_kinds_in_v1() {
        for engine in CompositionRenderEngine::ALL {
            let capabilities = engine_capabilities(engine);
            assert!(capabilities.preview_available);
            assert!(capabilities.render_available);
            assert_eq!(
                capabilities.motion_export_available,
                engine == CompositionRenderEngine::Hyperframes
            );
            let serialized = serde_json::to_value(&capabilities).expect("capabilities JSON");
            assert_eq!(serialized["render_available"], true);
            assert_eq!(serialized["preview_available"], true);
            assert_eq!(
                serialized["motion_export_available"],
                engine == CompositionRenderEngine::Hyperframes
            );
            assert_eq!(
                capabilities.element_kinds.len(),
                MotionElementKind::ALL.len()
            );
            assert_eq!(
                capabilities.rendered_element_kinds.len(),
                MotionElementKind::ALL.len()
            );
            assert!(capabilities.render_available);
            assert!(capabilities.preview_available);
            for kind in MotionElementKind::ALL {
                assert!(engine_supports_element(engine, kind));
            }
            assert!(engine_supports_feature(engine, "keyframe_animations"));
            assert!(engine_supports_feature(engine, "audio_sync"));
        }
        assert!(engine_supports_feature(
            CompositionRenderEngine::Hyperframes,
            "html_components"
        ));
        assert!(engine_supports_feature(
            CompositionRenderEngine::PixiWebcodecs,
            "webgl2_rendering"
        ));
        assert!(!engine_supports_feature(
            CompositionRenderEngine::PixiWebcodecs,
            "unknown_future_feature"
        ));
    }

    #[test]
    fn creative_direction_rejects_unknown_pack() {
        let direction = CreativeDirection {
            intention: "Accroche rapide".into(),
            pack_id: Some("pack-inexistant".into()),
            constraints: Vec::new(),
            ..CreativeDirection::default()
        };
        assert!(validate_creative_direction(&direction).is_err());
        let (pack, _) = creative_pack("dynamique-titres-listes").unwrap();
        let direction = CreativeDirection {
            intention: "Accroche rapide".into(),
            pack_id: Some(pack.pack_id.clone()),
            constraints: vec!["Rester lisible à 540p".into()],
            ..CreativeDirection::default()
        };
        assert!(validate_creative_direction(&direction).is_ok());
    }

    #[test]
    fn legacy_creative_direction_defaults_to_balanced_profile() {
        let direction: CreativeDirection =
            serde_json::from_str(r#"{"intention":"Accroche","pack_id":null,"constraints":[]}"#)
                .unwrap();
        assert_eq!(direction.cost_profile, CreativeCostProfile::Balanced);
        assert_eq!(CreativeCostProfile::Light.preview_short_side_px(), 360);
        assert_eq!(CreativeCostProfile::Balanced.preview_short_side_px(), 450);
        assert_eq!(CreativeCostProfile::Cinematic.preview_short_side_px(), 540);
    }

    #[test]
    fn cost_profile_rejects_depth_text_above_its_layer_budget() {
        let element = MotionElement {
            element_id: "depth-title".into(),
            label: "Titre en profondeur".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Time,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(0),
                end_us: Some(1_000_000),
                offset_us: 0,
            },
            style: MotionElementStyle::DepthText {
                text: "Élan".into(),
                font_size_px: 64.0,
                color_hex: "#FFFFFF".into(),
                extrusion_color_hex: "#111111".into(),
                depth_px: 3.0,
                rotation_x_deg: 0.0,
                rotation_y_deg: 0.0,
                perspective_px: 1_200.0,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        };
        assert!(
            validate_motion_budget_for_profile(&[element.clone()], CreativeCostProfile::Light)
                .unwrap_err()
                .contains("limite la profondeur typographique à 2 couches")
        );
        assert!(
            validate_motion_budget_for_profile(&[element], CreativeCostProfile::Balanced).is_ok()
        );
    }

    #[test]
    fn motion_element_validation_rejects_bad_style_and_keys() {
        let element = |style| MotionElement {
            element_id: "element-1".into(),
            label: "Badge".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Time,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(0),
                end_us: Some(1_000_000),
                offset_us: 0,
            },
            style,
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        };
        let badge = MotionElementStyle::Badge {
            text: "Nouveau".into(),
            color_hex: "#FF6B6B".into(),
            text_color_hex: "#101014".into(),
            font_size_px: 48.0,
            padding_px: 12.0,
            radius_px: 8.0,
            corner: BadgeCorner::TopRight,
        };
        assert!(validate_motion_element(&element(badge)).is_ok());
        let invalid_badge = MotionElementStyle::Badge {
            text: "Nouveau".into(),
            color_hex: "#FF6B6B".into(),
            text_color_hex: "#101014".into(),
            font_size_px: 4.0,
            padding_px: 12.0,
            radius_px: 8.0,
            corner: BadgeCorner::TopRight,
        };
        assert!(validate_motion_element(&element(invalid_badge)).is_err());
        let depth = MotionElementStyle::DepthText {
            text: "Chapitre".into(),
            font_size_px: 128.0,
            color_hex: "#E8E4D8".into(),
            extrusion_color_hex: "#0B0B10".into(),
            depth_px: 24.0,
            rotation_x_deg: 8.0,
            rotation_y_deg: -12.0,
            perspective_px: 1_200.0,
        };
        assert!(validate_motion_element(&element(depth.clone())).is_ok());
        let mut keyed = element(depth);
        keyed.keys = vec![TextAnimationKey {
            property: TextAnimationProperty::Opacity,
            frame: 0,
            value: 1.5,
            interpolation: "linear".into(),
        }];
        assert!(validate_motion_element(&keyed).is_err());
    }

    fn sample_anchor(kind: MotionAnchorKind) -> MotionAnchor {
        MotionAnchor {
            kind,
            clip_id: None,
            passage_id: None,
            token_id: None,
            start_us: None,
            end_us: None,
            offset_us: 0,
        }
    }

    #[test]
    fn motion_anchor_rejects_minimum_signed_offset_without_overflow() {
        let mut anchor = sample_anchor(MotionAnchorKind::Clip);
        anchor.clip_id = Some("clip-1".into());
        anchor.offset_us = i64::MIN;
        assert!(validate_motion_anchor(&anchor).is_err());
    }

    #[test]
    fn motion_time_anchor_cannot_exceed_composition_duration() {
        let mut anchor = sample_anchor(MotionAnchorKind::Time);
        anchor.start_us = Some(0);
        anchor.end_us = Some(MAX_COMPOSITION_DURATION_US + 1);
        assert!(validate_motion_anchor(&anchor).is_err());
    }

    fn sample_frame_element(anchor: MotionAnchor) -> MotionElement {
        MotionElement {
            element_id: "element-1".into(),
            label: "Cadre".into(),
            anchor,
            style: MotionElementStyle::Frame {
                color_hex: "#101014".into(),
                width_px: 4.0,
                padding_px: 24.0,
                radius_px: 12.0,
                fill_color_hex: None,
            },
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        }
    }

    #[test]
    fn motion_anchor_against_composition_resolves_known_references() {
        use crate::editing_studio::{
            PassageReviewState, TextAlignment, TextClip, TextPassage, TimingSource,
        };
        let mut composition = Composition::blank("project", "Ancrage éléments");
        composition.text_clips.push(TextClip {
            clip_id: "title".into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 48.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 50.0,
            alignment: TextAlignment::Center,
            bold: false,
        });
        composition.text_audio.passages.push(TextPassage {
            passage_id: "p1".into(),
            text: "Un passage".into(),
            script_start_char: None,
            script_end_char: None,
            start_us: 0,
            end_us: 1_000_000,
            timing_source: TimingSource::Estimated,
            intent: String::new(),
            accents: Vec::new(),
            placement_notes: String::new(),
            review_state: PassageReviewState::ToPrepare,
            linked_clip_ids: Vec::new(),
            tokens: Vec::new(),
            source_outdated: false,
            timeline_outdated: false,
            timeline_changed_clip_ids: Vec::new(),
        });

        let mut clip_anchored = sample_frame_element(sample_anchor(MotionAnchorKind::Clip));
        clip_anchored.anchor.clip_id = Some("title".into());
        assert!(validate_motion_element_against(&composition, &clip_anchored).is_ok());

        let mut missing_clip = sample_frame_element(sample_anchor(MotionAnchorKind::Clip));
        missing_clip.anchor.clip_id = Some("absent".into());
        assert!(validate_motion_element_against(&composition, &missing_clip).is_err());

        let mut passage_anchored = sample_frame_element(sample_anchor(MotionAnchorKind::Passage));
        passage_anchored.anchor.passage_id = Some("p1".into());
        assert!(validate_motion_element_against(&composition, &passage_anchored).is_ok());

        let mut missing_passage = sample_frame_element(sample_anchor(MotionAnchorKind::Passage));
        missing_passage.anchor.passage_id = Some("absent".into());
        assert!(validate_motion_element_against(&composition, &missing_passage).is_err());

        let mut token_anchored = sample_frame_element(sample_anchor(MotionAnchorKind::Token));
        token_anchored.anchor.token_id = Some("absent".into());
        assert!(validate_motion_element_against(&composition, &token_anchored).is_err());

        let mut time_anchored = sample_frame_element(sample_anchor(MotionAnchorKind::Time));
        time_anchored.anchor.start_us = Some(0);
        time_anchored.anchor.end_us = Some(1_000_000);
        assert!(validate_motion_element_against(&composition, &time_anchored).is_ok());

        let mut out_of_range = sample_frame_element(sample_anchor(MotionAnchorKind::Time));
        out_of_range.anchor.start_us = Some(0);
        out_of_range.anchor.end_us = Some(9_000_000);
        assert!(validate_motion_element_against(&composition, &out_of_range).is_err());
    }

    #[test]
    fn motion_budget_rejects_aggregate_key_node_and_element_overages() {
        let element = |element_id: String, style: MotionElementStyle| MotionElement {
            element_id,
            label: "Élément de budget".into(),
            anchor: MotionAnchor {
                kind: MotionAnchorKind::Time,
                clip_id: None,
                passage_id: None,
                token_id: None,
                start_us: Some(0),
                end_us: Some(1_000_000),
                offset_us: 0,
            },
            style,
            x_percent: 50.0,
            y_percent: 50.0,
            keys: Vec::new(),
            note: String::new(),
        };
        let accent = || MotionElementStyle::Accent {
            shape: AccentShape::Line,
            color_hex: "#FFFFFF".into(),
            thickness_px: 2.0,
            length_percent: 20.0,
        };
        let mut keyed = element("keys".into(), accent());
        keyed.keys = (0..=MAX_TOTAL_MOTION_KEYS)
            .map(|frame| TextAnimationKey {
                property: TextAnimationProperty::Opacity,
                frame: frame as u32,
                value: 1.0,
                interpolation: "linear".into(),
            })
            .collect();
        assert!(
            validate_motion_budget(&[keyed])
                .unwrap_err()
                .contains("images clés au total")
        );

        let checklist = MotionElementStyle::Checklist {
            items: vec![
                MotionChecklistItem {
                    text: "Étape".into(),
                    done: false
                };
                20
            ],
            marker: ChecklistMarker::Check,
            text_color_hex: "#FFFFFF".into(),
            font_size_px: 24.0,
            row_gap_px: 4.0,
        };
        let checklists = (0..68)
            .map(|index| element(format!("list-{index}"), checklist.clone()))
            .collect::<Vec<_>>();
        assert!(
            validate_motion_budget(&checklists)
                .unwrap_err()
                .contains("objets visuels")
        );

        let too_many = (0..=MAX_MOTION_ELEMENTS)
            .map(|index| element(format!("accent-{index}"), accent()))
            .collect::<Vec<_>>();
        assert!(
            validate_motion_budget(&too_many)
                .unwrap_err()
                .contains("éléments motion")
        );
    }
}
