//! Colis de mission borné pour petit agent (<= 6 000 octets, avec protection du skill global principal `[0]`).

use super::store::{ActivePlannerStore, PlannerContext};

use super::{
    ActivePlanRecord, ActivePlanStepRecord, COMPLETE_COMMAND_PREFIX, MISSION_BUDGET_BYTES,
    MissionPacket, MissionProgress, MissionSkillDigest, MissionStep, MissionStyleHints,
    PendingDecisionSummary, PlannerError, PlannerResult, PreviousStepContext, clip, from_hub,
};
use serde_json::Value;

impl ActivePlannerStore {
    pub fn next_mission(&mut self, project_id: Option<&str>) -> PlannerResult<MissionPacket> {
        self.next_mission_with_sync(project_id)
            .map(|(packet, _)| packet)
    }

    /// Colis de mission et indicateur d'écriture réelle de la resynchronisation.
    pub fn next_mission_with_sync(
        &mut self,
        project_id: Option<&str>,
    ) -> PlannerResult<(MissionPacket, bool)> {
        let context = self.active_context()?;

        let mut plan = self.resolve_active_plan(project_id, &context)?;

        let synced = self.sync_decisions_if_unlocked(&plan.project_id)?;

        plan = self
            .plan_for_project(&plan.project_id)?
            .ok_or_else(|| PlannerError::new("plan_not_found", "Ce plan actif a disparu."))?;

        let steps = self.steps_for(&plan.plan_id)?;

        let current = steps
            .iter()
            .find(|step| Some(&step.step_id) == plan.current_step_id.as_ref())
            .or_else(|| {
                steps
                    .iter()
                    .find(|step| !matches!(step.status.as_str(), "done" | "skipped"))
            });

        let style_hints = self.style_hints(&context, &plan)?;
        let effective = current
            .map(|step| self.resolve_for_step(&plan, step))
            .transpose()?;
        let niche_skill = effective.as_ref().and_then(|eff| {
            if eff.base_niche_skill_slug.is_none() && eff.applied_project_skill_ids.is_empty() {
                None
            } else {
                Some(MissionSkillDigest {
                    slug: eff
                        .base_niche_skill_slug
                        .clone()
                        .or_else(|| eff.applied_project_skill_slugs.first().cloned())
                        .unwrap_or_else(|| "project-overlay".to_owned()),
                    title: eff
                        .base_niche_skill_title
                        .clone()
                        .unwrap_or_else(|| "Overlay Projet".to_owned()),
                    objective: clip(&eff.objective, 180),
                    rules: eff.rules.iter().map(|r| clip(&r.text, 160)).collect(),
                    parameters: eff.parameters.clone(),
                })
            }
        });
        let global_skill_hints = effective
            .as_ref()
            .map(|eff| eff.global_hints.clone())
            .unwrap_or_default();
        let applied_project_skill_ids = effective
            .as_ref()
            .map(|eff| eff.applied_project_skill_ids.clone())
            .unwrap_or_default();

        let previous = current.and_then(|step| previous_step_context(&steps, step));

        let pending = if plan.status == "waiting_human" {
            self.pending_decisions(&plan.project_id)?
        } else {
            Vec::new()
        };

        let mut packet = MissionPacket {
            plan_id: plan.plan_id.clone(),
            project_id: plan.project_id.clone(),
            channel_id: plan.channel_id.clone(),
            channel_name: context.channel_name,
            plan_status: plan.status.clone(),
            progress: MissionProgress {
                completed_steps: plan.completed_steps,
                total_steps: plan.total_steps,
                progress_pct: progress_pct(plan.completed_steps, plan.total_steps),
                current_phase: current.map_or_else(String::new, |step| step.phase.clone()),
            },
            step: current.map(mission_step),
            niche_skill,
            global_skill_hints,
            applied_project_skill_ids,
            style_hints,
            allowed_commands: effective
                .as_ref()
                .map(|eff| eff.allowed_commands.clone())
                .unwrap_or_else(|| {
                    current
                        .map(|step| step.allowed_commands.clone())
                        .unwrap_or_default()
                }),
            auto_checks: effective
                .as_ref()
                .map(|eff| eff.auto_checks.clone())
                .unwrap_or_else(|| {
                    current
                        .map(|step| step.auto_checks.clone())
                        .unwrap_or_default()
                }),
            previous_step_summary: previous,
            pending_human_decisions: pending,
            review_policy: plan.review_policy.clone(),
            complete_command_hint: match current {
                Some(step) => format!(
                    "{COMPLETE_COMMAND_PREFIX} {} {} <receipt.json>",
                    plan.project_id, step.step_key
                ),
                None => String::new(),
            },
            budget_bytes: 0,
        };

        fit_budget(&mut packet)?;
        Ok((packet, synced))
    }

    fn style_hints(
        &self,
        context: &PlannerContext,
        plan: &ActivePlanRecord,
    ) -> PlannerResult<MissionStyleHints> {
        if let Some(style) = self
            .forge
            .style_get(Some(&plan.channel_id))
            .map_err(super::from_forge)?
        {
            return Ok(MissionStyleHints {
                style_title: clip(&style.title, 80),
                target_cut_interval_sec: style.pacing_rules.target_cut_interval_sec,
                max_static_span_sec: style.pacing_rules.max_static_span_sec,
                target_lufs: style.audio_signature.target_lufs,
                default_world_id: style.visual_grammar.default_world_id,
                hook_target_duration_sec: style.hook_formula.target_duration_sec,
                thumbnail_max_words: style.thumbnail_formula.max_words,
                avoid_rules: style.avoid_rules.iter().take(5).cloned().collect(),
                max_ai_video_share_pct: style.visual_grammar.max_ai_video_share_pct,
                max_ai_video_clips: style.visual_grammar.max_ai_video_clips,
                monetization_safe_only: style.visual_grammar.monetization_safe_only,
                golden_example_ids: style
                    .golden_examples
                    .iter()
                    .take(crate::niche_forge::MAX_GOLDEN_EXAMPLES)
                    .map(|ex| clip(&ex.example_id, 32))
                    .collect(),
            });
        }
        let summary = self.hub.bootstrap_summary().map_err(from_hub)?;
        let dna = summary
            .channels
            .into_iter()
            .find(|channel| channel.channel_id == context.channel_id)
            .ok_or_else(|| {
                PlannerError::new(
                    "channel_not_found",
                    "La niche active est absente du résumé de l'espace de travail.",
                )
            })?
            .dna;
        Ok(MissionStyleHints {
            style_title: format!("ADN de niche - {}", context.channel_name),
            target_cut_interval_sec: f64::from(dna.target_cut_interval_sec),
            max_static_span_sec: f64::from(dna.target_cut_interval_sec) * 1.3,
            target_lufs: f64::from(dna.target_lufs),
            default_world_id: dna.default_world_id,
            hook_target_duration_sec: 18,
            thumbnail_max_words: 4,
            avoid_rules: dna.avoid_rules.into_iter().take(5).collect(),
            max_ai_video_share_pct: dna.max_ai_video_share_pct,
            max_ai_video_clips: dna.max_ai_video_clips,
            monetization_safe_only: dna.monetization_safe_only,
            golden_example_ids: Vec::new(),
        })
    }

    fn pending_decisions(&self, project_id: &str) -> PlannerResult<Vec<PendingDecisionSummary>> {
        self.autopilot
            .list_decisions(Some(project_id), Some("pending"))
            .map(|decisions| {
                decisions
                    .into_iter()
                    .take(3)
                    .map(|decision| PendingDecisionSummary {
                        decision_id: decision.decision_id,
                        title: clip(&decision.title, 120),
                        kind: decision.kind,
                        blocking: decision.blocking,
                    })
                    .collect()
            })
            .map_err(super::from_autopilot)
    }
}

fn progress_pct(completed: u32, total: u32) -> u32 {
    if total == 0 {
        return 0;
    }
    u32::try_from(u64::from(completed) * 100 / u64::from(total)).unwrap_or(100)
}

fn mission_step(step: &ActivePlanStepRecord) -> MissionStep {
    MissionStep {
        step_id: step.step_id.clone(),
        step_key: step.step_key.clone(),
        order_index: step.order_index,
        phase: step.phase.clone(),
        title: step.title.clone(),
        objective: step.objective.clone(),
        status: step.status.clone(),
        attempt_count: step.attempt_count,
        max_attempts: step.max_attempts,
        requires_human_gate: step.requires_human_gate,
        decision_kind: step.decision_kind.clone(),
        linked_decision_id: step.linked_decision_id.clone(),
        last_error: clip(&step.last_error, 400),
        last_check_results: step.last_check_results.clone(),
    }
}

fn previous_step_context(
    steps: &[ActivePlanStepRecord],
    current: &ActivePlanStepRecord,
) -> Option<PreviousStepContext> {
    steps
        .iter()
        .filter(|step| {
            step.order_index < current.order_index
                && matches!(step.status.as_str(), "done" | "skipped")
        })
        .max_by_key(|step| step.order_index)
        .map(|step| PreviousStepContext {
            step_key: step.step_key.clone(),
            title: step.title.clone(),
            artifact_summary: clip(&step.artifact_summary, 300),
            artifact_paths: step.artifact_paths.iter().take(5).cloned().collect(),
        })
}

fn fit_budget(packet: &mut MissionPacket) -> PlannerResult<()> {
    loop {
        packet.budget_bytes = 0;
        let size = serialized_len(packet)?;
        packet.budget_bytes = size;
        let final_size = serialized_len(packet)?;
        if final_size <= MISSION_BUDGET_BYTES {
            packet.budget_bytes = final_size;
            if serialized_len(packet)? <= MISSION_BUDGET_BYTES {
                return Ok(());
            }
        }
        // Protège le skill global principal (`global_skill_hints[0]`, ex. Directeur Visuel / Storyboard)
        // en ne dépilant d'abord que les hints secondaires (`len > 1`).
        if packet.global_skill_hints.len() > 1 {
            packet.global_skill_hints.pop();
            continue;
        }
        if let Some(skill) = packet.niche_skill.as_mut()
            && shrink_value(&mut skill.parameters)
        {
            continue;
        }
        if let Some(previous) = packet.previous_step_summary.as_mut()
            && !previous.artifact_summary.is_empty()
        {
            shrink_text(&mut previous.artifact_summary);
            continue;
        }
        if packet.style_hints.golden_example_ids.pop().is_some() {
            continue;
        }
        if packet.style_hints.avoid_rules.pop().is_some() {
            continue;
        }
        if let Some(step) = packet.step.as_mut()
            && step.last_check_results.pop().is_some()
        {
            continue;
        }
        if let Some(skill) = packet.niche_skill.as_mut() {
            if skill.rules.pop().is_some() {
                continue;
            }
            if !skill.objective.is_empty() {
                shrink_text(&mut skill.objective);
                continue;
            }
            if !skill.title.is_empty() {
                shrink_text(&mut skill.title);
                continue;
            }
            packet.niche_skill = None;
            continue;
        }
        if let Some(previous) = packet.previous_step_summary.as_mut()
            && previous.artifact_paths.pop().is_some()
        {
            continue;
        }
        if packet.pending_human_decisions.pop().is_some() {
            continue;
        }
        // Dernier recours absolu : si même après tout le reste le budget déborde encore.
        if packet.global_skill_hints.pop().is_some() {
            continue;
        }
        return Err(PlannerError::new(
            "mission_budget_exceeded",
            format!(
                "Les champs obligatoires de la mission dépassent le budget de {MISSION_BUDGET_BYTES} octets."
            ),
        ));
    }
}

fn serialized_len(packet: &MissionPacket) -> PlannerResult<usize> {
    serde_json::to_vec(packet)
        .map(|bytes| bytes.len())
        .map_err(super::serialization_error)
}

fn shrink_text(value: &mut String) {
    let keep = value.chars().count() / 2;
    *value = value.chars().take(keep).collect();
}

fn shrink_value(value: &mut Value) -> bool {
    match value {
        Value::String(text) if !text.is_empty() => {
            shrink_text(text);
            true
        }
        Value::Array(items) => {
            if let Some(last) = items.last_mut()
                && shrink_value(last)
            {
                return true;
            }
            items.pop().is_some()
        }
        Value::Object(map) => {
            if let Some(key) = map.keys().next_back().cloned()
                && let Some(last) = map.get_mut(&key)
                && shrink_value(last)
            {
                return true;
            }
            map.keys()
                .next_back()
                .cloned()
                .is_some_and(|key| map.remove(&key).is_some())
        }
        _ => false,
    }
}
