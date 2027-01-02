//! Embedded JSON-schema discovery for the native agent CLI.
//!
//! Every schema published under `backend/desktop/schemas/` is
//! embedded at compile time so an agent can list and print the exact contract
//! without reading the source tree.

use super::print_json;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

pub(crate) struct SchemaFile {
    pub(crate) filename: &'static str,
    pub(crate) content: &'static str,
}

macro_rules! schema {
    ($filename:literal) => {
        SchemaFile {
            filename: $filename,
            content: include_str!(concat!("../../schemas/", $filename)),
        }
    };
}

pub(crate) const SCHEMAS: &[SchemaFile] = &[
    schema!("agent-artifact-text.v1.schema.json"),
    schema!("agent-capabilities.v1.schema.json"),
    schema!("agent-cli-error.v1.schema.json"),
    schema!("agent-command-index.v1.schema.json"),
    schema!("agent-context.v1.schema.json"),
    schema!("agent-history-pages.v1.schema.json"),
    schema!("agent-next-task.v1.schema.json"),
    schema!("agent-projects.v1.schema.json"),
    schema!("agent-request.v1.schema.json"),
    schema!("agent-run-summary.v1.schema.json"),
    schema!("agent-script-request.v1.schema.json"),
    schema!("agent-script-response.v1.schema.json"),
    schema!("agent-search-response.v1.schema.json"),
    schema!("agent-suggest-response.v1.schema.json"),
    schema!("ai-video-providers.v1.schema.json"),
    schema!("assisted-job-create-request.v1.schema.json"),
    schema!("desktop-inspect.v1.schema.json"),
    schema!("agent-task-accepted.v1.schema.json"),
    schema!("agent-task-submission.v1.schema.json"),
    schema!("capcut-voice-sync-request.v1.schema.json"),
    schema!("capability-tech-watch-status.v1.schema.json"),
    schema!("captures-extract-request.v1.schema.json"),
    schema!("comparison-inspect-request.v1.schema.json"),
    schema!("comparison-request.v1.schema.json"),
    schema!("connections-hub-request.v1.schema.json"),
    schema!("desktop-command.v1.schema.json"),
    schema!("dossier-create-preview.v1.schema.json"),
    schema!("dossier-response.v1.schema.json"),
    schema!("dynamic-text-render-request.v1.schema.json"),
    schema!("dynamic-text-request.v1.schema.json"),
    schema!("editing-studio-correction-submit.v1.schema.json"),
    schema!("editing-studio-targeted-edit.v1.schema.json"),
    schema!("editing-studio-present.v1.schema.json"),
    schema!("frame-review-thumbnail-export.v1.schema.json"),
    schema!("frame-studio-cloud-config.v1.schema.json"),
    schema!("frame-studio-decompose.v1.schema.json"),
    schema!("frame-studio-enhance.v1.schema.json"),
    schema!("frame-studio-generate-bg.v1.schema.json"),
    schema!("frame-studio-import-layers.v1.schema.json"),
    schema!("frame-studio-patch.v1.schema.json"),
    schema!("frame-studio-materialize.v1.schema.json"),
    schema!("hyperframes-request.v1.schema.json"),
    schema!("hyperframes-response.v1.schema.json"),
    schema!("media-catalog-request.v1.schema.json"),
    schema!("media-provenance.v1.schema.json"),
    schema!("motion-export-request.v1.schema.json"),
    schema!("motion-scene-patch.v1.schema.json"),
    schema!("script-visual-agent-import.v1.schema.json"),
    schema!("script-visual-edit.v1.schema.json"),
    schema!("script-visual-transfer.v1.schema.json"),
    schema!("skills-edit-request.v1.schema.json"),
    schema!("skills-render-prompt.v1.schema.json"),
    schema!("speech-review-request.v1.schema.json"),
    schema!("speech-review-response.v1.schema.json"),
    schema!("stage-director-patch.v1.schema.json"),
    schema!("stage-compose-shot.v1.schema.json"),
    schema!("studio-captions-request.v1.schema.json"),
    schema!("studio-catalog-request.v1.schema.json"),
    schema!("studio-vault-request.v1.schema.json"),
    schema!("visual-fx-ir.v1.schema.json"),
    schema!("visual-format-upsert.v1.schema.json"),
    schema!("visual-shot-list.v1.schema.json"),
    schema!("studio-transitions-request.v1.schema.json"),
    schema!("studio-grade-request.v1.schema.json"),
    schema!("studio-subject-mask-request.v1.schema.json"),
    schema!("studio-subject-fx-request.v1.schema.json"),
    schema!("studio-auto-reframe-request.v1.schema.json"),
    schema!("studio-timeline-diff-request.v1.schema.json"),
    schema!("studio-intellisearch-request.v1.schema.json"),
    schema!("studio-retention-audit-request.v1.schema.json"),
    schema!("studio-packaging-audit-request.v1.schema.json"),
    schema!("studio-copyright-audit-request.v1.schema.json"),
    schema!("studio-fast-preview-request.v1.schema.json"),
    schema!("studio-motion-craft-request.v1.schema.json"),
    schema!("studio-motion-craft-update-request.v1.schema.json"),
    schema!("studio-motion-preview-request.v1.schema.json"),
    schema!("studio-subprojects-request.v1.schema.json"),
    schema!("studio-transcript-edit-request.v1.schema.json"),
    schema!("timeline-preview-request.v1.schema.json"),
    schema!("timeline-replace-asset-request.v1.schema.json"),
    schema!("voice-studio-design-request.v1.schema.json"),
    schema!("voice-studio-generate-request.v1.schema.json"),
    schema!("voice-tts-audition-batch-request.v1.schema.json"),
    schema!("voice-tts-request.v1.schema.json"),
    schema!("workspace-account-request.v1.schema.json"),
    schema!("workspace-channel-niches-request.v1.schema.json"),
    schema!("workspace-channel-request.v1.schema.json"),
    schema!("workspace-lease-acquire-request.v1.schema.json"),
    schema!("workspace-lease-control-request.v1.schema.json"),
    schema!("workspace-lease-rollback-request.v1.schema.json"),
    schema!("creators-creator-request.v1.schema.json"),
    schema!("creators-creator-update-request.v1.schema.json"),
    schema!("creators-pattern-request.v1.schema.json"),
    schema!("capability-blueprint-request.v1.schema.json"),
    schema!("capability-benchmark-request.v1.schema.json"),
    schema!("capability-gap-request.v1.schema.json"),
    schema!("autopilot-run-request.v1.schema.json"),
    schema!("autopilot-decision-request.v1.schema.json"),
    schema!("autopilot-resolve-request.v1.schema.json"),
    schema!("niche-forge-channels-batch.v1.schema.json"),
    schema!("niche-forge-style-request.v1.schema.json"),
    schema!("niche-forge-golden-example-request.v1.schema.json"),
    schema!("niche-forge-skill-request.v1.schema.json"),
    schema!("niche-forge-template-request.v1.schema.json"),
    schema!("niche-forge-bootstrap-request.v1.schema.json"),
    schema!("active-planner-init-request.v1.schema.json"),
    schema!("active-planner-review-policy-request.v1.schema.json"),
    schema!("active-planner-review-batch-request.v1.schema.json"),
    schema!("active-planner-complete-request.v1.schema.json"),
    schema!("active-planner-block-request.v1.schema.json"),
    schema!("active-planner-insert-step-request.v1.schema.json"),
    schema!("active-planner-project-skill-request.v1.schema.json"),
    schema!("active-planner-promote-skill-request.v1.schema.json"),
    schema!("active-planner-update-step-request.v1.schema.json"),
    schema!("active-planner-reopen-step-request.v1.schema.json"),
    schema!("active-planner-promote-step-request.v1.schema.json"),
    schema!("channel-plan-pillar-request.v1.schema.json"),
    schema!("channel-plan-item-request.v1.schema.json"),
    schema!("channel-plan-reorder-request.v1.schema.json"),
    schema!("channel-plan-launch-request.v1.schema.json"),
    schema!("channel-publish-youtube-request.v1.schema.json"),
    schema!("voice-studio-batch-generate-request.v1.schema.json"),
    schema!("voice-studio-batch-insert-request.v1.schema.json"),
    schema!("voice-studio-retention-policy.v1.schema.json"),
    schema!("media-proxies-request.v1.schema.json"),
    schema!("analytics-probe-request.v1.schema.json"),
    schema!("analytics-pulse-response.v1.schema.json"),
    schema!("analytics-tiktok-import-request.v1.schema.json"),
    schema!("storyboard-comment.v1.schema.json"),
    schema!("storyboard-plan-upsert.v1.schema.json"),
    schema!("storyboard-sheet-request.v1.schema.json"),
    schema!("storyboard-verdict.v1.schema.json"),
    schema!("voice-image-observe.v1.schema.json"),
    schema!("vision-mission-ensure-request.v1.schema.json"),
    schema!("vision-outbox-manifest.v1.schema.json"),
    schema!("vision-report-part.v1.schema.json"),
];

/// `agent-artifact-text.v1.schema.json` becomes `agent-artifact-text.v1`.
fn schema_id(filename: &str) -> &str {
    filename.strip_suffix(".schema.json").unwrap_or(filename)
}

fn schema_path(filename: &str) -> String {
    format!("backend/desktop/schemas/{filename}")
}

fn schema_metadata(file: &SchemaFile) -> (String, Option<String>) {
    let parsed = serde_json::from_str::<Value>(file.content).ok();
    let title = parsed
        .as_ref()
        .and_then(|value| value["title"].as_str())
        .map(str::to_owned)
        .unwrap_or_else(|| schema_id(file.filename).to_owned());
    let description = parsed
        .as_ref()
        .and_then(|value| value["description"].as_str())
        .map(str::to_owned);
    (title, description)
}

pub(crate) fn find(identifier: &str) -> Result<&'static SchemaFile, String> {
    SCHEMAS
        .iter()
        .find(|file| file.filename == identifier || schema_id(file.filename) == identifier)
        .ok_or_else(|| {
            format!(
                "Schéma inconnu : {identifier}. Utilise `agent schema list` pour les identifiants disponibles."
            )
        })
}

pub(crate) fn list() -> Result<(), String> {
    let schemas = SCHEMAS
        .iter()
        .map(|file| {
            let (title, description) = schema_metadata(file);
            json!({
                "id": schema_id(file.filename),
                "filename": file.filename,
                "path": schema_path(file.filename),
                "title": title,
                "description": description,
            })
        })
        .collect::<Vec<_>>();
    print_json(&json!({
        "schema_version": 1,
        "schemas": schemas,
    }))
}

/// Objets du schéma qui décrivent une action ou une commande nommée.
fn collect_action_variants<'a>(node: &'a Value, out: &mut Vec<(&'a str, &'a Value)>) {
    match node {
        Value::Array(items) => items
            .iter()
            .for_each(|item| collect_action_variants(item, out)),
        Value::Object(fields) => {
            for keyword in ["oneOf", "anyOf"] {
                for variant in fields.get(keyword).and_then(Value::as_array).into_iter().flatten() {
                    for key in ["action", "command"] {
                        let rule = &variant["properties"][key];
                        let names = rule["enum"].as_array().into_iter().flatten();
                        out.extend(
                            names
                                .chain(rule.get("const"))
                                .filter_map(Value::as_str)
                                .map(|name| (name, variant)),
                        );
                    }
                }
            }
            fields
                .values()
                .for_each(|item| collect_action_variants(item, out));
        }
        _ => {}
    }
}

fn collect_def_names(node: &Value, out: &mut BTreeSet<String>) {
    match node {
        Value::Array(items) => items.iter().for_each(|item| collect_def_names(item, out)),
        Value::Object(fields) => {
            if let Some(name) = fields
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|target| target.strip_prefix("#/$defs/"))
            {
                out.insert(name.split('/').next().unwrap_or(name).to_owned());
            }
            fields.values().for_each(|item| collect_def_names(item, out));
        }
        _ => {}
    }
}

/// Les seules définitions nécessaires au fragment, y compris celles qu'elles citent entre elles.
fn referenced_defs(schema: &Value, fragment: &Value) -> Map<String, Value> {
    let mut pending = BTreeSet::new();
    collect_def_names(fragment, &mut pending);
    let mut defs = Map::new();
    while let Some(name) = pending.pop_first() {
        if defs.contains_key(&name) {
            continue;
        }
        if let Some(definition) = schema["$defs"].get(&name) {
            collect_def_names(definition, &mut pending);
            defs.insert(name, definition.clone());
        }
    }
    defs
}

fn slice_by_action(schema: &Value, action: &str) -> Result<Value, String> {
    let mut variants = Vec::new();
    collect_action_variants(schema, &mut variants);
    let mut matches: Vec<&Value> = Vec::new();
    for (name, variant) in &variants {
        if *name == action && !matches.contains(variant) {
            matches.push(variant);
        }
    }
    match matches.as_slice() {
        [] => {
            let names: BTreeSet<&str> = variants.iter().map(|(name, _)| *name).collect();
            Err(if names.is_empty() {
                "Ce schéma ne distingue aucune action : retire --action ou utilise --pointer.".into()
            } else {
                format!(
                    "Action inconnue : {action}. Actions disponibles : {}.",
                    names.into_iter().collect::<Vec<_>>().join(", ")
                )
            })
        }
        [variant] => Ok((*variant).clone()),
        several => Ok(json!({ "oneOf": several })),
    }
}

fn slice_by_pointer(schema: &Value, pointer: &str) -> Result<Value, String> {
    let path = pointer.strip_prefix('#').unwrap_or(pointer);
    schema.pointer(path).cloned().ok_or_else(|| {
        let mut known: Vec<String> = schema["$defs"]
            .as_object()
            .into_iter()
            .flat_map(|defs| defs.keys().map(|name| format!("/$defs/{name}")))
            .collect();
        known.push("/properties".to_owned());
        format!(
            "Pointeur introuvable : {pointer}. Points d'entrée : {}.",
            known.join(", ")
        )
    })
}

pub(crate) fn show(identifier: &str, options: &[String]) -> Result<(), String> {
    let file = find(identifier)?;
    let schema = serde_json::from_str::<Value>(file.content)
        .map_err(|error| format!("Le schéma {} est illisible : {error}", file.filename))?;
    let mut response = json!({
        "schema_version": 1,
        "id": schema_id(file.filename),
        "filename": file.filename,
    });
    let fragment = match options {
        [] => {
            response["schema"] = schema;
            return print_json(&response);
        }
        [flag, action] if flag == "--action" => {
            response["action"] = json!(action);
            slice_by_action(&schema, action)?
        }
        [flag, pointer] if flag == "--pointer" => {
            response["pointer"] = json!(pointer);
            slice_by_pointer(&schema, pointer)?
        }
        _ => {
            return Err(
                "Usage : agent schema show <id> [--action <nom> | --pointer </$defs/...>].".into(),
            );
        }
    };
    let defs = referenced_defs(&schema, &fragment);
    response["schema"] = fragment;
    if !defs.is_empty() {
        response["$defs"] = Value::Object(defs);
    }
    // Une tranche sert à économiser du contexte : pas d'indentation.
    println!("{response}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        SCHEMAS, Value, find, referenced_defs, schema_id, slice_by_action, slice_by_pointer,
    };
    use std::collections::BTreeSet;

    #[test]
    fn every_schema_file_on_disk_is_indexed() {
        let directory = crate::workspace_root().join("schemas");
        let mut on_disk = BTreeSet::new();
        for entry in std::fs::read_dir(&directory).expect("schemas directory is readable") {
            let entry = entry.expect("schema entry is readable");
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".schema.json") {
                on_disk.insert(name);
            }
        }
        let indexed = SCHEMAS
            .iter()
            .map(|file| file.filename.to_owned())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            on_disk, indexed,
            "every *.schema.json under backend/desktop/schemas must be declared in SCHEMAS"
        );
    }

    #[test]
    fn schema_show_action_returns_one_variant_and_only_its_definitions() {
        let file = find("desktop-command.v1").unwrap();
        let schema: Value = serde_json::from_str(file.content).unwrap();
        let variant = slice_by_action(&schema, "studio_reveal").unwrap();
        assert_eq!(variant["properties"]["action"]["const"], "studio_reveal");
        let defs = referenced_defs(&schema, &variant);
        assert!(defs.contains_key("id"));
        assert!(!defs.contains_key("studioRenderOperation"));
        assert!(variant.to_string().len() < 4_096);

        let error = slice_by_action(&schema, "inconnue").unwrap_err();
        assert!(error.contains("studio_reveal"));
        let nested = slice_by_pointer(&schema, "#/$defs/studioRenderOperation").unwrap();
        assert!(nested.is_object());
        assert!(slice_by_pointer(&schema, "/absent").unwrap_err().contains("/$defs/id"));
    }

    #[test]
    fn schema_ids_and_files_resolve() {
        for file in SCHEMAS {
            assert!(serde_json::from_str::<serde_json::Value>(file.content).is_ok());
            assert!(find(file.filename).is_ok());
            assert!(find(schema_id(file.filename)).is_ok());
        }
        assert!(find("unknown.v1").is_err());
    }

    #[test]
    fn desktop_command_schema_enforces_specialized_studio_contracts() {
        let schema: serde_json::Value = serde_json::from_str(
            find("desktop-command.v1.schema.json")
                .expect("Desktop schema")
                .content,
        )
        .expect("Desktop schema JSON");
        let validator = jsonschema::validator_for(&schema).expect("Desktop schema compiles");
        let request = |command| {
            serde_json::json!({
                "schema_version": 1,
                "request_id": "lot4-request",
                "session_id": "lot4-session",
                "agent_id": "lot4-test",
                "command": command,
            })
        };
        let tts = |operation| {
            request(serde_json::json!({
                "action": "studio_audio_tts",
                "project_id": "project-a",
                "operation": operation,
            }))
        };
        let review = |review| {
            request(serde_json::json!({
                "action": "studio_review_control",
                "project_id": "project-a",
                "review": review,
            }))
        };

        for command in [
            tts(serde_json::json!({
                "action": "open",
                "text": "Bonjour",
                "purpose": "audition",
                "voice": "denise",
                "language": "fr",
                "profile": "natural"
            })),
            tts(serde_json::json!({
                "action": "generate",
                "text": "Narration",
                "purpose": "narration",
                "voice": "female",
                "language": "auto",
                "profile": "warm"
            })),
            tts(serde_json::json!({"action": "approve"})),
            tts(serde_json::json!({"action": "insert"})),
            tts(serde_json::json!({"action": "close"})),
            review(
                serde_json::json!({"review": "comparison", "transport": "step", "step_frames": -1}),
            ),
            review(serde_json::json!({"review": "comparison", "slot": 1, "linked": true})),
            review(serde_json::json!({"review": "comparison", "montage_linked": false})),
            review(serde_json::json!({"review": "video", "version_id": "v1"})),
            review(serde_json::json!({"review": "video", "transport": "first"})),
            review(
                serde_json::json!({"review": "design", "revision_id": "rev-1", "anchor_mode": "point", "zoom": 2.0}),
            ),
            review(serde_json::json!({"review": "design", "fit": true})),
        ] {
            assert!(
                validator.is_valid(&command),
                "valid command rejected: {command}"
            );
        }

        for command in [
            tts(serde_json::json!({"action": "generate"})),
            tts(serde_json::json!({"action": "close", "text": "unexpected"})),
            tts(
                serde_json::json!({"action": "generate", "text": "x", "purpose": "audition", "voice": "02", "language": "fr", "profile": "natural"}),
            ),
            tts(
                serde_json::json!({"action": "generate", "text": "x", "purpose": "audition", "voice": "fr-FR-DeniseNeural", "language": "fr", "profile": "natural"}),
            ),
            tts(
                serde_json::json!({"action": "generate", "text": "x", "purpose": "audition", "voice": "denise", "language": "en", "profile": "natural"}),
            ),
            tts(
                serde_json::json!({"action": "generate", "text": "x", "purpose": "audition", "voice": "FR-fr-HENRINEURAL", "language": "fr", "profile": "natural"}),
            ),
            tts(
                serde_json::json!({"action": "generate", "text": "x".repeat(1_501), "purpose": "audition", "voice": "female", "language": "fr", "profile": "natural"}),
            ),
            review(
                serde_json::json!({"review": "comparison", "transport": "step", "step_frames": 0}),
            ),
            review(serde_json::json!({"review": "comparison", "slot": 5, "linked": true})),
            review(serde_json::json!({"review": "comparison", "linked": true})),
            review(serde_json::json!({"review": "comparison"})),
            review(serde_json::json!({"review": "video", "render_id": "r1", "version_id": "v1"})),
            review(serde_json::json!({"review": "video", "render_id": "r1", "transport": "first"})),
            review(serde_json::json!({"review": "video", "transport": "step"})),
            review(serde_json::json!({"review": "design", "zoom": 0.1})),
            review(serde_json::json!({"review": "design", "fit": true, "zoom": 1.0})),
            review(serde_json::json!({"review": "design"})),
        ] {
            assert!(
                !validator.is_valid(&command),
                "invalid command accepted: {command}"
            );
        }
    }

    #[test]
    fn desktop_command_schema_enforces_lot_1_chronology_and_transport_contracts() {
        let schema: serde_json::Value = serde_json::from_str(
            find("desktop-command.v1.schema.json")
                .expect("Desktop schema")
                .content,
        )
        .expect("Desktop schema JSON");
        let validator = jsonschema::validator_for(&schema).expect("Desktop schema compiles");
        let request = |command| {
            serde_json::json!({
                "schema_version": 1,
                "request_id": "lot1-request",
                "session_id": "lot1-session",
                "agent_id": "lot1-test",
                "command": command,
            })
        };
        let chronology = |operation| {
            request(serde_json::json!({
                "action": "studio_chronology",
                "project_id": "project-a",
                "operation": operation,
            }))
        };
        let timeline = |live_action| {
            request(serde_json::json!({
                "action": "studio_timeline_action",
                "project_id": "project-a",
                "composition_id": "composition-a",
                "live_action": live_action,
            }))
        };

        for command in [
            chronology(serde_json::json!({"action": "create"})),
            chronology(serde_json::json!({"action": "select", "composition_id": "composition-a"})),
            chronology(
                serde_json::json!({"action": "rename", "composition_id": "composition-a", "name": "Chronologie 01"}),
            ),
            chronology(
                serde_json::json!({"action": "duplicate", "composition_id": "composition-a"}),
            ),
            chronology(
                serde_json::json!({"action": "set_primary", "composition_id": "composition-a"}),
            ),
            chronology(
                serde_json::json!({"action": "delete", "composition_id": "composition-a", "expected_revision": 7}),
            ),
            timeline(serde_json::json!("seek_start")),
            timeline(serde_json::json!("seek_end")),
            timeline(serde_json::json!({"step_frames": {"frames": -10_000}})),
            timeline(serde_json::json!({"step_frames": {"frames": 10_000}})),
            timeline(serde_json::json!({"step_seconds": {"seconds": -3600}})),
            timeline(serde_json::json!({"step_seconds": {"seconds": 3600}})),
        ] {
            assert!(
                validator.is_valid(&command),
                "valid command rejected: {command}"
            );
        }

        for command in [
            chronology(serde_json::json!({"action": "create", "name": "unexpected"})),
            chronology(serde_json::json!({"action": "select"})),
            chronology(
                serde_json::json!({"action": "rename", "composition_id": "composition-a", "name": " "}),
            ),
            chronology(
                serde_json::json!({"action": "delete", "composition_id": "", "expected_revision": 7}),
            ),
            chronology(serde_json::json!({"action": "delete", "composition_id": "composition-a"})),
            chronology(
                serde_json::json!({"action": "delete", "composition_id": "composition-a", "expected_revision": -1}),
            ),
            timeline(serde_json::json!({"step_frames": {"frames": 0}})),
            timeline(serde_json::json!({"step_frames": {"frames": 10_001}})),
            timeline(serde_json::json!({"step_seconds": {"seconds": 0}})),
            timeline(serde_json::json!({"step_seconds": {"seconds": 3600.5}})),
            timeline(serde_json::json!({"step_seconds": {"seconds": 3601}})),
            timeline(serde_json::json!({"seek_start": {}})),
        ] {
            assert!(
                !validator.is_valid(&command),
                "invalid command accepted: {command}"
            );
        }
    }

    #[test]
    fn desktop_command_schema_enforces_lot_5_shell_panel_and_dossier_contracts() {
        let schema: serde_json::Value = serde_json::from_str(
            find("desktop-command.v1.schema.json")
                .expect("Desktop schema")
                .content,
        )
        .expect("Desktop schema JSON");
        let validator = jsonschema::validator_for(&schema).expect("Desktop schema compiles");
        let request = |command| {
            serde_json::json!({
                "schema_version": 1,
                "request_id": "lot5-request",
                "session_id": "lot5-session",
                "agent_id": "lot5-test",
                "command": command,
            })
        };
        let shell = |preferences| {
            request(serde_json::json!({
                "action": "shell_preferences",
                "preferences": preferences,
            }))
        };
        let panel = |operation| {
            request(serde_json::json!({
                "action": "work_panel_control",
                "operation": operation,
            }))
        };
        let timeline = |live_action| {
            request(serde_json::json!({
                "action": "studio_timeline_action",
                "project_id": "project-a",
                "composition_id": "composition-a",
                "live_action": live_action,
            }))
        };

        for command in [
            shell(serde_json::json!({"ui_appearance": "auto"})),
            shell(serde_json::json!({"ui_density": "compact"})),
            shell(serde_json::json!({"browser_restore_tabs": false})),
            shell(serde_json::json!({"panel_visible": true, "panel_dock": "right"})),
            shell(serde_json::json!({"panel_expanded": false})),
            shell(serde_json::json!({"editing_studio_compact_layout": true})),
            shell(serde_json::json!({"reset_layout": true})),
            panel(serde_json::json!({"action": "close_tab", "tab": "dossier"})),
            panel(
                serde_json::json!({"action": "open_dossier", "folder_id": "00000016", "active_document": null}),
            ),
            panel(
                serde_json::json!({"action": "open_dossier", "folder_id": "00000016", "active_document": "prompt:Scenes/scene-01.md"}),
            ),
            panel(serde_json::json!({"action": "select_document", "active_document": "users.md"})),
            panel(
                serde_json::json!({"action": "open_media", "path": "C:/medias/00000016/01_sources/images/source.png"}),
            ),
            panel(
                serde_json::json!({"action": "open_media", "path": "\\\\server\\share\\source.png"}),
            ),
            panel(
                serde_json::json!({"action": "open_artifact_preview", "artifact_id": "artifact-0f3b7c21"}),
            ),
            panel(serde_json::json!({"action": "close_media"})),
            request(serde_json::json!({"action": "navigate", "destination": "history"})),
            request(serde_json::json!({"action": "navigate", "destination": "sites"})),
            request(serde_json::json!({"action": "navigate", "destination": "project-media"})),
            request(serde_json::json!({"action": "navigate", "destination": "module:motion"})),
            timeline("play"),
        ] {
            assert!(
                validator.is_valid(&command),
                "valid command rejected: {command}"
            );
        }

        for command in [
            panel(serde_json::json!({"action": "open_artifact_preview", "artifact_id": ""})),
            panel(
                serde_json::json!({"action": "open_artifact_preview", "artifact_id": "../artifact"}),
            ),
            panel(
                serde_json::json!({"action": "open_artifact_preview", "artifact_id": "artifact-a", "path": "C:/outside.png"}),
            ),
            request(serde_json::json!({"action": "navigate", "destination": "reference:missing"})),
            request(serde_json::json!({"action": "navigate", "destination": "module:unknown"})),
            shell(serde_json::json!({})),
            shell(serde_json::json!({"ui_appearance": "light", "ui_density": "compact"})),
            shell(serde_json::json!({"panel_visible": false, "panel_expanded": true})),
            shell(serde_json::json!({"reset_layout": true, "panel_visible": true})),
            shell(serde_json::json!({"reset_layout": false})),
            shell(serde_json::json!({"unknown_setting": true})),
            panel(serde_json::json!({"action": "close_tab", "tab": "output"})),
            panel(
                serde_json::json!({"action": "open_dossier", "folder_id": "00000016", "document": "users.md"}),
            ),
            panel(serde_json::json!({"action": "select_document", "document": "users.md"})),
            panel(
                serde_json::json!({"action": "select_document", "active_document": "prompt:Scenes/../outside.md"}),
            ),
            panel(serde_json::json!({"action": "select_document", "active_document": "prompt:."})),
            panel(serde_json::json!({"action": "select_document", "active_document": "prompt:.."})),
            panel(
                serde_json::json!({"action": "select_document", "active_document": "prompt:Scenes/."}),
            ),
            panel(
                serde_json::json!({"action": "select_document", "active_document": "prompt:Scenes/.."}),
            ),
            panel(
                serde_json::json!({"action": "open_media", "path": "medias/00000016/source.png"}),
            ),
            timeline("step_backward_frame"),
            timeline("step_forward_frame"),
            timeline("step_backward_second"),
            timeline("step_forward_second"),
            timeline("go_to_start"),
            timeline("go_to_end"),
        ] {
            assert!(
                !validator.is_valid(&command),
                "invalid command accepted: {command}"
            );
        }
    }

    #[test]
    fn desktop_command_schema_enforces_lot_2_studio_controls() {
        let schema: serde_json::Value = serde_json::from_str(
            find("desktop-command.v1.schema.json")
                .expect("Desktop schema")
                .content,
        )
        .expect("Desktop schema JSON");
        let validator = jsonschema::validator_for(&schema).expect("Desktop schema compiles");
        let wrap = |command| {
            serde_json::json!({
                "schema_version": 1,
                "request_id": "lot2-request",
                "session_id": "lot2-session",
                "agent_id": "lot2-test",
                "command": command,
            })
        };

        for valid in [
            wrap(serde_json::json!({
                "action": "studio_render_control",
                "project_id": "project-a",
                "operation": {"action": "start_full_export", "composition_id": "comp-1", "expected_revision": 2}
            })),
            wrap(serde_json::json!({
                "action": "studio_render_control",
                "project_id": "project-a",
                "operation": {"action": "start_work_area_subrender", "composition_id": "comp-1", "expected_revision": 2, "in_us": 0, "out_us": 2000000}
            })),
            wrap(serde_json::json!({
                "action": "studio_silence_control",
                "project_id": "project-a",
                "operation": {"action": "analyze", "composition_id": "comp-1", "clip_id": "clip-1", "threshold_db": -36.0}
            })),
            wrap(serde_json::json!({
                "action": "studio_speech_control",
                "project_id": "project-a",
                "operation": {"action": "analyze", "composition_id": "comp-1", "clip_id": "clip-1", "sensitivity": "prudent"}
            })),
        ] {
            assert!(
                validator.is_valid(&valid),
                "valid Lot 2 command rejected: {valid}"
            );
        }

        for invalid in [
            wrap(serde_json::json!({
                "action": "studio_render_control",
                "project_id": "project-a",
                "operation": {"action": "start_work_area_subrender", "composition_id": "comp-1", "expected_revision": 2, "in_us": 0}
            })),
            wrap(serde_json::json!({
                "action": "studio_silence_control",
                "project_id": "project-a",
                "operation": {"action": "analyze", "composition_id": "comp-1", "clip_id": "clip-1", "threshold_db": 0.0}
            })),
            wrap(serde_json::json!({
                "action": "studio_speech_control",
                "project_id": "project-a",
                "operation": {"action": "analyze", "composition_id": "comp-1", "clip_id": "clip-1", "sensitivity": "aggressive"}
            })),
        ] {
            assert!(
                !validator.is_valid(&invalid),
                "invalid Lot 2 command accepted: {invalid}"
            );
        }
    }

    #[test]
    fn desktop_command_schema_enforces_lot_3_studio_controls() {
        let schema: serde_json::Value = serde_json::from_str(
            find("desktop-command.v1.schema.json")
                .expect("Desktop schema")
                .content,
        )
        .expect("Desktop schema JSON");
        let validator = jsonschema::validator_for(&schema).expect("Desktop schema compiles");
        let wrap = |command| {
            serde_json::json!({
                "schema_version": 1,
                "request_id": "lot3-request",
                "session_id": "lot3-session",
                "agent_id": "lot3-test",
                "command": command,
            })
        };
        let review = |review| {
            wrap(serde_json::json!({
                "action": "studio_review_control",
                "project_id": "project-a",
                "review": review,
            }))
        };
        let capture = |operation| {
            wrap(serde_json::json!({
                "action": "studio_video_capture_control",
                "project_id": "project-a",
                "operation": operation,
            }))
        };
        let visuals = |operation| {
            wrap(serde_json::json!({
                "action": "studio_script_visuals_control",
                "project_id": "project-a",
                "operation": operation,
            }))
        };

        for valid in [
            review(serde_json::json!({"review": "comparison", "visible_count": 3})),
            review(
                serde_json::json!({"review": "comparison", "slot": 2, "source_id": "reference-1"}),
            ),
            review(
                serde_json::json!({"review": "comparison", "slot": 1, "seek_us": 1500000, "loop_in_us": 0, "loop_out_us": 2000000}),
            ),
            review(
                serde_json::json!({"review": "comparison", "focused_slot": 2, "visible_count": 2}),
            ),
            review(
                serde_json::json!({"review": "design", "compare": true, "pan": [10.0, -5.0], "sync_composition": true}),
            ),
            capture(
                serde_json::json!({"action": "select_video", "video_path": "C:/medias/clip.mp4"}),
            ),
            capture(serde_json::json!({"action": "set_mode", "mode": "every_second"})),
            capture(serde_json::json!({"action": "extract"})),
            capture(serde_json::json!({"action": "select_frame", "index": 3})),
            capture(serde_json::json!({"action": "step_frame", "delta": -1})),
            capture(serde_json::json!({"action": "purge", "confirm": false})),
            visuals(serde_json::json!({"action": "select", "placement_id": "placement-1"})),
            visuals(
                serde_json::json!({"action": "reload_document", "confirm_discard_dirty": true}),
            ),
            visuals(serde_json::json!({"action": "save_draft"})),
            visuals(serde_json::json!({"action": "select_shot", "shot_id": "place-1"})),
            visuals(serde_json::json!({"action": "select_scene", "scene_id": "passage-1"})),
            visuals(serde_json::json!({"action": "seek", "playhead_us": 1_500_000})),
            visuals(serde_json::json!({"action": "refresh"})),
        ] {
            assert!(
                validator.is_valid(&valid),
                "valid Lot 3 command rejected: {valid}"
            );
        }

        for invalid in [
            review(serde_json::json!({"review": "comparison", "visible_count": 5})),
            review(serde_json::json!({"review": "comparison", "source_id": "reference-1"})),
            review(
                serde_json::json!({"review": "comparison", "slot": 1, "clear_slot": true, "seek_us": 0}),
            ),
            review(serde_json::json!({"review": "comparison", "slot": 1, "seek_us": -1})),
            review(serde_json::json!({"review": "design", "pan": [20000.0, 0.0]})),
            review(serde_json::json!({"review": "design", "fit": true, "pan": [5.0, 0.0]})),
            capture(serde_json::json!({"action": "select_video", "video_path": ""})),
            capture(serde_json::json!({"action": "set_mode", "mode": "fast"})),
            capture(serde_json::json!({"action": "step_frame", "delta": 5000})),
            capture(serde_json::json!({"action": "purge"})),
            visuals(serde_json::json!({"action": "select"})),
            visuals(serde_json::json!({"action": "reload_document"})),
        ] {
            assert!(
                !validator.is_valid(&invalid),
                "invalid Lot 3 command accepted: {invalid}"
            );
        }
    }

    #[test]
    fn lot_3_cli_schemas_validate_edit_transfer_and_captures_requests() {
        let edit_schema: serde_json::Value = serde_json::from_str(
            find("script-visual-edit.v1.schema.json")
                .expect("edit schema")
                .content,
        )
        .unwrap();
        let edit_validator = jsonschema::validator_for(&edit_schema).unwrap();
        assert!(edit_validator.is_valid(&serde_json::json!({
            "schema_version": 1,
            "project_id": "project-1",
            "expected_revision": 2,
            "operations": [
                {"op": "set_placement_review_state", "placement_id": "pl-1", "review_state": "approved"},
                {"op": "refresh_voice_reference", "composition_id": "comp-1", "voice_clip_id": "v1"}
            ]
        })));
        assert!(!edit_validator.is_valid(&serde_json::json!({
            "schema_version": 1,
            "project_id": "project-1",
            "expected_revision": 0,
            "operations": []
        })));

        let transfer_schema: serde_json::Value = serde_json::from_str(
            find("script-visual-transfer.v1.schema.json")
                .expect("transfer schema")
                .content,
        )
        .unwrap();
        let transfer_validator = jsonschema::validator_for(&transfer_schema).unwrap();
        assert!(transfer_validator.is_valid(&serde_json::json!({
            "schema_version": 1,
            "project_id": "project-1",
            "composition_id": "comp-1",
            "track_id": "track-v2",
            "placement_id": "pl-1"
        })));

        let capture_schema: serde_json::Value = serde_json::from_str(
            find("captures-extract-request.v1.schema.json")
                .expect("captures schema")
                .content,
        )
        .unwrap();
        let capture_validator = jsonschema::validator_for(&capture_schema).unwrap();
        assert!(capture_validator.is_valid(&serde_json::json!({
            "schema_version": 1,
            "project_id": "project-1",
            "media_id": "media-1",
            "mode": "intelligent"
        })));
        assert!(!capture_validator.is_valid(&serde_json::json!({
            "schema_version": 1,
            "project_id": "project-1",
            "media_id": "media-1",
            "mode": "fast"
        })));
    }

    #[test]
    fn lot_4_schemas_cover_skills_capcut_browser_and_gemini() {
        let desktop_schema: serde_json::Value =
            serde_json::from_str(find("desktop-command.v1.schema.json").unwrap().content).unwrap();
        let desktop = jsonschema::validator_for(&desktop_schema).unwrap();
        let request = |command| {
            serde_json::json!({
                "schema_version": 1,
                "request_id": "lot4-request",
                "session_id": "lot4-session",
                "agent_id": "lot4-test",
                "command": command,
            })
        };
        let skill = serde_json::json!({
            "name_fr": "Nom",
            "category_fr": "Catégorie",
            "summary_fr": "Résumé",
            "intent_fr": "Intention",
            "use_when_fr": "Quand",
            "prompt_template_fr": "Consigne",
        });

        for command in [
            request(
                serde_json::json!({"action":"studio_skills_control","project_id":"project-a","operation":{"action":"create","section":"audio","skill":skill}}),
            ),
            request(
                serde_json::json!({"action":"studio_skills_control","project_id":"project-a","operation":{"action":"create","section":"visual_research","skill":skill}}),
            ),
            request(
                serde_json::json!({"action":"studio_skills_control","project_id":"project-a","operation":{"action":"hard_delete","section":"audio","id":"skill-1","confirm":true}}),
            ),
            request(
                serde_json::json!({"action":"studio_capcut_control","project_id":"project-a","operation":{"action":"run_preflight"}}),
            ),
            request(
                serde_json::json!({"action":"studio_capcut_control","project_id":"project-a","operation":{"action":"set_transition_workspace","open":false}}),
            ),
            request(
                serde_json::json!({"action":"browser_control","operation":{"action":"create_session","name":"Recherche"}}),
            ),
            request(
                serde_json::json!({"action":"browser_control","operation":{"action":"activate_tab","page_id":"page-1"}}),
            ),
        ] {
            assert!(
                desktop.is_valid(&command),
                "valid command rejected: {command}"
            );
        }
        for command in [
            request(
                serde_json::json!({"action":"studio_skills_control","project_id":"project-a","operation":{"action":"hard_delete","section":"audio","id":"skill-1","confirm":false}}),
            ),
            request(
                serde_json::json!({"action":"studio_skills_control","project_id":"project-a","operation":{"action":"create","section":"audio","skill":{"name_fr":" "}}}),
            ),
            request(
                serde_json::json!({"action":"studio_capcut_control","project_id":"project-a","operation":{"action":"plan_apply"}}),
            ),
            request(
                serde_json::json!({"action":"browser_control","operation":{"action":"create_session","name":"a".repeat(49)}}),
            ),
            request(
                serde_json::json!({"action":"browser_control","operation":{"action":"create_session","name":" "}}),
            ),
            request(
                serde_json::json!({"action":"studio_audio_tts","project_id":"project-a","operation":{"action":"generate_gemini","text":"a".repeat(1501),"purpose":"audition","voice":"Kore","authorization":"demande-explicite"}}),
            ),
            request(
                serde_json::json!({"action":"studio_audio_tts","project_id":"project-a","operation":{"action":"open_gemini","text":"Bonjour","voice":"invalid voice"}}),
            ),
            request(
                serde_json::json!({"action":"studio_audio_tts","project_id":"project-a","operation":{"action":"regenerate_candidate","clip_id":"clip-1","text":" "}}),
            ),
        ] {
            assert!(
                !desktop.is_valid(&command),
                "invalid command accepted: {command}"
            );
        }

        let edit_schema: serde_json::Value =
            serde_json::from_str(find("skills-edit-request.v1.schema.json").unwrap().content)
                .unwrap();
        let edit = jsonschema::validator_for(&edit_schema).unwrap();
        for valid in [
            serde_json::json!({"schema_version":1,"action":"create","section":"audio","skill":skill}),
            serde_json::json!({"schema_version":1,"action":"update","section":"text_motion","skill_id":"skill-1","skill":skill}),
            serde_json::json!({"schema_version":1,"action":"soft_delete","section":"audio","skill_id":"skill-1"}),
            serde_json::json!({"schema_version":1,"action":"restore","section":"video_montage","skill_id":"skill-1"}),
            serde_json::json!({"schema_version":1,"action":"restore_all","section":"visual_research"}),
            serde_json::json!({"schema_version":1,"action":"hard_delete","section":"audio","skill_id":"skill-1","confirm":true}),
        ] {
            assert!(edit.is_valid(&valid), "valid skills edit rejected: {valid}");
        }
        for invalid in [
            serde_json::json!({"schema_version":1,"action":"create","section":"audio"}),
            serde_json::json!({"schema_version":1,"action":"update","section":"audio","skill":skill}),
            serde_json::json!({"schema_version":1,"action":"soft_delete","section":"audio"}),
            serde_json::json!({"schema_version":1,"action":"hard_delete","section":"audio","skill_id":"skill-1"}),
            serde_json::json!({"schema_version":1,"action":"hard_delete","section":"audio","skill_id":"skill-1","confirm":false}),
            serde_json::json!({"schema_version":1,"action":"create","section":"unknown","skill":skill}),
            serde_json::json!({"schema_version":1,"action":"create","section":"audio","skill":{"name_fr":" "}}),
        ] {
            assert!(
                !edit.is_valid(&invalid),
                "invalid skills edit accepted: {invalid}"
            );
        }

        let prompt_schema: serde_json::Value =
            serde_json::from_str(find("skills-render-prompt.v1.schema.json").unwrap().content)
                .unwrap();
        let prompt = jsonschema::validator_for(&prompt_schema).unwrap();
        for valid in [
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"audio","skill_id":"skill-1"}),
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"text_motion","skill_id":"skill-1","playhead_us":12000000,"clip_id":"clip-1"}),
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"video_montage","skill_id":"skill-1","clip_id":null}),
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"visual_research","skill_id":"skill-1"}),
        ] {
            assert!(
                prompt.is_valid(&valid),
                "valid prompt request rejected: {valid}"
            );
        }
        for invalid in [
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"audio"}),
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"unknown","skill_id":"skill-1"}),
            serde_json::json!({"schema_version":1,"project_id":"project-1","composition_id":"comp-1","section":"audio","skill_id":"skill-1","playhead_us":-1}),
        ] {
            assert!(
                !prompt.is_valid(&invalid),
                "invalid prompt request accepted: {invalid}"
            );
        }
    }

    #[test]
    fn script_visual_edit_and_import_schemas_cover_working_card_and_authorization() {
        let edit_schema: serde_json::Value =
            serde_json::from_str(find("script-visual-edit.v1.schema.json").unwrap().content)
                .unwrap();
        let edit = jsonschema::validator_for(&edit_schema).unwrap();
        let valid_edit = serde_json::json!({
            "schema_version": 1,
            "project_id": "proj-1",
            "composition_id": "comp-1",
            "expected_revision": 2,
            "user_authorization": "Validé par l'utilisateur",
            "operations": [
                {
                    "op": "set_placement_review_state",
                    "placement_id": "pl-1",
                    "review_state": "approved"
                },
                {
                    "op": "set_passage_visual_spec",
                    "passage_id": "p-1",
                    "contract": {
                        "mode": "literal_subject",
                        "shown": "Un camion de face",
                        "must_show": ["camion|poids lourd"],
                        "trigger_word": "camion"
                    }
                }
            ]
        });
        assert!(edit.is_valid(&valid_edit), "valid edit with auth/comp rejected");

        let import_schema: serde_json::Value = serde_json::from_str(
            find("script-visual-agent-import.v1.schema.json")
                .unwrap()
                .content,
        )
        .unwrap();
        let import = jsonschema::validator_for(&import_schema).unwrap();
        let valid_import = serde_json::json!({
            "schema_version": 1,
            "project_id": "proj-1",
            "expected_revision": 1,
            "request_id": "11111111-1111-4111-8111-111111111111",
            "candidates": [
                {
                    "candidate_id": "22222222-2222-4222-8222-222222222222",
                    "kind": "image",
                    "title": "Carte provisoire",
                    "rationale": "Test",
                    "recommendation_role": "recommended",
                    "media_path": "C:/tmp/a.png",
                    "media_sha256": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "is_working_card": true
                }
            ]
        });
        assert!(
            import.is_valid(&valid_import),
            "valid import with is_working_card rejected"
        );
        let mut invalid_import = valid_import.clone();
        invalid_import["candidates"][0]["is_working_card"] = serde_json::json!("yes");
        assert!(
            !import.is_valid(&invalid_import),
            "non-boolean is_working_card accepted"
        );
    }
}
