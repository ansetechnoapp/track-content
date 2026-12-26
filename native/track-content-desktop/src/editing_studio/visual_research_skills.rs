use serde::Deserialize;

use super::text_motion_templates::MotionSkillItem;

const SKILL_ROUTER_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/web_media_research_router.json");
const SKILL_ROUTER_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/web_media_research_router.md");

const SKILL_STOCK_VIDEO_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_stock_video_public.json");
const SKILL_STOCK_VIDEO_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_stock_video_public.md");

const SKILL_WIKIMEDIA_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_wikimedia_archives.json");
const SKILL_WIKIMEDIA_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_wikimedia_archives.md");

const SKILL_INTERNET_ARCHIVE_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_internet_archive.json");
const SKILL_INTERNET_ARCHIVE_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_internet_archive.md");

const SKILL_OPEN_MUSEUMS_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_open_museums_science.json");
const SKILL_OPEN_MUSEUMS_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_open_museums_science.md");

const SKILL_SVG_VECTORS_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_svg_vectors_icons.json");
const SKILL_SVG_VECTORS_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_svg_vectors_icons.md");

const SKILL_YOUTUBE_CLIPS_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_youtube_transcripts_clips.json");
const SKILL_YOUTUBE_CLIPS_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_youtube_transcripts_clips.md");

const SKILL_WEB_FACTCHECK_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_web_factcheck_press.json");
const SKILL_WEB_FACTCHECK_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/search_web_factcheck_press.md");

const SKILL_PIPELINE_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/script_to_video_pipeline.json");
const SKILL_PIPELINE_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/script_to_video_pipeline.md");

const SKILL_VISUAL_PRODUCTION_DIRECTOR_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/visual_production_director.json");
const SKILL_VISUAL_PRODUCTION_DIRECTOR_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/visual_production_director.md");

const SKILL_AI_VIDEO_POOL_JSON: &str =
    include_str!("../../resources/editing-studio/visual-skills/ai_video_hero_and_broll_pool.json");
const SKILL_AI_VIDEO_POOL_MD: &str =
    include_str!("../../resources/editing-studio/visual-skills/ai_video_hero_and_broll_pool.md");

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

pub(crate) fn visual_research_skills_catalog() -> Vec<MotionSkillItem> {
    let embedded = [
        (
            SKILL_ROUTER_JSON,
            SKILL_ROUTER_MD,
            "web_media_research_router.json",
            "web_media_research_router.md",
        ),
        (
            SKILL_VISUAL_PRODUCTION_DIRECTOR_JSON,
            SKILL_VISUAL_PRODUCTION_DIRECTOR_MD,
            "visual_production_director.json",
            "visual_production_director.md",
        ),
        (
            SKILL_STOCK_VIDEO_JSON,
            SKILL_STOCK_VIDEO_MD,
            "search_stock_video_public.json",
            "search_stock_video_public.md",
        ),
        (
            SKILL_WIKIMEDIA_JSON,
            SKILL_WIKIMEDIA_MD,
            "search_wikimedia_archives.json",
            "search_wikimedia_archives.md",
        ),
        (
            SKILL_INTERNET_ARCHIVE_JSON,
            SKILL_INTERNET_ARCHIVE_MD,
            "search_internet_archive.json",
            "search_internet_archive.md",
        ),
        (
            SKILL_OPEN_MUSEUMS_JSON,
            SKILL_OPEN_MUSEUMS_MD,
            "search_open_museums_science.json",
            "search_open_museums_science.md",
        ),
        (
            SKILL_SVG_VECTORS_JSON,
            SKILL_SVG_VECTORS_MD,
            "search_svg_vectors_icons.json",
            "search_svg_vectors_icons.md",
        ),
        (
            SKILL_YOUTUBE_CLIPS_JSON,
            SKILL_YOUTUBE_CLIPS_MD,
            "search_youtube_transcripts_clips.json",
            "search_youtube_transcripts_clips.md",
        ),
        (
            SKILL_WEB_FACTCHECK_JSON,
            SKILL_WEB_FACTCHECK_MD,
            "search_web_factcheck_press.json",
            "search_web_factcheck_press.md",
        ),
        (
            SKILL_PIPELINE_JSON,
            SKILL_PIPELINE_MD,
            "script_to_video_pipeline.json",
            "script_to_video_pipeline.md",
        ),
        (
            SKILL_AI_VIDEO_POOL_JSON,
            SKILL_AI_VIDEO_POOL_MD,
            "ai_video_hero_and_broll_pool.json",
            "ai_video_hero_and_broll_pool.md",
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
    if let Ok(entries) = std::fs::read_dir("resources/editing-studio/visual-skills").or_else(|_| {
        std::fs::read_dir("native/track-content-desktop/resources/editing-studio/visual-skills")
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
mod visual_research_skills_tests {
    use super::*;

    #[test]
    fn visual_research_skills_catalog_loads_all_skills() {
        let skills = visual_research_skills_catalog();
        assert_eq!(skills.len(), 11);
        assert!(skills.iter().any(|s| s.id == "ai_video_hero_and_broll_pool"));
        assert!(skills.iter().any(|s| s.id == "visual_production_director"));
        assert!(skills.iter().any(|s| s.id == "script_to_video_pipeline"));
        assert!(skills.iter().any(|s| s.id == "web_media_research_router"));
        assert!(skills.iter().any(|s| s.id == "search_wikimedia_archives"));
        assert!(skills.iter().any(|s| s.id == "search_svg_vectors_icons"));
    }
}
