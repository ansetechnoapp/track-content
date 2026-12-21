//! Partitions créatives : soumission du nombre demandé, lecture, sélection,
//! application ou retrait de l'ensemble actif d'une composition.

use super::{
    MAX_REQUEST_BYTES, PreviewStartPollAction, preview_report_matches_request,
    preview_start_poll_action, read_json,
};
use crate::agent_cli::print_json;
use crate::agent_runtime::store::Store;
use crate::agent_runtime::{contract, store::now_ms};
use crate::editing_studio::{
    Composition, CreativeProposal, MAX_PROPOSALS_PER_SET, MIN_PROPOSALS_PER_SET,
    PROPOSALS_SCHEMA_VERSION, ProposalPreview, ProposalPreviewStatus, ProposalSet,
    ProposalSetStatus, StudioStore, preview_window_for_passage,
};
use serde::Deserialize;
use serde_json::json;
use std::time::{Duration, Instant};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProposeRequest {
    schema_version: u32,
    set_id: String,
    project_id: String,
    composition_id: String,
    expected_revision: u64,
    passage_id: String,
    proposals: Vec<CreativeProposal>,
}

pub const COMMANDS: &[&str] = &[
    "editing-studio text-audio propose <request.json>",
    "editing-studio text-audio proposal show <set-id>",
    "editing-studio text-audio apply-proposal <set-id> <proposal-id>",
    "editing-studio text-audio retain-proposal <set-id> <proposal-id>",
    "editing-studio text-audio discard-proposal <set-id>",
];

enum PreviewStartWaitError {
    Rejected(String),
    Indeterminate(String),
}

pub fn catalogue() -> Result<serde_json::Value, String> {
    let creative_catalog = crate::editing_studio::creative_catalog()?;
    let creative_catalog = serde_json::to_value(creative_catalog)
        .map_err(|error| format!("Impossible de sérialiser le catalogue créatif : {error}"))?;
    Ok(json!({
        "catalogue_version": 1,
        "proposals_schema_version": PROPOSALS_SCHEMA_VERSION,
        "creative_catalog": creative_catalog,
        "commands": COMMANDS,
        "proposal_fields": ["proposal_id", "label", "engine", "intention", "explanation", "base_revision", "operations"],
        "proposal_count": {
            "minimum": MIN_PROPOSALS_PER_SET,
            "maximum": MAX_PROPOSALS_PER_SET,
            "determined_by": "request.proposals.length",
        },
        "operation_catalogue": [
            {"action":"add_text_clip","parameters":{"clip":"TextClip","treatment":"TextTreatment optional"},"effect":"Crée un clip texte (et son traitement) sur une piste existante."},
            {"action":"update_text_clip","parameters":{"clip":"TextClip"},"effect":"Met à jour un clip texte existant."},
            {"action":"remove_text_clip","parameters":{"clip_id":"stable ID"},"effect":"Retire le clip, ses traitements, décorations, animations et éléments ancrés; signale les passages liés."},
            {"action":"add_motion_element","parameters":{"element":"MotionElement"},"effect":"Ajoute un cadre, badge, checklist, accent graphique ou texte 3D ancré."},
            {"action":"update_motion_element","parameters":{"element":"MotionElement"},"effect":"Met à jour un élément de motion design existant."},
            {"action":"remove_motion_element","parameters":{"element_id":"stable ID"},"effect":"Retire un élément de motion design."},
            {"action":"text_audio_edit","parameters":{"edit":"TextAudioEdit"},"effect":"Opération texte & audio typée du catalogue existant (script, passages, traitements, animations, audio)."}
        ],
        "engines": {
            "pixi_webcodecs": crate::editing_studio::engine_capabilities(crate::editing_studio::CompositionRenderEngine::PixiWebcodecs),
            "hyperframes": crate::editing_studio::engine_capabilities(crate::editing_studio::CompositionRenderEngine::Hyperframes)
        },
        "previews": {
            "resolution": {"policy":"max_short_side","max_short_side_px":540},
            "window_us": 8_000_000,
            "window":"huit secondes centrées sur le passage choisi, bornées à la composition",
            "execution":"série, jamais simultané; un seul rendu de Studio à la fois",
            "output":"editing-studio/<projet>/compositions/<id>/previews/<run-id>, jamais la bibliothèque Rendus",
            "unavailable_for_motion_elements": false,
            "unavailable_engines": []
        },
        "rules": [
            "Un seul lot actif par composition; un nouveau propose remplace le lot précédent et nettoie ses prévisualisations.",
            "base_revision de chaque proposition doit égaler la révision courante; une composition modifiée rend le lot périmé.",
            "L'application re-vérifie la révision, rejoue toutes les opérations sur un clone puis enregistre en une mutation atomique.",
            "retain-proposal conserve la partition choisie et retire les autres; apply-proposal applique la partition choisie et retire aussi ses alternatives.",
            "discard-proposal retire toutes les partitions actives; les fichiers d’aperçu sont nettoyés après vérification du reçu de rendu.",
            "Ne jamais marquer la revue comme acceptée par l'utilisateur; l'approbation reste humaine dans le Studio."
        ]
    }))
}

pub fn capabilities() -> Result<serde_json::Value, String> {
    Ok(json!({
        "proposals_schema_version": PROPOSALS_SCHEMA_VERSION,
        "proposal_count": {
            "minimum": MIN_PROPOSALS_PER_SET,
            "maximum": MAX_PROPOSALS_PER_SET,
            "determined_by": "request.proposals.length",
        },
        "single_active_set": true,
        "preview_window_us": 8_000_000,
        "proposal_operations": ["add_text_clip", "update_text_clip", "remove_text_clip", "add_motion_element", "update_motion_element", "remove_motion_element", "text_audio_edit"],
        "commands": COMMANDS,
        "catalogue": catalogue()?,
    }))
}

pub fn propose(request_path: &str) -> Result<(), String> {
    let request: ProposeRequest = read_json(request_path, MAX_REQUEST_BYTES)?;
    if request.schema_version != PROPOSALS_SCHEMA_VERSION {
        return Err(format!(
            "schema_version doit être {PROPOSALS_SCHEMA_VERSION}."
        ));
    }
    contract::validate_id(&request.set_id, "set_id")?;
    contract::validate_id(&request.project_id, "project_id")?;
    contract::validate_id(&request.composition_id, "composition_id")?;
    if !(MIN_PROPOSALS_PER_SET..=MAX_PROPOSALS_PER_SET).contains(&request.proposals.len()) {
        return Err(format!(
            "proposals doit contenir de {MIN_PROPOSALS_PER_SET} à {MAX_PROPOSALS_PER_SET} partitions comparables, selon la demande."
        ));
    }
    for proposal in &request.proposals {
        contract::validate_id(&proposal.proposal_id, "proposal_id")?;
    }
    let mut store = StudioStore::open()?;
    store.retry_deferred_preview_cleanups_pub()?;
    let composition = find_composition(&store, &request.project_id, &request.composition_id)?;
    if composition.revision != request.expected_revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge la composition avant de proposer.",
            request.expected_revision, composition.revision
        ));
    }
    let passage = composition
        .text_audio
        .passages
        .iter()
        .find(|passage| passage.passage_id == request.passage_id)
        .ok_or("Le passage choisi pour la prévisualisation est introuvable.")?;
    let (start_us, end_us) =
        preview_window_for_passage(&composition, passage.start_us, passage.end_us);
    let set = ProposalSet {
        schema_version: PROPOSALS_SCHEMA_VERSION,
        set_id: request.set_id.clone(),
        project_id: request.project_id.clone(),
        composition_id: request.composition_id.clone(),
        created_at_ms: now_ms(),
        proposals: request.proposals,
        status: ProposalSetStatus::Active,
    };
    // Valide chaque proposition contre la composition courante (révision,
    // rejeu sur clone) puis remplace l'éventuel lot précédent.
    store.register_proposal_set(&set)?;

    let mut preview_results = Vec::new();
    for proposal in &set.proposals {
        let preview =
            render_proposal_preview(&mut store, &set, proposal, &composition, start_us, end_us)?;
        preview_results.push(json!({
            "proposal_id": proposal.proposal_id,
            "preview": preview,
        }));
    }
    let final_set = store
        .load_proposal_set(&set.set_id)?
        .unwrap_or_else(|| set.clone());
    print_json(&json!({
        "schema_version": PROPOSALS_SCHEMA_VERSION,
        "project_id": request.project_id,
        "composition_id": request.composition_id,
        "revision": composition.revision,
        "set_id": set.set_id,
        "partition_count": final_set.proposals.len(),
        "preview_window": {"start_us": start_us, "end_us": end_us},
        "proposals": final_set.proposals,
        "preview_results": preview_results,
        "next_steps": ["editing-studio text-audio proposal show", "retain-proposal <set-id> <proposal-id> pour garder un seul choix", "apply-proposal <set-id> <proposal-id> après validation humaine dans le Studio"],
    }))
}

pub fn show(set_id: &str) -> Result<(), String> {
    contract::validate_id(set_id, "set-id")?;
    let mut store = StudioStore::open()?;
    store.retry_deferred_preview_cleanups_pub()?;
    let Some(set) = store.load_proposal_set(set_id)? else {
        return Err(format!("Aucun lot de propositions « {set_id} »."));
    };
    let current = store
        .list_compositions(&set.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == set.composition_id);
    let current_revision = current.as_ref().map(|composition| composition.revision);
    let proposals = set
        .proposals
        .iter()
        .map(|proposal| {
            json!({
                "proposal_id": proposal.proposal_id,
                "label": proposal.label,
                "engine": proposal.engine,
                "intention": proposal.intention,
                "explanation": proposal.explanation,
                "base_revision": proposal.base_revision,
                "stale": current_revision.is_none_or(|revision| revision != proposal.base_revision),
                "previews": proposal.previews,
                "operation_count": proposal.operations.len(),
            })
        })
        .collect::<Vec<_>>();
    print_json(&json!({
        "schema_version": PROPOSALS_SCHEMA_VERSION,
        "set": set,
        "current_revision": current_revision,
        "composition_exists": current.is_some(),
        "proposals": proposals,
    }))
}

pub fn apply(set_id: &str, proposal_id: &str) -> Result<(), String> {
    contract::validate_id(set_id, "set-id")?;
    contract::validate_id(proposal_id, "proposal-id")?;
    let mut store = StudioStore::open()?;
    store.retry_deferred_preview_cleanups_pub()?;
    let applied = store.apply_proposal(set_id, proposal_id)?;
    print_json(&json!({
        "schema_version": PROPOSALS_SCHEMA_VERSION,
        "project_id": applied.composition.project_id,
        "composition_id": applied.composition.composition_id,
        "applied_proposal_id": applied.proposal_id,
        "previous_revision": applied.set.proposal(proposal_id).map(|proposal| proposal.base_revision),
        "saved_revision": applied.saved_revision,
        "set_status": applied.set.status,
        "composition": applied.composition,
    }))
}

pub fn retain(set_id: &str, proposal_id: &str) -> Result<(), String> {
    contract::validate_id(set_id, "set-id")?;
    contract::validate_id(proposal_id, "proposal-id")?;
    let mut store = StudioStore::open()?;
    store.retry_deferred_preview_cleanups_pub()?;
    let previous_count = store
        .load_proposal_set(set_id)?
        .ok_or_else(|| format!("Aucun lot de propositions « {set_id} »."))?
        .proposals
        .len();
    let retained = store.retain_proposal(set_id, proposal_id)?;
    print_json(&json!({
        "schema_version": PROPOSALS_SCHEMA_VERSION,
        "set_id": retained.set_id,
        "retained_proposal_id": proposal_id,
        "retained_partition_count": retained.proposals.len(),
        "discarded_partition_count": previous_count.saturating_sub(retained.proposals.len()),
        "set_status": retained.status,
        "cleanup": "preview files are removed only after a matching terminal render receipt is verified",
    }))
}

pub fn discard(set_id: &str) -> Result<(), String> {
    contract::validate_id(set_id, "set-id")?;
    let mut store = StudioStore::open()?;
    store.retry_deferred_preview_cleanups_pub()?;
    let discarded = store.discard_proposal_set(set_id)?;
    print_json(&json!({
        "schema_version": PROPOSALS_SCHEMA_VERSION,
        "discarded_set_id": discarded.set_id,
        "status": "discarded",
    }))
}

/// Rend la prévisualisation d'une variante via le Desktop, en série, puis
/// enregistre le résultat dans le manifeste du lot.
fn render_proposal_preview(
    store: &mut StudioStore,
    set: &ProposalSet,
    proposal: &CreativeProposal,
    composition: &Composition,
    start_us: i64,
    end_us: i64,
) -> Result<ProposalPreview, String> {
    let mut desktop = match Store::open() {
        Ok(desktop) => desktop,
        Err(error) => {
            return record_failed_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                format!("Desktop indisponible : {error}"),
            );
        }
    };
    let status = match desktop.status() {
        Ok(status) => status,
        Err(error) => {
            return record_failed_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                format!("État du Desktop illisible : {error}"),
            );
        }
    };
    let session = status["sessions"]
        .as_array()
        .and_then(|sessions| {
            sessions
                .iter()
                .find(|session| session["state"]["studio"]["project_id"] == set.project_id)
        })
        .ok_or("Aucune session Desktop n’a ce projet ouvert.")
        .and_then(|session| {
            session["session_id"]
                .as_str()
                .map(str::to_owned)
                .ok_or("La session Desktop n’a pas d’identifiant valide.")
        });
    let session_id = match session {
        Ok(session_id) => session_id,
        Err(error) => {
            return record_failed_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                error.to_string(),
            );
        }
    };
    let desktop_request = contract::Request {
        schema_version: 1,
        request_id: uuid::Uuid::new_v4().to_string(),
        session_id: session_id.clone(),
        agent_id: "editing-studio-creative-proposals".into(),
        expected_project_id: Some(set.project_id.clone()),
        timeout_ms: 60_000,
        command: contract::Command::StudioProposalPreview {
            project_id: set.project_id.clone(),
            composition_id: set.composition_id.clone(),
            set_id: set.set_id.clone(),
            proposal_id: proposal.proposal_id.clone(),
            expected_revision: composition.revision,
            start_us,
            end_us,
            frame_times_us: Vec::new(),
        },
    };
    if let Err(error) = desktop.enqueue(&desktop_request) {
        return record_failed_proposal_preview(
            store,
            set,
            proposal,
            start_us,
            end_us,
            format!("Le Desktop a refusé le preview : {error}"),
        );
    }
    let started = Instant::now();
    let mut cancel_attempted = false;
    let start_result = loop {
        match desktop.result(&desktop_request.request_id) {
            Ok(result) => {
                match preview_start_poll_action(
                    &result,
                    started.elapsed(),
                    cancel_attempted,
                    Duration::from_millis(desktop_request.timeout_ms.max(0) as u64),
                ) {
                    PreviewStartPollAction::Completed => break Ok(result),
                    PreviewStartPollAction::Rejected => {
                        break Err(PreviewStartWaitError::Rejected(
                            result["result"]["error"]
                                .as_str()
                                .unwrap_or("Le Desktop a refusé la demande de preview.")
                                .to_owned(),
                        ));
                    }
                    PreviewStartPollAction::CancelOnce => {
                        cancel_attempted = true;
                        if let Ok(cancelled) = desktop.cancel(&desktop_request.request_id)
                            && matches!(cancelled["status"].as_str(), Some("cancelled" | "failed"))
                        {
                            break Err(PreviewStartWaitError::Rejected(
                                cancelled["result"]["error"]
                                    .as_str()
                                    .unwrap_or(
                                        "La demande de preview a été annulée avant son démarrage.",
                                    )
                                    .to_owned(),
                            ));
                        }
                    }
                    PreviewStartPollAction::Wait => {}
                    PreviewStartPollAction::Indeterminate => {
                        break Err(PreviewStartWaitError::Indeterminate(
                            "Le reçu Desktop reste indéterminé; aucun échec de preview n’a été enregistré.".into(),
                        ));
                    }
                }
            }
            Err(error) => {
                if started.elapsed()
                    >= Duration::from_millis(desktop_request.timeout_ms.max(0) as u64)
                        .saturating_add(Duration::from_secs(10))
                {
                    break Err(PreviewStartWaitError::Indeterminate(format!(
                        "Le reçu Desktop est inaccessible après la demande; son effet reste indéterminé et aucun échec de preview n’a été enregistré : {error}"
                    )));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    let start_value = match start_result {
        Ok(result) => result["result"]["value"].clone(),
        Err(PreviewStartWaitError::Rejected(error)) => {
            return record_failed_proposal_preview(store, set, proposal, start_us, end_us, error);
        }
        Err(PreviewStartWaitError::Indeterminate(error)) => return Err(error),
    };
    match start_value["disposition"].as_str() {
        Some("preview_unavailable_engine") => {
            return persist_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                ProposalPreviewStatus::EngineUnavailable,
                uuid::Uuid::new_v4().to_string(),
                start_value["error"].as_str().map(str::to_owned),
            );
        }
        Some("preview_started") => {}
        _ => {
            return record_failed_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                "Le Desktop n’a pas confirmé le démarrage du preview ciblé.".into(),
            );
        }
    }
    let Some(run_id) = start_value["run_id"].as_str().map(str::to_owned) else {
        return record_failed_proposal_preview(
            store,
            set,
            proposal,
            start_us,
            end_us,
            "Le Desktop n’a pas renvoyé l’identifiant du preview.".into(),
        );
    };
    if contract::validate_id(&run_id, "run_id").is_err()
        || run_id == "."
        || run_id == ".."
        || !run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
    {
        return record_failed_proposal_preview(
            store,
            set,
            proposal,
            start_us,
            end_us,
            "L’identifiant du preview est invalide.".into(),
        );
    }
    let preview_dir = crate::desktop_data::root()
        .ok()
        .map(|root| {
            root.join("editing-studio")
                .join(&set.project_id)
                .join("compositions")
                .join(&set.composition_id)
                .join("previews")
                .join(&run_id)
        })
        .ok_or("Le dossier de données du Desktop est indisponible.");
    let report_path = match preview_dir {
        Ok(path) => path.join("report.json"),
        Err(error) => {
            return persist_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                ProposalPreviewStatus::Failed,
                run_id,
                Some(error.into()),
            );
        }
    };
    let started = Instant::now();
    let report = loop {
        if let Ok(metadata) = std::fs::metadata(&report_path) {
            if metadata.len() > 2 * MAX_REQUEST_BYTES {
                break Err("Le rapport du preview dépasse 256 Kio.".into());
            }
            match std::fs::read(&report_path) {
                Ok(bytes) => match serde_json::from_slice::<serde_json::Value>(&bytes) {
                    Ok(report) => break Ok(report),
                    Err(error) => {
                        break Err(format!("Rapport du preview illisible : {error}"));
                    }
                },
                Err(error) => break Err(error.to_string()),
            }
        }
        if started.elapsed() >= Duration::from_secs(15 * 60) {
            store
                .defer_preview_cleanup_pub(&set.project_id, &set.composition_id, &run_id)
                .map_err(|error| {
                    format!(
                        "Le preview {run_id} a dépassé le délai; son dossier est conservé, mais le nettoyage différé n’a pas pu être suivi : {error}"
                    )
                })?;
            break Err("Le preview n’a pas terminé dans le délai de 15 minutes.".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let report = match report {
        Ok(report) => report,
        Err(error) => {
            return persist_proposal_preview(
                store,
                set,
                proposal,
                start_us,
                end_us,
                ProposalPreviewStatus::Failed,
                run_id,
                Some(error),
            );
        }
    };
    if report["status"] != "completed" {
        return persist_proposal_preview(
            store,
            set,
            proposal,
            start_us,
            end_us,
            ProposalPreviewStatus::Failed,
            run_id,
            Some(
                report["error"]
                    .as_str()
                    .unwrap_or("Le rendu du preview a échoué ou a été annulé.")
                    .to_owned(),
            ),
        );
    }
    if !preview_report_matches_request(
        &report,
        &run_id,
        &set.project_id,
        &set.composition_id,
        composition.revision,
        start_us,
        end_us,
    ) {
        return persist_proposal_preview(
            store,
            set,
            proposal,
            start_us,
            end_us,
            ProposalPreviewStatus::Failed,
            run_id,
            Some(
                "Le résultat du preview appartient à un autre run, projet, montage, révision ou plage."
                    .into(),
            ),
        );
    }
    persist_proposal_preview(
        store,
        set,
        proposal,
        start_us,
        end_us,
        ProposalPreviewStatus::Completed,
        run_id,
        None,
    )
}

fn record_failed_proposal_preview(
    store: &mut StudioStore,
    set: &ProposalSet,
    proposal: &CreativeProposal,
    start_us: i64,
    end_us: i64,
    error: String,
) -> Result<ProposalPreview, String> {
    persist_proposal_preview(
        store,
        set,
        proposal,
        start_us,
        end_us,
        ProposalPreviewStatus::Failed,
        uuid::Uuid::new_v4().to_string(),
        Some(error),
    )
}

#[allow(clippy::too_many_arguments)]
fn persist_proposal_preview(
    store: &mut StudioStore,
    set: &ProposalSet,
    proposal: &CreativeProposal,
    start_us: i64,
    end_us: i64,
    status: ProposalPreviewStatus,
    run_id: String,
    error: Option<String>,
) -> Result<ProposalPreview, String> {
    let preview = ProposalPreview {
        run_id,
        status,
        start_us,
        end_us,
        error,
    };
    store.record_proposal_preview_for_composition(
        &set.set_id,
        &set.project_id,
        &set.composition_id,
        &proposal.proposal_id,
        preview.clone(),
    )?;
    Ok(preview)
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

#[cfg(test)]
mod tests {
    use super::super::{
        PreviewStartPollAction, preview_report_matches_request, preview_start_poll_action,
    };
    use std::time::Duration;

    #[test]
    fn preview_report_must_match_the_requested_run_identity() {
        let mut report = serde_json::json!({
            "status": "completed",
            "runId": "run-current",
            "projectId": "project-a",
            "compositionId": "composition-a",
            "compositionRevision": 7,
            "requestedRange": {"startUs": 100, "endUs": 8_000_100},
        });
        assert!(preview_report_matches_request(
            &report,
            "run-current",
            "project-a",
            "composition-a",
            7,
            100,
            8_000_100,
        ));

        report["runId"] = serde_json::json!("run-stale");
        assert!(!preview_report_matches_request(
            &report,
            "run-current",
            "project-a",
            "composition-a",
            7,
            100,
            8_000_100,
        ));
    }

    #[test]
    fn running_preview_receipt_is_not_fabricated_as_failed_at_soft_timeout() {
        let running = serde_json::json!({
            "status": "running",
            "result_state": "running",
            "effect_verification_required": false,
        });
        assert_eq!(
            preview_start_poll_action(
                &running,
                Duration::from_secs(54),
                false,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::Wait,
        );
        assert_eq!(
            preview_start_poll_action(
                &running,
                Duration::from_secs(55),
                false,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::CancelOnce,
        );
        assert_eq!(
            preview_start_poll_action(
                &running,
                Duration::from_secs(56),
                true,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::Wait,
        );
        assert_eq!(
            preview_start_poll_action(
                &running,
                Duration::from_secs(70),
                true,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::Indeterminate,
        );
    }

    #[test]
    fn terminal_receipts_are_distinguished_from_indeterminate_effects() {
        assert_eq!(
            preview_start_poll_action(
                &serde_json::json!({"status":"completed"}),
                Duration::from_secs(1),
                false,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::Completed,
        );
        assert_eq!(
            preview_start_poll_action(
                &serde_json::json!({"status":"failed"}),
                Duration::from_secs(1),
                false,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::Rejected,
        );
        assert_eq!(
            preview_start_poll_action(
                &serde_json::json!({"status":"running","effect_verification_required":true}),
                Duration::from_secs(1),
                false,
                Duration::from_secs(60),
            ),
            PreviewStartPollAction::Indeterminate,
        );
    }
}
