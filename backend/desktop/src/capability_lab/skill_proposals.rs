//! Propositions d'évolution de skills générées par les agents (règle 90/10, Lot M4 + Lot 2C).
//!
//! Permet aux agents de proposer des améliorations ciblées (Global / Chaîne / Projet)
//! avec preuve d'audit ou benchmark, sans jamais modifier un skill global en cours de production
//! avant validation humaine explicite dans le Hub Skills (`SkillsProposalsTab.svelte`).
//! Lorsque `structuredPatch` est présent, `apply_skill_proposal` exécute réellement le patch
//! validé sur `NicheForgeStore` ou `editing_studio::skills_edit` puis marque la proposition `applied`.

use super::{
    LabError, LabResult, database_error, now_ms, serialization_error,
    store::{CapabilityLabStore, LabContext},
};
use crate::editing_studio::skills_edit::{
    SkillInput, list_skills_section, parse_section, update_skill,
};
use crate::niche_forge::store::NicheForgeStore;
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::Path;
use uuid::Uuid;

pub const PROPOSAL_LEVELS: [&str; 3] = ["global", "niche", "project"];
pub const PROPOSAL_ORIGINS: [&str; 4] = ["agent", "benchmark", "audit", "human"];
pub const PROPOSAL_STATUSES: [&str; 4] = ["pending", "approved", "rejected", "applied"];
pub const PROPOSAL_PATCH_KINDS: [&str; 3] = [
    "niche_skill_rule",
    "niche_style_avoid_rule",
    "global_skill_append",
];
const MAX_STRUCTURED_PATCH_BYTES: usize = 16 * 1024;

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
    updated_at_ms INTEGER NOT NULL,
    structured_patch_json TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS idx_capability_skill_proposals_channel
    ON capability_skill_proposals(channel_id, status, updated_at_ms DESC);
";

const PROPOSAL_COLUMNS: &str = "proposal_id,account_id,channel_id,title,target_level,\
    target_section,target_skill_id,rationale,proposed_diff_md,evidence_refs_json,\
    source_origin,status,reviewer_note,created_at_ms,updated_at_ms,structured_patch_json";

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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured_patch: Option<Value>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyProposalReport {
    pub proposal: SkillProposalRecord,
    pub applied_action: String,
    pub target_summary: String,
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
    #[serde(alias = "structuredPatch")]
    structured_patch: Option<Value>,
}

pub fn ensure_skill_proposals_table(conn: &Connection) -> LabResult<()> {
    conn.execute_batch(SKILL_PROPOSALS_DDL)
        .map_err(database_error)?;
    let mut stmt = conn
        .prepare("PRAGMA table_info(capability_skill_proposals)")
        .map_err(database_error)?;
    let columns = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(database_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(database_error)?;
    if !columns.iter().any(|col| col == "structured_patch_json") {
        crate::storage::add_column(
            conn,
            "ALTER TABLE capability_skill_proposals ADD COLUMN structured_patch_json TEXT NOT NULL DEFAULT '{}'",
        )
        .map_err(database_error)?;
    }
    Ok(())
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

fn normalize_structured_patch(raw: Option<Value>) -> LabResult<Option<Value>> {
    let Some(val) = raw else {
        return Ok(None);
    };
    if val.is_null() {
        return Ok(None);
    }
    let Some(map) = val.as_object() else {
        return Err(LabError::new(
            "invalid_request",
            "structured_patch doit être un objet JSON.",
        ));
    };
    if map.is_empty() {
        return Ok(None);
    }
    let kind = map
        .get("kind")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if !PROPOSAL_PATCH_KINDS.contains(&kind) {
        return Err(LabError::new(
            "invalid_request",
            format!(
                "structured_patch.kind invalide : '{kind}' (attendu : {}).",
                PROPOSAL_PATCH_KINDS.join(", ")
            ),
        ));
    }
    let encoded_len = serde_json::to_vec(&val)
        .map_err(serialization_error)?
        .len();
    if encoded_len > MAX_STRUCTURED_PATCH_BYTES {
        return Err(LabError::new(
            "invalid_request",
            "structured_patch dépasse la limite de 16 Ko.",
        ));
    }
    Ok(Some(val))
}

fn parse_stored_patch(raw: &str) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "{}" || trimmed == "null" {
        return None;
    }
    serde_json::from_str::<Value>(trimmed)
        .ok()
        .filter(|val| val.as_object().is_some_and(|map| !map.is_empty()))
}

fn proposal_from_row(row: &Row<'_>) -> rusqlite::Result<SkillProposalRecord> {
    let evidence_json: String = row.get(9)?;
    let evidence_refs: Vec<String> = serde_json::from_str(&evidence_json).unwrap_or_default();
    let patch_raw: String = row.get(15).unwrap_or_else(|_| "{}".to_owned());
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
        structured_patch: parse_stored_patch(&patch_raw),
        created_at_ms: row.get(13)?,
        updated_at_ms: row.get(14)?,
    })
}

fn open_niche_forge_matching(store: &CapabilityLabStore) -> LabResult<NicheForgeStore> {
    if let Some(db_path) = store
        .database
        .connection
        .path()
        .map(str::trim)
        .filter(|p| !p.is_empty() && *p != ":memory:")
    {
        return NicheForgeStore::from_db_path(Path::new(db_path))
            .map_err(|err| LabError::new(err.code, err.message));
    }
    NicheForgeStore::open().map_err(|err| LabError::new(err.code, err.message))
}

fn patch_str<'a>(patch: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for key in keys {
        if let Some(s) = patch.get(*key).and_then(Value::as_str).map(str::trim)
            && !s.is_empty()
        {
            return Some(s);
        }
    }
    None
}

fn append_unique_line(base: &str, addition: &str) -> String {
    let clean_add = addition.trim();
    if clean_add.is_empty() || base.contains(clean_add) {
        return base.to_owned();
    }
    let trimmed = base.trim_end();
    if trimmed.is_empty() {
        clean_add.to_owned()
    } else {
        format!("{trimmed}\n\n{clean_add}")
    }
}

fn apply_niche_style_avoid_rule(
    store: &CapabilityLabStore,
    proposal: &SkillProposalRecord,
    patch: &Value,
) -> LabResult<(String, String)> {
    let rule = patch_str(patch, &["rule", "avoidRule", "avoid_rule"]).ok_or_else(|| {
        LabError::new(
            "invalid_request",
            "structured_patch.rule est requis pour niche_style_avoid_rule.",
        )
    })?;
    if rule.chars().count() > 240 {
        return Err(LabError::new(
            "invalid_request",
            "structured_patch.rule ne peut dépasser 240 caractères.",
        ));
    }
    let mut forge = open_niche_forge_matching(store)?;
    let style = forge
        .style_get(Some(&proposal.channel_id))
        .map_err(|err| LabError::new(err.code, err.message))?
        .ok_or_else(|| {
            LabError::new(
                "style_not_found",
                "Aucun style de niche enregistré sur cette chaîne pour appliquer la règle.",
            )
        })?;
    let mut avoid_rules = style.avoid_rules.clone();
    let already = avoid_rules
        .iter()
        .any(|existing| existing.trim().eq_ignore_ascii_case(rule));
    if !already {
        if avoid_rules.len() >= 20 {
            return Err(LabError::new(
                "avoid_rules_limit_reached",
                "Le style de niche atteint déjà la limite de 20 avoidRules.",
            ));
        }
        avoid_rules.push(rule.to_owned());
    }
    let payload = json!({
        "title": style.title,
        "status": style.status,
        "editorialIdentity": style.editorial_identity,
        "sourceCreators": style.source_creators,
        "hookFormula": style.hook_formula,
        "pacingRules": style.pacing_rules,
        "visualGrammar": style.visual_grammar,
        "audioSignature": style.audio_signature,
        "narrativeArc": style.narrative_arc,
        "thumbnailFormula": style.thumbnail_formula,
        "avoidRules": avoid_rules,
        "reviewPolicy": style.review_policy,
        "domainArchetype": style.domain_archetype,
        "styleVariations": style.style_variations,
        "synthesizedByAgent": style.synthesized_by_agent,
        "allowSingleCreator": style.source_creators.len() < 2,
    });
    let saved = forge
        .save_style(Some(&proposal.channel_id), &payload)
        .map_err(|err| LabError::new(err.code, err.message))?;
    Ok((
        "niche_style_avoid_rule".to_owned(),
        format!(
            "Style « {} » v{} ({} avoidRules)",
            saved.title,
            saved.version,
            saved.avoid_rules.len()
        ),
    ))
}

fn apply_niche_skill_rule(
    store: &CapabilityLabStore,
    proposal: &SkillProposalRecord,
    patch: &Value,
) -> LabResult<(String, String)> {
    let rule = patch_str(patch, &["rule", "ruleAdd", "rule_add"]).ok_or_else(|| {
        LabError::new(
            "invalid_request",
            "structured_patch.rule est requis pour niche_skill_rule.",
        )
    })?;
    if rule.chars().count() > 240 {
        return Err(LabError::new(
            "invalid_request",
            "structured_patch.rule ne peut dépasser 240 caractères.",
        ));
    }
    let slug = patch_str(patch, &["skillSlug", "skill_slug", "slug"])
        .or_else(|| {
            let clean = proposal.target_skill_id.trim();
            (!clean.is_empty()).then_some(clean)
        })
        .ok_or_else(|| {
            LabError::new(
                "invalid_request",
                "structured_patch.skillSlug (ou targetSkillId) est requis pour niche_skill_rule.",
            )
        })?;
    let mut forge = open_niche_forge_matching(store)?;
    let skills = forge
        .skills_list(Some(&proposal.channel_id), None, false)
        .map_err(|err| LabError::new(err.code, err.message))?;
    let existing = skills
        .into_iter()
        .find(|s| s.slug.eq_ignore_ascii_case(slug));

    let payload = if let Some(skill) = existing {
        let mut rules = skill.rules.clone();
        let already = rules
            .iter()
            .any(|item| item.trim().eq_ignore_ascii_case(rule));
        if !already {
            if rules.len() >= 12 {
                return Err(LabError::new(
                    "skill_rules_limit_reached",
                    format!(
                        "Le Niche Skill '{}' atteint déjà le plafond de 12 règles.",
                        skill.slug
                    ),
                ));
            }
            rules.push(rule.to_owned());
        }
        json!({
            "slug": skill.slug,
            "phase": skill.phase,
            "title": skill.title,
            "objective": skill.objective,
            "rules": rules,
            "parameters": skill.parameters,
            "allowedCommands": skill.allowed_commands,
            "autoChecks": skill.auto_checks,
            "sourceCreatorIds": skill.source_creator_ids,
            "extendsGlobalSkills": skill.extends_global_skills,
            "priority": skill.priority,
            "enabled": skill.enabled,
        })
    } else {
        let phase = patch_str(patch, &["phase"]).unwrap_or("assembly");
        let title: String = patch_str(patch, &["title"])
            .unwrap_or(&proposal.title)
            .chars()
            .take(100)
            .collect();
        let objective: String = patch_str(patch, &["objective"])
            .unwrap_or(&proposal.rationale)
            .chars()
            .take(300)
            .collect();
        json!({
            "slug": slug,
            "phase": phase,
            "title": title,
            "objective": objective,
            "rules": [rule],
            "priority": 60,
            "enabled": true,
        })
    };
    let saved = forge
        .upsert_skill(Some(&proposal.channel_id), &payload)
        .map_err(|err| LabError::new(err.code, err.message))?;
    Ok((
        "niche_skill_rule".to_owned(),
        format!(
            "Niche Skill « {} » ({}, {} règles)",
            saved.slug,
            saved.phase,
            saved.rules.len()
        ),
    ))
}

fn apply_global_skill_append(
    proposal: &SkillProposalRecord,
    patch: &Value,
) -> LabResult<(String, String)> {
    let section_raw = patch_str(patch, &["section", "targetSection", "target_section"])
        .unwrap_or(&proposal.target_section);
    let section = parse_section(section_raw)
        .map_err(|msg| LabError::new("invalid_request", msg))?;
    let skill_id = patch_str(patch, &["skillId", "skill_id", "targetSkillId"])
        .or_else(|| {
            let clean = proposal.target_skill_id.trim();
            (!clean.is_empty()).then_some(clean)
        })
        .ok_or_else(|| {
            LabError::new(
                "invalid_request",
                "structured_patch.skillId (ou targetSkillId) est requis pour global_skill_append.",
            )
        })?;
    let md_add = patch_str(patch, &["markdownAppend", "markdown_append"]);
    let use_add = patch_str(patch, &["useWhenAppend", "use_when_append"]);
    let not_add = patch_str(patch, &["notWhenAppend", "not_when_append"]);
    if md_add.is_none() && use_add.is_none() && not_add.is_none() {
        return Err(LabError::new(
            "invalid_request",
            "global_skill_append exige markdownAppend, useWhenAppend ou notWhenAppend.",
        ));
    }
    let snapshot = list_skills_section(section)
        .map_err(|msg| LabError::new("database_error", msg))?;
    let existing = snapshot
        .merged_skills
        .into_iter()
        .find(|item| item.id == skill_id)
        .ok_or_else(|| {
            LabError::new(
                "skill_not_found",
                format!("Skill global introuvable dans {section_raw} : {skill_id}."),
            )
        })?;
    let input = SkillInput {
        name_fr: existing.name_fr,
        category_fr: existing.category_fr,
        summary_fr: existing.summary_fr,
        intent_fr: existing.intent_fr,
        use_when_fr: match use_add {
            Some(add) => append_unique_line(&existing.use_when_fr, add),
            None => existing.use_when_fr,
        },
        not_when_fr: match not_add {
            Some(add) => append_unique_line(&existing.not_when_fr, add),
            None => existing.not_when_fr,
        },
        entry_command: existing.entry_command,
        prompt_template_fr: existing.prompt_template_fr,
        markdown_guide: match md_add {
            Some(add) => append_unique_line(&existing.markdown_guide, add),
            None => existing.markdown_guide,
        },
    };
    let updated = update_skill(section, skill_id, &input)
        .map_err(|msg| LabError::new("database_error", msg))?;
    Ok((
        "global_skill_append".to_owned(),
        format!("Skill global « {} » ({section_raw}) enrichi", updated.id),
    ))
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
        let structured_patch = normalize_structured_patch(req.structured_patch)?;
        let patch_json = match structured_patch {
            Some(ref val) => serde_json::to_string(val).map_err(serialization_error)?,
            None => "{}".to_owned(),
        };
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
                    created_at_ms, updated_at_ms, structured_patch_json
                ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,'pending','',?12,?12,?13)",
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
                    now,
                    patch_json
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

    /// Exécute réellement le `structuredPatch` d'une proposition validée par l'humain
    /// sur le style/skill cible, puis marque la proposition `applied`.
    pub fn apply_skill_proposal(
        &self,
        channel_id: Option<&str>,
        proposal_id: &str,
        reviewer_note: Option<&str>,
    ) -> LabResult<ApplyProposalReport> {
        self.ensure_unlocked()?;
        let existing = self.get_skill_proposal(channel_id, proposal_id)?;
        if existing.status == "applied" {
            return Err(LabError::new(
                "already_applied",
                "Cette proposition a déjà été appliquée.",
            ));
        }
        if existing.status == "rejected" {
            return Err(LabError::new(
                "proposal_rejected",
                "Une proposition rejetée ne peut pas être appliquée directement.",
            ));
        }
        let Some(ref patch) = existing.structured_patch else {
            return Err(LabError::new(
                "missing_structured_patch",
                "Cette proposition ne contient pas de structuredPatch exécutable.",
            ));
        };
        let kind = patch
            .get("kind")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        let (applied_action, target_summary) = match kind {
            "niche_style_avoid_rule" => apply_niche_style_avoid_rule(self, &existing, patch)?,
            "niche_skill_rule" => apply_niche_skill_rule(self, &existing, patch)?,
            "global_skill_append" => apply_global_skill_append(&existing, patch)?,
            other => {
                return Err(LabError::new(
                    "invalid_request",
                    format!("structured_patch.kind non pris en charge : '{other}'."),
                ));
            }
        };
        let note = reviewer_note
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(&target_summary);
        let updated = self.decide_skill_proposal(
            Some(&existing.channel_id),
            &existing.proposal_id,
            "applied",
            Some(note),
        )?;
        Ok(ApplyProposalReport {
            proposal: updated,
            applied_action,
            target_summary,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Database;
    use crate::workspace_hub::store::WorkspaceHubStore;

    #[test]
    fn skill_proposals_table_ddl_migrates_legacy_schema_and_validates() {
        assert_eq!(validate_proposal_level("global").unwrap(), "global");
        assert_eq!(validate_proposal_level("niche").unwrap(), "niche");
        assert!(validate_proposal_level("invalid").is_err());

        assert_eq!(validate_proposal_status("approved").unwrap(), "approved");
        assert_eq!(validate_proposal_status("rejected").unwrap(), "rejected");
        assert!(validate_proposal_status("unknown").is_err());

        assert_eq!(validate_proposal_origin("audit").unwrap(), "audit");
        assert!(validate_proposal_origin("bot").is_err());

        let conn = Connection::open_in_memory().expect("in-memory sqlite");
        conn.execute_batch(
            "CREATE TABLE capability_skill_proposals (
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
            );",
        )
        .expect("legacy table");
        ensure_skill_proposals_table(&conn).expect("migration succeeds");
        conn.execute(
            "INSERT INTO capability_skill_proposals (
                proposal_id, account_id, channel_id, title, target_level,
                target_section, target_skill_id, rationale, proposed_diff_md,
                evidence_refs_json, source_origin, status, reviewer_note,
                created_at_ms, updated_at_ms, structured_patch_json
            ) VALUES ('sp_1','acc_1','ch_1','Renforcer APCA','global','text_motion',
                'motion_craft_grammar','2 rejets APCA sur mobile','+ Utiliser #CBD5E1',
                '[\"clip_01\"]','audit','pending','',1000,1000,
                '{\"kind\":\"global_skill_append\",\"markdownAppend\":\"Toujours vérifier APCA\"}')",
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
        assert_eq!(
            rec.structured_patch.as_ref().and_then(|v| v["kind"].as_str()),
            Some("global_skill_append")
        );
    }

    #[test]
    fn apply_skill_proposal_mutates_niche_style_and_niche_skill_on_isolated_db() {
        let dir = std::env::temp_dir().join(format!("tc-sp-apply-{}", Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();

        let mut forge = NicheForgeStore::from_path(&dir).expect("isolated forge");
        forge
            .save_style(
                None,
                &json!({
                    "title": "Style Doc Sobriété",
                    "status": "draft",
                    "editorialIdentity": "Documentaire clair",
                    "avoidRules": ["Pas de néon"]
                }),
            )
            .expect("seed style");
        forge
            .upsert_skill(
                None,
                &json!({
                    "slug": "assembly_rhythm",
                    "phase": "assembly",
                    "title": "Rythme Montage",
                    "objective": "Cadence tendue",
                    "rules": ["Plan statique max 4 s"]
                }),
            )
            .expect("seed skill");

        let lab_db = Database::open_at(&dir).expect("lab db");
        let hub_db = Database::open_at(&dir).expect("hub db");
        let hub = WorkspaceHubStore::from_database(hub_db).expect("hub");
        let lab = CapabilityLabStore::from_isolated(lab_db, hub).expect("lab");

        let style_prop = lab
            .create_skill_proposal(
                None,
                &json!({
                    "title": "Interdire sous-titres brûlés 16:9",
                    "targetLevel": "niche",
                    "rationale": "Retours humains répétés",
                    "proposedDiffMd": "+ Jamais de sous-titres brûlés en 16:9",
                    "structuredPatch": {
                        "kind": "niche_style_avoid_rule",
                        "rule": "Jamais de sous-titres brûlés en 16:9"
                    }
                }),
            )
            .expect("create style proposal");
        let applied_style = lab
            .apply_skill_proposal(None, &style_prop.proposal_id, None)
            .expect("apply style proposal");
        assert_eq!(applied_style.proposal.status, "applied");
        assert_eq!(applied_style.applied_action, "niche_style_avoid_rule");
        let reloaded_style = forge.style_get(None).unwrap().unwrap();
        assert!(
            reloaded_style
                .avoid_rules
                .iter()
                .any(|r| r == "Jamais de sous-titres brûlés en 16:9")
        );

        let retry_err = lab
            .apply_skill_proposal(None, &style_prop.proposal_id, None)
            .unwrap_err();
        assert_eq!(retry_err.code, "already_applied");

        let skill_prop = lab
            .create_skill_proposal(
                None,
                &json!({
                    "title": "Couper les silences > 350ms",
                    "targetLevel": "niche",
                    "targetSkillId": "assembly_rhythm",
                    "rationale": "Rétention Hook améliorée",
                    "proposedDiffMd": "+ Couper tout silence > 350 ms dans le Hook",
                    "structuredPatch": {
                        "kind": "niche_skill_rule",
                        "skillSlug": "assembly_rhythm",
                        "rule": "Couper tout silence > 350 ms dans le Hook"
                    }
                }),
            )
            .expect("create skill proposal");
        let applied_skill = lab
            .apply_skill_proposal(None, &skill_prop.proposal_id, None)
            .expect("apply skill proposal");
        assert_eq!(applied_skill.proposal.status, "applied");
        let skills = forge.skills_list(None, None, false).unwrap();
        let updated = skills.iter().find(|s| s.slug == "assembly_rhythm").unwrap();
        assert_eq!(updated.rules.len(), 2);

        let prose_prop = lab
            .create_skill_proposal(
                None,
                &json!({
                    "title": "Note libre sans patch",
                    "rationale": "Idée générale",
                    "proposedDiffMd": "+ À discuter"
                }),
            )
            .expect("create prose proposal");
        assert_eq!(
            lab.apply_skill_proposal(None, &prose_prop.proposal_id, None)
                .unwrap_err()
                .code,
            "missing_structured_patch"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
