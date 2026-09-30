use crate::domain::{AgentOutputContract, RunPlan};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClassificationResult {
    label: String,
    promise: String,
    audience: String,
    editorial_angle: String,
    inputs_used: Vec<InputUse>,
    source_gaps: Vec<String>,
    agent_created_assets: Vec<AssetNeed>,
    open_questions: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct InputUse {
    input_id: String,
    purpose: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct AssetNeed {
    asset_type: AssetType,
    purpose: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AssetType {
    Image,
    Video,
    Audio,
    Diagram,
    Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProductionPlan {
    objective: String,
    duration_seconds: u32,
    segments: Vec<ProductionSegment>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProductionSegment {
    id: String,
    duration_seconds: u32,
    purpose: String,
    narration: String,
    on_screen_text: Vec<String>,
    visuals: Vec<VisualPlan>,
    annotations: Vec<Annotation>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct VisualPlan {
    method: VisualMethod,
    description: String,
    source_input_ids: Vec<String>,
    #[serde(default)]
    generation_prompt: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum VisualMethod {
    UserCapture,
    ExistingMedia,
    AgentGeneratedImage,
    AgentGeneratedVideo,
    CapcutNative,
    ChartOrDiagram,
    SplitScreen,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Annotation {
    text: String,
    placement: AnnotationPlacement,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum AnnotationPlacement {
    Top,
    Center,
    Bottom,
    Left,
    Right,
    FollowTarget,
}

pub fn validate_result(
    contract: AgentOutputContract,
    result: &Value,
    plan: &RunPlan,
) -> Result<Value, String> {
    match contract {
        AgentOutputContract::ClassificationV1 => {
            let parsed: ClassificationResult = serde_json::from_value(result.clone())
                .map_err(|error| format!("Résultat incompatible avec classification_v1 : {error}"))?;
            validate_classification(&parsed, plan)?;
        }
        AgentOutputContract::ProductionPlanV1 => {
            let parsed: ProductionPlan = serde_json::from_value(result.clone())
                .map_err(|error| format!("Résultat incompatible avec production_plan_v1 : {error}"))?;
            validate_production_plan(&parsed, plan)?;
        }
    }
    Ok(result.clone())
}

fn validate_classification(result: &ClassificationResult, plan: &RunPlan) -> Result<(), String> {
    validate_text("label", &result.label, 1, 100)?;
    validate_text("promise", &result.promise, 10, 600)?;
    validate_text("audience", &result.audience, 2, 300)?;
    validate_text("editorial_angle", &result.editorial_angle, 2, 500)?;
    validate_list_size("inputs_used", result.inputs_used.len(), 50)?;
    validate_list_size("source_gaps", result.source_gaps.len(), 50)?;
    validate_list_size("agent_created_assets", result.agent_created_assets.len(), 50)?;
    validate_list_size("open_questions", result.open_questions.len(), 50)?;

    let available_inputs: HashSet<&str> = plan.inputs.keys().map(String::as_str).collect();
    let mut seen_inputs = HashSet::new();
    for item in &result.inputs_used {
        if !available_inputs.contains(item.input_id.as_str()) {
            return Err(format!("inputs_used référence une entrée absente du plan : {}.", item.input_id));
        }
        if !seen_inputs.insert(item.input_id.as_str()) {
            return Err(format!("L’entrée {} apparaît plusieurs fois dans inputs_used.", item.input_id));
        }
        validate_text("inputs_used.purpose", &item.purpose, 2, 400)?;
    }
    for item in &result.source_gaps {
        validate_text("source_gaps[]", item, 2, 400)?;
    }
    for item in &result.agent_created_assets {
        let _ = item.asset_type;
        validate_text("agent_created_assets.purpose", &item.purpose, 2, 400)?;
    }
    for item in &result.open_questions {
        validate_text("open_questions[]", item, 2, 400)?;
    }
    Ok(())
}

fn validate_production_plan(result: &ProductionPlan, plan: &RunPlan) -> Result<(), String> {
    validate_text("objective", &result.objective, 5, 800)?;
    if !(1..=3600).contains(&result.duration_seconds) {
        return Err("duration_seconds doit être compris entre 1 et 3600.".to_owned());
    }
    if result.segments.is_empty() || result.segments.len() > 200 {
        return Err("segments doit contenir de 1 à 200 éléments.".to_owned());
    }

    let available_inputs: HashSet<&str> = plan.inputs.keys().map(String::as_str).collect();
    let mut segment_ids = HashSet::new();
    let mut total_seconds = 0_u32;
    for segment in &result.segments {
        validate_identifier(&segment.id)?;
        if !segment_ids.insert(segment.id.as_str()) {
            return Err(format!("Identifiant de segment dupliqué : {}.", segment.id));
        }
        if !(1..=600).contains(&segment.duration_seconds) {
            return Err(format!("La durée du segment {} doit être comprise entre 1 et 600 secondes.", segment.id));
        }
        total_seconds = total_seconds.saturating_add(segment.duration_seconds);
        validate_text("segments.purpose", &segment.purpose, 2, 500)?;
        validate_text("segments.narration", &segment.narration, 0, 5000)?;
        validate_list_size("segments.on_screen_text", segment.on_screen_text.len(), 50)?;
        validate_list_size("segments.visuals", segment.visuals.len(), 10)?;
        validate_list_size("segments.annotations", segment.annotations.len(), 30)?;
        if segment.visuals.is_empty() {
            return Err(format!("Le segment {} doit déclarer au moins un visuel.", segment.id));
        }
        for text in &segment.on_screen_text {
            validate_text("segments.on_screen_text[]", text, 1, 240)?;
        }
        for visual in &segment.visuals {
            validate_text("segments.visuals.description", &visual.description, 2, 1000)?;
            validate_list_size("segments.visuals.source_input_ids", visual.source_input_ids.len(), 20)?;
            let mut seen_sources = HashSet::new();
            for input_id in &visual.source_input_ids {
                if !available_inputs.contains(input_id.as_str()) {
                    return Err(format!("Le visuel du segment {} référence une entrée absente : {}.", segment.id, input_id));
                }
                if !seen_sources.insert(input_id.as_str()) {
                    return Err(format!("L’entrée {input_id} apparaît plusieurs fois dans un visuel."));
                }
            }
            let requires_source = matches!(visual.method, VisualMethod::UserCapture | VisualMethod::ExistingMedia | VisualMethod::SplitScreen);
            if requires_source && visual.source_input_ids.is_empty() {
                return Err(format!("Le visuel {:?} du segment {} doit référencer une source du plan.", visual.method, segment.id));
            }
            let requires_prompt = matches!(visual.method, VisualMethod::AgentGeneratedImage | VisualMethod::AgentGeneratedVideo);
            match (requires_prompt, visual.generation_prompt.trim().is_empty()) {
                (true, false) => validate_text("generation_prompt", &visual.generation_prompt, 20, 4000)?,
                (true, true) => return Err(format!("Le visuel généré du segment {} doit fournir son prompt détaillé.", segment.id)),
                (false, false) => return Err(format!("generation_prompt n’est permis que pour un visuel généré (segment {}).", segment.id)),
                (false, true) => {}
            }
        }
        for annotation in &segment.annotations {
            let _ = annotation.placement;
            validate_text("segments.annotations.text", &annotation.text, 1, 240)?;
        }
    }
    if total_seconds != result.duration_seconds {
        return Err(format!("La durée totale déclarée ({} s) doit égaler la somme des segments ({} s).", result.duration_seconds, total_seconds));
    }
    Ok(())
}

fn validate_identifier(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 64 || !value.chars().all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_') {
        return Err(format!("Identifiant de segment invalide : {value:?}."));
    }
    Ok(())
}

fn validate_text(field: &str, value: &str, minimum: usize, maximum: usize) -> Result<(), String> {
    let length = value.trim().chars().count();
    if length < minimum || length > maximum {
        return Err(format!("{field} doit contenir entre {minimum} et {maximum} caractères."));
    }
    Ok(())
}

fn validate_list_size(field: &str, size: usize, maximum: usize) -> Result<(), String> {
    if size > maximum {
        return Err(format!("{field} dépasse la limite de {maximum} éléments."));
    }
    Ok(())
}

pub fn result_schema(contract: AgentOutputContract, available_input_ids: &[String]) -> Value {
    let mut schema = match contract {
        AgentOutputContract::ClassificationV1 => json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "additionalProperties": false,
            "required": ["label", "promise", "audience", "editorial_angle", "inputs_used", "source_gaps", "agent_created_assets", "open_questions"],
            "properties": {
                "label": {"type": "string", "minLength": 1, "maxLength": 100},
                "promise": {"type": "string", "minLength": 10, "maxLength": 600},
                "audience": {"type": "string", "minLength": 2, "maxLength": 300},
                "editorial_angle": {"type": "string", "minLength": 2, "maxLength": 500},
                "inputs_used": {"type": "array", "maxItems": 50, "items": {"type": "object", "additionalProperties": false, "required": ["input_id", "purpose"], "properties": {"input_id": {"type": "string"}, "purpose": {"type": "string", "minLength": 2, "maxLength": 400}}}},
                "source_gaps": {"type": "array", "maxItems": 50, "items": {"type": "string", "minLength": 2, "maxLength": 400}},
                "agent_created_assets": {"type": "array", "maxItems": 50, "items": {"type": "object", "additionalProperties": false, "required": ["asset_type", "purpose"], "properties": {"asset_type": {"enum": ["image", "video", "audio", "diagram", "text"]}, "purpose": {"type": "string", "minLength": 2, "maxLength": 400}}}},
                "open_questions": {"type": "array", "maxItems": 50, "items": {"type": "string", "minLength": 2, "maxLength": 400}}
            }
        }),
        AgentOutputContract::ProductionPlanV1 => json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "additionalProperties": false,
            "required": ["objective", "duration_seconds", "segments"],
            "properties": {
                "objective": {"type": "string", "minLength": 5, "maxLength": 800},
                "duration_seconds": {"type": "integer", "minimum": 1, "maximum": 3600},
                "segments": {"type": "array", "minItems": 1, "maxItems": 200, "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["id", "duration_seconds", "purpose", "narration", "on_screen_text", "visuals", "annotations"],
                    "properties": {
                        "id": {"type": "string", "pattern": "^[A-Za-z0-9_-]{1,64}$"},
                        "duration_seconds": {"type": "integer", "minimum": 1, "maximum": 600},
                        "purpose": {"type": "string", "minLength": 2, "maxLength": 500},
                        "narration": {"type": "string", "maxLength": 5000},
                        "on_screen_text": {"type": "array", "maxItems": 50, "items": {"type": "string", "minLength": 1, "maxLength": 240}},
                        "visuals": {"type": "array", "minItems": 1, "maxItems": 10, "items": {
                            "type": "object", "additionalProperties": false,
                            "required": ["method", "description", "source_input_ids"],
                            "properties": {
                                "method": {"enum": ["user_capture", "existing_media", "agent_generated_image", "agent_generated_video", "capcut_native", "chart_or_diagram", "split_screen"]},
                                "description": {"type": "string", "minLength": 2, "maxLength": 1000},
                                "source_input_ids": {"type": "array", "maxItems": 20, "items": {"type": "string"}},
                                "generation_prompt": {"type": "string", "minLength": 20, "maxLength": 4000}
                            },
                            "allOf": [
                                {"if": {"properties": {"method": {"enum": ["user_capture", "existing_media", "split_screen"]}}, "required": ["method"]}, "then": {"properties": {"source_input_ids": {"minItems": 1}}}},
                                {"if": {"properties": {"method": {"enum": ["agent_generated_image", "agent_generated_video"]}}, "required": ["method"]}, "then": {"required": ["generation_prompt"]}, "else": {"not": {"required": ["generation_prompt"]}}}
                            ]
                        }},
                        "annotations": {"type": "array", "maxItems": 30, "items": {"type": "object", "additionalProperties": false, "required": ["text", "placement"], "properties": {"text": {"type": "string", "minLength": 1, "maxLength": 240}, "placement": {"enum": ["top", "center", "bottom", "left", "right", "follow_target"]}}}}
                    }
                }}
            }
        }),
    };
    match contract {
        AgentOutputContract::ClassificationV1 => {
            schema["properties"]["inputs_used"]["items"]["properties"]["input_id"]["enum"] = json!(available_input_ids);
        }
        AgentOutputContract::ProductionPlanV1 => {
            schema["properties"]["segments"]["items"]["properties"]["visuals"]["items"]["properties"]["source_input_ids"]["items"]["enum"] = json!(available_input_ids);
        }
    }
    schema
}
