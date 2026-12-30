use super::{
    CapabilityLabSummary, LabError, LabResult, ReferenceBlueprintRecord, database_error,
    serialization_error, skill_proposals::ensure_skill_proposals_table,
};
use crate::storage::Database;
use crate::workspace_hub::{HubError, store::WorkspaceHubStore};
use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

const BLUEPRINT_SCHEMA: &str =
    include_str!("../../schemas/capability-blueprint-request.v1.schema.json");
pub(super) const BLUEPRINT_COLUMNS: &str = "blueprint_id,account_id,channel_id,video_id,youtube_video_id,\
    reference_title,creator_title,hook_analysis,pacing_avg_cut_sec,visual_density_score,\
    motion_style,audio_design_notes,packaging_notes,required_capabilities_json,\
    upgrade_opportunities_json,created_at_ms,updated_at_ms";

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct BlueprintRequest {
    video_id: String,
    youtube_video_id: Option<String>,
    reference_title: Option<String>,
    creator_title: Option<String>,
    hook_analysis: Option<String>,
    pacing_avg_cut_sec: Option<f64>,
    visual_density_score: Option<i64>,
    motion_style: Option<String>,
    audio_design_notes: Option<String>,
    packaging_notes: Option<String>,
    required_capabilities: Option<Vec<String>>,
    upgrade_opportunities: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub(crate) struct LabContext {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    pub niche_topic: String,
}

pub struct CapabilityLabStore {
    pub(super) database: Database,
    pub(super) hub: WorkspaceHubStore,
}

impl CapabilityLabStore {
    pub fn open() -> LabResult<Self> {
        let database = Database::open().map_err(database_error)?;
        let hub = WorkspaceHubStore::open().map_err(from_hub)?;
        Self::build(database, hub)
    }

    #[cfg(test)]
    pub(crate) fn from_isolated(database: Database, hub: WorkspaceHubStore) -> LabResult<Self> {
        Self::build(database, hub)
    }

    pub fn build(database: Database, hub: WorkspaceHubStore) -> LabResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        let store = Self { database, hub };
        store.initialize()?;
        Ok(store)
    }

    fn initialize(&self) -> LabResult<()> {
        self.database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS capability_blueprints (
                    blueprint_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    video_id TEXT NOT NULL,
                    youtube_video_id TEXT NOT NULL DEFAULT '',
                    reference_title TEXT NOT NULL,
                    creator_title TEXT NOT NULL DEFAULT '',
                    hook_analysis TEXT NOT NULL DEFAULT '',
                    pacing_avg_cut_sec REAL NOT NULL DEFAULT 0.0,
                    visual_density_score INTEGER NOT NULL DEFAULT 0,
                    motion_style TEXT NOT NULL DEFAULT '',
                    audio_design_notes TEXT NOT NULL DEFAULT '',
                    packaging_notes TEXT NOT NULL DEFAULT '',
                    required_capabilities_json TEXT NOT NULL DEFAULT '[]',
                    upgrade_opportunities_json TEXT NOT NULL DEFAULT '[]',
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    UNIQUE(channel_id, video_id)
                );
                CREATE INDEX IF NOT EXISTS idx_capability_blueprints_channel
                    ON capability_blueprints(channel_id, updated_at_ms DESC);
                CREATE TABLE IF NOT EXISTS capability_benchmarks (
                    benchmark_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    video_id TEXT,
                    blueprint_id TEXT,
                    pattern_id TEXT,
                    project_id TEXT,
                    title TEXT NOT NULL,
                    segment_start_sec INTEGER NOT NULL DEFAULT 0,
                    segment_end_sec INTEGER NOT NULL DEFAULT 15,
                    target_capability TEXT NOT NULL DEFAULT '',
                    status TEXT NOT NULL DEFAULT 'planned',
                    verdict TEXT NOT NULL DEFAULT 'pending',
                    agent_commands_used_json TEXT NOT NULL DEFAULT '[]',
                    comparison_bundle_path TEXT NOT NULL DEFAULT '',
                    score_visual INTEGER,
                    score_pacing INTEGER,
                    score_audio INTEGER,
                    score_overall INTEGER,
                    findings TEXT NOT NULL DEFAULT '',
                    reusable_asset_ref TEXT NOT NULL DEFAULT '',
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_capability_benchmarks_channel
                    ON capability_benchmarks(channel_id, verdict, updated_at_ms DESC);
                CREATE TABLE IF NOT EXISTS capability_software_gaps (
                    gap_id TEXT PRIMARY KEY,
                    account_id TEXT NOT NULL,
                    channel_id TEXT NOT NULL,
                    benchmark_id TEXT,
                    video_id TEXT,
                    pattern_id TEXT,
                    title TEXT NOT NULL,
                    layer TEXT NOT NULL,
                    severity TEXT NOT NULL,
                    status TEXT NOT NULL DEFAULT 'open',
                    reference_timecode TEXT NOT NULL DEFAULT '',
                    evidence_path TEXT NOT NULL DEFAULT '',
                    symptom TEXT NOT NULL,
                    proposed_solution TEXT NOT NULL DEFAULT '',
                    target_lot TEXT NOT NULL DEFAULT '',
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_capability_gaps_channel
                    ON capability_software_gaps(channel_id, status, severity, updated_at_ms DESC);
                CREATE TABLE IF NOT EXISTS capability_tech_watch (
                    watch_id TEXT PRIMARY KEY,
                    source_repo TEXT NOT NULL,
                    release_tag TEXT NOT NULL,
                    title TEXT NOT NULL,
                    published_at TEXT NOT NULL DEFAULT '',
                    release_url TEXT NOT NULL DEFAULT '',
                    summary TEXT NOT NULL DEFAULT '',
                    highlights_json TEXT NOT NULL DEFAULT '[]',
                    status TEXT NOT NULL DEFAULT 'new',
                    promoted_gap_id TEXT,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    UNIQUE(source_repo, release_tag)
                );
                CREATE INDEX IF NOT EXISTS idx_capability_tech_watch_status
                    ON capability_tech_watch(status, updated_at_ms DESC);",
            )
            .map_err(database_error)?;
        ensure_skill_proposals_table(&self.database.connection)
    }

    pub(crate) fn active_context(&self, channel_id: Option<&str>) -> LabResult<LabContext> {
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        let requested = channel_id.map(str::trim).filter(|value| !value.is_empty());
        let channel = match requested {
            Some(requested) => summary
                .channels
                .iter()
                .find(|candidate| candidate.channel_id == requested)
                .ok_or_else(|| {
                    LabError::new(
                        "channel_not_found",
                        "Cette niche n’appartient pas au compte actif.",
                    )
                })?,
            None => &summary.active_channel,
        };
        Ok(LabContext {
            account_id: summary.active_account.account_id,
            channel_id: channel.channel_id.clone(),
            channel_name: channel.name.clone(),
            niche_topic: channel.niche_topic.clone(),
        })
    }

    pub(crate) fn ensure_unlocked(&self) -> LabResult<()> {
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        if summary.locked {
            return Err(LabError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de modifier le Capability Lab.",
            ));
        }
        Ok(())
    }

    pub(crate) fn project_exists(&self, project_id: &str) -> LabResult<bool> {
        self.database
            .connection
            .query_row(
                "SELECT EXISTS(
                    SELECT 1 FROM projects WHERE project_id=?1
                    UNION ALL
                    SELECT 1 FROM project_registry WHERE project_id=?1
                )",
                [project_id],
                |row| row.get(0),
            )
            .map_err(database_error)
    }

    pub(crate) fn mark_video_benchmarked(
        &self,
        context: &LabContext,
        video_id: Option<&str>,
    ) -> LabResult<()> {
        let Some(video_id) = video_id else {
            return Ok(());
        };
        let radar_ready: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='radar_videos')",
                [],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if !radar_ready {
            return Ok(());
        }
        self.database
            .connection
            .execute(
                "UPDATE radar_videos SET status='benchmarked', updated_at_ms=?1
                 WHERE account_id=?2 AND channel_id=?3 AND video_id=?4
                 AND status IN ('inbox','to_study')",
                params![
                    super::now_ms(),
                    context.account_id,
                    context.channel_id,
                    video_id
                ],
            )
            .map_err(database_error)?;
        Ok(())
    }
}

pub(crate) fn from_hub(error: HubError) -> LabError {
    LabError::new(error.code, error.message)
}

impl CapabilityLabStore {
    pub fn summary(&self, channel_id: Option<&str>) -> LabResult<CapabilityLabSummary> {
        let context = self.active_context(channel_id)?;
        let count = |sql: &str| -> LabResult<usize> {
            let value: i64 = self
                .database
                .connection
                .query_row(
                    sql,
                    params![context.account_id, context.channel_id],
                    |row| row.get(0),
                )
                .map_err(database_error)?;
            usize::try_from(value).map_err(database_error)
        };
        Ok(CapabilityLabSummary {
            account_id: context.account_id.clone(),
            channel_id: context.channel_id.clone(),
            channel_name: context.channel_name.clone(),
            niche_topic: context.niche_topic.clone(),
            blueprint_count: count(
                "SELECT COUNT(*) FROM capability_blueprints WHERE account_id=?1 AND channel_id=?2",
            )?,
            benchmark_count: count(
                "SELECT COUNT(*) FROM capability_benchmarks WHERE account_id=?1 AND channel_id=?2",
            )?,
            mastered_count: count(
                "SELECT COUNT(*) FROM capability_benchmarks WHERE account_id=?1 AND channel_id=?2 AND verdict='mastered'",
            )?,
            fragile_count: count(
                "SELECT COUNT(*) FROM capability_benchmarks WHERE account_id=?1 AND channel_id=?2 AND verdict='fragile'",
            )?,
            missing_gap_count: count(
                "SELECT COUNT(*) FROM capability_benchmarks WHERE account_id=?1 AND channel_id=?2 AND verdict='missing_gap'",
            )?,
            open_gap_count: count(
                "SELECT COUNT(*) FROM capability_software_gaps WHERE account_id=?1 AND channel_id=?2 AND status='open'",
            )?,
            critical_gap_count: count(
                "SELECT COUNT(*) FROM capability_software_gaps WHERE account_id=?1 AND channel_id=?2 AND status='open' AND severity='critical'",
            )?,
            new_tech_watch_count: self.count_new_tech_watch()?,
            pending_skill_proposal_count: self.count_pending_skill_proposals(&context)?,
            recent_benchmarks: self.list_benchmarks(Some(&context.channel_id), None, None, 8)?,
        })
    }

    pub fn list_blueprints(
        &self,
        channel_id: Option<&str>,
    ) -> LabResult<Vec<ReferenceBlueprintRecord>> {
        let context = self.active_context(channel_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {BLUEPRINT_COLUMNS} FROM capability_blueprints
                 WHERE account_id=?1 AND channel_id=?2 ORDER BY updated_at_ms DESC, blueprint_id"
            ))
            .map_err(database_error)?;
        statement
            .query_map(
                params![context.account_id, context.channel_id],
                blueprint_from_row,
            )
            .map_err(database_error)?
            .map(|row| row.map_err(database_error))
            .collect()
    }

    pub fn get_blueprint(
        &self,
        channel_id: Option<&str>,
        video_id: &str,
    ) -> LabResult<ReferenceBlueprintRecord> {
        let context = self.active_context(channel_id)?;
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {BLUEPRINT_COLUMNS} FROM capability_blueprints
                     WHERE account_id=?1 AND channel_id=?2 AND video_id=?3"
                ),
                params![context.account_id, context.channel_id, video_id],
                blueprint_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                LabError::new(
                    "blueprint_not_found",
                    "Blueprint introuvable dans cette niche.",
                )
            })
    }

    pub fn upsert_blueprint(
        &self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> LabResult<ReferenceBlueprintRecord> {
        self.ensure_unlocked()?;
        validate_payload(payload, BLUEPRINT_SCHEMA)?;
        let request: BlueprintRequest = parse_payload(payload)?;
        let context = self.active_context(channel_id)?;
        let video_id = required(&request.video_id, "video_id")?;
        let radar_ready: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='radar_videos')",
                [],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        let fallback_title = if radar_ready {
            self.database
                .connection
                .query_row(
                    "SELECT title FROM radar_videos
                     WHERE account_id=?1 AND channel_id=?2 AND video_id=?3",
                    params![context.account_id, context.channel_id, video_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(database_error)?
        } else {
            None
        };
        let now = super::now_ms();
        let blueprint_id = format!("bp_{}", Uuid::new_v4().simple());
        let required = request.required_capabilities.unwrap_or_default();
        let opportunities = request.upgrade_opportunities.unwrap_or_default();
        let required_json = serde_json::to_string(&required).map_err(serialization_error)?;
        let opportunities_json =
            serde_json::to_string(&opportunities).map_err(serialization_error)?;
        self.database
            .connection
            .execute(
                "INSERT INTO capability_blueprints
                 (blueprint_id,account_id,channel_id,video_id,youtube_video_id,reference_title,
                  creator_title,hook_analysis,pacing_avg_cut_sec,visual_density_score,motion_style,
                  audio_design_notes,packaging_notes,required_capabilities_json,
                  upgrade_opportunities_json,created_at_ms,updated_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?16)
                 ON CONFLICT(channel_id,video_id) DO UPDATE SET
                   youtube_video_id=excluded.youtube_video_id,
                   reference_title=excluded.reference_title,creator_title=excluded.creator_title,
                   hook_analysis=excluded.hook_analysis,pacing_avg_cut_sec=excluded.pacing_avg_cut_sec,
                   visual_density_score=excluded.visual_density_score,motion_style=excluded.motion_style,
                   audio_design_notes=excluded.audio_design_notes,packaging_notes=excluded.packaging_notes,
                   required_capabilities_json=excluded.required_capabilities_json,
                   upgrade_opportunities_json=excluded.upgrade_opportunities_json,
                   updated_at_ms=excluded.updated_at_ms
                 WHERE capability_blueprints.account_id=excluded.account_id",
                params![
                    blueprint_id,
                    context.account_id,
                    context.channel_id,
                    video_id,
                    request.youtube_video_id.unwrap_or_default(),
                    request
                        .reference_title
                        .or(fallback_title)
                        .unwrap_or_default()
                        .trim(),
                    request.creator_title.unwrap_or_default().trim(),
                    request.hook_analysis.unwrap_or_default().trim(),
                    finite_or_zero(request.pacing_avg_cut_sec.unwrap_or_default())?,
                    request.visual_density_score.unwrap_or_default(),
                    request.motion_style.unwrap_or_default().trim(),
                    request.audio_design_notes.unwrap_or_default().trim(),
                    request.packaging_notes.unwrap_or_default().trim(),
                    required_json,
                    opportunities_json,
                    now
                ],
            )
            .map_err(database_error)?;
        self.get_blueprint(Some(&context.channel_id), &video_id)
    }
}

fn blueprint_from_row(row: &Row<'_>) -> rusqlite::Result<ReferenceBlueprintRecord> {
    Ok(ReferenceBlueprintRecord {
        blueprint_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        video_id: row.get(3)?,
        youtube_video_id: row.get(4)?,
        reference_title: row.get(5)?,
        creator_title: row.get(6)?,
        hook_analysis: row.get(7)?,
        pacing_avg_cut_sec: row.get(8)?,
        visual_density_score: row.get(9)?,
        motion_style: row.get(10)?,
        audio_design_notes: row.get(11)?,
        packaging_notes: row.get(12)?,
        required_capabilities: parse_json_column(row.get(13)?)?,
        upgrade_opportunities: parse_json_column(row.get(14)?)?,
        created_at_ms: row.get(15)?,
        updated_at_ms: row.get(16)?,
    })
}

pub(super) fn validate_payload(payload: &Value, schema_raw: &str) -> LabResult<()> {
    let schema: Value = serde_json::from_str(schema_raw).map_err(serialization_error)?;
    validate_schema_value(&schema, &schema, payload, "$").map_err(|error| {
        invalid(
            "request",
            &format!("Requête Capability Lab invalide : {error}"),
        )
    })
}

fn validate_schema_value(
    root: &Value,
    schema: &Value,
    value: &Value,
    path: &str,
) -> Result<(), String> {
    if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
        let target = reference
            .strip_prefix("#/$defs/")
            .and_then(|name| root.get("$defs")?.get(name))
            .ok_or_else(|| format!("{path}: référence de schéma inconnue"))?;
        return validate_schema_value(root, target, value, path);
    }

    if let Some(expected) = schema.get("type") {
        let matches = match expected {
            Value::String(expected) => matches_schema_type(value, expected),
            Value::Array(types) => types
                .iter()
                .filter_map(Value::as_str)
                .any(|expected| matches_schema_type(value, expected)),
            _ => false,
        };
        if !matches {
            return Err(format!("{path}: type de valeur invalide"));
        }
    }

    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for field in required.iter().filter_map(Value::as_str) {
            if value.get(field).is_none() {
                return Err(format!("{path}.{field}: champ requis"));
            }
        }
    }

    if schema.get("additionalProperties") == Some(&Value::Bool(false))
        && let (Some(object), Some(properties)) = (
            value.as_object(),
            schema.get("properties").and_then(Value::as_object),
        )
        && let Some(key) = object.keys().find(|key| !properties.contains_key(*key))
    {
        return Err(format!("{path}.{key}: propriété inconnue"));
    }

    if let (Some(object), Some(properties)) = (
        value.as_object(),
        schema.get("properties").and_then(Value::as_object),
    ) {
        for (key, child_schema) in properties {
            if let Some(child) = object.get(key) {
                validate_schema_value(root, child_schema, child, &format!("{path}.{key}"))?;
            }
        }
    }

    if let Some(items_schema) = schema.get("items")
        && let Some(items) = value.as_array()
    {
        for (index, item) in items.iter().enumerate() {
            validate_schema_value(root, items_schema, item, &format!("{path}[{index}]"))?;
        }
    }

    if let Some(choices) = schema.get("anyOf").and_then(Value::as_array)
        && !choices
            .iter()
            .any(|choice| validate_schema_value(root, choice, value, path).is_ok())
    {
        return Err(format!(
            "{path}: aucun des schémas alternatifs ne correspond"
        ));
    }

    if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
        && !allowed.iter().any(|candidate| candidate == value)
    {
        return Err(format!("{path}: valeur absente de l’énumération autorisée"));
    }

    if let Some(string) = value.as_str() {
        let length = string.chars().count();
        if schema
            .get("minLength")
            .and_then(Value::as_u64)
            .is_some_and(|minimum| length < minimum as usize)
            || schema
                .get("maxLength")
                .and_then(Value::as_u64)
                .is_some_and(|maximum| length > maximum as usize)
        {
            return Err(format!("{path}: longueur de texte hors limites"));
        }
    }

    if let Some(array) = value.as_array()
        && schema
            .get("maxItems")
            .and_then(Value::as_u64)
            .is_some_and(|maximum| array.len() > maximum as usize)
    {
        return Err(format!("{path}: trop d’éléments"));
    }

    if let Some(number) = value.as_f64()
        && (schema
            .get("minimum")
            .and_then(Value::as_f64)
            .is_some_and(|minimum| number < minimum)
            || schema
                .get("maximum")
                .and_then(Value::as_f64)
                .is_some_and(|maximum| number > maximum))
    {
        return Err(format!("{path}: nombre hors limites"));
    }
    Ok(())
}

fn matches_schema_type(value: &Value, expected: &str) -> bool {
    match expected {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        "number" => value.is_number(),
        "integer" => value
            .as_f64()
            .is_some_and(|number| number.is_finite() && number.fract() == 0.0),
        _ => false,
    }
}

pub(super) fn parse_payload<T: for<'de> Deserialize<'de>>(payload: &Value) -> LabResult<T> {
    serde_json::from_value(payload.clone())
        .map_err(|error| invalid("request", &format!("Requête invalide : {error}")))
}

pub(super) fn validate_segment(start: i64, end: i64) -> LabResult<()> {
    if !(0..=86_400).contains(&start) || !(start..=86_400).contains(&end) {
        return Err(invalid(
            "segment",
            "La plage benchmark doit respecter 0 <= début <= fin <= 86400.",
        ));
    }
    Ok(())
}

pub(super) fn validate_scores(scores: [Option<i64>; 4]) -> LabResult<()> {
    if scores
        .into_iter()
        .flatten()
        .any(|score| !(0..=100).contains(&score))
    {
        return Err(invalid(
            "score",
            "Chaque score doit être compris entre 0 et 100.",
        ));
    }
    Ok(())
}

pub(super) fn overall_score(
    explicit: Option<i64>,
    visual: Option<i64>,
    pacing: Option<i64>,
    audio: Option<i64>,
) -> LabResult<Option<i64>> {
    validate_scores([explicit, visual, pacing, audio])?;
    Ok(explicit.or_else(|| Some((visual? + pacing? + audio? + 1) / 3)))
}

pub(super) fn finite_or_zero(value: f64) -> LabResult<f64> {
    if value.is_finite() && (0.0..=3600.0).contains(&value) {
        Ok(value)
    } else {
        Err(invalid(
            "pacing_avg_cut_sec",
            "Le rythme moyen doit être un nombre fini compris entre 0 et 3600.",
        ))
    }
}

pub(super) fn validate_enum(value: &str, values: &[&str], field: &str) -> LabResult<()> {
    if values.contains(&value) {
        Ok(())
    } else {
        Err(invalid(field, &format!("Valeur inconnue pour {field}.")))
    }
}

pub(super) fn normalize_gap_filter(status: Option<&str>) -> LabResult<Option<&str>> {
    match status.map(str::trim).filter(|value| !value.is_empty()) {
        None | Some("all") => Ok(None),
        Some(status) => {
            validate_enum(status, &super::GAP_STATUSES, "status")?;
            Ok(Some(status))
        }
    }
}

pub(super) fn required(value: &str, field: &str) -> LabResult<String> {
    required_opt(Some(value), field, true)
}

pub(super) fn required_opt(value: Option<&str>, field: &str, required: bool) -> LabResult<String> {
    let value = value.unwrap_or_default().trim();
    if value.is_empty() && required {
        return Err(invalid(field, &format!("Le champ {field} est requis.")));
    }
    Ok(value.to_owned())
}

pub(super) fn trim_optional(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

pub(super) fn invalid(field: &str, message: &str) -> LabError {
    let _ = field;
    LabError::new("invalid_request", message)
}

pub(super) fn parse_json_column<T: for<'de> Deserialize<'de>>(
    value: String,
) -> rusqlite::Result<T> {
    serde_json::from_str(&value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            value.len(),
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}
