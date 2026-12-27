use super::{Category, CommandDescriptor, Domain, HumanGate, RiskLevel, Surface};
use crate::editing_studio::{
    SkillSection, audio_skills_catalog, load_skill_catalogs, motion_skills_catalog,
    video_montage_skills_catalog, visual_research_skills_catalog,
    workflow_delivery_skills_catalog,
};
use crate::tool_catalog::{MODULES, available_script_ids};

fn map_module_domain(module_id: &str) -> Domain {
    match module_id {
        "video" | "montage" => Domain::Montage,
        "audio" | "tts" | "speech" => Domain::AudioTts,
        "motion" => Domain::Motion,
        "browser" | "sites" => Domain::Browser,
        "capcut" => Domain::Capcut,
        "drive" | "google_drive" => Domain::Drive,
        "hyperframes" => Domain::Hyperframes,
        "media" | "visuals" => Domain::Visuals,
        _ => Domain::Scripts,
    }
}

fn qualify_script(script_id: &str) -> (RiskLevel, Category, HumanGate, bool) {
    let s = script_id.to_ascii_lowercase();
    if s.contains("remove-all") {
        (RiskLevel::Destructive, Category::Manage, HumanGate::DesktopReceipt, false)
    } else if s.ends_with("preflight")
        || s.ends_with("health")
        || s.ends_with("inspect")
        || s.ends_with("sources")
        || s.ends_with("projects")
        || s.ends_with("project-info")
        || s.ends_with("status")
        || s.ends_with("files")
        || s.ends_with("adapters")
        || s.ends_with("tools-check")
        || s.ends_with("plan")
        || s.ends_with("audit")
    {
        (RiskLevel::Read, Category::Inspect, HumanGate::None, true)
    } else if s.contains("render")
        || s.contains("preview")
        || s.contains("contact-sheets")
        || s.contains("analyze")
        || s.contains("export")
        || s.contains("separate-copy")
    {
        (RiskLevel::Render, Category::Render, HumanGate::DesktopReceipt, false)
    } else {
        (RiskLevel::Write, Category::Manage, HumanGate::DesktopReceipt, false)
    }
}

pub fn script_and_skill_commands() -> Vec<CommandDescriptor> {
    let mut out = Vec::new();

    // 1. Dynamic aggregation from crate::tool_catalog::MODULES
    for module in MODULES {
        let domain = map_module_domain(module.id);
        for script_id in available_script_ids(module.id) {
            let (risk, category, human_gate, idempotent) = qualify_script(script_id);
            let id = format!("script.{}.{}", module.id, script_id.replace('-', "_"));
            let mut keywords = vec![
                "script".to_owned(),
                module.id.to_owned(),
                (*script_id).to_owned(),
            ];
            if *script_id == "capcut.caption-conversion-preflight" {
                keywords.push("sous-titres capcut".to_owned());
            }
            out.push(CommandDescriptor {
                id,
                surface: Surface::Script,
                domain,
                category,
                title: format!("Script {} ({})", script_id, module.title),
                summary: format!(
                    "Exécute le script allowlisté `{script_id}` du module `{}`.",
                    module.id
                ),
                command_template: format!(
                    "scripts plan <request.json> puis scripts run <request.json> (script_id={script_id})"
                ),
                aliases: vec![(*script_id).to_owned()],
                keywords,
                schema_id: Some("agent-script-request.v1".to_owned()),
                live_action: None,
                ui_rpc_equivalents: Vec::new(),
                screens: vec!["agent_scripts".to_owned()],
                studio_views: Vec::new(),
                risk,
                human_gate,
                idempotent,
                supports_dry_run: false,
                ui_v2_wired: true,
                preconditions: Vec::new(),
                unblock_with: vec!["cli.scripts.list".to_owned()],
                typical_next: Vec::new(),
                example_invocation: format!(
                    "track-content-desktop --compact scripts run request_{script_id}.json"
                ),
            });
        }
    }

    // 2. agent-control.mjs helpers
    let helpers = [
        ("cdp", "Inspection CDP WebView", "Inspecte le DOM et la console via CDP."),
        ("flow_inspect", "Inspecteur Google Flow", "Inspecte l'état de la session Google Flow dans CEF."),
        ("broll_search", "Recherche B-Roll", "Lance une recherche B-roll automatisée."),
        ("broll_results", "Résultats B-Roll", "Récupère les résultats de recherche B-roll."),
        ("browser_ensure", "Assurer Navigateur Prêt", "Vérifie ou démarre la session navigateur CEF."),
    ];
    for (slug, title, summary) in helpers {
        let cli_name = slug.replace('_', "-");
        out.push(CommandDescriptor {
            id: format!("script.agent_control.{slug}"),
            surface: Surface::Script,
            domain: Domain::Browser,
            category: Category::Inspect,
            title: title.to_owned(),
            summary: summary.to_owned(),
            command_template: format!("node native/track-content-desktop/agent-control.mjs {cli_name}"),
            aliases: vec![cli_name.clone()],
            keywords: vec!["agent-control".to_owned(), cli_name.clone(), "cef".to_owned()],
            schema_id: None,
            live_action: None,
            ui_rpc_equivalents: Vec::new(),
            screens: vec!["browser".to_owned()],
            studio_views: Vec::new(),
            risk: RiskLevel::Read,
            human_gate: HumanGate::None,
            idempotent: true,
            supports_dry_run: false,
            ui_v2_wired: true,
            preconditions: Vec::new(),
            unblock_with: vec!["cli.browser.cdp".to_owned()],
            typical_next: Vec::new(),
            example_invocation: format!("node native/track-content-desktop/agent-control.mjs {cli_name}"),
        });
    }

    // 3. Dynamic aggregation of real Studio Skills (4 sections)
    if let Ok(catalogs) = load_skill_catalogs() {
        let text_motion = catalogs.merge(SkillSection::TextMotion, motion_skills_catalog());
        let video_montage =
            catalogs.merge(SkillSection::VideoMontage, video_montage_skills_catalog());
        let audio = catalogs.merge(SkillSection::Audio, audio_skills_catalog());
        let visual_research =
            catalogs.merge(SkillSection::VisualResearch, visual_research_skills_catalog());
        let workflow_delivery =
            catalogs.merge(SkillSection::WorkflowDelivery, workflow_delivery_skills_catalog());
        let sections = [
            ("text_motion", Domain::TextAudio, &text_motion),
            ("video_montage", Domain::Montage, &video_montage),
            ("audio", Domain::AudioTts, &audio),
            ("visual_research", Domain::Visuals, &visual_research),
            ("workflow_delivery", Domain::Montage, &workflow_delivery),
        ];
        for (section_slug, domain, skills) in sections {
            for skill in skills {
                let keywords = vec![
                    "skill".to_owned(),
                    section_slug.to_owned(),
                    skill.id.clone(),
                    skill.category_fr.clone(),
                ];
                out.push(CommandDescriptor {
                    id: format!("skill.{section_slug}.{}", skill.id),
                    surface: Surface::Skill,
                    domain,
                    category: Category::Generate,
                    title: skill.name_fr.clone(),
                    summary: skill.summary_fr.clone(),
                    command_template: format!(
                        "editing-studio skills show {section_slug} {}",
                        skill.id
                    ),
                    aliases: vec![skill.id.clone()],
                    keywords,
                    schema_id: None,
                    live_action: None,
                    ui_rpc_equivalents: Vec::new(),
                    screens: vec!["editing_studio".to_owned()],
                    studio_views: Vec::new(),
                    risk: RiskLevel::Read,
                    human_gate: HumanGate::None,
                    idempotent: true,
                    supports_dry_run: false,
                    ui_v2_wired: true,
                    preconditions: Vec::new(),
                    unblock_with: vec!["cli.editing_studio.skills.list".to_owned()],
                    typical_next: vec!["cli.editing_studio.skills.render_prompt".to_owned()],
                    example_invocation: format!(
                        "track-content-desktop --compact editing-studio skills show {section_slug} {}",
                        skill.id
                    ),
                });
            }
        }
    }

    out
}
