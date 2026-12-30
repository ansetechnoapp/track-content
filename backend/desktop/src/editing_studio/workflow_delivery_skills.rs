use serde::Deserialize;

use super::text_motion_templates::MotionSkillItem;

const SKILL_YPP_RETENTION_JSON: &str =
    include_str!("../../resources/editing-studio/workflow-skills/ypp_retention_anti_slop_audit.json");
const SKILL_YPP_RETENTION_MD: &str =
    include_str!("../../resources/editing-studio/workflow-skills/ypp_retention_anti_slop_audit.md");

const SKILL_POSTMORTEM_JSON: &str =
    include_str!("../../resources/editing-studio/workflow-skills/skill_postmortem_evolution.json");
const SKILL_POSTMORTEM_MD: &str =
    include_str!("../../resources/editing-studio/workflow-skills/skill_postmortem_evolution.md");

const SKILL_ORGANIC_SPONSOR_JSON: &str =
    include_str!("../../resources/editing-studio/workflow-skills/organic_affiliate_sponsor_slot.json");
const SKILL_ORGANIC_SPONSOR_MD: &str =
    include_str!("../../resources/editing-studio/workflow-skills/organic_affiliate_sponsor_slot.md");

const SKILL_THUMBNAIL_STUDIO_JSON: &str =
    include_str!("../../resources/editing-studio/workflow-skills/thumbnail_studio_subject_cutout.json");
const SKILL_THUMBNAIL_STUDIO_MD: &str =
    include_str!("../../resources/editing-studio/workflow-skills/thumbnail_studio_subject_cutout.md");

const SKILL_NICHE_BOOTSTRAP_FACTORY_JSON: &str =
    include_str!("../../resources/editing-studio/workflow-skills/niche_bootstrap_factory.json");
const SKILL_NICHE_BOOTSTRAP_FACTORY_MD: &str =
    include_str!("../../resources/editing-studio/workflow-skills/niche_bootstrap_factory.md");

const SKILL_CLOUD_VISION_AUDIT_JSON: &str =
    include_str!("../../resources/editing-studio/workflow-skills/cloud_vision_inspiration_audit.json");
const SKILL_CLOUD_VISION_AUDIT_MD: &str =
    include_str!("../../resources/editing-studio/workflow-skills/cloud_vision_inspiration_audit.md");

#[derive(Deserialize)]
struct RawSkillJson {
    id: String,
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
}

pub(crate) fn workflow_delivery_skills_catalog() -> Vec<MotionSkillItem> {
    let embedded = [
        (
            SKILL_YPP_RETENTION_JSON,
            SKILL_YPP_RETENTION_MD,
            "ypp_retention_anti_slop_audit.json",
            "ypp_retention_anti_slop_audit.md",
        ),
        (
            SKILL_POSTMORTEM_JSON,
            SKILL_POSTMORTEM_MD,
            "skill_postmortem_evolution.json",
            "skill_postmortem_evolution.md",
        ),
        (
            SKILL_ORGANIC_SPONSOR_JSON,
            SKILL_ORGANIC_SPONSOR_MD,
            "organic_affiliate_sponsor_slot.json",
            "organic_affiliate_sponsor_slot.md",
        ),
        (
            SKILL_THUMBNAIL_STUDIO_JSON,
            SKILL_THUMBNAIL_STUDIO_MD,
            "thumbnail_studio_subject_cutout.json",
            "thumbnail_studio_subject_cutout.md",
        ),
        (
            SKILL_NICHE_BOOTSTRAP_FACTORY_JSON,
            SKILL_NICHE_BOOTSTRAP_FACTORY_MD,
            "niche_bootstrap_factory.json",
            "niche_bootstrap_factory.md",
        ),
        (
            SKILL_CLOUD_VISION_AUDIT_JSON,
            SKILL_CLOUD_VISION_AUDIT_MD,
            "cloud_vision_inspiration_audit.json",
            "cloud_vision_inspiration_audit.md",
        ),
    ];
    let mut skills = Vec::new();
    for (json_str, md_str, json_name, md_name) in embedded {
        if let Ok(raw) = serde_json::from_str::<RawSkillJson>(json_str) {
            skills.push(MotionSkillItem {
                id: raw.id,
                name_fr: raw.name_fr,
                category_fr: raw.category_fr,
                summary_fr: raw.summary_fr,
                intent_fr: raw.intent_fr,
                use_when_fr: raw.use_when_fr,
                not_when_fr: raw.not_when_fr,
                entry_command: raw.entry_command,
                prompt_template_fr: raw.prompt_template_fr,
                markdown_guide: md_str.to_string(),
                json_filename: json_name.to_string(),
                md_filename: md_name.to_string(),
                is_user_managed: false,
            });
        }
    }
    if let Ok(entries) = std::fs::read_dir("resources/editing-studio/workflow-skills").or_else(|_| {
        std::fs::read_dir("backend/desktop/resources/editing-studio/workflow-skills")
    }) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if skills.iter().any(|s| s.id == stem) {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path)
                    && let Ok(raw) = serde_json::from_str::<RawSkillJson>(&content)
                {
                    let md_path = path.with_extension("md");
                    let md_content = std::fs::read_to_string(&md_path).unwrap_or_default();
                    skills.push(MotionSkillItem {
                        id: raw.id,
                        name_fr: raw.name_fr,
                        category_fr: raw.category_fr,
                        summary_fr: raw.summary_fr,
                        intent_fr: raw.intent_fr,
                        use_when_fr: raw.use_when_fr,
                        not_when_fr: raw.not_when_fr,
                        entry_command: raw.entry_command,
                        prompt_template_fr: raw.prompt_template_fr,
                        markdown_guide: md_content,
                        json_filename: format!("{stem}.json"),
                        md_filename: format!("{stem}.md"),
                        is_user_managed: false,
                    });
                }
            }
        }
    }
    skills
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn niche_bootstrap_factory_is_the_fifth_workflow_delivery_skill() {
        let workflow_skills = workflow_delivery_skills_catalog();
        assert_eq!(workflow_skills.len(), 6);
        let factory = workflow_skills
            .iter()
            .find(|skill| skill.id == "niche_bootstrap_factory")
            .expect("niche bootstrap factory skill");
        assert_eq!(
            factory.entry_command,
            "niche-forge bootstrap <niche-pack.json>"
        );
        assert!(factory.markdown_guide.len() >= 1_800);

        let vision = workflow_skills
            .iter()
            .find(|skill| skill.id == "cloud_vision_inspiration_audit")
            .expect("cloud vision inspiration audit skill");
        assert_eq!(vision.entry_command, "vision ensure <request.json>");

        let total = crate::editing_studio::motion_skills_catalog().len()
            + crate::editing_studio::video_montage_skills_catalog().len()
            + crate::editing_studio::audio_skills_catalog().len()
            + crate::editing_studio::visual_research_skills_catalog().len()
            + workflow_skills.len();
        assert_eq!(total, 42);
    }
}
