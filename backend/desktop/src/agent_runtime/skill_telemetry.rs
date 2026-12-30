//! Télémétrie anti-shadowing des skills & LiveScene (Lot M1-B).
//!
//! Agrège l'historique existant `agent_action_history` (aucune table SQLite supplémentaire)
//! pour mesurer l'usage réel de `agent resolve`, `skills show` et `motion craft-render`,
//! repérer les commandes en échec répétitif et signaler les risques de Skill Shadowing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::store::{AgentActionLog, Store};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandFailureStat {
    pub command_id: String,
    pub total_calls: usize,
    pub failed_calls: usize,
    pub last_error_code: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillTelemetrySummary {
    pub sampled_actions: usize,
    pub resolve_calls: usize,
    pub skill_show_calls: usize,
    pub craft_render_calls: usize,
    pub craft_render_failures: usize,
    pub craft_render_success_rate_pct: f64,
    pub overall_success_rate_pct: f64,
    pub top_failed_commands: Vec<CommandFailureStat>,
    pub shadowing_warnings: Vec<String>,
}

pub fn compute_skill_telemetry(actions: &[AgentActionLog]) -> SkillTelemetrySummary {
    let sampled_actions = actions.len();
    let mut resolve_calls = 0usize;
    let mut skill_show_calls = 0usize;
    let mut craft_render_calls = 0usize;
    let mut craft_render_failures = 0usize;
    let mut total_ok = 0usize;

    let mut per_cmd: BTreeMap<String, (usize, usize, Option<String>)> = BTreeMap::new();

    for entry in actions {
        if entry.ok {
            total_ok += 1;
        }
        let cid = entry.command_id.as_str();
        if cid.contains("agent.resolve") || cid.contains("agent.search") {
            resolve_calls += 1;
        }
        if cid.contains("skills.show") || cid.starts_with("skill.") {
            skill_show_calls += 1;
        }
        if cid.contains("craft_render") || cid.contains("craft.render") || cid.contains("craft-render") {
            craft_render_calls += 1;
            if !entry.ok {
                craft_render_failures += 1;
            }
        }
        let slot = per_cmd.entry(entry.command_id.clone()).or_insert((0, 0, None));
        slot.0 += 1;
        if !entry.ok {
            slot.1 += 1;
            if slot.2.is_none() {
                slot.2 = entry.error_code.clone();
            }
        }
    }

    let mut top_failed_commands: Vec<CommandFailureStat> = per_cmd
        .into_iter()
        .filter(|(_, (_, failed, _))| *failed > 0)
        .map(|(command_id, (total_calls, failed_calls, last_error_code))| CommandFailureStat {
            command_id,
            total_calls,
            failed_calls,
            last_error_code,
        })
        .collect();
    top_failed_commands.sort_by(|a, b| {
        b.failed_calls
            .cmp(&a.failed_calls)
            .then_with(|| a.command_id.cmp(&b.command_id))
    });
    top_failed_commands.truncate(8);

    let overall_success_rate_pct = if sampled_actions == 0 {
        100.0
    } else {
        ((total_ok as f64 / sampled_actions as f64) * 1000.0).round() / 10.0
    };
    let craft_render_success_rate_pct = if craft_render_calls == 0 {
        100.0
    } else {
        (((craft_render_calls - craft_render_failures) as f64 / craft_render_calls as f64) * 1000.0)
            .round()
            / 10.0
    };

    let mut shadowing_warnings = Vec::new();
    if craft_render_calls >= 3 && craft_render_failures * 2 >= craft_render_calls {
        shadowing_warnings.push(format!(
            "Taux d'échec élevé sur motion craft-render ({craft_render_failures}/{craft_render_calls}) : vérifier la lecture préalable de motion_craft_grammar et l'usage des presets mcp.*."
        ));
    }
    if sampled_actions >= 10 && resolve_calls == 0 {
        shadowing_warnings.push(
            "Aucun appel `agent resolve` sur l'échantillon récent : risque de Skill Shadowing ou de commande devinée."
                .to_owned(),
        );
    }

    SkillTelemetrySummary {
        sampled_actions,
        resolve_calls,
        skill_show_calls,
        craft_render_calls,
        craft_render_failures,
        craft_render_success_rate_pct,
        overall_success_rate_pct,
        top_failed_commands,
        shadowing_warnings,
    }
}

impl Store {
    pub fn skill_telemetry_summary(&self, limit: usize) -> Result<SkillTelemetrySummary, String> {
        let actions = self.list_agent_actions(None, limit.clamp(10, 200))?;
        Ok(compute_skill_telemetry(&actions))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(command_id: &str, ok: bool, err: Option<&str>) -> AgentActionLog {
        AgentActionLog {
            action_id: 1,
            session_id: None,
            agent_id: "codex".to_owned(),
            command_id: command_id.to_owned(),
            surface: "cli".to_owned(),
            domain: "studio".to_owned(),
            project_id: Some("p1".to_owned()),
            ok,
            error_code: err.map(str::to_owned),
            duration_ms: 42,
            created_at_ms: 1_700_000_000_000,
        }
    }

    #[test]
    fn telemetry_flags_high_craft_render_failure_rate_and_missing_resolve() {
        let mut actions = vec![
            log("cli.editing_studio.motion.craft_render", false, Some("APCA_CONTRAST_TOO_LOW")),
            log("cli.editing_studio.motion.craft_render", false, Some("NON_DETERMINISTIC_RAF")),
            log("cli.editing_studio.motion.craft_render", true, None),
        ];
        for _ in 0..8 {
            actions.push(log("cli.editing_studio.timeline.edit", true, None));
        }
        let summary = compute_skill_telemetry(&actions);
        assert_eq!(summary.sampled_actions, 11);
        assert_eq!(summary.resolve_calls, 0);
        assert_eq!(summary.craft_render_calls, 3);
        assert_eq!(summary.craft_render_failures, 2);
        assert_eq!(summary.top_failed_commands.len(), 1);
        assert_eq!(summary.shadowing_warnings.len(), 2);
    }

    #[test]
    fn telemetry_reports_clean_when_resolve_and_renders_succeed() {
        let actions = vec![
            log("cli.agent.resolve", true, None),
            log("cli.editing_studio.skills.show", true, None),
            log("cli.editing_studio.motion.craft_render", true, None),
        ];
        let summary = compute_skill_telemetry(&actions);
        assert_eq!(summary.resolve_calls, 1);
        assert_eq!(summary.skill_show_calls, 1);
        assert_eq!(summary.craft_render_success_rate_pct, 100.0);
        assert!(summary.shadowing_warnings.is_empty());
    }
}
