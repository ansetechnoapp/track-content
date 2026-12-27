//! Schéma SQLite et store des piliers du plan de chaîne.

use super::{
    ChannelPillarRecord, ChannelPlanBoard, ChannelPlanGapBrief, ChannelPlanItemRecord,
    ChannelPlanStatusCounts, ChannelPlanSummary, MAX_PILLARS_PER_CHANNEL, PILLAR_FORMATS,
    PlanError, PlanResult, database_error, from_hub, from_lab, from_planner, from_radar, now_ms,
    parse_payload, pillar_health, serialization_error, split_channel_id, text_between,
    validate_slug,
};
use crate::active_planner::store::ActivePlannerStore;
use crate::capability_lab::store::CapabilityLabStore;
use crate::channel_analytics::{AnalyticsPlatform, PillarDriftReport};
use crate::creators_radar::store::CreatorsRadarStore;
use crate::storage::Database;
use crate::workspace_hub::{ChannelDna, store::WorkspaceHubStore};
use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use uuid::Uuid;

pub(crate) const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS channel_pillars (
    pillar_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    slug TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    target_share_pct INTEGER NOT NULL DEFAULT 0,
    default_format TEXT NOT NULL DEFAULT 'deep_dive',
    priority INTEGER NOT NULL DEFAULT 50,
    archived INTEGER NOT NULL DEFAULT 0,
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL,
    UNIQUE(channel_id, slug)
);
CREATE INDEX IF NOT EXISTS idx_channel_pillars_channel
    ON channel_pillars(account_id, channel_id, archived, priority DESC, slug ASC);

CREATE TABLE IF NOT EXISTS channel_plan_items (
    item_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    pillar_id TEXT,
    title TEXT NOT NULL,
    angle TEXT NOT NULL DEFAULT '',
    hook_seed TEXT NOT NULL DEFAULT '',
    target_audience_promise TEXT NOT NULL DEFAULT '',
    thumbnail_concept TEXT NOT NULL DEFAULT '',
    target_duration_sec INTEGER NOT NULL DEFAULT 600,
    source_video_ids_json TEXT NOT NULL DEFAULT '[]',
    source_gap_ids_json TEXT NOT NULL DEFAULT '[]',
    project_skill_seed_json TEXT NOT NULL DEFAULT '{}',
    priority INTEGER NOT NULL DEFAULT 50,
    status TEXT NOT NULL DEFAULT 'idea',
    planned_publish_date TEXT,
    linked_project_id TEXT UNIQUE,
    linked_decision_id TEXT,
    created_by TEXT NOT NULL DEFAULT 'agent',
    notes TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_channel_plan_items_channel
    ON channel_plan_items(account_id, channel_id, status, priority DESC, updated_at_ms DESC);
CREATE INDEX IF NOT EXISTS idx_channel_plan_items_project
    ON channel_plan_items(linked_project_id);
";

pub(crate) const PILLAR_COLUMNS: &str = "pillar_id,account_id,channel_id,slug,title,description,\
target_share_pct,default_format,priority,archived,created_at_ms,updated_at_ms,default_style_variation_id";

pub(crate) const ITEM_COLUMNS: &str = "item_id,account_id,channel_id,pillar_id,title,angle,\
hook_seed,target_audience_promise,thumbnail_concept,target_duration_sec,source_video_ids_json,\
source_gap_ids_json,project_skill_seed_json,priority,status,planned_publish_date,\
linked_project_id,linked_decision_id,created_by,notes,created_at_ms,updated_at_ms,\
monetization_plan_json,style_variation_id,published_external_id,published_url,published_at_ms";

#[derive(Clone)]
pub(crate) struct PlanContext {
    pub account_id: String,
    pub channel_id: String,
    pub channel_name: String,
    /// Durée visée par l’ADN de la chaîne, reprise par ses nouveaux sujets.
    pub target_duration_sec: u32,
    pub platform: AnalyticsPlatform,
}

pub struct ChannelPlanStore {
    pub(crate) database: Database,
    pub(crate) hub: WorkspaceHubStore,
    pub(crate) creators: CreatorsRadarStore,
    pub(crate) capability_lab: CapabilityLabStore,
    pub(crate) planner: ActivePlannerStore,
}

impl ChannelPlanStore {
    pub fn open() -> PlanResult<Self> {
        let database = Database::open().map_err(database_error)?;
        let hub = WorkspaceHubStore::open().map_err(from_hub)?;
        let creators = CreatorsRadarStore::open().map_err(from_radar)?;
        let capability_lab = CapabilityLabStore::open().map_err(from_lab)?;
        let planner = ActivePlannerStore::open().map_err(from_planner)?;
        Self::build(database, hub, creators, capability_lab, planner)
    }

    #[cfg(test)]
    pub(crate) fn from_path(path: &std::path::Path) -> PlanResult<Self> {
        let open = || Database::open_at(path).map_err(database_error);
        let hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let radar_hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let creators = CreatorsRadarStore::from_isolated(open()?, radar_hub).map_err(from_radar)?;
        let lab_hub = WorkspaceHubStore::from_database(open()?).map_err(from_hub)?;
        let capability_lab =
            CapabilityLabStore::from_isolated(open()?, lab_hub).map_err(from_lab)?;
        let planner = ActivePlannerStore::from_path(path).map_err(from_planner)?;
        Self::build(open()?, hub, creators, capability_lab, planner)
    }

    fn build(
        database: Database,
        hub: WorkspaceHubStore,
        creators: CreatorsRadarStore,
        capability_lab: CapabilityLabStore,
        planner: ActivePlannerStore,
    ) -> PlanResult<Self> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(database_error)?;
        let store = Self {
            database,
            hub,
            creators,
            capability_lab,
            planner,
        };
        store
            .database
            .connection
            .execute_batch(SCHEMA_SQL)
            .map_err(database_error)?;
        store.ensure_item_columns()?;
        Ok(store)
    }

    fn ensure_item_columns(&self) -> PlanResult<()> {
        let mut statement = self
            .database
            .connection
            .prepare("PRAGMA table_info(channel_plan_items)")
            .map_err(database_error)?;
        let columns = statement
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(database_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(database_error)?;
        if !columns.iter().any(|c| c == "monetization_plan_json") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE channel_plan_items ADD COLUMN monetization_plan_json TEXT NOT NULL DEFAULT '{}'",
            )
            .map_err(database_error)?;
        }
        if !columns.iter().any(|c| c == "style_variation_id") {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE channel_plan_items ADD COLUMN style_variation_id TEXT NOT NULL DEFAULT ''",
            )
            .map_err(database_error)?;
        }
        for (column, ddl) in [
            ("published_external_id", "ALTER TABLE channel_plan_items ADD COLUMN published_external_id TEXT"),
            ("published_url", "ALTER TABLE channel_plan_items ADD COLUMN published_url TEXT"),
            ("published_at_ms", "ALTER TABLE channel_plan_items ADD COLUMN published_at_ms INTEGER"),
        ] {
            if !columns.iter().any(|existing| existing == column) {
                crate::storage::add_column(&self.database.connection, ddl)
                    .map_err(database_error)?;
            }
        }
        let has_pillar_style: bool = self
            .database
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM pragma_table_info('channel_pillars')
                               WHERE name='default_style_variation_id')",
                [],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        if !has_pillar_style {
            crate::storage::add_column(
                &self.database.connection,
                "ALTER TABLE channel_pillars ADD COLUMN default_style_variation_id TEXT NOT NULL DEFAULT ''",
            )
            .map_err(database_error)?;
        }
        Ok(())
    }

    pub(crate) fn active_context(&self, channel_id: Option<&str>) -> PlanResult<PlanContext> {
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        let channel_id = match split_channel_id(channel_id) {
            Some(id) => summary
                .channels
                .iter()
                .find(|channel| channel.channel_id == id)
                .map(|channel| channel.channel_id.clone())
                .ok_or_else(|| {
                    PlanError::new(
                        "channel_not_found",
                        "Cette chaîne n'appartient pas au compte actif.",
                    )
                })?,
            None => summary.active_channel.channel_id,
        };
        let channel = summary
            .channels
            .iter()
            .find(|channel| channel.channel_id == channel_id);
        Ok(PlanContext {
            account_id: summary.active_account.account_id,
            channel_name: channel.map(|channel| channel.name.clone()).unwrap_or_default(),
            target_duration_sec: channel
                .map(|channel| channel.dna.target_duration_sec)
                .unwrap_or_else(|| ChannelDna::default().target_duration_sec),
            platform: channel
                .map_or(Ok(AnalyticsPlatform::Youtube), |channel| {
                    AnalyticsPlatform::parse(&channel.platform)
                })
                .map_err(|error| PlanError::new(error.code, error.message))?,
            channel_id,
        })
    }

    pub(crate) fn ensure_unlocked(&self) -> PlanResult<()> {
        if self.hub.bootstrap_summary().map_err(from_hub)?.locked {
            return Err(PlanError::new(
                "account_locked",
                "Le compte est verrouillé; déverrouillez-le avant de modifier le plan de chaîne.",
            ));
        }
        Ok(())
    }

    pub fn summary(&self, channel_id: Option<&str>) -> PlanResult<ChannelPlanSummary> {
        let context = self.active_context(channel_id)?;
        let pillars = self.list_pillars(Some(&context.channel_id), false)?;
        let drifts = self.pillar_drifts(&context, &pillars)?;
        self.summary_with(context, &pillars, &drifts)
    }

    fn summary_with(
        &self,
        context: PlanContext,
        pillars: &[ChannelPillarRecord],
        drifts: &[PillarDriftReport],
    ) -> PlanResult<ChannelPlanSummary> {
        let mut counts = ChannelPlanStatusCounts::default();
        let mut total_items = 0usize;
        {
            let mut statement = self
                .database
                .connection
                .prepare(
                    "SELECT status, COUNT(*) FROM channel_plan_items
                     WHERE account_id=?1 AND channel_id=?2 GROUP BY status",
                )
                .map_err(database_error)?;
            let rows = statement
                .query_map(params![context.account_id, context.channel_id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                })
                .map_err(database_error)?;
            for row in rows {
                let (status, count) = row.map_err(database_error)?;
                let count = usize::try_from(count).unwrap_or(0);
                total_items += count;
                match status.as_str() {
                    "idea" => counts.idea = count,
                    "proposed" => counts.proposed = count,
                    "approved" => counts.approved = count,
                    "scheduled" => counts.scheduled = count,
                    "in_production" => counts.in_production = count,
                    "ready_to_publish" => counts.ready_to_publish = count,
                    "published" => counts.published = count,
                    "dropped" => counts.dropped = count,
                    _ => {}
                }
            }
        }
        let open_gaps = self.list_open_gaps(&context)?;
        let next_ready_item: Option<ChannelPlanItemRecord> = self
            .database
            .connection
            .query_row(
                &format!(
                    "SELECT {ITEM_COLUMNS} FROM channel_plan_items
                     WHERE account_id=?1 AND channel_id=?2 AND status IN ('scheduled','approved')
                     ORDER BY priority DESC,
                              CASE WHEN planned_publish_date IS NULL THEN 1 ELSE 0 END,
                              planned_publish_date ASC, updated_at_ms ASC, item_id ASC
                     LIMIT 1"
                ),
                params![context.account_id, context.channel_id],
                item_from_row,
            )
            .optional()
            .map_err(database_error)?;
        Ok(ChannelPlanSummary {
            account_id: context.account_id,
            channel_id: context.channel_id,
            channel_name: context.channel_name,
            pillar_count: pillars.len(),
            total_items,
            open_gaps_count: open_gaps.len(),
            status_counts: counts,
            next_ready_item,
            pillar_alerts: pillar_health::alerts(pillars, drifts),
        })
    }

    pub fn summary_json(&self, channel_id: Option<&str>) -> PlanResult<Value> {
        serde_json::to_value(self.summary(channel_id)?).map_err(serialization_error)
    }

    pub fn board(
        &self,
        channel_id: Option<&str>,
        pillar_id: Option<&str>,
        status: Option<&str>,
    ) -> PlanResult<ChannelPlanBoard> {
        let context = self.active_context(channel_id)?;
        let pillars = self.list_pillars(Some(&context.channel_id), false)?;
        let pillar_drifts = self.pillar_drifts(&context, &pillars)?;
        let items = self.list_items(Some(&context.channel_id), pillar_id, status)?;
        let open_gaps = self
            .list_open_gaps(&context)?
            .into_iter()
            .take(10)
            .map(|gap| ChannelPlanGapBrief {
                gap_id: gap.gap_id,
                title: gap.title,
                severity: gap.severity,
                layer: gap.layer,
                status: gap.status,
            })
            .collect();
        Ok(ChannelPlanBoard {
            summary: self.summary_with(context, &pillars, &pillar_drifts)?,
            pillars,
            items,
            open_gaps,
            pillar_drifts,
        })
    }

    pub(crate) fn list_open_gaps(
        &self,
        context: &PlanContext,
    ) -> PlanResult<Vec<crate::capability_lab::SoftwareGapRecord>> {
        self.capability_lab
            .list_gaps(Some(&context.channel_id), Some("open"), None, None)
            .map_err(from_lab)
    }

    pub fn list_pillars(
        &self,
        channel_id: Option<&str>,
        include_archived: bool,
    ) -> PlanResult<Vec<ChannelPillarRecord>> {
        let context = self.active_context(channel_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {PILLAR_COLUMNS},
                        (SELECT COUNT(*) FROM channel_plan_items items
                         WHERE items.pillar_id=channel_pillars.pillar_id)
                 FROM channel_pillars
                 WHERE account_id=?1 AND channel_id=?2 AND (?3 OR archived=0)
                 ORDER BY priority DESC, slug ASC"
            ))
            .map_err(database_error)?;
        let rows = statement
            .query_map(
                params![context.account_id, context.channel_id, include_archived],
                pillar_from_row,
            )
            .map_err(database_error)?;
        rows.map(|row| row.map_err(database_error))
            .collect::<PlanResult<Vec<_>>>()
    }

    pub fn upsert_pillar(
        &mut self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> PlanResult<ChannelPillarRecord> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let request: PillarUpsertRequest = parse_payload(Some(payload), "de pilier")?;
        let slug = validate_slug(&request.slug, "slug")?;
        let title = text_between(&request.title, 1, 100, "title")?;
        let description = request.description.trim().to_owned();
        if description.chars().count() > 500 {
            return Err(PlanError::invalid("description accepte 500 caractères maximum."));
        }
        if request.target_share_pct > 100 {
            return Err(PlanError::invalid("targetSharePct doit être compris entre 0 et 100."));
        }
        let default_format = request.default_format.trim().to_owned();
        let default_format = if default_format.is_empty() {
            "deep_dive".to_owned()
        } else {
            default_format
        };
        if !PILLAR_FORMATS.contains(&default_format.as_str()) {
            return Err(PlanError::invalid(format!(
                "defaultFormat inconnu : {default_format}."
            )));
        }
        let priority = request.priority.unwrap_or(50);
        if !(1..=100).contains(&priority) {
            return Err(PlanError::invalid("priority doit être compris entre 1 et 100."));
        }
        let existing: Option<(String, String)> = self
            .database
            .connection
            .query_row(
                "SELECT pillar_id,account_id FROM channel_pillars WHERE channel_id=?1 AND slug=?2",
                params![context.channel_id, slug],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(database_error)?;
        if let Some((_, account_id)) = existing.as_ref()
            && account_id != &context.account_id
        {
            return Err(PlanError::new(
                "channel_scope_mismatch",
                "Ce slug de pilier existe déjà dans un autre compte.",
            ));
        }
        let default_style_variation_id =
            request.default_style_variation_id.as_deref().map(str::trim);
        if default_style_variation_id.is_some_and(|value| value.chars().count() > 64) {
            return Err(PlanError::invalid(
                "defaultStyleVariationId accepte 64 caractères maximum.",
            ));
        }
        let now = now_ms();
        let pillar_id = match existing {
            Some((pillar_id, _)) => {
                self.database
                    .connection
                    .execute(
                        "UPDATE channel_pillars SET title=?1,description=?2,target_share_pct=?3,
                             default_format=?4,priority=?5,archived=?6,updated_at_ms=?7,
                             default_style_variation_id=COALESCE(?9,default_style_variation_id)
                         WHERE pillar_id=?8",
                        params![
                            title,
                            description,
                            i64::from(request.target_share_pct),
                            default_format,
                            i64::from(priority),
                            flag(request.archived),
                            now,
                            pillar_id,
                            default_style_variation_id
                        ],
                    )
                    .map_err(database_error)?;
                pillar_id
            }
            None => {
                let count: i64 = self
                    .database
                    .connection
                    .query_row(
                        "SELECT COUNT(*) FROM channel_pillars WHERE account_id=?1 AND channel_id=?2",
                        params![context.account_id, context.channel_id],
                        |row| row.get(0),
                    )
                    .map_err(database_error)?;
                if usize::try_from(count).unwrap_or(usize::MAX) >= MAX_PILLARS_PER_CHANNEL {
                    return Err(PlanError::new(
                        "pillar_limit_reached",
                        format!("Une chaîne accepte au maximum {MAX_PILLARS_PER_CHANNEL} piliers."),
                    ));
                }
                let pillar_id = format!("cpl_{}", Uuid::new_v4().simple());
                self.database
                    .connection
                    .execute(
                        "INSERT INTO channel_pillars
                         (pillar_id,account_id,channel_id,slug,title,description,target_share_pct,
                          default_format,priority,archived,created_at_ms,updated_at_ms,
                          default_style_variation_id)
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11,?12)",
                        params![
                            pillar_id,
                            context.account_id,
                            context.channel_id,
                            slug,
                            title,
                            description,
                            i64::from(request.target_share_pct),
                            default_format,
                            i64::from(priority),
                            flag(request.archived),
                            now,
                            default_style_variation_id.unwrap_or_default()
                        ],
                    )
                    .map_err(database_error)?;
                pillar_id
            }
        };
        self.pillar_by_id(&pillar_id)
    }

    pub fn delete_pillar(
        &mut self,
        channel_id: Option<&str>,
        pillar_id_or_slug: &str,
    ) -> PlanResult<Value> {
        self.ensure_unlocked()?;
        let context = self.active_context(channel_id)?;
        let reference = pillar_id_or_slug.trim();
        if reference.is_empty() {
            return Err(PlanError::invalid("L'identifiant ou le slug du pilier est requis."));
        }
        let record = self
            .list_pillars(Some(&context.channel_id), true)?
            .into_iter()
            .find(|pillar| pillar.pillar_id == reference || pillar.slug == reference)
            .ok_or_else(|| {
                PlanError::new(
                    "pillar_not_found",
                    "Ce pilier n'existe pas dans la chaîne active.",
                )
            })?;
        let now = now_ms();
        let transaction = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(database_error)?;
        let detached = transaction
            .execute(
                "UPDATE channel_plan_items SET pillar_id=NULL, updated_at_ms=?1
                 WHERE account_id=?2 AND channel_id=?3 AND pillar_id=?4",
                params![now, context.account_id, context.channel_id, record.pillar_id],
            )
            .map_err(database_error)?;
        transaction
            .execute(
                "DELETE FROM channel_pillars WHERE pillar_id=?1",
                [&record.pillar_id],
            )
            .map_err(database_error)?;
        transaction.commit().map_err(database_error)?;
        Ok(json!({
            "deleted": true,
            "pillarId": record.pillar_id,
            "slug": record.slug,
            "detachedItems": detached,
        }))
    }

    fn pillar_by_id(&self, pillar_id: &str) -> PlanResult<ChannelPillarRecord> {
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {PILLAR_COLUMNS},
                            (SELECT COUNT(*) FROM channel_plan_items items
                             WHERE items.pillar_id=channel_pillars.pillar_id)
                     FROM channel_pillars WHERE pillar_id=?1"
                ),
                [pillar_id],
                pillar_from_row,
            )
            .map_err(database_error)
    }

    pub(crate) fn pillar_id_in_scope(
        &self,
        context: &PlanContext,
        reference: &str,
    ) -> PlanResult<String> {
        let reference = reference.trim();
        self.database
            .connection
            .query_row(
                "SELECT pillar_id FROM channel_pillars
                 WHERE account_id=?1 AND channel_id=?2 AND (pillar_id=?3 OR slug=?3)",
                params![context.account_id, context.channel_id, reference],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                PlanError::new(
                    "pillar_not_found",
                    "Ce pilier n'existe pas dans la chaîne active.",
                )
            })
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct PillarUpsertRequest {
    slug: String,
    title: String,
    description: String,
    target_share_pct: u32,
    default_format: String,
    /// Absent, il garde le style enregistré ; vide, il le retire.
    default_style_variation_id: Option<String>,
    priority: Option<u32>,
    archived: bool,
}

fn pillar_from_row(row: &Row<'_>) -> rusqlite::Result<ChannelPillarRecord> {
    Ok(ChannelPillarRecord {
        pillar_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        slug: row.get(3)?,
        title: row.get(4)?,
        description: row.get(5)?,
        target_share_pct: row.get::<_, i64>(6)?.try_into().unwrap_or(0),
        default_format: row.get(7)?,
        priority: row.get::<_, i64>(8)?.try_into().unwrap_or(50),
        archived: row.get::<_, i64>(9)? != 0,
        created_at_ms: row.get(10)?,
        updated_at_ms: row.get(11)?,
        default_style_variation_id: row.get(12)?,
        item_count: usize::try_from(row.get::<_, i64>(13)?).unwrap_or(0),
    })
}

pub(crate) fn item_from_row(row: &Row<'_>) -> rusqlite::Result<ChannelPlanItemRecord> {
    let mp_raw: String = row.get(22).unwrap_or_else(|_| "{}".to_owned());
    let monetization_plan = if mp_raw.trim().is_empty() || mp_raw.trim() == "{}" {
        super::MonetizationPlan::default()
    } else {
        serde_json::from_str(&mp_raw).unwrap_or_default()
    };
    Ok(ChannelPlanItemRecord {
        item_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        pillar_id: row.get(3)?,
        title: row.get(4)?,
        angle: row.get(5)?,
        hook_seed: row.get(6)?,
        target_audience_promise: row.get(7)?,
        thumbnail_concept: row.get(8)?,
        target_duration_sec: row.get::<_, i64>(9)?.try_into().unwrap_or(600),
        source_video_ids: json_column(row, 10)?,
        source_gap_ids: json_column(row, 11)?,
        project_skill_seed: json_column(row, 12)?,
        monetization_plan,
        style_variation_id: row.get(23).unwrap_or_default(),
        published_external_id: row.get(24)?,
        published_url: row.get(25)?,
        published_at_ms: row.get(26)?,
        priority: row.get::<_, i64>(13)?.try_into().unwrap_or(50),
        status: row.get(14)?,
        planned_publish_date: row.get(15)?,
        linked_project_id: row.get(16)?,
        linked_decision_id: row.get(17)?,
        created_by: row.get(18)?,
        notes: row.get(19)?,
        created_at_ms: row.get(20)?,
        updated_at_ms: row.get(21)?,
    })
}

fn json_column<T: serde::de::DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let raw: String = row.get(index)?;
    serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

pub(crate) fn seed_json(seed: &super::TopicSkillSeed) -> PlanResult<String> {
    serde_json::to_string(seed).map_err(serialization_error)
}

pub(crate) fn flag(value: bool) -> i64 {
    if value { 1 } else { 0 }
}
