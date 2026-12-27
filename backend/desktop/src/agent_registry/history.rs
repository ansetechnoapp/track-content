use crate::agent_runtime::store::{AgentActionLog, Store, now_ms};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Default, Serialize)]
pub struct LoopGuardState {
    pub triggered: bool,
    pub repeated_command_id: Option<String>,
    pub consecutive_failures: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct RecentActionSummary {
    pub command_id: String,
    pub ok: bool,
    pub error_code: Option<String>,
    pub created_at_ms: i64,
}

pub fn current_agent_id() -> String {
    std::env::var("TRACK_CONTENT_AGENT_ID")
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "cli-local".to_owned())
}

pub fn record_cli_action(
    command_id: &str,
    domain: &str,
    project_id: Option<&str>,
    ok: bool,
    error_code: Option<String>,
    duration_ms: i64,
) {
    let Ok(store) = Store::open() else {
        return;
    };
    let _ = store.record_agent_action(&AgentActionLog {
        action_id: 0,
        session_id: None,
        agent_id: current_agent_id(),
        command_id: command_id.to_owned(),
        surface: "cli".to_owned(),
        domain: domain.to_owned(),
        project_id: project_id.map(str::to_owned),
        ok,
        error_code,
        duration_ms,
        created_at_ms: now_ms(),
    });
}

pub fn recent_actions(agent_id: Option<&str>, limit: usize) -> Vec<AgentActionLog> {
    let Ok(store) = Store::open() else {
        return Vec::new();
    };
    store.list_agent_actions(agent_id, limit).unwrap_or_default()
}

pub fn transition_counts(actions: &[AgentActionLog]) -> HashMap<(String, String), usize> {
    let mut counts = HashMap::new();
    // `actions` are ordered newest-first; iterate in chronological pairs.
    for pair in actions.windows(2) {
        let next = &pair[0];
        let prev = &pair[1];
        if prev.ok && next.ok {
            *counts
                .entry((prev.command_id.clone(), next.command_id.clone()))
                .or_insert(0) += 1;
        }
    }
    counts
}

pub fn recent_successful_domains(actions: &[AgentActionLog], max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for action in actions.iter().filter(|a| a.ok) {
        if !out.contains(&action.domain) {
            out.push(action.domain.clone());
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

pub fn detect_loop_guard(actions: &[AgentActionLog]) -> LoopGuardState {
    let window = &actions[..actions.len().min(5)];
    let mut failure_streaks: HashMap<&str, usize> = HashMap::new();
    let mut seen_success: HashMap<&str, bool> = HashMap::new();

    for action in window {
        let cmd = action.command_id.as_str();
        if *seen_success.get(cmd).unwrap_or(&false) {
            continue;
        }
        if action.ok {
            seen_success.insert(cmd, true);
        } else {
            *failure_streaks.entry(cmd).or_insert(0) += 1;
        }
    }

    let mut best: Option<(&str, usize)> = None;
    for (cmd, count) in failure_streaks {
        if count >= 2 {
            match best {
                None => best = Some((cmd, count)),
                Some((_, best_count)) if count > best_count => best = Some((cmd, count)),
                _ => {}
            }
        }
    }

    match best {
        Some((cmd, count)) => LoopGuardState {
            triggered: true,
            repeated_command_id: Some(cmd.to_owned()),
            consecutive_failures: count,
        },
        None => LoopGuardState::default(),
    }
}
