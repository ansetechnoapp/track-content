use std::collections::HashSet;

use rusqlite::{OptionalExtension, Row, params};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::autopilot::{AUTOPILOT_STAGES, ProjectSkillCandidate};
use crate::niche_forge::AutoCheckSpec;

use super::store::ActivePlannerStore;
use super::verifier::validate_checks;
use super::{
    MAX_PROJECT_SKILLS_PER_PROJECT, PROJECT_SKILL_ORIGINS, PROJECT_SKILL_SCOPES, PlannerError,
    PlannerResult, ProjectSkillRecord, PromoteSkillReport, database_error, from_forge, now_ms,
    valid_project_id,
};

fn to_json(value: &impl serde::Serialize) -> PlannerResult<String> {
    serde_json::to_string(value)
        .map_err(|error| PlannerError::new("serialization_error", error.to_string()))
}

fn json_col<T: serde::de::DeserializeOwned>(row: &Row<'_>, index: usize) -> rusqlite::Result<T> {
    let raw: String = row.get(index)?;
    serde_json::from_str(&raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(error))
    })
}

const PROJECT_SKILL_COLUMNS: &str = "project_skill_id,account_id,channel_id,project_id,slug,\
    scope_kind,scope_value,base_niche_skill_slug,title,objective,rules_add_json,rules_replace_json,\
    parameters_override_json,allowed_commands_add_json,auto_checks_override_json,origin,\
    origin_decision_id,promoted_to_niche_skill_id,priority,enabled,created_at_ms,updated_at_ms";

fn default_project_scope() -> String {
    "project".to_owned()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProjectSkillUpsertRequest {
    slug: String,
    #[serde(default = "default_project_scope")]
    scope_kind: String,
    #[serde(default)]
    scope_value: String,
    #[serde(default)]
    base_niche_skill_slug: Option<String>,
    title: String,
    #[serde(default)]
    objective: String,
    #[serde(default)]
    rules_add: Vec<String>,
    #[serde(default)]
    rules_replace: Vec<String>,
    #[serde(default)]
    parameters_override: Option<Value>,
    #[serde(default)]
    allowed_commands_add: Vec<String>,
    #[serde(default)]
    auto_checks_override: Vec<AutoCheckSpec>,
    #[serde(default)]
    origin: Option<String>,
    #[serde(default)]
    origin_decision_id: Option<String>,
    #[serde(default)]
    priority: Option<i64>,
    #[serde(default)]
    enabled: Option<bool>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PromoteSkillRequest {
    #[serde(default)]
    target_slug: Option<String>,
    #[serde(default)]
    phase: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    objective: Option<String>,
    #[serde(default)]
    extends_global_skills: Vec<String>,
    #[serde(default)]
    priority: Option<u32>,
}

fn row_to_project_skill(row: &Row<'_>) -> rusqlite::Result<ProjectSkillRecord> {
    Ok(ProjectSkillRecord {
        project_skill_id: row.get(0)?,
        account_id: row.get(1)?,
        channel_id: row.get(2)?,
        project_id: row.get(3)?,
        slug: row.get(4)?,
        scope_kind: row.get(5)?,
        scope_value: row.get(6)?,
        base_niche_skill_slug: row.get(7)?,
        title: row.get(8)?,
        objective: row.get(9)?,
        rules_add: json_col(row, 10)?,
        rules_replace: json_col(row, 11)?,
        parameters_override: json_col(row, 12)?,
        allowed_commands_add: json_col(row, 13)?,
        auto_checks_override: json_col(row, 14)?,
        origin: row.get(15)?,
        origin_decision_id: row.get(16)?,
        promoted_to_niche_skill_id: row.get(17)?,
        priority: row.get(18)?,
        enabled: row.get::<_, i64>(19)? != 0,
        created_at_ms: row.get(20)?,
        updated_at_ms: row.get(21)?,
    })
}

fn validate_slug_lower(raw: &str, field: &str) -> PlannerResult<String> {
    let trimmed = raw.trim();
    if !(2..=64).contains(&trimmed.len())
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        return Err(PlannerError::invalid(format!(
            "{field} doit correspondre à ^[a-z0-9_-]{{2,64}}$."
        )));
    }
    Ok(trimmed.to_owned())
}

fn validate_text(raw: &str, min: usize, max: usize, field: &str) -> PlannerResult<String> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if !(min..=max).contains(&count) {
        return Err(PlannerError::invalid(format!(
            "{field} doit contenir entre {min} et {max} caractères."
        )));
    }
    Ok(trimmed.to_owned())
}

fn validate_text_list(
    items: &[String],
    max_items: usize,
    max_len: usize,
    field: &str,
) -> PlannerResult<Vec<String>> {
    if items.len() > max_items {
        return Err(PlannerError::invalid(format!(
            "{field} : {max_items} éléments maximum."
        )));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let clean = validate_text(item, 1, max_len, field)?;
        if seen.insert(clean.to_lowercase()) {
            out.push(clean);
        }
    }
    Ok(out)
}

impl ActivePlannerStore {
    pub fn list_project_skills(
        &self,
        project_id: &str,
        phase: Option<&str>,
        enabled_only: bool,
    ) -> PlannerResult<Vec<ProjectSkillRecord>> {
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        if let Some(plan) = self.plan_for_project(project_id)? {
            self.ensure_plan_scope(&plan, &context)?;
        }
        if let Some(phase) = phase.map(str::trim).filter(|s| !s.is_empty())
            && !AUTOPILOT_STAGES.contains(&phase)
        {
            return Err(PlannerError::invalid(format!("Phase inconnue : {phase}.")));
        }
        let mut stmt = self
            .database
            .connection
            .prepare(&format!(
                "SELECT {PROJECT_SKILL_COLUMNS} FROM project_skills
                 WHERE account_id=?1 AND channel_id=?2 AND project_id=?3
                 ORDER BY priority DESC, updated_at_ms DESC, slug ASC"
            ))
            .map_err(database_error)?;
        let rows = stmt
            .query_map(
                params![context.account_id, context.channel_id, project_id],
                row_to_project_skill,
            )
            .map_err(database_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(database_error)?;
        let phase_filter = phase.map(str::trim).filter(|s| !s.is_empty());
        let plan_steps = if phase_filter.is_some() {
            if let Some(plan) = self.plan_for_project(project_id)? {
                Some(self.steps_for(&plan.plan_id)?)
            } else {
                None
            }
        } else {
            None
        };
        Ok(rows
            .into_iter()
            .filter(|item| !enabled_only || item.enabled)
            .filter(|item| match phase_filter {
                None => true,
                Some(target) => {
                    item.scope_kind == "project"
                        || (item.scope_kind == "phase" && item.scope_value == target)
                        || (item.scope_kind == "step"
                            && plan_steps.as_ref().is_none_or(|steps| {
                                steps
                                    .iter()
                                    .any(|s| s.step_key == item.scope_value && s.phase == target)
                            }))
                }
            })
            .collect())
    }

    pub fn upsert_project_skill(
        &mut self,
        project_id: &str,
        payload: &Value,
    ) -> PlannerResult<ProjectSkillRecord> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        if let Some(plan) = self.plan_for_project(project_id)? {
            self.ensure_plan_scope(&plan, &context)?;
        }
        let request: ProjectSkillUpsertRequest = super::parse_payload(Some(payload), "project-skill")?;

        let slug = validate_slug_lower(&request.slug, "slug")?;
        if !PROJECT_SKILL_SCOPES.contains(&request.scope_kind.as_str()) {
            return Err(PlannerError::invalid(format!(
                "scopeKind invalide : {}.",
                request.scope_kind
            )));
        }
        let scope_value = match request.scope_kind.as_str() {
            "project" => String::new(),
            "phase" => {
                let phase = request.scope_value.trim();
                if !AUTOPILOT_STAGES.contains(&phase) {
                    return Err(PlannerError::invalid(format!(
                        "scopeValue doit être une phase valide : {phase}."
                    )));
                }
                phase.to_owned()
            }
            "step" => validate_text(&request.scope_value, 1, 80, "scopeValue")?,
            _ => unreachable!(),
        };
        let base_niche_skill_slug = match request.base_niche_skill_slug {
            Some(ref raw) if !raw.trim().is_empty() => {
                Some(validate_slug_lower(raw, "baseNicheSkillSlug")?)
            }
            _ => None,
        };
        let title = validate_text(&request.title, 1, 100, "title")?;
        let objective = validate_text(&request.objective, 0, 300, "objective")?;
        let rules_add = validate_text_list(&request.rules_add, 10, 240, "rulesAdd")?;
        let rules_replace = validate_text_list(&request.rules_replace, 10, 240, "rulesReplace")?;
        let allowed_commands_add =
            validate_text_list(&request.allowed_commands_add, 6, 240, "allowedCommandsAdd")?;
        if request.auto_checks_override.len() > 8 {
            return Err(PlannerError::invalid(
                "autoChecksOverride : 8 éléments maximum.",
            ));
        }
        validate_checks(&request.auto_checks_override)?;
        let auto_checks_override = request.auto_checks_override;
        let parameters_override = request.parameters_override.unwrap_or_else(|| json!({}));
        let params_obj = parameters_override.as_object().ok_or_else(|| {
            PlannerError::invalid("parametersOverride doit être un objet JSON.")
        })?;
        if to_json(&parameters_override)?.len() > 4096 {
            return Err(PlannerError::invalid(
                "parametersOverride ne peut dépasser 4 096 octets.",
            ));
        }
        if rules_add.is_empty()
            && rules_replace.is_empty()
            && params_obj.is_empty()
            && allowed_commands_add.is_empty()
            && auto_checks_override.is_empty()
        {
            return Err(PlannerError::invalid(
                "Un project_skill doit définir au moins une surcharge (règles, paramètres, commandes ou checks).",
            ));
        }
        if let Some(ref dec_id) = request.origin_decision_id
            && dec_id.chars().count() > 128
        {
            return Err(PlannerError::invalid(
                "originDecisionId ne peut dépasser 128 caractères.",
            ));
        }
        let origin = request
            .origin
            .as_deref()
            .unwrap_or("agent_discovered")
            .trim()
            .to_owned();
        if !PROJECT_SKILL_ORIGINS.contains(&origin.as_str()) {
            return Err(PlannerError::invalid(format!("origin invalide : {origin}.")));
        }
        let priority = request.priority.unwrap_or(60);
        if !(1..=100).contains(&priority) {
            return Err(PlannerError::invalid("priority doit être compris entre 1 et 100."));
        }
        let enabled = i64::from(request.enabled.unwrap_or(true));
        let now = now_ms();

        let foreign_conflict: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT project_skill_id FROM project_skills
                 WHERE project_id=?1 AND slug=?2 AND (account_id!=?3 OR channel_id!=?4)",
                params![project_id, slug, context.account_id, context.channel_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;
        if foreign_conflict.is_some() {
            return Err(PlannerError::new(
                "project_scope_mismatch",
                "Ce projet possède déjà ce slug dans un autre compte ou une autre niche.",
            ));
        }

        let existing: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT project_skill_id FROM project_skills
                 WHERE account_id=?1 AND channel_id=?2 AND project_id=?3 AND slug=?4",
                params![context.account_id, context.channel_id, project_id, slug],
                |row| row.get(0),
            )
            .optional()
            .map_err(database_error)?;

        if existing.is_none() {
            let count: i64 = self
                .database
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM project_skills
                     WHERE account_id=?1 AND channel_id=?2 AND project_id=?3",
                    params![context.account_id, context.channel_id, project_id],
                    |row| row.get(0),
                )
                .map_err(database_error)?;
            if count as usize >= MAX_PROJECT_SKILLS_PER_PROJECT {
                return Err(PlannerError::new(
                    "project_skill_limit_reached",
                    format!(
                        "Un projet ne peut dépasser {MAX_PROJECT_SKILLS_PER_PROJECT} project_skills."
                    ),
                ));
            }
        }

        let project_skill_id = existing
            .clone()
            .unwrap_or_else(|| format!("pskl_{}", Uuid::new_v4().simple()));
        let rules_add_json = to_json(&rules_add)?;
        let rules_replace_json = to_json(&rules_replace)?;
        let params_json = to_json(&parameters_override)?;
        let cmds_json = to_json(&allowed_commands_add)?;
        let checks_json = to_json(&auto_checks_override)?;

        if existing.is_some() {
            self.database
                .connection
                .execute(
                    "UPDATE project_skills
                     SET scope_kind=?1,scope_value=?2,base_niche_skill_slug=?3,title=?4,
                         objective=?5,rules_add_json=?6,rules_replace_json=?7,
                         parameters_override_json=?8,allowed_commands_add_json=?9,
                         auto_checks_override_json=?10,origin=?11,origin_decision_id=?12,
                         priority=?13,enabled=?14,updated_at_ms=?15
                     WHERE project_skill_id=?16",
                    params![
                        request.scope_kind,
                        scope_value,
                        base_niche_skill_slug,
                        title,
                        objective,
                        rules_add_json,
                        rules_replace_json,
                        params_json,
                        cmds_json,
                        checks_json,
                        origin,
                        request.origin_decision_id,
                        priority,
                        enabled,
                        now,
                        project_skill_id
                    ],
                )
                .map_err(database_error)?;
        } else {
            self.database
                .connection
                .execute(
                    &format!(
                        "INSERT INTO project_skills ({PROJECT_SKILL_COLUMNS})
                         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,NULL,?18,?19,?20,?20)"
                    ),
                    params![
                        project_skill_id,
                        context.account_id,
                        context.channel_id,
                        project_id,
                        slug,
                        request.scope_kind,
                        scope_value,
                        base_niche_skill_slug,
                        title,
                        objective,
                        rules_add_json,
                        rules_replace_json,
                        params_json,
                        cmds_json,
                        checks_json,
                        origin,
                        request.origin_decision_id,
                        priority,
                        enabled,
                        now
                    ],
                )
                .map_err(database_error)?;
        }

        self.find_project_skill_by_ref(project_id, &project_skill_id)
    }

    pub(crate) fn find_project_skill_by_ref(
        &self,
        project_id: &str,
        skill_id_or_slug: &str,
    ) -> PlannerResult<ProjectSkillRecord> {
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        let needle = skill_id_or_slug.trim();
        self.database
            .connection
            .query_row(
                &format!(
                    "SELECT {PROJECT_SKILL_COLUMNS} FROM project_skills
                     WHERE account_id=?1 AND channel_id=?2 AND project_id=?3
                       AND (project_skill_id=?4 OR slug=?4)"
                ),
                params![context.account_id, context.channel_id, project_id, needle],
                row_to_project_skill,
            )
            .optional()
            .map_err(database_error)?
            .ok_or_else(|| {
                PlannerError::new(
                    "project_skill_not_found",
                    format!("Project skill introuvable : {needle}."),
                )
            })
    }

    pub fn delete_project_skill(
        &mut self,
        project_id: &str,
        skill_id_or_slug: &str,
    ) -> PlannerResult<Value> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        if let Some(plan) = self.plan_for_project(project_id)? {
            self.ensure_plan_scope(&plan, &context)?;
        }
        let existing = self.find_project_skill_by_ref(project_id, skill_id_or_slug)?;
        self.database
            .connection
            .execute(
                "DELETE FROM project_skills WHERE project_skill_id=?1",
                [&existing.project_skill_id],
            )
            .map_err(database_error)?;
        Ok(json!({
            "deleted": true,
            "projectSkillId": existing.project_skill_id,
            "slug": existing.slug
        }))
    }

    pub fn promote_project_skill_to_niche(
        &mut self,
        project_id: &str,
        skill_id_or_slug: &str,
        payload: Option<&Value>,
    ) -> PlannerResult<PromoteSkillReport> {
        self.ensure_unlocked()?;
        let project_id = valid_project_id(project_id)?;
        let context = self.active_context()?;
        if let Some(plan) = self.plan_for_project(project_id)? {
            self.ensure_plan_scope(&plan, &context)?;
        }
        let project_skill = self.find_project_skill_by_ref(project_id, skill_id_or_slug)?;
        let request: PromoteSkillRequest = super::parse_payload(payload, "promote-skill")?;

        let target_slug = request
            .target_slug
            .as_deref()
            .or(project_skill.base_niche_skill_slug.as_deref())
            .unwrap_or(&project_skill.slug)
            .trim()
            .to_owned();

        let existing_skills = self
            .forge
            .skills_list(Some(&context.channel_id), None, false)
            .map_err(from_forge)?;
        let existing_target = existing_skills
            .into_iter()
            .find(|item| item.slug == target_slug);

        let (upsert_payload, created_new_niche_skill) = if let Some(base) = existing_target {
            let mut merged_rules = if !project_skill.rules_replace.is_empty() {
                project_skill.rules_replace.clone()
            } else {
                let mut rules = base.rules.clone();
                for rule in &project_skill.rules_add {
                    if !rules.iter().any(|r| r.eq_ignore_ascii_case(rule)) && rules.len() < 12 {
                        rules.push(rule.clone());
                    }
                }
                rules
            };
            if merged_rules.is_empty() {
                merged_rules.push(project_skill.title.clone());
            }
            merged_rules.truncate(12);

            let mut params_map = base
                .parameters
                .as_object()
                .cloned()
                .unwrap_or_else(Map::new);
            if let Some(overlay_map) = project_skill.parameters_override.as_object() {
                for (k, v) in overlay_map {
                    params_map.insert(k.clone(), v.clone());
                }
            }

            let mut commands = base.allowed_commands.clone();
            for cmd in &project_skill.allowed_commands_add {
                if !commands.contains(cmd) && commands.len() < 10 {
                    commands.push(cmd.clone());
                }
            }

            let mut checks = base.auto_checks.clone();
            for chk in &project_skill.auto_checks_override {
                if let Some(pos) = checks.iter().position(|c| c.kind == chk.kind) {
                    checks[pos] = chk.clone();
                } else if checks.len() < 10 {
                    checks.push(chk.clone());
                }
            }

            let objective = request
                .objective
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| base.objective.clone());

            let mut extends = base.extends_global_skills.clone();
            for g in &request.extends_global_skills {
                if !extends.contains(g) && extends.len() < 4 {
                    extends.push(g.clone());
                }
            }

            (
                json!({
                    "slug": base.slug,
                    "phase": request.phase.unwrap_or(base.phase),
                    "title": request.title.unwrap_or(base.title),
                    "objective": objective,
                    "rules": merged_rules,
                    "parameters": Value::Object(params_map),
                    "allowedCommands": commands,
                    "autoChecks": checks,
                    "sourceCreatorIds": base.source_creator_ids,
                    "extendsGlobalSkills": extends,
                    "priority": request.priority.unwrap_or(base.priority),
                    "enabled": true,
                }),
                false,
            )
        } else {
            let phase = if let Some(p) = request.phase.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                p.to_owned()
            } else if project_skill.scope_kind == "phase" {
                project_skill.scope_value.clone()
            } else if project_skill.scope_kind == "step" {
                let plan = self
                    .plan_for_project(project_id)?
                    .ok_or_else(|| PlannerError::new("plan_not_found", "Plan actif introuvable."))?;
                let steps = self.steps_for(&plan.plan_id)?;
                steps
                    .into_iter()
                    .find(|s| s.step_key == project_skill.scope_value)
                    .map(|s| s.phase)
                    .ok_or_else(|| {
                        PlannerError::invalid(
                            "Impossible de déduire la phase cible pour la promotion du project_skill.",
                        )
                    })?
            } else {
                return Err(PlannerError::invalid(
                    "phase est requis pour promouvoir un project_skill de portée 'project' vers un nouveau NicheSkill.",
                ));
            };

            let mut rules = if !project_skill.rules_replace.is_empty() {
                project_skill.rules_replace.clone()
            } else {
                project_skill.rules_add.clone()
            };
            if rules.is_empty() {
                rules.push(project_skill.title.clone());
            }
            rules.truncate(12);

            let objective = request
                .objective
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    if project_skill.objective.trim().is_empty() {
                        None
                    } else {
                        Some(project_skill.objective.clone())
                    }
                })
                .unwrap_or_else(|| project_skill.title.clone());

            (
                json!({
                    "slug": target_slug,
                    "phase": phase,
                    "title": request.title.unwrap_or_else(|| project_skill.title.clone()),
                    "objective": objective,
                    "rules": rules,
                    "parameters": project_skill.parameters_override,
                    "allowedCommands": project_skill.allowed_commands_add,
                    "autoChecks": project_skill.auto_checks_override,
                    "extendsGlobalSkills": request.extends_global_skills,
                    "priority": request.priority.unwrap_or(project_skill.priority),
                    "enabled": true,
                }),
                true,
            )
        };

        let niche_skill = self
            .forge
            .upsert_skill(Some(&context.channel_id), &upsert_payload)
            .map_err(from_forge)?;

        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE project_skills SET promoted_to_niche_skill_id=?1, updated_at_ms=?2
                 WHERE project_skill_id=?3",
                params![niche_skill.skill_id, now, project_skill.project_skill_id],
            )
            .map_err(database_error)?;

        let updated_project_skill =
            self.find_project_skill_by_ref(project_id, &project_skill.project_skill_id)?;

        Ok(PromoteSkillReport {
            project_skill: updated_project_skill,
            niche_skill,
            created_new_niche_skill,
        })
    }

    pub fn capture_project_skill_from_decision(
        &mut self,
        candidate: &ProjectSkillCandidate,
    ) -> PlannerResult<ProjectSkillRecord> {
        let suffix: String = candidate
            .decision_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(36)
            .collect::<String>()
            .to_lowercase();
        let slug = format!("decision-{}", if suffix.is_empty() { "rule" } else { &suffix });
        let title_prefix = "Décision humaine : ";
        let max_body = 100 - title_prefix.chars().count();
        let body: String = candidate.directive_text.chars().take(max_body).collect();
        let title = format!("{title_prefix}{body}");
        let rule: String = candidate.directive_text.chars().take(240).collect();

        let payload = json!({
            "slug": slug,
            "scopeKind": candidate.scope_kind,
            "scopeValue": candidate.scope_value,
            "title": title,
            "objective": "Règle capturée automatiquement depuis une décision humaine de l'autopilote.",
            "rulesAdd": [rule],
            "origin": "human_decision",
            "originDecisionId": candidate.decision_id,
            "priority": 90,
            "enabled": true,
        });
        self.upsert_project_skill(&candidate.project_id, &payload)
    }
}
