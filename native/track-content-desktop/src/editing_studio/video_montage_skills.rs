use serde::Deserialize;

use super::text_motion_templates::MotionSkillItem;

const SKILL_JUMP_CUT_SILENCE_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/jump_cut_silence.json");
const SKILL_JUMP_CUT_SILENCE_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/jump_cut_silence.md");

const SKILL_BROLL_INSERT_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/broll_insert.json");
const SKILL_BROLL_INSERT_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/broll_insert.md");

const SKILL_WEBGL2_TRANSITIONS_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/webgl2_transitions_luts_grade.json");
const SKILL_WEBGL2_TRANSITIONS_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/webgl2_transitions_luts_grade.md");
const SKILL_SUBJECT_MASK_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/subject_mask_behind_reframe.json");
const SKILL_SUBJECT_MASK_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/subject_mask_behind_reframe.md");
const SKILL_STUDIO_CATALOG_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/studio_catalog_subprojects_intellisearch.json");
const SKILL_STUDIO_CATALOG_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/studio_catalog_subprojects_intellisearch.md");

const SKILL_PUNCH_IN_ZOOM_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/punch_in_zoom.json");
const SKILL_PUNCH_IN_ZOOM_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/punch_in_zoom.md");

const SKILL_SPLIT_SCREEN_AB_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/split_screen_ab.json");
const SKILL_SPLIT_SCREEN_AB_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/split_screen_ab.md");

const SKILL_SPEED_RAMP_FREEZE_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/speed_ramp_freeze.json");
const SKILL_SPEED_RAMP_FREEZE_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/speed_ramp_freeze.md");

const SKILL_MATCH_CUT_TRANSITION_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/match_cut_transition.json");
const SKILL_MATCH_CUT_TRANSITION_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/match_cut_transition.md");

const SKILL_FRAME_DESIGN_PARALLAX_JSON: &str =
    include_str!("../../resources/editing-studio/video-skills/frame_design_parallax_studio.json");
const SKILL_FRAME_DESIGN_PARALLAX_MD: &str =
    include_str!("../../resources/editing-studio/video-skills/frame_design_parallax_studio.md");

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

pub(crate) fn video_montage_skills_catalog() -> Vec<MotionSkillItem> {
    let embedded = [
        (
            SKILL_JUMP_CUT_SILENCE_JSON,
            SKILL_JUMP_CUT_SILENCE_MD,
            "jump_cut_silence.json",
            "jump_cut_silence.md",
        ),
        (
            SKILL_BROLL_INSERT_JSON,
            SKILL_BROLL_INSERT_MD,
            "broll_insert.json",
            "broll_insert.md",
        ),
        (
            SKILL_WEBGL2_TRANSITIONS_JSON,
            SKILL_WEBGL2_TRANSITIONS_MD,
            "webgl2_transitions_luts_grade.json",
            "webgl2_transitions_luts_grade.md",
        ),
        (
            SKILL_SUBJECT_MASK_JSON,
            SKILL_SUBJECT_MASK_MD,
            "subject_mask_behind_reframe.json",
            "subject_mask_behind_reframe.md",
        ),
        (
            SKILL_STUDIO_CATALOG_JSON,
            SKILL_STUDIO_CATALOG_MD,
            "studio_catalog_subprojects_intellisearch.json",
            "studio_catalog_subprojects_intellisearch.md",
        ),
        (
            SKILL_PUNCH_IN_ZOOM_JSON,
            SKILL_PUNCH_IN_ZOOM_MD,
            "punch_in_zoom.json",
            "punch_in_zoom.md",
        ),
        (
            SKILL_SPLIT_SCREEN_AB_JSON,
            SKILL_SPLIT_SCREEN_AB_MD,
            "split_screen_ab.json",
            "split_screen_ab.md",
        ),
        (
            SKILL_SPEED_RAMP_FREEZE_JSON,
            SKILL_SPEED_RAMP_FREEZE_MD,
            "speed_ramp_freeze.json",
            "speed_ramp_freeze.md",
        ),
        (
            SKILL_MATCH_CUT_TRANSITION_JSON,
            SKILL_MATCH_CUT_TRANSITION_MD,
            "match_cut_transition.json",
            "match_cut_transition.md",
        ),
        (
            SKILL_FRAME_DESIGN_PARALLAX_JSON,
            SKILL_FRAME_DESIGN_PARALLAX_MD,
            "frame_design_parallax_studio.json",
            "frame_design_parallax_studio.md",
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
    if let Ok(entries) = std::fs::read_dir("resources/editing-studio/video-skills").or_else(|_| {
        std::fs::read_dir("native/track-content-desktop/resources/editing-studio/video-skills")
    }) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("json") {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
                if skills.iter().any(|s| s.id == stem) {
                    continue;
                }
                if let Ok(content) = std::fs::read_to_string(&path)
                    && let Ok(raw) = serde_json::from_str::<RawSkillJson>(&content) {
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
mod video_montage_skills_tests {
    use super::*;

    #[test]
    fn video_montage_skills_catalog_loads_all_skills() {
        let skills = video_montage_skills_catalog();
        assert_eq!(skills.len(), 10);

        let jump_cut = skills
            .iter()
            .find(|s| s.id == "jump_cut_silence")
            .expect("jump_cut_silence missing");
        assert_eq!(jump_cut.name_fr, "Jump Cut dynamique & Resserrement");
        assert_eq!(jump_cut.category_fr, "Rythme & Découpage");
        assert!(!jump_cut.markdown_guide.is_empty());

        let broll = skills
            .iter()
            .find(|s| s.id == "broll_insert")
            .expect("broll_insert missing");
        assert_eq!(broll.name_fr, "Incrustation B-roll contextuel");
        assert_eq!(broll.category_fr, "B-Roll & Couverture");

        let punch_in = skills
            .iter()
            .find(|s| s.id == "punch_in_zoom")
            .expect("punch_in_zoom missing");
        assert_eq!(punch_in.name_fr, "Zoom punch-in cinématique");

        for expected_id in [
            "webgl2_transitions_luts_grade",
            "subject_mask_behind_reframe",
            "studio_catalog_subprojects_intellisearch",
        ] {
            let found = skills
                .iter()
                .find(|s| s.id == expected_id)
                .unwrap_or_else(|| panic!("{expected_id} missing"));
            assert!(!found.markdown_guide.is_empty());
        }
        assert_eq!(punch_in.category_fr, "Cadrage & Dynamique");

        let split = skills
            .iter()
            .find(|s| s.id == "split_screen_ab")
            .expect("split_screen_ab missing");
        assert_eq!(split.name_fr, "Split Screen comparatif (Double plan)");
        assert_eq!(split.category_fr, "Composition & Multi-plans");

        let speed = skills
            .iter()
            .find(|s| s.id == "speed_ramp_freeze")
            .expect("speed_ramp_freeze missing");
        assert_eq!(speed.name_fr, "Speed Ramp & Arrêt sur image (Freeze)");
        assert_eq!(speed.category_fr, "Vitesse & Temporalité");

        let match_cut = skills
            .iter()
            .find(|s| s.id == "match_cut_transition")
            .expect("match_cut_transition missing");
        assert_eq!(match_cut.name_fr, "Raccord dans le mouvement (Match Cut)");
        assert_eq!(match_cut.category_fr, "Transitions & Continuité");
    }
}
