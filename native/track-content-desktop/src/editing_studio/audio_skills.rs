use serde::Deserialize;

use super::text_motion_templates::MotionSkillItem;

const SKILL_VOICEBOOKING_VOICEOVER_JSON: &str =
    include_str!("../../resources/editing-studio/audio-skills/voicebooking_voiceover.json");
const SKILL_VOICEBOOKING_VOICEOVER_MD: &str =
    include_str!("../../resources/editing-studio/audio-skills/voicebooking_voiceover.md");

const SKILL_AUDIO_DUCKING_AUTO_JSON: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_ducking_auto.json");
const SKILL_AUDIO_DUCKING_AUTO_MD: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_ducking_auto.md");

const SKILL_AUDIO_SILENCE_CLEANER_JSON: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_silence_cleaner.json");
const SKILL_AUDIO_SILENCE_CLEANER_MD: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_silence_cleaner.md");

const SKILL_AUDIO_SFX_PLACEMENT_JSON: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_sfx_placement.json");
const SKILL_AUDIO_SFX_PLACEMENT_MD: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_sfx_placement.md");

const SKILL_AUDIO_NORMALIZATION_LUFS_JSON: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_normalization_lufs.json");
const SKILL_AUDIO_NORMALIZATION_LUFS_MD: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_normalization_lufs.md");

const SKILL_AUDIO_EXPRESSIVE_TAGS_JSON: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_expressive_tags.json");
const SKILL_AUDIO_EXPRESSIVE_TAGS_MD: &str =
    include_str!("../../resources/editing-studio/audio-skills/audio_expressive_tags.md");

#[derive(Deserialize)]
struct RawSkillJson {
    id: String,
    name_fr: String,
    category_fr: String,
    summary_fr: String,
    intent_fr: String,
    use_when_fr: String,
    prompt_template_fr: String,
}

pub(crate) fn audio_skills_catalog() -> Vec<MotionSkillItem> {
    let embedded = [
        (
            SKILL_VOICEBOOKING_VOICEOVER_JSON,
            SKILL_VOICEBOOKING_VOICEOVER_MD,
            "voicebooking_voiceover.json",
            "voicebooking_voiceover.md",
        ),
        (
            SKILL_AUDIO_DUCKING_AUTO_JSON,
            SKILL_AUDIO_DUCKING_AUTO_MD,
            "audio_ducking_auto.json",
            "audio_ducking_auto.md",
        ),
        (
            SKILL_AUDIO_SILENCE_CLEANER_JSON,
            SKILL_AUDIO_SILENCE_CLEANER_MD,
            "audio_silence_cleaner.json",
            "audio_silence_cleaner.md",
        ),
        (
            SKILL_AUDIO_SFX_PLACEMENT_JSON,
            SKILL_AUDIO_SFX_PLACEMENT_MD,
            "audio_sfx_placement.json",
            "audio_sfx_placement.md",
        ),
        (
            SKILL_AUDIO_NORMALIZATION_LUFS_JSON,
            SKILL_AUDIO_NORMALIZATION_LUFS_MD,
            "audio_normalization_lufs.json",
            "audio_normalization_lufs.md",
        ),
        (
            SKILL_AUDIO_EXPRESSIVE_TAGS_JSON,
            SKILL_AUDIO_EXPRESSIVE_TAGS_MD,
            "audio_expressive_tags.json",
            "audio_expressive_tags.md",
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
                prompt_template_fr: raw.prompt_template_fr,
                markdown_guide: md_str.to_string(),
                json_filename: json_name.to_string(),
                md_filename: md_name.to_string(),
            });
        }
    }
    if let Ok(entries) = std::fs::read_dir("resources/editing-studio/audio-skills").or_else(|_| {
        std::fs::read_dir("native/track-content-desktop/resources/editing-studio/audio-skills")
    }) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if skills.iter().any(|s| s.id == stem) {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path) {
                    if let Ok(raw) = serde_json::from_str::<RawSkillJson>(&content) {
                        let md_path = path.with_extension("md");
                        let md_content = std::fs::read_to_string(&md_path).unwrap_or_default();
                        skills.push(MotionSkillItem {
                            id: raw.id,
                            name_fr: raw.name_fr,
                            category_fr: raw.category_fr,
                            summary_fr: raw.summary_fr,
                            intent_fr: raw.intent_fr,
                            use_when_fr: raw.use_when_fr,
                            prompt_template_fr: raw.prompt_template_fr,
                            markdown_guide: md_content,
                            json_filename: format!("{stem}.json"),
                            md_filename: format!("{stem}.md"),
                        });
                    }
                }
            }
        }
    }
    skills
}

#[cfg(test)]
mod audio_skills_tests {
    use super::*;

    #[test]
    fn audio_skills_catalog_loads_all_skills() {
        let skills = audio_skills_catalog();
        assert_eq!(skills.len(), 6);

        let ids: Vec<&str> = skills.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"voicebooking_voiceover"));
        assert!(ids.contains(&"audio_ducking_auto"));
        assert!(ids.contains(&"audio_silence_cleaner"));
        assert!(ids.contains(&"audio_sfx_placement"));
        assert!(ids.contains(&"audio_normalization_lufs"));
        assert!(ids.contains(&"audio_expressive_tags"));

        for s in &skills {
            assert!(!s.name_fr.is_empty());
            assert!(!s.category_fr.is_empty());
            assert!(!s.summary_fr.is_empty());
            assert!(!s.prompt_template_fr.is_empty());
            assert!(!s.markdown_guide.is_empty());
        }

        let voicebooking = skills
            .iter()
            .find(|s| s.id == "voicebooking_voiceover")
            .unwrap();
        assert!(voicebooking.markdown_guide.contains("VoiceBooking"));
        assert!(voicebooking.markdown_guide.to_lowercase().contains("guy"));
        assert!(voicebooking.markdown_guide.to_lowercase().contains("lucile"));
    }
}
