use super::read_json;
use crate::agent_cli::print_json;
use crate::editing_studio::voice_image::VoiceImageContract;
use crate::editing_studio::{
    Composition, CompositionAssetKind, CompositionAssetMediaMetadata, ScriptVisualCandidate,
    ScriptVisualEdit, ScriptVisualOrigin, ScriptVisualPassage, ScriptVisualPlacement,
    ScriptVisualPlacementReviewState, ScriptVisualRecommendationRole,
    ScriptVisualTransferOperationStatus, ScriptVisualTransferRequest, ScriptVisualWordCue,
    StudioStore, VisualBeatRole, VisualCandidateKind, VisualDecision, VisualTargetMedium,
    VisualTimingBasis, cancel_script_visual_transfer_operation,
    char_slice, composition_frame_rate, evaluate_script_visuals, inspect_composition_asset_media,
    resume_script_visual_transfer_operation, script_sha256, snap_script_visual_time_to_frame,
    transfer_script_visual_placement_with_store, undo_script_visual_transfer,
    validate_script_visual_transfer_request,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

pub const SCHEMA_VERSION: u32 = 1;
const MAX_IMPORT_BYTES: u64 = 2 * 1024 * 1024;

/// Auto-bail `Visuals` (et `TimelineAll` quand le montage est écrit) pour la CLI.
#[cfg(not(test))]
fn begin_visuals_write(
    project_id: &str,
    composition_id: Option<&str>,
    summary: &str,
    writes_timeline: bool,
) -> Result<Vec<crate::workspace_leases::scoped::ScopedZoneLease>, String> {
    use crate::workspace_leases::{LeaseScopeKind, scoped};
    let (owner_id, owner_label) = scoped::resolve_cli_owner("cli_visuals", "Agent Visuels");
    let request = |scope: LeaseScopeKind, resource_id: &str| {
        crate::workspace_leases::LeaseAcquireRequest {
            account_id: None,
            project_id: project_id.to_owned(),
            scope_kind: Some(scope),
            resource_id: Some(resource_id.to_owned()),
            owner_kind: Some(crate::workspace_leases::LeaseOwnerKind::Agent),
            owner_id: owner_id.clone(),
            owner_label: owner_label.clone(),
            owner_pid: Some(std::process::id()),
            mode: None,
            task_summary: summary.to_owned(),
            ttl_ms: None,
            progress_current: None,
            progress_total: None,
        }
    };
    let mut leases = vec![
        scoped::ScopedZoneLease::acquire(request(LeaseScopeKind::Visuals, project_id), None, true)
            .map_err(|error| error.message)?,
    ];
    if writes_timeline {
        let resource = composition_id.unwrap_or("*");
        leases.push(
            scoped::ScopedZoneLease::acquire(request(LeaseScopeKind::TimelineAll, resource), None, true)
                .map_err(|error| error.message)?,
        );
    }
    Ok(leases)
}
const MAX_CANDIDATES: usize = 100;
const MAX_PASSAGES: usize = 100;
const MAX_PLACEMENTS: usize = 200;
const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_VIDEO_BYTES: u64 = 512 * 1024 * 1024;

pub const COMMANDS: &[&str] = &[
    "editing-studio script-visuals capabilities",
    "editing-studio script-visuals show <project-id> [--composition-id <id>]",
    "editing-studio script-visuals import <request.json> [--composition-id <id>] [--new-chronology]",
    "editing-studio script-visuals edit <request.json>",
    "editing-studio script-visuals transfer <request.json> [--confirm]",
    "editing-studio script-visuals undo-transfer <request.json>",
    "editing-studio script-visuals resume-transfer <project-id> <operation-id>",
    "editing-studio script-visuals cancel-transfer <project-id> <operation-id>",
    "editing-studio script-visuals check <project-id> [--composition-id <id>] [--act <act-id>] [--strict]",
    "editing-studio script-visuals transfer-all <project-id> --track-id <id> [--composition-id <id>] [--act <act-id>] [--confirm]",
];

fn is_false(value: &bool) -> bool {
    !*value
}

/// Ré-hydrate automatiquement un `ScriptVisualDocument` pré-existant resté vide (`draft_text: ""`)
/// à partir du script canonique et de la voix off de la composition cible (fix Bug #2 EP01).
fn hydrate_empty_script_visual_document(
    document: &mut crate::editing_studio::ScriptVisualDocument,
    target_composition_id: Option<&str>,
    compositions: &[Composition],
    store: &StudioStore,
) -> Result<(), String> {
    if !document.script_text().trim().is_empty() {
        return Ok(());
    }
    let resolved_cid = target_composition_id.or(document.composition_id.as_deref());
    let source_comp = resolved_cid
        .and_then(|cid| compositions.iter().find(|c| c.composition_id == cid))
        .or_else(|| compositions.first());
    if let Some(comp) = source_comp
        && (!comp.text_audio.script.trim().is_empty() || !comp.text_audio.passages.is_empty())
    {
        crate::editing_studio::sync_script_visual_document_with_composition(document, comp);
        return Ok(());
    }
    if resolved_cid.is_some()
        && let Some(base_doc) = store.load_script_visual_document(&document.project_id)?
        && !base_doc.script_text().trim().is_empty()
    {
        document.draft_text = base_doc.draft_text;
        document.source = base_doc.source;
        if document.voice_reference.is_none() {
            document.voice_reference = base_doc.voice_reference;
        }
        if document.passages.is_empty() {
            document.passages = base_doc.passages;
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ImportRequest {
    schema_version: u32,
    project_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    composition_id: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    new_chronology: bool,
    expected_revision: u64,
    request_id: String,
    #[serde(default)]
    passages: Vec<PassageInput>,
    candidates: Vec<CandidateInput>,
    #[serde(default)]
    placements: Vec<PlacementInput>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct CandidateInput {
    candidate_id: String,
    kind: VisualCandidateKind,
    title: String,
    #[serde(default)]
    description: String,
    rationale: Option<String>,
    recommendation_role: ScriptVisualRecommendationRole,
    #[serde(default)]
    display_duration_us: Option<i64>,
    #[serde(default)]
    query: String,
    #[serde(default)]
    source_url: String,
    #[serde(default)]
    provider: String,
    #[serde(default)]
    creator: String,
    #[serde(default)]
    license: String,
    #[serde(default)]
    declared_use: String,
    #[serde(default)]
    credit: String,
    #[serde(default)]
    media_path: String,
    #[serde(default)]
    media_sha256: String,
    #[serde(default)]
    media_duration_us: i64,
    #[serde(default)]
    media_width: u32,
    #[serde(default)]
    media_height: u32,
    #[serde(default)]
    media_fps_num: u32,
    #[serde(default = "one")]
    media_fps_den: u32,
    #[serde(default)]
    passage_ids: Vec<String>,
    #[serde(default)]
    source_skill: String,
    #[serde(default)]
    perceptual_hash: String,
    #[serde(default)]
    ai_generated: bool,
    #[serde(default)]
    is_working_card: bool,
    #[serde(default)]
    linked_clip_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PassageInput {
    passage_id: String,
    start_char: usize,
    end_char: usize,
    text: String,
    meaning: String,
    intent: String,
    #[serde(default)]
    act_id: String,
    #[serde(default)]
    act_label: String,
    #[serde(default)]
    visual_role: VisualBeatRole,
    #[serde(default)]
    target_medium: VisualTargetMedium,
    #[serde(default)]
    recommended_skill: String,
    #[serde(default)]
    visual_brief: String,
    #[serde(default)]
    contract: VoiceImageContract,
    #[serde(default)]
    word_cues: Vec<WordCueInput>,
    #[serde(default)]
    start_us: Option<i64>,
    #[serde(default)]
    end_us: Option<i64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WordCueInput {
    start_char: usize,
    end_char: usize,
    text: String,
    #[serde(default)]
    start_us: Option<i64>,
    #[serde(default)]
    end_us: Option<i64>,
    #[serde(default)]
    key: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PlacementInput {
    placement_id: String,
    candidate_id: String,
    #[serde(default)]
    passage_ids: Vec<String>,
    start_us: i64,
    end_us: i64,
    #[serde(default)]
    source_in_us: i64,
    #[serde(default)]
    auto_approve: bool,
}

fn one() -> u32 {
    1
}

pub fn capabilities() -> Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "commands": COMMANDS,
        "show": {
            "command": "editing-studio script-visuals show <project-id>",
            "read_only": true,
            "requires_active_project": true,
            "includes": ["passages", "candidates", "placements", "transfer_status", "receipts", "transfer_operations"]
        },
        "import": {
            "request_schema": "schemas/script-visual-agent-import.v1.schema.json",
            "max_request_bytes": MAX_IMPORT_BYTES,
            "max_candidates": MAX_CANDIDATES,
            "max_passages": MAX_PASSAGES,
            "max_placements": MAX_PLACEMENTS,
            "requires_existing_document": true,
            "expected_revision_required": true,
            "request_idempotency": "UUID per project; replay must have the same normalized structured content",
            "merge_policy": "append only; existing passage, candidate, and placement IDs cannot be replaced",
            "agent_candidate_origin": "agent",
            "agent_candidate_rights": "an agent-imported media candidate without declared_use own_or_licensed remains blocked from transfer; the declaration is accepted only after local file SHA-256 and provider, creator and license are verified, and records supplied metadata rather than user confirmation or independent legal certification",
            "agent_placement_review_state": "proposed by default; auto_approve is opt-in and approved only for a locally fingerprinted media candidate with documented provenance and exact timed-passage bounds",
            "agent_timing_basis": "estimated; timing_needs_review is false only when the placement exactly matches its linked timed passage bounds",
            "local_media": "absolute file path within medias/<folderId>; regular file; SHA-256 must match; image <= 32 MiB, video <= 512 MiB",
            "transfer_all": "dry-run by default; --confirm transfers eligible placements sequentially, with per-placement receipts and partial-failure reporting",
            "composition_transfer": "not performed"
        },
        "edit": {
            "command": "editing-studio script-visuals edit <request.json>",
            "max_operations": 64,
            "expected_revision_required": true,
            "atomic_batch": true,
            "operations": [
                {"op":"set_placement_review_state","fields":["placement_id","review_state"],"review_state_values":["proposed","approved","reserved"]},
                {"op":"replace_placement_candidate","fields":["placement_id","candidate_id"],"previous_candidate_becomes":"alternative"},
                {"op":"create_placement_from_passage","fields":["candidate_id","passage_id","start_us","end_us"],"defaults_to_passage_bounds":true},
                {"op":"set_passage_timing","fields":["passage_id","start_us","end_us","confirm_timing"]},
                {"op":"confirm_passage_timing","fields":["passage_id"]},
                {"op":"set_placement_bounds","fields":["placement_id","start_us","end_us","source_in_us"]},
                {"op":"delete_placement","fields":["placement_id"],"refuses_active_transfer_receipt":true},
                {"op":"sync_passages_with_composition","fields":["composition_id"]},
                {"op":"refresh_voice_reference","fields":["composition_id","voice_clip_id"]},
                {"op":"set_passage_visual_spec","fields":["passage_id","act_id","act_label","visual_role","target_medium","recommended_skill","visual_brief"]},
                {"op":"split_passage_into_beats","fields":["passage_id","splits"]}
            ],
            "visual_beat_roles": ["unspecified","a_roll","broll_action","archive_proof","schema_motion","flow_illustration","kinetic_typography","breathing"],
            "visual_target_media": ["unspecified","video_clip","local_image","motion_graphic","flow_image","text_graphic","audio_only"]
        },
        "transfer": {
            "command": "editing-studio script-visuals transfer <request.json> [--confirm]",
            "dry_run_by_default": true,
            "applies_to": "one placement",
            "undo": "editing-studio script-visuals undo-transfer <request.json>",
            "resume": "editing-studio script-visuals resume-transfer <project-id> <operation-id>",
            "cancel": "editing-studio script-visuals cancel-transfer <project-id> <operation-id>"
        }
    })
}

pub fn show(args: &[String]) -> Result<(), String> {
    let project_id = args
        .first()
        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
        .ok_or("Usage: editing-studio script-visuals show <project-id> [--composition-id <id>]")?;
    let mut composition_id = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--composition-id" => {
                if composition_id.is_some() {
                    return Err("--composition-id ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                composition_id = Some(
                    args.get(index)
                        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
                        .ok_or("--composition-id doit être suivi d’un identifiant de montage.")?
                        .clone(),
                );
            }
            option => return Err(format!("Option inconnue pour script-visuals show : {option}")),
        }
        index += 1;
    }
    let mut store = StudioStore::open()?;
    print_json(&show_for_composition_with_store(
        &mut store,
        project_id,
        composition_id.as_deref(),
    )?)
}

#[derive(Debug)]
struct CheckOptions {
    project_id: String,
    composition_id: Option<String>,
    act_id: Option<String>,
    strict: bool,
}

fn parse_check_options(args: &[String]) -> Result<CheckOptions, String> {
    let project_id = args
        .first()
        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
        .ok_or("Usage: editing-studio script-visuals check <project-id> [--composition-id <id>] [--act <act-id>] [--strict]")?
        .clone();
    let mut composition_id = None;
    let mut act_id = None;
    let mut strict = false;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--composition-id" => {
                if composition_id.is_some() {
                    return Err("--composition-id ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                composition_id = Some(
                    args.get(index)
                        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
                        .ok_or("--composition-id doit être suivi d’un identifiant de montage.")?
                        .clone(),
                );
            }
            "--act" => {
                if act_id.is_some() {
                    return Err("--act ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                act_id = Some(
                    args.get(index)
                        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
                        .ok_or("--act doit être suivi d’un identifiant d’acte.")?
                        .clone(),
                );
            }
            "--strict" => {
                strict = true;
            }
            option => return Err(format!("Option inconnue pour script-visuals check : {option}")),
        }
        index += 1;
    }
    Ok(CheckOptions {
        project_id,
        composition_id,
        act_id,
        strict,
    })
}

pub fn check(args: &[String]) -> Result<(), String> {
    let options = parse_check_options(args)?;
    let mut store = StudioStore::open()?;
    let report = check_with_store(&mut store, &options)?;
    print_json(&report)
}

fn check_with_store(store: &mut StudioStore, options: &CheckOptions) -> Result<Value, String> {
    let _project = store.active_project(&options.project_id)?;
    let document = store
        .load_script_visual_document_for_composition(
            &options.project_id,
            options.composition_id.as_deref(),
        )?
        .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
    let compositions = store.list_compositions(&options.project_id)?;
    let composition = match options.composition_id.as_deref() {
        Some(target_id) => Some(
            compositions
                .iter()
                .find(|c| c.composition_id == target_id)
                .ok_or("La composition demandée est absente du projet.")?,
        ),
        None => document
            .composition_id
            .as_deref()
            .and_then(|cid| compositions.iter().find(|c| c.composition_id == cid))
            .or_else(|| {
                document
                    .source
                    .as_ref()
                    .and_then(|s| compositions.iter().find(|c| c.composition_id == s.composition_id))
            })
            .or_else(|| compositions.first()),
    };
    let receipts =
        store.list_script_visual_transfer_receipts(&options.project_id, &document.document_id)?;
    let report = evaluate_script_visuals(
        &document,
        composition,
        &receipts,
        options.act_id.as_deref(),
        options.strict,
    );
    serde_json::to_value(report).map_err(|error| error.to_string())
}

#[cfg(test)]
fn show_with_store(store: &mut StudioStore, project_id: &str) -> Result<Value, String> {
    show_for_composition_with_store(store, project_id, None)
}

fn show_for_composition_with_store(
    store: &mut StudioStore,
    project_id: &str,
    composition_id: Option<&str>,
) -> Result<Value, String> {
    let project = store.active_project(project_id)?;
    let document = store
        .load_script_visual_document_for_composition(project_id, composition_id)?
        .ok_or("Aucun document Visuels du script n’existe pour cette chronologie.")?;
    let receipts =
        store.list_script_visual_transfer_receipts(project_id, &document.document_id)?;
    let operations =
        store.list_script_visual_transfer_operations(project_id, &document.document_id)?;
    let placements = document
        .placements
        .iter()
        .map(|placement| {
            let receipt = receipts
                .iter()
                .find(|receipt| receipt.placement_id == placement.placement_id);
            let operation = operations.iter().find(|operation| {
                operation.placement_id == placement.placement_id
                    && matches!(
                        operation.status,
                        ScriptVisualTransferOperationStatus::Prepared
                            | ScriptVisualTransferOperationStatus::Reconcile
                            | ScriptVisualTransferOperationStatus::Committed
                    )
            });
            let status = if receipt.is_some() {
                "transferred"
            } else if operation.is_some() {
                "operation_pending"
            } else {
                "not_transferred"
            };
            json!({
                "placement": placement,
                "transfer_status": status,
                "receipt": receipt,
                "operation_id": operation.map(|operation| &operation.operation_id),
                "operation_status": operation.map(|operation| operation.status.label()),
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "schema_version": SCHEMA_VERSION,
        "read_only": true,
        "project_id": project.project_id,
        "project_title": project.title,
        "composition_id": document.composition_id,
        "document_id": document.document_id,
        "document_revision": document.revision,
        "script_sha256": document.source.as_ref().map(|source| &source.script_sha256),
        "source": document.source,
        "voice_reference": document.voice_reference,
        "draft_text": document.draft_text,
        "passages": document.passages,
        "candidates": document.candidates,
        "placements": placements,
        "transfer_receipts": receipts,
        "transfer_operations": operations,
    }))
}

pub fn import(args: &[String]) -> Result<(), String> {
    let request_path = args
        .first()
        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
        .ok_or("Usage: editing-studio script-visuals import <request.json> [--composition-id <id>] [--new-chronology]")?;
    let mut cli_composition_id: Option<String> = None;
    let mut cli_new_chronology = false;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--composition-id" => {
                if cli_composition_id.is_some() {
                    return Err("--composition-id ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                cli_composition_id = Some(
                    args.get(index)
                        .filter(|v| !v.trim().is_empty() && !v.starts_with("--"))
                        .ok_or("--composition-id doit être suivi d’un identifiant de montage.")?
                        .clone(),
                );
            }
            "--new-chronology" => {
                cli_new_chronology = true;
            }
            option => return Err(format!("Option inconnue pour script-visuals import : {option}")),
        }
        index += 1;
    }
    if cli_new_chronology && cli_composition_id.is_some() {
        return Err("Utilise --new-chronology ou --composition-id, pas les deux ensemble.".into());
    }

    let mut request: ImportRequest = read_json(request_path, MAX_IMPORT_BYTES)?;
    request.request_id = canonical_request_id(&request.request_id)?;
    if cli_new_chronology {
        request.new_chronology = true;
    }
    if let Some(cid) = cli_composition_id {
        request.composition_id = Some(cid);
    }
    if request.new_chronology && request.composition_id.is_some() {
        return Err("Utilise new_chronology ou composition_id, pas les deux ensemble.".into());
    }
    validate_request_header(&request)?;
    let request_sha256 = request_fingerprint(&request)?;

    let mut store = StudioStore::open()?;
    if let Some((document_id, saved_revision)) = store.find_script_visual_agent_import(
        &request.project_id,
        &request.request_id,
        &request_sha256,
    )? {
        return print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "project_id": request.project_id,
            "document_id": document_id,
            "request_id": request.request_id,
            "expected_revision": request.expected_revision,
            "saved_revision": saved_revision,
            "idempotent_replay": true,
            "added": counts(&request),
            "composition_changed": false,
            "transferred": false,
        }));
    }

    #[cfg(not(test))]
    let _visuals_leases = begin_visuals_write(
        &request.project_id,
        request.composition_id.as_deref(),
        "Import des visuels du script",
        false,
    )?;
    store.active_project(&request.project_id)?;
    let compositions = store.list_compositions(&request.project_id)?;
    let target_composition_id = if request.new_chronology {
        let next_number = compositions.len() + 1;
        let name = format!("Chronologie {:02}", next_number);
        let mut next_comp = Composition::blank(&request.project_id, &name);
        if let Some(template) = compositions.first() {
            next_comp.width = template.width;
            next_comp.height = template.height;
            next_comp.aspect_ratio = template.aspect_ratio;
            next_comp.fps_num = template.fps_num;
            next_comp.fps_den = template.fps_den;
            next_comp.render_engine = template.render_engine;
        }
        let saved_comp = store.save_composition(&next_comp)?;
        Some(saved_comp.composition_id)
    } else if let Some(cid) = request.composition_id.as_deref() {
        if !compositions.iter().any(|c| c.composition_id == cid) {
            return Err("La chronologie cible indiquée n’existe pas dans ce projet.".into());
        }
        Some(cid.to_owned())
    } else {
        None
    };

    let existing_document = store.load_script_visual_document_for_composition(
        &request.project_id,
        target_composition_id.as_deref(),
    )?;
    let had_passages = existing_document
        .as_ref()
        .is_some_and(|doc| !doc.passages.is_empty());
    let mut document = match existing_document {
        Some(mut doc) => {
            if request.expected_revision != doc.revision {
                return Err(format!(
                    "Révision périmée : attendue {}, actuelle {}. Recharge Visuels du script avant de reconstruire la demande.",
                    request.expected_revision, doc.revision
                ));
            }
            hydrate_empty_script_visual_document(
                &mut doc,
                target_composition_id.as_deref(),
                &compositions,
                &store,
            )?;
            doc
        }
        None => {
            let Some(cid) = target_composition_id.as_deref() else {
                return Err(
                    "Aucun document Visuels du script n’existe encore pour ce projet. Ouvre son script canonique dans le Studio ou précise --composition-id / --new-chronology.".to_owned(),
                );
            };
            if request.expected_revision != 0 {
                return Err(format!(
                    "Aucun document Visuels du script n’existe encore pour la chronologie {cid} (utilise expected_revision: 0 pour initialiser sa recherche)."
                ));
            }
            let mut fresh = crate::editing_studio::ScriptVisualDocument::new_for_composition(
                &request.project_id,
                Some(cid),
            );
            hydrate_empty_script_visual_document(&mut fresh, Some(cid), &compositions, &store)?;
            fresh
        }
    };
    // Le découpage de l'agent remplace les morceaux de sous-titres hydratés, il ne s'y ajoute pas.
    if !had_passages && !request.passages.is_empty() {
        document.passages.clear();
    }
    if document.script_text().trim().is_empty() && request.passages.is_empty() {
        return Err(
            "Le document Visuels du script ne contient pas de script canonique à illustrer.".into(),
        );
    }
    let mut canonical_project_folder = if request
        .candidates
        .iter()
        .any(|candidate| !candidate.media_path.trim().is_empty())
    {
        Some(canonical_media_project_folder(&request.project_id)?)
    } else {
        None
    };

    let incoming_passages = request
        .passages
        .iter()
        .map(|passage| import_passage(passage, document.script_text()))
        .collect::<Result<Vec<_>, _>>()?;
    let known_passage_ids = document
        .passages
        .iter()
        .map(|passage| passage.passage_id.as_str())
        .collect::<HashSet<_>>();
    reject_existing_ids(
        incoming_passages
            .iter()
            .map(|passage| passage.passage_id.as_str()),
        &known_passage_ids,
        "passage",
    )?;

    let mut incoming_candidates = Vec::with_capacity(request.candidates.len());
    let known_candidate_ids = document
        .candidates
        .iter()
        .map(|candidate| candidate.candidate_id.as_str())
        .collect::<HashSet<_>>();
    reject_existing_ids(
        request
            .candidates
            .iter()
            .map(|candidate| candidate.candidate_id.as_str()),
        &known_candidate_ids,
        "candidate",
    )?;
    let incoming_candidate_ids = request
        .candidates
        .iter()
        .map(|candidate| candidate.candidate_id.clone())
        .collect::<HashSet<_>>();
    for input in &request.candidates {
        incoming_candidates.push(import_candidate(input)?);
    }
    if !incoming_candidates.iter().any(|candidate| {
        candidate.recommendation_role == ScriptVisualRecommendationRole::Recommended
    }) {
        return Err(
            "La demande doit marquer au moins un candidat recommendation_role: recommended.".into(),
        );
    }

    let known_placement_ids = document
        .placements
        .iter()
        .map(|placement| placement.placement_id.as_str())
        .collect::<HashSet<_>>();
    reject_existing_ids(
        request
            .placements
            .iter()
            .map(|placement| placement.placement_id.as_str()),
        &known_placement_ids,
        "placement",
    )?;

    document.passages.extend(incoming_passages);
    document.candidates.extend(incoming_candidates);
    let mut verified_candidate_ids = HashSet::new();
    for candidate in document
        .candidates
        .iter_mut()
        .filter(|candidate| incoming_candidate_ids.contains(&candidate.candidate_id))
    {
        validate_local_media(candidate, canonical_project_folder.as_deref())?;
        let input = request
            .candidates
            .iter()
            .find(|input| input.candidate_id == candidate.candidate_id)
            .ok_or("Un candidat importé a perdu sa requête source.")?;
        apply_verified_rights_declaration(input, candidate)?;
        if candidate.kind.can_transfer() {
            verified_candidate_ids.insert(candidate.candidate_id.clone());
        }
    }
    for placement in request
        .placements
        .iter()
        .filter(|placement| placement.auto_approve)
    {
        if verified_candidate_ids.contains(&placement.candidate_id) {
            continue;
        }
        let Some(candidate) = document.candidate(&placement.candidate_id) else {
            continue;
        };
        if !candidate.kind.can_transfer() {
            continue;
        }
        if canonical_project_folder.is_none() {
            canonical_project_folder = Some(canonical_media_project_folder(&request.project_id)?);
        }
        let mut verification_copy = candidate.clone();
        if validate_local_media(&mut verification_copy, canonical_project_folder.as_deref()).is_ok()
            && verification_copy.media_path == candidate.media_path
            && verification_copy
                .media_sha256
                .eq_ignore_ascii_case(&candidate.media_sha256)
        {
            verified_candidate_ids.insert(candidate.candidate_id.clone());
        }
    }

    let incoming_placements = request
        .placements
        .iter()
        .map(|input| {
            import_placement(
                input,
                document.candidate(&input.candidate_id),
                &document,
                verified_candidate_ids.contains(&input.candidate_id),
            )
        })
        .collect::<Vec<_>>();
    let auto_approved_placements = incoming_placements
        .iter()
        .filter(|placement| placement.review_state == ScriptVisualPlacementReviewState::Approved)
        .count();
    document.placements.extend(incoming_placements);
    document.validate()?;

    let (saved_revision, idempotent_replay) = store.save_script_visual_document_agent_import(
        &document,
        &request.request_id,
        &request_sha256,
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": document.composition_id,
        "document_id": document.document_id,
        "request_id": request.request_id,
        "expected_revision": request.expected_revision,
        "saved_revision": saved_revision,
        "idempotent_replay": idempotent_replay,
        "added": counts(&request),
        "auto_approved_placements": auto_approved_placements,
        "placements_pending_review": request.placements.len().saturating_sub(auto_approved_placements),
        "composition_changed": false,
        "transferred": false,
    }))
}

#[derive(Clone, Debug)]
struct TransferAllOptions {
    project_id: String,
    track_id: String,
    composition_id: Option<String>,
    act_id: Option<String>,
    confirm: bool,
}

pub fn transfer_all(args: &[String]) -> Result<(), String> {
    let options = parse_transfer_all_options(args)?;
    #[cfg(not(test))]
    let _visuals_leases = begin_visuals_write(
        &options.project_id,
        options.composition_id.as_deref(),
        "Transfert groupé des visuels",
        true,
    )?;
    let mut store = StudioStore::open()?;
    let response = transfer_all_with_store(&mut store, &options)?;
    print_json(&response)
}

fn parse_transfer_all_options(args: &[String]) -> Result<TransferAllOptions, String> {
    let project_id = args
        .first()
        .filter(|value| !value.trim().is_empty())
        .ok_or("Usage: editing-studio script-visuals transfer-all <project-id> --track-id <id> [--composition-id <id>] [--act <act-id>] [--confirm]")?
        .clone();
    let mut track_id = None;
    let mut composition_id = None;
    let mut act_id = None;
    let mut confirm = false;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--track-id" => {
                if track_id.is_some() {
                    return Err("--track-id ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                track_id = Some(
                    args.get(index)
                        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
                        .ok_or("--track-id doit être suivi d’un identifiant de piste.")?
                        .clone(),
                );
            }
            "--composition-id" => {
                if composition_id.is_some() {
                    return Err("--composition-id ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                composition_id = Some(
                    args.get(index)
                        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
                        .ok_or("--composition-id doit être suivi d’un identifiant de montage.")?
                        .clone(),
                );
            }
            "--act" => {
                if act_id.is_some() {
                    return Err("--act ne peut apparaître qu’une seule fois.".into());
                }
                index += 1;
                act_id = Some(
                    args.get(index)
                        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
                        .ok_or("--act doit être suivi d’un identifiant d’acte.")?
                        .clone(),
                );
            }
            "--confirm" => {
                if confirm {
                    return Err("--confirm ne peut apparaître qu’une seule fois.".into());
                }
                confirm = true;
            }
            option => return Err(format!("Option inconnue pour transfer-all : {option}")),
        }
        index += 1;
    }
    let track_id = track_id.ok_or("transfer-all exige --track-id <id>.")?;
    Ok(TransferAllOptions {
        project_id,
        track_id,
        composition_id,
        act_id,
        confirm,
    })
}

fn transfer_all_with_store(
    store: &mut StudioStore,
    options: &TransferAllOptions,
) -> Result<Value, String> {
    let project = store.active_project(&options.project_id)?;
    if project.archived {
        return Err("Les visuels ne peuvent pas être transférés dans un projet archivé.".into());
    }
    let document = store
        .load_script_visual_document_for_composition(
            &options.project_id,
            options.composition_id.as_deref(),
        )?
        .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
    let compositions = store.list_compositions(&options.project_id)?;
    let composition = select_transfer_destination(&compositions, options)?;
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == options.track_id)
        .ok_or("La piste de destination n’existe pas dans le montage choisi.")?;
    if track.locked || !track.visible {
        return Err("La piste de destination doit être visible et déverrouillée.".into());
    }

    let receipts =
        store.list_script_visual_transfer_receipts(&options.project_id, &document.document_id)?;
    let quality_report = evaluate_script_visuals(
        &document,
        Some(composition),
        &receipts,
        options.act_id.as_deref(),
        false,
    );
    if options.confirm && !quality_report.passed {
        let codes = quality_report
            .errors
            .iter()
            .map(|e| format!("{}: {}", e.code, e.message))
            .collect::<Vec<_>>()
            .join(" | ");
        return Err(format!(
            "Transfert en lot bloqué par le contrôle qualité visuel : {codes}"
        ));
    }
    let operations =
        store.list_script_visual_transfer_operations(&options.project_id, &document.document_id)?;
    let scoped_passage_ids: Option<HashSet<&str>> = options.act_id.as_deref().map(|act| {
        document
            .passages
            .iter()
            .filter(|p| p.act_id == act)
            .map(|p| p.passage_id.as_str())
            .collect()
    });
    let mut items = Vec::with_capacity(document.placements.len());
    let mut planned_ids = Vec::new();
    for placement in &document.placements {
        if let Some(ref allowed_passages) = scoped_passage_ids
            && !placement
                .passage_ids
                .iter()
                .any(|id| allowed_passages.contains(id.as_str()))
        {
            continue;
        }
        let receipt = receipts
            .iter()
            .find(|receipt| receipt.placement_id == placement.placement_id);
        if let Some(receipt) = receipt {
            items.push(json!({
                "placement_id": placement.placement_id,
                "candidate_id": placement.candidate_id,
                "status": "already_transferred",
                "receipt": receipt,
            }));
            continue;
        }
        if let Some(operation) = operations.iter().find(|operation| {
            operation.placement_id == placement.placement_id
                && matches!(
                    operation.status,
                    ScriptVisualTransferOperationStatus::Prepared
                        | ScriptVisualTransferOperationStatus::Reconcile
                        | ScriptVisualTransferOperationStatus::Committed
                )
        }) {
            items.push(json!({
                "placement_id": placement.placement_id,
                "candidate_id": placement.candidate_id,
                "status": "operation_pending",
                "operation_id": operation.operation_id,
                "operation_status": operation.status.label(),
            }));
            continue;
        }
        match make_transfer_request(&document, composition, &options.track_id, placement).and_then(
            |request| {
                validate_script_visual_transfer_request(store, &request)?;
                Ok(request)
            },
        ) {
            Ok(_) => {
                planned_ids.push(placement.placement_id.clone());
                items.push(json!({
                    "placement_id": placement.placement_id,
                    "candidate_id": placement.candidate_id,
                    "status": "eligible",
                }));
            }
            Err(error) => items.push(json!({
                "placement_id": placement.placement_id,
                "candidate_id": placement.candidate_id,
                "status": "ineligible",
                "reason": error,
            })),
        }
    }

    let planned_indices = items
        .iter()
        .enumerate()
        .filter_map(|(index, item)| (item["status"] == "eligible").then_some(index))
        .collect::<Vec<_>>();
    if options.confirm {
        for (placement_id, item_index) in planned_ids.iter().zip(planned_indices) {
            let outcome = transfer_one_from_current_state(store, options, placement_id);
            items[item_index] = match outcome {
                Ok(receipt) => json!({
                    "placement_id": placement_id,
                    "candidate_id": receipt.candidate_id,
                    "status": "transferred",
                    "receipt": receipt,
                }),
                Err(error) => json!({
                    "placement_id": placement_id,
                    "status": "failed",
                    "reason": error,
                }),
            };
        }
    }

    let eligible_count = items
        .iter()
        .filter(|item| item["status"] == "eligible")
        .count();
    let transferred_count = items
        .iter()
        .filter(|item| item["status"] == "transferred")
        .count();
    let failed_count = items
        .iter()
        .filter(|item| item["status"] == "failed")
        .count();
    let already_transferred_count = items
        .iter()
        .filter(|item| item["status"] == "already_transferred")
        .count();
    let operation_pending_count = items
        .iter()
        .filter(|item| item["status"] == "operation_pending")
        .count();
    let ineligible_count = items
        .iter()
        .filter(|item| item["status"] == "ineligible")
        .count();
    let operation_ids = items
        .iter()
        .filter(|item| item["status"] == "transferred")
        .filter_map(|item| item["receipt"]["operation_id"].as_str())
        .map(str::to_owned)
        .collect::<Vec<_>>();
    let final_composition_revision = store
        .list_compositions(&options.project_id)?
        .into_iter()
        .find(|current| current.composition_id == composition.composition_id)
        .ok_or("Le montage de destination a disparu après le lot de transfert.")?
        .revision;

    Ok(json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": options.project_id,
        "document_id": document.document_id,
        "document_revision": document.revision,
        "composition_id": composition.composition_id,
        "composition_revision_before": composition.revision,
        "composition_revision_after": final_composition_revision,
        "track_id": options.track_id,
        "dry_run": !options.confirm,
        "confirmation_required": !options.confirm && eligible_count > 0,
        "mutation_performed": options.confirm && transferred_count > 0,
        "transferred_count": transferred_count,
        "failed_count": failed_count,
        "operation_ids": operation_ids,
        "quality_check": quality_report,
        "summary": {
            "planned": planned_ids.len(),
            "eligible": eligible_count,
            "transferred": transferred_count,
            "failed": failed_count,
            "already_transferred": already_transferred_count,
            "operation_pending": operation_pending_count,
            "ineligible": ineligible_count,
        },
        "items": items,
    }))
}

fn select_transfer_destination<'a>(
    compositions: &'a [Composition],
    options: &TransferAllOptions,
) -> Result<&'a Composition, String> {
    match options.composition_id.as_deref() {
        Some(composition_id) => compositions
            .iter()
            .find(|composition| composition.composition_id == composition_id)
            .ok_or_else(|| "Le montage de destination n’existe pas dans ce projet.".to_owned()),
        None if compositions.len() == 1 => Ok(&compositions[0]),
        None if compositions.is_empty() => Err("Aucun montage n’existe pour ce projet.".into()),
        None => Err(format!(
            "Plusieurs montages existent; précise --composition-id. Options : {}",
            compositions
                .iter()
                .map(|composition| format!("{} ({})", composition.name, composition.composition_id))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn make_transfer_request(
    document: &crate::editing_studio::ScriptVisualDocument,
    composition: &Composition,
    track_id: &str,
    placement: &ScriptVisualPlacement,
) -> Result<ScriptVisualTransferRequest, String> {
    let candidate = document
        .candidate(&placement.candidate_id)
        .ok_or("Le candidat du placement est absent.")?;
    let target_fps = composition_frame_rate(composition.fps_num, composition.fps_den);
    let target_start_us =
        snap_script_visual_time_to_frame(placement.start_us, target_fps.0, target_fps.1);
    let target_end_us =
        snap_script_visual_time_to_frame(placement.end_us, target_fps.0, target_fps.1);
    let target_source_in_us = if candidate.kind == VisualCandidateKind::Video {
        snap_script_visual_time_to_frame(
            placement.source_in_us,
            candidate.media_fps_num,
            candidate.media_fps_den,
        )
    } else {
        0
    };
    if target_start_us == i64::MAX
        || target_end_us == i64::MAX
        || target_source_in_us == i64::MAX
        || target_end_us <= target_start_us
    {
        return Err(
            "Le placement ne peut pas être calé sur les cadences de la source et du montage."
                .into(),
        );
    }
    Ok(ScriptVisualTransferRequest {
        project_id: document.project_id.clone(),
        document_id: document.document_id.clone(),
        document_revision: document.revision,
        placement_id: placement.placement_id.clone(),
        candidate_id: candidate.candidate_id.clone(),
        source_sha256: candidate.media_sha256.clone(),
        placement_start_us: placement.start_us,
        placement_end_us: placement.end_us,
        source_in_us: placement.source_in_us,
        target_start_us,
        target_end_us,
        target_source_in_us,
        timing_basis: placement.timing_basis,
        composition_id: composition.composition_id.clone(),
        composition_revision: composition.revision,
        track_id: track_id.to_owned(),
    })
}

fn transfer_one_from_current_state(
    store: &mut StudioStore,
    options: &TransferAllOptions,
    placement_id: &str,
) -> Result<crate::editing_studio::ScriptVisualTransferReceipt, String> {
    let document = store
        .load_script_visual_document_for_composition(
            &options.project_id,
            options.composition_id.as_deref(),
        )?
        .ok_or("Le document Visuels du script n’existe plus.")?;
    let compositions = store.list_compositions(&options.project_id)?;
    let composition = select_transfer_destination(&compositions, options)?;
    let placement = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == placement_id)
        .ok_or("Le placement a changé avant son transfert.")?;
    let request = make_transfer_request(&document, composition, &options.track_id, placement)?;
    validate_script_visual_transfer_request(store, &request)?;
    transfer_script_visual_placement_with_store(store, &request, None)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
    schema_version: u32,
    project_id: String,
    #[serde(default)]
    composition_id: Option<String>,
    expected_revision: u64,
    #[serde(default)]
    user_authorization: Option<String>,
    operations: Vec<ScriptVisualEdit>,
}

fn validate_edit_header(request: &EditRequest) -> Result<(), String> {
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!("schema_version doit être {SCHEMA_VERSION}."));
    }
    if request.project_id.trim().is_empty() || request.project_id.len() > 200 {
        return Err("project_id doit être un identifiant de projet canonique non vide.".into());
    }
    if request.expected_revision == 0 {
        return Err("expected_revision doit être une révision positive du document.".into());
    }
    if request.operations.is_empty() || request.operations.len() > 64 {
        return Err("Le lot doit contenir de 1 à 64 opérations.".into());
    }
    Ok(())
}

pub fn edit(request_path: &str) -> Result<(), String> {
    let request: EditRequest = read_json(request_path, MAX_IMPORT_BYTES)?;
    validate_edit_header(&request)?;
    let requests_human_approval = request.operations.iter().any(|op| {
        matches!(
            op,
            ScriptVisualEdit::SetPlacementReviewState {
                review_state: ScriptVisualPlacementReviewState::Approved,
                ..
            }
        )
    });
    let authorized = request
        .user_authorization
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if requests_human_approval && !authorized {
        return Err(
            "Un agent ne peut pas passer un placement en `approved` sans validation humaine explicite (`user_authorization`)."
                .into(),
        );
    }
    #[cfg(not(test))]
    let _visuals_leases = begin_visuals_write(
        &request.project_id,
        request.composition_id.as_deref(),
        "Édition des visuels du script",
        false,
    )?;
    let mut store = StudioStore::open()?;
    let document = crate::editing_studio::apply_script_visual_edits_for_composition(
        &mut store,
        &request.project_id,
        request.composition_id.as_deref(),
        request.expected_revision,
        &request.operations,
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": document.composition_id,
        "document_id": document.document_id,
        "previous_revision": request.expected_revision,
        "saved_revision": document.revision,
        "operations_applied": request.operations.len(),
        "document": document,
    }))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SingleTransferRequest {
    schema_version: u32,
    project_id: String,
    composition_id: String,
    track_id: String,
    placement_id: String,
}

pub fn transfer(args: &[String]) -> Result<(), String> {
    let request_path = args
        .first()
        .filter(|value| !value.trim().is_empty() && !value.starts_with("--"))
        .ok_or("Usage: editing-studio script-visuals transfer <request.json> [--confirm]")?;
    let confirm = match &args[1..] {
        [] => false,
        [flag] if flag == "--confirm" => true,
        _ => return Err("Usage: editing-studio script-visuals transfer <request.json> [--confirm]".into()),
    };
    let request: SingleTransferRequest = read_json(request_path, MAX_IMPORT_BYTES)?;
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!("schema_version doit être {SCHEMA_VERSION}."));
    }
    if request.project_id.trim().is_empty()
        || request.composition_id.trim().is_empty()
        || request.track_id.trim().is_empty()
        || request.placement_id.trim().is_empty()
    {
        return Err("project_id, composition_id, track_id et placement_id sont obligatoires.".into());
    }
    #[cfg(not(test))]
    let _visuals_leases = begin_visuals_write(
        &request.project_id,
        Some(&request.composition_id),
        "Transfert d'un visuel vers le montage",
        true,
    )?;
    let mut store = StudioStore::open()?;
    let document = store
        .load_script_visual_document_for_composition(
            &request.project_id,
            Some(&request.composition_id),
        )?
        .or_else(|| store.load_script_visual_document(&request.project_id).ok().flatten())
        .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
    let composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or("Le montage de destination n’existe pas dans ce projet.")?;
    let placement = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == request.placement_id)
        .ok_or("Le placement demandé n’existe pas.")?;
    let transfer_request = make_transfer_request(&document, &composition, &request.track_id, placement)?;
    validate_script_visual_transfer_request(&store, &transfer_request)?;
    if !confirm {
        return print_json(&json!({
            "schema_version": SCHEMA_VERSION,
            "project_id": request.project_id,
            "document_id": document.document_id,
            "placement_id": request.placement_id,
            "dry_run": true,
            "eligible": true,
            "request": transfer_request,
        }));
    }
    let receipt = transfer_script_visual_placement_with_store(&mut store, &transfer_request, None)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": document.composition_id,
        "document_id": document.document_id,
        "placement_id": request.placement_id,
        "dry_run": false,
        "transferred": true,
        "receipt": receipt,
    }))
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UndoTransferRequest {
    schema_version: u32,
    project_id: String,
    document_id: String,
    placement_id: String,
}

pub fn undo_transfer(request_path: &str) -> Result<(), String> {
    let request: UndoTransferRequest = read_json(request_path, MAX_IMPORT_BYTES)?;
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!("schema_version doit être {SCHEMA_VERSION}."));
    }
    if request.project_id.trim().is_empty()
        || request.document_id.trim().is_empty()
        || request.placement_id.trim().is_empty()
    {
        return Err("project_id, document_id et placement_id sont obligatoires.".into());
    }
    let _ = StudioStore::open()?.active_project(&request.project_id)?;
    let clip_id = undo_script_visual_transfer(
        &request.project_id,
        &request.document_id,
        &request.placement_id,
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "document_id": request.document_id,
        "placement_id": request.placement_id,
        "undone": true,
        "removed_clip_id": clip_id,
    }))
}

pub fn resume_transfer(project_id: &str, operation_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    let _ = store.active_project(project_id)?;
    let operation = store
        .load_script_visual_transfer_operation(operation_id)?
        .ok_or("L’opération de transfert demandée n’existe pas.")?;
    if operation.project_id != project_id {
        return Err("L’opération de transfert n’appartient pas à ce projet.".into());
    }
    drop(store);
    let receipt = resume_script_visual_transfer_operation(operation_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "operation_id": operation_id,
        "receipt": receipt,
    }))
}

pub fn cancel_transfer(project_id: &str, operation_id: &str) -> Result<(), String> {
    let store = StudioStore::open()?;
    let _ = store.active_project(project_id)?;
    let operation = store
        .load_script_visual_transfer_operation(operation_id)?
        .ok_or("L’opération de transfert demandée n’existe pas.")?;
    if operation.project_id != project_id {
        return Err("L’opération de transfert n’appartient pas à ce projet.".into());
    }
    drop(store);
    let operation = cancel_script_visual_transfer_operation(operation_id)?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": project_id,
        "operation_id": operation_id,
        "operation": operation,
    }))
}

fn canonical_request_id(request_id: &str) -> Result<String, String> {
    uuid::Uuid::parse_str(request_id)
        .map(|id| id.hyphenated().to_string())
        .map_err(|_| "request_id doit être un UUID stable pour cette demande d’import.".into())
}

fn validate_request_header(request: &ImportRequest) -> Result<(), String> {
    if request.schema_version != SCHEMA_VERSION {
        return Err(format!("schema_version doit être {SCHEMA_VERSION}."));
    }
    if request.project_id.trim().is_empty() || request.project_id.len() > 200 {
        return Err("project_id doit être un identifiant de projet canonique non vide.".into());
    }
    if uuid::Uuid::parse_str(&request.request_id).is_err() {
        return Err("request_id doit être un UUID stable pour cette demande d’import.".into());
    }
    if !request.new_chronology
        && request.composition_id.is_none()
        && (request.expected_revision == 0 || request.expected_revision > i64::MAX as u64)
    {
        return Err("expected_revision doit être une révision positive du document.".into());
    }
    if request.expected_revision > i64::MAX as u64 {
        return Err("expected_revision dépasse la limite prise en charge.".into());
    }
    if request.candidates.is_empty() {
        return Err("Une importation agent doit contenir au moins un candidat.".into());
    }
    if request.candidates.len() > MAX_CANDIDATES
        || request.passages.len() > MAX_PASSAGES
        || request.placements.len() > MAX_PLACEMENTS
    {
        return Err(format!(
            "La demande dépasse les limites : {MAX_CANDIDATES} candidats, {MAX_PASSAGES} passages et {MAX_PLACEMENTS} placements au plus."
        ));
    }
    Ok(())
}

fn request_fingerprint(request: &ImportRequest) -> Result<String, String> {
    let bytes = serde_json::to_vec(request)
        .map_err(|error| format!("Impossible de normaliser la demande d’import : {error}"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn counts(request: &ImportRequest) -> Value {
    json!({
        "passages": request.passages.len(),
        "candidates": request.candidates.len(),
        "placements": request.placements.len(),
    })
}

fn reject_existing_ids<'a>(
    incoming_ids: impl Iterator<Item = &'a str>,
    existing_ids: &HashSet<&str>,
    kind: &str,
) -> Result<(), String> {
    for id in incoming_ids {
        if existing_ids.contains(id) {
            return Err(format!(
                "L’identifiant {kind} {id} existe déjà; l’import agent est additif et ne remplace rien."
            ));
        }
    }
    Ok(())
}

fn import_passage(input: &PassageInput, script: &str) -> Result<ScriptVisualPassage, String> {
    if input.start_us.is_some() != input.end_us.is_some() {
        return Err(format!(
            "Le passage {} doit fournir start_us et end_us ensemble.",
            input.passage_id
        ));
    }
    let has_timed_word_cue = input
        .word_cues
        .iter()
        .any(|cue| cue.start_us.is_some() || cue.end_us.is_some());
    if has_timed_word_cue && input.start_us.is_none() {
        return Err(format!(
            "Le passage {} doit fournir ses bornes temporelles quand ses annotations de mots sont minutées.",
            input.passage_id
        ));
    }
    if input
        .word_cues
        .iter()
        .any(|cue| cue.start_us.is_some() != cue.end_us.is_some())
    {
        return Err(format!(
            "Chaque annotation minutée du passage {} doit fournir start_us et end_us ensemble.",
            input.passage_id
        ));
    }
    if char_slice(script, input.start_char, input.end_char).as_deref() != Some(input.text.as_str())
    {
        return Err(format!(
            "Le passage {} ne correspond pas exactement au texte du script et à ses offsets Unicode.",
            input.passage_id
        ));
    }
    let timed = input.start_us.is_some();
    Ok(ScriptVisualPassage {
        passage_id: input.passage_id.clone(),
        start_char: input.start_char,
        end_char: input.end_char,
        text: input.text.clone(),
        meaning: input.meaning.clone(),
        intent: input.intent.clone(),
        act_id: input.act_id.trim().to_owned(),
        act_label: input.act_label.trim().to_owned(),
        visual_role: input.visual_role,
        target_medium: input.target_medium,
        recommended_skill: input.recommended_skill.trim().to_owned(),
        visual_brief: input.visual_brief.trim().to_owned(),
        script_sha256: script_sha256(script),
        word_cues: input
            .word_cues
            .iter()
            .map(|cue| ScriptVisualWordCue {
                start_char: cue.start_char,
                end_char: cue.end_char,
                text: cue.text.clone(),
                start_us: cue.start_us,
                end_us: cue.end_us,
                key: cue.key,
            })
            .collect(),
        start_us: input.start_us,
        end_us: input.end_us,
        timing_basis: timed.then_some(VisualTimingBasis::Estimated),
        decision: VisualDecision::Unresolved,
        needs_review: false,
        timing_needs_review: timed,
        linked_text_passage_id: None,
        contract: input.contract.clone(),
    })
}

fn import_candidate(input: &CandidateInput) -> Result<ScriptVisualCandidate, String> {
    if input.kind == VisualCandidateKind::Idea {
        return Err(format!(
            "Le candidat {} de type 'idea' est refusé : importe un média local récupéré (image/video) ou une source web exploitable (reference), sinon ne crée aucune fiche.",
            input.candidate_id
        ));
    }
    if input.kind == VisualCandidateKind::Reference && input.source_url.trim().is_empty() {
        return Err(format!(
            "Le candidat {} de type 'reference' doit fournir une source_url non vide.",
            input.candidate_id
        ));
    }
    if input.recommendation_role == ScriptVisualRecommendationRole::Unspecified {
        return Err(format!(
            "Le candidat {} doit préciser recommendation_role: recommended ou alternative.",
            input.candidate_id
        ));
    }
    if input
        .rationale
        .as_deref()
        .is_none_or(|rationale| rationale.trim().is_empty())
    {
        return Err(format!(
            "Le candidat {} doit expliquer sa pertinence dans rationale.",
            input.candidate_id
        ));
    }
    Ok(ScriptVisualCandidate {
        candidate_id: input.candidate_id.clone(),
        kind: input.kind,
        title: input.title.clone(),
        description: input.description.clone(),
        rationale: input.rationale.clone(),
        origin: ScriptVisualOrigin::Agent,
        recommendation_role: input.recommendation_role,
        display_duration_us: input.display_duration_us,
        query: input.query.clone(),
        source_url: input.source_url.clone(),
        provider: input.provider.clone(),
        creator: input.creator.clone(),
        license: input.license.clone(),
        credit: input.credit.clone(),
        // Raw input is not trusted; the import applies an allowed declaration
        // only after the local file, hash, and provenance fields are verified.
        declared_use: String::new(),
        media_path: input.media_path.clone(),
        media_sha256: input.media_sha256.clone(),
        media_duration_us: input.media_duration_us,
        media_width: input.media_width,
        media_height: input.media_height,
        media_fps_num: input.media_fps_num,
        media_fps_den: input.media_fps_den,
        passage_ids: input.passage_ids.clone(),
        source_skill: input.source_skill.trim().to_owned(),
        perceptual_hash: input.perceptual_hash.trim().to_owned(),
        ai_generated: input.ai_generated,
        is_working_card: input.is_working_card,
        linked_clip_id: input.linked_clip_id.clone(),
    })
}

fn import_placement(
    input: &PlacementInput,
    candidate: Option<&ScriptVisualCandidate>,
    document: &crate::editing_studio::ScriptVisualDocument,
    candidate_media_verified: bool,
) -> ScriptVisualPlacement {
    let mut placement = ScriptVisualPlacement {
        placement_id: input.placement_id.clone(),
        candidate_id: input.candidate_id.clone(),
        review_state: ScriptVisualPlacementReviewState::Proposed,
        passage_ids: input.passage_ids.clone(),
        start_us: input.start_us,
        end_us: input.end_us,
        timing_basis: VisualTimingBasis::Estimated,
        source_in_us: input.source_in_us,
        timing_needs_review: true,
    };
    let exact_timed_passages = document.placement_matches_timed_passages(&placement);
    if exact_timed_passages {
        placement.timing_needs_review = false;
    }
    if input.auto_approve
        && candidate.is_some_and(|candidate| {
            auto_approval_candidate_eligible(candidate, candidate_media_verified)
        })
        && exact_timed_passages
        && !document.placement_passages_need_review(&placement)
    {
        placement.review_state = ScriptVisualPlacementReviewState::Approved;
    }
    placement
}

fn auto_approval_candidate_eligible(
    candidate: &ScriptVisualCandidate,
    local_media_verified: bool,
) -> bool {
    !candidate.is_working_card
        && local_media_verified
        && candidate.kind.can_transfer()
        && candidate.rights_declared()
        && candidate.media_is_fingerprintable()
        && !candidate.provider.trim().is_empty()
        && !candidate.creator.trim().is_empty()
        && !candidate.license.trim().is_empty()
}

fn apply_verified_rights_declaration(
    input: &CandidateInput,
    candidate: &mut ScriptVisualCandidate,
) -> Result<(), String> {
    match input.declared_use.as_str() {
        "" => Ok(()),
        "own_or_licensed" => {
            if !candidate.kind.can_transfer() || !candidate.media_is_fingerprintable() {
                return Err(format!(
                    "Le candidat {} ne peut déclarer own_or_licensed sans fichier local vérifié.",
                    candidate.candidate_id
                ));
            }
            if input.provider.trim().is_empty()
                || input.creator.trim().is_empty()
                || input.license.trim().is_empty()
            {
                return Err(format!(
                    "Le candidat {} doit préciser provider, creator et license avant de déclarer own_or_licensed.",
                    candidate.candidate_id
                ));
            }
            // This records the supplied declaration after the local file and
            // SHA-256 have been verified. The metadata is provenance, not a
            // separate certification.
            candidate.declared_use = "own_or_licensed".into();
            Ok(())
        }
        _ => Err(format!(
            "Le candidat {} doit laisser declared_use vide ou fournir own_or_licensed.",
            candidate.candidate_id
        )),
    }
}

fn canonical_media_project_folder(project_id: &str) -> Result<PathBuf, String> {
    crate::project_media_paths::ProjectMediaPaths::for_project_id(project_id)?
        .canonical_project_directory()
}

fn validate_local_media(
    candidate: &mut ScriptVisualCandidate,
    project_folder: Option<&Path>,
) -> Result<(), String> {
    if candidate.kind.can_transfer() && candidate.media_path.trim().is_empty() {
        return Err(format!(
            "Le candidat média {} doit fournir un chemin de fichier local.",
            candidate.candidate_id
        ));
    }
    if candidate.media_path.trim().is_empty() {
        if !candidate.media_sha256.trim().is_empty() {
            return Err(format!(
                "Le candidat {} fournit un SHA-256 sans chemin média.",
                candidate.candidate_id
            ));
        }
        return Ok(());
    }
    if !candidate.kind.can_transfer() {
        return Err(format!(
            "Le candidat {} ne peut pas contenir de chemin média local pour ce type.",
            candidate.candidate_id
        ));
    }
    if !Path::new(&candidate.media_path).is_absolute() {
        return Err(format!(
            "Le chemin média du candidat {} doit être absolu.",
            candidate.candidate_id
        ));
    }
    let proposed_path = fs::canonicalize(&candidate.media_path).map_err(|error| {
        format!(
            "Impossible de résoudre le média du candidat {} : {error}",
            candidate.candidate_id
        )
    })?;
    let project_folder = project_folder.ok_or_else(|| {
        format!(
            "Le média du candidat {} ne peut pas être résolu dans le dossier canonique du projet.",
            candidate.candidate_id
        )
    })?;
    if !proposed_path.starts_with(project_folder) {
        return Err(format!(
            "Le média du candidat {} doit se trouver dans le dossier canonique de ce projet.",
            candidate.candidate_id
        ));
    }
    let path_metadata = fs::metadata(&proposed_path).map_err(|error| {
        format!(
            "Impossible de lire le média du candidat {} : {error}",
            candidate.candidate_id
        )
    })?;
    if !path_metadata.is_file() {
        return Err(format!(
            "Le chemin média du candidat {} doit désigner un fichier régulier.",
            candidate.candidate_id
        ));
    }
    let max_bytes = match candidate.kind {
        VisualCandidateKind::Image => MAX_IMAGE_BYTES,
        VisualCandidateKind::Video => MAX_VIDEO_BYTES,
        VisualCandidateKind::Idea | VisualCandidateKind::Reference => unreachable!(),
    };
    if path_metadata.len() == 0 || path_metadata.len() > max_bytes {
        return Err(format!(
            "Le fichier média du candidat {} doit faire entre 1 octet et {} Mio.",
            candidate.candidate_id,
            max_bytes / (1024 * 1024)
        ));
    }
    let supplied_hash = candidate.media_sha256.trim();
    if supplied_hash.len() != 64 || !supplied_hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "Le candidat {} doit fournir un SHA-256 valide pour son média local.",
            candidate.candidate_id
        ));
    }
    let mut file = File::open(&proposed_path).map_err(|error| {
        format!(
            "Impossible d’ouvrir le média du candidat {} : {error}",
            candidate.candidate_id
        )
    })?;
    let opened_metadata = file.metadata().map_err(|error| {
        format!(
            "Impossible de vérifier le média ouvert du candidat {} : {error}",
            candidate.candidate_id
        )
    })?;
    if !opened_metadata.is_file() || opened_metadata.len() == 0 || opened_metadata.len() > max_bytes
    {
        return Err(format!(
            "Le fichier ouvert du candidat {} doit être régulier et faire entre 1 octet et {} Mio.",
            candidate.candidate_id,
            max_bytes / (1024 * 1024)
        ));
    }
    let opened_path = final_path_for_open_file(&file, &proposed_path)?;
    if !opened_path.starts_with(project_folder) {
        return Err(format!(
            "Le média ouvert du candidat {} doit rester dans le dossier canonique de ce projet.",
            candidate.candidate_id
        ));
    }
    let (actual_hash, bytes_read) = hash_open_file_with_limit(&mut file, max_bytes)?;
    if bytes_read == 0 {
        return Err(format!(
            "Le fichier média du candidat {} est vide.",
            candidate.candidate_id
        ));
    }
    if !actual_hash.eq_ignore_ascii_case(supplied_hash) {
        return Err(format!(
            "Le SHA-256 fourni pour le média du candidat {} ne correspond pas au fichier.",
            candidate.candidate_id
        ));
    }
    let asset_kind = match candidate.kind {
        VisualCandidateKind::Image => CompositionAssetKind::Image,
        VisualCandidateKind::Video => CompositionAssetKind::Video,
        VisualCandidateKind::Idea | VisualCandidateKind::Reference => {
            return Err(format!(
                "Le candidat {} ne peut pas contenir de chemin média local pour ce type.",
                candidate.candidate_id
            ));
        }
    };
    let inspected = inspect_composition_asset_media(&opened_path, asset_kind)?;
    let mut rechecked_file = File::open(&opened_path).map_err(|error| {
        format!(
            "Impossible de revérifier le média du candidat {} après son inspection : {error}",
            candidate.candidate_id
        )
    })?;
    let rechecked_metadata = rechecked_file.metadata().map_err(|error| {
        format!(
            "Impossible de revérifier le média du candidat {} après son inspection : {error}",
            candidate.candidate_id
        )
    })?;
    if !rechecked_metadata.is_file()
        || rechecked_metadata.len() == 0
        || rechecked_metadata.len() > max_bytes
    {
        return Err(format!(
            "Le média du candidat {} a changé de type ou de taille pendant son inspection.",
            candidate.candidate_id
        ));
    }
    let rechecked_path = final_path_for_open_file(&rechecked_file, &opened_path)?;
    if !rechecked_path.starts_with(project_folder) || rechecked_path != opened_path {
        return Err(format!(
            "Le chemin final du média du candidat {} a changé pendant son inspection.",
            candidate.candidate_id
        ));
    }
    let (current_path_hash, _) = hash_open_file_with_limit(&mut rechecked_file, max_bytes)?;
    if !current_path_hash.eq_ignore_ascii_case(&actual_hash) {
        return Err(format!(
            "Le média du candidat {} a changé pendant son inspection.",
            candidate.candidate_id
        ));
    }
    candidate.media_path = opened_path.to_string_lossy().into_owned();
    candidate.media_sha256 = actual_hash.to_ascii_lowercase();
    apply_inspected_media_metadata(candidate, inspected);
    Ok(())
}

fn apply_inspected_media_metadata(
    candidate: &mut ScriptVisualCandidate,
    inspected: CompositionAssetMediaMetadata,
) {
    candidate.media_width = inspected.width;
    candidate.media_height = inspected.height;
    if candidate.kind == VisualCandidateKind::Video {
        candidate.media_duration_us = inspected.duration_us;
        candidate.media_fps_num = inspected.fps_num;
        candidate.media_fps_den = inspected.fps_den;
    }
}

fn hash_open_file_with_limit(file: &mut File, max_bytes: u64) -> Result<(String, u64), String> {
    let mut digest = Sha256::new();
    let mut bytes_read = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let remaining_with_sentinel = max_bytes
            .saturating_add(1)
            .saturating_sub(bytes_read)
            .min(buffer.len() as u64) as usize;
        if remaining_with_sentinel == 0 {
            return Err(format!(
                "Le fichier média dépasse la limite de {max_bytes} octets."
            ));
        }
        let count = file
            .read(&mut buffer[..remaining_with_sentinel])
            .map_err(|error| format!("Impossible de lire le média ouvert : {error}"))?;
        if count == 0 {
            break;
        }
        bytes_read = bytes_read
            .checked_add(count as u64)
            .ok_or("La taille du média dépasse la limite prise en charge.")?;
        if bytes_read > max_bytes {
            return Err(format!(
                "Le fichier média dépasse la limite de {max_bytes} octets."
            ));
        }
        digest.update(&buffer[..count]);
    }
    Ok((format!("{:x}", digest.finalize()), bytes_read))
}

#[cfg(windows)]
fn final_path_for_open_file(file: &File, _proposed_path: &Path) -> Result<PathBuf, String> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{FILE_NAME_NORMALIZED, GetFinalPathNameByHandleW, VOLUME_NAME_DOS},
    };

    let mut buffer = vec![0_u16; 512];
    loop {
        let length = unsafe {
            GetFinalPathNameByHandleW(
                file.as_raw_handle() as HANDLE,
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                FILE_NAME_NORMALIZED | VOLUME_NAME_DOS,
            )
        };
        if length == 0 {
            return Err(format!(
                "Impossible de vérifier le chemin final du média ouvert : {}",
                std::io::Error::last_os_error()
            ));
        }
        if (length as usize) >= buffer.len() {
            buffer.resize(length as usize + 1, 0);
            continue;
        }
        let path = String::from_utf16(&buffer[..length as usize])
            .map_err(|_| "Le chemin final du média ouvert n’est pas un chemin Windows valide.")?;
        // Keep the Win32 extended-length prefix returned by the handle. The
        // canonical project root and the opened handle path both use it, and
        // later media readers already accept canonical Windows paths.
        return Ok(PathBuf::from(path));
    }
}

#[cfg(target_os = "linux")]
fn final_path_for_open_file(file: &File, _proposed_path: &Path) -> Result<PathBuf, String> {
    use std::os::fd::AsRawFd;
    fs::canonicalize(format!("/proc/self/fd/{}", file.as_raw_fd())).map_err(|error| {
        format!("Impossible de vérifier le chemin final du média ouvert : {error}")
    })
}

#[cfg(not(any(windows, target_os = "linux")))]
fn final_path_for_open_file(_file: &File, _proposed_path: &Path) -> Result<PathBuf, String> {
    Err("La vérification du chemin final média par handle n’est pas disponible sur cette plateforme.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        editing_studio::{Composition, ScriptVisualDocument, hash_file},
        project_media_paths::ProjectMediaPaths,
    };

    struct TransferFixture {
        store: Option<StudioStore>,
        project_id: String,
        composition_id: String,
        _project_root_environment: ProjectRootEnvironment,
        _temp_root: TempFixtureRoot,
    }

    impl Drop for TransferFixture {
        fn drop(&mut self) {
            drop(self.store.take());
        }
    }

    struct TempFixtureRoot(PathBuf);

    impl Drop for TempFixtureRoot {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    struct ProjectRootEnvironment {
        _guard: crate::project_root::test_env::ProjectRootEnvGuard,
    }

    impl ProjectRootEnvironment {
        fn use_root(root: &Path) -> Self {
            Self {
                _guard: crate::project_root::test_env::ProjectRootEnvGuard::set(root),
            }
        }
    }

    fn transfer_fixture() -> TransferFixture {
        let temp_root = TempFixtureRoot(std::env::temp_dir().join(format!(
            "track-content-script-visual-transfer-{}",
            uuid::Uuid::new_v4()
        )));
        let canonical_project_root = temp_root.0.join("project");
        let desktop_root = temp_root.0.join("desktop");
        fs::create_dir_all(&canonical_project_root).unwrap();
        fs::create_dir_all(&desktop_root).unwrap();
        fs::write(canonical_project_root.join("AGENTS.md"), "# Test registry\n").unwrap();
        fs::write(canonical_project_root.join("Index.md"), "# Test index\n").unwrap();
        let project_root_environment = ProjectRootEnvironment::use_root(&canonical_project_root);
        let (folder_id, project_directory) = loop {
            let folder_id = format!(
                "9{:012}",
                uuid::Uuid::new_v4().as_u128() % 1_000_000_000_000
            );
            let project_directory = canonical_project_root.join(&folder_id);
            if !project_directory.exists() {
                break (folder_id, project_directory);
            }
        };
        fs::create_dir_all(&project_directory).unwrap();
        let project_id = format!("script-visual-transfer-{folder_id}");
        fs::write(
            project_directory.join("Info.md"),
            format!("# Transfer fixture\n\n- Identifiant Studio (`projectId`) : `{project_id}`\n"),
        )
        .unwrap();

        let paths = ProjectMediaPaths::for_project_id(&project_id).unwrap();
        paths.ensure_standard_tree().unwrap();
        let media_directory = paths.canonical_project_directory().unwrap();
        let image_directory = media_directory.join("01_sources").join("images");

        let mut store = StudioStore::from_root(&desktop_root).unwrap();
        store
            .database_ref()
            .connection
            .execute(
                "INSERT INTO project_registry
                 (folder_id,project_id,title,draft_id,archived,link_status,observed_capcut_title,link_issue,source_fingerprint,updated_at_ms)
                 VALUES (?1,?2,'Transfer fixture',NULL,0,'missing',NULL,NULL,?3,0)",
                rusqlite::params![folder_id, project_id, "fixture-fingerprint"],
            )
            .unwrap();

        let mut composition = Composition::blank(&project_id, "Transfer fixture");
        composition = store.save_composition(&composition).unwrap();
        let mut document = ScriptVisualDocument::new_for_composition(&project_id, None);
        document.draft_text = Some("Trois images à trois repères.".into());

        for (index, start_us) in [0_i64, 2_000_000, 4_000_000].into_iter().enumerate() {
            let candidate_id = uuid::Uuid::new_v4().to_string();
            let placement_id = uuid::Uuid::new_v4().to_string();
            let path = image_directory.join(format!("transfer-{index}.png"));
            let color = image::Rgba([(index as u8) * 70, 30, 200, 255]);
            let image = image::RgbaImage::from_pixel(12, 8, color);
            let mut encoded = std::io::Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(image)
                .write_to(&mut encoded, image::ImageFormat::Png)
                .unwrap();
            fs::write(&path, encoded.into_inner()).unwrap();

            document.candidates.push(ScriptVisualCandidate {
                candidate_id: candidate_id.clone(),
                kind: VisualCandidateKind::Image,
                title: format!("Image {index}"),
                description: String::new(),
                rationale: Some("Couvre un repère éditorial.".into()),
                origin: ScriptVisualOrigin::Agent,
                recommendation_role: ScriptVisualRecommendationRole::Recommended,
                display_duration_us: None,
                query: String::new(),
                source_url: String::new(),
                provider: "Fixture provider".into(),
                creator: "Fixture creator".into(),
                license: "Fixture license".into(),
                credit: String::new(),
                declared_use: "own_or_licensed".into(),
                media_path: path.to_string_lossy().into_owned(),
                media_sha256: crate::editing_studio::hash_file(&path).unwrap(),
                media_duration_us: 0,
                media_width: 12,
                media_height: 8,
                media_fps_num: 0,
                media_fps_den: 1,
                passage_ids: Vec::new(),
                source_skill: String::new(),
                perceptual_hash: String::new(),
                ai_generated: false,
                is_working_card: false,
                linked_clip_id: None,
            });
            document.placements.push(ScriptVisualPlacement {
                placement_id,
                candidate_id,
                review_state: ScriptVisualPlacementReviewState::Approved,
                passage_ids: Vec::new(),
                start_us,
                end_us: start_us + 1_000_000,
                timing_basis: VisualTimingBasis::Manual,
                source_in_us: 0,
                timing_needs_review: false,
            });
        }

        store.save_script_visual_document(&document).unwrap();
        TransferFixture {
            store: Some(store),
            project_id,
            composition_id: composition.composition_id,
            _project_root_environment: project_root_environment,
            _temp_root: temp_root,
        }
    }

    fn fixture_transfer_options(project_id: &str, confirm: bool) -> TransferAllOptions {
        TransferAllOptions {
            project_id: project_id.to_owned(),
            track_id: "track-1".into(),
            composition_id: None,
            act_id: None,
            confirm,
        }
    }

    #[test]
    fn hydrate_empty_existing_document_syncs_script_and_vo_reference_from_composition() {
        let mut fixture = transfer_fixture();
        let store = fixture.store.as_mut().unwrap();
        let mut comp = store
            .list_compositions(&fixture.project_id)
            .unwrap()
            .into_iter()
            .find(|c| c.composition_id == fixture.composition_id)
            .unwrap();
        comp.text_audio.script = "Dix mille tâches par mois sur Zapier, Make et n8n.".into();
        comp.tracks.push(crate::editing_studio::CompositionTrack {
            track_id: "track-audio".into(),
            name: "Audio".into(),
            locked: false,
            visible: true,
            muted: false,
        });
        comp.assets.push(crate::editing_studio::CompositionAsset {
            asset_id: "asset-vo".into(),
            kind: crate::editing_studio::CompositionAssetKind::Audio,
            name: "vo.wav".into(),
            path: "fixture-vo.wav".into(),
            sha256: "0".repeat(64),
            duration_us: 10_000_000,
            width: 0,
            height: 0,
            fps_num: 0,
            fps_den: 0,
            waveform_path: None,
            source_path: None,
        });
        comp.audio_clips.push(crate::editing_studio::AudioClip {
            clip_id: "vo_2ca0436292854cd0a1b21f90250ec953".into(),
            track_id: "track-audio".into(),
            asset_id: "asset-vo".into(),
            source_in_us: 0,
            duration_us: 10_000_000,
            start_us: 0,
            gain: 1.0,
            fade_in_us: 0,
            fade_out_us: 0,
            narration_text: String::new(),
            voiceover_generation: None,
            kind: crate::editing_studio::AudioClipKind::Voiceover,
        });
        let comp = store.save_composition(&comp).unwrap();

        let mut empty_existing = ScriptVisualDocument::new_for_composition(
            &fixture.project_id,
            Some(&comp.composition_id),
        );
        empty_existing.revision = 1;
        empty_existing.draft_text = Some(String::new());

        hydrate_empty_script_visual_document(
            &mut empty_existing,
            Some(&comp.composition_id),
            &[comp.clone()],
            store,
        )
        .unwrap();

        assert_eq!(
            empty_existing.script_text(),
            "Dix mille tâches par mois sur Zapier, Make et n8n."
        );
        assert_eq!(
            empty_existing
                .voice_reference
                .as_ref()
                .map(|v| v.audio_clip_id.as_str()),
            Some("vo_2ca0436292854cd0a1b21f90250ec953")
        );
        assert!(empty_existing.validate().is_ok());
    }

    #[test]
    fn script_visuals_show_exposes_passages_candidates_placements_and_transfer_state() {
        let mut fixture = transfer_fixture();
        let store = fixture.store.as_mut().unwrap();
        let before = store
            .load_script_visual_document(&fixture.project_id)
            .unwrap()
            .unwrap()
            .revision;
        let shown = show_with_store(store, &fixture.project_id).unwrap();
        assert_eq!(shown["read_only"], true);
        assert_eq!(shown["passages"].as_array().unwrap().len(), 0);
        assert_eq!(shown["candidates"].as_array().unwrap().len(), 3);
        assert_eq!(shown["placements"].as_array().unwrap().len(), 3);
        assert_eq!(shown["placements"][0]["transfer_status"], "not_transferred");
        assert_eq!(shown["transfer_receipts"].as_array().unwrap().len(), 0);
        let after = store
            .load_script_visual_document(&fixture.project_id)
            .unwrap()
            .unwrap()
            .revision;
        assert_eq!(before, after);
    }

    #[test]
    fn transfer_all_options_require_track_and_default_to_dry_run() {
        let options = parse_transfer_all_options(&[
            "project-1".into(),
            "--track-id".into(),
            "track-1".into(),
        ])
        .unwrap();
        assert!(!options.confirm);
        assert!(parse_transfer_all_options(&["project-1".into()]).is_err());

        let confirmed = parse_transfer_all_options(&[
            "project-1".into(),
            "--track-id".into(),
            "track-1".into(),
            "--confirm".into(),
        ])
        .unwrap();
        assert!(confirmed.confirm);

        let placement: PlacementInput = serde_json::from_value(json!({
            "placement_id": uuid::Uuid::new_v4().to_string(),
            "candidate_id": uuid::Uuid::new_v4().to_string(),
            "start_us": 0,
            "end_us": 1_000_000
        }))
        .unwrap();
        assert!(!placement.auto_approve);
    }

    #[test]
    fn agent_import_forces_provenance_and_unverified_rights() {
        let candidate = CandidateInput {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Reference,
            title: "Plan de détail".into(),
            description: String::new(),
            rationale: Some("Met en évidence la matière.".into()),
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: "https://commons.wikimedia.org/wiki/File:Example.jpg".into(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            declared_use: String::new(),
            credit: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        };
        let imported = import_candidate(&candidate).unwrap();
        assert_eq!(imported.origin, ScriptVisualOrigin::Agent);
        assert_eq!(
            imported.recommendation_role,
            ScriptVisualRecommendationRole::Recommended
        );
        assert!(imported.declared_use.is_empty());
    }

    #[test]
    fn agent_import_rejects_idea_and_empty_reference_candidates() {
        let idea = CandidateInput {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Idea,
            title: "Idée sans média".into(),
            description: String::new(),
            rationale: Some("Suggestion sans fichier.".into()),
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            declared_use: String::new(),
            credit: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        };
        assert!(import_candidate(&idea).is_err());

        let mut empty_ref = idea;
        empty_ref.kind = VisualCandidateKind::Reference;
        assert!(import_candidate(&empty_ref).is_err());
    }

    #[test]
    fn request_uuid_is_canonicalized_before_idempotency_lookup() {
        let request_id = "a0b1c2d3-e4f5-4678-9abc-def012345678";

        assert_eq!(
            canonical_request_id(&request_id.to_ascii_uppercase()).unwrap(),
            request_id
        );
    }

    #[test]
    fn provenance_fields_alone_do_not_declare_transfer_rights() {
        let input = CandidateInput {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Reference,
            title: "Référence".into(),
            description: String::new(),
            rationale: Some("Exemple de provenance.".into()),
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: "https://commons.wikimedia.org/wiki/File:Example.jpg".into(),
            provider: "Provider".into(),
            creator: "Creator".into(),
            license: "License".into(),
            declared_use: String::new(),
            credit: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: Vec::new(),
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        };
        let mut imported = import_candidate(&input).unwrap();

        apply_verified_rights_declaration(&input, &mut imported).unwrap();
        assert!(!imported.rights_declared());
        assert!(imported.declared_use.is_empty());
    }

    #[test]
    fn bounded_media_hash_rejects_a_file_over_the_limit() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-bounded-hash-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("sample.png");
        std::fs::write(&path, b"more than the test limit").unwrap();
        let mut file = File::open(&path).unwrap();

        assert!(
            hash_open_file_with_limit(&mut file, 8)
                .unwrap_err()
                .contains("dépasse la limite de 8 octets")
        );
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn imported_agent_placements_are_proposed_and_timing_needs_review() {
        let document = crate::editing_studio::ScriptVisualDocument::new_for_composition("project-1", None);
        let placement = import_placement(
            &PlacementInput {
                placement_id: uuid::Uuid::new_v4().to_string(),
                candidate_id: uuid::Uuid::new_v4().to_string(),
                passage_ids: vec![],
                start_us: 1_000_000,
                end_us: 2_000_000,
                source_in_us: 0,
                auto_approve: false,
            },
            None,
            &document,
            false,
        );
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
        assert_eq!(placement.timing_basis, VisualTimingBasis::Estimated);
        assert!(placement.timing_needs_review);
    }

    #[test]
    fn exact_timed_passage_bounds_clear_timing_review_independently_of_approval() {
        let passage_id = uuid::Uuid::new_v4().to_string();
        let mut document = ScriptVisualDocument::new_for_composition("project-1", None);
        document
            .passages
            .push(crate::editing_studio::ScriptVisualPassage {
                passage_id: passage_id.clone(),
                start_char: 0,
                end_char: 5,
                text: "texte".into(),
                meaning: String::new(),
                intent: String::new(),
                act_id: String::new(),
                act_label: String::new(),
                visual_role: VisualBeatRole::Unspecified,
                target_medium: VisualTargetMedium::Unspecified,
                recommended_skill: String::new(),
                visual_brief: String::new(),
                script_sha256: crate::editing_studio::script_sha256("texte"),
                word_cues: Vec::new(),
                start_us: Some(1_000_000),
                end_us: Some(2_000_000),
                timing_basis: Some(VisualTimingBasis::Estimated),
                decision: crate::editing_studio::VisualDecision::Unresolved,
                needs_review: false,
                timing_needs_review: true,
                linked_text_passage_id: None,
                contract: Default::default(),
            });
        let input = PlacementInput {
            placement_id: uuid::Uuid::new_v4().to_string(),
            candidate_id: uuid::Uuid::new_v4().to_string(),
            passage_ids: vec![passage_id],
            start_us: 1_000_000,
            end_us: 2_000_000,
            source_in_us: 0,
            auto_approve: false,
        };

        let placement = import_placement(&input, None, &document, false);
        assert!(!placement.timing_needs_review);
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );

        let verified_candidate = ScriptVisualCandidate {
            candidate_id: input.candidate_id.clone(),
            kind: VisualCandidateKind::Image,
            title: "Image vérifiée".into(),
            description: String::new(),
            rationale: Some("Image locale avec provenance.".into()),
            origin: ScriptVisualOrigin::Agent,
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: "Provider".into(),
            creator: "Creator".into(),
            license: "License".into(),
            credit: String::new(),
            declared_use: "own_or_licensed".into(),
            media_path: "/medias/00000001/01_sources/images/image.png".into(),
            media_sha256: "a".repeat(64),
            media_duration_us: 0,
            media_width: 8,
            media_height: 8,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: Vec::new(),
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        };
        let auto_approved = import_placement(
            &PlacementInput {
                auto_approve: true,
                ..input.clone()
            },
            Some(&verified_candidate),
            &document,
            true,
        );
        assert!(!auto_approved.timing_needs_review);
        assert_eq!(
            auto_approved.review_state,
            ScriptVisualPlacementReviewState::Approved
        );

        let mut incomplete_provenance = verified_candidate;
        incomplete_provenance.license.clear();
        let without_license = import_placement(
            &PlacementInput {
                auto_approve: true,
                ..input
            },
            Some(&incomplete_provenance),
            &document,
            true,
        );
        assert_eq!(
            without_license.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
    }

    #[test]
    fn auto_approval_rejects_noncontiguous_passage_coverage() {
        let first_id = uuid::Uuid::new_v4().to_string();
        let second_id = uuid::Uuid::new_v4().to_string();
        let mut document = ScriptVisualDocument::new_for_composition("project-1", None);
        for (passage_id, start_us, end_us) in [
            (first_id.clone(), 0, 1_000_000),
            (second_id.clone(), 2_000_000, 3_000_000),
        ] {
            document
                .passages
                .push(crate::editing_studio::ScriptVisualPassage {
                    passage_id,
                    start_char: 0,
                    end_char: 5,
                    text: "texte".into(),
                    meaning: String::new(),
                    intent: String::new(),
                    act_id: String::new(),
                    act_label: String::new(),
                    visual_role: VisualBeatRole::Unspecified,
                    target_medium: VisualTargetMedium::Unspecified,
                    recommended_skill: String::new(),
                    visual_brief: String::new(),
                    script_sha256: crate::editing_studio::script_sha256("texte"),
                    word_cues: Vec::new(),
                    start_us: Some(start_us),
                    end_us: Some(end_us),
                    timing_basis: Some(VisualTimingBasis::Estimated),
                    decision: crate::editing_studio::VisualDecision::Unresolved,
                    needs_review: false,
                    timing_needs_review: true,
                    linked_text_passage_id: None,
                    contract: Default::default(),
                });
        }
        let candidate = ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Image,
            title: "Image locale".into(),
            description: String::new(),
            rationale: Some("Illustration précise.".into()),
            origin: ScriptVisualOrigin::Agent,
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: "Provider".into(),
            creator: "Creator".into(),
            license: "License".into(),
            credit: String::new(),
            declared_use: "own_or_licensed".into(),
            media_path: "/medias/00000001/01_sources/images/image.png".into(),
            media_sha256: "a".repeat(64),
            media_duration_us: 0,
            media_width: 8,
            media_height: 8,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        };
        let placement = import_placement(
            &PlacementInput {
                placement_id: uuid::Uuid::new_v4().to_string(),
                candidate_id: candidate.candidate_id.clone(),
                passage_ids: vec![first_id, second_id],
                start_us: 0,
                end_us: 3_000_000,
                source_in_us: 0,
                auto_approve: true,
            },
            Some(&candidate),
            &document,
            true,
        );

        assert!(placement.timing_needs_review);
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
    }

    #[test]
    fn transfer_all_dry_run_then_confirm_inserts_three_verified_images_at_requested_times() {
        let mut fixture = transfer_fixture();
        let store = fixture.store.as_mut().unwrap();

        let dry_run =
            transfer_all_with_store(store, &fixture_transfer_options(&fixture.project_id, false))
                .unwrap();
        assert_eq!(dry_run["dry_run"], true);
        assert_eq!(dry_run["mutation_performed"], false);
        assert_eq!(dry_run["summary"]["planned"], 3);
        assert_eq!(dry_run["summary"]["eligible"], 3);
        assert_eq!(
            dry_run["composition_revision_before"],
            dry_run["composition_revision_after"]
        );
        assert_eq!(
            store.list_compositions(&fixture.project_id).unwrap()[0]
                .image_clips
                .len(),
            0
        );
        let dry_run_receipts = store
            .list_script_visual_transfer_receipts(
                &fixture.project_id,
                &store
                    .load_script_visual_document(&fixture.project_id)
                    .unwrap()
                    .unwrap()
                    .document_id,
            )
            .unwrap();
        assert!(dry_run_receipts.is_empty());

        let confirmed =
            transfer_all_with_store(store, &fixture_transfer_options(&fixture.project_id, true))
                .unwrap();
        assert_eq!(confirmed["dry_run"], false);
        assert_eq!(
            confirmed["mutation_performed"], true,
            "réponse transfer-all : {confirmed}"
        );
        assert_eq!(confirmed["summary"]["transferred"], 3);
        assert_eq!(confirmed["summary"]["failed"], 0);
        assert_eq!(confirmed["transferred_count"], 3);
        assert_eq!(confirmed["failed_count"], 0);
        assert_eq!(confirmed["operation_ids"].as_array().unwrap().len(), 3);
        assert_eq!(
            confirmed["composition_revision_after"].as_u64(),
            confirmed["composition_revision_before"]
                .as_u64()
                .map(|revision| revision + 3)
        );
        assert_eq!(
            confirmed["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|item| item["receipt"].is_object())
                .count(),
            3
        );

        let composition = store
            .list_compositions(&fixture.project_id)
            .unwrap()
            .into_iter()
            .find(|composition| composition.composition_id == fixture.composition_id)
            .unwrap();
        let mut timecodes = composition
            .image_clips
            .iter()
            .map(|clip| (clip.start_us, clip.duration_us, clip.track_id.as_str()))
            .collect::<Vec<_>>();
        timecodes.sort_by_key(|clip| clip.0);
        assert_eq!(
            timecodes,
            vec![
                (0, 1_000_000, "track-1"),
                (2_000_000, 1_000_000, "track-1"),
                (4_000_000, 1_000_000, "track-1"),
            ]
        );
        let final_receipts = store
            .list_script_visual_transfer_receipts(
                &fixture.project_id,
                &store
                    .load_script_visual_document(&fixture.project_id)
                    .unwrap()
                    .unwrap()
                    .document_id,
            )
            .unwrap();
        assert_eq!(final_receipts.len(), 3);
    }

    #[test]
    fn passages_must_match_canonical_script_character_offsets() {
        let passage = PassageInput {
            passage_id: uuid::Uuid::new_v4().to_string(),
            start_char: 0,
            end_char: 4,
            text: "autre".into(),
            meaning: String::new(),
            intent: String::new(),
            contract: Default::default(),
            word_cues: vec![],
            act_id: String::new(),
            act_label: String::new(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::Unspecified,
            recommended_skill: String::new(),
            visual_brief: String::new(),
            start_us: None,
            end_us: None,
        };
        assert!(import_passage(&passage, "mot juste").is_err());
    }

    #[test]
    fn word_timing_is_preserved_and_kept_under_review() {
        let passage = PassageInput {
            passage_id: uuid::Uuid::new_v4().to_string(),
            start_char: 0,
            end_char: 7,
            text: "Bonjour".into(),
            meaning: "salutation".into(),
            intent: "ouvrir".into(),
            act_id: String::new(),
            act_label: String::new(),
            visual_role: VisualBeatRole::Unspecified,
            target_medium: VisualTargetMedium::Unspecified,
            recommended_skill: String::new(),
            visual_brief: String::new(),
            contract: Default::default(),
            word_cues: vec![WordCueInput {
                start_char: 0,
                end_char: 7,
                text: "Bonjour".into(),
                start_us: Some(100),
                end_us: Some(900),
                key: true,
            }],
            start_us: Some(0),
            end_us: Some(1_000),
        };
        let imported = import_passage(&passage, "Bonjour tout le monde").unwrap();
        assert_eq!(imported.word_cues[0].start_us, Some(100));
        assert_eq!(imported.word_cues[0].end_us, Some(900));
        assert_eq!(imported.timing_basis, Some(VisualTimingBasis::Estimated));
        assert!(imported.timing_needs_review);

        let mut unbounded = passage;
        unbounded.start_us = None;
        unbounded.end_us = None;
        assert!(import_passage(&unbounded, "Bonjour tout le monde").is_err());
    }

    #[test]
    fn request_rejects_agent_supplied_provenance() {
        let request = json!({
            "schema_version": 1,
            "project_id": "project-1",
            "expected_revision": 1,
            "request_id": uuid::Uuid::new_v4().to_string(),
            "candidates": [{
                "candidate_id": uuid::Uuid::new_v4().to_string(),
                "kind": "reference",
                "title": "Proposition",
                "rationale": "Raison éditoriale",
                "recommendation_role": "recommended",
                "source_url": "https://commons.wikimedia.org/wiki/File:Example.jpg",
                "origin": "user_submitted"
            }]
        });
        assert!(serde_json::from_value::<ImportRequest>(request).is_err());
    }

    #[test]
    fn local_media_must_remain_inside_the_media_hub_and_match_its_hash() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-media-{}",
            uuid::Uuid::new_v4()
        ));
        let project_folder = root.join("medias").join("00000016");
        std::fs::create_dir_all(project_folder.join("01_sources").join("images")).unwrap();
        let in_project = project_folder
            .join("01_sources")
            .join("images")
            .join("recommendation.png");
        let image = image::RgbaImage::from_pixel(7, 5, image::Rgba([12, 34, 56, 255]));
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        std::fs::write(&in_project, encoded.into_inner()).unwrap();
        let canonical_project = project_folder.canonicalize().unwrap();
        let mut candidate = import_candidate(&CandidateInput {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Image,
            title: "Image recommandée".into(),
            description: String::new(),
            rationale: Some("Convient au passage.".into()),
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            declared_use: String::new(),
            credit: String::new(),
            media_path: in_project.to_string_lossy().into_owned(),
            media_sha256: hash_file(&in_project).unwrap(),
            media_duration_us: 0,
            media_width: 64,
            media_height: 64,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        })
        .unwrap();
        validate_local_media(&mut candidate, Some(&canonical_project)).unwrap();
        assert!(Path::new(&candidate.media_path).is_absolute());
        assert_eq!((candidate.media_width, candidate.media_height), (7, 5));

        let outside = root.join("outside.png");
        std::fs::write(&outside, b"synthetic image bytes").unwrap();
        let mut candidate = import_candidate(&CandidateInput {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Image,
            title: "Image hors projet".into(),
            description: String::new(),
            rationale: Some("Ne doit pas être ouverte.".into()),
            recommendation_role: ScriptVisualRecommendationRole::Alternative,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            declared_use: String::new(),
            credit: String::new(),
            media_path: outside.to_string_lossy().into_owned(),
            media_sha256: hash_file(&outside).unwrap(),
            media_duration_us: 0,
            media_width: 64,
            media_height: 64,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        })
        .unwrap();
        assert!(validate_local_media(&mut candidate, Some(&canonical_project)).is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn agent_video_metadata_is_replaced_with_inspected_source_metadata() {
        let mut candidate = ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Video,
            title: "Vidéo recommandée".into(),
            description: String::new(),
            rationale: Some("Mouvement adapté au passage.".into()),
            origin: ScriptVisualOrigin::Agent,
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            declared_use: String::new(),
            media_path: "C:/project/video.mp4".into(),
            media_sha256: "a".repeat(64),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
            source_skill: String::new(),
            perceptual_hash: String::new(),
            ai_generated: false,
            is_working_card: false,
            linked_clip_id: None,
        };
        apply_inspected_media_metadata(
            &mut candidate,
            CompositionAssetMediaMetadata {
                duration_us: 2_500_000,
                width: 1_080,
                height: 1_920,
                fps_num: 30_000,
                fps_den: 1_001,
            },
        );

        assert_eq!(candidate.media_duration_us, 2_500_000);
        assert_eq!(
            (candidate.media_width, candidate.media_height),
            (1_080, 1_920)
        );
        assert_eq!(
            (candidate.media_fps_num, candidate.media_fps_den),
            (30_000, 1_001)
        );
    }

    #[test]
    fn import_request_supports_composition_id_and_new_chronology() {
        let with_new: ImportRequest = serde_json::from_str(
            r#"{
                "schema_version": 1,
                "project_id": "p1",
                "composition_id": null,
                "new_chronology": true,
                "expected_revision": 0,
                "request_id": "req-1",
                "candidates": []
            }"#,
        )
        .unwrap();
        assert!(with_new.new_chronology);
        assert!(with_new.composition_id.is_none());

        let with_target: ImportRequest = serde_json::from_str(
            r#"{
                "schema_version": 1,
                "project_id": "p1",
                "composition_id": "comp-2",
                "expected_revision": 0,
                "request_id": "req-2",
                "candidates": []
            }"#,
        )
        .unwrap();
        assert!(!with_target.new_chronology);
        assert_eq!(with_target.composition_id.as_deref(), Some("comp-2"));
    }
}
