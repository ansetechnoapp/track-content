//! Transaction atomique `channel-plan launch` : projet, plan contextualisé et skill initial.
//!
//! En mode `ExecutionScope::AutonomousWorker`, la chaîne cible est validée sans exiger
//! qu'elle soit la chaîne active UI et `active_project_id` n'est JAMAIS muté.

use super::{
    ChannelPlanItemRecord, LaunchItemReport, PlanError, PlanResult, clip, from_hub, from_planner,
    now_ms, parse_payload,
};
use crate::active_planner::ActivePlanStepRecord;
use crate::execution_scope::ExecutionScope;
use rusqlite::OptionalExtension;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct LaunchItemRequest {
    project_id: Option<String>,
    project_title: Option<String>,
    force: bool,
    agent_id: Option<String>,
    max_attempts_per_step: Option<u32>,
}

impl super::store::ChannelPlanStore {
    pub fn launch_item(
        &mut self,
        channel_id: Option<&str>,
        item_id: &str,
        payload: Option<&Value>,
    ) -> PlanResult<LaunchItemReport> {
        let request: LaunchItemRequest = parse_payload(payload, "de lancement")?;
        let autonomous = ExecutionScope::autonomous_from_env().map_err(PlanError::invalid)?;
        self.launch_item_inner(
            channel_id,
            item_id,
            request,
            autonomous.as_ref(),
            |title| crate::project_coordinator::run(title, false),
        )
    }

    /// Lancement autonome multi-chaînes sans mutation du curseur UI (`active_project_id`).
    pub fn launch_item_for_scope(
        &mut self,
        scope: &ExecutionScope,
        item_id: &str,
        payload: Option<&Value>,
    ) -> PlanResult<LaunchItemReport> {
        scope.validate().map_err(PlanError::invalid)?;
        let request: LaunchItemRequest = parse_payload(payload, "de lancement")?;
        self.launch_item_inner(
            Some(&scope.channel_id),
            item_id,
            request,
            Some(scope),
            |title| crate::project_coordinator::run(title, false),
        )
    }

    #[cfg(test)]
    pub(crate) fn launch_item_with_creator<F>(
        &mut self,
        channel_id: Option<&str>,
        item_id: &str,
        payload: Option<&Value>,
        creator: F,
    ) -> PlanResult<LaunchItemReport>
    where
        F: FnOnce(&str) -> Result<Value, String>,
    {
        let request: LaunchItemRequest = parse_payload(payload, "de lancement")?;
        self.launch_item_inner(channel_id, item_id, request, None, creator)
    }

    /// Le style du sujet, sinon celui de son pilier ; vide, les styles tournent.
    fn wanted_variation_id(&self, item: &ChannelPlanItemRecord) -> PlanResult<String> {
        let own = item.style_variation_id.trim();
        let Some(pillar_id) = item.pillar_id.as_deref().filter(|_| own.is_empty()) else {
            return Ok(own.to_owned());
        };
        let inherited: Option<String> = self
            .database
            .connection
            .query_row(
                "SELECT default_style_variation_id FROM channel_pillars
                 WHERE account_id=?1 AND channel_id=?2 AND pillar_id=?3",
                rusqlite::params![item.account_id, item.channel_id, pillar_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(super::database_error)?;
        Ok(inherited.unwrap_or_default())
    }

    fn launch_item_inner<F>(
        &mut self,
        channel_id: Option<&str>,
        item_id: &str,
        request: LaunchItemRequest,
        explicit_scope: Option<&ExecutionScope>,
        creator: F,
    ) -> PlanResult<LaunchItemReport>
    where
        F: FnOnce(&str) -> Result<Value, String>,
    {
        self.ensure_unlocked()?;
        let is_autonomous = explicit_scope.is_some_and(ExecutionScope::is_autonomous);
        let effective_channel = explicit_scope
            .map(|s| s.channel_id.as_str())
            .or(channel_id);
        let context = self.active_context(effective_channel)?;

        if !is_autonomous {
            let active_channel_id = self
                .hub
                .bootstrap_summary()
                .map_err(from_hub)?
                .active_channel
                .channel_id;
            if context.channel_id != active_channel_id {
                return Err(PlanError::new(
                    "channel_not_active",
                    "Activez cette chaîne avant de lancer un sujet en production.",
                ));
            }
        }
        let item = self.get_item(Some(&context.channel_id), item_id)?;
        if item.linked_project_id.is_some()
            || matches!(
                item.status.as_str(),
                "in_production" | "ready_to_publish" | "published"
            )
        {
            return Err(PlanError::new(
                "item_already_launched",
                "Ce sujet est déjà lancé en production.",
            ));
        }
        if item.status == "dropped" {
            return Err(PlanError::new(
                "item_dropped",
                "Un sujet abandonné ne peut pas être lancé.",
            ));
        }
        if !request.force && !matches!(item.status.as_str(), "approved" | "scheduled") {
            return Err(PlanError::new(
                "item_not_approved",
                "Le sujet doit être approuvé ou planifié; passez force=true pour forcer.",
            ));
        }
        if let Some(agent) = request.agent_id.as_deref()
            && agent.chars().count() > 120
        {
            return Err(PlanError::invalid("agentId accepte 120 caractères maximum."));
        }
        if let Some(attempts) = request.max_attempts_per_step
            && !(1..=6).contains(&attempts)
        {
            return Err(PlanError::invalid(
                "maxAttemptsPerStep doit être compris entre 1 et 6.",
            ));
        }
        let project_title = match request.project_title.as_deref().map(str::trim) {
            Some(title) if !title.is_empty() => {
                if title.chars().count() > 120 {
                    return Err(PlanError::invalid("projectTitle accepte 120 caractères maximum."));
                }
                title.to_owned()
            }
            _ => clip(&item.title, 120),
        };
        let (project_id, folder_id, created_new_project) =
            match request.project_id.as_deref().map(str::trim) {
                Some(project_id) if !project_id.is_empty() => {
                    if project_id.chars().count() > 128 {
                        return Err(PlanError::invalid(
                            "projectId accepte 128 caractères maximum.",
                        ));
                    }
                    let linked: Option<String> = self
                        .database
                        .connection
                        .query_row(
                            "SELECT item_id FROM channel_plan_items
                             WHERE linked_project_id=?1 AND item_id<>?2 LIMIT 1",
                            rusqlite::params![project_id, item.item_id],
                            |row| row.get(0),
                        )
                        .ok();
                    if linked.is_some() {
                        return Err(PlanError::new(
                            "project_already_linked",
                            "Ce projet est déjà lié à un autre sujet du plan de chaîne.",
                        ));
                    }
                    self.hub
                        .assign_project(project_id, &context.channel_id, "production")
                        .map_err(from_hub)?;
                    (project_id.to_owned(), None, false)
                }
                _ => {
                    let receipt = creator(&project_title)
                        .map_err(|error| PlanError::new("project_create_failed", error))?;
                    let project_id = receipt
                        .get("projectId")
                        .and_then(Value::as_str)
                        .filter(|value| !value.trim().is_empty())
                        .ok_or_else(|| {
                            PlanError::new(
                                "project_create_failed",
                                "Le gestionnaire de projets n'a renvoyé aucun projectId.",
                            )
                        })?
                        .to_owned();
                    let folder_id = receipt
                        .get("folderId")
                        .and_then(Value::as_str)
                        .filter(|value| !value.trim().is_empty())
                        .map(str::to_owned);
                    self.hub
                        .assign_project(&project_id, &context.channel_id, "production")
                        .map_err(from_hub)?;
                    (project_id, folder_id, true)
                }
            };
        // En mode autonome multi-chaînes, ne jamais faire sauter le projet ouvert dans le Studio humain.
        if !is_autonomous {
            self.database
                .set_setting_text("active_project_id", &project_id)
                .map_err(super::database_error)?;
        }
        let goal_summary = clip(
            &format!(
                "{} — angle : {} — promesse : {} — accroche : {} — durée cible : {} s",
                item.title,
                item.angle,
                item.target_audience_promise,
                item.hook_seed,
                item.target_duration_sec
            ),
            2000,
        );
        let mut init = json!({
            "title": clip(&item.title, 140),
            "goalSummary": goal_summary,
        });
        if let Some(agent) = request.agent_id.as_deref() {
            init["agentId"] = json!(agent);
        }
        if let Some(attempts) = request.max_attempts_per_step {
            init["maxAttemptsPerStep"] = json!(attempts);
        }
        let detail = self
            .planner
            .init_plan(&project_id, Some(&init))
            .map_err(from_planner)?;
        let mut contextualized_steps = Vec::new();
        if !item.angle.is_empty()
            && let Some(step_key) = first_step(
                &detail.steps,
                &["project_brief_lock"],
                Some("ideation"),
            )
        {
            self.planner
                .update_step(
                    &project_id,
                    &step_key,
                    &json!({
                        "objective": clip(&format!("{} — angle : {}", item.title, item.angle), 300),
                        "note": "Contextualisé depuis le Plan Éditorial de Chaîne.",
                    }),
                )
                .map_err(from_planner)?;
            contextualized_steps.push(step_key);
        }
        if !item.hook_seed.is_empty()
            && let Some(step_key) = first_step(&detail.steps, &["hook_draft"], None)
        {
            self.planner
                .update_step(
                    &project_id,
                    &step_key,
                    &json!({
                        "objective": clip(&format!("Accroche : {}", item.hook_seed), 300),
                        "note": "Idée de hook injectée depuis le Plan Chaîne.",
                    }),
                )
                .map_err(from_planner)?;
            contextualized_steps.push(step_key);
        }
        if !item.thumbnail_concept.is_empty()
            && let Some(step_key) =
                first_step(&detail.steps, &["thumbnail_variants_creation"], None)
        {
            self.planner
                .update_step(
                    &project_id,
                    &step_key,
                    &json!({
                        "objective": clip(
                            &format!("Concepts de miniature : {}", item.thumbnail_concept),
                            300
                        ),
                        "note": "Concept de miniature injecté depuis le Plan Chaîne.",
                    }),
                )
                .map_err(from_planner)?;
            contextualized_steps.push(step_key);
        }
        let profile_meta: Option<(String, String)> = self
            .database
            .connection
            .query_row(
                "SELECT domain_archetype, style_variations_json
                 FROM niche_style_profiles
                 WHERE account_id=?1 AND channel_id=?2
                 LIMIT 1",
                rusqlite::params![context.account_id, context.channel_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .ok();
        let (domain_archetype, style_variations): (String, Vec<crate::niche_forge::StyleVariation>) =
            profile_meta
                .map(|(domain, raw)| {
                    let parsed = serde_json::from_str(&raw).unwrap_or_default();
                    (domain, parsed)
                })
                .unwrap_or_else(|| ("custom".to_owned(), Vec::new()));
        let wanted_variation_id = self.wanted_variation_id(&item)?;
        let selected_variation: Option<crate::niche_forge::StyleVariation> =
            if style_variations.is_empty() {
                None
            } else if let Some(explicit) = style_variations
                .iter()
                .find(|v| v.variation_id == wanted_variation_id)
            {
                Some(explicit.clone())
            } else {
                let last_variation_id: Option<String> = self
                    .database
                    .connection
                    .query_row(
                        "SELECT style_variation_id
                         FROM channel_plan_items
                         WHERE account_id=?1 AND channel_id=?2
                           AND linked_project_id IS NOT NULL
                           AND style_variation_id <> ''
                         ORDER BY updated_at_ms DESC
                         LIMIT 1",
                        rusqlite::params![context.account_id, context.channel_id],
                        |row| row.get(0),
                    )
                    .ok();
                if let Some(last_id) = last_variation_id.as_deref() {
                    if let Some(idx) = style_variations
                        .iter()
                        .position(|v| v.variation_id == last_id)
                    {
                        Some(style_variations[(idx + 1) % style_variations.len()].clone())
                    } else {
                        Some(style_variations[0].clone())
                    }
                } else {
                    Some(style_variations[0].clone())
                }
            };
        let chosen_variation_id = selected_variation
            .as_ref()
            .map(|v| v.variation_id.clone())
            .unwrap_or(wanted_variation_id);

        let has_monetization = item.monetization_plan.mode != "adsense_only";
        let has_variation = selected_variation.is_some();
        let topic_seed_skill =
            if item.project_skill_seed.is_empty() && !has_monetization && !has_variation {
                None
            } else {
                let seed = &item.project_skill_seed;
                let title = if seed.title.is_empty() {
                    "Topic seed"
                } else {
                    seed.title.as_str()
                };
                let mut rules_add = seed.rules_add.clone();
                let mut allowed_commands_add = seed.allowed_commands_add.clone();
                let mut parameters_override = if seed.parameters_override.is_object() {
                    seed.parameters_override.clone()
                } else {
                    json!({})
                };
                if let Some(variation) = &selected_variation {
                    rules_add.push(format!(
                        "Domaine niche : {domain_archetype} · Déclinaison épisode : {} ({})",
                        variation.title, variation.variation_id
                    ));
                    if !variation.preferred_format_ids.is_empty() {
                        rules_add.push(format!(
                            "Formats privilégiés : {}",
                            variation.preferred_format_ids.join(", ")
                        ));
                    }
                    if let Some(obj) = parameters_override.as_object_mut() {
                        obj.insert("domainArchetype".to_owned(), json!(domain_archetype));
                        obj.insert("styleVariationId".to_owned(), json!(variation.variation_id));
                        if let Some(wid) = &variation.world_id {
                            obj.insert("styleVariationWorldId".to_owned(), json!(wid));
                        }
                    }
                    allowed_commands_add.push(format!(
                        "editing-studio visual-formats recommend --intent <intent> --domain {domain_archetype}"
                    ));
                }
                if has_monetization {
                    let (slot, slot_rule) =
                        item.monetization_plan.slot_guidance(item.target_duration_sec);
                    let offer = if item.monetization_plan.offer_name.is_empty() {
                        item.monetization_plan.mode.as_str()
                    } else {
                        item.monetization_plan.offer_name.as_str()
                    };
                    rules_add.push(format!(
                        "Intégration organique '{offer}' (skill organic_affiliate_sponsor_slot) à t >= {slot} s ({slot_rule})."
                    ));
                    if !item.monetization_plan.disclosure_text.is_empty() {
                        rules_add.push(format!(
                            "Divulgation obligatoire : {}",
                            item.monetization_plan.disclosure_text
                        ));
                    }
                    allowed_commands_add.push(
                        "editing-studio skills show workflow_delivery organic_affiliate_sponsor_slot"
                            .to_owned(),
                    );
                }
                let skill = self
                    .planner
                    .upsert_project_skill(
                        &project_id,
                        &json!({
                            "slug": "topic-seed",
                            "scopeKind": "project",
                            "title": title,
                            "objective": seed.objective,
                            "rulesAdd": rules_add,
                            "parametersOverride": parameters_override,
                            "allowedCommandsAdd": allowed_commands_add,
                            "autoChecksOverride": seed.auto_checks_override,
                            "origin": "topic_seed",
                            "priority": 75,
                            "enabled": true,
                        }),
                    )
                    .map_err(from_planner)?;
                Some(skill)
            };
        let now = now_ms();
        self.database
            .connection
            .execute(
                "UPDATE channel_plan_items
                 SET status='in_production', linked_project_id=?1, style_variation_id=?2, updated_at_ms=?3
                 WHERE item_id=?4 AND account_id=?5 AND channel_id=?6",
                rusqlite::params![
                    project_id,
                    chosen_variation_id,
                    now,
                    item.item_id,
                    context.account_id,
                    context.channel_id
                ],
            )
            .map_err(super::database_error)?;
        let item = self.get_item(Some(&context.channel_id), &item.item_id)?;
        Ok(LaunchItemReport {
            item,
            project_id,
            folder_id,
            created_new_project,
            plan: detail.plan,
            step_count: detail.steps.len(),
            contextualized_steps,
            topic_seed_skill,
        })
    }
}

fn first_step(
    steps: &[ActivePlanStepRecord],
    keys: &[&str],
    fallback_phase: Option<&str>,
) -> Option<String> {
    let eligible =
        |step: &&ActivePlanStepRecord| matches!(step.status.as_str(), "active" | "pending");
    if let Some(step) = steps
        .iter()
        .filter(eligible)
        .find(|step| keys.contains(&step.step_key.as_str()))
    {
        return Some(step.step_key.clone());
    }
    fallback_phase.and_then(|phase| {
        steps
            .iter()
            .filter(eligible)
            .find(|step| step.phase == phase)
            .map(|step| step.step_key.clone())
    })
}
