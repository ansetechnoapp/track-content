use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::sync::OnceLock;

use super::composition::{
    Composition, DEFAULT_TRACK_ID, MAX_COMPOSITION_DURATION_US, TextAlignment, TextClip,
};
use super::text_audio::{
    BackgroundStyle, FrameStyle, TextAnimation, TextAnimationKey, TextAnimationProperty,
    TextAnimationTarget, TextAudioEdit, TextRecipe, TextTreatment,
};

const CATALOG_JSON: &str =
    include_str!("../../resources/editing-studio/text-motion-templates.json");
const GUIDE_MARKDOWN: &str =
    include_str!("../../resources/editing-studio/text-motion-templates.md");

const SKILL_KINETIC_WORD_JSON: &str =
    include_str!("../../resources/editing-studio/skills/kinetic_word_2d.json");
const SKILL_KINETIC_WORD_MD: &str =
    include_str!("../../resources/editing-studio/skills/kinetic_word_2d.md");

const SKILL_FRAMED_CARD_JSON: &str =
    include_str!("../../resources/editing-studio/skills/framed_card.json");
const SKILL_FRAMED_CARD_MD: &str =
    include_str!("../../resources/editing-studio/skills/framed_card.md");

const SKILL_SEQUENCED_LIST_JSON: &str =
    include_str!("../../resources/editing-studio/skills/sequenced_list.json");
const SKILL_SEQUENCED_LIST_MD: &str =
    include_str!("../../resources/editing-studio/skills/sequenced_list.md");

const SKILL_SPLIT_SCREEN_TITLE_JSON: &str =
    include_str!("../../resources/editing-studio/skills/split_screen_title.json");
const SKILL_SPLIT_SCREEN_TITLE_MD: &str =
    include_str!("../../resources/editing-studio/skills/split_screen_title.md");

const SKILL_AUDIO_EXPRESSIVE_TAGS_JSON: &str =
    include_str!("../../resources/editing-studio/skills/audio_expressive_tags.json");
const SKILL_AUDIO_EXPRESSIVE_TAGS_MD: &str =
    include_str!("../../resources/editing-studio/skills/audio_expressive_tags.md");

const SKILL_STAGE_DIRECTOR_25D_JSON: &str =
    include_str!("../../resources/editing-studio/skills/stage_director_25d_worlds.json");
const SKILL_STAGE_DIRECTOR_25D_MD: &str =
    include_str!("../../resources/editing-studio/skills/stage_director_25d_worlds.md");

const SKILL_AUTO_CAPTIONS_JSON: &str =
    include_str!("../../resources/editing-studio/skills/auto_captions_transcript_edit.json");
const SKILL_AUTO_CAPTIONS_MD: &str =
    include_str!("../../resources/editing-studio/skills/auto_captions_transcript_edit.md");

const SKILL_DUO_DIALOGUE_SCRIPT_JSON: &str =
    include_str!("../../resources/editing-studio/skills/duo_dialogue_script.json");
const SKILL_DUO_DIALOGUE_SCRIPT_MD: &str =
    include_str!("../../resources/editing-studio/skills/duo_dialogue_script.md");

const SKILL_MOTION_CRAFT_GRAMMAR_JSON: &str =
    include_str!("../../resources/editing-studio/skills/motion_craft_grammar.json");
const SKILL_MOTION_CRAFT_GRAMMAR_MD: &str =
    include_str!("../../resources/editing-studio/skills/motion_craft_grammar.md");

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MotionSkillItem {
    pub id: String,
    pub name_fr: String,
    pub category_fr: String,
    pub summary_fr: String,
    pub intent_fr: String,
    pub use_when_fr: String,
    #[serde(default)]
    pub not_when_fr: String,
    #[serde(default)]
    pub entry_command: String,
    pub prompt_template_fr: String,
    pub markdown_guide: String,
    pub json_filename: String,
    pub md_filename: String,
    #[serde(default)]
    pub is_user_managed: bool,
}

#[derive(Deserialize)]
struct RawSkillJson {
    id: String,
    name_fr: String,
    category_fr: String,
    summary_fr: String,
    intent_fr: String,
    use_when_fr: String,
    #[serde(default)]
    not_when_fr: String,
    #[serde(default)]
    entry_command: String,
    prompt_template_fr: String,
}

pub fn motion_skills_catalog() -> Vec<MotionSkillItem> {
    let embedded = [
        (
            SKILL_KINETIC_WORD_JSON,
            SKILL_KINETIC_WORD_MD,
            "kinetic_word_2d.json",
            "kinetic_word_2d.md",
        ),
        (
            SKILL_FRAMED_CARD_JSON,
            SKILL_FRAMED_CARD_MD,
            "framed_card.json",
            "framed_card.md",
        ),
        (
            SKILL_SEQUENCED_LIST_JSON,
            SKILL_SEQUENCED_LIST_MD,
            "sequenced_list.json",
            "sequenced_list.md",
        ),
        (
            SKILL_SPLIT_SCREEN_TITLE_JSON,
            SKILL_SPLIT_SCREEN_TITLE_MD,
            "split_screen_title.json",
            "split_screen_title.md",
        ),
        (
            SKILL_AUDIO_EXPRESSIVE_TAGS_JSON,
            SKILL_AUDIO_EXPRESSIVE_TAGS_MD,
            "audio_expressive_tags.json",
            "audio_expressive_tags.md",
        ),
        (
            SKILL_STAGE_DIRECTOR_25D_JSON,
            SKILL_STAGE_DIRECTOR_25D_MD,
            "stage_director_25d_worlds.json",
            "stage_director_25d_worlds.md",
        ),
        (
            SKILL_AUTO_CAPTIONS_JSON,
            SKILL_AUTO_CAPTIONS_MD,
            "auto_captions_transcript_edit.json",
            "auto_captions_transcript_edit.md",
        ),
        (
            SKILL_DUO_DIALOGUE_SCRIPT_JSON,
            SKILL_DUO_DIALOGUE_SCRIPT_MD,
            "duo_dialogue_script.json",
            "duo_dialogue_script.md",
        ),
        (
            SKILL_MOTION_CRAFT_GRAMMAR_JSON,
            SKILL_MOTION_CRAFT_GRAMMAR_MD,
            "motion_craft_grammar.json",
            "motion_craft_grammar.md",
        ),
    ];
    let mut skills = Vec::new();
    for (json_str, md_str, json_name, md_name) in embedded {
        if let Ok(raw) = serde_json::from_str::<RawSkillJson>(json_str) {
            skills.push(MotionSkillItem {
                id: raw.id,
                name_fr: raw.name_fr,
                category_fr: raw.category_fr,
                summary_fr: raw.summary_fr,
                intent_fr: raw.intent_fr,
                use_when_fr: raw.use_when_fr,
                not_when_fr: raw.not_when_fr,
                entry_command: raw.entry_command,
                prompt_template_fr: raw.prompt_template_fr,
                markdown_guide: md_str.to_string(),
                json_filename: json_name.to_string(),
                md_filename: md_name.to_string(),
                is_user_managed: false,
            });
        }
    }
    if let Ok(entries) = std::fs::read_dir("resources/editing-studio/skills").or_else(|_| {
        std::fs::read_dir("backend/desktop/resources/editing-studio/skills")
    }) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if skills.iter().any(|s| s.id == stem) {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path)
                    && let Ok(raw) = serde_json::from_str::<RawSkillJson>(&content)
                {
                    let md_path = path.with_extension("md");
                    let md_content = std::fs::read_to_string(&md_path).unwrap_or_default();
                    skills.push(MotionSkillItem {
                        id: raw.id,
                        name_fr: raw.name_fr,
                        category_fr: raw.category_fr,
                        summary_fr: raw.summary_fr,
                        intent_fr: raw.intent_fr,
                        use_when_fr: raw.use_when_fr,
                        not_when_fr: raw.not_when_fr,
                        entry_command: raw.entry_command,
                        prompt_template_fr: raw.prompt_template_fr,
                        markdown_guide: md_content,
                        json_filename: format!("{stem}.json"),
                        md_filename: format!("{stem}.md"),
                        is_user_managed: false,
                    });
                }
            }
        }
    }
    skills
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TextMotionTemplateCatalog {
    pub schema_version: u32,
    pub catalogue_id: String,
    pub title_fr: String,
    pub render_contract: String,
    pub templates: Vec<TextMotionTemplateDefinition>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TextMotionTemplateDefinition {
    pub id: String,
    pub version: u32,
    pub name_fr: String,
    pub summary_fr: String,
    pub intent_fr: String,
    pub use_when_fr: String,
    pub choreography_fr: Vec<String>,
    pub resolver: String,
    pub input_schema: Value,
    pub outputs: Vec<String>,
    pub qualification: String,
    pub defaults: Value,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct MotionTemplateParameters {
    #[serde(default)]
    passage_id: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    items: Option<Vec<String>>,
    #[serde(default)]
    token_id: Option<String>,
    #[serde(default)]
    start_us: Option<i64>,
    #[serde(default)]
    duration_us: Option<i64>,
    #[serde(default)]
    track_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KineticDefaults {
    font_size_px: f32,
    text_color_hex: String,
    accent_color_hex: String,
    x_percent: f32,
    y_percent: f32,
    entry_duration_frames: u32,
    exit_duration_frames: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CardDefaults {
    font_size_px: f32,
    text_color_hex: String,
    accent_color_hex: String,
    panel_color_hex: String,
    x_percent: f32,
    y_percent: f32,
    entry_duration_frames: u32,
    exit_duration_frames: u32,
    frame_width_px: f32,
    frame_padding_px: f32,
    frame_radius_px: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListDefaults {
    font_size_px: f32,
    accent_colors_hex: Vec<String>,
    panel_color_hex: String,
    x_percent: f32,
    center_y_percent: f32,
    row_step_percent: f32,
    stagger_us: i64,
    minimum_row_duration_us: i64,
    entry_duration_frames: u32,
    exit_duration_frames: u32,
    frame_width_px: f32,
    frame_padding_px: f32,
    frame_radius_px: f32,
    maximum_items: usize,
}

fn defaults<T: DeserializeOwned>(value: &Value) -> Result<T, String> {
    serde_json::from_value(value.clone())
        .map_err(|error| format!("Les valeurs par défaut du modèle sont invalides : {error}"))
}

fn parsed_catalog() -> Result<&'static TextMotionTemplateCatalog, String> {
    static CATALOG: OnceLock<Result<TextMotionTemplateCatalog, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            let catalog: TextMotionTemplateCatalog =
                serde_json::from_str(CATALOG_JSON).map_err(|error| {
                    format!("Le catalogue des effets de texte animé est invalide : {error}")
                })?;
            if catalog.schema_version != 2 || catalog.templates.is_empty() {
                return Err("Le catalogue v2 doit déclarer au moins un modèle exécutable.".into());
            }
            let mut ids = std::collections::HashSet::new();
            if catalog
                .templates
                .iter()
                .any(|template| template.id.trim().is_empty() || !ids.insert(template.id.as_str()))
            {
                return Err(
                    "Les identifiants des effets de texte animé doivent être uniques.".into(),
                );
            }
            for template in &catalog.templates {
                if template.version == 0
                    || template.input_schema["$schema"]
                        != "https://json-schema.org/draft/2020-12/schema"
                    || template.input_schema["type"] != "object"
                    || template.input_schema["additionalProperties"] != false
                    || !template.input_schema["properties"].is_object()
                {
                    return Err(format!(
                        "Le contrat JSON Schema du modèle « {} » est incomplet.",
                        template.id
                    ));
                }
                match template.resolver.as_str() {
                    "kinetic_word_2d" => {
                        let _: KineticDefaults = defaults(&template.defaults)?;
                    }
                    "framed_card" => {
                        let _: CardDefaults = defaults(&template.defaults)?;
                    }
                    "sequenced_list" => {
                        let _: ListDefaults = defaults(&template.defaults)?;
                    }
                    resolver => {
                        return Err(format!(
                            "Le résolveur « {resolver} » du modèle « {} » n’est pas disponible.",
                            template.id
                        ));
                    }
                }
            }
            Ok(catalog)
        })
        .as_ref()
        .map_err(Clone::clone)
}

#[allow(dead_code)]
pub fn text_motion_template_catalog() -> Result<&'static TextMotionTemplateCatalog, String> {
    parsed_catalog()
}

pub fn text_motion_template_catalog_json() -> Result<Value, String> {
    serde_json::to_value(parsed_catalog()?)
        .map_err(|error| format!("Impossible de sérialiser le catalogue des modèles : {error}"))
}

pub fn text_motion_template_guide_markdown() -> &'static str {
    GUIDE_MARKDOWN
}

pub fn apply_motion_template(
    composition: &mut Composition,
    template_id: &str,
    parameters: &Value,
    instance_id: Option<&str>,
) -> Result<Value, String> {
    let catalog = parsed_catalog()?;
    let template = catalog
        .templates
        .iter()
        .find(|template| template.id == template_id)
        .ok_or_else(|| format!("L’effet de texte animé « {template_id} » n’existe pas."))?;
    let parameters: MotionTemplateParameters =
        serde_json::from_value(parameters.clone()).map_err(|error| {
            format!(
                "Paramètres invalides pour « {} » : {error}",
                template.name_fr
            )
        })?;
    let instance_id = match instance_id {
        Some(id) => validate_instance_id(id)?.to_owned(),
        None => uuid::Uuid::new_v4().simple().to_string(),
    };

    let mut candidate = composition.clone();
    let ids = match template.resolver.as_str() {
        "kinetic_word_2d" => apply_kinetic_word(
            &mut candidate,
            &parameters,
            &instance_id,
            defaults(&template.defaults)?,
        )?,
        "framed_card" => apply_framed_card(
            &mut candidate,
            &parameters,
            &instance_id,
            defaults(&template.defaults)?,
        )?,
        "sequenced_list" => apply_sequenced_list(
            &mut candidate,
            &parameters,
            &instance_id,
            defaults(&template.defaults)?,
        )?,
        resolver => return Err(format!("Le résolveur « {resolver} » n’est pas disponible.")),
    };
    candidate.validate()?;
    *composition = candidate;
    Ok(json!({
        "template_id": template.id,
        "template_version": template.version,
        "instance_id": instance_id,
        "clip_ids": ids,
        "created": true
    }))
}

fn apply_kinetic_word(
    composition: &mut Composition,
    parameters: &MotionTemplateParameters,
    instance_id: &str,
    defaults: KineticDefaults,
) -> Result<Vec<String>, String> {
    let target = resolve_target(composition, parameters, true)?;
    reject_list_items(parameters)?;
    let clip = build_clip(
        composition,
        &target,
        format!("text-motion-{instance_id}-01"),
        target.text.clone(),
        defaults.font_size_px,
        &defaults.text_color_hex,
        defaults.x_percent,
        defaults.y_percent,
    )?;
    let treatment = TextTreatment::neutral_for_clip(&clip.clip_id);
    add_clip(composition, clip.clone(), treatment)?;
    let token_target = target
        .token_id
        .clone()
        .map(|id| (TextAnimationTarget::Token, id));
    add_animation(
        composition,
        &clip,
        TextRecipe::Slide,
        TextAnimationTarget::Block,
        None,
        defaults.entry_duration_frames,
        defaults.exit_duration_frames,
        72.0,
    )?;
    add_animation(
        composition,
        &clip,
        TextRecipe::Fade,
        TextAnimationTarget::Block,
        None,
        defaults.entry_duration_frames,
        defaults.exit_duration_frames,
        1.0,
    )?;
    if let Some((target_kind, token_id)) = token_target {
        composition.apply_text_audio_edit(&TextAudioEdit::SetDecoration {
            decoration: super::text_audio::TextDecoration {
                decoration_id: uuid::Uuid::new_v4().to_string(),
                clip_id: clip.clip_id.clone(),
                kind: super::text_audio::TextDecorationKind::Underline,
                token_ids: vec![token_id.clone()],
                color_hex: defaults.accent_color_hex,
                thickness_px: 3.0,
                offset_px: 4.0,
            },
        })?;
        add_pulse_animation(
            composition,
            &clip,
            target_kind,
            Some(token_id),
            defaults.entry_duration_frames,
        )?;
    }
    link_to_passage(
        composition,
        target.passage_id.as_deref(),
        &[clip.clip_id.clone()],
    )?;
    Ok(vec![clip.clip_id])
}

fn apply_framed_card(
    composition: &mut Composition,
    parameters: &MotionTemplateParameters,
    instance_id: &str,
    defaults: CardDefaults,
) -> Result<Vec<String>, String> {
    let target = resolve_target(composition, parameters, true)?;
    reject_list_items(parameters)?;
    if parameters.token_id.is_some() {
        return Err(
            "La carte encadrée anime le bloc entier; elle n’accepte pas de token cible.".into(),
        );
    }
    let clip = build_clip(
        composition,
        &target,
        format!("text-motion-{instance_id}-01"),
        target.text.clone(),
        defaults.font_size_px,
        &defaults.text_color_hex,
        defaults.x_percent,
        defaults.y_percent,
    )?;
    let mut treatment = TextTreatment::neutral_for_clip(&clip.clip_id);
    treatment.max_width_percent = 78.0;
    treatment.background = Some(BackgroundStyle {
        color_hex: defaults.panel_color_hex,
        padding_x_px: defaults.frame_padding_px,
        padding_y_px: defaults.frame_padding_px,
        radius_px: defaults.frame_radius_px,
    });
    treatment.frame = Some(FrameStyle {
        color_hex: defaults.accent_color_hex,
        width_px: defaults.frame_width_px,
        padding_px: defaults.frame_padding_px,
        radius_px: defaults.frame_radius_px,
    });
    add_clip(composition, clip.clone(), treatment)?;
    add_animation(
        composition,
        &clip,
        TextRecipe::Slide,
        TextAnimationTarget::Block,
        None,
        defaults.entry_duration_frames,
        defaults.exit_duration_frames,
        48.0,
    )?;
    add_animation(
        composition,
        &clip,
        TextRecipe::Fade,
        TextAnimationTarget::Block,
        None,
        defaults.entry_duration_frames,
        defaults.exit_duration_frames,
        1.0,
    )?;
    link_to_passage(
        composition,
        target.passage_id.as_deref(),
        &[clip.clip_id.clone()],
    )?;
    Ok(vec![clip.clip_id])
}

fn apply_sequenced_list(
    composition: &mut Composition,
    parameters: &MotionTemplateParameters,
    instance_id: &str,
    defaults: ListDefaults,
) -> Result<Vec<String>, String> {
    if parameters.text.is_some() {
        return Err(
            "La liste attend des lignes distinctes dans « items », pas un champ « text ».".into(),
        );
    }
    if parameters.token_id.is_some() {
        return Err("Un token isolé ne peut pas servir de cible à une liste séquencée.".into());
    }
    let target = resolve_target(composition, parameters, false)?;
    let items = parameters
        .items
        .as_ref()
        .ok_or("Ajoute les éléments dans le champ « items ».")?;
    let items = items
        .iter()
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect::<Vec<_>>();
    if !(2..=defaults.maximum_items).contains(&items.len()) || items.len() > 8 {
        return Err("Une liste séquencée contient de 2 à 8 lignes non vides.".into());
    }
    if items.iter().any(|item| item.chars().count() > 20_000) {
        return Err("Chaque ligne de la liste est limitée à 20 000 caractères.".into());
    }
    let available = target.duration_us;
    let minimum_total = (items.len() as i64).saturating_mul(defaults.minimum_row_duration_us);
    if available < minimum_total {
        return Err("La durée du passage est trop courte pour laisser lire chaque ligne.".into());
    }
    let stagger_us = defaults.stagger_us.min(
        (available / items.len() as i64)
            .saturating_sub(100_000)
            .max(0),
    );
    if defaults.accent_colors_hex.is_empty() {
        return Err("La liste doit définir au moins une couleur d’accent.".into());
    }
    let total_items = items.len();
    let mut clip_ids = Vec::with_capacity(items.len());
    for (index, text) in items.into_iter().enumerate() {
        let item_start_us = target.start_us + stagger_us.saturating_mul(index as i64);
        let item_duration_us = target.start_us + target.duration_us - item_start_us;
        if item_duration_us < defaults.minimum_row_duration_us {
            return Err(
                "La durée est trop courte pour conserver la dernière ligne à l’écran.".into(),
            );
        }
        let row_y = defaults.center_y_percent
            + (index as f32 - (total_items as f32 - 1.0) / 2.0) * defaults.row_step_percent;
        let clip = TextClip {
            clip_id: format!("text-motion-{instance_id}-{:02}", index + 1),
            track_id: target.track_id.clone(),
            start_us: item_start_us,
            duration_us: item_duration_us,
            text,
            font_size_px: defaults.font_size_px,
            color_hex: defaults.accent_colors_hex[index % defaults.accent_colors_hex.len()].clone(),
            x_percent: defaults.x_percent,
            y_percent: row_y.clamp(12.0, 88.0),
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        };
        let mut treatment = TextTreatment::neutral_for_clip(&clip.clip_id);
        treatment.max_width_percent = 84.0;
        treatment.background = Some(BackgroundStyle {
            color_hex: defaults.panel_color_hex.clone(),
            padding_x_px: defaults.frame_padding_px,
            padding_y_px: defaults.frame_padding_px,
            radius_px: defaults.frame_radius_px,
        });
        treatment.frame = Some(FrameStyle {
            color_hex: defaults.accent_colors_hex[index % defaults.accent_colors_hex.len()].clone(),
            width_px: defaults.frame_width_px,
            padding_px: defaults.frame_padding_px,
            radius_px: defaults.frame_radius_px,
        });
        add_clip(composition, clip.clone(), treatment)?;
        add_animation(
            composition,
            &clip,
            TextRecipe::Slide,
            TextAnimationTarget::Block,
            None,
            defaults.entry_duration_frames,
            defaults.exit_duration_frames,
            32.0,
        )?;
        add_animation(
            composition,
            &clip,
            TextRecipe::Fade,
            TextAnimationTarget::Block,
            None,
            defaults.entry_duration_frames,
            defaults.exit_duration_frames,
            1.0,
        )?;
        clip_ids.push(clip.clip_id);
    }
    link_to_passage(composition, target.passage_id.as_deref(), &clip_ids)?;
    Ok(clip_ids)
}

#[derive(Clone)]
struct ResolvedTarget {
    passage_id: Option<String>,
    text: String,
    token_id: Option<String>,
    start_us: i64,
    duration_us: i64,
    track_id: String,
}

fn resolve_target(
    composition: &Composition,
    parameters: &MotionTemplateParameters,
    text_required: bool,
) -> Result<ResolvedTarget, String> {
    let passage = match parameters.passage_id.as_deref() {
        Some(id) => Some(
            composition
                .text_audio
                .passages
                .iter()
                .find(|passage| passage.passage_id == id)
                .ok_or_else(|| {
                    format!("Le passage « {id} » n’existe pas dans cette composition.")
                })?,
        ),
        None => None,
    };
    if passage.is_none() && (parameters.start_us.is_none() || parameters.duration_us.is_none()) {
        return Err(
            "Pour un texte indépendant, fournis le départ et la durée en microsecondes.".into(),
        );
    }
    if parameters.start_us.is_some() != parameters.duration_us.is_some() {
        return Err("Le départ et la durée doivent être fournis ensemble.".into());
    }
    let text = parameters
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .or_else(|| passage.map(|passage| passage.text.as_str()))
        .unwrap_or_default()
        .trim()
        .to_owned();
    if text.is_empty() && text_required {
        return Err("Sélectionne un passage ou fournis un texte pour ce modèle.".into());
    }
    if text.chars().count() > 20_000 {
        return Err("Le texte du modèle dépasse 20 000 caractères.".into());
    }
    let start_us = parameters
        .start_us
        .unwrap_or_else(|| passage.map_or(0, |value| value.start_us));
    let duration_us = parameters.duration_us.unwrap_or_else(|| {
        passage.map_or(3_500_000, |value| {
            value.end_us.saturating_sub(value.start_us)
        })
    });
    if start_us < 0
        || duration_us <= 0
        || duration_us > MAX_COMPOSITION_DURATION_US
        || start_us.saturating_add(duration_us) > MAX_COMPOSITION_DURATION_US
    {
        return Err("Le départ et la durée du modèle sont hors limites.".into());
    }
    if passage.is_some_and(|passage| {
        start_us < passage.start_us || start_us.saturating_add(duration_us) > passage.end_us
    }) {
        return Err("Le texte lié doit rester dans la durée du passage sélectionné.".into());
    }
    if let Some(token_id) = parameters.token_id.as_deref() {
        let Some(passage) = passage else {
            return Err("Un token animé doit appartenir à un passage existant.".into());
        };
        if text != passage.text.trim() {
            return Err("Un accent mot à mot exige le texte exact du passage pour garder les repères alignés.".into());
        }
        if !passage
            .tokens
            .iter()
            .any(|token| token.token_id == token_id)
        {
            return Err("Le token demandé n’appartient pas au passage sélectionné.".into());
        }
    }
    let track_id = parameters
        .track_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            composition
                .tracks
                .iter()
                .find(|track| track.track_id == DEFAULT_TRACK_ID && track.visible && !track.locked)
                .or_else(|| {
                    composition
                        .tracks
                        .iter()
                        .find(|track| track.visible && !track.locked)
                })
                .map(|track| track.track_id.clone())
        })
        .ok_or("Aucune piste visible et déverrouillée ne peut recevoir le texte.")?;
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == track_id)
        .ok_or("La piste choisie n’existe pas dans cette composition.")?;
    if track.locked || !track.visible {
        return Err("La piste choisie est verrouillée ou masquée.".into());
    }
    let accent_token_id = passage
        .filter(|passage| text == passage.text.trim())
        .and_then(|passage| {
            passage
                .accents
                .iter()
                .flat_map(|accent| accent.token_ids.iter())
                .find(|token_id| {
                    passage
                        .tokens
                        .iter()
                        .any(|token| &token.token_id == *token_id)
                })
                .cloned()
        });
    Ok(ResolvedTarget {
        passage_id: passage.map(|passage| passage.passage_id.clone()),
        text,
        token_id: if text_required {
            parameters.token_id.clone().or(accent_token_id)
        } else {
            None
        },
        start_us,
        duration_us,
        track_id,
    })
}

fn reject_list_items(parameters: &MotionTemplateParameters) -> Result<(), String> {
    if parameters.items.is_some() {
        Err("L’effet sélectionné attend un texte simple, pas une liste d’éléments.".into())
    } else {
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn build_clip(
    composition: &Composition,
    target: &ResolvedTarget,
    clip_id: String,
    text: String,
    font_size_px: f32,
    color_hex: &str,
    x_percent: f32,
    y_percent: f32,
) -> Result<TextClip, String> {
    if composition.clip_exists(&clip_id) {
        return Err(format!("Le clip « {clip_id} » existe déjà."));
    }
    Ok(TextClip {
        clip_id,
        track_id: target.track_id.clone(),
        start_us: target.start_us,
        duration_us: target.duration_us,
        text,
        font_size_px,
        color_hex: color_hex.into(),
        x_percent,
        y_percent,
        alignment: TextAlignment::Center,
        bold: true,
        box_style: None,
    })
}

fn add_clip(
    composition: &mut Composition,
    clip: TextClip,
    treatment: TextTreatment,
) -> Result<(), String> {
    composition.apply_text_audio_edit(&TextAudioEdit::AddTextClip {
        clip,
        treatment: Some(treatment),
    })?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn add_animation(
    composition: &mut Composition,
    clip: &TextClip,
    recipe: TextRecipe,
    target: TextAnimationTarget,
    target_id: Option<String>,
    entry_frames: u32,
    exit_frames: u32,
    amount: f32,
) -> Result<(), String> {
    let frames = ((clip.duration_us as f64 * composition.fps_num as f64)
        / (1_000_000.0 * composition.fps_den.max(1) as f64))
        .ceil()
        .clamp(2.0, 1_000_000.0) as u32;
    let entry = entry_frames.min((frames / 3).max(1));
    let exit = frames
        .saturating_sub(exit_frames.min((frames / 3).max(1)))
        .max(entry + 1);
    let property = match recipe {
        TextRecipe::Slide => TextAnimationProperty::PositionY,
        TextRecipe::WordEmphasis => TextAnimationProperty::ScaleX,
        TextRecipe::Fade => TextAnimationProperty::Opacity,
        TextRecipe::FrameReveal | TextRecipe::GroupReveal | TextRecipe::WordReveal => {
            TextAnimationProperty::RevealProgress
        }
    };
    let (from, peak, to) = match recipe {
        TextRecipe::Slide => (amount, 0.0, -amount * 0.55),
        TextRecipe::WordEmphasis => (1.0, amount, 1.0),
        TextRecipe::Fade => (0.0, 1.0, 0.0),
        _ => (0.0, 1.0, 0.0),
    };
    let mut keys = vec![
        animation_key(property, 0, from, "cubic_bezier"),
        animation_key(property, entry, peak, "cubic_bezier"),
    ];
    if exit > entry + 1 {
        keys.push(animation_key(property, exit, peak, "hold"));
    }
    keys.push(animation_key(property, frames, to, "cubic_bezier"));
    composition.apply_text_audio_edit(&TextAudioEdit::SetAnimation {
        animation: TextAnimation {
            animation_id: uuid::Uuid::new_v4().to_string(),
            clip_id: clip.clip_id.clone(),
            target,
            target_id,
            recipe: Some(recipe),
            keys,
        },
    })?;
    Ok(())
}

fn add_pulse_animation(
    composition: &mut Composition,
    clip: &TextClip,
    target: TextAnimationTarget,
    target_id: Option<String>,
    duration_frames: u32,
) -> Result<(), String> {
    composition.apply_text_audio_edit(&TextAudioEdit::SetAnimation {
        animation: TextAnimation {
            animation_id: uuid::Uuid::new_v4().to_string(),
            clip_id: clip.clip_id.clone(),
            target,
            target_id,
            recipe: Some(TextRecipe::WordEmphasis),
            keys: vec![
                animation_key(TextAnimationProperty::ScaleX, 0, 1.0, "cubic_bezier"),
                animation_key(TextAnimationProperty::ScaleY, 0, 1.0, "cubic_bezier"),
                animation_key(
                    TextAnimationProperty::ScaleX,
                    6.min(duration_frames),
                    1.14,
                    "cubic_bezier",
                ),
                animation_key(
                    TextAnimationProperty::ScaleY,
                    6.min(duration_frames),
                    1.14,
                    "cubic_bezier",
                ),
                animation_key(
                    TextAnimationProperty::ScaleX,
                    12.min(duration_frames),
                    1.0,
                    "cubic_bezier",
                ),
                animation_key(
                    TextAnimationProperty::ScaleY,
                    12.min(duration_frames),
                    1.0,
                    "cubic_bezier",
                ),
            ],
        },
    })?;
    Ok(())
}

fn animation_key(
    property: TextAnimationProperty,
    frame: u32,
    value: f32,
    interpolation: &str,
) -> TextAnimationKey {
    TextAnimationKey {
        property,
        frame,
        value,
        interpolation: interpolation.into(),
    }
}

fn link_to_passage(
    composition: &mut Composition,
    passage_id: Option<&str>,
    clip_ids: &[String],
) -> Result<(), String> {
    let Some(passage_id) = passage_id else {
        return Ok(());
    };
    let passage_snapshot = composition
        .text_audio
        .passages
        .iter()
        .find(|passage| passage.passage_id == passage_id)
        .cloned()
        .ok_or_else(|| format!("Le passage « {passage_id} » a disparu pendant l’application."))?;
    let raw_clips_to_remove = passage_snapshot
        .source_clip_ids
        .iter()
        .chain(passage_snapshot.linked_clip_ids.iter())
        .filter(|existing_id| {
            !clip_ids.contains(existing_id)
                && composition.clip_exists(existing_id)
                && !composition
                    .text_audio
                    .treatments
                    .iter()
                    .any(|t| &t.clip_id == *existing_id)
                && !composition
                    .sequences
                    .iter()
                    .any(|seq| seq.clip_ids.iter().any(|m| m == *existing_id))
        })
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    for raw_clip_id in &raw_clips_to_remove {
        composition.apply_text_audio_edit(&TextAudioEdit::RemoveTextClip {
            clip_id: raw_clip_id.clone(),
        })?;
    }
    let mut passage = composition
        .text_audio
        .passages
        .iter()
        .find(|passage| passage.passage_id == passage_id)
        .cloned()
        .ok_or_else(|| format!("Le passage « {passage_id} » a disparu pendant l’application."))?;
    passage
        .linked_clip_ids
        .retain(|id| !raw_clips_to_remove.contains(id));
    passage
        .timeline_changed_clip_ids
        .retain(|id| !raw_clips_to_remove.contains(id));
    for clip_id in clip_ids {
        if !passage.linked_clip_ids.contains(clip_id) {
            passage.linked_clip_ids.push(clip_id.clone());
        }
    }
    passage.timeline_outdated = !passage.timeline_changed_clip_ids.is_empty();
    composition.apply_text_audio_edit(&TextAudioEdit::UpsertPassage { passage })?;
    Ok(())
}

fn validate_instance_id(instance_id: &str) -> Result<&str, String> {
    if instance_id.trim().is_empty()
        || instance_id.len() > 64
        || !instance_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        Err(
            "instance_id doit contenir de 1 à 64 caractères alphanumériques, tirets ou soulignés."
                .into(),
        )
    } else {
        Ok(instance_id)
    }
}

#[cfg(test)]
mod motion_skills_catalog_tests {
    use super::*;

    #[test]
    fn motion_skills_catalog_loads_all_skills_with_md_and_json() {
        let skills = motion_skills_catalog();
        assert_eq!(skills.len(), 9);

        let kinetic = skills
            .iter()
            .find(|s| s.id == "kinetic_word_2d")
            .expect("kinetic_word_2d skill missing");
        assert_eq!(kinetic.name_fr, "Mot cinétique 2D");
        assert!(
            !kinetic.markdown_guide.is_empty(),
            "markdown guide should not be empty"
        );
        assert!(kinetic.markdown_guide.contains("Intention artistique"));
        assert!(kinetic.json_filename.ends_with(".json"));
        assert!(kinetic.md_filename.ends_with(".md"));

        let card = skills
            .iter()
            .find(|s| s.id == "framed_card")
            .expect("framed_card skill missing");
        assert_eq!(card.name_fr, "Carte encadrée");

        let audio_tags = skills
            .iter()
            .find(|s| s.id == "audio_expressive_tags")
            .expect("audio_expressive_tags skill missing");
        assert_eq!(audio_tags.name_fr, "Balises Audio Expressives");
        assert!(!audio_tags.markdown_guide.is_empty());

        let list = skills
            .iter()
            .find(|s| s.id == "sequenced_list")
            .expect("sequenced_list skill missing");
        assert_eq!(list.name_fr, "Liste séquencée");

        let split = skills
            .iter()
            .find(|s| s.id == "split_screen_title")
            .expect("split_screen_title skill missing");
        assert_eq!(split.name_fr, "Titre cinématique");
        assert!(!skills.iter().any(|s| s.id == "technical_kinetic_reel"));

        let duo = skills
            .iter()
            .find(|s| s.id == "duo_dialogue_script")
            .expect("duo_dialogue_script skill missing");
        assert_eq!(duo.name_fr, "Script Duo asymétrique");
        assert_eq!(duo.entry_command, "editing-studio text-audio");
        assert!(!duo.not_when_fr.trim().is_empty());
        assert!(
            duo.markdown_guide.len() >= 2_500,
            "duo guide too short: {} bytes",
            duo.markdown_guide.len()
        );
        for needle in [
            "bench_duel",
            "investigation_tandem",
            "explainer_curious",
            "Locuteur 1:",
            "podcast_close",
            "timingCues",
        ] {
            assert!(duo.markdown_guide.contains(needle), "missing `{needle}`");
        }

        let grammar = skills
            .iter()
            .find(|s| s.id == "motion_craft_grammar")
            .expect("motion_craft_grammar skill missing");
        assert_eq!(grammar.entry_command, "editing-studio motion");
        assert!(!grammar.not_when_fr.trim().is_empty());
        assert!(
            (2_500..=4_800).contains(&grammar.markdown_guide.len()),
            "grammar guide length out of [2500, 4800]: {} bytes",
            grammar.markdown_guide.len()
        );
        for needle in ["__tcSeek", "APCA", "Living Hold", "immediateRender", "data-tc-id"] {
            assert!(grammar.markdown_guide.contains(needle), "missing `{needle}`");
        }
    }
}
