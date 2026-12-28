//! Persistance SQLite autonome du Storyboard (0 octet ajouté dans `storage/mod.rs`).

use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;
use uuid::Uuid;

use super::sheet::{StoryboardSheetPage, StoryboardSheetReport};
use super::{
    StoryboardAnchor, StoryboardCommentRecord, StoryboardDiffItem, StoryboardEventRecord,
    StoryboardPlanMetaInput, StoryboardPlanView, StoryboardVerdictRecord, StoryboardWordRange,
    now_ms, truncate_chars,
};
use crate::storage::Database;

const CLAIM_LEASE_MS: i64 = 15 * 60 * 1000;
const VALID_SCOPES: &[&str] = &["film", "act", "selection", "plan", "region", "words"];
const VALID_COMMENT_KINDS: &[&str] = &["note", "correct", "redo"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryboardSheetRenderRecord {
    pub render_id: String,
    pub project_id: String,
    pub composition_id: String,
    pub act_scope: String,
    pub plan_fingerprints_hash: String,
    pub page_count: usize,
    pub pages: Vec<StoryboardSheetPage>,
    pub rendered_at_ms: i64,
}

#[derive(Clone, Debug)]
pub struct NewStoryboardComment {
    pub project_id: String,
    pub composition_id: String,
    pub scope_kind: String,
    pub target_ids: Vec<String>,
    pub act_id: Option<String>,
    pub plan_id: Option<String>,
    pub kind: String,
    pub body: String,
    pub anchor: Option<StoryboardAnchor>,
    pub word_range: Option<StoryboardWordRange>,
    pub before_fingerprint: Option<String>,
}

pub struct StoryboardStore {
    database: Database,
}

impl StoryboardStore {
    pub fn open() -> Result<Self, String> {
        let database = Database::open()?;
        Self::from_database(database)
    }

    pub fn open_at(root: &Path) -> Result<Self, String> {
        let database = Database::open_at(root)?;
        Self::from_database(database)
    }

    pub fn from_database(database: Database) -> Result<Self, String> {
        database
            .connection
            .busy_timeout(Duration::from_secs(2))
            .map_err(|e| format!("SQLite busy_timeout storyboard : {e}"))?;
        let store = Self { database };
        store.ensure_schema()?;
        Ok(store)
    }

    fn ensure_schema(&self) -> Result<(), String> {
        self.database
            .connection
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS storyboard_plans (
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    plan_id TEXT NOT NULL,
                    sequence INTEGER NOT NULL,
                    meta_json TEXT NOT NULL,
                    updated_at_ms INTEGER NOT NULL,
                    PRIMARY KEY (project_id, composition_id, plan_id)
                );
                CREATE INDEX IF NOT EXISTS idx_storyboard_plans_seq
                    ON storyboard_plans(project_id, composition_id, sequence);

                CREATE TABLE IF NOT EXISTS storyboard_comments (
                    comment_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    scope_kind TEXT NOT NULL,
                    target_ids_json TEXT NOT NULL DEFAULT '[]',
                    act_id TEXT,
                    plan_id TEXT,
                    kind TEXT NOT NULL,
                    status TEXT NOT NULL,
                    revision INTEGER NOT NULL DEFAULT 1,
                    body TEXT NOT NULL,
                    anchor_json TEXT,
                    word_range_json TEXT,
                    claimed_by TEXT,
                    lease_expires_at_ms INTEGER,
                    agent_explanation TEXT,
                    before_fingerprint TEXT,
                    after_fingerprint TEXT,
                    created_at_ms INTEGER NOT NULL,
                    updated_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_storyboard_comments_project
                    ON storyboard_comments(project_id, composition_id, status, updated_at_ms DESC);

                CREATE TABLE IF NOT EXISTS storyboard_verdicts (
                    verdict_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    plan_id TEXT NOT NULL,
                    actor_kind TEXT NOT NULL,
                    verdict TEXT NOT NULL,
                    plan_fingerprint TEXT NOT NULL,
                    note TEXT NOT NULL DEFAULT '',
                    created_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_storyboard_verdicts_plan
                    ON storyboard_verdicts(project_id, composition_id, plan_id, created_at_ms DESC);

                CREATE TABLE IF NOT EXISTS storyboard_opened_plans (
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    plan_id TEXT NOT NULL,
                    opened_at_ms INTEGER NOT NULL,
                    PRIMARY KEY (project_id, composition_id, plan_id)
                );

                CREATE TABLE IF NOT EXISTS storyboard_events (
                    seq INTEGER PRIMARY KEY AUTOINCREMENT,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    event_type TEXT NOT NULL,
                    actor TEXT NOT NULL,
                    payload_json TEXT NOT NULL DEFAULT '{}',
                    created_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_storyboard_events_project
                    ON storyboard_events(project_id, composition_id, seq);

                CREATE TABLE IF NOT EXISTS storyboard_snapshots (
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    plan_id TEXT NOT NULL,
                    fingerprint TEXT NOT NULL,
                    preview_path TEXT,
                    summary_text TEXT NOT NULL DEFAULT '',
                    visited_at_ms INTEGER NOT NULL,
                    PRIMARY KEY (project_id, composition_id, plan_id)
                );

                CREATE TABLE IF NOT EXISTS storyboard_sheet_renders (
                    render_id TEXT PRIMARY KEY,
                    project_id TEXT NOT NULL,
                    composition_id TEXT NOT NULL,
                    act_scope TEXT NOT NULL,
                    plan_fingerprints_hash TEXT NOT NULL,
                    page_count INTEGER NOT NULL,
                    pages_json TEXT NOT NULL,
                    rendered_at_ms INTEGER NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_storyboard_sheet_renders_lookup
                    ON storyboard_sheet_renders(project_id, composition_id, act_scope, rendered_at_ms DESC);",
            )
            .map_err(|e| format!("Initialisation des tables storyboard impossible : {e}"))
    }

    pub fn has_stored_storyboard_data(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<bool, String> {
        let count: i64 = self
            .database
            .connection
            .query_row(
                "SELECT (
                    (SELECT COUNT(1) FROM storyboard_plans WHERE project_id=?1 AND composition_id=?2) +
                    (SELECT COUNT(1) FROM storyboard_verdicts WHERE project_id=?1 AND composition_id=?2) +
                    (SELECT COUNT(1) FROM storyboard_comments WHERE project_id=?1 AND composition_id=?2) +
                    (SELECT COUNT(1) FROM storyboard_sheet_renders WHERE project_id=?1 AND composition_id=?2)
                )",
                params![project_id, composition_id],
                |row| row.get(0),
            )
            .map_err(|e| e.to_string())?;
        Ok(count > 0)
    }

    pub fn record_sheet_render(
        &mut self,
        project_id: &str,
        composition_id: &str,
        act_scope: &str,
        plan_fingerprints_hash: &str,
        report: &StoryboardSheetReport,
    ) -> Result<StoryboardSheetRenderRecord, String> {
        let scope = if act_scope.trim().is_empty() {
            "all"
        } else {
            act_scope.trim()
        };
        let render_id = format!("sbr_{}", Uuid::new_v4().simple());
        let now = now_ms();
        let pages_json = serde_json::to_string(&report.pages).map_err(|e| e.to_string())?;
        let page_count = report.pages.len();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO storyboard_sheet_renders(
                render_id, project_id, composition_id, act_scope, plan_fingerprints_hash,
                page_count, pages_json, rendered_at_ms
             ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                render_id,
                project_id,
                composition_id,
                scope,
                plan_fingerprints_hash,
                page_count as i64,
                pages_json,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            composition_id,
            "storyboard.sheet.rendered",
            "agent",
            &json!({
                "renderId": render_id,
                "actScope": scope,
                "planFingerprintsHash": plan_fingerprints_hash,
                "pageCount": page_count
            }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(StoryboardSheetRenderRecord {
            render_id,
            project_id: project_id.to_owned(),
            composition_id: composition_id.to_owned(),
            act_scope: scope.to_owned(),
            plan_fingerprints_hash: plan_fingerprints_hash.to_owned(),
            page_count,
            pages: report.pages.clone(),
            rendered_at_ms: now,
        })
    }

    /// Vérifie qu'une planche-contact PNG fraîche existe pour l'empreinte courante
    /// ET que tous les fichiers PNG générés sont bien présents sur disque.
    pub fn latest_fresh_sheet_render(
        &self,
        project_id: &str,
        composition_id: &str,
        act_scope: &str,
        expected_hash: &str,
    ) -> Result<Option<StoryboardSheetRenderRecord>, String> {
        let scope = if act_scope.trim().is_empty() {
            "all"
        } else {
            act_scope.trim()
        };
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT render_id, project_id, composition_id, act_scope, plan_fingerprints_hash,
                        page_count, pages_json, rendered_at_ms
                 FROM storyboard_sheet_renders
                 WHERE project_id=?1 AND composition_id=?2
                   AND (act_scope=?3 OR act_scope='all')
                   AND plan_fingerprints_hash=?4
                 ORDER BY rendered_at_ms DESC LIMIT 5",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id, composition_id, scope, expected_hash], |row| {
                let pages_raw: String = row.get(6)?;
                let pages: Vec<StoryboardSheetPage> =
                    serde_json::from_str(&pages_raw).unwrap_or_default();
                Ok(StoryboardSheetRenderRecord {
                    render_id: row.get(0)?,
                    project_id: row.get(1)?,
                    composition_id: row.get(2)?,
                    act_scope: row.get(3)?,
                    plan_fingerprints_hash: row.get(4)?,
                    page_count: row.get::<_, i64>(5)?.max(0) as usize,
                    pages,
                    rendered_at_ms: row.get(7)?,
                })
            })
            .map_err(|e| e.to_string())?;
        for row in rows {
            let record = row.map_err(|e| e.to_string())?;
            if !record.pages.is_empty()
                && record
                    .pages
                    .iter()
                    .all(|page| !page.output_path.trim().is_empty() && Path::new(&page.output_path).is_file())
            {
                return Ok(Some(record));
            }
        }
        Ok(None)
    }

    pub fn upsert_plans(
        &mut self,
        project_id: &str,
        composition_id: &str,
        plans: &[StoryboardPlanMetaInput],
    ) -> Result<usize, String> {
        if plans.is_empty() {
            return Err("Au moins un plan est requis pour mettre à jour le storyboard.".into());
        }
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        for (idx, item) in plans.iter().enumerate() {
            let plan_id = item.plan_id.trim();
            if plan_id.is_empty() {
                return Err("Chaque plan du storyboard doit avoir un planId non vide.".into());
            }
            let seq = if item.sequence > 0 {
                item.sequence
            } else {
                (idx + 1) as u32
            };
            let mut normalized = item.clone();
            normalized.plan_id = plan_id.to_owned();
            normalized.sequence = seq;
            let raw = serde_json::to_string(&normalized).map_err(|e| e.to_string())?;
            tx.execute(
                "INSERT INTO storyboard_plans(project_id, composition_id, plan_id, sequence, meta_json, updated_at_ms)
                 VALUES(?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(project_id, composition_id, plan_id) DO UPDATE SET
                   sequence = excluded.sequence,
                   meta_json = excluded.meta_json,
                   updated_at_ms = excluded.updated_at_ms",
                params![project_id, composition_id, plan_id, i64::from(seq), raw, now],
            )
            .map_err(|e| e.to_string())?;
        }
        insert_event_tx(
            &tx,
            project_id,
            composition_id,
            "storyboard.plans.upserted",
            "agent",
            &json!({ "count": plans.len() }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(plans.len())
    }

    pub fn list_plan_meta(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<StoryboardPlanMetaInput>, String> {
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT meta_json FROM storyboard_plans
                 WHERE project_id=?1 AND composition_id=?2
                 ORDER BY sequence ASC, plan_id ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id, composition_id], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|e| e.to_string())?;
        let mut out = Vec::new();
        for row in rows {
            let raw = row.map_err(|e| e.to_string())?;
            if let Ok(parsed) = serde_json::from_str::<StoryboardPlanMetaInput>(&raw) {
                out.push(parsed);
            }
        }
        Ok(out)
    }

    pub fn mark_plan_opened(
        &mut self,
        project_id: &str,
        composition_id: &str,
        plan_id: &str,
    ) -> Result<(), String> {
        let now = now_ms();
        self.database
            .connection
            .execute(
                "INSERT INTO storyboard_opened_plans(project_id, composition_id, plan_id, opened_at_ms)
                 VALUES(?1, ?2, ?3, ?4)
                 ON CONFLICT(project_id, composition_id, plan_id) DO UPDATE SET opened_at_ms=excluded.opened_at_ms",
                params![project_id, composition_id, plan_id, now],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_opened_plan_ids(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<HashSet<String>, String> {
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT plan_id FROM storyboard_opened_plans WHERE project_id=?1 AND composition_id=?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id, composition_id], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|e| e.to_string())?;
        let mut out = HashSet::new();
        for row in rows {
            out.insert(row.map_err(|e| e.to_string())?);
        }
        Ok(out)
    }

    pub fn add_comment(&mut self, input: &NewStoryboardComment) -> Result<StoryboardCommentRecord, String> {
        if !VALID_SCOPES.contains(&input.scope_kind.as_str()) {
            return Err(format!("Portée de remarque inconnue : {}", input.scope_kind));
        }
        if !VALID_COMMENT_KINDS.contains(&input.kind.as_str()) {
            return Err(format!("Type de remarque inconnu : {}", input.kind));
        }
        let body = input.body.trim();
        if body.is_empty() || body.chars().count() > 2000 {
            return Err("Le texte de la remarque doit contenir entre 1 et 2000 caractères.".into());
        }
        if let Some(anchor) = &input.anchor {
            anchor.validate()?;
        }
        let now = now_ms();
        let comment_id = format!("sbc_{}", Uuid::new_v4().simple());
        let status = if input.kind == "note" { "open" } else { "pending" };
        let targets_json = serde_json::to_string(&input.target_ids).map_err(|e| e.to_string())?;
        let anchor_json = input
            .anchor
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| e.to_string())?;
        let word_json = input
            .word_range
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| e.to_string())?;

        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO storyboard_comments(
                comment_id, project_id, composition_id, scope_kind, target_ids_json,
                act_id, plan_id, kind, status, revision, body, anchor_json, word_range_json,
                before_fingerprint, created_at_ms, updated_at_ms
             ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,1,?10,?11,?12,?13,?14,?14)",
            params![
                comment_id,
                input.project_id,
                input.composition_id,
                input.scope_kind,
                targets_json,
                input.act_id,
                input.plan_id,
                input.kind,
                status,
                body,
                anchor_json,
                word_json,
                input.before_fingerprint,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            &input.project_id,
            &input.composition_id,
            "storyboard.comment.created",
            "user",
            &json!({
                "commentId": comment_id,
                "scopeKind": input.scope_kind,
                "kind": input.kind,
                "planId": input.plan_id,
                "actId": input.act_id,
                "targetIds": input.target_ids,
            }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(&input.project_id, &comment_id)
    }

    pub fn list_comments(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<StoryboardCommentRecord>, String> {
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT comment_id, project_id, composition_id, scope_kind, target_ids_json,
                        act_id, plan_id, kind, status, revision, body, anchor_json, word_range_json,
                        claimed_by, lease_expires_at_ms, agent_explanation, before_fingerprint,
                        after_fingerprint, created_at_ms, updated_at_ms
                 FROM storyboard_comments
                 WHERE project_id=?1 AND composition_id=?2
                 ORDER BY updated_at_ms DESC, created_at_ms DESC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id, composition_id], comment_from_row)
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())
    }

    pub fn comment_by_id(
        &self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<StoryboardCommentRecord, String> {
        self.database
            .connection
            .query_row(
                "SELECT comment_id, project_id, composition_id, scope_kind, target_ids_json,
                        act_id, plan_id, kind, status, revision, body, anchor_json, word_range_json,
                        claimed_by, lease_expires_at_ms, agent_explanation, before_fingerprint,
                        after_fingerprint, created_at_ms, updated_at_ms
                 FROM storyboard_comments
                 WHERE project_id=?1 AND comment_id=?2",
                params![project_id, comment_id],
                comment_from_row,
            )
            .optional()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Remarque storyboard introuvable.".to_owned())
    }

    /// Réserve la prochaine remarque `pending` (ou bail expiré) pour un agent.
    pub fn claim_next_comment(
        &mut self,
        project_id: &str,
        composition_id: &str,
        agent_id: &str,
    ) -> Result<Option<StoryboardCommentRecord>, String> {
        let now = now_ms();
        let lease_until = now.saturating_add(CLAIM_LEASE_MS);
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let next_id: Option<String> = tx
            .query_row(
                "SELECT comment_id FROM storyboard_comments
                 WHERE project_id=?1 AND composition_id=?2
                   AND (status='pending' OR (status='in_progress' AND COALESCE(lease_expires_at_ms, 0) < ?3))
                 ORDER BY created_at_ms ASC LIMIT 1",
                params![project_id, composition_id, now],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        let Some(comment_id) = next_id else {
            return Ok(None);
        };
        tx.execute(
            "UPDATE storyboard_comments
             SET status='in_progress', claimed_by=?1, lease_expires_at_ms=?2, updated_at_ms=?3
             WHERE comment_id=?4",
            params![agent_id, lease_until, now, comment_id],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            composition_id,
            "storyboard.comment.claimed",
            agent_id,
            &json!({ "commentId": comment_id }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(project_id, &comment_id).map(Some)
    }

    /// Soumet la correction de l'agent -> passe en `to_verify` avec explication.
    pub fn submit_correction(
        &mut self,
        project_id: &str,
        comment_id: &str,
        agent_id: &str,
        explanation: &str,
        after_fingerprint: Option<&str>,
    ) -> Result<StoryboardCommentRecord, String> {
        let trimmed = explanation.trim();
        if trimmed.is_empty() {
            return Err("Une explication de correction est requise pour soumettre à vérification.".into());
        }
        let existing = self.comment_by_id(project_id, comment_id)?;
        if !matches!(existing.status.as_str(), "pending" | "in_progress") {
            return Err(format!(
                "Impossible de soumettre une correction sur une remarque à l'état '{}'.",
                existing.status
            ));
        }
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE storyboard_comments
             SET status='to_verify', claimed_by=?1, lease_expires_at_ms=NULL,
                 agent_explanation=?2, after_fingerprint=?3, updated_at_ms=?4
             WHERE project_id=?5 AND comment_id=?6",
            params![agent_id, trimmed, after_fingerprint, now, project_id, comment_id],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            &existing.composition_id,
            "storyboard.correction.submitted",
            agent_id,
            &json!({ "commentId": comment_id, "explanation": trimmed }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn accept_correction(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<StoryboardCommentRecord, String> {
        let existing = self.comment_by_id(project_id, comment_id)?;
        if existing.status != "to_verify" && existing.status != "open" {
            return Err(
                "Seule une correction « À vérifier » ou une remarque ouverte peut être acceptée.".into(),
            );
        }
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE storyboard_comments SET status='resolved', updated_at_ms=?1 WHERE project_id=?2 AND comment_id=?3",
            params![now, project_id, comment_id],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            &existing.composition_id,
            "storyboard.correction.accepted",
            "user",
            &json!({ "commentId": comment_id }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn request_rework(
        &mut self,
        project_id: &str,
        comment_id: &str,
        body: &str,
    ) -> Result<StoryboardCommentRecord, String> {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            return Err("Précise ce qui doit être repris avant de renvoyer à l'agent.".into());
        }
        let existing = self.comment_by_id(project_id, comment_id)?;
        let now = now_ms();
        let next_rev = existing.revision.saturating_add(1);
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE storyboard_comments
             SET status='pending', revision=?1, body=?2, claimed_by=NULL,
                 lease_expires_at_ms=NULL, updated_at_ms=?3
             WHERE project_id=?4 AND comment_id=?5",
            params![i64::from(next_rev), trimmed, now, project_id, comment_id],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            &existing.composition_id,
            "storyboard.correction.rework_requested",
            "user",
            &json!({ "commentId": comment_id, "revision": next_rev }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn reopen_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<StoryboardCommentRecord, String> {
        let existing = self.comment_by_id(project_id, comment_id)?;
        let next_status = if existing.kind == "note" {
            "open"
        } else {
            "pending"
        };
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE storyboard_comments SET status=?1, claimed_by=NULL, lease_expires_at_ms=NULL, updated_at_ms=?2
             WHERE project_id=?3 AND comment_id=?4",
            params![next_status, now, project_id, comment_id],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            &existing.composition_id,
            "storyboard.comment.reopened",
            "user",
            &json!({ "commentId": comment_id }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    pub fn dismiss_comment(
        &mut self,
        project_id: &str,
        comment_id: &str,
    ) -> Result<StoryboardCommentRecord, String> {
        let existing = self.comment_by_id(project_id, comment_id)?;
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "UPDATE storyboard_comments SET status='dismissed', claimed_by=NULL, lease_expires_at_ms=NULL, updated_at_ms=?1
             WHERE project_id=?2 AND comment_id=?3",
            params![now, project_id, comment_id],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            &existing.composition_id,
            "storyboard.comment.dismissed",
            "user",
            &json!({ "commentId": comment_id }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        self.comment_by_id(project_id, comment_id)
    }

    /// Enregistre un verdict. Un agent ne peut JAMAIS enregistrer `actor_kind = "human"`
    /// ni `verdict = "approved"` : cela retourne une erreur bloquante explicite.
    pub fn record_verdict(
        &mut self,
        project_id: &str,
        composition_id: &str,
        plan_id: &str,
        actor_kind: &str,
        verdict: &str,
        plan_fingerprint: &str,
        note: &str,
    ) -> Result<StoryboardVerdictRecord, String> {
        if actor_kind != "human" && actor_kind != "agent" {
            return Err(format!("Acteur de verdict invalide : {actor_kind}"));
        }
        if actor_kind == "agent" && verdict == "approved" {
            return Err(
                "Un agent ne peut pas approuver son propre storyboard : utilise 'agent_audited' ou 'hesitant'."
                    .into(),
            );
        }
        if !matches!(
            verdict,
            "approved" | "needs_revision" | "hesitant" | "agent_audited"
        ) {
            return Err(format!("Verdict inconnu : {verdict}"));
        }
        let now = now_ms();
        let verdict_id = format!("sbv_{}", Uuid::new_v4().simple());
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO storyboard_verdicts(
                verdict_id, project_id, composition_id, plan_id, actor_kind, verdict, plan_fingerprint, note, created_at_ms
             ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                verdict_id,
                project_id,
                composition_id,
                plan_id,
                actor_kind,
                verdict,
                plan_fingerprint,
                note.trim(),
                now
            ],
        )
        .map_err(|e| e.to_string())?;
        insert_event_tx(
            &tx,
            project_id,
            composition_id,
            "storyboard.verdict.recorded",
            actor_kind,
            &json!({ "planId": plan_id, "verdict": verdict, "fingerprint": plan_fingerprint }),
            now,
        )?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(StoryboardVerdictRecord {
            verdict_id,
            project_id: project_id.to_owned(),
            composition_id: composition_id.to_owned(),
            plan_id: plan_id.to_owned(),
            actor_kind: actor_kind.to_owned(),
            verdict: verdict.to_owned(),
            plan_fingerprint: plan_fingerprint.to_owned(),
            note: note.trim().to_owned(),
            created_at_ms: now,
        })
    }

    pub fn list_verdicts(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Vec<StoryboardVerdictRecord>, String> {
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT verdict_id, project_id, composition_id, plan_id, actor_kind, verdict, plan_fingerprint, note, created_at_ms
                 FROM storyboard_verdicts
                 WHERE project_id=?1 AND composition_id=?2
                 ORDER BY created_at_ms ASC",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id, composition_id], |row| {
                Ok(StoryboardVerdictRecord {
                    verdict_id: row.get(0)?,
                    project_id: row.get(1)?,
                    composition_id: row.get(2)?,
                    plan_id: row.get(3)?,
                    actor_kind: row.get(4)?,
                    verdict: row.get(5)?,
                    plan_fingerprint: row.get(6)?,
                    note: row.get(7)?,
                    created_at_ms: row.get(8)?,
                })
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())
    }

    pub fn record_visit_snapshot(
        &mut self,
        project_id: &str,
        composition_id: &str,
        plans: &[StoryboardPlanView],
    ) -> Result<usize, String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        for plan in plans {
            let summary = format!(
                "{} · {} · {}",
                truncate_chars(&plan.intent, 80),
                plan.target_medium,
                truncate_chars(&plan.motion_note, 80)
            );
            tx.execute(
                "INSERT INTO storyboard_snapshots(project_id, composition_id, plan_id, fingerprint, preview_path, summary_text, visited_at_ms)
                 VALUES(?1,?2,?3,?4,?5,?6,?7)
                 ON CONFLICT(project_id, composition_id, plan_id) DO UPDATE SET
                   fingerprint=excluded.fingerprint,
                   preview_path=excluded.preview_path,
                   summary_text=excluded.summary_text,
                   visited_at_ms=excluded.visited_at_ms",
                params![
                    project_id,
                    composition_id,
                    plan.plan_id,
                    plan.fingerprint,
                    plan.preview_image_path,
                    summary,
                    now
                ],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.commit().map_err(|e| e.to_string())?;
        Ok(plans.len())
    }

    pub fn diff_since_last_visit(
        &self,
        project_id: &str,
        composition_id: &str,
        plans: &[StoryboardPlanView],
        comments: &[StoryboardCommentRecord],
    ) -> Result<Vec<StoryboardDiffItem>, String> {
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT plan_id, fingerprint, preview_path, summary_text
                 FROM storyboard_snapshots
                 WHERE project_id=?1 AND composition_id=?2",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![project_id, composition_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut saved: HashMap<String, (String, Option<String>, String)> = HashMap::new();
        for row in rows {
            let (pid, fp, prev_path, summary) = row.map_err(|e| e.to_string())?;
            saved.insert(pid, (fp, prev_path, summary));
        }

        let mut diffs = Vec::new();
        for plan in plans {
            let Some((prev_fp, prev_path, prev_summary)) = saved.get(&plan.plan_id) else {
                continue;
            };
            if prev_fp == &plan.fingerprint {
                continue;
            }
            let related = comments.iter().find(|c| {
                c.plan_id.as_deref() == Some(plan.plan_id.as_str())
                    || c.target_ids.iter().any(|id| id == &plan.plan_id)
            });
            let after_summary = format!(
                "{} · {} · {}",
                truncate_chars(&plan.intent, 80),
                plan.target_medium,
                truncate_chars(&plan.motion_note, 80)
            );
            diffs.push(StoryboardDiffItem {
                plan_id: plan.plan_id.clone(),
                sequence: plan.sequence,
                title: plan.title.clone(),
                before_fingerprint: prev_fp.clone(),
                after_fingerprint: plan.fingerprint.clone(),
                before_preview_path: prev_path.clone(),
                after_preview_path: plan.preview_image_path.clone(),
                before_summary: prev_summary.clone(),
                after_summary,
                related_comment_body: related.map(|c| c.body.clone()),
                agent_explanation: related.and_then(|c| c.agent_explanation.clone()),
            });
        }
        Ok(diffs)
    }

    pub fn list_events_after(
        &self,
        project_id: &str,
        composition_id: &str,
        after_seq: i64,
        limit: u32,
    ) -> Result<Vec<StoryboardEventRecord>, String> {
        let clamped = limit.clamp(1, 200);
        let mut stmt = self
            .database
            .connection
            .prepare(
                "SELECT seq, project_id, composition_id, event_type, actor, payload_json, created_at_ms
                 FROM storyboard_events
                 WHERE project_id=?1 AND composition_id=?2 AND seq > ?3
                 ORDER BY seq ASC LIMIT ?4",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(
                params![project_id, composition_id, after_seq, i64::from(clamped)],
                |row| {
                    let payload_raw: String = row.get(5)?;
                    let payload = serde_json::from_str(&payload_raw).unwrap_or(Value::Null);
                    Ok(StoryboardEventRecord {
                        seq: row.get(0)?,
                        project_id: row.get(1)?,
                        composition_id: row.get(2)?,
                        event_type: row.get(3)?,
                        actor: row.get(4)?,
                        payload,
                        created_at_ms: row.get(6)?,
                    })
                },
            )
            .map_err(|e| e.to_string())?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())
    }

    pub fn emit_event(
        &mut self,
        project_id: &str,
        composition_id: &str,
        event_type: &str,
        actor: &str,
        payload: &Value,
    ) -> Result<i64, String> {
        let now = now_ms();
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        insert_event_tx(&tx, project_id, composition_id, event_type, actor, payload, now)?;
        let seq = tx.last_insert_rowid();
        tx.commit().map_err(|e| e.to_string())?;
        Ok(seq)
    }
}

fn insert_event_tx(
    tx: &rusqlite::Transaction<'_>,
    project_id: &str,
    composition_id: &str,
    event_type: &str,
    actor: &str,
    payload: &Value,
    created_at_ms: i64,
) -> Result<(), String> {
    let raw = serde_json::to_string(payload).map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO storyboard_events(project_id, composition_id, event_type, actor, payload_json, created_at_ms)
         VALUES(?1,?2,?3,?4,?5,?6)",
        params![project_id, composition_id, event_type, actor, raw, created_at_ms],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn comment_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoryboardCommentRecord> {
    let targets_raw: String = row.get(4)?;
    let anchor_raw: Option<String> = row.get(11)?;
    let word_raw: Option<String> = row.get(12)?;
    Ok(StoryboardCommentRecord {
        comment_id: row.get(0)?,
        project_id: row.get(1)?,
        composition_id: row.get(2)?,
        scope_kind: row.get(3)?,
        target_ids: serde_json::from_str(&targets_raw).unwrap_or_default(),
        act_id: row.get(5)?,
        plan_id: row.get(6)?,
        kind: row.get(7)?,
        status: row.get(8)?,
        revision: row.get::<_, i64>(9)?.max(1) as u32,
        body: row.get(10)?,
        anchor: anchor_raw.and_then(|s| serde_json::from_str(&s).ok()),
        word_range: word_raw.and_then(|s| serde_json::from_str(&s).ok()),
        claimed_by: row.get(13)?,
        lease_expires_at_ms: row.get(14)?,
        agent_explanation: row.get(15)?,
        before_fingerprint: row.get(16)?,
        after_fingerprint: row.get(17)?,
        created_at_ms: row.get(18)?,
        updated_at_ms: row.get(19)?,
    })
}
