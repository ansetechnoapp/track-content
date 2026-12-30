use std::collections::HashSet;

use serde_json::Value;

use crate::editing_studio::skill_catalog::find_global_skill_hint;
use crate::niche_forge::NicheSkillRecord;

use super::store::ActivePlannerStore;
use super::{
    ActivePlanRecord, ActivePlanStepRecord, EffectiveRuleItem, EffectiveStepSkill,
    GlobalSkillHintDigest, PlannerError, PlannerResult, ProjectSkillRecord, from_forge,
};

fn clip(raw: &str, max: usize) -> String {
    raw.chars().take(max).collect()
}

fn scope_specificity(skill: &ProjectSkillRecord) -> u8 {
    match skill.scope_kind.as_str() {
        "project" => 1,
        "phase" => 2,
        "step" => 3,
        _ => 0,
    }
}

fn matches_step(skill: &ProjectSkillRecord, step: &ActivePlanStepRecord) -> bool {
    if !skill.enabled {
        return false;
    }
    match skill.scope_kind.as_str() {
        "project" => true,
        "phase" => skill.scope_value == step.phase,
        "step" => skill.scope_value == step.step_key,
        _ => false,
    }
}

fn global_skill_digest(
    id: &str,
    hint: crate::editing_studio::skill_catalog::GlobalSkillHint,
) -> GlobalSkillHintDigest {
    GlobalSkillHintDigest {
        id: id.to_owned(),
        section: hint.section,
        title: clip(&hint.name_fr, 80),
        summary: clip(&hint.summary_fr, 140),
        use_when: clip(&hint.use_when_fr, 120),
        not_when: clip(&hint.not_when_fr, 120),
        entry_command: clip(&hint.entry_command, 120),
    }
}

fn inject_priority_global_hints(global_hints: &mut Vec<GlobalSkillHintDigest>, ids: &[&str]) {
    let mut front = Vec::new();
    for id in ids {
        if let Some(pos) = global_hints.iter().position(|h| h.id == *id) {
            front.push(global_hints.remove(pos));
        } else if let Some(hint) = find_global_skill_hint(id) {
            front.push(global_skill_digest(id, hint));
        }
    }
    front.append(global_hints);
    front.truncate(4);
    *global_hints = front;
}

impl ActivePlannerStore {
    pub fn resolve_effective_skill(
        &mut self,
        project_id: &str,
        step_reference: &str,
    ) -> PlannerResult<EffectiveStepSkill> {
        let context = self.active_context()?;
        let plan = self.plan_in_scope(project_id, &context)?;
        let steps = self.steps_for(&plan.plan_id)?;
        let needle = step_reference.trim();
        let step = steps
            .iter()
            .find(|item| item.step_id == needle || item.step_key == needle)
            .ok_or_else(|| {
                PlannerError::new("step_not_found", format!("Étape introuvable : {needle}."))
            })?;
        self.resolve_for_step(&plan, step)
    }

    pub(crate) fn resolve_for_step(
        &self,
        plan: &ActivePlanRecord,
        step: &ActivePlanStepRecord,
    ) -> PlannerResult<EffectiveStepSkill> {
        // Couche 1 (Chaîne)
        let skills = self
            .forge
            .skills_list(Some(&plan.channel_id), None, true)
            .map_err(from_forge)?;
        let base_niche: Option<NicheSkillRecord> = step
            .skill_slug
            .as_deref()
            .and_then(|slug| skills.iter().find(|s| s.slug == slug).cloned())
            .or_else(|| skills.iter().find(|s| s.phase == step.phase).cloned());

        // Couche 0 (Global)
        let mut global_hints = Vec::new();
        if let Some(ref base) = base_niche {
            for global_id in base.extends_global_skills.iter().take(4) {
                if let Some(hint) = find_global_skill_hint(global_id) {
                    global_hints.push(global_skill_digest(global_id, hint));
                }
            }
        }
        match step.step_key.as_str() {
            "voice_generation_or_import" => {
                inject_priority_global_hints(
                    &mut global_hints,
                    &["human_voice_direction", "gemini_tts_voice"],
                );
            }
            "visual_shot_list" => {
                inject_priority_global_hints(
                    &mut global_hints,
                    &[
                        "visual_production_director",
                        "script_to_video_pipeline",
                        "motion_craft_grammar",
                    ],
                );
            }
            "visual_coverage_check" => {
                inject_priority_global_hints(
                    &mut global_hints,
                    &["visual_production_director", "ypp_retention_anti_slop_audit"],
                );
            }
            _ => {}
        }

        // Couche 2 (Projet)
        let all_project_skills = self.list_project_skills(&plan.project_id, None, true)?;
        let mut overlays: Vec<ProjectSkillRecord> = all_project_skills
            .into_iter()
            .filter(|skill| matches_step(skill, step))
            .collect();

        // Ordre croissant : (specificity ASC, priority ASC, updated_at_ms ASC, slug ASC)
        overlays.sort_by(|a, b| {
            scope_specificity(a)
                .cmp(&scope_specificity(b))
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| a.updated_at_ms.cmp(&b.updated_at_ms))
                .then_with(|| a.slug.cmp(&b.slug))
        });

        let applied_project_skill_ids: Vec<String> = overlays
            .iter()
            .map(|item| item.project_skill_id.clone())
            .collect();
        let applied_project_skill_slugs: Vec<String> =
            overlays.iter().map(|item| item.slug.clone()).collect();

        // Fusion des paramètres (ordre croissant)
        let mut params_map = base_niche
            .as_ref()
            .and_then(|b| b.parameters.as_object().cloned())
            .unwrap_or_default();
        for overlay in &overlays {
            if let Some(obj) = overlay.parameters_override.as_object() {
                for (k, v) in obj {
                    params_map.insert(k.clone(), v.clone());
                }
            }
        }

        // Fusion des règles (human_decision en tête, puis specificity DESC, priority DESC)
        let mut overlays_desc = overlays.clone();
        overlays_desc.sort_by(|a, b| {
            let a_human = a.origin == "human_decision";
            let b_human = b.origin == "human_decision";
            b_human
                .cmp(&a_human)
                .then_with(|| scope_specificity(b).cmp(&scope_specificity(a)))
                .then_with(|| b.priority.cmp(&a.priority))
                .then_with(|| b.updated_at_ms.cmp(&a.updated_at_ms))
                .then_with(|| a.slug.cmp(&b.slug))
        });

        let mut rules: Vec<EffectiveRuleItem> = Vec::new();
        let mut seen_rules: HashSet<String> = HashSet::new();

        for overlay in &overlays_desc {
            let source = if overlay.origin == "human_decision" {
                "human_decision"
            } else {
                "project"
            };
            for rule in &overlay.rules_add {
                let text = clip(rule, 240);
                if !text.is_empty() && seen_rules.insert(text.to_lowercase()) && rules.len() < 12 {
                    rules.push(EffectiveRuleItem {
                        text,
                        source: source.to_owned(),
                        source_id: overlay.slug.clone(),
                    });
                }
            }
        }

        let replacing_overlay = overlays_desc
            .iter()
            .find(|overlay| !overlay.rules_replace.is_empty());
        if let Some(replacer) = replacing_overlay {
            let source = if replacer.origin == "human_decision" {
                "human_decision"
            } else {
                "project"
            };
            for rule in &replacer.rules_replace {
                let text = clip(rule, 240);
                if !text.is_empty() && seen_rules.insert(text.to_lowercase()) && rules.len() < 12 {
                    rules.push(EffectiveRuleItem {
                        text,
                        source: source.to_owned(),
                        source_id: replacer.slug.clone(),
                    });
                }
            }
        } else if let Some(ref base) = base_niche {
            for rule in &base.rules {
                let text = clip(rule, 240);
                if !text.is_empty() && seen_rules.insert(text.to_lowercase()) && rules.len() < 12 {
                    rules.push(EffectiveRuleItem {
                        text,
                        source: "niche".to_owned(),
                        source_id: base.slug.clone(),
                    });
                }
            }
        }

        // Fusion des commandes autorisées (max 12)
        let mut allowed_commands: Vec<String> = Vec::new();
        let mut seen_cmds: HashSet<String> = HashSet::new();
        for cmd in step
            .allowed_commands
            .iter()
            .chain(
                base_niche
                    .iter()
                    .flat_map(|base| base.allowed_commands.iter()),
            )
            .chain(
                overlays
                    .iter()
                    .flat_map(|overlay| overlay.allowed_commands_add.iter()),
            )
        {
            if seen_cmds.insert(cmd.clone()) && allowed_commands.len() < 12 {
                allowed_commands.push(cmd.clone());
            }
        }

        // Fusion des auto_checks (démarre sur step.auto_checks, puis overlays en ordre croissant)
        let mut auto_checks = step.auto_checks.clone();
        for overlay in &overlays {
            for chk in &overlay.auto_checks_override {
                if let Some(pos) = auto_checks.iter().position(|c| c.kind == chk.kind) {
                    auto_checks[pos] = chk.clone();
                } else if auto_checks.len() < 12 {
                    auto_checks.push(chk.clone());
                }
            }
        }

        let objective = base_niche
            .as_ref()
            .map(|b| b.objective.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| step.objective.clone());

        Ok(EffectiveStepSkill {
            project_id: plan.project_id.clone(),
            step_id: step.step_id.clone(),
            step_key: step.step_key.clone(),
            phase: step.phase.clone(),
            base_niche_skill_slug: base_niche.as_ref().map(|b| b.slug.clone()),
            base_niche_skill_title: base_niche.as_ref().map(|b| b.title.clone()),
            objective,
            global_hints,
            rules,
            parameters: Value::Object(params_map),
            allowed_commands,
            auto_checks,
            applied_project_skill_ids,
            applied_project_skill_slugs,
        })
    }
}
