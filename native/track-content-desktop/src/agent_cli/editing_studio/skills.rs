//! Read and mutate the Studio skill catalogue from the native CLI.
//!
//! The CLI shares `editing_studio::skills_edit` with the Desktop UI, so a
//! create/update/delete writes exactly the same profile-local catalogue.
use super::{MAX_REQUEST_BYTES, SCHEMA_VERSION, print_json, read_json};
use crate::editing_studio::{
    Composition, SkillInput, SkillSection, SkillTargetContext, StudioStore, build_skill_copy_prompt,
    create_skill, hard_delete_skill, list_skills_section, parse_section, restore_all_skills,
    soft_delete_skill, sync_agent_standard_skills, update_skill,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

pub const COMMANDS: &[&str] = &[
    "editing-studio skills list [text_motion|video_montage|audio|visual_research|workflow_delivery]",
    "editing-studio skills show <section> <skill-id>",
    "editing-studio skills render-prompt <request.json>",
    "editing-studio skills edit <request.json>",
    "editing-studio skills delete <section> <skill-id> [--confirm]",
    "editing-studio skills sync-agent-standard [--dry-run] [--section <section>] [--out-dir <dir>]",
];

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillEditRequest {
    schema_version: u32,
    action: SkillEditAction,
    section: String,
    #[serde(default)]
    skill_id: Option<String>,
    #[serde(default)]
    skill: Option<SkillRequestInput>,
    /// Only `hard_delete` accepts it, and it deletes permanently from the local profile.
    #[serde(default)]
    confirm: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum SkillEditAction {
    Create,
    Update,
    SoftDelete,
    Restore,
    RestoreAll,
    HardDelete,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillRequestInput {
    name_fr: String,
    category_fr: String,
    summary_fr: String,
    intent_fr: String,
    use_when_fr: String,
    #[serde(default)]
    not_when_fr: String,
    #[serde(default)]
    entry_command: String,
    prompt_template_fr: String,
    #[serde(default)]
    markdown_guide: String,
}

impl From<SkillRequestInput> for SkillInput {
    fn from(input: SkillRequestInput) -> Self {
        Self {
            name_fr: input.name_fr,
            category_fr: input.category_fr,
            summary_fr: input.summary_fr,
            intent_fr: input.intent_fr,
            use_when_fr: input.use_when_fr,
            not_when_fr: input.not_when_fr,
            entry_command: input.entry_command,
            prompt_template_fr: input.prompt_template_fr,
            markdown_guide: input.markdown_guide,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillPromptRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    section: String,
    skill_id: String,
    /// Cursor used by the generic prompt; ignored when `clip_id` is provided.
    #[serde(default)]
    playhead_us: i64,
    #[serde(default)]
    clip_id: Option<String>,
}

pub fn list(section: Option<&str>) -> Result<(), String> {
    let sections = match section {
        Some(value) => vec![parse_section(value)?],
        None => vec![
            SkillSection::TextMotion,
            SkillSection::VideoMontage,
            SkillSection::Audio,
            SkillSection::VisualResearch,
            SkillSection::WorkflowDelivery,
        ],
    };
    let mut entries = Vec::new();
    for section in sections {
        entries.push(section_summary(section)?);
    }
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "read_only": true,
        "sections": entries,
    }))
}

pub fn show(section: &str, skill_id: &str) -> Result<(), String> {
    let section = parse_section(section)?;
    let snapshot = list_skills_section(section)?;
    let skill = snapshot
        .merged_skills
        .iter()
        .find(|skill| skill.id == skill_id)
        .ok_or_else(|| format!("Skill inconnu dans cette section : {skill_id}."))?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "read_only": true,
        "section": section_key(section),
        "soft_deleted": snapshot.soft_deleted_ids.contains(skill_id),
        "permanently_deleted": snapshot.permanently_deleted_ids.contains(skill_id),
        "skill": skill,
    }))
}

pub fn render_prompt(request_path: &str) -> Result<(), String> {
    let request: SkillPromptRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "schema_version doit valoir {SCHEMA_VERSION} pour cette commande."
        ));
    }
    if request.playhead_us < 0 {
        return Err("playhead_us doit être supérieur ou égal à zéro.".into());
    }
    let section = parse_section(&request.section)?;
    let snapshot = list_skills_section(section)?;
    let skill = snapshot
        .merged_skills
        .iter()
        .find(|skill| skill.id == request.skill_id)
        .ok_or_else(|| format!("Skill inconnu dans cette section : {}.", request.skill_id))?;
    if snapshot.soft_deleted_ids.contains(&request.skill_id) {
        return Err("Ce skill est dans la corbeille du profil local; restaure-le d’abord.".into());
    }
    let composition = find_composition(&request.project_id, &request.composition_id)?;
    let target = match request.clip_id.as_deref() {
        Some(clip_id) => crate::editing_studio::clip_skill_target_context(&composition, clip_id)
            .ok_or_else(|| format!("Clip inconnu dans cette composition : {clip_id}."))?,
        None => SkillTargetContext::None,
    };
    let prompt = build_skill_copy_prompt(
        section,
        skill,
        &target,
        &request.project_id,
        request.playhead_us,
        &composition,
    );
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "read_only": true,
        "project_id": request.project_id,
        "composition_id": composition.composition_id,
        "composition_revision": composition.revision,
        "section": section_key(section),
        "skill_id": skill.id,
        "prompt": prompt,
    }))
}

pub fn edit(request_path: &str) -> Result<(), String> {
    let request: SkillEditRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "schema_version doit valoir {SCHEMA_VERSION} pour cette commande."
        ));
    }
    let section = parse_section(&request.section)?;
    let skill_id = || -> Result<&str, String> {
        request
            .skill_id
            .as_deref()
            .ok_or_else(|| "skill_id est obligatoire pour cette action.".to_owned())
    };
    let skill_input = || -> Result<SkillInput, String> {
        request
            .skill
            .as_ref()
            .map(skill_input_from)
            .ok_or_else(|| "skill est obligatoire pour cette action.".to_owned())
    };
    let result = match request.action {
        SkillEditAction::Create => {
            let created = create_skill(section, &skill_input()?)?;
            json!({"action": "create", "skill": created})
        }
        SkillEditAction::Update => {
            let updated = update_skill(section, skill_id()?, &skill_input()?)?;
            json!({"action": "update", "skill": updated})
        }
        SkillEditAction::SoftDelete => {
            let updated = soft_delete_skill(section, skill_id()?, true)?;
            json!({"action": "soft_delete", "soft_deleted_ids": updated})
        }
        SkillEditAction::Restore => {
            let updated = soft_delete_skill(section, skill_id()?, false)?;
            json!({"action": "restore", "soft_deleted_ids": updated})
        }
        SkillEditAction::RestoreAll => {
            restore_all_skills(section)?;
            json!({"action": "restore_all", "soft_deleted_ids": []})
        }
        SkillEditAction::HardDelete => {
            if !request.confirm {
                return Err(
                    "La suppression définitive exige confirm=true dans la requête JSON.".into(),
                );
            }
            hard_delete_skill(section, skill_id()?)?;
            json!({"action": "hard_delete", "skill_id": request.skill_id})
        }
    };
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "section": section_key(section),
        "result": result,
    }))
}

/// `skills delete` is a dry run unless `--confirm` is passed.
pub fn delete(section: &str, skill_id: &str, confirmed: bool) -> Result<(), String> {
    let section = parse_section(section)?;
    let snapshot = list_skills_section(section)?;
    let exists = snapshot.merged_skills.iter().any(|skill| skill.id == skill_id);
    if !exists {
        return Err(format!("Skill inconnu dans cette section : {skill_id}."));
    }
    if !confirmed {
        print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "read_only": true,
            "dry_run": true,
            "section": section_key(section),
            "skill_id": skill_id,
            "would_delete_permanently": true,
            "confirm_command": format!(
                "editing-studio skills delete {} {} --confirm",
                section_key(section),
                skill_id
            ),
        }))?;
        return Ok(());
    }
    hard_delete_skill(section, skill_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "section": section_key(section),
        "deleted_permanently": skill_id,
    }))
}

pub fn sync_agent_standard(
    dry_run: bool,
    section: Option<&str>,
    out_dir: Option<&str>,
) -> Result<(), String> {
    let section_filter = section.map(parse_section).transpose()?;
    let report = sync_agent_standard_skills(dry_run, section_filter, out_dir.map(Path::new))?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "read_only": dry_run,
        "report": report,
    }))
}

fn find_composition(project_id: &str, composition_id: &str) -> Result<Composition, String> {
    if project_id.trim().is_empty() || composition_id.trim().is_empty() {
        return Err("project_id et composition_id sont obligatoires.".into());
    }
    StudioStore::open()?
        .list_compositions(project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or_else(|| "La composition demandée n’existe pas dans ce projet.".to_owned())
}

fn section_key(section: SkillSection) -> &'static str {
    match section {
        SkillSection::TextMotion => "text_motion",
        SkillSection::VideoMontage => "video_montage",
        SkillSection::Audio => "audio",
        SkillSection::VisualResearch => "visual_research",
        SkillSection::WorkflowDelivery => "workflow_delivery",
    }
}

fn skill_input_from(input: &SkillRequestInput) -> SkillInput {
    SkillInput {
        name_fr: input.name_fr.clone(),
        category_fr: input.category_fr.clone(),
        summary_fr: input.summary_fr.clone(),
        intent_fr: input.intent_fr.clone(),
        use_when_fr: input.use_when_fr.clone(),
        not_when_fr: input.not_when_fr.clone(),
        entry_command: input.entry_command.clone(),
        prompt_template_fr: input.prompt_template_fr.clone(),
        markdown_guide: input.markdown_guide.clone(),
    }
}

fn section_summary(section: SkillSection) -> Result<Value, String> {
    let snapshot = list_skills_section(section)?;
    Ok(json!({
        "section": section_key(section),
        "count": snapshot.merged_skills.len(),
        "soft_deleted_ids": snapshot.soft_deleted_ids,
        "permanently_deleted_ids": snapshot.permanently_deleted_ids,
        "skills": snapshot.merged_skills.iter().map(|skill| json!({
            "id": skill.id,
            "name_fr": skill.name_fr,
            "category_fr": skill.category_fr,
            "is_user_managed": skill.is_user_managed,
            "soft_deleted": snapshot.soft_deleted_ids.contains(&skill.id),
        })).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_keys_round_trip_through_the_shared_parser() {
        for section in [
            SkillSection::TextMotion,
            SkillSection::VideoMontage,
            SkillSection::Audio,
            SkillSection::VisualResearch,
            SkillSection::WorkflowDelivery,
        ] {
            assert_eq!(parse_section(section_key(section)).unwrap(), section);
        }
        assert!(parse_section("inconnue").is_err());
    }

    #[test]
    fn skill_edit_actions_reject_unknown_values() {
        assert!(serde_json::from_str::<SkillEditAction>("\"delete\"").is_err());
        assert!(serde_json::from_str::<SkillEditAction>("\"hard_delete\"").is_ok());
    }
}
