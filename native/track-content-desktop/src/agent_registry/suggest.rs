use super::{
    RuntimeContext, enum_label, find_by_id,
    history::{
        RecentActionSummary, detect_loop_guard, recent_actions, recent_successful_domains,
        transition_counts,
    },
    registry,
    search::evaluate_preconditions,
};
use crate::agent_runtime::store::AgentActionLog;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct SuggestionItem {
    pub rank: usize,
    pub score: i32,
    pub command_id: String,
    pub title: String,
    pub command_template: String,
    pub surface: super::Surface,
    pub domain: super::Domain,
    pub executable_now: bool,
    pub unmet_preconditions: Vec<super::Precondition>,
    pub reasons: Vec<String>,
    pub schema_command: Option<String>,
}

pub fn parse_cli_suggest_args(
    args: &[String],
) -> Result<(Option<String>, Option<String>, usize), String> {
    let mut project_id: Option<String> = None;
    let mut agent_id: Option<String> = None;
    let mut limit: usize = 8;
    let mut i = 0;

    while i < args.len() {
        match args[i].as_str() {
            "--project-id" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --project-id attend une valeur.".to_owned())?;
                project_id = Some(val.trim().to_owned());
            }
            "--agent-id" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --agent-id attend une valeur.".to_owned())?;
                agent_id = Some(val.trim().to_owned());
            }
            "--limit" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Option --limit attend un entier.".to_owned())?;
                let parsed = val
                    .parse::<usize>()
                    .map_err(|_| format!("Valeur --limit invalide : {val}"))?;
                if !(1..=20).contains(&parsed) {
                    return Err(format!("--limit doit être compris entre 1 et 20 (reçu {parsed})."));
                }
                limit = parsed;
            }
            other => {
                return Err(format!(
                    "Option inconnue pour `agent suggest` : {other}. Options valides : --project-id, --agent-id, --limit."
                ));
            }
        }
        i += 1;
    }

    Ok((project_id, agent_id, limit))
}

pub fn suggest_next(ctx: &RuntimeContext, agent_id: &str, limit: usize) -> Value {
    let actions = recent_actions(Some(agent_id), 100);
    suggest_next_with_actions(ctx, &actions, limit)
}

pub fn suggest_next_with_actions(
    ctx: &RuntimeContext,
    actions: &[AgentActionLog],
    limit: usize,
) -> Value {
    let mut scores: HashMap<String, i32> = HashMap::new();
    let mut reasons: HashMap<String, Vec<String>> = HashMap::new();

    let mut add_score = |cmd_id: &str, delta: i32, reason: String| {
        *scores.entry(cmd_id.to_owned()).or_insert(0) += delta;
        let list = reasons.entry(cmd_id.to_owned()).or_default();
        if !list.contains(&reason) {
            list.push(reason);
        }
    };

    // 1. RuntimeContext signals
    if ctx.active_project_id.is_none() {
        for id in [
            "cli.agent.context",
            "cli.projects.list",
            "cli.projects.preview_create",
        ] {
            add_score(
                id,
                50,
                "Aucun projet actif : découvrir le contexte ou lister/créer un projet.".to_owned(),
            );
        }
    } else if !ctx.has_composition {
        for id in ["cli.editing_studio.timeline.create", "live.studio_chronology"] {
            add_score(
                id,
                50,
                "Projet actif sans composition chargée : créer ou ouvrir la timeline.".to_owned(),
            );
        }
    }

    if ctx.desktop_live {
        for cmd in registry() {
            if let Some(screen) = &ctx.active_screen
                && cmd.screens.iter().any(|s| s == screen)
            {
                add_score(
                    &cmd.id,
                    25,
                    format!("Pertinent pour l'écran actif ({screen})."),
                );
            }
            if let Some(view) = &ctx.active_studio_view
                && cmd.studio_views.iter().any(|v| v == view)
            {
                add_score(
                    &cmd.id,
                    35,
                    format!("Pertinent pour la vue Studio active ({view})."),
                );
            }
        }
    }

    if let Some(last) = actions.first()
        && !last.ok
        && let Some(desc) = find_by_id(&last.command_id)
    {
        for unblock in &desc.unblock_with {
            add_score(
                unblock,
                45,
                format!(
                    "La dernière action ({}) a échoué : vérifier les préconditions.",
                    last.command_id
                ),
            );
        }
    }

    // 2. Workflow graph (typical_next of last successful action)
    if let Some(last_ok) = actions.iter().find(|a| a.ok)
        && let Some(desc) = find_by_id(&last_ok.command_id)
    {
        for next_id in &desc.typical_next {
            add_score(
                next_id,
                60,
                format!("Suite logique après `{}`.", last_ok.command_id),
            );
        }
    }

    // 3. Empirical history transitions & recent domains
    let transitions = transition_counts(actions);
    if let Some(last_ok) = actions.iter().find(|a| a.ok) {
        for ((prev, next), count) in &transitions {
            if prev == &last_ok.command_id {
                let bonus = ((*count as i32) * 12).min(35);
                add_score(
                    next,
                    bonus,
                    format!("Transition fréquente observée ({count}x) après `{prev}`."),
                );
            }
        }
    }

    let recent_domains = recent_successful_domains(actions, 3);
    if !recent_domains.is_empty() {
        for cmd in registry() {
            let dom = enum_label(&cmd.domain);
            if recent_domains.contains(&dom) {
                add_score(
                    &cmd.id,
                    10,
                    format!("Même domaine ({dom}) que les dernières actions réussies."),
                );
            }
        }
    }

    // 4. Anti-loop guard
    let loop_guard = detect_loop_guard(actions);
    if loop_guard.triggered
        && let Some(ref repeated_id) = loop_guard.repeated_command_id
    {
        add_score(
            repeated_id,
            -100,
            format!(
                "Déclassée par la garde anti-boucle ({} échecs consécutifs).",
                loop_guard.consecutive_failures
            ),
        );
        let guard_reason = format!(
            "Garde anti-boucle : {} a échoué {} fois de suite ; vérifiez l'état et les préconditions avant de réessayer.",
            repeated_id, loop_guard.consecutive_failures
        );
        if let Some(desc) = find_by_id(repeated_id) {
            for unblock in &desc.unblock_with {
                add_score(unblock, 90, guard_reason.clone());
            }
        }
        add_score("desktop.inspect", 90, guard_reason.clone());
        add_score("cli.projects.show", 85, guard_reason);
    }

    drop(add_score);

    // Cold-start fallback when active project + composition exist and no other signal scored
    if scores.is_empty() && ctx.active_project_id.is_some() && ctx.has_composition {
        for id in [
            "cli.editing_studio.timeline.show",
            "cli.editing_studio.timeline.edit",
            "cli.editing_studio.timeline.preview",
            "cli.editing_studio.script_visuals.check",
        ] {
            *scores.entry(id.to_owned()).or_insert(0) += 35;
            reasons
                .entry(id.to_owned())
                .or_default()
                .push("Projet et composition prêts : inspecter, éditer ou vérifier la timeline.".to_owned());
        }
    }

    // Build ranked suggestions
    let mut items: Vec<SuggestionItem> = Vec::new();
    for cmd in registry() {
        let score = scores.get(&cmd.id).copied().unwrap_or(0);
        if score <= 0 {
            continue;
        }
        let (executable_now, unmet_preconditions) = evaluate_preconditions(cmd, ctx);
        let cmd_reasons = reasons.remove(&cmd.id).unwrap_or_default();
        let schema_command = cmd
            .schema_id
            .as_ref()
            .map(|id| format!("agent schema show {id}"));

        items.push(SuggestionItem {
            rank: 0,
            score,
            command_id: cmd.id.clone(),
            title: cmd.title.clone(),
            command_template: cmd.command_template.clone(),
            surface: cmd.surface,
            domain: cmd.domain,
            executable_now,
            unmet_preconditions,
            reasons: cmd_reasons,
            schema_command,
        });
    }

    items.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| b.executable_now.cmp(&a.executable_now))
            .then_with(|| a.command_id.cmp(&b.command_id))
    });
    items.truncate(limit.clamp(1, 20));
    for (idx, item) in items.iter_mut().enumerate() {
        item.rank = idx + 1;
    }

    let based_on_recent_actions: Vec<RecentActionSummary> = actions
        .iter()
        .take(5)
        .map(|a| RecentActionSummary {
            command_id: a.command_id.clone(),
            ok: a.ok,
            error_code: a.error_code.clone(),
            created_at_ms: a.created_at_ms,
        })
        .collect();

    json!({
        "schema_version": 1,
        "protocol": "track-content-agent-suggest.v1",
        "runtime_context": ctx,
        "based_on_recent_actions": based_on_recent_actions,
        "loop_guard": loop_guard,
        "suggestions": items,
    })
}
