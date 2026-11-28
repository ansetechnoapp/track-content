//! Live control of the Studio skill catalogue, trash and guides.
use super::{
    TrackContentApp, WorkspaceTab, app_state::EditingStudioUiState, Screen,
    editing_studio_skill_manager_ui::ensure_skill_catalogs_loaded,
};
use crate::agent_runtime::contract::{StudioSkillInput, StudioSkillsOperation};
use crate::editing_studio::SkillSection;

fn skill_input(input: &StudioSkillInput) -> crate::editing_studio::SkillInput {
    crate::editing_studio::SkillInput {
        name_fr: input.name_fr.clone(),
        category_fr: input.category_fr.clone(),
        summary_fr: input.summary_fr.clone(),
        intent_fr: input.intent_fr.clone(),
        use_when_fr: input.use_when_fr.clone(),
        prompt_template_fr: input.prompt_template_fr.clone(),
        markdown_guide: input.markdown_guide.clone(),
    }
}

fn guide_open(editor: &mut EditingStudioUiState, section: SkillSection) -> &mut Option<String> {
    match section {
        SkillSection::TextMotion => &mut editor.text_motion_skill_guide_open,
        SkillSection::VideoMontage => &mut editor.video_montage_skill_guide_open,
        SkillSection::Audio => &mut editor.audio_skill_guide_open,
        SkillSection::VisualResearch => &mut editor.visual_research_skill_guide_open,
    }
}

fn soft_deleted(editor: &mut EditingStudioUiState, section: SkillSection) -> &mut std::collections::BTreeSet<String> {
    match section {
        SkillSection::TextMotion => &mut editor.text_motion_skills_deleted,
        SkillSection::VideoMontage => &mut editor.video_montage_skills_deleted,
        SkillSection::Audio => &mut editor.audio_skills_deleted,
        SkillSection::VisualResearch => &mut editor.visual_research_skills_deleted,
    }
}

fn notice(editor: &mut EditingStudioUiState, section: SkillSection, message: String) {
    match section {
        SkillSection::TextMotion => editor.text_motion_skill_copied_notice = Some(message),
        SkillSection::VideoMontage => editor.video_montage_skill_copied_notice = Some(message),
        SkillSection::Audio => editor.audio_skill_copied_notice = Some(message),
        SkillSection::VisualResearch => editor.visual_research_skill_copied_notice = Some(message),
    }
}

fn reload_catalogs(editor: &mut EditingStudioUiState) -> Result<(), String> {
    editor.skill_catalogs = crate::editing_studio::load_skill_catalogs()?;
    editor.skill_catalogs_loaded = true;
    editor.skill_catalogs_load_error = None;
    Ok(())
}

pub(super) fn apply(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioSkillsOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let editor = &mut app.workspaces.editing_studio_ui;
    ensure_skill_catalogs_loaded(editor);
    if let Some(error) = editor.skill_catalogs_load_error.clone() {
        return Err(format!("Le catalogue local des skills est indisponible : {error}"));
    }
    match operation {
        StudioSkillsOperation::OpenGuide { section, skill_id } => {
            let snapshot = crate::editing_studio::list_skills_section(*section)?;
            if !snapshot.merged_skills.iter().any(|skill| skill.id == *skill_id) {
                return Err(format!("Skill inconnu dans cette section : {skill_id}."));
            }
            *guide_open(editor, *section) = Some(skill_id.clone());
        }
        StudioSkillsOperation::CloseGuide {} => {
            editor.text_motion_skill_guide_open = None;
            editor.video_montage_skill_guide_open = None;
            editor.audio_skill_guide_open = None;
            editor.visual_research_skill_guide_open = None;
        }
        StudioSkillsOperation::SetSoftDeleted {
            section,
            skill_id,
            deleted,
        } => {
            let updated = crate::editing_studio::soft_delete_skill(*section, skill_id, *deleted)?;
            *soft_deleted(editor, *section) = updated;
            if *deleted {
                *guide_open(editor, *section) = None;
            }
        }
        StudioSkillsOperation::RestoreAll { section } => {
            crate::editing_studio::restore_all_skills(*section)?;
            soft_deleted(editor, *section).clear();
            notice(
                editor,
                *section,
                "Toutes les cartes supprimées ont été restaurées.".into(),
            );
        }
        StudioSkillsOperation::Create { section, skill } => {
            let created = crate::editing_studio::create_skill(*section, &skill_input(skill))?;
            reload_catalogs(editor)?;
            notice(
                editor,
                *section,
                format!("Skill « {} » enregistré.", created.name_fr),
            );
        }
        StudioSkillsOperation::Update { section, id, skill } => {
            let updated =
                crate::editing_studio::update_skill(*section, id, &skill_input(skill))?;
            reload_catalogs(editor)?;
            notice(
                editor,
                *section,
                format!("Skill « {} » mis à jour.", updated.name_fr),
            );
        }
        StudioSkillsOperation::HardDelete {
            section,
            id,
            confirm,
        } => {
            if !confirm {
                return Err(
                    "La suppression définitive exige confirm=true dans la commande live.".into(),
                );
            }
            crate::editing_studio::hard_delete_skill(*section, id)?;
            reload_catalogs(editor)?;
            *guide_open(editor, *section) = None;
            notice(
                editor,
                *section,
                "Skill supprimé définitivement du profil local.".into(),
            );
        }
    }
    editor.skill_soft_delete_error = None;
    app.open_or_focus_tab(WorkspaceTab::for_screen(Screen::EditingStudio));
    Ok(())
}
