//! Native project media catalogue and the v4 classification contract.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

pub const TREATMENTS: &[&str] = &[
    "montage-improvement",
    "compilation",
    "reuse-adaptation",
    "narrative-adaptation",
    "immersive-text",
    "reaction",
    "mashup",
    "template-reusable",
    "satisfying-loop",
    "before-after",
    "listicle",
    "quote-cards",
    "derivative-generation",
    "voiceover-addition",
    "ai-voicing",
    "other",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ContentMediaRecord {
    pub media_id: String,
    pub source_ref: String,
    pub label: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default = "default_surface")]
    pub surface: String,
    #[serde(default)]
    pub lineage: Option<MediaLineage>,
    #[serde(default)]
    pub classification: String,
    #[serde(default)]
    pub segments: Vec<MediaOriginSegment>,
    #[serde(default)]
    pub treatments: Vec<MediaTreatmentStep>,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub updated_at: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaLineage {
    pub parent_media_id: String,
    #[serde(default)]
    pub parent_source_ref: String,
    pub treatment: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaOriginSegment {
    pub id: String,
    pub kind: String,
    pub detail: String,
    #[serde(default)]
    pub note: String,
    pub added_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaTreatmentStep {
    pub id: String,
    pub treatment: String,
    #[serde(default)]
    pub note: String,
    pub added_at: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ProjectMediaSummary {
    pub classification: String,
    pub media_count: usize,
    pub classified_count: usize,
    pub unclassified_count: usize,
    pub original_count: usize,
    pub reused_count: usize,
    pub hybrid_count: usize,
}

fn default_kind() -> String {
    "other".to_owned()
}
fn default_surface() -> String {
    "workflow".to_owned()
}

/// Match every search term against the visible identity, provenance, and
/// workflow metadata for a media record. Terms may match different fields.
pub fn matches_search(record: &ContentMediaRecord, query: &str) -> bool {
    let terms: Vec<_> = query.split_whitespace().map(str::to_lowercase).collect();
    if terms.is_empty() {
        return true;
    }

    let mut searchable = vec![
        record.media_id.as_str(),
        record.source_ref.as_str(),
        record.label.as_str(),
        record.kind.as_str(),
        record.surface.as_str(),
        record.classification.as_str(),
    ];
    if let Some(lineage) = &record.lineage {
        searchable.extend([
            lineage.parent_media_id.as_str(),
            lineage.parent_source_ref.as_str(),
            lineage.treatment.as_str(),
        ]);
    }
    for segment in &record.segments {
        searchable.extend([
            segment.kind.as_str(),
            segment.detail.as_str(),
            segment.note.as_str(),
        ]);
    }
    for treatment in &record.treatments {
        searchable.extend([treatment.treatment.as_str(), treatment.note.as_str()]);
    }
    let haystack = searchable.join(" ").to_lowercase();
    terms.iter().all(|term| haystack.contains(term))
}

pub fn now_iso8601() -> String {
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(i64::MAX as u128) as i64)
        .unwrap_or_default();
    let seconds = millis.div_euclid(1000);
    let days = seconds.div_euclid(86_400);
    let day_seconds = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + if month <= 2 { 1 } else { 0 };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        day_seconds / 3600,
        day_seconds % 3600 / 60,
        day_seconds % 60,
        millis.rem_euclid(1000)
    )
}

fn record(
    media_id: String,
    source_ref: String,
    label: String,
    kind: &str,
    surface: &str,
    now: &str,
) -> ContentMediaRecord {
    ContentMediaRecord {
        media_id,
        source_ref,
        label,
        kind: kind.to_owned(),
        surface: surface.to_owned(),
        lineage: None,
        classification: "unclassified".to_owned(),
        segments: Vec::new(),
        treatments: Vec::new(),
        added_at: now.to_owned(),
        updated_at: now.to_owned(),
        extra: BTreeMap::new(),
    }
}

fn valid_media_kind(value: &str) -> bool {
    matches!(value, "video" | "image" | "audio" | "other")
}
fn valid_surface(value: &str) -> bool {
    matches!(value, "asset" | "workflow" | "tool" | "capcut")
}

fn normalize_records(values: &[Value]) -> Vec<ContentMediaRecord> {
    let mut seen = HashSet::new();
    values
        .iter()
        .filter_map(|raw| {
            let mut item: ContentMediaRecord = serde_json::from_value(raw.clone()).ok()?;
            item.media_id = item.media_id.trim().to_owned();
            item.source_ref = item.source_ref.trim().to_owned();
            if item.media_id.is_empty()
                || item.source_ref.is_empty()
                || !seen.insert(item.media_id.clone())
            {
                return None;
            }
            if !valid_media_kind(&item.kind) {
                item.kind = "other".to_owned();
            }
            if !valid_surface(&item.surface) {
                item.surface = "workflow".to_owned();
            }
            item.segments.retain(|segment| {
                !segment.id.trim().is_empty()
                    && ((segment.kind == "source-existante"
                        && [
                            "brut",
                            "reposte",
                            "compilation",
                            "spiral-hypnose",
                            "histoire",
                        ]
                        .contains(&segment.detail.as_str()))
                        || (segment.kind == "source-ia"
                            && ["trouvee-ailleurs", "creee-par-toi"]
                                .contains(&segment.detail.as_str())))
            });
            item.treatments.retain(|step| {
                !step.id.trim().is_empty() && TREATMENTS.contains(&step.treatment.as_str())
            });
            item.classification = if item.segments.is_empty() {
                "unclassified"
            } else {
                "classified"
            }
            .to_owned();
            Some(item)
        })
        .collect()
}

pub fn validate_catalog(input: &[ContentMediaRecord]) -> Result<Vec<ContentMediaRecord>, String> {
    if input.len() > 5_000 {
        return Err("Le catalogue dépasse la limite de 5 000 médias.".to_owned());
    }
    let mut records = input.to_vec();
    let mut media_ids = HashSet::new();
    for item in &mut records {
        if item.media_id.is_empty()
            || item.media_id.trim() != item.media_id
            || item.media_id.len() > 200
        {
            return Err(
                "Chaque média doit posséder un mediaId non vide de 200 caractères maximum."
                    .to_owned(),
            );
        }
        if !media_ids.insert(item.media_id.clone()) {
            return Err(format!("mediaId dupliqué : {}.", item.media_id));
        }
        if item.source_ref.is_empty()
            || item.source_ref.trim() != item.source_ref
            || item.source_ref.len() > 400
        {
            return Err(format!(
                "Le média {} doit posséder une sourceRef non vide de 400 caractères maximum.",
                item.media_id
            ));
        }
        if item.label.trim().is_empty() || item.label.len() > 300 {
            return Err(format!(
                "Le média {} a un label vide ou trop long.",
                item.media_id
            ));
        }
        if !valid_media_kind(&item.kind) {
            return Err(format!("Kind invalide pour le média {}.", item.media_id));
        }
        if !valid_surface(&item.surface) {
            return Err(format!("Surface invalide pour le média {}.", item.media_id));
        }
        if item.segments.len() > 100 || item.treatments.len() > 100 {
            return Err(format!(
                "Le média {} dépasse la limite de segments ou traitements.",
                item.media_id
            ));
        }
        let mut segment_ids = HashSet::new();
        for segment in &item.segments {
            if segment.id.is_empty()
                || segment.id.len() > 100
                || !segment_ids.insert(segment.id.as_str())
            {
                return Err(format!(
                    "Les identifiants de segments du média {} doivent être uniques et limités à 100 caractères.",
                    item.media_id
                ));
            }
            let valid = match segment.kind.as_str() {
                "source-existante" => [
                    "brut",
                    "reposte",
                    "compilation",
                    "spiral-hypnose",
                    "histoire",
                ]
                .contains(&segment.detail.as_str()),
                "source-ia" => {
                    ["trouvee-ailleurs", "creee-par-toi"].contains(&segment.detail.as_str())
                }
                _ => false,
            };
            if !valid {
                return Err(format!(
                    "Segment d’origine invalide pour le média {}.",
                    item.media_id
                ));
            }
            if segment.note.len() > 500 {
                return Err(format!(
                    "La note d’origine du média {} dépasse 500 caractères.",
                    item.media_id
                ));
            }
        }
        let mut treatment_ids = HashSet::new();
        for step in &item.treatments {
            if step.id.is_empty() || step.id.len() > 100 || !treatment_ids.insert(step.id.as_str())
            {
                return Err(format!(
                    "Les identifiants de traitements du média {} doivent être uniques et limités à 100 caractères.",
                    item.media_id
                ));
            }
            if !TREATMENTS.contains(&step.treatment.as_str()) {
                return Err(format!(
                    "Traitement inconnu sur le média {}.",
                    item.media_id
                ));
            }
            if step.note.len() > 500 {
                return Err(format!(
                    "La note de traitement du média {} dépasse 500 caractères.",
                    item.media_id
                ));
            }
        }
        if let Some(lineage) = &item.lineage {
            if lineage.parent_media_id.is_empty()
                || lineage.parent_media_id == item.media_id
                || !TREATMENTS.contains(&lineage.treatment.as_str())
            {
                return Err(format!(
                    "Lignée invalide pour le média dérivé {}.",
                    item.media_id
                ));
            }
        }
        item.classification = if item.segments.is_empty() {
            "unclassified"
        } else {
            "classified"
        }
        .to_owned();
    }
    for item in &records {
        if let Some(lineage) = &item.lineage {
            if !media_ids.contains(&lineage.parent_media_id) {
                return Err(format!(
                    "Le média parent {} du dérivé {} est absent du catalogue.",
                    lineage.parent_media_id, item.media_id
                ));
            }
        }
    }
    Ok(records)
}

fn add_preserving(records: &mut Vec<ContentMediaRecord>, mut next: ContentMediaRecord) {
    if let Some(existing) = records
        .iter()
        .find(|record| record.media_id == next.media_id)
    {
        next.segments.clone_from(&existing.segments);
        next.treatments.clone_from(&existing.treatments);
        next.lineage.clone_from(&existing.lineage);
        next.classification.clone_from(&existing.classification);
        next.added_at.clone_from(&existing.added_at);
        next.updated_at.clone_from(&existing.updated_at);
        if let Some(index) = records
            .iter()
            .position(|record| record.media_id == next.media_id)
        {
            records[index] = next;
        }
    } else {
        records.push(next);
    }
}

/// Reconcile the persisted catalogue with project-owned assets, workflow media,
/// Desktop artifacts, and media imported from CapCut. Classification stays
/// attached to stable IDs when a source is refreshed.
pub fn reconcile_catalog(
    content: &Value,
    artifact_rows: &[Value],
    desktop_asset_rows: &[Value],
    capcut_report: Option<&Value>,
    now: &str,
) -> Vec<ContentMediaRecord> {
    let current = content
        .get("media")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut records = normalize_records(&current);
    if let Some(assets) = content.get("assets").and_then(Value::as_array) {
        for asset in assets {
            let Some(id) = asset
                .get("id")
                .and_then(Value::as_str)
                .filter(|id| !id.trim().is_empty())
            else {
                continue;
            };
            let src = asset.get("src").and_then(Value::as_str).unwrap_or_default();
            let file = asset.get("fileName").and_then(Value::as_str).unwrap_or(id);
            add_preserving(
                &mut records,
                record(
                    format!("asset:{id}"),
                    if src.is_empty() {
                        format!("asset:{id}")
                    } else {
                        src.to_owned()
                    },
                    file.to_owned(),
                    "image",
                    "asset",
                    now,
                ),
            );
        }
    }
    if let Some(workflow) = content.get("workflow").and_then(Value::as_object) {
        if let Some(media) = workflow.get("media").and_then(Value::as_array) {
            for item in media {
                let Some(id) = item
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|id| !id.trim().is_empty())
                else {
                    continue;
                };
                let raw_kind = item.get("kind").and_then(Value::as_str).unwrap_or("other");
                let kind = match raw_kind {
                    "image" => "image",
                    "clip" | "final" | "video" => "video",
                    "audio" => "audio",
                    _ => "other",
                };
                let name = item.get("fileName").and_then(Value::as_str).unwrap_or(id);
                add_preserving(
                    &mut records,
                    record(
                        format!("workflow:{id}"),
                        format!("workflow:{id}"),
                        name.to_owned(),
                        kind,
                        "workflow",
                        now,
                    ),
                );
            }
        }
    }
    for item in desktop_asset_rows {
        let Some(id) = item
            .get("assetId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        else {
            continue;
        };
        let kind = item.get("kind").and_then(Value::as_str).unwrap_or("other");
        let name = item.get("name").and_then(Value::as_str).unwrap_or(id);
        let source = item
            .get("storageRef")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        add_preserving(
            &mut records,
            record(
                format!("desktop-asset:{id}"),
                source.to_owned(),
                name.to_owned(),
                if valid_media_kind(kind) {
                    kind
                } else {
                    "other"
                },
                "asset",
                now,
            ),
        );
    }
    for item in artifact_rows {
        let Some(id) = item
            .get("artifactId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        else {
            continue;
        };
        let kind = item.get("kind").and_then(Value::as_str).unwrap_or("other");
        let name = item.get("name").and_then(Value::as_str).unwrap_or(id);
        let source = item
            .get("storageRef")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .unwrap_or(id);
        add_preserving(
            &mut records,
            record(
                format!("tool-artifact:{id}"),
                source.to_owned(),
                name.to_owned(),
                if valid_media_kind(kind) {
                    kind
                } else {
                    "other"
                },
                "tool",
                now,
            ),
        );
    }
    if let Some(report) = capcut_report {
        let catalog = report
            .get("catalog")
            .and_then(Value::as_array)
            .or_else(|| report.get("media").and_then(Value::as_array));
        if let Some(items) = catalog {
            for item in items {
                let Some(id) = item
                    .get("mediaId")
                    .and_then(Value::as_str)
                    .filter(|id| !id.is_empty())
                else {
                    continue;
                };
                let raw_kind = item.get("kind").and_then(Value::as_str).unwrap_or("video");
                let kind = if valid_media_kind(raw_kind) {
                    raw_kind
                } else {
                    "video"
                };
                let name = item
                    .get("fileName")
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str)
                    .unwrap_or(id);
                let source = item
                    .get("path")
                    .and_then(Value::as_str)
                    .filter(|path| !path.is_empty())
                    .unwrap_or(id);
                add_preserving(
                    &mut records,
                    record(
                        format!("capcut:{id}"),
                        source.to_owned(),
                        name.to_owned(),
                        kind,
                        "capcut",
                        now,
                    ),
                );
            }
        }
    }
    records
}

pub fn origin_summary(media: &ContentMediaRecord) -> &'static str {
    if media.segments.is_empty() {
        return "unclassified";
    }
    let reused = media
        .segments
        .iter()
        .any(|segment| segment.kind == "source-existante" || segment.detail == "trouvee-ailleurs");
    let created = media
        .segments
        .iter()
        .any(|segment| segment.kind == "source-ia" && segment.detail == "creee-par-toi");
    match (reused, created) {
        (true, true) => "hybrid",
        (true, false) => "reused",
        _ => "original",
    }
}

pub fn summarize(records: &[ContentMediaRecord]) -> ProjectMediaSummary {
    let mut result = ProjectMediaSummary {
        classification: "unclassified".to_owned(),
        media_count: records.len(),
        ..Default::default()
    };
    for record in records {
        match origin_summary(record) {
            "original" => result.original_count += 1,
            "reused" => result.reused_count += 1,
            "hybrid" => result.hybrid_count += 1,
            _ => result.unclassified_count += 1,
        }
    }
    result.classified_count = result.media_count.saturating_sub(result.unclassified_count);
    if result.classified_count > 0 {
        result.classification =
            if result.hybrid_count > 0 || (result.original_count > 0 && result.reused_count > 0) {
                "hybrid".to_owned()
            } else if result.original_count > 0 {
                "original".to_owned()
            } else {
                "reused".to_owned()
            };
    }
    result
}

/// Project documents store this calculated field for fast reads, but media
/// segments remain its only source of truth.
pub fn project_classification_summary_json(media_value: &Value) -> Value {
    let values = media_value.as_array().cloned().unwrap_or_default();
    let records = normalize_records(&values);
    let summary = summarize(&records);
    serde_json::json!({
        "classification": summary.classification,
        "mediaCount": summary.media_count,
        "classifiedCount": summary.classified_count,
        "unclassifiedCount": summary.unclassified_count,
        "originalCount": summary.original_count,
        "reusedCount": summary.reused_count,
        "hybridCount": summary.hybrid_count,
    })
}

#[cfg(test)]
pub fn add_origin_segment(
    record: &mut ContentMediaRecord,
    kind: &str,
    detail: &str,
    now: &str,
) -> Result<(), String> {
    let allowed = match kind {
        "source-existante" => [
            "brut",
            "reposte",
            "compilation",
            "spiral-hypnose",
            "histoire",
        ]
        .as_slice(),
        "source-ia" => ["trouvee-ailleurs", "creee-par-toi"].as_slice(),
        _ => return Err("Type de segment d’origine inconnu.".to_owned()),
    };
    if !allowed.contains(&detail) {
        return Err("Détail d’origine incompatible avec le type sélectionné.".to_owned());
    }
    record.segments.push(MediaOriginSegment {
        id: format!("segment-{}", uuid::Uuid::new_v4().simple()),
        kind: kind.to_owned(),
        detail: detail.to_owned(),
        note: String::new(),
        added_at: now.to_owned(),
    });
    record.classification = "classified".to_owned();
    record.updated_at = now.to_owned();
    Ok(())
}

#[cfg(test)]
pub fn add_treatment(
    record: &mut ContentMediaRecord,
    treatment: &str,
    now: &str,
) -> Result<(), String> {
    if !TREATMENTS.contains(&treatment) {
        return Err("Traitement absent du catalogue v4.".to_owned());
    }
    record.treatments.push(MediaTreatmentStep {
        id: format!("traitement-{}", uuid::Uuid::new_v4().simple()),
        treatment: treatment.to_owned(),
        note: String::new(),
        added_at: now.to_owned(),
    });
    record.updated_at = now.to_owned();
    Ok(())
}

#[cfg(test)]
pub fn derive_media(
    parent: &ContentMediaRecord,
    treatment: &str,
    now: &str,
) -> Result<ContentMediaRecord, String> {
    if !TREATMENTS.contains(&treatment) {
        return Err("Traitement absent du catalogue v4.".to_owned());
    }
    let mut derived = parent.clone();
    let suffix = uuid::Uuid::new_v4().simple().to_string();
    derived.media_id = format!("media-{}", &suffix[..8]);
    derived.source_ref = format!("{}#{}", parent.source_ref, treatment);
    derived.label = format!("{} · {}", parent.label, treatment_label(treatment));
    derived.surface = "tool".to_owned();
    derived.lineage = Some(MediaLineage {
        parent_media_id: parent.media_id.clone(),
        parent_source_ref: parent.source_ref.clone(),
        treatment: treatment.to_owned(),
    });
    derived.treatments.push(MediaTreatmentStep {
        id: format!("traitement-{}", &suffix[..8]),
        treatment: treatment.to_owned(),
        note: String::new(),
        added_at: now.to_owned(),
    });
    derived.added_at = now.to_owned();
    derived.updated_at = now.to_owned();
    Ok(derived)
}

#[cfg(test)]
pub fn treatment_label(value: &str) -> &'static str {
    match value {
        "montage-improvement" => "Amélioration du montage",
        "compilation" => "Compilation",
        "reuse-adaptation" => "Réutilisation / adaptation",
        "narrative-adaptation" => "Adaptation narrative",
        "immersive-text" => "Texte immersif",
        "reaction" => "Réaction",
        "mashup" => "Mashup",
        "template-reusable" => "Template réutilisable",
        "satisfying-loop" => "Boucle satisfaisante",
        "before-after" => "Avant / après",
        "listicle" => "Listicle",
        "quote-cards" => "Cartes de citations",
        "derivative-generation" => "Génération dérivée",
        "voiceover-addition" => "Ajout de voix off",
        "ai-voicing" => "Voix IA",
        _ => "Autre",
    }
}

#[cfg(test)]
pub fn origin_label(value: &str) -> &'static str {
    match value {
        "original" => "Contenu original",
        "reused" => "Contenu réutilisé",
        "hybrid" => "Hybride",
        _ => "À classer",
    }
}

pub fn workflow_requirements(records: &[ContentMediaRecord]) -> (Vec<&'static str>, &'static str) {
    let all_classified =
        !records.is_empty() && records.iter().all(|item| !item.segments.is_empty());
    let treatments = records
        .iter()
        .flat_map(|item| item.treatments.iter().map(|step| step.treatment.as_str()))
        .collect::<HashSet<_>>();
    let conservative = !all_classified || treatments.is_empty() || treatments.contains("other");
    if conservative {
        return (
            vec![
                "idea",
                "niche",
                "type",
                "rights",
                "brief",
                "script",
                "prompts",
                "images",
                "animation",
                "voice",
                "capcut",
                "quality",
                "publication",
            ],
            "optional",
        );
    }
    let mut stages = HashSet::new();
    let mut voice = "hidden";
    for treatment in treatments {
        match treatment {
            "montage-improvement"
            | "compilation"
            | "mashup"
            | "template-reusable"
            | "satisfying-loop"
            | "before-after" => {
                stages.extend(["capcut", "quality", "publication"]);
            }
            "derivative-generation" => {
                stages.extend([
                    "prompts",
                    "images",
                    "animation",
                    "capcut",
                    "quality",
                    "publication",
                ]);
                if voice == "hidden" {
                    voice = "optional";
                }
            }
            "reuse-adaptation"
            | "narrative-adaptation"
            | "immersive-text"
            | "reaction"
            | "listicle"
            | "quote-cards" => {
                stages.extend(["script", "capcut", "quality", "publication"]);
                if treatment != "immersive-text" {
                    stages.insert("voice");
                    if voice == "hidden" {
                        voice = "optional";
                    }
                }
            }
            "voiceover-addition" | "ai-voicing" => {
                stages.extend(["script", "voice", "capcut", "quality", "publication"]);
                voice = "required";
            }
            _ => {}
        }
    }
    let ordered = [
        "idea",
        "niche",
        "type",
        "rights",
        "brief",
        "script",
        "prompts",
        "images",
        "animation",
        "voice",
        "capcut",
        "quality",
        "publication",
    ];
    (
        ordered
            .into_iter()
            .filter(|stage| stages.contains(stage))
            .collect(),
        voice,
    )
}

/// Build source rows for non-persisted project assets in the format used by reconciliation.
pub fn artifact_values(artifacts: &[crate::storage::ArtifactRecord]) -> Vec<Value> {
    artifacts.iter().filter_map(|item| {
        let kind = if item.mime_type.starts_with("image/") { "image" }
            else if item.mime_type.starts_with("video/") { "video" }
            else if item.mime_type.starts_with("audio/") { "audio" }
            else { return None; };
        Some(serde_json::json!({"artifactId": item.artifact_id, "kind": kind, "name": item.name, "storageRef": item.storage_ref}))
    }).collect()
}

pub fn media_asset_values(rows: &[(String, String, String, String)]) -> Vec<Value> {
    rows.iter().map(|(id, name, kind, storage_ref)| serde_json::json!({"assetId": id, "name": name, "kind": kind, "storageRef": storage_ref})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reconciles_sources_without_losing_existing_classification() {
        let now = "2026-10-01T00:00:00.000Z";
        let content = json!({"media":[{"mediaId":"asset:a","sourceRef":"old","label":"old","kind":"image","surface":"asset","classification":"classified","segments":[{"id":"s1","kind":"source-ia","detail":"creee-par-toi","note":"","addedAt":now}],"treatments":[],"addedAt":now,"updatedAt":now}],"assets":[{"id":"a","src":"C:/a.png","fileName":"A.png"}],"workflow":{"media":[{"id":"clip-1","kind":"clip","fileName":"Rush.mp4"}]}});
        let records = reconcile_catalog(&content, &[], &[], None, now);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].source_ref, "C:/a.png");
        assert_eq!(records[0].segments[0].detail, "creee-par-toi");
        assert_eq!(records[1].kind, "video");
        assert_eq!(summarize(&records).classification, "original");
    }

    #[test]
    fn source_segments_and_derivatives_keep_lineage_and_origin() {
        let now = "2026-10-01T00:00:00.000Z";
        let mut root = record(
            "capcut:v1".to_owned(),
            "v1".to_owned(),
            "Rush.mp4".to_owned(),
            "video",
            "capcut",
            now,
        );
        add_origin_segment(&mut root, "source-existante", "brut", now).unwrap();
        add_origin_segment(&mut root, "source-ia", "creee-par-toi", now).unwrap();
        add_treatment(&mut root, "narrative-adaptation", now).unwrap();
        let derived = derive_media(&root, "voiceover-addition", now).unwrap();
        assert_eq!(origin_summary(&derived), "hybrid");
        assert_eq!(
            derived.lineage.as_ref().unwrap().parent_media_id,
            "capcut:v1"
        );
        assert_eq!(derived.treatments.len(), 2);
    }

    #[test]
    fn summary_stays_unclassified_until_media_segments_are_declared() {
        let now = "2026-10-01T00:00:00.000Z";
        let records = reconcile_catalog(
            &json!({"media":[]}),
            &[],
            &[],
            Some(&json!({"catalog":[{"mediaId":"v1","name":"Clip.mp4","kind":"video"}]})),
            now,
        );
        let summary = summarize(&records);
        assert_eq!(summary.classification, "unclassified");
        assert_eq!(summary.unclassified_count, 1);
    }

    #[test]
    fn project_summary_json_uses_the_web_schema_and_is_recomputed_from_segments() {
        let now = "2026-10-01T00:00:00.000Z";
        let mut media = record(
            "m1".to_owned(),
            "m1.mp4".to_owned(),
            "M1".to_owned(),
            "video",
            "capcut",
            now,
        );
        add_origin_segment(&mut media, "source-existante", "brut", now).unwrap();
        let media_value = serde_json::to_value([media]).unwrap();
        let summary = project_classification_summary_json(&media_value);
        assert_eq!(summary["classification"], "reused");
        assert_eq!(summary["mediaCount"], 1);
        assert_eq!(summary["classifiedCount"], 1);
        assert_eq!(summary["unclassifiedCount"], 0);
    }

    #[test]
    fn closed_catalog_validation_recomputes_classification_and_rejects_broken_lineage() {
        let now = "2026-10-01T00:00:00.000Z";
        let mut parent = record(
            "root".to_owned(),
            "root.mp4".to_owned(),
            "Root.mp4".to_owned(),
            "video",
            "capcut",
            now,
        );
        add_origin_segment(&mut parent, "source-existante", "reposte", now).unwrap();
        parent.classification = "unclassified".to_owned();
        let valid = validate_catalog(&[parent.clone()]).unwrap();
        assert_eq!(valid[0].classification, "classified");

        let mut child = derive_media(&parent, "montage-improvement", now).unwrap();
        child.lineage.as_mut().unwrap().parent_media_id = "missing-parent".to_owned();
        assert!(
            validate_catalog(&[parent.clone(), child])
                .unwrap_err()
                .contains("parent")
        );
        assert!(
            validate_catalog(&[parent.clone(), parent])
                .unwrap_err()
                .contains("mediaId dupliqué")
        );
    }

    #[test]
    fn search_matches_case_insensitive_terms_across_provenance_fields() {
        let now = "2026-10-01T00:00:00.000Z";
        let mut item = record(
            "capcut:scene-7".to_owned(),
            "C:/Rush/scene-7.mp4".to_owned(),
            "Plan rapproché".to_owned(),
            "video",
            "capcut",
            now,
        );
        add_origin_segment(&mut item, "source-existante", "brut", now).unwrap();
        item.segments[0].note = "à conserver pour la narration".to_owned();
        add_treatment(&mut item, "voiceover-addition", now).unwrap();

        assert!(matches_search(&item, "SCENE-7 narration"));
        assert!(matches_search(&item, "voiceover-addition"));
        assert!(matches_search(&item, "  "));
        assert!(!matches_search(&item, "scene-7 introuvable"));
    }
}
