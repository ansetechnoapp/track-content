use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::Path;

use super::{
    Composition, CompositionAssetKind, StudioStore,
    composition::{import_composition_asset_with_id_from_store, safe_path_component},
    media::hash_file,
    script_visuals::{
        ScriptVisualCandidate, ScriptVisualDocument, ScriptVisualPlacement,
        ScriptVisualPlacementReviewState, ScriptVisualVoiceReference, SOURCE_ROUNDING_US,
        VisualCandidateKind,
        VisualTimingBasis, is_sha256, now_ms, script_sha256,
    },
    script_visuals_store::{
        SCRIPT_VISUAL_TRANSFER_OPERATION_SCHEMA_VERSION,
        SCRIPT_VISUAL_TRANSFER_RECEIPT_SCHEMA_VERSION, ScriptVisualTransferOperation,
        ScriptVisualTransferOperationStatus, ScriptVisualTransferProvenance,
        ScriptVisualTransferReceipt, hydrate_operation, record_transfer_receipt,
        unregister_local_transfer_worker,
    },
};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualTransferRequest {
    pub project_id: String,
    pub document_id: String,
    pub document_revision: u64,
    pub placement_id: String,
    pub candidate_id: String,
    pub source_sha256: String,
    pub placement_start_us: i64,
    pub placement_end_us: i64,
    pub source_in_us: i64,
    #[serde(default)]
    pub target_start_us: i64,
    #[serde(default)]
    pub target_end_us: i64,
    #[serde(default)]
    pub target_source_in_us: i64,
    pub timing_basis: super::VisualTimingBasis,
    pub composition_id: String,
    pub composition_revision: u64,
    pub track_id: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct ScriptVisualTransferReconciliation {
    pub operation: ScriptVisualTransferOperation,
    /// Explains when reconciliation completed safely but left a file in place.
    pub message: Option<String>,
}

pub fn snap_script_visual_time_to_frame(timestamp_us: i64, fps_num: u32, fps_den: u32) -> i64 {
    snap_time_to_frame_checked(timestamp_us, fps_num, fps_den).unwrap_or(i64::MAX)
}

fn snap_time_to_frame_checked(
    timestamp_us: i64,
    fps_num: u32,
    fps_den: u32,
) -> Result<i64, String> {
    if timestamp_us < 0 || fps_num == 0 || fps_den == 0 {
        return Err("Le temps ou la cadence d’images est invalide.".into());
    }
    let fps_num = i128::from(fps_num);
    let frame_duration_den = i128::from(fps_den)
        .checked_mul(1_000_000)
        .ok_or("La cadence média dépasse la précision prise en charge.")?;
    let scaled_time = i128::from(timestamp_us)
        .checked_mul(fps_num)
        .ok_or("Le temps dépasse la précision prise en charge.")?;
    let frames = round_div_nonnegative(scaled_time, frame_duration_den)?;
    let snapped = frames
        .checked_mul(frame_duration_den)
        .ok_or("Le temps arrondi dépasse la précision prise en charge.")?;
    i64::try_from(round_div_nonnegative(snapped, fps_num)?)
        .map_err(|_| "Le temps arrondi dépasse la durée prise en charge.".into())
}

fn round_div_nonnegative(numerator: i128, denominator: i128) -> Result<i128, String> {
    if numerator < 0 || denominator <= 0 {
        return Err("Le temps ou la cadence d’images est invalide.".into());
    }
    numerator
        .checked_add(denominator / 2)
        .map(|value| value / denominator)
        .ok_or_else(|| "Le calcul de l’arrondi dépasse la précision prise en charge.".into())
}

#[derive(Serialize)]
struct TransferIntentFingerprint<'a> {
    request: &'a ScriptVisualTransferRequest,
    candidate: &'a ScriptVisualCandidate,
    applied_start_us: i64,
    applied_end_us: i64,
    applied_source_in_us: i64,
}

fn transfer_request_sha256(
    request: &ScriptVisualTransferRequest,
    candidate: &ScriptVisualCandidate,
    applied_start_us: i64,
    applied_end_us: i64,
    applied_source_in_us: i64,
) -> Result<String, String> {
    let bytes = serde_json::to_vec(&TransferIntentFingerprint {
        request,
        candidate,
        applied_start_us,
        applied_end_us,
        applied_source_in_us,
    })
    .map_err(|error| format!("Impossible de figer l’intention du transfert : {error}"))?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

fn receipt_matches_operation(
    receipt: &ScriptVisualTransferReceipt,
    operation: &ScriptVisualTransferOperation,
) -> bool {
    receipt.operation_id == operation.operation_id
        && receipt.request_sha256 == operation.request_sha256
        && receipt.request_snapshot.as_ref() == Some(&operation.request)
        && receipt.provenance == operation.provenance
        && receipt.asset_id == operation.reserved_asset_id
        && receipt.clip_id == operation.reserved_clip_id
        && receipt.placement_start_us == operation.applied_start_us
        && receipt.placement_end_us == operation.applied_end_us
        && receipt.source_in_us == operation.applied_source_in_us
}

pub fn transfer_script_visual_placement(
    request: &ScriptVisualTransferRequest,
) -> Result<ScriptVisualTransferReceipt, String> {
    transfer_script_visual_placement_with_operation_id(request, None)
}

pub fn transfer_script_visual_placement_with_operation_id(
    request: &ScriptVisualTransferRequest,
    requested_operation_id: Option<&str>,
) -> Result<ScriptVisualTransferReceipt, String> {
    let mut store = StudioStore::open()?;
    transfer_script_visual_placement_with_store(&mut store, request, requested_operation_id)
}

/// Read-only validation shared by the CLI dry-run and the mutating transfer.
/// The mutating path repeats these checks and verifies the snapshots again in
/// its SQLite transaction to close the race between preview and commit.
pub fn validate_script_visual_transfer_request(
    store: &StudioStore,
    request: &ScriptVisualTransferRequest,
) -> Result<(), String> {
    if uuid::Uuid::parse_str(&request.document_id).is_err()
        || uuid::Uuid::parse_str(&request.placement_id).is_err()
        || uuid::Uuid::parse_str(&request.candidate_id).is_err()
        || uuid::Uuid::parse_str(&request.composition_id).is_err()
    {
        return Err(
            "Le transfert référence un document, un placement ou un montage invalide.".into(),
        );
    }
    let project = store.active_project(&request.project_id)?;
    if project.archived {
        return Err("Un visuel ne peut pas être transféré dans un projet archivé.".into());
    }
    let document = store
        .load_script_visual_document_by_id(&request.project_id, &request.document_id)?
        .ok_or("Crée un document Visuels du script avant de transférer un visuel.")?;
    if document.document_id != request.document_id || document.revision != request.document_revision
    {
        return Err("Le document Visuels du script a changé depuis cette demande. Recharge-le avant le transfert.".into());
    }
    let placement = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == request.placement_id)
        .ok_or("Ce placement visuel n’existe plus dans le document.")?;
    if placement.candidate_id != request.candidate_id
        || placement.start_us != request.placement_start_us
        || placement.end_us != request.placement_end_us
        || placement.source_in_us != request.source_in_us
    {
        return Err(
            "Le placement a changé depuis la demande de transfert. Recharge-le avant de continuer."
                .into(),
        );
    }
    ensure_visual_placement_approved(placement)?;
    let candidate = document
        .candidate(&placement.candidate_id)
        .ok_or("Le candidat lié au placement n’existe plus.")?;
    if candidate.is_working_card {
        return Err(
            "WORKING_CARD_BLOCKED: ce candidat est une carte de travail provisoire et ne peut pas être transféré sur la timeline."
                .into(),
        );
    }
    super::storyboard::transfer_guard::enforce_storyboard_transfer_guards_at(
        store.database_path(),
        &request.project_id,
        &request.composition_id,
        &document,
        placement,
        None,
    )?;
    if !candidate.kind.can_transfer() {
        return Err(
            "Seuls les fichiers image ou vidéo locaux compatibles peuvent être transférés.".into(),
        );
    }
    if !candidate.rights_declared() {
        return Err(
            "Déclare d’abord que tu disposes des droits ou de l’autorisation pour cet usage."
                .into(),
        );
    }
    if !candidate.media_is_fingerprintable()
        || !candidate
            .media_sha256
            .eq_ignore_ascii_case(&request.source_sha256)
    {
        return Err("Le chemin local ou l’empreinte du candidat ne correspond pas à la demande de transfert.".into());
    }
    let exact_timed_passages = document.placement_matches_timed_passages(placement);
    if placement.passage_ids.iter().any(|passage_id| {
        document.passage(passage_id).is_none_or(|passage| {
            passage.needs_review
                || (passage.timing_needs_review && !exact_timed_passages)
                || passage.decision != super::VisualDecision::Unresolved
        })
    }) {
        return Err("Un passage lié a changé ou porte déjà une décision. Mets-le à jour avant le transfert.".into());
    }
    if placement.timing_needs_review {
        return Err(
            "La plage du placement doit être vérifiée après le changement de voix repère.".into(),
        );
    }
    verify_voice_reference_for_placement(store, &document, placement)?;
    if document.is_source_read_only() {
        verify_source_snapshot(store, &document)?;
    }

    let composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or("Le montage de destination n’existe plus dans ce projet.")?;
    if composition.revision != request.composition_revision {
        return Err(
            "Le montage de destination a changé. Recharge-le avant de transférer le visuel.".into(),
        );
    }
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == request.track_id)
        .ok_or("La piste de destination n’existe plus dans ce montage.")?;
    if track.locked || !track.visible {
        return Err("Choisis une piste visible et déverrouillée pour recevoir ce visuel.".into());
    }
    if request.target_start_us < 0
        || request.target_end_us <= request.target_start_us
        || request.target_end_us > super::composition::MAX_COMPOSITION_DURATION_US
        || request.target_source_in_us < 0
    {
        return Err(
            "La plage demandée est nulle ou dépasse la durée maximale prise en charge.".into(),
        );
    }
    let target_fps =
        super::composition::composition_frame_rate(composition.fps_num, composition.fps_den);
    let applied_start_us =
        snap_time_to_frame_checked(request.target_start_us, target_fps.0, target_fps.1)?;
    let applied_end_us =
        snap_time_to_frame_checked(request.target_end_us, target_fps.0, target_fps.1)?;
    if applied_end_us <= applied_start_us
        || applied_end_us > super::composition::MAX_COMPOSITION_DURATION_US
    {
        return Err(
            "L’arrondi à la grille du montage produit une plage nulle ou hors durée.".into(),
        );
    }
    let duration_us = applied_end_us - applied_start_us;
    let applied_source_in_us = if candidate.kind == VisualCandidateKind::Video {
        if candidate.media_fps_num == 0 || candidate.media_fps_den == 0 {
            return Err(
                "La cadence de la vidéo source est absente; son entrée ne peut pas être calée."
                    .into(),
            );
        }
        snap_time_to_frame_checked(
            request.target_source_in_us,
            candidate.media_fps_num,
            candidate.media_fps_den,
        )?
    } else {
        0
    };
    if candidate.kind == VisualCandidateKind::Video
        && (candidate.media_duration_us <= 0
            || applied_source_in_us
                .checked_add(duration_us)
                .is_none_or(|end| end > candidate.media_duration_us + SOURCE_ROUNDING_US))
    {
        return Err("La plage source arrondie dépasse la durée de la vidéo.".into());
    }
    if candidate.kind == VisualCandidateKind::Video
        && composition.video_clips.iter().any(|clip| {
            clip.track_id == request.track_id
                && applied_start_us < clip.start_us.saturating_add(clip.duration_us)
                && clip.start_us < applied_end_us
        })
    {
        return Err("La piste vidéo choisie contient déjà un clip sur cette plage.".into());
    }
    let source_path = Path::new(&candidate.media_path)
        .canonicalize()
        .map_err(|error| format!("Le fichier candidat n’est plus accessible : {error}"))?;
    let source_hash = hash_file(&source_path)?;
    if !source_hash.eq_ignore_ascii_case(&candidate.media_sha256) {
        return Err("Le fichier candidat a changé depuis son repérage. Ajoute-le de nouveau pour actualiser son empreinte.".into());
    }
    Ok(())
}

pub fn transfer_script_visual_placement_with_store(
    store: &mut StudioStore,
    request: &ScriptVisualTransferRequest,
    requested_operation_id: Option<&str>,
) -> Result<ScriptVisualTransferReceipt, String> {
    if uuid::Uuid::parse_str(&request.document_id).is_err()
        || uuid::Uuid::parse_str(&request.placement_id).is_err()
        || uuid::Uuid::parse_str(&request.candidate_id).is_err()
        || uuid::Uuid::parse_str(&request.composition_id).is_err()
    {
        return Err(
            "Le transfert référence un document, un placement ou un montage invalide.".into(),
        );
    }
    if let Some(operation_id) = requested_operation_id {
        if uuid::Uuid::parse_str(operation_id).is_err() {
            return Err("L’identifiant d’opération du transfert est invalide.".into());
        }
        if let Some(receipt) =
            store.load_script_visual_transfer_receipt_by_operation_id(operation_id)?
        {
            let stored_operation = store.load_script_visual_transfer_operation(operation_id)?;
            if receipt.matches_request(request)
                && stored_operation
                    .as_ref()
                    .is_some_and(|operation| receipt_matches_operation(&receipt, operation))
            {
                return Ok(receipt);
            }
            return Err(
                "Cet identifiant d’opération possède déjà un reçu pour une intention différente."
                    .into(),
            );
        }
    }
    let project = store.active_project(&request.project_id)?;
    if project.archived {
        return Err("Un visuel ne peut pas être transféré dans un projet archivé.".into());
    }

    if requested_operation_id.is_none()
        && let Some(receipt) = store.load_script_visual_transfer_receipt(
            &request.project_id,
            &request.document_id,
            &request.placement_id,
        )? {
            let operation_matches = if receipt.schema_version >= 3 {
                store
                    .load_script_visual_transfer_operation(&receipt.operation_id)?
                    .is_some_and(|operation| receipt_matches_operation(&receipt, &operation))
            } else {
                true
            };
            if !receipt.matches_request(request) || !operation_matches {
                return Err(format!(
                    "Ce placement a déjà été transféré avec une autre intention vers le montage {}. Consulte le reçu avant toute nouvelle action.",
                    receipt.composition_id,
                ));
            }
            return Ok(receipt);
        }

    let document = store
        .load_script_visual_document_by_id(&request.project_id, &request.document_id)?
        .ok_or("Crée un document Visuels du script avant de transférer un visuel.")?;
    if document.document_id != request.document_id {
        return Err(
            "Le document Visuels du script actif a changé. Recharge-le avant le transfert.".into(),
        );
    }
    if document.revision != request.document_revision {
        return Err("Le document Visuels du script a changé depuis cette demande. Recharge-le avant le transfert.".into());
    }
    let placement = document
        .placements
        .iter()
        .find(|placement| placement.placement_id == request.placement_id)
        .ok_or("Ce placement visuel n’existe plus dans le document.")?;
    if placement.candidate_id != request.candidate_id
        || placement.start_us != request.placement_start_us
        || placement.end_us != request.placement_end_us
        || placement.source_in_us != request.source_in_us
    {
        return Err(
            "Le placement a changé depuis la demande de transfert. Recharge-le avant de continuer."
                .into(),
        );
    }
    ensure_visual_placement_approved(placement)?;
    let candidate = document
        .candidate(&placement.candidate_id)
        .ok_or("Le candidat lié au placement n’existe plus.")?;
    if candidate.is_working_card {
        return Err(
            "WORKING_CARD_BLOCKED: ce candidat est une carte de travail provisoire et ne peut pas être transféré sur la timeline."
                .into(),
        );
    }
    super::storyboard::transfer_guard::enforce_storyboard_transfer_guards_at(
        store.database_path(),
        &request.project_id,
        &request.composition_id,
        &document,
        placement,
        None,
    )?;
    if !candidate.kind.can_transfer() {
        return Err(
            "Seuls les fichiers image ou vidéo locaux compatibles peuvent être transférés.".into(),
        );
    }
    if !candidate.rights_declared() {
        return Err(
            "Déclare d’abord que tu disposes des droits ou de l’autorisation pour cet usage."
                .into(),
        );
    }
    if !candidate.media_is_fingerprintable() {
        return Err(
            "Le fichier candidat n’a pas de chemin local et d’empreinte vérifiable.".into(),
        );
    }
    if !candidate
        .media_sha256
        .eq_ignore_ascii_case(&request.source_sha256)
    {
        return Err("L’empreinte du candidat ne correspond pas à la demande de transfert.".into());
    }
    let exact_timed_passages = document.placement_matches_timed_passages(placement);
    if placement.passage_ids.iter().any(|passage_id| {
        document.passage(passage_id).is_none_or(|passage| {
            passage.needs_review
                || (passage.timing_needs_review && !exact_timed_passages)
                || passage.decision != super::VisualDecision::Unresolved
        })
    }) {
        return Err("Un passage lié a changé ou porte déjà une décision. Mets-le à jour avant le transfert.".into());
    }
    if placement.timing_needs_review {
        return Err(
            "La plage du placement doit être vérifiée après le changement de voix repère.".into(),
        );
    }
    verify_voice_reference_for_placement(store, &document, placement)?;
    if document.is_source_read_only() {
        verify_source_snapshot(store, &document)?;
    }

    let mut composition = store
        .list_compositions(&request.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == request.composition_id)
        .ok_or("Le montage de destination n’existe plus dans ce projet.")?;
    if composition.revision != request.composition_revision {
        return Err(
            "Le montage de destination a changé. Recharge-le avant de transférer le visuel.".into(),
        );
    }
    let track = composition
        .tracks
        .iter()
        .find(|track| track.track_id == request.track_id)
        .ok_or("La piste de destination n’existe plus dans ce montage.")?;
    if track.locked || !track.visible {
        return Err("Choisis une piste visible et déverrouillée pour recevoir ce visuel.".into());
    }
    if request.target_start_us < 0
        || request.target_end_us <= request.target_start_us
        || request.target_end_us > super::composition::MAX_COMPOSITION_DURATION_US
        || request.target_source_in_us < 0
    {
        return Err(
            "La plage demandée est nulle ou dépasse la durée maximale prise en charge.".into(),
        );
    }
    let target_fps =
        super::composition::composition_frame_rate(composition.fps_num, composition.fps_den);
    let applied_start_us =
        snap_time_to_frame_checked(request.target_start_us, target_fps.0, target_fps.1)?;
    let applied_end_us =
        snap_time_to_frame_checked(request.target_end_us, target_fps.0, target_fps.1)?;
    if applied_end_us <= applied_start_us
        || applied_end_us > super::composition::MAX_COMPOSITION_DURATION_US
    {
        return Err(
            "L’arrondi à la grille du montage produit une plage nulle ou hors durée.".into(),
        );
    }
    let applied_source_in_us = if candidate.kind == VisualCandidateKind::Video {
        if candidate.media_fps_num == 0 || candidate.media_fps_den == 0 {
            return Err(
                "La cadence de la vidéo source est absente; son entrée ne peut pas être calée."
                    .into(),
            );
        }
        snap_time_to_frame_checked(
            request.target_source_in_us,
            candidate.media_fps_num,
            candidate.media_fps_den,
        )?
    } else {
        0
    };
    let requested_duration = applied_end_us
        .checked_sub(applied_start_us)
        .ok_or("La durée arrondie dépasse la précision prise en charge.")?;
    if candidate.kind == VisualCandidateKind::Video
        && (candidate.media_duration_us <= 0
            || applied_source_in_us
                .checked_add(requested_duration)
                .is_none_or(|end| end > candidate.media_duration_us + SOURCE_ROUNDING_US))
    {
        return Err("La plage source arrondie dépasse la durée de la vidéo.".into());
    }
    if candidate.kind == VisualCandidateKind::Video {
        let overlaps_video = composition.video_clips.iter().any(|clip| {
            clip.track_id == request.track_id
                && applied_start_us < clip.start_us.saturating_add(clip.duration_us)
                && clip.start_us < applied_end_us
        });
        if overlaps_video {
            return Err("La piste vidéo choisie contient déjà un clip sur cette plage. Choisis un autre temps ou une autre piste.".into());
        }
    }
    let source_path = Path::new(&candidate.media_path)
        .canonicalize()
        .map_err(|error| format!("Le fichier candidat n’est plus accessible : {error}"))?;
    let source_hash = hash_file(&source_path)?;
    if !source_hash.eq_ignore_ascii_case(&candidate.media_sha256) {
        return Err("Le fichier candidat a changé depuis son repérage. Ajoute-le de nouveau pour actualiser son empreinte.".into());
    }

    let request_sha256 = transfer_request_sha256(
        request,
        candidate,
        applied_start_us,
        applied_end_us,
        applied_source_in_us,
    )?;
    let now = now_ms();
    let operation_id = requested_operation_id
        .map(str::to_owned)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let proposed_operation = ScriptVisualTransferOperation {
        schema_version: SCRIPT_VISUAL_TRANSFER_OPERATION_SCHEMA_VERSION,
        operation_id: operation_id.clone(),
        project_id: request.project_id.clone(),
        document_id: request.document_id.clone(),
        placement_id: request.placement_id.clone(),
        request: request.clone(),
        request_sha256,
        candidate_snapshot: Some(candidate.clone()),
        provenance: Some(candidate.into()),
        applied_start_us,
        applied_end_us,
        applied_source_in_us,
        reserved_asset_id: operation_id,
        reserved_clip_id: uuid::Uuid::new_v4().to_string(),
        status: ScriptVisualTransferOperationStatus::Prepared,
        worker_pid: None,
        worker_token: None,
        created_at_ms: now,
        updated_at_ms: now,
    };
    let operation = store.reserve_script_visual_transfer_operation(&proposed_operation)?;
    let mut claim_guard = TransferClaimGuard::new(operation.clone());
    let asset_id = operation.reserved_asset_id.clone();
    let asset_kind = match candidate.kind {
        VisualCandidateKind::Image => CompositionAssetKind::Image,
        VisualCandidateKind::Video => CompositionAssetKind::Video,
        VisualCandidateKind::Idea | VisualCandidateKind::Reference => {
            return Err("Les idées et liens de référence restent dans Visuels du script.".into());
        }
    };
    let asset = import_composition_asset_with_id_from_store(
        store,
        &request.project_id,
        &request.composition_id,
        &source_path,
        asset_kind,
        &asset_id,
    )?;
    let imported_asset_id = asset.asset_id.clone();
    let imported_asset_path = asset.path.clone();
    let imported_asset_hash = asset.sha256.clone();
    let transfer_result = (|| {
        if !asset.sha256.eq_ignore_ascii_case(&source_hash) {
            return Err("L’empreinte du média importé ne correspond plus à sa référence.".into());
        }
        if let Some(existing) = composition
            .assets
            .iter()
            .find(|existing| existing.asset_id == asset.asset_id)
        {
            if existing.sha256 != asset.sha256 || existing.path != asset.path {
                return Err(
                    "Un autre média utilise déjà l’identifiant réservé à ce transfert.".into(),
                );
            }
        } else {
            composition.assets.push(asset.clone());
        }

        let requested_duration = operation.applied_end_us - operation.applied_start_us;
        let clip_id = operation.reserved_clip_id.clone();
        let duration_us = match candidate.kind {
            VisualCandidateKind::Image => requested_duration,
            VisualCandidateKind::Video => {
                if operation
                    .applied_source_in_us
                    .checked_add(requested_duration)
                    .is_none_or(|end| end > asset.duration_us + SOURCE_ROUNDING_US)
                {
                    return Err("La plage du placement dépasse la durée restante de la vidéo source. Ajuste l’entrée ou la fin avant le transfert.".into());
                }
                // Le clip reste borné à la source : la tolérance ne fait que l'arrondi.
                requested_duration.min(asset.duration_us - operation.applied_source_in_us)
            }
            VisualCandidateKind::Idea | VisualCandidateKind::Reference => unreachable!(),
        };
        match candidate.kind {
            VisualCandidateKind::Image => composition.image_clips.push(super::ImageClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id.clone(),
                track_id: request.track_id.clone(),
                start_us: operation.applied_start_us,
                duration_us,
                design_frame_id: None,
                scene_id: None,
                auto_timing: false,
            }),
            VisualCandidateKind::Video => composition.video_clips.push(super::VideoClip {
                clip_id: clip_id.clone(),
                asset_id: asset.asset_id.clone(),
                track_id: request.track_id.clone(),
                start_us: operation.applied_start_us,
                source_in_us: operation.applied_source_in_us,
                duration_us,
            }),
            VisualCandidateKind::Idea | VisualCandidateKind::Reference => unreachable!(),
        }
        if candidate.kind == VisualCandidateKind::Video {
            composition
                .source_audio_muted_clip_ids
                .insert(clip_id.clone());
        }

        let composition_revision_before = composition.revision;
        let composition_revision_after = composition_revision_before
            .checked_add(1)
            .ok_or("La révision du montage a dépassé la limite prise en charge.")?;
        let receipt = ScriptVisualTransferReceipt {
            schema_version: SCRIPT_VISUAL_TRANSFER_RECEIPT_SCHEMA_VERSION,
            operation_id: operation.operation_id.clone(),
            request_sha256: operation.request_sha256.clone(),
            request_snapshot: Some(operation.request.clone()),
            provenance: operation.provenance.clone(),
            project_id: request.project_id.clone(),
            document_id: document.document_id.clone(),
            document_revision: document.revision,
            placement_id: placement.placement_id.clone(),
            candidate_id: candidate.candidate_id.clone(),
            source_sha256: source_hash,
            placement_start_us: operation.applied_start_us,
            placement_end_us: operation.applied_end_us,
            source_in_us: operation.applied_source_in_us,
            timing_basis: placement.timing_basis,
            composition_id: composition.composition_id.clone(),
            composition_revision_before,
            composition_revision_after,
            track_id: request.track_id.clone(),
            asset_id: asset.asset_id.clone(),
            clip_id,
            committed_at_ms: now_ms(),
        };
        let document_revision = request.document_revision;
        let project_id = request.project_id.as_str();
        let document_id = request.document_id.as_str();
        let saved = store.save_composition_with_transaction(&composition, |transaction| {
        let persisted_revision = transaction
            .query_row(
                "SELECT document_id, revision, payload_json FROM studio_script_visual_documents
                 WHERE project_id = ?1 AND document_id = ?2",
                [project_id, document_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?)),
            )
            .map_err(|error| format!("Impossible de revérifier le document avant le transfert : {error}"))?;
        if persisted_revision.0 != document_id
            || u64::try_from(persisted_revision.1).ok() != Some(document_revision)
        {
            return Err("Le document Visuels du script a changé pendant le transfert. Recharge-le.".into());
        }
        let persisted_document: ScriptVisualDocument = serde_json::from_str(&persisted_revision.2)
            .map_err(|error| format!("Impossible de revérifier la provenance du candidat : {error}"))?;
        if persisted_document.candidate(&request.candidate_id) != Some(candidate) {
            return Err("La provenance du candidat a changé pendant le transfert.".into());
        }
        if persisted_document
            .placements
            .iter()
            .find(|placement| placement.placement_id == request.placement_id)
            != Some(placement)
        {
            return Err("Le placement ou ses temps ont changé pendant le transfert.".into());
        }
        if placement_uses_nonmanual_timing(&persisted_document, placement)
            && let Some(reference) = persisted_document.voice_reference.as_ref() {
                verify_voice_reference_in_transaction(
                    transaction,
                    &persisted_document.project_id,
                    reference,
                )?;
            }
        if document.is_source_read_only() {
            verify_source_snapshot_in_transaction(transaction, &document)?;
        }
        let reservation = transaction
            .query_row(
                "SELECT request_sha256, reserved_asset_id, reserved_clip_id, status, worker_token
                 FROM studio_script_visual_transfer_operations WHERE operation_id = ?1",
                [&operation.operation_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, row.get::<_, Option<String>>(4)?)),
            )
            .map_err(|error| format!("Impossible de vérifier l’opération préparée : {error}"))?;
        if reservation.0 != operation.request_sha256
            || reservation.1 != operation.reserved_asset_id
            || reservation.2 != operation.reserved_clip_id
            || reservation.3 != "prepared"
            || reservation.4 != operation.worker_token
        {
            return Err("L’opération a changé ou a été annulée pendant le transfert.".into());
        }
        let already_transferred = transaction
            .query_row(
                "SELECT 1 FROM studio_script_visual_transfers WHERE operation_id = ?1",
                [&operation.operation_id],
                |_| Ok(()),
            )
            .optional()
            .map_err(|error| format!("Impossible de revérifier le reçu du transfert : {error}"))?
            .is_some();
        if already_transferred {
            return Err("Ce placement a déjà été transféré. Recharge son reçu avant de continuer.".into());
        }
        record_transfer_receipt(transaction, &receipt)
    });
        match saved {
            Ok(_) => Ok(receipt),
            Err(error) => {
                if let Some(committed) = store
                    .load_script_visual_transfer_receipt_by_operation_id(&operation.operation_id)?
                {
                    if committed.matches_request(request)
                        && receipt_matches_operation(&committed, &operation)
                    {
                        Ok(committed)
                    } else {
                        Err("Un autre envoi a déjà transféré ce placement vers une intention différente. Le reçu existant a été conservé; vérifie le second montage avant de réessayer.".into())
                    }
                } else {
                    Err(error)
                }
            }
        }
    })();
    let result = match transfer_result {
        Ok(receipt) => Ok(receipt),
        Err(error) => match cleanup_unreferenced_transfer_asset(
            store,
            &operation.operation_id,
            &request.project_id,
            &request.composition_id,
            &imported_asset_id,
            &operation.reserved_clip_id,
            &imported_asset_path,
            &imported_asset_hash,
        ) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!(
                "{error} (le média importé a été conservé, car son absence de référence n’a pas pu être confirmée : {cleanup_error})"
            )),
        },
    };
    if result.is_ok() {
        claim_guard.disarm();
    }
    result
}

fn ensure_visual_placement_approved(placement: &ScriptVisualPlacement) -> Result<(), String> {
    match placement.review_state {
        ScriptVisualPlacementReviewState::Approved => Ok(()),
        ScriptVisualPlacementReviewState::Proposed => {
            Err("Valide d’abord la proposition dans Visuels avant de la transférer.".into())
        }
        ScriptVisualPlacementReviewState::Reserved => Err(
            "Ce plan est en réserve. Remets-le sur la timeline et valide-le avant le transfert."
                .into(),
        ),
    }
}

pub fn resume_script_visual_transfer_operation(
    operation_id: &str,
) -> Result<ScriptVisualTransferReceipt, String> {
    let store = StudioStore::open()?;
    let operation = store
        .load_script_visual_transfer_operation(operation_id)?
        .ok_or("Cette opération de transfert n’existe pas.")?;
    match operation.status {
        ScriptVisualTransferOperationStatus::Committed => store
            .load_script_visual_transfer_receipt_by_operation_id(operation_id)?
            .filter(|receipt| receipt_matches_operation(receipt, &operation))
            .ok_or_else(|| {
                "L’opération est marquée envoyée mais son reçu manque ou ne correspond pas; réconciliation requise."
                    .into()
            }),
        ScriptVisualTransferOperationStatus::Prepared => {
            transfer_script_visual_placement_with_operation_id(
                &operation.request,
                Some(operation_id),
            )
        }
        status => Err(format!(
            "Impossible de reprendre un transfert {}.",
            status.label()
        )),
    }
}

pub fn reconcile_script_visual_transfer_operation(
    operation_id: &str,
) -> Result<ScriptVisualTransferReconciliation, String> {
    let mut store = StudioStore::open()?;
    let desktop_root = store.desktop_root.clone();
    let transaction = store
        .database
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| {
            format!("Impossible de verrouiller la réconciliation du transfert : {error}")
        })?;
    let row = transaction
        .query_row(
            "SELECT project_id, document_id, placement_id, request_sha256,
                    reserved_asset_id, reserved_clip_id, status, operation_json,
                    worker_pid, worker_token
             FROM studio_script_visual_transfer_operations WHERE operation_id = ?1",
            [operation_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, Option<u32>>(8)?,
                    row.get::<_, Option<String>>(9)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Impossible de lire l’opération à réconcilier : {error}"))?
        .ok_or("Cette opération de transfert n’existe pas.")?;
    let (
        project_id,
        document_id,
        placement_id,
        request_sha256,
        reserved_asset_id,
        reserved_clip_id,
        status,
        operation_payload,
        worker_pid,
        worker_token,
    ) = row;
    if status != "reconcile" {
        return Err(
            "L’opération n’est plus à réconcilier. Recharge son état avant de continuer.".into(),
        );
    }

    let mut operation: ScriptVisualTransferOperation = serde_json::from_str(&operation_payload)
        .map_err(|error| format!("L’intention à réconcilier est illisible : {error}"))?;
    if (!operation.operation_id.is_empty() && operation.operation_id != operation_id)
        || operation.placement_id != placement_id
        || operation.project_id != project_id
        || operation.document_id != document_id
        || (!operation.request_sha256.is_empty() && operation.request_sha256 != request_sha256)
        || (!operation.reserved_asset_id.is_empty()
            && operation.reserved_asset_id != reserved_asset_id)
        || operation.reserved_clip_id != reserved_clip_id
    {
        return Err("Le journal SQLite et son instantané d’opération ne concordent pas.".into());
    }
    hydrate_operation(
        &mut operation,
        operation_id,
        &request_sha256,
        &reserved_asset_id,
        &status,
    );
    operation.worker_pid = worker_pid;
    operation.worker_token = worker_token;
    operation.validate_for(&project_id, &document_id)?;
    if operation.reserved_asset_id.is_empty() {
        return Err(
            "L’asset réservé est absent de l’opération; aucune réconciliation sûre n’est possible."
                .into(),
        );
    }
    if operation.worker_is_alive() {
        return Err(
            "Un worker utilise encore cette opération; sa réconciliation est refusée.".into(),
        );
    }

    let receipt_row = transaction
        .query_row(
            "SELECT project_id, document_id, placement_id, receipt_json
             FROM studio_script_visual_transfers WHERE operation_id = ?1",
            [operation_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier le reçu durable : {error}"))?;

    if let Some((receipt_project, receipt_document, receipt_placement, receipt_payload)) =
        receipt_row
    {
        let mut receipt: ScriptVisualTransferReceipt = serde_json::from_str(&receipt_payload)
            .map_err(|error| {
                format!("Le reçu durable est illisible; l’opération reste bloquée : {error}")
            })?;
        if receipt.operation_id.is_empty() {
            receipt.operation_id = operation_id.to_owned();
        }
        receipt.validate_for(&receipt_project, &receipt_document, &receipt_placement)?;
        if receipt_project != project_id
            || receipt_document != document_id
            || receipt_placement != placement_id
            || !operation_matches_receipt_exactly(&receipt, &operation)
        {
            return Err("Le reçu durable ne concorde pas exactement avec l’intention, la provenance et les identifiants réservés; l’opération reste à réconcilier.".into());
        }

        operation.status = ScriptVisualTransferOperationStatus::Committed;
        operation.worker_pid = None;
        operation.worker_token = None;
        operation.updated_at_ms = now_ms();
        update_reconciled_transfer_operation_in_transaction(&transaction, &operation)?;
        transaction.commit().map_err(|error| {
            format!("Impossible de terminer la réconciliation du reçu : {error}")
        })?;
        return Ok(ScriptVisualTransferReconciliation {
            operation,
            message: None,
        });
    }

    let target_row = transaction
        .query_row(
            "SELECT project_id, revision, payload_json FROM studio_compositions
             WHERE project_id = ?1 AND composition_id = ?2",
            rusqlite::params![project_id, operation.request.composition_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier le montage cible : {error}"))?
        .ok_or("Le montage cible est absent; l’opération reste à réconcilier.")?;
    let (target_project_id, target_revision, target_payload) = target_row;
    let mut target: Composition = serde_json::from_str(&target_payload).map_err(|error| {
        format!("Le montage cible est illisible; l’opération reste à réconcilier : {error}")
    })?;
    target.migrate_legacy_schema().map_err(|error| {
        format!(
            "Le montage cible ne peut pas être vérifié; l’opération reste à réconcilier : {error}"
        )
    })?;
    target.validate().map_err(|error| {
        format!(
            "Le montage cible ne peut pas être vérifié; l’opération reste à réconcilier : {error}"
        )
    })?;
    if target_project_id != project_id
        || target.project_id != project_id
        || target.composition_id != operation.request.composition_id
        || u64::try_from(target_revision).ok() != Some(target.revision)
    {
        return Err("L’identité ou la révision du montage cible n’est pas vérifiable; l’opération reste à réconcilier.".into());
    }
    if composition_has_transfer_effect(
        &target,
        &operation.reserved_clip_id,
        &operation.reserved_asset_id,
    ) {
        return Err("Le clip ou l’asset réservé est présent dans le montage cible; aucune annulation automatique n’est sûre.".into());
    }

    let (candidate_files, canonical_assets_dir) =
        operation_asset_file_candidates(&desktop_root, &operation)?;
    if !project_compositions_prove_asset_unreferenced(
        &transaction,
        &operation.reserved_asset_id,
        &operation.reserved_clip_id,
        &candidate_files,
    )? {
        return Err("Un montage référence encore l’asset ou le clip réservé, ou ses références ne peuvent pas être vérifiées; l’opération reste à réconcilier.".into());
    }
    let cleanup_result = if candidate_files.is_empty() {
        Ok(())
    } else {
        cleanup_operation_asset_files(
            &operation,
            &candidate_files,
            canonical_assets_dir.as_deref(),
        )
    };

    operation.status = ScriptVisualTransferOperationStatus::Cancelled;
    operation.worker_pid = None;
    operation.worker_token = None;
    operation.updated_at_ms = now_ms();
    update_reconciled_transfer_operation_in_transaction(&transaction, &operation)?;
    transaction
        .commit()
        .map_err(|error| format!("Impossible d’enregistrer l’annulation réconciliée : {error}"))?;

    let message = cleanup_result.err().map(|error| {
        format!(
        "L’opération a été annulée après vérification de l’absence d’insertion; le nettoyage des fichiers réservés n’a pas pu être confirmé et tout fichier restant est conservé ({error})."
        )
    });
    Ok(ScriptVisualTransferReconciliation { operation, message })
}

fn operation_matches_receipt_exactly(
    receipt: &ScriptVisualTransferReceipt,
    operation: &ScriptVisualTransferOperation,
) -> bool {
    let Some(candidate) = operation.candidate_snapshot.as_ref() else {
        return false;
    };
    let Some(provenance) = operation.provenance.as_ref() else {
        return false;
    };
    let computed_hash = transfer_request_sha256(
        &operation.request,
        candidate,
        operation.applied_start_us,
        operation.applied_end_us,
        operation.applied_source_in_us,
    );
    candidate.candidate_id == operation.request.candidate_id
        && candidate
            .media_sha256
            .eq_ignore_ascii_case(&operation.request.source_sha256)
        && *provenance == ScriptVisualTransferProvenance::from(candidate)
        && computed_hash.is_ok_and(|hash| hash == operation.request_sha256)
        && receipt.matches_request(&operation.request)
        && receipt_matches_operation(receipt, operation)
}

fn composition_has_transfer_effect(
    composition: &Composition,
    reserved_clip_id: &str,
    reserved_asset_id: &str,
) -> bool {
    composition.clip_exists(reserved_clip_id)
        || composition
            .assets
            .iter()
            .any(|asset| asset.asset_id == reserved_asset_id)
        || composition
            .video_clips
            .iter()
            .any(|clip| clip.asset_id == reserved_asset_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.asset_id == reserved_asset_id)
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.asset_id == reserved_asset_id)
}

fn project_compositions_prove_asset_unreferenced(
    transaction: &rusqlite::Transaction<'_>,
    reserved_asset_id: &str,
    reserved_clip_id: &str,
    candidate_files: &[std::path::PathBuf],
) -> Result<bool, String> {
    let mut statement = transaction
        .prepare("SELECT project_id, composition_id, payload_json FROM studio_compositions")
        .map_err(|error| format!("Impossible de vérifier les références des montages : {error}"))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| {
            format!("Impossible de lire les montages pour vérifier le média : {error}")
        })?;
    for row in rows {
        let (project_id, composition_id, payload) = row.map_err(|error| {
            format!("Impossible de lire un montage pour vérifier le média : {error}")
        })?;
        let Ok(mut composition) = serde_json::from_str::<Composition>(&payload) else {
            return Ok(false);
        };
        if composition.project_id != project_id
            || composition.composition_id != composition_id
            || composition.migrate_legacy_schema().is_err()
            || composition.validate().is_err()
        {
            return Ok(false);
        }
        if composition_has_transfer_effect(&composition, reserved_clip_id, reserved_asset_id) {
            return Ok(false);
        }
        for asset in &composition.assets {
            for candidate_file in candidate_files {
                if asset.path == candidate_file.to_string_lossy().as_ref()
                    || std::path::Path::new(&asset.path)
                        .canonicalize()
                        .is_ok_and(|path| path.as_path() == candidate_file.as_path())
                {
                    return Ok(false);
                }
            }
        }
    }
    Ok(true)
}

fn operation_asset_file_candidates(
    desktop_root: &Path,
    operation: &ScriptVisualTransferOperation,
) -> Result<(Vec<std::path::PathBuf>, Option<std::path::PathBuf>), String> {
    let assets_dir = desktop_root
        .join("editing-studio")
        .join(safe_path_component(&operation.project_id)?)
        .join("compositions")
        .join(safe_path_component(&operation.request.composition_id)?)
        .join("assets");
    let composition_dir = assets_dir
        .parent()
        .ok_or("Le dossier du montage est invalide.")?;
    match std::fs::symlink_metadata(&assets_dir) {
        Ok(metadata) if metadata.file_type().is_dir() => {}
        Ok(_) => {
            return Err(
                "Le dossier des médias réservé n’est pas un dossier local vérifiable.".into(),
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Vec::new(), None));
        }
        Err(error) => {
            return Err(format!(
                "Impossible de vérifier le dossier du média réservé : {error}"
            ));
        }
    }
    let canonical_composition_dir = composition_dir
        .canonicalize()
        .map_err(|error| format!("Impossible de vérifier le dossier du montage : {error}"))?;
    let canonical_dir = assets_dir
        .canonicalize()
        .map_err(|error| format!("Impossible de vérifier le dossier du média réservé : {error}"))?;
    if canonical_dir.parent() != Some(canonical_composition_dir.as_path()) {
        return Err("Le dossier des médias réservé sort du dossier canonique du montage.".into());
    }
    let entries = std::fs::read_dir(&canonical_dir).map_err(|error| {
        format!("Impossible de vérifier les fichiers du média réservé : {error}")
    })?;
    let asset_prefix = format!("{}.", operation.reserved_asset_id);
    let staging_prefix = format!(".{}.", operation.reserved_asset_id);
    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry
            .map_err(|error| format!("Impossible de vérifier un fichier réservé : {error}"))?;
        let file_name = entry.file_name();
        let file_name = file_name.to_string_lossy();
        if !file_name.starts_with(&asset_prefix)
            && !(file_name.starts_with(&staging_prefix) && file_name.ends_with(".staging"))
        {
            continue;
        }
        if !entry
            .file_type()
            .map_err(|error| {
                format!("Impossible de vérifier le type du fichier réservé : {error}")
            })?
            .is_file()
        {
            return Err("Un chemin de fichier réservé n’est pas un fichier régulier; le nettoyage reste bloqué.".into());
        }
        let canonical = entry.path().canonicalize().map_err(|error| {
            format!("Impossible de vérifier le chemin du fichier réservé : {error}")
        })?;
        if canonical.parent() == Some(canonical_dir.as_path()) {
            candidates.push(canonical);
        } else {
            return Err("Un fichier réservé sort du dossier canonique des médias; le nettoyage reste bloqué.".into());
        }
    }
    Ok((candidates, Some(canonical_dir)))
}

fn cleanup_operation_asset_files(
    operation: &ScriptVisualTransferOperation,
    candidate_files: &[std::path::PathBuf],
    canonical_assets_dir: Option<&Path>,
) -> Result<(), String> {
    let canonical_assets_dir =
        canonical_assets_dir.ok_or("le dossier canonique des médias réservés est absent")?;
    for path in candidate_files {
        let canonical = path
            .canonicalize()
            .map_err(|error| format!("le fichier réservé ne peut plus être vérifié : {error}"))?;
        if canonical.parent() != Some(canonical_assets_dir) {
            return Err(
                "le chemin du fichier réservé a changé et sort du dossier canonique".into(),
            );
        }
        let file_name = canonical
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let is_staging = file_name.starts_with(&format!(".{}.", operation.reserved_asset_id))
            && file_name.ends_with(".staging");
        if !is_staging
            && !hash_file(&canonical)?.eq_ignore_ascii_case(&operation.request.source_sha256)
        {
            return Err(
                "l’empreinte d’un fichier réservé diffère de la source et il a été conservé".into(),
            );
        }
        std::fs::remove_file(&canonical).map_err(|error| {
            format!("un fichier média vérifié n’a pas pu être supprimé : {error}")
        })?;
    }
    Ok(())
}

fn update_reconciled_transfer_operation_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    operation: &ScriptVisualTransferOperation,
) -> Result<(), String> {
    let payload = serde_json::to_string(operation)
        .map_err(|error| format!("Impossible de préparer l’état réconcilié : {error}"))?;
    let status = match operation.status {
        ScriptVisualTransferOperationStatus::Committed => "committed",
        ScriptVisualTransferOperationStatus::Cancelled => "cancelled",
        _ => return Err("La réconciliation ne peut produire que committed ou cancelled.".into()),
    };
    let changed = transaction
        .execute(
            "UPDATE studio_script_visual_transfer_operations
             SET status = ?2, updated_at_ms = ?3, operation_json = ?4,
                 worker_pid = NULL, worker_token = NULL
             WHERE operation_id = ?1 AND project_id = ?5 AND document_id = ?6
               AND placement_id = ?7 AND status = 'reconcile'",
            rusqlite::params![
                operation.operation_id,
                status,
                operation.updated_at_ms,
                payload,
                operation.project_id,
                operation.document_id,
                operation.placement_id
            ],
        )
        .map_err(|error| format!("Impossible de modifier l’état réconcilié : {error}"))?;
    if changed != 1 {
        return Err(
            "L’état SQLite n’est plus reconcile; aucune modification concurrente n’a été écrasée."
                .into(),
        );
    }
    Ok(())
}

struct TransferClaimGuard {
    operation: ScriptVisualTransferOperation,
    active: bool,
}

impl TransferClaimGuard {
    fn new(operation: ScriptVisualTransferOperation) -> Self {
        Self {
            operation,
            active: true,
        }
    }

    fn disarm(&mut self) {
        self.active = false;
        if let Some(token) = self.operation.worker_token.as_deref() {
            unregister_local_transfer_worker(&self.operation.operation_id, token);
        }
    }
}

impl Drop for TransferClaimGuard {
    fn drop(&mut self) {
        if self.active {
            release_transfer_claim(&self.operation);
        }
    }
}

fn release_transfer_claim(operation: &ScriptVisualTransferOperation) {
    if let Some(token) = operation.worker_token.as_deref() {
        unregister_local_transfer_worker(&operation.operation_id, token);
    }
    let mut last_error = None;
    for attempt in 0..3 {
        match release_transfer_claim_once(operation) {
            Ok(()) => return,
            Err(error) => last_error = Some(error),
        }
        if attempt < 2 {
            std::thread::sleep(std::time::Duration::from_millis(80 * (attempt + 1)));
        }
    }
    if let Some(error) = last_error {
        eprintln!(
            "Visuels du script : la libération SQLite du worker {} échoue encore après trois tentatives; la reprise locale reste possible. {error}",
            operation.operation_id
        );
    }
}

fn release_transfer_claim_once(operation: &ScriptVisualTransferOperation) -> Result<(), String> {
    let mut store = StudioStore::open()?;
    let transaction = store
        .database
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| format!("Impossible de libérer le worker du transfert : {error}"))?;
    let row = transaction
        .query_row(
            "SELECT status, operation_json, worker_token
             FROM studio_script_visual_transfer_operations
             WHERE operation_id = ?1 AND project_id = ?2 AND document_id = ?3",
            rusqlite::params![
                operation.operation_id,
                operation.project_id,
                operation.document_id
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Impossible de lire le worker du transfert : {error}"))?;
    let Some((status, payload, worker_token)) = row else {
        return Ok(());
    };
    if status != "prepared" || worker_token != operation.worker_token {
        return Ok(());
    }
    let mut current: ScriptVisualTransferOperation = serde_json::from_str(&payload)
        .map_err(|error| format!("Le journal du transfert ne peut pas être libéré : {error}"))?;
    let has_receipt = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM studio_script_visual_transfers WHERE operation_id = ?1)",
            [&operation.operation_id],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|error| format!("Impossible de vérifier le reçu avant libération : {error}"))?;
    let target_payload = transaction
        .query_row(
            "SELECT payload_json FROM studio_compositions
             WHERE project_id = ?1 AND composition_id = ?2",
            rusqlite::params![operation.project_id, operation.request.composition_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier le montage avant libération : {error}"))?;
    let target_has_reserved_effect = match target_payload {
        Some(payload) => match serde_json::from_str::<Composition>(&payload) {
            Ok(mut composition) => {
                composition.migrate_legacy_schema().is_err()
                    || composition.clip_exists(&operation.reserved_clip_id)
                    || composition
                        .assets
                        .iter()
                        .any(|asset| asset.asset_id == operation.reserved_asset_id)
            }
            Err(_) => true,
        },
        None => false,
    };
    if has_receipt {
        current.status = ScriptVisualTransferOperationStatus::Committed;
    } else if target_has_reserved_effect {
        current.status = ScriptVisualTransferOperationStatus::Reconcile;
    }
    current.worker_pid = None;
    current.worker_token = None;
    current.updated_at_ms = now_ms();
    update_transfer_operation_in_transaction(&transaction, &current)?;
    transaction
        .commit()
        .map_err(|error| format!("Impossible de valider la libération du worker : {error}"))?;
    Ok(())
}

pub fn cancel_script_visual_transfer_operation(
    operation_id: &str,
) -> Result<ScriptVisualTransferOperation, String> {
    let mut store = StudioStore::open()?;
    let mut operation = store
        .load_script_visual_transfer_operation(operation_id)?
        .ok_or("Cette opération de transfert n’existe plus.")?;
    match operation.status {
        ScriptVisualTransferOperationStatus::Cancelled => return Ok(operation),
        ScriptVisualTransferOperationStatus::Prepared => {}
        status => {
            return Err(format!(
                "Impossible d’annuler un transfert {}.",
                status.label()
            ));
        }
    }
    let now = now_ms();
    let desktop_root = store.desktop_root.clone();
    let transaction = store
        .database
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| {
            format!("Impossible de verrouiller l’annulation du transfert : {error}")
        })?;
    let active_claim = transaction
        .query_row(
            "SELECT status, worker_pid, worker_token FROM studio_script_visual_transfer_operations
             WHERE operation_id = ?1 AND project_id = ?2 AND document_id = ?3",
            rusqlite::params![
                operation.operation_id,
                operation.project_id,
                operation.document_id
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<u32>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier l’état actif du transfert : {error}"))?
        .ok_or("L’opération de transfert n’existe plus.")?;
    if active_claim.0 != "prepared" {
        return Err(
            "L’état de l’opération a changé. Recharge Visuels du script avant de l’annuler.".into(),
        );
    }
    if active_claim
        .1
        .is_some_and(super::script_visuals_store::is_transfer_worker_alive)
    {
        return Err("Le transfert est encore en cours dans une autre fenêtre. Attends son résultat avant de l’annuler.".into());
    }
    operation.worker_pid = None;
    operation.worker_token = None;
    let has_receipt = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM studio_script_visual_transfers
             WHERE project_id = ?1 AND document_id = ?2 AND operation_id = ?3)",
            rusqlite::params![
                operation.project_id,
                operation.document_id,
                operation.operation_id
            ],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|error| format!("Impossible de vérifier le reçu du transfert : {error}"))?;
    if has_receipt {
        operation.status = ScriptVisualTransferOperationStatus::Reconcile;
        operation.updated_at_ms = now;
        update_transfer_operation_in_transaction(&transaction, &operation)?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible d’enregistrer la réconciliation : {error}"))?;
        return Err(
            "Un reçu existe déjà pour cette opération. L’état a été marqué à réconcilier.".into(),
        );
    }
    let target_payload = transaction
        .query_row(
            "SELECT payload_json FROM studio_compositions
             WHERE project_id = ?1 AND composition_id = ?2",
            rusqlite::params![operation.project_id, operation.request.composition_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier le montage avant annulation : {error}"))?;
    let Some(payload) = target_payload else {
        operation.status = ScriptVisualTransferOperationStatus::Reconcile;
        operation.updated_at_ms = now;
        update_transfer_operation_in_transaction(&transaction, &operation)?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible d’enregistrer la réconciliation : {error}"))?;
        return Err(
            "Le montage cible ne peut pas être relu; annulation et nettoyage bloqués.".into(),
        );
    };
    let mut composition: Composition = serde_json::from_str(&payload)
        .map_err(|error| format!("Impossible de vérifier le montage avant annulation : {error}"))?;
    composition.migrate_legacy_schema()?;
    if composition.clip_exists(&operation.reserved_clip_id)
        || composition
            .assets
            .iter()
            .any(|asset| asset.asset_id == operation.reserved_asset_id)
    {
        operation.status = ScriptVisualTransferOperationStatus::Reconcile;
        operation.updated_at_ms = now;
        update_transfer_operation_in_transaction(&transaction, &operation)?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible d’enregistrer la réconciliation : {error}"))?;
        return Err("Un média réservé est déjà présent dans le montage sans reçu correspondant. L’insertion n’a pas été annulée; vérifie ce montage.".into());
    }
    let (candidate_files, canonical_assets_dir) =
        operation_asset_file_candidates(&desktop_root, &operation)?;
    if !project_compositions_prove_asset_unreferenced(
        &transaction,
        &operation.reserved_asset_id,
        &operation.reserved_clip_id,
        &candidate_files,
    )? {
        operation.status = ScriptVisualTransferOperationStatus::Reconcile;
        operation.updated_at_ms = now;
        update_transfer_operation_in_transaction(&transaction, &operation)?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible d’enregistrer la réconciliation : {error}"))?;
        return Err("Une composition référence l’asset ou son fichier réservé, ou une composition ne peut pas être vérifiée. L’annulation est marquée à réconcilier; aucun fichier n’a été supprimé.".into());
    }
    cleanup_operation_asset_files(
        &operation,
        &candidate_files,
        canonical_assets_dir.as_deref(),
    )?;
    operation.status = ScriptVisualTransferOperationStatus::Cancelled;
    operation.worker_pid = None;
    operation.worker_token = None;
    operation.updated_at_ms = now;
    update_transfer_operation_in_transaction(&transaction, &operation)?;
    transaction
        .commit()
        .map_err(|error| format!("Impossible de valider l’annulation : {error}"))?;
    Ok(operation)
}

pub fn undo_script_visual_transfer(
    project_id: &str,
    document_id: &str,
    placement_id: &str,
) -> Result<String, String> {
    let mut store = StudioStore::open()?;
    let receipt = store
        .load_script_visual_transfer_receipt(project_id, document_id, placement_id)?
        .ok_or("Aucun reçu de transfert n’existe pour ce placement.")?;
    let mut composition = store
        .list_compositions(project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == receipt.composition_id)
        .ok_or("Le montage du transfert n’existe plus dans ce projet.")?;
    if composition.revision != receipt.composition_revision_after {
        return Err("Le montage a changé depuis le transfert. L’annulation immédiate n’est plus sûre; retire le clip manuellement après l’avoir vérifié.".into());
    }
    let asset = composition
        .assets
        .iter()
        .find(|asset| asset.asset_id == receipt.asset_id)
        .cloned()
        .ok_or("Le média du transfert a déjà changé ou a été retiré du montage.")?;
    if !asset.sha256.eq_ignore_ascii_case(&receipt.source_sha256) {
        return Err("Le média du transfert a été remplacé dans le montage. L’annulation automatique est bloquée.".into());
    }
    let expected_duration = receipt.placement_end_us - receipt.placement_start_us;
    let removed = if let Some(index) = composition.video_clips.iter().position(|clip| {
        clip.clip_id == receipt.clip_id
            && clip.asset_id == receipt.asset_id
            && clip.track_id == receipt.track_id
            && clip.start_us == receipt.placement_start_us
            && clip.source_in_us == receipt.source_in_us
            && clip.duration_us == expected_duration
    }) {
        composition.video_clips.remove(index);
        true
    } else if let Some(index) = composition.image_clips.iter().position(|clip| {
        clip.clip_id == receipt.clip_id
            && clip.asset_id == receipt.asset_id
            && clip.track_id == receipt.track_id
            && clip.start_us == receipt.placement_start_us
            && clip.duration_us == expected_duration
    }) {
        composition.image_clips.remove(index);
        true
    } else {
        false
    };
    if !removed {
        return Err("Le clip transféré a été déplacé, retouché ou supprimé. L’annulation automatique est bloquée pour protéger le montage.".into());
    }
    composition
        .source_audio_muted_clip_ids
        .remove(&receipt.clip_id);
    for sequence in &mut composition.sequences {
        sequence
            .clip_ids
            .retain(|clip_id| clip_id != &receipt.clip_id);
    }
    composition.linked_clip_groups.retain_mut(|group| {
        group.retain(|clip_id| clip_id != &receipt.clip_id);
        group.len() > 1
    });
    super::prune_keyframes_for_clip(&mut composition, &receipt.clip_id);
    let still_referenced = composition
        .video_clips
        .iter()
        .any(|clip| clip.asset_id == receipt.asset_id)
        || composition
            .image_clips
            .iter()
            .any(|clip| clip.asset_id == receipt.asset_id)
        || composition
            .audio_clips
            .iter()
            .any(|clip| clip.asset_id == receipt.asset_id);
    let asset_path = asset.path.clone();
    let asset_sha256 = asset.sha256.clone();
    if !still_referenced {
        composition
            .assets
            .retain(|existing| existing.asset_id != receipt.asset_id);
    }
    let operation = store
        .list_script_visual_transfer_operations(project_id, document_id)?
        .into_iter()
        .find(|operation| operation.operation_id == receipt.operation_id);
    if operation
        .as_ref()
        .is_some_and(|operation| operation.status != ScriptVisualTransferOperationStatus::Committed)
    {
        return Err("L’état durable du transfert ne permet pas une annulation immédiate.".into());
    }
    let saved = store.save_composition_with_transaction(&composition, |transaction| {
        if let Some(mut operation) = operation {
            operation.status = ScriptVisualTransferOperationStatus::Undone;
            operation.updated_at_ms = now_ms();
            update_transfer_operation_in_transaction(transaction, &operation)?;
        }
        Ok(())
    })?;
    if !still_referenced {
        remove_verified_asset_after_undo(&mut store, &receipt, &saved, &asset_path, &asset_sha256)?;
    }
    Ok(format!(
        "Clip retiré en toute sécurité du montage (révision {}).",
        saved.revision
    ))
}

fn update_transfer_operation_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    operation: &ScriptVisualTransferOperation,
) -> Result<(), String> {
    let payload = serde_json::to_string(operation)
        .map_err(|error| format!("Impossible d’enregistrer l’état du transfert : {error}"))?;
    let status = match operation.status {
        ScriptVisualTransferOperationStatus::Prepared => "prepared",
        ScriptVisualTransferOperationStatus::Committed => "committed",
        ScriptVisualTransferOperationStatus::Cancelled => "cancelled",
        ScriptVisualTransferOperationStatus::Undone => "undone",
        ScriptVisualTransferOperationStatus::Reconcile => "reconcile",
    };
    let updated = transaction
        .execute(
            "UPDATE studio_script_visual_transfer_operations
             SET status = ?4, updated_at_ms = ?5, operation_json = ?6,
                 worker_pid = ?7, worker_token = ?8
             WHERE operation_id = ?1 AND project_id = ?2 AND document_id = ?3",
            rusqlite::params![
                operation.operation_id,
                operation.project_id,
                operation.document_id,
                status,
                operation.updated_at_ms,
                payload,
                operation.worker_pid,
                operation.worker_token
            ],
        )
        .map_err(|error| format!("Impossible de mettre à jour l’état du transfert : {error}"))?;
    if updated != 1 {
        return Err("L’opération durable du transfert est introuvable.".into());
    }
    Ok(())
}

fn remove_verified_asset_after_undo(
    store: &mut StudioStore,
    receipt: &ScriptVisualTransferReceipt,
    composition: &Composition,
    asset_path: &str,
    asset_sha256: &str,
) -> Result<(), String> {
    if composition
        .assets
        .iter()
        .any(|asset| asset.asset_id == receipt.asset_id)
    {
        return Ok(());
    }
    let assets_dir = store
        .desktop_root
        .join("editing-studio")
        .join(safe_path_component(&receipt.project_id)?)
        .join("compositions")
        .join(safe_path_component(&receipt.composition_id)?)
        .join("assets");
    let canonical_dir = assets_dir.canonicalize().map_err(|error| {
        format!("Le clip a été retiré, mais le dossier du média ne peut pas être vérifié : {error}")
    })?;
    let path = Path::new(asset_path).canonicalize().map_err(|error| {
        format!("Le clip a été retiré, mais le fichier média est déjà absent : {error}")
    })?;
    if path.parent() != Some(canonical_dir.as_path())
        || !path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(&format!("{}.", receipt.asset_id)))
        || !hash_file(&path)?.eq_ignore_ascii_case(asset_sha256)
    {
        return Err(
            "Le clip a été retiré, mais le fichier média a été conservé car son identité a changé."
                .into(),
        );
    }
    let transaction = store
        .database
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| {
            format!("Le clip a été retiré, mais les références du fichier ne peuvent pas être verrouillées : {error}")
        })?;
    if !project_compositions_prove_asset_unreferenced(
        &transaction,
        &receipt.asset_id,
        &receipt.clip_id,
        std::slice::from_ref(&path),
    )? {
        return Err("Le clip a été retiré, mais un autre montage peut encore référencer le fichier. Le média est conservé.".into());
    }
    if !hash_file(&path)?.eq_ignore_ascii_case(asset_sha256) {
        return Err("Le clip a été retiré, mais le fichier média a changé pendant la vérification. Le fichier est conservé.".into());
    }
    std::fs::remove_file(&path).map_err(|error| {
        format!("Le clip a été retiré, mais le fichier média n’a pas pu être supprimé : {error}")
    })?;
    transaction.commit().map_err(|error| {
        format!("Le fichier média a été retiré, mais la vérification finale de ses références a échoué : {error}")
    })?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn cleanup_unreferenced_transfer_asset(
    store: &mut StudioStore,
    operation_id: &str,
    project_id: &str,
    composition_id: &str,
    asset_id: &str,
    clip_id: &str,
    asset_path: &str,
    asset_sha256: &str,
) -> Result<(), String> {
    let transaction = store
        .database
        .connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| {
            format!("Impossible de verrouiller la vérification du média importé : {error}")
        })?;
    let receipt_exists = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM studio_script_visual_transfers
             WHERE project_id = ?1 AND target_composition_id = ?2 AND operation_id = ?3)",
            rusqlite::params![project_id, composition_id, operation_id],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|error| format!("Impossible de vérifier le reçu avant nettoyage : {error}"))?;
    if receipt_exists {
        transaction
            .commit()
            .map_err(|error| format!("Impossible de terminer la vérification du reçu : {error}"))?;
        return Ok(());
    }
    let payload = transaction
        .query_row(
            "SELECT payload_json FROM studio_compositions
             WHERE project_id = ?1 AND composition_id = ?2",
            rusqlite::params![project_id, composition_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier les assets du montage : {error}"))?;
    if let Some(payload) = payload {
        let mut composition: Composition = serde_json::from_str(&payload)
            .map_err(|error| format!("Impossible de vérifier les assets du montage : {error}"))?;
        composition.migrate_legacy_schema()?;
        if composition
            .assets
            .iter()
            .any(|asset| asset.asset_id == asset_id)
            || composition.clip_exists(clip_id)
        {
            transaction.commit().map_err(|error| {
                format!("Impossible de terminer la vérification des assets : {error}")
            })?;
            return Ok(());
        }
    }

    let assets_dir = store
        .desktop_root
        .join("editing-studio")
        .join(safe_path_component(project_id)?)
        .join("compositions")
        .join(safe_path_component(composition_id)?)
        .join("assets");
    let canonical_assets_dir = assets_dir
        .canonicalize()
        .map_err(|error| format!("Impossible de vérifier le dossier des assets : {error}"))?;
    let canonical_asset_path = Path::new(asset_path)
        .canonicalize()
        .map_err(|error| format!("Impossible de vérifier le fichier importé : {error}"))?;
    let expected_prefix = format!("{asset_id}.");
    let safe_target = canonical_asset_path.parent() == Some(canonical_assets_dir.as_path())
        && canonical_asset_path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(&expected_prefix));
    if safe_target && hash_file(&canonical_asset_path)?.eq_ignore_ascii_case(asset_sha256) {
        if !project_compositions_prove_asset_unreferenced(
            &transaction,
            asset_id,
            clip_id,
            std::slice::from_ref(&canonical_asset_path),
        )? {
            return Err("Le fichier importé est encore référencé par un montage ou une composition ne peut pas être vérifiée; le média est conservé.".into());
        }
        std::fs::remove_file(&canonical_asset_path)
            .map_err(|error| format!("Impossible de retirer le fichier importé : {error}"))?;
    }
    transaction.commit().map_err(|error| {
        format!("Impossible de terminer le nettoyage du média importé : {error}")
    })?;
    Ok(())
}

fn verify_source_snapshot_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    document: &ScriptVisualDocument,
) -> Result<(), String> {
    let Some(source) = &document.source else {
        return Ok(());
    };
    let (payload, revision) = transaction
        .query_row(
            "SELECT payload_json, revision FROM studio_compositions
             WHERE composition_id = ?1 AND project_id = ?2",
            rusqlite::params![source.composition_id, document.project_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(|error| format!("Impossible de revérifier le script source : {error}"))?
        .ok_or("Le montage source du script n’existe plus dans ce projet.")?;
    let mut composition: Composition = serde_json::from_str(&payload)
        .map_err(|error| format!("La composition source ne peut pas être relue : {error}"))?;
    composition.migrate_legacy_schema()?;
    if u64::try_from(revision)
        .ok()
        .is_none_or(|revision| revision < source.composition_revision)
        || composition.text_audio.script_revision != source.script_revision
        || !script_sha256(&composition.text_audio.script)
            .eq_ignore_ascii_case(&source.script_sha256)
    {
        return Err("Le script du montage source a changé pendant le transfert. Recharge la copie avant de continuer.".into());
    }
    Ok(())
}

fn placement_uses_nonmanual_timing(
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
) -> bool {
    placement.timing_basis != VisualTimingBasis::Manual
        || placement.passage_ids.iter().any(|passage_id| {
            document.passage(passage_id).is_some_and(|passage| {
                passage.start_us.is_some()
                    && passage.end_us.is_some()
                    && passage
                        .timing_basis
                        .is_some_and(|basis| basis != VisualTimingBasis::Manual)
            })
        })
}

fn voice_reference_matches_composition(
    reference: &ScriptVisualVoiceReference,
    composition: &Composition,
) -> bool {
    let Some(clip) = composition.audio_clips.iter().find(|clip| {
        clip.clip_id == reference.audio_clip_id && clip.kind == super::AudioClipKind::Voiceover
    }) else {
        return false;
    };
    let asset_matches = composition.assets.iter().any(|asset| {
        asset.asset_id == clip.asset_id
            && asset.asset_id == reference.asset_id
            && asset.sha256.eq_ignore_ascii_case(&reference.asset_sha256)
    });
    asset_matches
        && composition.composition_id == reference.composition_id
        && clip.track_id == reference.track_id
        && clip.source_in_us == reference.source_in_us
        && clip.start_us == reference.start_us
        && clip.start_us.saturating_add(clip.duration_us) == reference.end_us
}

fn verify_voice_reference_for_placement(
    store: &StudioStore,
    document: &ScriptVisualDocument,
    placement: &ScriptVisualPlacement,
) -> Result<(), String> {
    if !placement_uses_nonmanual_timing(document, placement) {
        return Ok(());
    }
    let Some(reference) = document.voice_reference.as_ref() else {
        return Ok(());
    };
    let current = store
        .list_compositions(&document.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == reference.composition_id);
    if !current
        .as_ref()
        .is_some_and(|composition| voice_reference_matches_composition(reference, composition))
    {
        return Err("La voix repère liée à ces temps estimés/importés a changé. Actualise la référence et vérifie les temps avant le transfert.".into());
    }
    Ok(())
}

fn verify_voice_reference_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    reference: &ScriptVisualVoiceReference,
) -> Result<(), String> {
    let payload = transaction
        .query_row(
            "SELECT payload_json FROM studio_compositions WHERE composition_id = ?1 AND project_id = ?2",
            rusqlite::params![reference.composition_id, project_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Impossible de revérifier la voix repère : {error}"))?
        .ok_or("Le montage de la voix repère n’existe plus dans ce projet.")?;
    let mut composition: Composition = serde_json::from_str(&payload)
        .map_err(|error| format!("Le montage de la voix repère ne peut pas être relu : {error}"))?;
    composition.migrate_legacy_schema()?;
    if !voice_reference_matches_composition(reference, &composition) {
        return Err("La voix repère liée à ces temps estimés/importés a changé pendant le transfert. Actualise la référence et vérifie les temps.".into());
    }
    Ok(())
}

fn verify_source_snapshot(
    store: &StudioStore,
    document: &ScriptVisualDocument,
) -> Result<(), String> {
    let Some(source) = &document.source else {
        return Ok(());
    };
    if !is_sha256(&source.script_sha256) {
        return Err("L’empreinte du script source est invalide.".into());
    }
    let digest = Sha256::digest(source.text.as_bytes());
    let current_hash = format!("{digest:x}");
    if !current_hash.eq_ignore_ascii_case(&source.script_sha256) {
        return Err("La copie du script source ne correspond plus à son empreinte.".into());
    }
    let source_composition = store
        .list_compositions(&document.project_id)?
        .into_iter()
        .find(|composition| composition.composition_id == source.composition_id)
        .ok_or("Le montage source du script n’existe plus dans ce projet.")?;
    let source_script = &source_composition.text_audio.script;
    let digest = Sha256::digest(source_script.as_bytes());
    let current_hash = format!("{digest:x}");
    if source_composition.revision < source.composition_revision
        || source_composition.text_audio.script_revision != source.script_revision
        || !current_hash.eq_ignore_ascii_case(&source.script_sha256)
    {
        return Err("Le script du montage source a changé depuis son import. Crée une nouvelle copie à jour avant de transférer.".into());
    }
    Ok(())
}

#[cfg(test)]
mod placement_review_tests {
    use super::*;

    fn placement(review_state: &str) -> ScriptVisualPlacement {
        serde_json::from_value(serde_json::json!({
            "placement_id": "00000000-0000-0000-0000-000000000001",
            "candidate_id": "00000000-0000-0000-0000-000000000002",
            "review_state": review_state,
            "start_us": 0,
            "end_us": 1,
            "timing_basis": "manual"
        }))
        .unwrap()
    }

    #[test]
    fn only_approved_visual_placements_can_transfer() {
        assert!(ensure_visual_placement_approved(&placement("approved")).is_ok());
        assert!(ensure_visual_placement_approved(&placement("proposed")).is_err());
        assert!(ensure_visual_placement_approved(&placement("reserved")).is_err());
    }
}

#[cfg(test)]
mod frame_snap_tests {
    use super::{snap_script_visual_time_to_frame, snap_time_to_frame_checked};

    #[test]
    fn snaps_to_exact_integer_and_rational_frame_rates() {
        assert_eq!(
            snap_script_visual_time_to_frame(1_000_000, 25, 1),
            1_000_000
        );
        assert_eq!(
            snap_script_visual_time_to_frame(1_000_000, 30_000, 1_001),
            1_001_000
        );
        assert_eq!(snap_script_visual_time_to_frame(0, 30_000, 1_001), 0);
    }

    #[test]
    fn half_frame_rounding_is_deterministic_and_has_no_cumulative_drift() {
        assert_eq!(snap_script_visual_time_to_frame(20_000, 25, 1), 40_000);

        let fps_num = 30_000_u32;
        let fps_den = 1_001_u32;
        let frame_duration_numerator = i128::from(fps_den) * 1_000_000;
        for frame in [1_i128, 30, 900, 1_800, 18_000, 90_000] {
            let frame_time_us = ((frame * frame_duration_numerator + i128::from(fps_num) / 2)
                / i128::from(fps_num)) as i64;
            assert_eq!(
                snap_time_to_frame_checked(frame_time_us, fps_num, fps_den),
                Ok(frame_time_us),
                "frame {frame} should remain on the same rational grid"
            );
        }
    }

    #[test]
    fn rejects_negative_time_and_invalid_frame_rates() {
        assert!(snap_time_to_frame_checked(-1, 25, 1).is_err());
        assert!(snap_time_to_frame_checked(1, 0, 1).is_err());
        assert!(snap_time_to_frame_checked(1, 25, 0).is_err());
        assert_eq!(snap_script_visual_time_to_frame(-1, 25, 1), i64::MAX);
    }
}
