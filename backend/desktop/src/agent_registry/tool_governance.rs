use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolGovernanceClass {
    ExposedSsot,
    EncapsulatedWorker,
    PackagingOrTest,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GovernedToolEntry {
    pub rel_path: &'static str,
    pub class: ToolGovernanceClass,
    pub parent_command_id: Option<&'static str>,
    pub rationale: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolGovernanceAuditReport {
    pub total_tools_scanned: usize,
    pub governed_count: usize,
    pub unclassified_files: Vec<String>,
    pub broken_parent_links: Vec<String>,
    /// Entrées déclarées dont le fichier n’existe plus.
    pub missing_files: Vec<String>,
}

pub const GOVERNED_TOOLS: &[GovernedToolEntry] = &[
    GovernedToolEntry {
        rel_path: "tools/subject-mask-onnx.py",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.subject_mask.extract"),
        rationale: "Worker ONNX interne appele par subject_mask.rs via background_command",
    },
    GovernedToolEntry {
        rel_path: "tools/visual-human-detection.py",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.subject_mask.probe"),
        rationale: "Detection humaine YOLO/OpenCV encapsulee",
    },
    GovernedToolEntry {
        rel_path: "tools/edge-tts-word-sync.py",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.captions.generate"),
        rationale: "Worker Edge TTS encapsule par le studio audio",
    },
    GovernedToolEntry {
        rel_path: "tools/gemini-tts-runner.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.captions.generate"),
        rationale: "Worker Gemini TTS encapsule",
    },
    GovernedToolEntry {
        rel_path: "tools/gemini-tts-demo.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.captions.generate"),
        rationale: "Worker Gemini TTS demo CEF",
    },
    GovernedToolEntry {
        rel_path: "tools/studio-render.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Orchestrateur de rendu studio",
    },
    GovernedToolEntry {
        rel_path: "tools/scene-media-runner.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: None,
        rationale: "Expose par agent-script-registry sous video.scene-media-acquire",
    },
    GovernedToolEntry {
        rel_path: "tools/scene_media_processor.py",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Worker FFmpeg/pHash appele par scene-media-runner.mjs",
    },
    GovernedToolEntry {
        rel_path: "tools/agent-script-registry.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: None,
        rationale: "Facade publique du registre de scripts allowlistes (delegue a tools/registry/*.mjs)",
    },
    GovernedToolEntry {
        rel_path: "tools/agent-script-manager.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: None,
        rationale: "Gestionnaire CLI officiel des scripts agents",
    },
    GovernedToolEntry {
        rel_path: "tools/agent-script-runner.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Executeur local des runs allowlistes avec baux resource-scheduler",
    },
    GovernedToolEntry {
        rel_path: "tools/resource-scheduler.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Ordonnanceur partage RAM/CPU/verrous inter-worktrees",
    },
    GovernedToolEntry {
        rel_path: "tools/script-visuals-orchestrator.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: Some("cli.editing_studio.pipeline.status"),
        rationale: "Orchestrateur plan-route / execute-route / ingest-acquired des visuels",
    },
    GovernedToolEntry {
        rel_path: "tools/media-archive-search.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: Some("cli.editing_studio.pipeline.status"),
        rationale: "Client multi-sources sans cle (Wikimedia, IA, NASA, Iconify, musees)",
    },
    GovernedToolEntry {
        rel_path: "tools/openverse-image-search.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: Some("cli.editing_studio.pipeline.status"),
        rationale: "Recherche d images Openverse sans cle",
    },
    GovernedToolEntry {
        rel_path: "tools/svg-asset-prepare.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.motion.import_svg"),
        rationale: "Validation securite et optimisation SVGO des calques vectoriels",
    },
    GovernedToolEntry {
        rel_path: "tools/project-dossier-manager.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: Some("cli.projects.list"),
        rationale: "Gestionnaire Node canonique des dossiers-projets et d Index.md",
    },
    GovernedToolEntry {
        rel_path: "tools/channel-niche-manager.mjs",
        class: ToolGovernanceClass::ExposedSsot,
        parent_command_id: None,
        rationale: "Gestionnaire CLI unifie des liaisons Chaines <-> Multi-Niches (Desktop + Web /v1)",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/dsl.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "DSL partage des modules du registre de scripts",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/diagnostics-and-media.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Sous-module registre : diagnostic et recherche medias",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/motion-and-canvas.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Sous-module registre : motion, canvas, vectorize et OpenToonz",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/audio-and-speech.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Sous-module registre : audio, Audacity, paroles et TTS",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/projects-and-studio.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Sous-module registre : projets, Studio et orchestration",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/capcut-and-legacy.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Sous-module registre : integrations CapCut et entrees legacy",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/diagnostics-and-media.json",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Catalogue JSON SSOT : diagnostic et recherche medias",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/motion-and-canvas.json",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Catalogue JSON SSOT : motion, canvas, vectorize et OpenToonz",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/audio-and-speech.json",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Catalogue JSON SSOT : audio, Audacity, paroles et TTS",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/projects-and-studio.json",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Catalogue JSON SSOT : projets, Studio et orchestration",
    },
    GovernedToolEntry {
        rel_path: "tools/registry/capcut-and-legacy.json",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: None,
        rationale: "Catalogue JSON SSOT : integrations CapCut et entrees legacy",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/tc-scene-engine.js",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Moteur de scene partage apercu/export, genere par le build UI v2",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/tc-osr-stage.html",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Page hote des calques et images composites de l export natif",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/tc-osr-overlay-worker.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Repli Edge isole du rendu hors ecran de l export natif",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/tc-browser-session.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Session Edge isolee partagee par les rendus LiveScene et export",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/dom-pre-render-audit.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Module d audit DOM/APCA/determinisme pre-rendu appele par studio-motion-craft-render.mjs",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/studio-motion-craft-render.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Cuisson LiveScene appelee par motion_craft.rs",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/live-scene-runtime.js",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Runtime LiveScene insere dans la page Motion Craft",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/motion-craft-stage.html",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Gabarit de page LiveScene insere par motion_craft.rs",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/resources/motion-runtimes/native-scene-bridge.js",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Pont de scenes HTML embarque dans le binaire Studio",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/agent-control/flow-video-plan.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.ai_video.plan_batch"),
        rationale: "Planificateur deterministe Google Flow Video (Veo 3.1 Lite, <= 5 clips/j, alerte WAT)",
    },
    GovernedToolEntry {
        rel_path: "backend/desktop/agent-control/ai-video-collect.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.ai_video.ingest_receipts"),
        rationale: "Collecteur MP4/WebM vers 02_generations/ai_videos avec recu SHA-256 et provenance",
    },
];

/// Moteurs de scène livrés avec l’application : chaque fichier de ce dossier doit être déclaré.
const MOTION_RUNTIMES_DIR: &str = "backend/desktop/resources/motion-runtimes";
/// Sous-modules du registre de scripts : chaque fichier de ce dossier doit être déclaré.
const REGISTRY_MODULES_DIR: &str = "tools/registry";

pub fn audit_governed_tools(repo_root: &Path) -> Result<ToolGovernanceAuditReport, String> {
    let tools_dir = repo_root.join("tools");
    if !tools_dir.is_dir() {
        return Err(format!("Dossier tools introuvable : {}", tools_dir.display()));
    }

    let mut broken_parent_links = Vec::new();
    let missing_files = GOVERNED_TOOLS
        .iter()
        .filter(|entry| !repo_root.join(entry.rel_path).is_file())
        .map(|entry| entry.rel_path.to_owned())
        .collect();
    let governed_set: HashSet<&str> = GOVERNED_TOOLS.iter().map(|e| e.rel_path).collect();
    for entry in GOVERNED_TOOLS {
        if let Some(parent_id) = entry.parent_command_id
            && super::find_by_id(parent_id).is_none()
        {
            broken_parent_links.push(format!("{} -> {}", entry.rel_path, parent_id));
        }
    }

    let mut total_tools_scanned = 0usize;
    let mut unclassified_files = Vec::new();
    let entries = fs::read_dir(&tools_dir).map_err(|e| e.to_string())?;
    const KNOWN_FAMILY_PREFIXES: &[&str] = &[
        "agent-", "audacity-", "capcut", "canonical-", "canvas-", "cdn-", "compose-",
        "contact-", "create-", "desktop-", "dev-", "dynamic-", "edge-tts-", "ffmpeg-",
        "gemini-", "generate-", "gimp-", "handoff-", "http-", "hyperframes-", "ina-",
        "local-", "media-", "migrate-", "motion-", "native-", "opentoonz-", "openverse-",
        "otio-", "overlay-", "pixi-", "premiere-", "production-", "project-", "reference-",
        "render-", "reset-", "resource-", "script-", "seed-", "speech-", "stream-",
        "studio-", "svg", "template", "tool-", "tts-", "ui-", "vectorize", "verify-",
        "video-", "visual-", "voice-", "web_", "word-", "worktree-",
    ];
    for item in entries.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(ext.as_str(), "py" | "mjs" | "js") {
            continue;
        }
        total_tools_scanned += 1;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        let rel = format!("tools/{name}");
        let is_test_or_runtime = name.ends_with(".test.mjs")
            || name.ends_with("-client.js")
            || name.ends_with("-runtime.js");
        let is_known_family = KNOWN_FAMILY_PREFIXES.iter().any(|p| name.starts_with(p));
        if governed_set.contains(rel.as_str()) || is_test_or_runtime || is_known_family {
            continue;
        }
        unclassified_files.push(rel);
    }
    for item in fs::read_dir(repo_root.join(MOTION_RUNTIMES_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|item| item.path().is_file())
    {
        total_tools_scanned += 1;
        let rel = format!("{MOTION_RUNTIMES_DIR}/{}", item.file_name().to_string_lossy());
        if !governed_set.contains(rel.as_str()) {
            unclassified_files.push(rel);
        }
    }
    for item in fs::read_dir(repo_root.join(REGISTRY_MODULES_DIR))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|item| item.path().is_file())
    {
        total_tools_scanned += 1;
        let rel = format!("{REGISTRY_MODULES_DIR}/{}", item.file_name().to_string_lossy());
        if !governed_set.contains(rel.as_str()) {
            unclassified_files.push(rel);
        }
    }

    Ok(ToolGovernanceAuditReport {
        total_tools_scanned,
        governed_count: GOVERNED_TOOLS.len(),
        unclassified_files,
        broken_parent_links,
        missing_files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_governed_tools_detects_unknown_orphan_file() {
        let tmp = std::env::temp_dir().join("tc_gov_orphan_test");
        let tools = tmp.join("tools");
        let _ = fs::create_dir_all(&tools);
        fs::write(tools.join("rogue_unindexed_tool.py"), "print('hi')\n").unwrap();
        let report = audit_governed_tools(&tmp).expect("audit should run");
        assert_eq!(report.unclassified_files, vec!["tools/rogue_unindexed_tool.py"]);
        assert_eq!(report.missing_files.len(), GOVERNED_TOOLS.len());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn an_undeclared_scene_runtime_is_reported() {
        let tmp = std::env::temp_dir().join(format!("tc_gov_runtime_{}", std::process::id()));
        fs::create_dir_all(tmp.join("tools")).unwrap();
        fs::create_dir_all(tmp.join(MOTION_RUNTIMES_DIR)).unwrap();
        fs::write(tmp.join(MOTION_RUNTIMES_DIR).join("tc-osr-stage.html"), "").unwrap();
        fs::write(tmp.join(MOTION_RUNTIMES_DIR).join("tc-nouveau.mjs"), "").unwrap();
        let report = audit_governed_tools(&tmp).expect("audit should run");
        assert_eq!(
            report.unclassified_files,
            vec![format!("{MOTION_RUNTIMES_DIR}/tc-nouveau.mjs")]
        );
        assert!(
            !report
                .missing_files
                .contains(&format!("{MOTION_RUNTIMES_DIR}/tc-osr-stage.html"))
        );
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn an_undeclared_registry_module_is_reported() {
        let tmp = std::env::temp_dir().join(format!("tc_gov_reg_{}", std::process::id()));
        fs::create_dir_all(tmp.join("tools")).unwrap();
        fs::create_dir_all(tmp.join(REGISTRY_MODULES_DIR)).unwrap();
        fs::write(tmp.join(REGISTRY_MODULES_DIR).join("dsl.mjs"), "").unwrap();
        fs::write(tmp.join(REGISTRY_MODULES_DIR).join("rogue.mjs"), "").unwrap();
        let report = audit_governed_tools(&tmp).expect("audit should run");
        assert_eq!(
            report.unclassified_files,
            vec![format!("{REGISTRY_MODULES_DIR}/rogue.mjs")]
        );
        assert!(
            !report
                .missing_files
                .contains(&format!("{REGISTRY_MODULES_DIR}/dsl.mjs"))
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
