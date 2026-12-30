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
            if *script_id == "video.scene-media-acquire" {
                keywords.extend(
                    [
                        "video:scene-media",
                        "b-roll",
                        "broll",
                        "a-roll",
                        "image",
                        "images",
                        "photo",
                        "photos",
                        "pixabay",
                        "wikimedia",
                        "nasa",
                        "archive",
                        "archives",
                        "libres",
                        "sans navigateur",
                        "illustrations",
                        "sourcing",
                        "media",
                    ]
                    .into_iter()
                    .map(str::to_owned),
                );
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
                use_when_text: String::new(),
                not_when_text: String::new(),
            });
        }
    }

    // 2. agent-control.mjs helpers (CEF intégré)
    let helpers: &[(&str, &str, &str, &[&str])] = &[
        (
            "cdp",
            "Inspection CDP WebView",
            "Inspecte le DOM et la console via CDP.",
            &["cdp", "dom", "webview"],
        ),
        (
            "flow_inspect",
            "Inspecteur Google Flow",
            "Inspecte l'état de la session Google Flow dans CEF.",
            &["flow", "google flow", "image", "generation"],
        ),
        (
            "broll_search",
            "Recherche B-Roll CEF",
            "Lance une recherche B-roll automatisée sur Pexels, Pixabay, Mixkit ou Coverr dans CEF.",
            &["broll", "b-roll", "pexels", "mixkit", "coverr", "video", "stock"],
        ),
        (
            "broll_results",
            "Résultats B-Roll CEF",
            "Récupère les résultats de recherche B-roll depuis l'onglet CEF.",
            &["broll", "b-roll", "resultats", "pexels", "mixkit", "coverr"],
        ),
        (
            "browser_ensure",
            "Assurer Navigateur Prêt",
            "Vérifie ou démarre la session navigateur CEF.",
            &["navigateur", "cef", "browser", "profil"],
        ),
        (
            "capture_web_proof",
            "Capture Web Preuve Officielle 1920x1080",
            "Capture une page officielle (pricing, UI SaaS, article) en PNG 1920x1080 dans 01_sources/references/ avec SHA-256.",
            &[
                "capture",
                "screenshot",
                "preuve",
                "web",
                "site",
                "interface",
                "saas",
                "pricing",
                "benchlab",
                "url",
            ],
        ),
    ];
    for (slug, title, summary, extra_kw) in helpers {
        let cli_name = slug.replace('_', "-");
        let mut keywords = vec!["agent-control".to_owned(), cli_name.clone(), "cef".to_owned()];
        keywords.extend(extra_kw.iter().map(|s| (*s).to_owned()));
        let command_template = if *slug == "capture_web_proof" {
            "node backend/desktop/agent-control.mjs capture-web-proof --url <https://...> --folder-id <folderId>".to_owned()
        } else {
            format!("node backend/desktop/agent-control.mjs {cli_name}")
        };
        out.push(CommandDescriptor {
            id: format!("script.agent_control.{slug}"),
            surface: Surface::Script,
            domain: Domain::Browser,
            category: Category::Inspect,
            title: (*title).to_owned(),
            summary: (*summary).to_owned(),
            command_template: command_template.clone(),
            aliases: vec![cli_name],
            keywords,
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
            example_invocation: command_template,
            use_when_text: String::new(),
            not_when_text: String::new(),
        });
    }

    // 2b. Scripts HTTP rapides 0 € sans navigateur (recherche images, archives, icônes, presse, YT)
    let http_tools: &[(&str, Domain, &str, &str, &str, &[&str])] = &[
        (
            "script.tools.video_scene_media",
            Domain::Visuals,
            "Batch Rapide B-Roll & Images Libres (video:scene-media)",
            "Pipeline batch 0 navigateur : Pixabay API + Wikimedia + NASA + Internet Archive + LOC + Musées CC0 + PySceneDetect + pHash.",
            "pnpm run video:scene-media --project-id <folderId> --query \"<action sujet cadrage>\" --role b_roll --prefer video --duration-sec 5",
            &[
                "video:scene-media",
                "broll",
                "b-roll",
                "a-roll",
                "images",
                "image",
                "photo",
                "illustrations",
                "libres",
                "sans navigateur",
                "pixabay",
                "wikimedia",
                "nasa",
                "archives",
                "rapide",
                "chercher",
                "sourcing",
            ],
        ),
        (
            "script.tools.media_archive_search",
            Domain::Visuals,
            "Recherche Archives & Icônes HTTP (Wikimedia / NASA / IA / Musées / Iconify)",
            "Interroge sans clé ni navigateur Wikimedia Commons, Internet Archive, NASA, Met Museum, Art Institute of Chicago, LOC, Iconify SVG et Wikipedia.",
            "node tools/media-archive-search.mjs --provider <wikimedia|internet-archive|nasa|met-museum|art-institute-chicago|loc|iconify|wikipedia> --query \"<termes>\"",
            &[
                "media-archive-search",
                "wikimedia",
                "internet archive",
                "nasa",
                "musee",
                "met-museum",
                "iconify",
                "svg",
                "icone",
                "icones",
                "logo",
                "archive",
                "images",
                "image",
                "sans navigateur",
                "cc0",
                "domaine public",
            ],
        ),
        (
            "script.tools.openverse_image_search",
            Domain::Visuals,
            "Recherche Images CC0 / CC-BY Openverse (HTTP)",
            "Recherche d'images illustratives ouvertes Openverse sans navigateur ni clé, avec filtrage strict hors NC/ND.",
            "node tools/openverse-image-search.mjs --query \"<termes>\" --license cc0,pdm --limit 8",
            &[
                "openverse",
                "image",
                "images",
                "photo",
                "photos",
                "illustrations",
                "cc0",
                "cc-by",
                "libre",
                "sans navigateur",
                "chercher",
            ],
        ),
        (
            "script.tools.web_research_py",
            Domain::Visuals,
            "Recherche Web, Fact-Check, Presse & Transcriptions YouTube (HTTP)",
            "Recherche web (DuckDuckGo/Bing/Wikipedia), extraction d'articles (trafilatura), transcriptions YouTube et pHash sans navigateur.",
            "python tools/web_research_py.py <web-search|web-extract|yt-search|yt-transcript|image-phash> \"<requete>\"",
            &[
                "web-search",
                "fact-check",
                "factcheck",
                "presse",
                "article",
                "information",
                "informations",
                "youtube",
                "transcript",
                "transcription",
                "citation",
                "wikipedia",
                "phash",
                "sans navigateur",
                "recherche",
            ],
        ),
    ];
    for (id, domain, title, summary, cmd_tpl, kw) in http_tools {
        out.push(CommandDescriptor {
            id: (*id).to_owned(),
            surface: Surface::Script,
            domain: *domain,
            category: Category::Discover,
            title: (*title).to_owned(),
            summary: (*summary).to_owned(),
            command_template: (*cmd_tpl).to_owned(),
            aliases: vec![(*id).to_owned()],
            keywords: kw.iter().map(|s| (*s).to_owned()).collect(),
            schema_id: None,
            live_action: None,
            ui_rpc_equivalents: Vec::new(),
            screens: vec!["editing_studio".to_owned()],
            studio_views: vec!["script_visuals".to_owned()],
            risk: RiskLevel::Read,
            human_gate: HumanGate::None,
            idempotent: true,
            supports_dry_run: false,
            ui_v2_wired: true,
            preconditions: Vec::new(),
            unblock_with: Vec::new(),
            typical_next: vec!["cli.editing_studio.script_visuals.check".to_owned()],
            example_invocation: (*cmd_tpl).to_owned(),
            use_when_text: String::new(),
            not_when_text: String::new(),
        });
    }

    // 3. Dynamic aggregation of real Studio Skills (5 sections)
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
                let use_when_text = format!("{} {}", skill.use_when_fr, skill.intent_fr);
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
                    use_when_text,
                    not_when_text: skill.not_when_fr.clone(),
                });
            }
        }
    }

    out
}
