//! Propositions d'évolution de skills générées par les agents (règle 90/10, Lot M4).
//!
//! Permet aux agents de proposer des améliorations ciblées (Global / Chaîne / Projet)
//! avec preuve d'audit ou benchmark, sans jamais modifier un skill global en cours de production
//! avant validation humaine explicite dans le Hub Skills (`SkillsProposalsTab.svelte`).

use super::{
    LabError, LabResult, database_error, now_ms, serialization_error,
    store::{CapabilityLabStore, LabContext},
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

pub const PROPOSAL_LEVELS: [&str; 3] = ["global", "niche", "project"];
pub const PROPOSAL_ORIGINS: [&str; 4] = ["agent", "benchmark", "audit", "human"];
pub const PROPOSAL_STATUSES: [&str; 4] = ["pending", "approved", "rejected", "applied"];

pub const SKILL_PROPOSALS_DDL: &str = "
CREATE TABLE IF NOT EXISTS capability_skill_proposals (
    proposal_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL,
    channel_id TEXT NOT NULL,
    title TEXT NOT NULL,
    target_level TEXT NOT NULL DEFAULT 'niche',
    target_section TEXT NOT NULL DEFAULT 'text_motion',
    target_skill_id TEXT NOT NULL DEFAULT '',
    rationale TEXT NOT NULL,
    proposed_diff_md TEXT NOT NULL,
    evidence_refs_json TEXT NOT NULL DEFAULT '[]',
    source_origin TEXT NOT NULL DEFAULT 'agent',
    status TEXT NOT NULL DEFAULT 'pending',
    reviewer_note TEXT NOT NULL DEFAULT '',
    created_at_ms INTEGER NOT NULL,
    updated_at_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_capability_skill_proposals_channel
    ON capability_skill_proposals(channel_id, status, updated_at_ms DESC);
";

const PROPOSAL_COLUMNS: &str = "proposal_id,account_id,channel_id,title,target_level,\
    target_section,target_skill_id,rationale,proposed_diff_md,evidence_refs_json,\
    source_origin,status,reviewer_note,created_at_ms,updated_at_ms";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillProposalRecord {
    pub proposal_id: String,
    pub account_id: String,
    pub channel_id: String,
    pub title: String,
    pub target_level: String,
    pub target_section: String,
    pub target_skill_id: String,
    pub rationale: String,
    pub proposed_diff_md: String,
    pub evidence_refs: Vec<String>,
    pub source_origin: String,
    pub status: String,
    pub reviewer_note: String,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CreateProposalRequest {
    title: String,
    #[serde(alias = "targetLevel")]
    target_level: Option<String>,
    #[serde(alias = "targetSection")]
    target_section: Option<String>,
    #[serde(alias = "targetSkillId")]
    target_skill_id: Option<String>,
    rationale: String,
    #[serde(alias = "proposedDiffMd")]
    proposed_diff_md: String,
    #[serde(alias = "evidenceRefs")]
    evidence_refs: Option<Vec<String>>,
    #[serde(alias = "sourceOrigin")]
    source_origin: Option<String>,
}

pub fn ensure_skill_proposals_table(conn: &Connection) -> LabResult<()> {
    conn.execute_batch(SKILL_PROPOSALS_DDL)
        .map_err(database_error)
}

pub fn validate_proposal_level(raw: &str) -> LabResult<&'static str> {
    let clean = raw.trim();
    PROPOSAL_LEVELS
        .iter()
        .copied()
        .find(|v| *v == clean)
        .ok_or_else(|| {
            LabError::new(
                "invalid_request",
                format!(
                    "target_level invalide : '{clean}' (attendu : {}).",
                    PROPOSAL_LEVELS.join(", ")
                ),
            )
        })
}

pub fn validate_proposal_origin(raw: &str) -> LabResult<&'static str> {
    let clean = raw.trim();
    PROPOSAL_ORIGINS
        .iter()
        .copied()
        .find(|v| *v == clean)
        .ok_or_else(|| {
            LabError::new(
                "invalid_request",
                format!(
                    "source_origin invalide : '{clean}' (attendu : {}).",
                    PROPOSAL_ORIGINS.join(", ")
                ),
            )
        })
}

pub fn validate_proposal_status(raw: &str) -> LabResult<&'static str> {
    let clean = raw.trim();
    PROPOSAL_STATUSES
        .iter()
        .copied()
        .find(|v| *v == clean)
        .ok_or_else(|| {
            LabError::new(
                "invalid_request",
                format!(
                    "status invalide : '{clean}' (attendu : {}).",
                    PROPOSAL_STATUSES.join(", ")
                ),
            )
        })
}

fn proposal_from_row(row: &Row<'_>) -> rusqlite::Result<SkillProposalRecord> {
    let evidence_json: String = row.get(9)?;
    let evidence_refs: Vec<String> = serde_json::from_str(&evidence_json).unwrap_or_default();
    Ok(SkillProposalRecord {
        proposal_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        title: row.get(3)?,
        target_level: row.get(4)?,
        target_section: row.get(5)?,
        target_skill_id: row.get(6)?,
        rationale: row.get(7)?,
        proposed_diff_md: row.get(8)?,
        evidence_refs,
        source_origin: row.get(10)?,
        status: row.get(11)?,
        reviewer_note: row.get(12)?,
        created_at_ms: row.get(13)?,
        updated_at_ms: row.get(14)?,
    })
}

impl CapabilityLabStore {
    pub(crate) fn count_pending_skill_proposals(&self, context: &LabContext) -> LabResult<usize> {
        let value: i64 = self
            .database
            .connection
            .query_row(
                "SELECT COUNT(*) FROM capability_skill_proposals
                 WHERE account_id=?1 AND channel_id=?2 AND status='pending'",
                params![context.account_id, context.channel_id],
                |row| row.get(0),
            )
            .map_err(database_error)?;
        usize::try_from(value).map_err(database_error)
    }

    pub fn list_skill_proposals(
        &self,
        channel_id: Option<&str>,
        status_filter: Option<&str>,
    ) -> LabResult<Vec<SkillProposalRecord>> {
        let context = self.active_context(channel_id)?;
        let filter = status_filter
            .map(str::trim)
            .filter(|v| !v.is_empty() && *v != "all");
        let (sql, bound_status) = match filter {
            Some(status) => {
                let valid = validate_proposal_status(status)?;
                (
                    format!(
                        "SELECT {PROPOSAL_COLUMNS} FROM capability_skill_proposals \
                         WHERE account_id=?1 AND channel_id=?2 AND status=?3 \
                         ORDER BY updated_at_ms DESC, proposal_id"
                    ),
                    Some(valid),
                )
            }
            None => (
                format!(
                    "SELECT {PROPOSAL_COLUMNS} FROM capability_skill_proposals \
                     WHERE account_id=?1 AND channel_id=?2 \
                     ORDER BY updated_at_ms DESC, proposal_id"
                ),
                None,
            ),
        };
        let mut stmt = self
            .database
            .connection
            .prepare(&sql)
            .map_err(database_error)?;
        let rows = match bound_status {
            Some(status) => stmt
                .query_map(
                    params![context.account_id, context.channel_id, status],
                    proposal_from_row,
                )
                .map_err(database_error)?
                .map(|r| r.map_err(database_error))
                .collect::<LabResult<Vec<_>>>()?,
            None => stmt
                .query_map(
                    params![context.account_id, context.channel_id],
                    proposal_from_row,
                )
                .map_err(database_error)?
                .map(|r| r.map_err(database_error))
                .collect::<LabResult<Vec<_>>>()?,
        };
        Ok(rows)
    }

    pub fn get_skill_proposal(
        &self,
        channel_id: Option<&str>,
        proposal_id: &str,
    ) -> LabResult<SkillProposalRecord> {
        let context = self.active_context(channel_id)?;
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {PROPOSAL_COLUMNS} FROM capability_skill_proposals
                     WHERE account_id=?1 AND channel_id=?2 AND proposal_id=?3"
                ),
                params![context.account_id, context.channel_id, proposal_id.trim()],
                proposal_from_row,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                LabError::new(
                    "skill_proposal_not_found",
                    "Proposition de skill introuvable dans cette niche.",
                )
            })
    }

    pub fn create_skill_proposal(
        &self,
        channel_id: Option<&str>,
        payload: &Value,
    ) -> LabResult<SkillProposalRecord> {
        self.ensure_unlocked()?;
        let req: CreateProposalRequest = serde_json::from_value(payload.clone()).map_err(|err| {
            LabError::new(
                "invalid_request",
                format!("Requête skill_proposal invalide : {err}"),
            )
        })?;
        let title = req.title.trim();
        if title.is_empty() || title.chars().count() > 240 {
            return Err(LabError::new(
                "invalid_request",
                "Le champ title est requis (1..=240 caractères).",
            ));
        }
        let rationale = req.rationale.trim();
        if rationale.is_empty() || rationale.chars().count() > 4000 {
            return Err(LabError::new(
                "invalid_request",
                "Le champ rationale est requis (1..=4000 caractères).",
            ));
        }
        let diff = req.proposed_diff_md.trim();
        if diff.is_empty() || diff.chars().count() > 8000 {
            return Err(LabError::new(
                "invalid_request",
                "Le champ proposed_diff_md est requis (1..=8000 caractères).",
            ));
        }
        let target_level =
            validate_proposal_level(req.target_level.as_deref().unwrap_or("niche"))?;
        let source_origin =
            validate_proposal_origin(req.source_origin.as_deref().unwrap_or("agent"))?;
        let target_section = req
            .target_section
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("text_motion")
            .to_owned();
        let target_skill_id = req
            .target_skill_id
            .as_deref()
            .map(str::trim)
            .unwrap_or_default()
            .to_owned();
        let evidence_refs: Vec<String> = req
            .evidence_refs
            .unwrap_or_default()
            .into_iter()
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .take(12)
            .collect();
        let evidence_json = serde_json::to_string(&evidence_refs).map_err(serialization_error)?;
        let context = self.active_context(channel_id)?;
        let proposal_id = format!("sp_{}", Uuid::new_v4().simple());
        let now = now_ms();

        self.database
            .connection
            .execute(
                "INSERT INTO capability_skill_proposals (
                    proposal_id, account_id, channel_id, title, target_level,
                    target_section, target_skill_id, rationale, proposed_diff_md,
                    evidence_refs_json, source_origin, status, reviewer_note,
                    created_at_ms, updated_at_ms
                 ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,'pending','',?12,?12)",
                params![
                    proposal_id,
                    context.account_id,
                    context.channel_id,
                    title,
                    target_level,
                    target_section,
                    target_skill_id,
                    rationale,
                    diff,
                    evidence_json,
                    source_origin,
                    now
                ],
            )
            .map_err(database_error)?;
        self.get_skill_proposal(Some(&context.channel_id), &proposal_id)
    }

    pub fn decide_skill_proposal(
        &self,
        channel_id: Option<&str>,
        proposal_id: &str,
        status: &str,
        reviewer_note: Option<&str>,
    ) -> LabResult<SkillProposalRecord> {
        self.ensure_unlocked()?;
        let valid_status = validate_proposal_status(status)?;
        let existing = self.get_skill_proposal(channel_id, proposal_id)?;
        let note = reviewer_note
            .map(str::trim)
            .unwrap_or(&existing.reviewer_note)
            .chars()
            .take(2000)
            .collect::<String>();
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE capability_skill_proposals
                 SET status=?1, reviewer_note=?2, updated_at_ms=?3
                 WHERE account_id=?4 AND channel_id=?5 AND proposal_id=?6",
                params![
                    valid_status,
                    note,
                    now,
                    existing.account_id,
                    existing.channel_id,
                    existing.proposal_id
                ],
            )
            .map_err(database_error)?;
        self.get_skill_proposal(Some(&existing.channel_id), &existing.proposal_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_proposals_table_ddl_and_validators_work_cleanly() {
        assert_eq!(validate_proposal_level("global").unwrap(), "global");
        assert_eq!(validate_proposal_level("niche").unwrap(), "niche");
        assert!(validate_proposal_level("invalid").is_err());

        assert_eq!(validate_proposal_status("approved").unwrap(), "approved");
        assert_eq!(validate_proposal_status("rejected").unwrap(), "rejected");
        assert!(validate_proposal_status("unknown").is_err());

        assert_eq!(validate_proposal_origin("audit").unwrap(), "audit");
        assert!(validate_proposal_origin("bot").is_err());

        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        ensure_skill_proposals_table(&conn).expect("ddl succeeds");
        conn.execute(
            "INSERT INTO capability_skill_proposals (
                proposal_id, account_id, channel_id, title, target_level,
                target_section, target_skill_id, rationale, proposed_diff_md,
                evidence_refs_json, source_origin, status, reviewer_note,
                created_at_ms, updated_at_ms
             ) VALUES ('sp_1','acc_1','ch_1','Renforcer APCA','global','text_motion',
                'motion_craft_grammar','2 rejets APCA sur mobile','+ Utiliser #CBD5E1',
                '[\"clip_01\"]','audit','pending','',1000,1000)",
            [],
        )
        .expect("insert proposal");

        let rec = conn
            .query_row(
                &format!("SELECT {PROPOSAL_COLUMNS} FROM capability_skill_proposals WHERE proposal_id='sp_1'"),
                [],
                proposal_from_row,
            )
            .expect("read proposal");
        assert_eq!(rec.proposal_id, "sp_1");
        assert_eq!(rec.status, "pending");
        assert_eq!(rec.evidence_refs, vec!["clip_01"]);
    }
}
