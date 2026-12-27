//! Registre Vivant Universel des Formats Visuels (36 built-ins + extension SQLite)
//! et moteur de recommandation déterministe multi-domaines.

use crate::storage::Database;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

pub const BUILTIN_CATALOG_JSON: &str =
    include_str!("../../resources/editing-studio/visual-formats-catalog.v1.json");

pub const DOMAIN_ARCHETYPES: [&str; 9] = [
    "documentary_investigation",
    "education_tutorial",
    "storytelling_fiction",
    "entertainment_quiz_ranking",
    "product_review_comparison",
    "lifestyle_wellness_mindset",
    "news_commentary_sports",
    "short_form_vertical",
    "custom",
];

pub const SCENE_INTENTS: [&str; 12] = [
    "hook_attention",
    "prove_fact_source",
    "show_data_metric",
    "compare_evaluate",
    "explain_mechanism",
    "demonstrate_howto",
    "locate_journey",
    "tell_story_character",
    "entertain_gamify",
    "showcase_product_object",
    "evoke_emotion_breathe",
    "transition_cta_chapter",
];

pub const VISUAL_FORMAT_FAMILIES: [&str; 9] = [
    "proof_archive",
    "data_comparison",
    "explainer_education",
    "typography_ui",
    "storytelling_craft",
    "entertainment_interactive",
    "cinema_atmosphere",
    "spatial_3d",
    "custom_discovered",
];

pub const GENERATION_METHODS: [&str; 8] = [
    "reuse_archive",
    "template_svg_html",
    "stage_25d",
    "frame_parallax",
    "video_broll",
    "threejs_3d",
    "ai_generative",
    "hybrid",
];

pub const COST_TIERS: [&str; 2] = ["free_zero_eur", "free_quota_ai"];
pub const MATURITY_STATUSES: [&str; 4] = [
    "native_ready",
    "template_ready",
    "ai_hybrid",
    "software_gap",
];
pub const ROI_TIERS: [&str; 3] = ["S", "A", "B"];
pub const ASPECT_RATIOS: [&str; 3] = ["16:9", "9:16", "1:1"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecommendedDurationSec {
    pub min: f32,
    pub ideal: f32,
    pub max: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VisualFormatRecord {
    pub format_id: String,
    pub name_fr: String,
    pub family: String,
    pub summary_fr: String,
    pub best_for_intents: Vec<String>,
    #[serde(default)]
    pub avoid_for_intents: Vec<String>,
    pub domain_affinities: Vec<String>,
    pub aspect_ratios: Vec<String>,
    pub generation_method: String,
    pub engine_targets: Vec<String>,
    pub track_content_recipe: Vec<String>,
    pub cost_tier: String,
    pub maturity_status: String,
    pub recommended_duration_sec: RecommendedDurationSec,
    pub base_roi_tier: String,
    #[serde(default)]
    pub source_pattern_id: String,
    #[serde(default)]
    pub is_custom: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualFormatListFilter {
    pub domain: Option<String>,
    pub family: Option<String>,
    pub intent: Option<String>,
    pub maturity: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualFormatRecommendQuery {
    pub intent: String,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub aspect_ratio: Option<String>,
    #[serde(default)]
    pub recent_format_ids: Vec<String>,
    #[serde(default)]
    pub preferred_format_ids: Vec<String>,
    #[serde(default)]
    pub avoid_format_ids: Vec<String>,
    #[serde(default = "default_true")]
    pub zero_cost_first: bool,
    #[serde(default = "default_limit")]
    pub limit: usize,
}

fn default_true() -> bool {
    true
}

fn default_limit() -> usize {
    5
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualFormatScoreBreakdown {
    pub intent_bonus: i32,
    pub domain_bonus: i32,
    pub preference_bonus: i32,
    pub aspect_bonus: i32,
    pub roi_bonus: i32,
    pub cost_bonus: i32,
    pub maturity_bonus: i32,
    pub repeat_penalty: i32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisualFormatRecommendation {
    pub score: i32,
    pub score_breakdown: VisualFormatScoreBreakdown,
    pub format: VisualFormatRecord,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn is_valid_format_slug(value: &str) -> bool {
    let bytes = value.as_bytes();
    (2..=64).contains(&bytes.len())
        && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'_')
}

pub fn ensure_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS studio_custom_visual_formats (
            format_id TEXT PRIMARY KEY,
            payload_json TEXT NOT NULL,
            source_pattern_id TEXT NOT NULL DEFAULT '',
            created_at_ms INTEGER NOT NULL,
            updated_at_ms INTEGER NOT NULL
        );",
    )
    .map_err(|err| format!("Échec d'initialisation studio_custom_visual_formats : {err}"))
}

pub fn builtin_formats() -> Result<Vec<VisualFormatRecord>, String> {
    let records: Vec<VisualFormatRecord> = serde_json::from_str(BUILTIN_CATALOG_JSON)
        .map_err(|err| format!("Catalogue built-in visual-formats invalide : {err}"))?;
    Ok(records)
}

pub fn validate_format(record: &VisualFormatRecord) -> Result<(), String> {
    if !is_valid_format_slug(&record.format_id) {
        return Err(format!(
            "formatId invalide '{}' (snake_case 2..=64 car.).",
            record.format_id
        ));
    }
    if record.name_fr.trim().is_empty() || record.name_fr.chars().count() > 80 {
        return Err("nameFr doit contenir entre 1 et 80 caractères.".to_owned());
    }
    if !VISUAL_FORMAT_FAMILIES.contains(&record.family.as_str()) {
        return Err(format!("family invalide '{}'.", record.family));
    }
    if record.summary_fr.trim().is_empty() || record.summary_fr.chars().count() > 240 {
        return Err("summaryFr doit contenir entre 1 et 240 caractères.".to_owned());
    }
    if record.best_for_intents.is_empty() || record.best_for_intents.len() > 4 {
        return Err("bestForIntents doit contenir entre 1 et 4 intentions.".to_owned());
    }
    for intent in record
        .best_for_intents
        .iter()
        .chain(record.avoid_for_intents.iter())
    {
        if !SCENE_INTENTS.contains(&intent.as_str()) {
            return Err(format!("sceneIntent invalide '{intent}'."));
        }
    }
    if record.avoid_for_intents.len() > 4 {
        return Err("avoidForIntents accepte au plus 4 intentions.".to_owned());
    }
    if record.domain_affinities.is_empty() || record.domain_affinities.len() > 9 {
        return Err("domainAffinities doit contenir entre 1 et 9 domaines.".to_owned());
    }
    for domain in &record.domain_affinities {
        if !DOMAIN_ARCHETYPES.contains(&domain.as_str()) {
            return Err(format!("domainArchetype invalide '{domain}'."));
        }
    }
    if record.aspect_ratios.is_empty() || record.aspect_ratios.len() > 3 {
        return Err("aspectRatios doit contenir entre 1 et 3 ratios.".to_owned());
    }
    for aspect in &record.aspect_ratios {
        if !ASPECT_RATIOS.contains(&aspect.as_str()) {
            return Err(format!("aspectRatio invalide '{aspect}'."));
        }
    }
    if !GENERATION_METHODS.contains(&record.generation_method.as_str()) {
        return Err(format!(
            "generationMethod invalide '{}'.",
            record.generation_method
        ));
    }
    if record.engine_targets.is_empty() || record.engine_targets.len() > 6 {
        return Err("engineTargets doit contenir entre 1 et 6 entrées.".to_owned());
    }
    if record.track_content_recipe.is_empty() || record.track_content_recipe.len() > 4 {
        return Err("trackContentRecipe doit contenir entre 1 et 4 étapes.".to_owned());
    }
    for step in &record.track_content_recipe {
        if step.trim().is_empty() || step.chars().count() > 160 {
            return Err("Chaque étape trackContentRecipe doit faire 1..=160 caractères.".to_owned());
        }
    }
    if !COST_TIERS.contains(&record.cost_tier.as_str()) {
        return Err(format!("costTier invalide '{}'.", record.cost_tier));
    }
    if !MATURITY_STATUSES.contains(&record.maturity_status.as_str()) {
        return Err(format!(
            "maturityStatus invalide '{}'.",
            record.maturity_status
        ));
    }
    if !ROI_TIERS.contains(&record.base_roi_tier.as_str()) {
        return Err(format!("baseRoiTier invalide '{}'.", record.base_roi_tier));
    }
    let dur = &record.recommended_duration_sec;
    if dur.min <= 0.0 || dur.ideal < dur.min || dur.max < dur.ideal {
        return Err("recommendedDurationSec invalide (min <= ideal <= max, > 0).".to_owned());
    }
    Ok(())
}

pub fn load_merged_formats(conn: &Connection) -> Result<Vec<VisualFormatRecord>, String> {
    ensure_schema(conn)?;
    let mut map: BTreeMap<String, VisualFormatRecord> = BTreeMap::new();
    for item in builtin_formats()? {
        map.insert(item.format_id.clone(), item);
    }
    let mut stmt = conn
        .prepare("SELECT payload_json, source_pattern_id FROM studio_custom_visual_formats")
        .map_err(|err| format!("Lecture studio_custom_visual_formats impossible : {err}"))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|err| format!("Itération studio_custom_visual_formats impossible : {err}"))?;
    for row in rows {
        let (payload, source_pattern_id) =
            row.map_err(|err| format!("Ligne studio_custom_visual_formats invalide : {err}"))?;
        let mut record: VisualFormatRecord = serde_json::from_str(&payload)
            .map_err(|err| format!("JSON custom visual_format invalide : {err}"))?;
        if record.source_pattern_id.is_empty() && !source_pattern_id.is_empty() {
            record.source_pattern_id = source_pattern_id;
        }
        record.is_custom = true;
        map.insert(record.format_id.clone(), record);
    }
    Ok(map.into_values().collect())
}

pub fn list_formats(
    db: &Database,
    filter: &VisualFormatListFilter,
) -> Result<Vec<VisualFormatRecord>, String> {
    let conn = &db.connection;
    let mut items = load_merged_formats(conn)?;
    if let Some(domain) = filter.domain.as_deref().filter(|s| !s.trim().is_empty()) {
        items.retain(|f| f.domain_affinities.iter().any(|d| d == domain));
    }
    if let Some(family) = filter.family.as_deref().filter(|s| !s.trim().is_empty()) {
        items.retain(|f| f.family == family);
    }
    if let Some(intent) = filter.intent.as_deref().filter(|s| !s.trim().is_empty()) {
        items.retain(|f| f.best_for_intents.iter().any(|i| i == intent));
    }
    if let Some(maturity) = filter.maturity.as_deref().filter(|s| !s.trim().is_empty()) {
        items.retain(|f| f.maturity_status == maturity);
    }
    Ok(items)
}

pub fn show_format(db: &Database, format_id: &str) -> Result<VisualFormatRecord, String> {
    let items = load_merged_formats(&db.connection)?;
    items
        .into_iter()
        .find(|f| f.format_id == format_id)
        .ok_or_else(|| format!("Format visuel introuvable : '{format_id}'."))
}

pub fn upsert_format(
    db: &Database,
    mut record: VisualFormatRecord,
) -> Result<VisualFormatRecord, String> {
    validate_format(&record)?;
    record.is_custom = true;
    let payload = serde_json::to_string(&record)
        .map_err(|err| format!("Sérialisation visual_format impossible : {err}"))?;
    let conn = &db.connection;
    ensure_schema(conn)?;
    let ts = now_ms();
    conn.execute(
        "INSERT INTO studio_custom_visual_formats (format_id, payload_json, source_pattern_id, created_at_ms, updated_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(format_id) DO UPDATE SET
            payload_json = excluded.payload_json,
            source_pattern_id = excluded.source_pattern_id,
            updated_at_ms = excluded.updated_at_ms",
        params![record.format_id, payload, record.source_pattern_id, ts],
    )
    .map_err(|err| format!("Écriture studio_custom_visual_formats impossible : {err}"))?;
    Ok(record)
}

pub fn delete_custom_format(db: &Database, format_id: &str) -> Result<Value, String> {
    let conn = &db.connection;
    ensure_schema(conn)?;
    let exists: Option<String> = conn
        .query_row(
            "SELECT format_id FROM studio_custom_visual_formats WHERE format_id = ?1",
            params![format_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| format!("Vérification suppression visual_format impossible : {err}"))?;
    if exists.is_none() {
        return Err(format!(
            "Aucun format custom/override '{format_id}' à supprimer (les 36 built-ins ne sont pas supprimables)."
        ));
    }
    conn.execute(
        "DELETE FROM studio_custom_visual_formats WHERE format_id = ?1",
        params![format_id],
    )
    .map_err(|err| format!("Suppression studio_custom_visual_formats impossible : {err}"))?;
    Ok(json!({ "deleted": true, "formatId": format_id }))
}

pub fn recommend_formats(
    db: &Database,
    query: &VisualFormatRecommendQuery,
) -> Result<Vec<VisualFormatRecommendation>, String> {
    if !SCENE_INTENTS.contains(&query.intent.as_str()) {
        return Err(format!("sceneIntent invalide '{}'.", query.intent));
    }
    let domain = query.domain.as_deref().filter(|s| !s.trim().is_empty());
    if let Some(d) = domain
        && !DOMAIN_ARCHETYPES.contains(&d)
    {
        return Err(format!("domainArchetype invalide '{d}'."));
    }
    let aspect = query
        .aspect_ratio
        .as_deref()
        .filter(|s| !s.trim().is_empty());
    if let Some(a) = aspect
        && !ASPECT_RATIOS.contains(&a)
    {
        return Err(format!("aspectRatio invalide '{a}'."));
    }
    let items = load_merged_formats(&db.connection)?;
    let last_id = query.recent_format_ids.last().map(String::as_str);
    let prev_id = if query.recent_format_ids.len() >= 2 {
        Some(query.recent_format_ids[query.recent_format_ids.len() - 2].as_str())
    } else {
        None
    };

    let mut ranked: Vec<VisualFormatRecommendation> = items
        .into_iter()
        .map(|format| {
            let intent_bonus = if format.best_for_intents.iter().any(|i| i == &query.intent) {
                40
            } else if format.avoid_for_intents.iter().any(|i| i == &query.intent) {
                -60
            } else {
                0
            };
            let domain_bonus = match domain {
                Some(d) if format.domain_affinities.iter().any(|x| x == d) => 25,
                _ => 0,
            };
            let preference_bonus = if query.preferred_format_ids.contains(&format.format_id) {
                15
            } else if query.avoid_format_ids.contains(&format.format_id) {
                -50
            } else {
                0
            };
            let aspect_bonus = match aspect {
                Some(a) if format.aspect_ratios.iter().any(|x| x == a) => 12,
                Some(_) => -30,
                None => 0,
            };
            let roi_bonus = match format.base_roi_tier.as_str() {
                "S" => 10,
                "A" => 6,
                _ => 2,
            };
            let cost_bonus = if query.zero_cost_first && format.cost_tier == "free_zero_eur" {
                8
            } else if query.zero_cost_first
                && format.cost_tier == "free_quota_ai"
                && query.intent != "hook_attention"
                && domain != Some("storytelling_fiction")
            {
                -10
            } else {
                0
            };
            let maturity_bonus = match format.maturity_status.as_str() {
                "native_ready" => 5,
                "template_ready" => 2,
                "software_gap" => -20,
                _ => 0,
            };
            let repeat_penalty = if last_id == Some(format.format_id.as_str()) {
                -45
            } else if prev_id == Some(format.format_id.as_str()) {
                -22
            } else {
                0
            };
            let score = intent_bonus
                + domain_bonus
                + preference_bonus
                + aspect_bonus
                + roi_bonus
                + cost_bonus
                + maturity_bonus
                + repeat_penalty;
            VisualFormatRecommendation {
                score,
                score_breakdown: VisualFormatScoreBreakdown {
                    intent_bonus,
                    domain_bonus,
                    preference_bonus,
                    aspect_bonus,
                    roi_bonus,
                    cost_bonus,
                    maturity_bonus,
                    repeat_penalty,
                },
                format,
            }
        })
        .collect();

    ranked.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.format.format_id.cmp(&b.format.format_id))
    });
    let limit = query.limit.clamp(1, 12);
    ranked.truncate(limit);
    Ok(ranked)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn builtin_catalog_loads_all_36_valid_formats_across_all_domains() {
        let formats = builtin_formats().expect("catalog must parse");
        assert_eq!(formats.len(), 36);
        let mut ids = BTreeSet::new();
        let mut domains = BTreeSet::new();
        for f in &formats {
            validate_format(f).expect("every built-in format must be valid");
            assert!(ids.insert(f.format_id.clone()), "duplicate {}", f.format_id);
            for d in &f.domain_affinities {
                domains.insert(d.clone());
            }
        }
        for d in DOMAIN_ARCHETYPES {
            assert!(domains.contains(d), "missing domain coverage for {d}");
        }
    }

    fn open_test_db(tag: &str) -> Database {
        let dir = std::env::temp_dir().join(format!(
            "tc-vf-{tag}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        Database::open_at(&dir).expect("test db")
    }

    #[test]
    fn recommend_adapts_ranking_to_domain_and_penalizes_recent_repeats() {
        let db = open_test_db("rec");
        let edu = recommend_formats(
            &db,
            &VisualFormatRecommendQuery {
                intent: "demonstrate_howto".to_owned(),
                domain: Some("education_tutorial".to_owned()),
                aspect_ratio: Some("16:9".to_owned()),
                recent_format_ids: vec![],
                preferred_format_ids: vec![],
                avoid_format_ids: vec![],
                zero_cost_first: true,
                limit: 3,
            },
        )
        .expect("edu rec");
        assert!(edu.iter().any(|r| {
            r.format.format_id == "code_terminal_walkthrough"
                || r.format.format_id == "screencast_ui_zoom"
        }));

        let review = recommend_formats(
            &db,
            &VisualFormatRecommendQuery {
                intent: "compare_evaluate".to_owned(),
                domain: Some("product_review_comparison".to_owned()),
                aspect_ratio: Some("16:9".to_owned()),
                recent_format_ids: vec![],
                preferred_format_ids: vec![],
                avoid_format_ids: vec![],
                zero_cost_first: true,
                limit: 3,
            },
        )
        .expect("review rec");
        assert!(review.iter().any(|r| {
            r.format.format_id == "spec_table_scorecard"
                || r.format.format_id == "split_screen_ab"
        }));

        let quiz = recommend_formats(
            &db,
            &VisualFormatRecommendQuery {
                intent: "entertain_gamify".to_owned(),
                domain: Some("entertainment_quiz_ranking".to_owned()),
                aspect_ratio: Some("16:9".to_owned()),
                recent_format_ids: vec![],
                preferred_format_ids: vec![],
                avoid_format_ids: vec![],
                zero_cost_first: true,
                limit: 3,
            },
        )
        .expect("quiz rec");
        assert!(quiz.iter().any(|r| {
            r.format.format_id == "quiz_countdown_board"
                || r.format.format_id == "ranking_tierlist_countdown"
        }));

        let top_before = edu[0].format.format_id.clone();
        let edu_after = recommend_formats(
            &db,
            &VisualFormatRecommendQuery {
                intent: "demonstrate_howto".to_owned(),
                domain: Some("education_tutorial".to_owned()),
                aspect_ratio: Some("16:9".to_owned()),
                recent_format_ids: vec![top_before.clone()],
                preferred_format_ids: vec![],
                avoid_format_ids: vec![],
                zero_cost_first: true,
                limit: 3,
            },
        )
        .expect("edu after repeat");
        assert_ne!(edu_after[0].format.format_id, top_before);
    }

    #[test]
    fn custom_format_upsert_persists_and_extends_living_registry() {
        let db = open_test_db("upsert");
        let custom = VisualFormatRecord {
            format_id: "radar_emerging_split_hud".to_owned(),
            name_fr: "HUD scindé émergent Radar".to_owned(),
            family: "custom_discovered".to_owned(),
            summary_fr: "Format repéré dans Creators Radar pour comparaisons rapides.".to_owned(),
            best_for_intents: vec!["compare_evaluate".to_owned()],
            avoid_for_intents: vec![],
            domain_affinities: vec!["product_review_comparison".to_owned()],
            aspect_ratios: vec!["16:9".to_owned(), "9:16".to_owned()],
            generation_method: "template_svg_html".to_owned(),
            engine_targets: vec!["hyperframes".to_owned()],
            track_content_recipe: vec!["Appliquer le gabarit HUD scindé.".to_owned()],
            cost_tier: "free_zero_eur".to_owned(),
            maturity_status: "template_ready".to_owned(),
            recommended_duration_sec: RecommendedDurationSec {
                min: 2.5,
                ideal: 4.0,
                max: 6.0,
            },
            base_roi_tier: "A".to_owned(),
            source_pattern_id: "pat_radar_01".to_owned(),
            is_custom: true,
        };
        upsert_format(&db, custom).expect("upsert custom");
        let all = list_formats(&db, &VisualFormatListFilter::default()).expect("list");
        assert_eq!(all.len(), 37);
        assert!(all.iter().any(|f| f.format_id == "radar_emerging_split_hud"));
        delete_custom_format(&db, "radar_emerging_split_hud").expect("delete custom");
        let after = list_formats(&db, &VisualFormatListFilter::default()).expect("list after");
        assert_eq!(after.len(), 36);
    }
}
