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
        rel_path: "tools/studio-composition-render.mjs",
        class: ToolGovernanceClass::EncapsulatedWorker,
        parent_command_id: Some("cli.editing_studio.timeline.preview"),
        rationale: "Moteur de rendu composition MP4",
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
];

pub fn audit_governed_tools(repo_root: &Path) -> Result<ToolGovernanceAuditReport, String> {
    let tools_dir = repo_root.join("tools");
    if !tools_dir.is_dir() {
        return Err(format!("Dossier tools introuvable : {}", tools_dir.display()));
    }

    let mut broken_parent_links = Vec::new();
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

    Ok(ToolGovernanceAuditReport {
        total_tools_scanned,
        governed_count: GOVERNED_TOOLS.len(),
        unclassified_files,
        broken_parent_links,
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
        let _ = fs::remove_dir_all(&tmp);
    }
}
