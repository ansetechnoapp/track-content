use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::audio_skills::audio_skills_catalog;
use super::text_motion_templates::{motion_skills_catalog, MotionSkillItem};
use super::video_montage_skills::video_montage_skills_catalog;
use super::visual_research_skills::visual_research_skills_catalog;
use super::workflow_delivery_skills::workflow_delivery_skills_catalog;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalSkillHint {
    pub id: String,
    pub section: String,
    pub name_fr: String,
    pub summary_fr: String,
    pub use_when_fr: String,
    #[serde(default)]
    pub not_when_fr: String,
    #[serde(default)]
    pub entry_command: String,
}

pub(crate) const SKILL_CATALOGS_SETTING_KEY: &str = "editing_studio_skill_catalogs_v1";
pub(crate) const TEXT_MOTION_SKILLS_DELETED_KEY: &str = "editing_studio_text_motion_skills_deleted";
pub(crate) const VIDEO_MONTAGE_SKILLS_DELETED_KEY: &str =
    "editing_studio_video_montage_skills_deleted";
pub(crate) const AUDIO_SKILLS_DELETED_KEY: &str = "editing_studio_audio_skills_deleted";
pub(crate) const VISUAL_RESEARCH_SKILLS_DELETED_KEY: &str =
    "editing_studio_visual_research_skills_deleted";
pub(crate) const WORKFLOW_DELIVERY_SKILLS_DELETED_KEY: &str =
    "editing_studio_workflow_delivery_skills_deleted";
const RETIRED_SKILL_IDS: &[&str] = &["voicebooking_voiceover"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SkillSection {
    TextMotion,
    VideoMontage,
    Audio,
    VisualResearch,
    WorkflowDelivery,
}

pub(crate) fn all_skill_sections() -> [(SkillSection, &'static str); 5] {
    [
        (SkillSection::TextMotion, "text_motion"),
        (SkillSection::VideoMontage, "video_montage"),
        (SkillSection::Audio, "audio"),
        (SkillSection::VisualResearch, "visual_research"),
        (SkillSection::WorkflowDelivery, "workflow_delivery"),
    ]
}

impl SkillSection {
    pub(crate) fn soft_deleted_setting_key(self) -> &'static str {
        match self {
            Self::TextMotion => TEXT_MOTION_SKILLS_DELETED_KEY,
            Self::VideoMontage => VIDEO_MONTAGE_SKILLS_DELETED_KEY,
            Self::Audio => AUDIO_SKILLS_DELETED_KEY,
            Self::VisualResearch => VISUAL_RESEARCH_SKILLS_DELETED_KEY,
            Self::WorkflowDelivery => WORKFLOW_DELIVERY_SKILLS_DELETED_KEY,
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TextMotion => "Texte & motion design",
            Self::VideoMontage => "Montage vidéo",
            Self::Audio => "Audio & voix",
            Self::VisualResearch => "Visuels & recherche média",
            Self::WorkflowDelivery => "Gouvernance & livraison",
        }
    }

    fn allows_skill_id(self, id: &str) -> bool {
        if RETIRED_SKILL_IDS.contains(&id) {
            return false;
        }
        match id {
            // These built-ins belong to one Studio window, including when older
            // profile settings still contain a copy in another section.
            "audio_expressive_tags" => self == Self::TextMotion,
            "ypp_retention_anti_slop_audit"
            | "skill_postmortem_evolution"
            | "organic_affiliate_sponsor_slot"
            | "thumbnail_studio_subject_cutout"
            | "niche_bootstrap_factory" => self == Self::WorkflowDelivery,
            _ => true,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SkillCatalogData {
    #[serde(default)]
    pub(crate) custom: BTreeMap<String, MotionSkillItem>,
    #[serde(default)]
    pub(crate) overrides: BTreeMap<String, MotionSkillItem>,
    #[serde(default)]
    pub(crate) permanently_deleted: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct SkillCatalogsState {
    #[serde(default)]
    text_motion: SkillCatalogData,
    #[serde(default)]
    video_montage: SkillCatalogData,
    #[serde(default)]
    audio: SkillCatalogData,
    #[serde(default)]
    visual_research: SkillCatalogData,
    #[serde(default)]
    workflow_delivery: SkillCatalogData,
}

impl SkillCatalogsState {
    fn remove_retired_skills(&mut self) -> bool {
        let mut removed = false;
        for (section, _) in all_skill_sections() {
            let catalog = self.section_mut(section);
            for retired_id in RETIRED_SKILL_IDS {
                removed |= catalog.custom.remove(*retired_id).is_some();
                removed |= catalog.overrides.remove(*retired_id).is_some();
                removed |= catalog.permanently_deleted.remove(*retired_id);
            }
            let custom_len = catalog.custom.len();
            catalog
                .custom
                .retain(|_, skill| !RETIRED_SKILL_IDS.contains(&skill.id.as_str()));
            removed |= catalog.custom.len() != custom_len;
            let overrides_len = catalog.overrides.len();
            catalog
                .overrides
                .retain(|_, skill| !RETIRED_SKILL_IDS.contains(&skill.id.as_str()));
            removed |= catalog.overrides.len() != overrides_len;
        }
        removed
    }

    pub(crate) fn section(&self, section: SkillSection) -> &SkillCatalogData {
        match section {
            SkillSection::TextMotion => &self.text_motion,
            SkillSection::VideoMontage => &self.video_montage,
            SkillSection::Audio => &self.audio,
            SkillSection::VisualResearch => &self.visual_research,
            SkillSection::WorkflowDelivery => &self.workflow_delivery,
        }
    }

    pub(crate) fn section_mut(&mut self, section: SkillSection) -> &mut SkillCatalogData {
        match section {
            SkillSection::TextMotion => &mut self.text_motion,
            SkillSection::VideoMontage => &mut self.video_montage,
            SkillSection::Audio => &mut self.audio,
            SkillSection::VisualResearch => &mut self.visual_research,
            SkillSection::WorkflowDelivery => &mut self.workflow_delivery,
        }
    }

    pub(crate) fn merge(
        &self,
        section: SkillSection,
        base: Vec<MotionSkillItem>,
    ) -> Vec<MotionSkillItem> {
        let saved = self.section(section);
        let mut merged = Vec::with_capacity(base.len() + saved.custom.len());

        for skill in base {
            if !section.allows_skill_id(&skill.id) || saved.permanently_deleted.contains(&skill.id)
            {
                continue;
            }
            if let Some(override_skill) = saved
                .overrides
                .get(&skill.id)
                .filter(|override_skill| section.allows_skill_id(&override_skill.id))
            {
                merged.push(override_skill.clone());
            } else {
                merged.push(skill);
            }
        }

        for (id, skill) in &saved.overrides {
            if section.allows_skill_id(id)
                && section.allows_skill_id(&skill.id)
                && !saved.permanently_deleted.contains(id)
                && !merged.iter().any(|existing| &existing.id == id)
            {
                merged.push(skill.clone());
            }
        }

        for (id, skill) in &saved.custom {
            if section.allows_skill_id(id)
                && section.allows_skill_id(&skill.id)
                && !saved.permanently_deleted.contains(id)
                && !merged.iter().any(|existing| &existing.id == id)
            {
                merged.push(skill.clone());
            }
        }

        merged
    }

    pub(crate) fn upsert(
        &mut self,
        section: SkillSection,
        base: &[MotionSkillItem],
        mut skill: MotionSkillItem,
    ) {
        if !section.allows_skill_id(&skill.id) {
            return;
        }

        let data = self.section_mut(section);
        skill.is_user_managed = true;
        data.permanently_deleted.remove(&skill.id);

        if base.iter().any(|item| item.id == skill.id) || data.overrides.contains_key(&skill.id) {
            data.custom.remove(&skill.id);
            data.overrides.insert(skill.id.clone(), skill);
        } else {
            data.overrides.remove(&skill.id);
            data.custom.insert(skill.id.clone(), skill);
        }
    }

    pub(crate) fn permanently_delete(
        &mut self,
        section: SkillSection,
        base: &[MotionSkillItem],
        id: &str,
    ) {
        let data = self.section_mut(section);
        let was_override = data.overrides.contains_key(id);
        data.custom.remove(id);
        data.overrides.remove(id);

        if was_override || base.iter().any(|item| item.id == id) {
            // Embedded and filesystem-discovered presets stay in the package; this durable
            // profile tombstone keeps them out of the user's catalogue across app updates.
            data.permanently_deleted.insert(id.to_owned());
        } else {
            data.permanently_deleted.remove(id);
        }
    }
}

pub(crate) fn load_skill_catalogs() -> Result<SkillCatalogsState, String> {
    let mut database = crate::storage::Database::open()?;
    match database.setting_value(SKILL_CATALOGS_SETTING_KEY)? {
        Some(value) => {
            let mut catalogs: SkillCatalogsState =
                serde_json::from_value(value).map_err(|error| {
                    format!("Le catalogue local des skills est illisible : {error}")
                })?;
            if catalogs.remove_retired_skills() {
                let value = serde_json::to_value(&catalogs).map_err(|error| {
                    format!("Impossible de sérialiser le catalogue local des skills : {error}")
                })?;
                database.set_setting_value(SKILL_CATALOGS_SETTING_KEY, &value)?;
            }
            Ok(catalogs)
        }
        None => Ok(SkillCatalogsState::default()),
    }
}

pub(crate) fn save_skill_catalogs(state: &SkillCatalogsState) -> Result<(), String> {
    let value = serde_json::to_value(state)
        .map_err(|error| format!("Impossible de sérialiser le catalogue des skills : {error}"))?;
    crate::storage::Database::open()?.set_setting_value(SKILL_CATALOGS_SETTING_KEY, &value)
}

pub(crate) fn find_global_skill_hint(skill_id: &str) -> Option<GlobalSkillHint> {
    let needle = skill_id.trim();
    if needle.is_empty() {
        return None;
    }
    let state = load_skill_catalogs().unwrap_or_default();
    let sections = [
        (SkillSection::TextMotion, "text_motion", motion_skills_catalog()),
        (SkillSection::VideoMontage, "video_montage", video_montage_skills_catalog()),
        (SkillSection::Audio, "audio", audio_skills_catalog()),
        (
            SkillSection::VisualResearch,
            "visual_research",
            visual_research_skills_catalog(),
        ),
        (
            SkillSection::WorkflowDelivery,
            "workflow_delivery",
            workflow_delivery_skills_catalog(),
        ),
    ];
    for (section, section_key, base) in sections {
        for item in state.merge(section, base) {
            if item.id.eq_ignore_ascii_case(needle) {
                return Some(GlobalSkillHint {
                    id: item.id,
                    section: section_key.to_owned(),
                    name_fr: item.name_fr,
                    summary_fr: item.summary_fr,
                    use_when_fr: item.use_when_fr,
                    not_when_fr: item.not_when_fr,
                    entry_command: item.entry_command,
                });
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_skill(id: &str, name: &str) -> MotionSkillItem {
        MotionSkillItem {
            id: id.to_owned(),
            name_fr: name.to_owned(),
            category_fr: "Test".to_owned(),
            summary_fr: "Résumé".to_owned(),
            intent_fr: "Intention".to_owned(),
            use_when_fr: "Quand".to_owned(),
            not_when_fr: String::new(),
            entry_command: String::new(),
            prompt_template_fr: "Prompt".to_owned(),
            markdown_guide: "Guide".to_owned(),
            json_filename: format!("{id}.json"),
            md_filename: format!("{id}.md"),
            is_user_managed: false,
        }
    }

    #[test]
    fn custom_skill_is_added_and_persistently_removed_from_catalog_state() {
        let base = vec![sample_skill("builtin", "Intégré")];
        let mut state = SkillCatalogsState::default();
        state.upsert(
            SkillSection::Audio,
            &base,
            sample_skill("custom_1", "Mon skill"),
        );

        let merged = state.merge(SkillSection::Audio, base.clone());
        assert_eq!(merged.len(), 2);
        assert!(
            merged
                .iter()
                .any(|item| item.id == "custom_1" && item.is_user_managed)
        );

        state.permanently_delete(SkillSection::Audio, &base, "custom_1");
        let merged = state.merge(SkillSection::Audio, base);
        assert_eq!(merged.len(), 1);
        assert!(!merged.iter().any(|item| item.id == "custom_1"));
    }

    #[test]
    fn built_in_skill_ids_are_owned_by_one_window() {
        let catalogs = [
            (
                SkillSection::TextMotion,
                crate::editing_studio::motion_skills_catalog(),
            ),
            (
                SkillSection::VideoMontage,
                crate::editing_studio::video_montage_skills_catalog(),
            ),
            (
                SkillSection::Audio,
                crate::editing_studio::audio_skills_catalog(),
            ),
            (
                SkillSection::VisualResearch,
                crate::editing_studio::visual_research_skills_catalog(),
            ),
            (
                SkillSection::WorkflowDelivery,
                crate::editing_studio::workflow_delivery_skills_catalog(),
            ),
        ];
        let mut owners = BTreeMap::new();

        for (section, skills) in catalogs {
            for skill in skills {
                assert!(
                    section.allows_skill_id(&skill.id),
                    "{} is not owned by {}",
                    skill.id,
                    section.label()
                );
                assert!(
                    owners.insert(skill.id.clone(), section).is_none(),
                    "{} appears in more than one built-in catalog",
                    skill.id
                );
            }
        }
    }

    #[test]
    fn audio_merge_hides_legacy_text_skill_copies() {
        let base = vec![
            sample_skill("audio_native", "Skill audio"),
            sample_skill("audio_expressive_tags", "Copie texte"),
        ];
        let mut state = SkillCatalogsState::default();
        let audio = state.section_mut(SkillSection::Audio);
        audio.overrides.insert(
            "audio_expressive_tags".into(),
            sample_skill("audio_expressive_tags", "Ancienne copie texte modifiée"),
        );
        let merged = state.merge(SkillSection::Audio, base);

        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id, "audio_native");
    }

    #[test]
    fn foreign_skill_ids_stay_out_of_every_non_owner_catalog() {
        let cases = [
            (
                SkillSection::VideoMontage,
                "video_native",
                "audio_expressive_tags",
            ),
            (SkillSection::Audio, "audio_native", "audio_expressive_tags"),
        ];

        for (section, local_id, foreign_id) in cases {
            let local_skill = sample_skill(local_id, "Skill local");
            let foreign_skill = sample_skill(foreign_id, "Skill étranger");
            let mut state = SkillCatalogsState::default();
            let saved = state.section_mut(section);
            saved
                .overrides
                .insert(local_id.to_owned(), foreign_skill.clone());
            saved
                .overrides
                .insert(foreign_id.to_owned(), foreign_skill.clone());
            saved.custom.insert(foreign_id.to_owned(), foreign_skill);

            let merged = state.merge(
                section,
                vec![local_skill, sample_skill(foreign_id, "Base étranger")],
            );

            assert_eq!(merged.len(), 1, "foreign skill leaked into {section:?}");
            assert_eq!(
                merged[0].id, local_id,
                "wrong skill remained in {section:?}"
            );
        }
    }

    #[test]
    fn edited_builtin_is_overridden_and_permanently_hidden() {
        let base = vec![sample_skill("builtin", "Nom d'origine")];
        let mut state = SkillCatalogsState::default();
        state.upsert(
            SkillSection::TextMotion,
            &base,
            sample_skill("builtin", "Nom modifié"),
        );

        let merged = state.merge(SkillSection::TextMotion, base.clone());
        assert_eq!(merged[0].name_fr, "Nom modifié");
        assert!(merged[0].is_user_managed);

        state.permanently_delete(SkillSection::TextMotion, &base, "builtin");
        assert!(state.merge(SkillSection::TextMotion, base).is_empty());
    }

    #[test]
    fn catalog_customizations_round_trip_through_json_settings() {
        let base = vec![
            sample_skill("edited", "Nom d'origine"),
            sample_skill("removed", "Skill retiré"),
        ];
        let mut state = SkillCatalogsState::default();
        state.upsert(
            SkillSection::VideoMontage,
            &base,
            sample_skill("edited", "Nom enregistré"),
        );
        state.permanently_delete(SkillSection::VideoMontage, &base, "removed");
        state.upsert(
            SkillSection::VideoMontage,
            &base,
            sample_skill("custom_1", "Skill créé"),
        );

        let serialized = serde_json::to_value(&state).expect("catalog state should serialize");
        let loaded: SkillCatalogsState =
            serde_json::from_value(serialized).expect("catalog state should deserialize");
        let merged = loaded.merge(SkillSection::VideoMontage, base);

        assert_eq!(merged.len(), 2);
        assert!(merged.iter().any(|skill| skill.name_fr == "Nom enregistré"));
        assert!(merged.iter().any(|skill| skill.name_fr == "Skill créé"));
        assert!(!merged.iter().any(|skill| skill.id == "removed"));
    }

    #[test]
    fn find_global_skill_hint_resolves_builtin_tools() {
        let broll = find_global_skill_hint("broll_insert").expect("broll_insert should exist");
        assert_eq!(broll.section, "video_montage");
        assert!(!broll.name_fr.is_empty());

        let lufs = find_global_skill_hint("audio_normalization_lufs")
            .expect("audio_normalization_lufs should exist");
        assert_eq!(lufs.section, "audio");
        assert!(!lufs.name_fr.is_empty());

        let ypp = find_global_skill_hint("ypp_retention_anti_slop_audit")
            .expect("ypp_retention_anti_slop_audit should exist");
        assert_eq!(ypp.section, "workflow_delivery");
        assert!(!ypp.entry_command.is_empty());

        assert!(find_global_skill_hint("inexistant").is_none());
    }

    #[test]
    fn legacy_video_montage_override_for_workflow_skill_is_filtered() {
        let mut state = SkillCatalogsState::default();
        state.section_mut(SkillSection::VideoMontage).overrides.insert(
            "ypp_retention_anti_slop_audit".to_owned(),
            sample_skill("ypp_retention_anti_slop_audit", "Ancien override"),
        );
        let merged = state.merge(
            SkillSection::VideoMontage,
            crate::editing_studio::video_montage_skills_catalog(),
        );
        assert!(
            !merged
                .iter()
                .any(|s| s.id == "ypp_retention_anti_slop_audit")
        );
    }
}
