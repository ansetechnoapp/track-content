//! Impressions et CTR des miniatures, gardés jour par jour (YouTube Reporting API v1).
//!
//! Google livre un fichier par jour, peut le republier corrigé, et l’efface après 60 jours :
//! les lignes quotidiennes restent donc ici, et les totaux en sont toujours recalculés.

use super::{AnalyticsResult, ChannelAnalyticsStore, db_err, signed, unsigned};
use crate::channel_analytics::{
    now_ms,
    youtube_reporting::{ReachMetricRow, ReportFile},
};
use rusqlite::{OptionalExtension, params};
use std::collections::HashSet;

pub(super) const REACH_SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS analytics_reporting_jobs (
    channel_id TEXT NOT NULL,
    report_type_id TEXT NOT NULL,
    job_id TEXT NOT NULL,
    last_synced_at_ms INTEGER,
    created_at_ms INTEGER NOT NULL,
    PRIMARY KEY(channel_id, report_type_id)
);
CREATE TABLE IF NOT EXISTS analytics_reach_reports (
    channel_id TEXT NOT NULL,
    report_id TEXT NOT NULL,
    start_time TEXT NOT NULL,
    create_time TEXT NOT NULL,
    PRIMARY KEY(channel_id, report_id)
);
CREATE TABLE IF NOT EXISTS analytics_reach_daily (
    channel_id TEXT NOT NULL,
    day TEXT NOT NULL,
    external_video_id TEXT NOT NULL,
    external_channel_id TEXT NOT NULL,
    impressions INTEGER NOT NULL,
    ctr_raw REAL NOT NULL,
    PRIMARY KEY(channel_id, day, external_video_id)
);
";

/// La documentation dit « clics divisés par impressions » sans préciser l’échelle. Une seule
/// valeur au-dessus de 1 prouve des pourcentages ; tous les jours de la chaîne YouTube reliée comptent.
const CTR_SCALE: &str = "(SELECT CASE WHEN MAX(ctr_raw) > 1.0 THEN 1.0 ELSE 100.0 END
     FROM analytics_reach_daily WHERE channel_id = ?1 AND external_channel_id = ?3)";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportingJobRecord {
    pub channel_id: String,
    pub report_type_id: String,
    pub job_id: String,
    pub last_synced_at_ms: Option<i64>,
    pub created_at_ms: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReachTotals {
    pub days: usize,
    pub videos_updated: usize,
    /// Vidéos vues dans les rapports mais pas encore synchronisées dans le logiciel.
    pub videos_unknown: usize,
}

impl ChannelAnalyticsStore {
    pub fn upsert_reporting_job(&self, job: &ReportingJobRecord) -> AnalyticsResult<()> {
        self.database
            .connection
            .execute(
                "INSERT INTO analytics_reporting_jobs
                    (channel_id, report_type_id, job_id, last_synced_at_ms, created_at_ms)
                 VALUES (?1,?2,?3,?4,?5)
                 ON CONFLICT(channel_id, report_type_id) DO UPDATE SET
                    job_id=excluded.job_id,
                    last_synced_at_ms=COALESCE(excluded.last_synced_at_ms, last_synced_at_ms)",
                params![
                    job.channel_id,
                    job.report_type_id,
                    job.job_id,
                    job.last_synced_at_ms,
                    job.created_at_ms,
                ],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn get_reporting_job(
        &self,
        channel_id: &str,
        report_type_id: &str,
    ) -> AnalyticsResult<Option<ReportingJobRecord>> {
        self.database
            .connection
            .query_row(
                "SELECT channel_id, report_type_id, job_id, last_synced_at_ms, created_at_ms
                 FROM analytics_reporting_jobs
                 WHERE channel_id = ?1 AND report_type_id = ?2",
                params![channel_id, report_type_id],
                |row| {
                    Ok(ReportingJobRecord {
                        channel_id: row.get(0)?,
                        report_type_id: row.get(1)?,
                        job_id: row.get(2)?,
                        last_synced_at_ms: row.get(3)?,
                        created_at_ms: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(db_err)
    }

    pub fn forget_reporting_job(&self, channel_id: &str) -> AnalyticsResult<()> {
        self.database
            .connection
            .execute(
                "DELETE FROM analytics_reporting_jobs WHERE channel_id = ?1",
                params![channel_id],
            )
            .map_err(db_err)?;
        Ok(())
    }

    pub fn imported_report_ids(&self, channel_id: &str) -> AnalyticsResult<HashSet<String>> {
        let mut statement = self
            .database
            .connection
            .prepare("SELECT report_id FROM analytics_reach_reports WHERE channel_id = ?1")
            .map_err(db_err)?;
        let rows = statement
            .query_map(params![channel_id], |row| row.get(0))
            .map_err(db_err)?;
        rows.collect::<Result<_, _>>().map_err(db_err)
    }

    /// Remplace les jours couverts par ce rapport, en une seule transaction.
    /// L’appelant importe les rapports du plus ancien au plus récent.
    pub fn import_reach_report(
        &self,
        channel_id: &str,
        report: &ReportFile,
        rows: &[ReachMetricRow],
    ) -> AnalyticsResult<()> {
        let transaction = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(db_err)?;
        for day in rows.iter().map(|row| row.day.as_str()).collect::<HashSet<_>>() {
            transaction
                .execute(
                    "DELETE FROM analytics_reach_daily WHERE channel_id = ?1 AND day = ?2",
                    params![channel_id, day],
                )
                .map_err(db_err)?;
        }
        // Plusieurs vidéos supprimées le même jour partagent un identifiant vide : elles s’additionnent.
        for row in rows {
            transaction
                .execute(
                    "INSERT INTO analytics_reach_daily
                        (channel_id, day, external_video_id, external_channel_id, impressions, ctr_raw)
                     VALUES (?1,?2,?3,?4,?5,?6)
                     ON CONFLICT(channel_id, day, external_video_id) DO UPDATE SET
                        ctr_raw = COALESCE((impressions * ctr_raw + excluded.impressions * excluded.ctr_raw)
                            / NULLIF(impressions + excluded.impressions, 0), 0),
                        impressions = impressions + excluded.impressions",
                    params![
                        channel_id,
                        row.day,
                        row.external_video_id,
                        row.external_channel_id,
                        signed(row.impressions),
                        row.ctr_raw
                    ],
                )
                .map_err(db_err)?;
        }
        transaction
            .execute(
                "INSERT OR REPLACE INTO analytics_reach_reports
                    (channel_id, report_id, start_time, create_time) VALUES (?1,?2,?3,?4)",
                params![channel_id, report.report_id, report.start_time, report.create_time],
            )
            .map_err(db_err)?;
        transaction.commit().map_err(db_err)
    }

    /// Recopie les totaux sur les vidéos et la chaîne sans toucher aux courbes de rétention.
    /// Seule la chaîne YouTube reliée aujourd’hui compte : les jours d’un ancien compte restent à part.
    pub fn merge_video_reach_metrics(
        &self,
        account_id: &str,
        channel_id: &str,
        external_channel_id: &str,
    ) -> AnalyticsResult<ReachTotals> {
        let connection = &self.database.connection;
        let (days, videos): (i64, i64) = connection
            .query_row(
                "SELECT COUNT(DISTINCT day), COUNT(DISTINCT NULLIF(external_video_id, ''))
                 FROM analytics_reach_daily WHERE channel_id = ?1 AND external_channel_id = ?2",
                params![channel_id, external_channel_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .map_err(db_err)?;
        let videos_updated = connection
            .execute(
                &format!(
                    "UPDATE video_analytics_snapshots SET
                        impressions = (SELECT SUM(d.impressions) FROM analytics_reach_daily d
                            WHERE d.channel_id = ?1 AND d.external_channel_id = ?3
                                AND d.external_video_id = video_analytics_snapshots.external_video_id),
                        ctr_pct = (SELECT ROUND(SUM(d.impressions * d.ctr_raw) * {CTR_SCALE}
                                / NULLIF(SUM(d.impressions), 0), 2)
                            FROM analytics_reach_daily d
                            WHERE d.channel_id = ?1 AND d.external_channel_id = ?3
                                AND d.external_video_id = video_analytics_snapshots.external_video_id)
                     WHERE account_id = ?2 AND channel_id = ?1 AND external_video_id IN
                        (SELECT external_video_id FROM analytics_reach_daily
                            WHERE channel_id = ?1 AND external_channel_id = ?3)"
                ),
                params![channel_id, account_id, external_channel_id],
            )
            .map_err(db_err)?;
        connection
            .execute(
                &format!(
                    "UPDATE channel_analytics_snapshots SET (impressions, ctr_pct) =
                        (SELECT SUM(d.impressions),
                                ROUND(SUM(d.impressions * d.ctr_raw) * {CTR_SCALE}
                                    / NULLIF(SUM(d.impressions), 0), 2)
                         FROM analytics_reach_daily d
                         WHERE d.channel_id = ?1 AND d.external_channel_id = ?3 AND d.day > date(
                            (SELECT MAX(day) FROM analytics_reach_daily
                                WHERE channel_id = ?1 AND external_channel_id = ?3), '-28 days'))
                     WHERE account_id = ?2 AND channel_id = ?1 AND platform = 'youtube'
                        AND EXISTS (SELECT 1 FROM analytics_reach_daily
                            WHERE channel_id = ?1 AND external_channel_id = ?3)"
                ),
                params![channel_id, account_id, external_channel_id],
            )
            .map_err(db_err)?;
        Ok(ReachTotals {
            days: usize::try_from(days).unwrap_or(0),
            videos_updated,
            videos_unknown: usize::try_from(unsigned(videos))
                .unwrap_or(0)
                .saturating_sub(videos_updated),
        })
    }

    pub fn mark_reach_synced(&self, channel_id: &str) -> AnalyticsResult<()> {
        self.database
            .connection
            .execute(
                "UPDATE analytics_reporting_jobs SET last_synced_at_ms = ?2 WHERE channel_id = ?1",
                params![channel_id, now_ms()],
            )
            .map_err(db_err)?;
        Ok(())
    }
}
