use super::read_json;
use crate::agent_cli::print_json;
use crate::editing_studio::{
    CompositionAssetKind, CompositionAssetMediaMetadata, ScriptVisualCandidate, ScriptVisualOrigin,
    ScriptVisualPassage, ScriptVisualPlacement, ScriptVisualPlacementReviewState,
    ScriptVisualRecommendationRole, ScriptVisualWordCue, StudioStore, VisualCandidateKind,
    VisualDecision, VisualTimingBasis, char_slice, inspect_composition_asset_media, script_sha256,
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
const MAX_CANDIDATES: usize = 100;
const MAX_PASSAGES: usize = 100;
const MAX_PLACEMENTS: usize = 200;
const MAX_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_VIDEO_BYTES: u64 = 512 * 1024 * 1024;

pub const COMMANDS: &[&str] = &["editing-studio script-visuals import <request.json>"];

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ImportRequest {
    schema_version: u32,
    project_id: String,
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
}

fn one() -> u32 {
    1
}

pub fn capabilities() -> Value {
    json!({
        "schema_version": SCHEMA_VERSION,
        "commands": COMMANDS,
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
            "agent_candidate_rights": "always unverified until a user confirms them in Studio",
            "agent_placement_review_state": "proposed",
            "agent_timing_basis": "estimated_and_requires_review",
            "local_media": "absolute file path within the selected canonical project folder; regular file; SHA-256 must match; image <= 32 MiB, video <= 512 MiB",
            "composition_transfer": "not performed"
        }
    })
}

pub fn import(request_path: &str) -> Result<(), String> {
    let mut request: ImportRequest = read_json(request_path, MAX_IMPORT_BYTES)?;
    request.request_id = canonical_request_id(&request.request_id)?;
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

    let mut document = store
        .load_script_visual_document(&request.project_id)?
        .ok_or_else(|| {
            "Aucun document Visuels du script n’existe encore pour ce projet. Ouvre son script canonique dans le Studio avant d’importer des recommandations.".to_owned()
        })?;
    if request.expected_revision != document.revision {
        return Err(format!(
            "Révision périmée : attendue {}, actuelle {}. Recharge Visuels du script avant de reconstruire la demande.",
            request.expected_revision, document.revision
        ));
    }
    if document.script_text().trim().is_empty() {
        return Err(
            "Le document Visuels du script ne contient pas de script canonique à illustrer.".into(),
        );
    }

    let project = store.active_project(&request.project_id)?;
    let canonical_project_folder = if request
        .candidates
        .iter()
        .any(|candidate| !candidate.media_path.trim().is_empty())
    {
        Some(canonical_project_folder(&store, &project.folder_id)?)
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
    document.placements.extend(
        request
            .placements
            .iter()
            .map(import_placement)
            .collect::<Vec<_>>(),
    );
    document.validate()?;
    for candidate in document
        .candidates
        .iter_mut()
        .filter(|candidate| incoming_candidate_ids.contains(&candidate.candidate_id))
    {
        validate_local_media(candidate, canonical_project_folder.as_deref())?;
    }
    document.validate()?;

    let (saved_revision, idempotent_replay) = store.save_script_visual_document_agent_import(
        &document,
        &request.request_id,
        &request_sha256,
    )?;
    print_json(&json!({
        "schema_version": SCHEMA_VERSION,
        "project_id": request.project_id,
        "document_id": document.document_id,
        "request_id": request.request_id,
        "expected_revision": request.expected_revision,
        "saved_revision": saved_revision,
        "idempotent_replay": idempotent_replay,
        "added": counts(&request),
        "composition_changed": false,
        "transferred": false,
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
    if request.expected_revision == 0 || request.expected_revision > i64::MAX as u64 {
        return Err("expected_revision doit être une révision positive du document.".into());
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
    })
}

fn import_candidate(input: &CandidateInput) -> Result<ScriptVisualCandidate, String> {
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
        // An agent cannot record the user's rights declaration.
        declared_use: String::new(),
        media_path: input.media_path.clone(),
        media_sha256: input.media_sha256.clone(),
        media_duration_us: input.media_duration_us,
        media_width: input.media_width,
        media_height: input.media_height,
        media_fps_num: input.media_fps_num,
        media_fps_den: input.media_fps_den,
        passage_ids: input.passage_ids.clone(),
    })
}

fn import_placement(input: &PlacementInput) -> ScriptVisualPlacement {
    ScriptVisualPlacement {
        placement_id: input.placement_id.clone(),
        candidate_id: input.candidate_id.clone(),
        review_state: ScriptVisualPlacementReviewState::Proposed,
        passage_ids: input.passage_ids.clone(),
        start_us: input.start_us,
        end_us: input.end_us,
        timing_basis: VisualTimingBasis::Estimated,
        source_in_us: input.source_in_us,
        timing_needs_review: true,
    }
}

fn canonical_project_folder(store: &StudioStore, folder_id: &str) -> Result<PathBuf, String> {
    let root = store
        .canonical_project_root
        .as_deref()
        .ok_or("Le registre canonique des projets est indisponible.")?;
    fs::canonicalize(root.join(folder_id)).map_err(|error| {
        format!("Impossible de résoudre le dossier canonique du projet {folder_id} : {error}")
    })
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
    use crate::editing_studio::hash_file;

    #[test]
    fn agent_import_forces_provenance_and_unverified_rights() {
        let candidate = CandidateInput {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Idea,
            title: "Plan de détail".into(),
            description: String::new(),
            rationale: Some("Met en évidence la matière.".into()),
            recommendation_role: ScriptVisualRecommendationRole::Recommended,
            display_duration_us: None,
            query: String::new(),
            source_url: String::new(),
            provider: String::new(),
            creator: String::new(),
            license: String::new(),
            credit: String::new(),
            media_path: String::new(),
            media_sha256: String::new(),
            media_duration_us: 0,
            media_width: 0,
            media_height: 0,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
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
    fn request_uuid_is_canonicalized_before_idempotency_lookup() {
        let request_id = "a0b1c2d3-e4f5-4678-9abc-def012345678";

        assert_eq!(
            canonical_request_id(&request_id.to_ascii_uppercase()).unwrap(),
            request_id
        );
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
        let placement = import_placement(&PlacementInput {
            placement_id: uuid::Uuid::new_v4().to_string(),
            candidate_id: uuid::Uuid::new_v4().to_string(),
            passage_ids: vec![],
            start_us: 1_000_000,
            end_us: 2_000_000,
            source_in_us: 0,
        });
        assert_eq!(
            placement.review_state,
            ScriptVisualPlacementReviewState::Proposed
        );
        assert_eq!(placement.timing_basis, VisualTimingBasis::Estimated);
        assert!(placement.timing_needs_review);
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
            word_cues: vec![],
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
    fn request_rejects_agent_supplied_provenance_and_rights_fields() {
        let request = json!({
            "schema_version": 1,
            "project_id": "project-1",
            "expected_revision": 1,
            "request_id": uuid::Uuid::new_v4().to_string(),
            "candidates": [{
                "candidate_id": uuid::Uuid::new_v4().to_string(),
                "kind": "idea",
                "title": "Proposition",
                "rationale": "Raison éditoriale",
                "recommendation_role": "recommended",
                "origin": "user_submitted",
                "declared_use": "own_or_licensed"
            }]
        });
        assert!(serde_json::from_value::<ImportRequest>(request).is_err());
    }

    #[test]
    fn local_media_must_remain_inside_project_and_match_its_hash() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-media-{}",
            uuid::Uuid::new_v4()
        ));
        let project_folder = root.join("project");
        std::fs::create_dir_all(&project_folder).unwrap();
        let in_project = project_folder.join("recommendation.png");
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
            credit: String::new(),
            media_path: in_project.to_string_lossy().into_owned(),
            media_sha256: hash_file(&in_project).unwrap(),
            media_duration_us: 0,
            media_width: 64,
            media_height: 64,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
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
            credit: String::new(),
            media_path: outside.to_string_lossy().into_owned(),
            media_sha256: hash_file(&outside).unwrap(),
            media_duration_us: 0,
            media_width: 64,
            media_height: 64,
            media_fps_num: 0,
            media_fps_den: 1,
            passage_ids: vec![],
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
}
