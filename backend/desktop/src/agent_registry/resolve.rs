//! `agent resolve` : une intention en entrée, l'essentiel pour commencer en 4 Ko au plus.
//! Synthèse déterministe des sources existantes, sans appel à un modèle ni écriture métier.

use super::catalog_live_scenes::matching_cards;
use super::search::{SearchQuery, execute_search, tokenize};
use super::{RuntimeContext, Surface, build_headless_context};
use crate::active_planner::ActivePlanStepRecord;
use crate::active_planner::store::ActivePlannerStore;
use crate::editing_studio::skills_edit::{load_soft_deleted, parse_section};
use crate::editing_studio::skills_export::skill_reference_path;
use crate::workspace_leases::store::WorkspaceLeaseStore;
use crate::workspace_leases::{ResourceLease, active_account_id};
use serde_json::{Value, json};

const MAX_RESPONSE_BYTES: usize = 4_096;
const MAX_TASK_CHARS: usize = 400;
const FROZEN_MARKER: &str = "[LEGACY";
/// Mots trop courants pour départager deux commandes.
const STOP_WORDS: [&str; 28] = [
    "a", "au", "aux", "avec", "ce", "cette", "dans", "de", "des", "du", "en", "et", "il", "je",
    "la", "le", "les", "ma", "mon", "ou", "par", "pour", "que", "sa", "son", "sur", "un", "une",
];

struct Resolution<'a> {
    task: &'a str,
    context: &'a RuntimeContext,
    leases: Vec<ResourceLease>,
    step: Option<ActivePlanStepRecord>,
    skill_available: &'a dyn Fn(&str, &str) -> bool,
}

pub fn cli_resolve(args: &[String]) -> Result<Value, String> {
    let mut task = None;
    let mut project_id = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let target = match arg.as_str() {
            "--task" => &mut task,
            "--project-id" => &mut project_id,
            other => {
                return Err(format!(
                    "Option inconnue pour `agent resolve` : {other}. Usage : agent resolve --task \"<intention>\" [--project-id <id>]."
                ));
            }
        };
        *target = Some(
            args.next()
                .ok_or_else(|| format!("Option {arg} attend une valeur."))?
                .clone(),
        );
    }
    let task = validate_task(task.as_deref())?;
    let project_id = project_id.map(canonical_project_id);
    Ok(resolve(task, &build_headless_context(project_id)))
}

/// Accepte aussi le numéro de dossier (`00000020`), celui que l'on lit dans `project/`.
fn canonical_project_id(value: String) -> String {
    crate::storage::Database::open()
        .and_then(|database| database.list_project_registry(false))
        .ok()
        .and_then(|projects| {
            projects
                .into_iter()
                .find(|project| project.folder_id == value)
        })
        .map_or(value, |project| project.project_id)
}

pub fn rpc_resolve(params: &Value, context: &RuntimeContext) -> Result<Value, String> {
    let task = validate_task(params.get("task").and_then(Value::as_str))?;
    Ok(resolve(task, context))
}

fn validate_task(task: Option<&str>) -> Result<&str, String> {
    let task = task.map(str::trim).unwrap_or_default();
    if task.is_empty() {
        return Err("Décris la tâche : agent resolve --task \"<intention>\".".into());
    }
    if task.chars().count() > MAX_TASK_CHARS {
        return Err(format!(
            "La tâche est limitée à {MAX_TASK_CHARS} caractères : garde l'intention principale."
        ));
    }
    Ok(task)
}

fn resolve(task: &str, context: &RuntimeContext) -> Value {
    let project_id = context.active_project_id.as_deref();
    let leases = project_id
        .and_then(|id| {
            WorkspaceLeaseStore::open()
                .and_then(|mut store| store.list_active(&active_account_id(), Some(id)))
                .ok()
        })
        .unwrap_or_default();
    let step = project_id.and_then(|id| {
        ActivePlannerStore::open()
            .and_then(|store| store.current_step(id))
            .ok()
            .flatten()
    });
    compose(&Resolution {
        task,
        context,
        leases,
        step,
        skill_available: &|section, skill_id| {
            parse_section(section)
                .and_then(load_soft_deleted)
                .is_ok_and(|deleted| !deleted.contains(skill_id))
        },
    })
}

fn clip_text(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_owned();
    }
    let cut: String = text.chars().take(max_chars).collect();
    format!("{}…", cut.trim_end())
}

fn search(words: &[String], context: &RuntimeContext, surfaces: Vec<Surface>, limit: usize) -> Vec<Value> {
    let query = SearchQuery {
        query: words.join(" "),
        surfaces,
        executable_now: true,
        limit,
        ..SearchQuery::default()
    };
    match execute_search(&query, context)["results"].take() {
        Value::Array(results) => results,
        _ => Vec::new(),
    }
}

/// Forme la moins coûteuse d'une commande de lecture, avec les identifiants déjà connus.
fn lean_command(descriptor: &Value, context: &RuntimeContext) -> String {
    let id = descriptor["id"].as_str().unwrap_or_default();
    match id {
        "cli.editing_studio.timeline.show" => format!(
            "editing-studio timeline show {} {} --summary",
            context.active_project_id.as_deref().unwrap_or("<project-id>"),
            context
                .active_composition_id
                .as_deref()
                .unwrap_or("<composition-id>")
        ),
        "desktop.inspect" => {
            "desktop inspect --depth summary --domains studio,timeline".to_owned()
        }
        "cli.agent.schema.show" => {
            "agent schema show <schema-id> --action <name>".to_owned()
        }
        _ => clip_text(
            descriptor["command_template"].as_str().unwrap_or_default(),
            180,
        ),
    }
}

fn commands(words: &[String], context: &RuntimeContext) -> Vec<Value> {
    search(words, context, vec![Surface::Cli, Surface::Live], 12)
        .iter()
        .map(|hit| (hit, &hit["descriptor"]))
        .filter(|(_, descriptor)| {
            descriptor["summary"]
                .as_str()
                .is_none_or(|summary| !summary.starts_with(FROZEN_MARKER))
        })
        .take(3)
        .map(|(hit, descriptor)| {
            let mut command = json!({
                "id": descriptor["id"],
                "title": descriptor["title"],
                "command": lean_command(descriptor, context),
                "risk": descriptor["risk"],
            });
            let schema = match descriptor["live_action"].as_str() {
                Some(action) => json!(format!(
                    "agent schema show desktop-command.v1 --action {action}"
                )),
                None => hit["schema_command"].clone(),
            };
            if !schema.is_null() {
                command["schema"] = schema;
            }
            command
        })
        .collect()
}

/// Scripts rapides 0 € / CEF pertinents (`Surface::Script`, max 2, séparés de `commands`).
fn scripts(words: &[String], context: &RuntimeContext) -> Vec<Value> {
    search(words, context, vec![Surface::Script], 6)
        .iter()
        .map(|hit| &hit["descriptor"])
        .filter(|descriptor| {
            descriptor["summary"]
                .as_str()
                .is_none_or(|summary| !summary.starts_with(FROZEN_MARKER))
        })
        .take(2)
        .map(|descriptor| {
            json!({
                "id": descriptor["id"],
                "title": clip_text(descriptor["title"].as_str().unwrap_or_default(), 80),
                "command": clip_text(descriptor["command_template"].as_str().unwrap_or_default(), 160),
                "risk": descriptor["risk"],
            })
        })
        .collect()
}

fn phase_matches_section(phase: &str, section: &str) -> bool {
    match phase {
        "script" => section == "text_motion",
        "audio" => section == "audio",
        "visuals" => matches!(section, "visual_research" | "text_motion"),
        "assembly" | "montage" => matches!(section, "video_montage" | "text_motion"),
        "benchmark_audit" | "delivery" | "ideation" => section == "workflow_delivery",
        _ => false,
    }
}

fn is_priority_skill_for_step(step_key: Option<&str>, phase: Option<&str>, skill_id: &str) -> bool {
    match step_key {
        Some("voice_generation_or_import") => {
            matches!(skill_id, "human_voice_direction" | "gemini_tts_voice")
        }
        Some("visual_shot_list") => matches!(
            skill_id,
            "visual_production_director" | "script_to_video_pipeline" | "motion_craft_grammar"
        ),
        Some("visual_coverage_check") => matches!(
            skill_id,
            "visual_production_director" | "ypp_retention_anti_slop_audit"
        ),
        _ => matches!(phase, Some("assembly" | "montage")) && skill_id == "motion_craft_grammar",
    }
}

fn boost_skill_score_for_step(
    base_score: u32,
    section: &str,
    skill_id: &str,
    phase: Option<&str>,
    step_key: Option<&str>,
) -> u32 {
    let mut score = base_score;
    if let Some(active_phase) = phase
        && phase_matches_section(active_phase, section)
    {
        score = score.saturating_add(base_score / 4);
    }
    if is_priority_skill_for_step(step_key, phase, skill_id) {
        score = score.saturating_add((base_score.saturating_mul(2)) / 5);
    }
    score
}

fn skill_references(words: &[String], resolution: &Resolution<'_>) -> Vec<String> {
    let phase = resolution.step.as_ref().map(|step| step.phase.as_str());
    let step_key = resolution.step.as_ref().map(|step| step.step_key.as_str());
    let mut ranked: Vec<(u32, usize, String)> = search(words, resolution.context, vec![Surface::Skill], 12)
        .iter()
        .enumerate()
        .filter_map(|(rank_idx, hit)| {
            let id = hit["descriptor"]["id"].as_str()?;
            let (section, skill_id) = id.strip_prefix("skill.")?.split_once('.')?;
            if !(resolution.skill_available)(section, skill_id) {
                return None;
            }
            let base_score = hit["score"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32;
            let boosted = boost_skill_score_for_step(base_score, section, skill_id, phase, step_key);
            let path = skill_reference_path(parse_section(section).ok()?, skill_id);
            Some((boosted, rank_idx, path))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    ranked.into_iter().take(2).map(|(_, _, path)| path).collect()
}

fn compose(resolution: &Resolution<'_>) -> Value {
    let context = resolution.context;
    let words: Vec<String> = tokenize(resolution.task)
        .into_iter()
        .filter(|word| word.len() > 1 && !STOP_WORDS.contains(&word.as_str()))
        .take(16)
        .collect();
    let leases: Vec<Value> = resolution
        .leases
        .iter()
        .take(4)
        .map(|lease| {
            json!({
                "scope": lease.scope_kind,
                "resource_id": lease.resource_id,
                "owner": clip_text(&lease.owner_label, 60),
                "task": clip_text(&lease.task_summary, 80),
            })
        })
        .collect();
    let mut response = json!({
        "schema_version": 1,
        "task": resolution.task,
        "runtime_context": {
            "project_id": context.active_project_id,
            "active_composition_id": context.active_composition_id,
            "expected_revision": context
                .active_composition_revision
                .as_deref()
                .and_then(|revision| revision.parse::<u64>().ok()),
            "desktop_live": context.desktop_live,
            "active_leases": leases,
        },
        "commands": commands(&words, context),
        "scripts": scripts(&words, context),
        "live_scene_cards": matching_cards(&words, 2),
        "skill_references": skill_references(&words, resolution),
        "truncated": false,
    });
    if let Some(step) = &resolution.step {
        response["active_plan_step"] = json!({
            "step_key": step.step_key,
            "title": clip_text(&step.title, 120),
            "objective": clip_text(&step.objective, 320),
            "allowed_commands": step.allowed_commands,
            "auto_checks": step.auto_checks,
        });
    }
    fit(&mut response);
    response
}

fn size(value: &Value) -> usize {
    serde_json::to_string_pretty(value).map_or(usize::MAX, |text| text.len())
}

/// Raccourcit le moins utile d'abord jusqu'à tenir dans la limite stricte de 4 Ko.
fn fit(response: &mut Value) {
    const LISTS: [(&str, usize); 10] = [
        ("/scripts", 1),
        ("/live_scene_cards", 1),
        ("/scripts", 0),
        ("/active_plan_step/auto_checks", 3),
        ("/active_plan_step/allowed_commands", 4),
        ("/runtime_context/active_leases", 1),
        ("/skill_references", 1),
        ("/commands", 2),
        ("/active_plan_step/auto_checks", 0),
        ("/active_plan_step/allowed_commands", 1),
    ];
    for (pointer, keep) in LISTS {
        while size(response) > MAX_RESPONSE_BYTES {
            let Some(items) = response
                .pointer_mut(pointer)
                .and_then(Value::as_array_mut)
                .filter(|items| items.len() > keep)
            else {
                break;
            };
            items.pop();
            response["truncated"] = json!(true);
        }
    }
    if size(response) > MAX_RESPONSE_BYTES {
        let task = clip_text(response["task"].as_str().unwrap_or_default(), 120);
        response["task"] = json!(task);
        response["active_plan_step"] = Value::Null;
        response["truncated"] = json!(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> RuntimeContext {
        RuntimeContext {
            active_project_id: Some("projet-1".into()),
            has_composition: true,
            active_composition_id: Some("comp-1".into()),
            active_composition_revision: Some("42".into()),
            ..RuntimeContext::default()
        }
    }

    fn compose_task(task: &str, step: Option<ActivePlanStepRecord>) -> Value {
        compose(&Resolution {
            task,
            context: &context(),
            leases: Vec::new(),
            step,
            skill_available: &|_, skill_id| skill_id != "kinetic_word_2d",
        })
    }

    fn step_with_phase(step_key: &str, phase: &str, allowed_commands: Vec<String>) -> ActivePlanStepRecord {
        serde_json::from_value(json!({
            "stepId": "s", "planId": "p", "accountId": "a", "channelId": "c",
            "projectId": "projet-1", "stepKey": step_key, "orderIndex": 1, "phase": phase,
            "title": "Monter l'acte 1", "objective": "Assembler ".repeat(80), "status": "active",
            "requiresHumanGate": false, "decisionKind": null, "linkedDecisionId": null,
            "skillSlug": null, "allowedCommands": allowed_commands, "autoChecks": [],
            "attemptCount": 0, "maxAttempts": 3, "lastCheckResults": [], "lastError": "",
            "artifactSummary": "", "artifactPaths": [], "previewMeta": {},
            "startedAtMs": null, "completedAtMs": null, "updatedAtMs": 1
        }))
        .expect("étape")
    }

    fn step(allowed_commands: Vec<String>) -> ActivePlanStepRecord {
        step_with_phase("montage", "montage", allowed_commands)
    }

    #[test]
    fn a_motion_task_gets_context_commands_cards_and_exact_references() {
        let answer = compose_task("Animer un gros chiffre avec une voix Gemini", None);
        assert_eq!(answer["runtime_context"]["expected_revision"], 42);
        assert_eq!(answer["live_scene_cards"][0]["id"], "mc.kinetic_stat_hero");
        assert!(!answer["commands"].as_array().unwrap().is_empty());
        let references = answer["skill_references"].as_array().unwrap();
        assert!(!references.is_empty());
        for reference in references {
            let path = reference.as_str().unwrap();
            assert!(path.starts_with(".agents/skills/tc-domain-"), "{path}");
            assert!(path.contains("/references/"), "{path}");
        }
        assert!(answer.get("active_plan_step").is_none());
    }

    #[test]
    fn active_step_phase_boosts_motion_craft_grammar_under_4kb() {
        let answer = compose_task(
            "courbes gsap 30 fps contraste apca living hold scene livescene",
            Some(step_with_phase("assembly_motion", "assembly", vec![])),
        );
        assert!(size(&answer) <= MAX_RESPONSE_BYTES, "{} o", size(&answer));
        let references: Vec<&str> = answer["skill_references"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(
            references.first().copied(),
            Some(".agents/skills/tc-domain-live-scene-and-motion/references/motion_craft_grammar.md"),
            "got {references:?}"
        );
    }

    #[test]
    fn retouching_a_title_offers_edits_rather_than_audits() {
        let answer = compose_task("retoucher un titre animé sur le hook", None);
        let ids: Vec<&str> = answer["commands"].as_array().unwrap().iter()
            .filter_map(|command| command["id"].as_str())
            .collect();
        assert_eq!(ids[0], "cli.editing_studio.motion.craft_update", "{ids:?}");
        assert!(ids.contains(&"cli.editing_studio.timeline.edit"), "{ids:?}");
    }

    #[test]
    fn media_search_without_browser_surfaces_fast_http_scripts_under_4kb() {
        let answer = compose_task("chercher images libres wikimedia sans navigateur", None);
        assert!(size(&answer) <= MAX_RESPONSE_BYTES, "{} o", size(&answer));
        let script_ids: Vec<&str> = answer["scripts"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["id"].as_str())
            .collect();
        assert!(
            !script_ids.is_empty(),
            "expected fast HTTP scripts in resolve output: {answer}"
        );
        assert!(
            script_ids.iter().any(|id| id.contains("media_archive") || id.contains("scene_media") || id.contains("openverse")),
            "unexpected scripts: {script_ids:?}"
        );
    }

    #[test]
    fn timeline_reads_are_offered_in_their_lean_form() {
        let answer = compose_task("timeline show composition", None);
        let commands = answer["commands"].to_string();
        assert!(
            commands.contains("editing-studio timeline show projet-1 comp-1 --summary"),
            "{commands}"
        );
        assert!(!commands.contains("[LEGACY"));
    }

    #[test]
    fn the_answer_never_exceeds_four_kilobytes() {
        let small = compose_task("titre", Some(step(vec!["editing-studio timeline edit".into()])));
        assert_eq!(small["truncated"], false);
        assert_eq!(small["active_plan_step"]["step_key"], "montage");

        let commands = (0..60)
            .map(|index| format!("editing-studio commande très longue numéro {index} <request.json>"))
            .collect();
        let large = compose_task(&"scène animée chiffre ".repeat(18), Some(step(commands)));
        assert!(size(&large) <= MAX_RESPONSE_BYTES, "{} o", size(&large));
        assert_eq!(large["truncated"], true);
        assert!(!large["commands"].as_array().unwrap().is_empty());
    }

    #[test]
    fn an_empty_or_unknown_request_is_explained() {
        assert!(cli_resolve(&[]).unwrap_err().contains("--task"));
        assert!(cli_resolve(&["--inconnu".into()]).unwrap_err().contains("Usage"));
    }

    #[test]
    fn sliced_reads_are_documented_in_the_registry() {
        let template = |id: &str| super::super::find_by_id(id).unwrap().command_template.clone();
        let show = template("cli.editing_studio.timeline.show");
        assert!(show.contains("--summary") && show.contains("--window-sec"));
        assert!(template("cli.agent.schema.show").contains("--action"));
    }
}
