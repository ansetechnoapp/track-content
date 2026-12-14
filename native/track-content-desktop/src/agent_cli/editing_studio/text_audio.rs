use super::{
    MAX_REQUEST_BYTES, PreviewStartPollAction, SCHEMA_VERSION, preview_report_matches_request,
    preview_start_poll_action, read_json,
};
use crate::agent_cli::print_json;
use crate::agent_runtime::{contract, store::Store};
use crate::editing_studio::{
    Composition, ReviewRecord, StudioStore, TEXT_AUDIO_SCHEMA_VERSION, TextAudioEdit,
};
use serde::Deserialize;
use serde_json::json;
use std::time::{Duration, Instant};

const MAX_TEXT_AUDIO_OPERATIONS: usize = 1_000;

/// Auto-bail `Script` pour une commande CLI d'écriture texte et voix.
#[cfg(not(test))]
fn begin_script_write(
    project_id: &str,
    summary: &str,
) -> Result<crate::workspace_leases::scoped::ScopedZoneLease, String> {
    let (owner_id, owner_label) = crate::workspace_leases::scoped::resolve_cli_owner(
        "cli_text_audio",
        "Agent Script",
    );
    crate::workspace_leases::scoped::ScopedZoneLease::acquire(
        crate::workspace_leases::LeaseAcquireRequest {
            account_id: None,
            project_id: project_id.to_owned(),
            scope_kind: Some(crate::workspace_leases::LeaseScopeKind::Script),
            resource_id: Some(project_id.to_owned()),
            owner_kind: Some(crate::workspace_leases::LeaseOwnerKind::Agent),
            owner_id,
            owner_label,
            owner_pid: Some(std::process::id()),
            mode: None,
            task_summary: summary.to_owned(),
            ttl_ms: None,
            progress_current: None,
            progress_total: None,
        },
        None,
        true,
    )
    .map_err(|error| error.message)
}
const DEFAULT_SCRIPT_PAGE_CHARS: usize = 12_000;
const MAX_SCRIPT_PAGE_CHARS: usize = 50_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    operations: Vec<TextAudioEdit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReviewRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    record: ReviewRecord,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    start_us: i64,
    end_us: i64,
    #[serde(default)]
    frame_times_us: Vec<i64>,
}

pub const COMMANDS: &[&str] = &[
    "editing-studio text-audio capabilities",
    "editing-studio text-audio show <project-id> <composition-id> [offset limit [script-offset script-limit]]",
    "editing-studio text-audio edit <request.json>",
    "editing-studio text-audio check <project-id> <composition-id>",
    "editing-studio text-audio preview <request.json>",
    "editing-studio text-audio review <request.json>",
];

pub fn catalogue() -> serde_json::Value {
    json!({
        "catalogue_version": 2,
        "text_audio_schema_version": TEXT_AUDIO_SCHEMA_VERSION,
        "commands": COMMANDS,
        "limits": {"script_characters": 200000, "show_script_default_page_characters": DEFAULT_SCRIPT_PAGE_CHARS, "show_script_max_page_characters": MAX_SCRIPT_PAGE_CHARS, "operations_per_batch": MAX_TEXT_AUDIO_OPERATIONS, "preview_seconds": 30, "preview_frame_targets": 120},
        "mutation_envelope": ["project_id", "composition_id", "expected_revision", "operations"],
        "operation_catalogue": [
            {"action":"set_script","parameters":{"text":{"type":"string","max_characters":200000}},"effect":"Edits linked TextClip.text or Voiceover narration_text while preserving existing clip IDs, tracks, timecodes, durations and media. When no source exists, materializes the Script as chronological TextClip items. A new trailing line or sentence appended after terminal punctuation creates new TextClip items after the existing Script sources, using estimated durations and an unlocked text track; it does not create TextPassage records."},
            {"action":"set_voiceover_script","parameters":{"clip_id":"existing Voiceover AudioClip ID","text":{"type":"string","max_characters":200000}},"effect":"Sets only the selected Voiceover.narration_text, preserving graphic TextClip contents; refreshes the chronological Script projection."},
            {"action":"set_script_timeline_sync","parameters":{"enabled":"boolean; true requires at least one timeline text or voiceover source"},"effect":"Enables or disables the chronological Script projection of TextClip.text and AudioClip.narration_text across tracks; clears the legacy passage source while leaving every TextPassage untouched. Edits keep each source clip and its timecode."},
            {"action":"generate_clips_from_manual_script","parameters":{"track_id":"optional unlocked text track ID","start_us":"optional first clip start","replace_existing":"optional boolean; clears the target track first"},"effect":"Materializes the manual Script as chronological TextClip items using estimated durations; keeps existing IDs when the source already exists."},
            {"action":"clear_text_track","parameters":{"track_id":"optional text track ID; omit to clear every text track"},"effect":"Removes the TextClip items of one track (or all of them) without touching treatments, passages or audio."},
            {"action":"reconcile_script_live","parameters":{"text":{"type":"string","max_characters":200000},"auto_ripple":"optional boolean"},"effect":"Reconciles the live Script with the timeline text sources: rewritten lines keep their clip identity, new lines are appended after the last source and removals follow auto_ripple."},
            {"action":"set_passage_source_track","parameters":{"track_id":"track ID, '*all*' for all text tracks (legacy mode), or null for Script manuel"},"effect":"Legacy passage mode: derives the script and one passage per text block from the selected text track(s). It disables script_timeline_sync; null restores manual script editing."},
            {"action":"upsert_passage","parameters":{"passage":{"type":"TextPassage","max_tokens":50000}},"effect":"Creates or updates source, intent, accents, placement notes, explicit timing and stable token IDs."},
            {"action":"delete_passage","parameters":{"passage_id":"stable ID"},"effect":"Removes the passage; dependent sound, decoration and animation anchors are reported by check."},
            {"action":"set_review_state","parameters":{"passage_id":"stable ID","state":["to_prepare","in_progress","needs_review","reviewed"]},"explicit_only":true},
            {"action":"set_treatment","parameters":{"treatment":"TextTreatment"},"fields":["role","font_family","font_weight","line_height","letter_spacing_px","max_width_percent","wrap","outline","shadow","background","frame"]},
            {"action":"remove_treatment","parameters":{"clip_id":"text clip ID"}},
            {"action":"add_text_clip","parameters":{"clip":"TextClip","treatment":"optional TextTreatment"},"effect":"Refuses an existing clip ID; use update_text_clip for edits."},
            {"action":"update_text_clip","parameters":{"clip":"existing TextClip"}},
            {"action":"remove_text_clip","parameters":{"clip_id":"text clip ID"}},
            {"action":"apply_motion_template","fields":{"template_id":"catalogue ID","instance_id":"optional unique application ID","parameters":"model-specific typed inputs"},"effect":"Expands the shared text-motion catalogue into typed clips, treatments and animations in one atomic edit."},
            {"action":"set_creative_direction","parameters":{"direction":"CreativeDirection"}},
            {"action":"add_motion_element","parameters":{"element":"MotionElement"},"rendering_contract_ref":"motion_rendering"},
            {"action":"update_motion_element","parameters":{"element":"existing MotionElement"}},
            {"action":"remove_motion_element","parameters":{"element_id":"stable ID"}},
            {"action":"set_decoration","parameters":{"decoration":"TextDecoration"},"anchors":"token_ids use measured rendered word bounds"},
            {"action":"remove_decoration","parameters":{"decoration_id":"stable ID"}},
            {"action":"set_animation","parameters":{"animation":"TextAnimation"}},
            {"action":"set_animations","parameters":{"animations":"array of TextAnimation"},"atomic_batch":true},
            {"action":"remove_animation","parameters":{"animation_id":"stable ID"}},
            {"action":"set_audio_treatment","parameters":{"treatment":"AudioTreatment"},"fields":["envelope","anchor","ducking"]},
            {"action":"remove_audio_treatment","parameters":{"clip_id":"audio clip ID"}},
            {"action":"set_audio_bus_gain","parameters":{"bus":"voice|music|effects|master","gain":"linear gain, 0 to 2"},"effect":"Moves one mixer bus fader; the composition keeps the four bus gains."},
            {"action":"add_review","parameters":{"record":"ReviewRecord with revision equal to expected_revision"}},
            {"action":"resolve_issue","parameters":{"review_id":"stable ID","issue_id":"stable ID","resolved":"boolean"}}
        ],
        "parameter_limits": {
            "timing": {"unit":"microseconds","sources":["imported","estimated"],"estimated_requires_review":true},
            "font_weight": [100,900], "font_size_px": [8,240], "font_width_percent": [20,100],
            "frame_and_outline_width_px": [0,64], "animation_frame": [0,1000000],
            "animation_values": {"opacity":[0,1],"reveal_progress":[0,1],"scale":[0,20]},
            "audio_gain": [0,4], "audio_bus_gain": [0,2], "anchor_offset_us": [-30000000,30000000], "ducking_target_gain": [0,1]
        },
        "recipe_catalogue": [
            {"recipe":"fade","target":"block/group/token","generated_properties":["opacity"],"states":["enter","hold","exit"]},
            {"recipe":"slide","target":"block/group/token","generated_properties":["position_y"],"states":["enter","hold","exit"]},
            {"recipe":"group_reveal","target":"group; all passage groups if none selected","generated_properties":["reveal_progress"]},
            {"recipe":"word_reveal","target":"token; all passage words if none selected","generated_properties":["reveal_progress"]},
            {"recipe":"word_emphasis","target":"token; all passage words if none selected","generated_properties":["scale_x","scale_y"]},
            {"recipe":"frame_reveal","target":"block","generated_properties":["reveal_progress"],"also_sets":"TextTreatment.frame"}
        ],
        "examples": {
            "passage": {"passage_id":"passage-01","text":"Écoutez… le détail change !","script_start_char":0,"script_end_char":27,"start_us":1200000,"end_us":3200000,"timing_source":"imported","intent":"Créer une attente avant la révélation","accents":[{"token_ids":["word-detail"],"reason":"C’est le mot qui fait basculer le sens."}],"placement_notes":"Zone haute gauche; laisser le produit visible.","review_state":"in_progress","linked_clip_ids":["title-01"],"tokens":[{"token_id":"word-detail","text":"détail","start_us":2100000,"end_us":2450000,"timing_source":"imported","group_id":"idea-01"}]},
            "treatment": {"action":"set_treatment","treatment":{"clip_id":"title-01","role":"graphic","font_family":"Aptos","font_weight":700,"line_height":1.08,"letter_spacing_px":0,"max_width_percent":84,"wrap":true,"outline":{"color_hex":"#101719","width_px":2},"shadow":{"color_hex":"#000000","blur_px":5,"offset_x_px":2,"offset_y_px":2},"background":{"color_hex":"#101719CC","padding_x_px":16,"padding_y_px":10,"radius_px":8},"frame":{"color_hex":"#FFFFFF","width_px":2,"padding_px":18,"radius_px":10}}},
            "word_animation": {"action":"set_animation","animation":{"animation_id":"anim-word-detail","clip_id":"title-01","target":"token","target_id":"word-detail","recipe":"word_emphasis","keys":[{"property":"scale_x","frame":0,"value":1,"interpolation":"cubic_bezier"},{"property":"scale_x","frame":6,"value":1.12,"interpolation":"cubic_bezier"},{"property":"scale_x","frame":12,"value":1,"interpolation":"hold"}]}},
            "anchored_effect": {"action":"set_audio_treatment","treatment":{"clip_id":"sfx-01","envelope":[{"time_us":2100000,"gain":0.7},{"time_us":2500000,"gain":1}],"anchor":{"kind":"token","passage_id":"passage-01","token_id":"word-detail","offset_us":70000},"ducking":null}},
            "preview_request": {"schema_version":TEXT_AUDIO_SCHEMA_VERSION,"project_id":"project-01","composition_id":"composition-01","expected_revision":12,"start_us":1000000,"end_us":5000000,"frame_times_us":[2100000,2400000]}
        },
        "preview": {"range_max_us":30000000,"frame_targets_max":120,"status":"connected_to_desktop_studio_preview_queue","surface":"CanvasRenderer CEF","render":"PixiJS 8.19.0 / WebGL 2 / WebCodecs VP8 in IVF; CEF OSR or the legacy Tools iframe according to the selected render mode","unsupported_targets":["HyperFrames engine"],"motion_elements":"preview_supported; final_export_blocked_pending_visual_qualification","final_video":"bundled FFmpeg software H.264 plus AAC audio mix","output":"per-run preview.mp4, report.json, and requested PNG frames; never published to the Renders library"},
        "read_only_checks": ["missing_clip_links", "linked_clip_timing_drift", "timeline_dependency_changed", "invalid_passage_and_token_timing", "estimated_timing", "token_timing_overlaps", "estimated_text_frame_overflow", "estimated_text_area_overlaps", "stale_script_source", "passage_source_track_missing", "invalid_audio_envelope", "audio_envelope_outside_clip", "audio_anchor_missing", "audio_anchor_out_of_range", "missing_decoration_anchor"],
        "notes": [
            "Les commandes de mutation acceptent uniquement des opérations typées et sauvegardent un lot atomique.",
            "Le diagnostic de temps de lecture est un avertissement à revoir, jamais une validation artistique.",
            "Les niveaux audio du rapport de rendu sont mesurés sur le mix AAC final avec EBU R128.",
            "Le preview demande une session Desktop ouverte sur le projet et la composition exacts; il rend la plage avec audio et frames ciblées dans un dossier de preview isolé, sans publier dans la bibliothèque Rendus. Un changement de projet ou de révision annule le job."
        ]
    })
}

pub fn capabilities() -> Result<(), String> {
    let motion_template_catalog = crate::editing_studio::text_motion_template_catalog_json()?;
    let motion_template_guide = crate::editing_studio::text_motion_template_guide_markdown();
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "text_audio_schema_version": TEXT_AUDIO_SCHEMA_VERSION,
        "project_scope": "explicit_project_id_required",
        "revision_control": "expected_revision_required_for_every_mutation",
        "batch_atomicity": "all_operations_validate_in_memory_then_one_revision_checked_save",
        "timing_unit": "microseconds",
        "timing_sources": ["imported", "estimated"],
        "review_states": ["to_prepare", "in_progress", "needs_review", "reviewed"],
        "recipes": ["fade", "slide", "group_reveal", "word_reveal", "word_emphasis", "frame_reveal"],
        "motion_template_catalog": motion_template_catalog,
        "motion_template_guide_markdown": motion_template_guide,
        "motion_rendering": {
            "text_clips": "Use the selected composition renderer; styled text clips and their keyframe animations are distinct from generic motion elements.",
            "engines": crate::editing_studio::CompositionRenderEngine::ALL
                .iter()
                .map(|engine| crate::editing_studio::engine_capabilities(*engine))
                .collect::<Vec<_>>(),
            "qualification": {
                "pixi_webcodecs": "Studio preview draws the five defined motion-element kinds; final video export rejects compositions containing generic motion elements.",
                "hyperframes": "Preview and final-render runner paths are wired; full visual qualification of representative compositions remains pending."
            }
        },
        "operation_catalogue": catalogue(),
        "creative_proposals": super::creative_proposals::capabilities()?,
        "operations": [
            {"action":"set_script","fields":["text"]},
            {"action":"set_voiceover_script","fields":["clip_id","text"],"preserves_graphic_text_clips":true},
            {"action":"set_passage_source_track","fields":["track_id"]},
            {"action":"add_text_clip","fields":["clip","treatment"],"duplicate_clip_id":"rejected"},
            {"action":"update_text_clip","fields":["clip"]},
            {"action":"remove_text_clip","fields":["clip_id"]},
            {"action":"apply_motion_template","fields":["template_id","instance_id","parameters"],"catalogue_ref":"motion_template_catalog","batch_atomic":true},
            {"action":"set_creative_direction","fields":["direction"]},
            {"action":"add_motion_element","fields":["element"],"rendering_contract_ref":"motion_rendering"},
            {"action":"update_motion_element","fields":["element"]},
            {"action":"remove_motion_element","fields":["element_id"]},
            {"action":"upsert_passage","fields":["passage"]},
            {"action":"delete_passage","fields":["passage_id"]},
            {"action":"set_review_state","fields":["passage_id","state"],"explicit_only":true},
            {"action":"set_treatment","fields":["treatment"]},
            {"action":"remove_treatment","fields":["clip_id"]},
            {"action":"set_decoration","fields":["decoration"]},
            {"action":"remove_decoration","fields":["decoration_id"]},
            {"action":"set_animation","fields":["animation"]},
            {"action":"set_animations","fields":["animations"],"atomic_batch":true},
            {"action":"remove_animation","fields":["animation_id"]},
            {"action":"set_audio_treatment","fields":["treatment"]},
            {"action":"remove_audio_treatment","fields":["clip_id"]},
            {"action":"set_audio_bus_gain","fields":["bus","gain"]},
            {"action":"add_review","fields":["record"]},
            {"action":"resolve_issue","fields":["review_id","issue_id","resolved"]}
        ],
        "limits": {"script_characters": 200000, "motion_elements": crate::editing_studio::MAX_MOTION_ELEMENTS, "operations_per_batch": MAX_TEXT_AUDIO_OPERATIONS, "preview_range_us": 30000000},
        "request_example": {
            "schema_version": TEXT_AUDIO_SCHEMA_VERSION,
            "project_id": "...",
            "composition_id": "...",
            "expected_revision": 3,
            "operations": [{"action":"apply_motion_template","template_id":"framed_card","instance_id":"mc-01","parameters":{"text":"Un détail change tout.","start_us":1200000,"duration_us":2800000}}]
        }
    }))
}

pub fn show(
    project_id: &str,
    composition_id: &str,
    offset: &str,
    limit: &str,
) -> Result<(), String> {
    show_paged(
        project_id,
        composition_id,
        offset,
        limit,
        "0",
        &DEFAULT_SCRIPT_PAGE_CHARS.to_string(),
    )
}

pub fn show_paged(
    project_id: &str,
    composition_id: &str,
    offset: &str,
    limit: &str,
    script_offset: &str,
    script_limit: &str,
) -> Result<(), String> {
    let store = StudioStore::open()?;
    let composition = find_composition(&store, project_id, composition_id)?;
    let offset = offset
        .parse::<usize>()
        .map_err(|_| "offset doit être un entier positif.")?;
    let limit = limit
        .parse::<usize>()
        .map_err(|_| "limit doit être compris entre 1 et 500.")?;
    if limit == 0 || limit > 500 {
        return Err("limit doit être compris entre 1 et 500.".into());
    }
    let script_offset = script_offset
        .parse::<usize>()
        .map_err(|_| "script-offset doit être un entier positif.")?;
    let script_limit = script_limit
        .parse::<usize>()
        .map_err(|_| "script-limit doit être compris entre 1 et 50000.")?;
    if script_limit == 0 || script_limit > MAX_SCRIPT_PAGE_CHARS {
        return Err("script-limit doit être compris entre 1 et 50000.".into());
    }
    let (
        script_page,
        script_characters,
        script_page_characters,
        script_has_more,
        script_page_offset,
    ) = page_script(&composition.text_audio.script, script_offset, script_limit);
    let page = |length: usize| {
        let start = offset.min(length);
        let end = start.saturating_add(limit).min(length);
        (start, end)
    };
    let passage_range = page(composition.text_audio.passages.len());
    let treatment_range = page(composition.text_audio.treatments.len());
    let decoration_range = page(composition.text_audio.decorations.len());
    let animation_range = page(composition.text_audio.animations.len());
    let audio_range = page(composition.text_audio.audio.len());
    let review_range = page(composition.text_audio.reviews.len());
    let motion_element_range = page(composition.text_audio.motion_elements.len());
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "text_audio_schema_version": TEXT_AUDIO_SCHEMA_VERSION,
        "project_id": project_id,
        "composition_id": composition_id,
        "revision": composition.revision,
        "script": script_page,
        "script_revision": composition.text_audio.script_revision,
        "script_sync": {
            "mode": if composition.text_audio.script_timeline_sync {
                "timeline_sources"
            } else if composition.text_audio.passage_source_track_id.is_some() {
                "legacy_passage_source"
            } else {
                "manual"
            },
            "script_timeline_sync": composition.text_audio.script_timeline_sync,
            "passage_source_track_id": composition.text_audio.passage_source_track_id.as_deref(),
        },
        "script_characters": script_characters,
        "script_page": {
            "offset": script_page_offset,
            "limit": script_limit,
            "characters": script_page_characters,
            "total_characters": script_characters,
            "has_more": script_has_more,
            "offset_unit": "unicode_scalar_values",
        },
        "creative_direction": &composition.text_audio.creative,
        "counts": {
            "passages": composition.text_audio.passages.len(),
            "treatments": composition.text_audio.treatments.len(),
            "decorations": composition.text_audio.decorations.len(),
            "animations": composition.text_audio.animations.len(),
            "audio": composition.text_audio.audio.len(),
            "reviews": composition.text_audio.reviews.len(),
            "motion_elements": composition.text_audio.motion_elements.len()
        },
        "page": {"offset": offset, "limit": limit},
        "passages": &composition.text_audio.passages[passage_range.0..passage_range.1],
        "treatments": &composition.text_audio.treatments[treatment_range.0..treatment_range.1],
        "decorations": &composition.text_audio.decorations[decoration_range.0..decoration_range.1],
        "animations": &composition.text_audio.animations[animation_range.0..animation_range.1],
        "audio": &composition.text_audio.audio[audio_range.0..audio_range.1],
        "reviews": &composition.text_audio.reviews[review_range.0..review_range.1],
        "motion_elements": &composition.text_audio.motion_elements[motion_element_range.0..motion_element_range.1],
        "effective_timeline": {
            "duration_us": composition.duration_us(),
            "render_engine": composition.render_engine,
            "playhead_shared_with_studio": true,
            "clip_links": composition.text_audio.passages[passage_range.0..passage_range.1].iter().map(|passage| json!({"passage_id": passage.passage_id, "clip_ids": passage.linked_clip_ids})).collect::<Vec<_>>(),
        }
    }))
}

pub fn edit(request_path: &str) -> Result<(), String> {
    let request: EditRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    check_schema(request.schema_version)?;
    if request.operations.is_empty() || request.operations.len() > MAX_TEXT_AUDIO_OPERATIONS {
        return Err(format!(
            "operations doit contenir de 1 à {MAX_TEXT_AUDIO_OPERATIONS} mutations."
        ));
    }
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    check_revision(&composition, request.expected_revision)?;
    #[cfg(not(test))]
    let _script_lease =
        begin_script_write(&request.project_id, "Édition du texte et de la voix")?;
    let operation_results = composition.apply_text_audio_edits(&request.operations)?;
    let saved = store.save_composition(&composition)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "previous_revision": request.expected_revision,
        "saved_revision": saved.revision,
        "operation_results": operation_results,
        "composition": saved,
    }))
}

pub fn check(project_id: &str, composition_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    let composition = find_composition(&store, project_id, composition_id)?;
    let mut diagnostics = composition.text_audio_diagnostics();
    for passage in &composition.text_audio.passages {
        let reading_us = passage
            .tokens
            .iter()
            .map(|token| token.end_us.saturating_sub(token.start_us))
            .sum::<i64>();
        let gap_us = passage.end_us.saturating_sub(passage.start_us);
        if gap_us > 0 && reading_us < gap_us / 4 {
            diagnostics.push(json!({"code":"short_reading_hold","severity":"review","item_id":passage.passage_id,"start_us":passage.start_us,"end_us":passage.end_us,"message":"Les temps de mots couvrent moins du quart du passage; vérifier le maintien et les respirations."}));
        }
    }
    let errors = diagnostics
        .iter()
        .filter(|item| item["severity"] == "error")
        .count();
    let warnings = diagnostics
        .iter()
        .filter(|item| item["severity"] == "warning")
        .count();
    let audio_measurement = latest_audio_measurement(&composition);
    let audio_measurement_status = match audio_measurement.as_ref() {
        Some(measurement) if measurement["audio_analysis"].is_null() => "no_audio_tracks",
        Some(_) => "measured_for_current_revision",
        None => "render_required_for_level_measurement",
    };
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "composition_id": composition_id,
        "revision": composition.revision,
        "structurally_valid": errors == 0,
        "diagnostics": diagnostics,
        "audio_measurement": audio_measurement,
        "summary": {"errors": errors, "warnings": warnings, "artistic_review_required": true, "audio_level_measurement": audio_measurement_status}
    }))
}

fn page_script(script: &str, offset: usize, limit: usize) -> (String, usize, usize, bool, usize) {
    let total = script.chars().count();
    let offset = offset.min(total);
    let text = script.chars().skip(offset).take(limit).collect::<String>();
    let characters = text.chars().count();
    let has_more = offset.saturating_add(characters) < total;
    (text, total, characters, has_more, offset)
}

fn latest_audio_measurement(composition: &Composition) -> Option<serde_json::Value> {
    let valid_component = |value: &str| {
        !value.is_empty()
            && value != "."
            && value != ".."
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    };
    if !valid_component(&composition.project_id) || !valid_component(&composition.composition_id) {
        return None;
    }
    let exports = crate::desktop_data::root()
        .ok()?
        .join("editing-studio")
        .join(&composition.project_id)
        .join("compositions")
        .join(&composition.composition_id)
        .join("exports");
    let canonical_exports = exports.canonicalize().ok()?;
    let mut reports = std::fs::read_dir(&canonical_exports)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .ends_with(".render.json")
        })
        .filter_map(|entry| {
            let path = entry.path().canonicalize().ok()?;
            if !path.starts_with(&canonical_exports) {
                return None;
            }
            let metadata = std::fs::metadata(&path).ok()?;
            if !metadata.is_file() || metadata.len() > 10 * 1024 * 1024 {
                return None;
            }
            let report: serde_json::Value =
                serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
            if report["compositionRevision"].as_u64() != Some(composition.revision)
                || report["compositionId"].as_str() != Some(composition.composition_id.as_str())
                || report["projectId"].as_str() != Some(composition.project_id.as_str())
            {
                return None;
            }
            let completed = report["completedAt"]
                .as_str()
                .unwrap_or_default()
                .to_owned();
            Some((
                completed.clone(),
                json!({
                    "revision": composition.revision,
                    "run_id": report["runId"],
                    "audio_analysis": report["audioAnalysis"],
                    "audio_tracks": report["audioTracks"],
                    "completed_at": completed
                }),
            ))
        })
        .collect::<Vec<_>>();
    reports.sort_by(|left, right| left.0.cmp(&right.0));
    reports.pop().map(|(_, report)| report)
}

pub fn review(request_path: &str) -> Result<(), String> {
    let request: ReviewRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    check_schema(request.schema_version)?;
    let mut store = StudioStore::open()?;
    let mut composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    check_revision(&composition, request.expected_revision)?;
    if request.record.revision != request.expected_revision {
        return Err("La revue doit identifier exactement la révision examinée.".into());
    }
    let previous_revision = composition.revision;
    composition.apply_text_audio_edits(&[TextAudioEdit::AddReview {
        record: request.record.clone(),
    }])?;
    let saved = store.save_composition(&composition)?;
    print_json(
        &json!({"schema_version": SCHEMA_VERSION, "project_id": request.project_id, "composition_id": request.composition_id, "previous_revision": previous_revision, "saved_revision": saved.revision, "review": request.record}),
    )
}

pub fn preview(request_path: &str) -> Result<(), String> {
    let request: PreviewRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    check_schema(request.schema_version)?;
    let store = StudioStore::open()?;
    let composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    check_revision(&composition, request.expected_revision)?;
    if request.start_us < 0
        || request.end_us <= request.start_us
        || request.end_us - request.start_us > 30_000_000
    {
        return Err("L’aperçu doit couvrir une plage de 1 à 30 secondes.".into());
    }
    if request.frame_times_us.len() > 120
        || request
            .frame_times_us
            .iter()
            .any(|time| *time < request.start_us || *time >= request.end_us)
    {
        return Err(
            "Les frames ciblées doivent rester dans la plage et ne pas dépasser 120 instants."
                .into(),
        );
    }
    let mut desktop = Store::open()?;
    let status = desktop.status()?;
    let session = status["sessions"]
        .as_array()
        .and_then(|sessions| {
            sessions.iter().find(|session| {
                session["state"]["studio"]["project_id"] == request.project_id
            })
        })
        .ok_or("Aucune session Desktop n’a ce projet ouvert. Ouvre la composition dans le Studio et réessaie le preview.")?;
    let session_id = session["session_id"]
        .as_str()
        .ok_or("La session Desktop n’a pas d’identifiant valide.")?;
    let desktop_request = contract::Request {
        schema_version: 1,
        request_id: uuid::Uuid::new_v4().to_string(),
        session_id: session_id.to_owned(),
        agent_id: "editing-studio-text-audio".into(),
        expected_project_id: Some(request.project_id.clone()),
        timeout_ms: 60_000,
        command: contract::Command::StudioPreview {
            project_id: request.project_id.clone(),
            composition_id: request.composition_id.clone(),
            expected_revision: request.expected_revision,
            start_us: request.start_us,
            end_us: request.end_us,
            frame_times_us: request.frame_times_us.clone(),
        },
    };
    desktop.enqueue(&desktop_request)?;
    let start_wait = Instant::now();
    let mut cancel_attempted = false;
    let start_result = loop {
        let elapsed = start_wait.elapsed();
        match desktop.result(&desktop_request.request_id) {
            Ok(result) => match preview_start_poll_action(
                &result,
                elapsed,
                cancel_attempted,
                Duration::from_millis(desktop_request.timeout_ms.max(0) as u64),
            ) {
                PreviewStartPollAction::Completed => break result,
                PreviewStartPollAction::Rejected => {
                    return Err(result["result"]["error"]
                        .as_str()
                        .unwrap_or("Le Desktop a refusé la demande de preview.")
                        .to_owned());
                }
                PreviewStartPollAction::CancelOnce => {
                    cancel_attempted = true;
                    if let Ok(cancelled) = desktop.cancel(&desktop_request.request_id)
                        && matches!(cancelled["status"].as_str(), Some("cancelled" | "failed"))
                    {
                        return Err(cancelled["result"]["error"]
                            .as_str()
                            .unwrap_or("La demande de preview a été annulée avant son démarrage.")
                            .to_owned());
                    }
                }
                PreviewStartPollAction::Wait => {}
                PreviewStartPollAction::Indeterminate => {
                    return Err("Le reçu Desktop reste indéterminé; le preview peut encore être en cours et son état reste visible dans le Studio.".into());
                }
            },
            Err(error) => {
                if elapsed
                    >= Duration::from_millis(desktop_request.timeout_ms.max(0) as u64)
                        .saturating_add(Duration::from_secs(10))
                {
                    return Err(format!(
                        "Le reçu Desktop est inaccessible après la demande; l’effet reste indéterminé et le preview peut encore être en cours : {error}"
                    ));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    let start_value = start_result["result"]["value"].clone();
    if start_value["disposition"] != "preview_started" {
        return Err("Le Desktop n’a pas confirmé le démarrage du preview ciblé.".into());
    }
    let run_id = start_value["run_id"]
        .as_str()
        .ok_or("Le Desktop n’a pas renvoyé l’identifiant du preview.")?;
    contract::validate_id(run_id, "run_id")?;
    let preview_dir = crate::desktop_data::root()?
        .join("editing-studio")
        .join(&request.project_id)
        .join("compositions")
        .join(&request.composition_id)
        .join("previews")
        .join(run_id);
    let report_path = preview_dir.join("report.json");
    let render_deadline = Duration::from_secs(15 * 60);
    let started = Instant::now();
    let report: serde_json::Value = loop {
        if let Ok(metadata) = std::fs::metadata(&report_path) {
            if metadata.len() > 2 * MAX_REQUEST_BYTES {
                return Err("Le rapport du preview dépasse 256 Kio.".into());
            }
            let bytes = std::fs::read(&report_path).map_err(|error| error.to_string())?;
            break serde_json::from_slice(&bytes)
                .map_err(|error| format!("Rapport du preview illisible : {error}"))?;
        }
        if !desktop.is_live(session_id)? {
            return Err("La session Desktop a été fermée avant la fin du preview.".into());
        }
        if started.elapsed() >= render_deadline {
            return Err("Le preview n’a pas terminé dans le délai de 15 minutes; son état reste visible dans le Studio.".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    if report["status"] != "completed" {
        return Err(report["error"]
            .as_str()
            .unwrap_or("Le rendu du preview a échoué ou a été annulé.")
            .to_owned());
    }
    if !preview_report_matches_request(
        &report,
        run_id,
        &request.project_id,
        &request.composition_id,
        request.expected_revision,
        request.start_us,
        request.end_us,
    ) {
        return Err(
            "Le résultat du preview appartient à une autre exécution, composition, révision ou plage."
                .into(),
        );
    }
    let current_composition =
        find_composition(&store, &request.project_id, &request.composition_id)?;
    check_revision(&current_composition, request.expected_revision)?;
    let output_path = report["renderedVideo"]["path"]
        .as_str()
        .map(std::path::PathBuf::from)
        .ok_or("Le rapport du preview ne contient pas sa vidéo.")?;
    if !output_path.starts_with(&preview_dir) {
        return Err("La vidéo du preview sort du dossier de résultat autorisé.".into());
    }
    for frame in report["targetFrames"].as_array().into_iter().flatten() {
        let frame_path = frame["path"]
            .as_str()
            .map(std::path::PathBuf::from)
            .ok_or("Une image ciblée ne contient pas son chemin.")?;
        if !frame_path.starts_with(&preview_dir) {
            return Err("Une image ciblée du preview sort du dossier de résultat autorisé.".into());
        }
    }
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "revision": request.expected_revision,
        "preview": report,
    }))
}

fn find_composition(
    store: &StudioStore,
    project_id: &str,
    composition_id: &str,
) -> Result<Composition, String> {
    store
        .list_compositions(project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == composition_id)
        .ok_or_else(|| "La composition est absente de ce projet.".into())
}

fn check_revision(composition: &Composition, expected: u64) -> Result<(), String> {
    if composition.revision == expected {
        Ok(())
    } else {
        Err(format!(
            "Révision périmée : attendue {expected}, actuelle {}. Recharge la composition avant de réessayer.",
            composition.revision
        ))
    }
}

fn check_schema(schema: u32) -> Result<(), String> {
    if schema == TEXT_AUDIO_SCHEMA_VERSION {
        Ok(())
    } else {
        Err(format!(
            "text_audio schema_version doit être {TEXT_AUDIO_SCHEMA_VERSION}."
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{TextAlignment, TextClip};

    fn text_clip(
        clip_id: &str,
        text: &str,
        start_us: i64,
        x_percent: f32,
        y_percent: f32,
        alignment: TextAlignment,
    ) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: "track-1".into(),
            start_us,
            duration_us: 2_000_000,
            text: text.into(),
            font_size_px: 96.0,
            color_hex: "#FFFFFF".into(),
            x_percent,
            y_percent,
            alignment,
            bold: true,
            box_style: None,
        }
    }

    #[test]
    fn script_pages_use_unicode_scalar_offsets_without_splitting_utf8() {
        let (page, total, characters, has_more, _) = page_script("É🎬té", 1, 2);
        assert_eq!(page, "🎬t");
        assert_eq!((total, characters, has_more), (4, 2, true));

        let (last_page, _, last_characters, has_more, _) = page_script("É🎬té", 3, 50_000);
        assert_eq!(last_page, "é");
        assert_eq!(last_characters, 1);
        assert!(!has_more);

        let (empty_page, total, page_characters, has_more, effective_offset) =
            page_script("Été", usize::MAX, 100);
        assert_eq!(empty_page, "");
        assert_eq!(
            (total, page_characters, has_more, effective_offset),
            (3, 0, false, 3)
        );
    }

    #[test]
    fn check_estimates_text_overflow_and_simultaneous_visual_overlap() {
        let mut composition = Composition::blank("project", "Vérification des blocs texte");
        composition.text_clips = vec![
            text_clip(
                "overflow",
                &"Éléphant ".repeat(30),
                0,
                0.0,
                18.0,
                TextAlignment::Right,
            ),
            text_clip(
                "overlap-a",
                "Même emplacement",
                1_000_000,
                50.0,
                50.0,
                TextAlignment::Center,
            ),
            text_clip(
                "overlap-b",
                "Texte superposé",
                1_500_000,
                50.0,
                50.0,
                TextAlignment::Center,
            ),
        ];

        let diagnostics = composition.text_audio_diagnostics();
        assert!(
            diagnostics
                .iter()
                .any(|item| item["code"] == "text_layout_overflow_estimate")
        );
        assert!(
            diagnostics
                .iter()
                .any(|item| item["code"] == "text_visual_overlap_estimate")
        );
        assert!(diagnostics.iter().all(|item| item["estimate"] == true));
    }

    /// Chaque variante `TextAudioEdit` doit rester documentée dans le catalogue :
    /// ce mapping exhaustif casse la compilation à tout nouvel oubli.
    fn text_audio_action(edit: &TextAudioEdit) -> &'static str {
        match edit {
            TextAudioEdit::SetScript { .. } => "set_script",
            TextAudioEdit::SetVoiceoverScript { .. } => "set_voiceover_script",
            TextAudioEdit::SetPassageSourceTrack { .. } => "set_passage_source_track",
            TextAudioEdit::SetScriptTimelineSync { .. } => "set_script_timeline_sync",
            TextAudioEdit::GenerateClipsFromManualScript { .. } => "generate_clips_from_manual_script",
            TextAudioEdit::ClearTextTrack { .. } => "clear_text_track",
            TextAudioEdit::ReconcileScriptLive { .. } => "reconcile_script_live",
            TextAudioEdit::AddTextClip { .. } => "add_text_clip",
            TextAudioEdit::UpdateTextClip { .. } => "update_text_clip",
            TextAudioEdit::RemoveTextClip { .. } => "remove_text_clip",
            TextAudioEdit::ApplyMotionTemplate { .. } => "apply_motion_template",
            TextAudioEdit::AddMotionElement { .. } => "add_motion_element",
            TextAudioEdit::UpdateMotionElement { .. } => "update_motion_element",
            TextAudioEdit::RemoveMotionElement { .. } => "remove_motion_element",
            TextAudioEdit::SetCreativeDirection { .. } => "set_creative_direction",
            TextAudioEdit::UpsertPassage { .. } => "upsert_passage",
            TextAudioEdit::DeletePassage { .. } => "delete_passage",
            TextAudioEdit::SetReviewState { .. } => "set_review_state",
            TextAudioEdit::SetTreatment { .. } => "set_treatment",
            TextAudioEdit::RemoveTreatment { .. } => "remove_treatment",
            TextAudioEdit::SetDecoration { .. } => "set_decoration",
            TextAudioEdit::RemoveDecoration { .. } => "remove_decoration",
            TextAudioEdit::SetAnimation { .. } => "set_animation",
            TextAudioEdit::SetAnimations { .. } => "set_animations",
            TextAudioEdit::RemoveAnimation { .. } => "remove_animation",
            TextAudioEdit::SetAudioTreatment { .. } => "set_audio_treatment",
            TextAudioEdit::RemoveAudioTreatment { .. } => "remove_audio_treatment",
            TextAudioEdit::SetAudioBusGain { .. } => "set_audio_bus_gain",
            TextAudioEdit::AddReview { .. } => "add_review",
            TextAudioEdit::ResolveIssue { .. } => "resolve_issue",
        }
    }

    #[test]
    fn the_catalogue_documents_every_text_audio_action() {
        let catalogue = catalogue();
        let documented = catalogue["operation_catalogue"]
            .as_array()
            .expect("operation catalogue")
            .iter()
            .map(|entry| entry["action"].as_str().expect("action name").to_owned())
            .collect::<std::collections::BTreeSet<_>>();
        let expected = [
            "set_script",
            "set_voiceover_script",
            "set_passage_source_track",
            "set_script_timeline_sync",
            "generate_clips_from_manual_script",
            "clear_text_track",
            "reconcile_script_live",
            "add_text_clip",
            "update_text_clip",
            "remove_text_clip",
            "apply_motion_template",
            "add_motion_element",
            "update_motion_element",
            "remove_motion_element",
            "set_creative_direction",
            "upsert_passage",
            "delete_passage",
            "set_review_state",
            "set_treatment",
            "remove_treatment",
            "set_decoration",
            "remove_decoration",
            "set_animation",
            "set_animations",
            "remove_animation",
            "set_audio_treatment",
            "remove_audio_treatment",
            "set_audio_bus_gain",
            "add_review",
            "resolve_issue",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            documented, expected,
            "chaque variante TextAudioEdit doit être documentée une seule fois"
        );

        let samples = [
            r#"{"action":"set_script","text":"Bonjour"}"#,
            r#"{"action":"set_voiceover_script","clip_id":"clip-a","text":"Bonjour"}"#,
            r#"{"action":"set_passage_source_track","track_id":"track-t1"}"#,
            r#"{"action":"set_script_timeline_sync","enabled":true}"#,
            r#"{"action":"generate_clips_from_manual_script","track_id":"track-t1","start_us":0,"replace_existing":true}"#,
            r#"{"action":"clear_text_track","track_id":"track-t1"}"#,
            r#"{"action":"reconcile_script_live","text":"Bonjour","auto_ripple":true}"#,
            r#"{"action":"remove_text_clip","clip_id":"clip-a"}"#,
            r#"{"action":"apply_motion_template","template_id":"title-card-basic","parameters":{}}"#,
            r#"{"action":"remove_motion_element","element_id":"element-a"}"#,
            r#"{"action":"delete_passage","passage_id":"passage-a"}"#,
            r#"{"action":"remove_treatment","clip_id":"clip-a"}"#,
            r#"{"action":"remove_decoration","decoration_id":"decoration-a"}"#,
            r#"{"action":"set_animations","animations":[]}"#,
            r#"{"action":"remove_animation","animation_id":"animation-a"}"#,
            r#"{"action":"remove_audio_treatment","clip_id":"clip-a"}"#,
            r#"{"action":"set_audio_bus_gain","bus":"music","gain":0.8}"#,
            r#"{"action":"resolve_issue","review_id":"review-a","issue_id":"issue-a","resolved":true}"#,
        ];
        for sample in samples {
            let edit: TextAudioEdit = serde_json::from_str(sample)
                .unwrap_or_else(|error| panic!("{sample}: {error}"));
            assert!(
                documented.contains(text_audio_action(&edit)),
                "catalogue misses {}",
                text_audio_action(&edit)
            );
        }
    }
}
