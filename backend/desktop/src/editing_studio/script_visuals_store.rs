use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    sync::{Mutex, OnceLock},
};

use super::{
    StudioStore,
    script_visuals::{ScriptVisualDocument, VisualTimingBasis},
    script_visuals_transfer::ScriptVisualTransferRequest,
};

pub const SCRIPT_VISUAL_TRANSFER_RECEIPT_SCHEMA_VERSION: u32 = 3;
pub const SCRIPT_VISUAL_TRANSFER_OPERATION_SCHEMA_VERSION: u32 = 1;
const MAX_SCRIPT_VISUAL_DOCUMENT_BYTES: usize = 64 * 1024 * 1024;
pub const TRANSFER_HISTORY_PAGE_SIZE: usize = 50;
pub const MAX_TRANSFER_HISTORY_PAGE_SIZE: usize = 100;
const MAX_TRANSFER_HISTORY_ROW_BYTES: usize = 64 * 1024 * 1024;
const MAX_TRANSFER_HISTORY_PAGE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptVisualTransferReceiptCursor {
    pub committed_at_ms: i64,
    pub operation_id: String,
}

#[derive(Clone, Debug)]
pub struct ScriptVisualTransferReceiptPage {
    pub items: Vec<ScriptVisualTransferReceipt>,
    pub next_cursor: Option<ScriptVisualTransferReceiptCursor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptVisualTransferOperationCursor {
    pub created_at_ms: i64,
    pub operation_id: String,
}

#[derive(Clone, Debug)]
pub struct ScriptVisualTransferOperationPage {
    pub items: Vec<ScriptVisualTransferOperation>,
    pub next_cursor: Option<ScriptVisualTransferOperationCursor>,
}

fn validate_script_visual_document_size(bytes: usize, maximum: usize) -> Result<(), String> {
    if bytes > maximum {
        return Err(format!(
            "Le document Visuels du script dépasse la limite autorisée de {maximum} octets."
        ));
    }
    Ok(())
}

fn validate_transfer_history_page_request(
    cursor_id: Option<&str>,
    limit: usize,
) -> Result<(), String> {
    if !(1..=MAX_TRANSFER_HISTORY_PAGE_SIZE).contains(&limit) {
        return Err(format!(
            "La taille de page de l’historique doit être comprise entre 1 et {MAX_TRANSFER_HISTORY_PAGE_SIZE}."
        ));
    }
    if cursor_id.is_some_and(str::is_empty) {
        return Err("Le curseur de l’historique de transfert est incomplet.".into());
    }
    Ok(())
}

fn validate_transfer_history_row_size(bytes: usize, maximum: usize) -> Result<(), String> {
    if bytes > maximum {
        return Err(format!(
            "Un enregistrement de transfert dépasse la limite de lecture de {maximum} octets."
        ));
    }
    Ok(())
}

fn validate_script_visual_agent_request(
    request_id: &str,
    request_sha256: &str,
) -> Result<(), String> {
    let parsed_request_id = uuid::Uuid::parse_str(request_id)
        .map_err(|_| "request_id doit être un UUID canonique.".to_owned())?;
    if parsed_request_id.hyphenated().to_string() != request_id {
        return Err("request_id doit être un UUID canonique en minuscules.".into());
    }
    if request_sha256.len() != 64 || !request_sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("L’empreinte de la demande d’import agent doit être un SHA-256.".into());
    }
    Ok(())
}

static ACTIVE_LOCAL_TRANSFER_WORKERS: OnceLock<Mutex<HashSet<(String, String)>>> = OnceLock::new();

fn active_local_transfer_workers() -> &'static Mutex<HashSet<(String, String)>> {
    ACTIVE_LOCAL_TRANSFER_WORKERS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub(crate) fn register_local_transfer_worker(operation_id: &str, token: &str) {
    active_local_transfer_workers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert((operation_id.to_owned(), token.to_owned()));
}

pub(crate) fn unregister_local_transfer_worker(operation_id: &str, token: &str) {
    active_local_transfer_workers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .remove(&(operation_id.to_owned(), token.to_owned()));
}

fn is_local_transfer_worker_active(operation_id: &str, token: &str) -> bool {
    active_local_transfer_workers()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .contains(&(operation_id.to_owned(), token.to_owned()))
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScriptVisualTransferOperationStatus {
    Prepared,
    Committed,
    Cancelled,
    Undone,
    Reconcile,
}

impl ScriptVisualTransferOperationStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Prepared => "envoi interrompu · reprise possible",
            Self::Committed => "envoyé",
            Self::Cancelled => "annulé sans insertion",
            Self::Undone => "annulé dans le montage",
            Self::Reconcile => "à réconcilier",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualTransferOperation {
    #[serde(default)]
    pub schema_version: u32,
    #[serde(default)]
    pub operation_id: String,
    pub project_id: String,
    pub document_id: String,
    pub placement_id: String,
    pub request: ScriptVisualTransferRequest,
    #[serde(default)]
    pub request_sha256: String,
    #[serde(default)]
    pub candidate_snapshot: Option<super::script_visuals::ScriptVisualCandidate>,
    #[serde(default)]
    pub provenance: Option<ScriptVisualTransferProvenance>,
    #[serde(default)]
    pub applied_start_us: i64,
    #[serde(default)]
    pub applied_end_us: i64,
    #[serde(default)]
    pub applied_source_in_us: i64,
    #[serde(default)]
    pub reserved_asset_id: String,
    pub reserved_clip_id: String,
    pub status: ScriptVisualTransferOperationStatus,
    #[serde(default)]
    pub worker_pid: Option<u32>,
    #[serde(default)]
    pub worker_token: Option<String>,
    pub created_at_ms: i64,
    pub updated_at_ms: i64,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualTransferProvenance {
    pub candidate_id: String,
    pub candidate_kind: super::script_visuals::VisualCandidateKind,
    pub provider: String,
    pub source_url: String,
    pub creator: String,
    pub license: String,
    pub credit: String,
    pub declared_use: String,
    pub source_sha256: String,
    pub source_fps_num: u32,
    pub source_fps_den: u32,
    pub source_duration_us: i64,
}

impl From<&super::script_visuals::ScriptVisualCandidate> for ScriptVisualTransferProvenance {
    fn from(candidate: &super::script_visuals::ScriptVisualCandidate) -> Self {
        Self {
            candidate_id: candidate.candidate_id.clone(),
            candidate_kind: candidate.kind,
            provider: candidate.provider.clone(),
            source_url: candidate.source_url.clone(),
            creator: candidate.creator.clone(),
            license: candidate.license.clone(),
            credit: candidate.credit.clone(),
            declared_use: candidate.declared_use.clone(),
            source_sha256: candidate.media_sha256.clone(),
            source_fps_num: candidate.media_fps_num,
            source_fps_den: candidate.media_fps_den,
            source_duration_us: candidate.media_duration_us,
        }
    }
}

impl ScriptVisualTransferOperation {
    pub fn worker_is_alive(&self) -> bool {
        self.worker_pid.is_some_and(|process_id| {
            if process_id == std::process::id() {
                return self.worker_token.as_deref().is_some_and(|token| {
                    is_local_transfer_worker_active(&self.operation_id, token)
                });
            }
            is_transfer_worker_alive(process_id)
        })
    }

    pub(crate) fn validate_for(&self, project_id: &str, document_id: &str) -> Result<(), String> {
        if self.project_id != project_id
            || self.document_id != document_id
            || self.request.project_id != project_id
            || self.request.document_id != document_id
            || self.request.placement_id != self.placement_id
            || (!self.operation_id.is_empty() && uuid::Uuid::parse_str(&self.operation_id).is_err())
            || uuid::Uuid::parse_str(&self.placement_id).is_err()
            || uuid::Uuid::parse_str(&self.reserved_clip_id).is_err()
            || (!self.reserved_asset_id.is_empty()
                && uuid::Uuid::parse_str(&self.reserved_asset_id).is_err())
            || self.created_at_ms <= 0
            || self.updated_at_ms < self.created_at_ms
            || self.worker_pid.is_some() != self.worker_token.is_some()
            || self
                .worker_token
                .as_ref()
                .is_some_and(|token| uuid::Uuid::parse_str(token).is_err())
        {
            return Err(
                "L’opération de transfert ne correspond pas au projet ou au document chargé."
                    .into(),
            );
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct ScriptVisualTransferReceipt {
    pub schema_version: u32,
    #[serde(default)]
    pub operation_id: String,
    #[serde(default)]
    pub request_sha256: String,
    #[serde(default)]
    pub request_snapshot: Option<ScriptVisualTransferRequest>,
    #[serde(default)]
    pub provenance: Option<ScriptVisualTransferProvenance>,
    pub project_id: String,
    pub document_id: String,
    #[serde(default)]
    pub document_revision: u64,
    pub placement_id: String,
    pub candidate_id: String,
    pub source_sha256: String,
    #[serde(default)]
    pub placement_start_us: i64,
    #[serde(default)]
    pub placement_end_us: i64,
    #[serde(default)]
    pub source_in_us: i64,
    #[serde(default)]
    pub timing_basis: VisualTimingBasis,
    pub composition_id: String,
    pub composition_revision_before: u64,
    pub composition_revision_after: u64,
    pub track_id: String,
    pub asset_id: String,
    pub clip_id: String,
    pub committed_at_ms: i64,
}

impl ScriptVisualTransferReceipt {
    pub(crate) fn validate_for(
        &self,
        project_id: &str,
        document_id: &str,
        placement_id: &str,
    ) -> Result<(), String> {
        let identity_valid = (1..=SCRIPT_VISUAL_TRANSFER_RECEIPT_SCHEMA_VERSION)
            .contains(&self.schema_version)
            && self.project_id == project_id
            && self.document_id == document_id
            && self.placement_id == placement_id
            && uuid::Uuid::parse_str(&self.document_id).is_ok()
            && uuid::Uuid::parse_str(&self.placement_id).is_ok()
            && uuid::Uuid::parse_str(&self.candidate_id).is_ok()
            && uuid::Uuid::parse_str(&self.composition_id).is_ok()
            && uuid::Uuid::parse_str(&self.asset_id).is_ok()
            && uuid::Uuid::parse_str(&self.clip_id).is_ok()
            && (self.operation_id.is_empty() || uuid::Uuid::parse_str(&self.operation_id).is_ok())
            && super::script_visuals::is_sha256(&self.source_sha256)
            && !self.track_id.trim().is_empty()
            && self.composition_revision_before.checked_add(1)
                == Some(self.composition_revision_after)
            && self.committed_at_ms > 0;
        let intent_valid = self.schema_version <= 2
            || (self.document_revision > 0
                && self.placement_start_us >= 0
                && self.placement_end_us > self.placement_start_us
                && self.source_in_us >= 0);
        if !identity_valid || !intent_valid {
            return Err(
                "Le reçu de transfert ne correspond pas aux identifiants enregistrés.".into(),
            );
        }
        if self.schema_version == SCRIPT_VISUAL_TRANSFER_RECEIPT_SCHEMA_VERSION
            && (!super::script_visuals::is_sha256(&self.request_sha256)
                || self.request_snapshot.is_none()
                || self.provenance.is_none()
                || self.operation_id.is_empty())
        {
            return Err("Le reçu de transfert ne contient pas son intention complète.".into());
        }
        Ok(())
    }

    pub fn matches_request(
        &self,
        request: &super::script_visuals_transfer::ScriptVisualTransferRequest,
    ) -> bool {
        let identity_matches = self.project_id == request.project_id
            && self.document_id == request.document_id
            && self.document_revision == request.document_revision
            && self.placement_id == request.placement_id
            && self.candidate_id == request.candidate_id
            && self
                .source_sha256
                .eq_ignore_ascii_case(&request.source_sha256)
            && self.timing_basis == request.timing_basis
            && self.composition_id == request.composition_id
            && self.composition_revision_before == request.composition_revision
            && self.track_id == request.track_id;
        identity_matches
            && if self.schema_version >= 3 {
                self.request_snapshot.as_ref() == Some(request)
            } else {
                self.placement_start_us == request.target_start_us
                    && self.placement_end_us == request.target_end_us
                    && self.source_in_us == request.target_source_in_us
            }
    }
}

impl StudioStore {
    fn first_project_composition_id(&self, project_id: &str) -> Result<Option<String>, String> {
        self.database
            .connection
            .query_row(
                "SELECT composition_id FROM studio_compositions
                 WHERE project_id = ?1
                 ORDER BY created_at_ms ASC, composition_id ASC
                 LIMIT 1",
                [project_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire les chronologies du projet : {error}"))
    }

    fn resolve_document_row_id_for_composition(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
    ) -> Result<Option<String>, String> {
        let requested = composition_id.map(str::trim).filter(|id| !id.is_empty());
        if let Some(cid) = requested {
            let exact = self
                .database
                .connection
                .query_row(
                    "SELECT document_id FROM studio_script_visual_documents
                     WHERE project_id = ?1 AND composition_id = ?2",
                    params![project_id, cid],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de lire l’identité de Visuels du script : {error}")
                })?;
            if exact.is_some() {
                return Ok(exact);
            }
            let first_comp = self.first_project_composition_id(project_id)?;
            if first_comp.as_deref() == Some(cid) {
                let legacy = self
                    .database
                    .connection
                    .query_row(
                        "SELECT document_id FROM studio_script_visual_documents
                         WHERE project_id = ?1 AND composition_id = ''
                         LIMIT 1",
                        [project_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(|error| {
                        format!("Impossible de lire l’identité de Visuels du script : {error}")
                    })?;
                if legacy.is_some() {
                    return Ok(legacy);
                }
            }
            return Ok(None);
        }

        if let Some(first_comp) = self.first_project_composition_id(project_id)? {
            let for_first = self
                .database
                .connection
                .query_row(
                    "SELECT document_id FROM studio_script_visual_documents
                     WHERE project_id = ?1 AND composition_id = ?2
                     LIMIT 1",
                    params![project_id, first_comp],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de lire l’identité de Visuels du script : {error}")
                })?;
            if for_first.is_some() {
                return Ok(for_first);
            }
        }

        self.database
            .connection
            .query_row(
                "SELECT document_id FROM studio_script_visual_documents
                 WHERE project_id = ?1
                 ORDER BY CASE WHEN composition_id = '' THEN 0 ELSE 1 END, updated_at_ms DESC, document_id ASC
                 LIMIT 1",
                [project_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de lire l’identité de Visuels du script : {error}")
            })
    }

    #[cfg(test)]
    #[cfg(test)]
    pub fn script_visual_document_identity(
        &self,
        project_id: &str,
    ) -> Result<Option<(String, u64)>, String> {
        self.script_visual_document_identity_for_composition(project_id, None)
    }

    #[cfg(test)]
    pub fn script_visual_document_identity_for_composition(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
    ) -> Result<Option<(String, u64)>, String> {
        self.active_project(project_id)?;
        let Some(document_id) =
            self.resolve_document_row_id_for_composition(project_id, composition_id)?
        else {
            return Ok(None);
        };
        let row = self
            .database
            .connection
            .query_row(
                "SELECT document_id, revision FROM studio_script_visual_documents
                 WHERE project_id = ?1 AND document_id = ?2",
                params![project_id, document_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire l’identité de Visuels du script : {error}"))?;
        row.map(|(document_id, revision)| {
            let revision = u64::try_from(revision)
                .map_err(|_| "La révision de Visuels du script est invalide.")?;
            if revision == 0 {
                return Err("La révision de Visuels du script est invalide.".into());
            }
            Ok((document_id, revision))
        })
        .transpose()
    }

    pub fn load_script_visual_document(
        &self,
        project_id: &str,
    ) -> Result<Option<ScriptVisualDocument>, String> {
        self.load_script_visual_document_for_composition(project_id, None)
    }

    pub fn load_script_visual_document_for_composition(
        &self,
        project_id: &str,
        composition_id: Option<&str>,
    ) -> Result<Option<ScriptVisualDocument>, String> {
        self.active_project(project_id)?;
        let Some(document_id) =
            self.resolve_document_row_id_for_composition(project_id, composition_id)?
        else {
            return Ok(None);
        };
        self.load_script_visual_document_by_id_with_payload_limit(
            project_id,
            &document_id,
            MAX_SCRIPT_VISUAL_DOCUMENT_BYTES,
        )
    }

    pub fn load_script_visual_document_by_id(
        &self,
        project_id: &str,
        document_id: &str,
    ) -> Result<Option<ScriptVisualDocument>, String> {
        self.load_script_visual_document_by_id_with_payload_limit(
            project_id,
            document_id,
            MAX_SCRIPT_VISUAL_DOCUMENT_BYTES,
        )
    }

    #[cfg(test)]
    pub fn list_script_visual_documents(
        &self,
        project_id: &str,
    ) -> Result<Vec<ScriptVisualDocument>, String> {
        self.active_project(project_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT document_id FROM studio_script_visual_documents
                 WHERE project_id = ?1
                 ORDER BY updated_at_ms DESC, document_id ASC",
            )
            .map_err(|error| format!("Impossible de lister les documents Visuels : {error}"))?;
        let ids = statement
            .query_map([project_id], |row| row.get::<_, String>(0))
            .map_err(|error| format!("Impossible de lire la liste des documents Visuels : {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("Identifiant Visuels illisible : {error}"))?;
        let mut docs = Vec::with_capacity(ids.len());
        for document_id in ids {
            if let Some(doc) = self.load_script_visual_document_by_id(project_id, &document_id)? {
                docs.push(doc);
            }
        }
        Ok(docs)
    }

    #[cfg(test)]
    fn load_script_visual_document_with_payload_limit(
        &self,
        project_id: &str,
        maximum_payload_bytes: usize,
    ) -> Result<Option<ScriptVisualDocument>, String> {
        self.active_project(project_id)?;
        let Some(document_id) = self.resolve_document_row_id_for_composition(project_id, None)? else {
            return Ok(None);
        };
        self.load_script_visual_document_by_id_with_payload_limit(
            project_id,
            &document_id,
            maximum_payload_bytes,
        )
    }

    fn load_script_visual_document_by_id_with_payload_limit(
        &self,
        project_id: &str,
        document_id: &str,
        maximum_payload_bytes: usize,
    ) -> Result<Option<ScriptVisualDocument>, String> {
        self.active_project(project_id)?;
        let maximum_payload_bytes = i64::try_from(maximum_payload_bytes)
            .map_err(|_| "La limite de lecture de Visuels du script est invalide.".to_owned())?;
        let row = self
            .database
            .connection
            .query_row(
                "SELECT composition_id, length(CAST(payload_json AS BLOB)), revision,
                        CASE WHEN length(CAST(payload_json AS BLOB)) <= ?3
                             THEN payload_json ELSE NULL END
                 FROM studio_script_visual_documents
                 WHERE project_id = ?1 AND document_id = ?2",
                rusqlite::params![project_id, document_id, maximum_payload_bytes],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de lire Visuels du script : {error}"))?;
        let Some((stored_composition_id, payload_bytes, revision, payload)) = row else {
            return Ok(None);
        };
        let payload_bytes = usize::try_from(payload_bytes)
            .map_err(|_| "La taille du document Visuels du script est invalide.".to_owned())?;
        validate_script_visual_document_size(payload_bytes, maximum_payload_bytes as usize)?;
        let payload = payload.ok_or_else(|| {
            "Le document Visuels du script n’a pas de contenu JSON lisible.".to_owned()
        })?;
        let mut document: ScriptVisualDocument = serde_json::from_str(&payload)
            .map_err(|error| format!("Le document Visuels du script est illisible : {error}"))?;
        if document.project_id != project_id {
            return Err("Le document Visuels du script appartient à un autre projet.".into());
        }
        if document.composition_id.is_none() && !stored_composition_id.trim().is_empty() {
            document.composition_id = Some(stored_composition_id);
        }
        document.revision = u64::try_from(revision)
            .map_err(|_| "La révision de Visuels du script est invalide.")?;
        document.validate()?;
        Ok(Some(document))
    }

    pub fn save_script_visual_document(
        &mut self,
        document: &ScriptVisualDocument,
    ) -> Result<ScriptVisualDocument, String> {
        let (saved, _, _) = self.save_script_visual_document_inner(document, None)?;
        saved.ok_or_else(|| "Le document Visuels du script n’a pas été enregistré.".to_owned())
    }

    pub fn find_script_visual_agent_import(
        &self,
        project_id: &str,
        request_id: &str,
        request_sha256: &str,
    ) -> Result<Option<(String, u64)>, String> {
        validate_script_visual_agent_request(request_id, request_sha256)?;
        self.active_project(project_id)?;
        let existing = self
            .database
            .connection
            .query_row(
                "SELECT request_sha256, document_id, resulting_revision FROM studio_script_visual_agent_imports
                 WHERE project_id = ?1 AND request_id = ?2",
                params![project_id, request_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de lire le reçu d’import agent : {error}"))?;
        match existing {
            None => Ok(None),
            Some((stored_hash, document_id, revision))
                if stored_hash.eq_ignore_ascii_case(request_sha256) =>
            {
                u64::try_from(revision)
                    .map(|revision| Some((document_id, revision)))
                    .map_err(|_| "La révision du reçu d’import agent est invalide.".to_owned())
            }
            Some(_) => Err(
                "Cet identifiant request_id a déjà été utilisé avec un contenu différent.".into(),
            ),
        }
    }

    pub fn save_script_visual_document_agent_import(
        &mut self,
        document: &ScriptVisualDocument,
        request_id: &str,
        request_sha256: &str,
    ) -> Result<(u64, bool), String> {
        validate_script_visual_agent_request(request_id, request_sha256)?;
        let (_, revision, replayed) =
            self.save_script_visual_document_inner(document, Some((request_id, request_sha256)))?;
        Ok((revision, replayed))
    }

    fn save_script_visual_document_inner(
        &mut self,
        document: &ScriptVisualDocument,
        agent_request: Option<(&str, &str)>,
    ) -> Result<(Option<ScriptVisualDocument>, u64, bool), String> {
        document.validate()?;
        let project = self.active_project(&document.project_id)?;
        if project.archived {
            return Err(
                "Visuels du script ne peut pas être modifié dans un projet archivé.".into(),
            );
        }
        let transaction = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de verrouiller Visuels du script : {error}"))?;
        if let Some((request_id, request_sha256)) = agent_request {
            let existing = transaction
                .query_row(
                    "SELECT request_sha256, document_id, resulting_revision
                     FROM studio_script_visual_agent_imports
                     WHERE project_id = ?1 AND request_id = ?2",
                    params![document.project_id, request_id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de vérifier l’idempotence de l’import : {error}")
                })?;
            if let Some((stored_hash, stored_document_id, revision)) = existing {
                if !stored_hash.eq_ignore_ascii_case(request_sha256) {
                    return Err(
                        "Cet identifiant request_id a déjà été utilisé avec un contenu différent."
                            .into(),
                    );
                }
                if stored_document_id != document.document_id {
                    return Err(
                        "Le reçu request_id appartient à un autre document Visuels du script."
                            .into(),
                    );
                }
                let revision = u64::try_from(revision)
                    .map_err(|_| "La révision du reçu d’import agent est invalide.")?;
                transaction.commit().map_err(|error| {
                    format!("Impossible de confirmer la reprise idempotente : {error}")
                })?;
                return Ok((None, revision, true));
            }
        }
        let comp_key = document
            .composition_id
            .as_deref()
            .map(str::trim)
            .unwrap_or("");
        let current = if document.revision == 0 {
            transaction
                .query_row(
                    "SELECT document_id, revision FROM studio_script_visual_documents
                     WHERE project_id = ?1 AND composition_id = ?2",
                    params![&document.project_id, comp_key],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
                )
                .optional()
                .map_err(|error| format!("Impossible de vérifier la révision du document : {error}"))?
        } else {
            transaction
                .query_row(
                    "SELECT document_id, revision FROM studio_script_visual_documents
                     WHERE project_id = ?1 AND document_id = ?2",
                    params![&document.project_id, &document.document_id],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
                )
                .optional()
                .map_err(|error| format!("Impossible de vérifier la révision du document : {error}"))?
        };

        let next_revision = match current {
            None if document.revision == 0 => 1_i64,
            None => {
                return Err(
                    "Le document Visuels du script a été supprimé ou son brouillon est périmé."
                        .into(),
                );
            }
            Some((stored_id, _)) if stored_id != document.document_id => {
                return Err(
                    "Un autre document Visuels du script a remplacé celui-ci. Recharge le projet."
                        .into(),
                );
            }
            Some((_, revision)) if u64::try_from(revision).ok() == Some(document.revision) => {
                revision.checked_add(1).ok_or(
                    "La révision de Visuels du script a dépassé la limite prise en charge.",
                )?
            }
            Some(_) => {
                return Err("Visuels du script a été modifié ailleurs. Recharge le document avant de continuer.".into());
            }
        };

        let mut saved = document.clone();
        saved.revision = u64::try_from(next_revision)
            .map_err(|_| "La révision de Visuels du script a dépassé la limite prise en charge.")?;
        saved.updated_at_ms = super::script_visuals::now_ms();
        let payload = serde_json::to_string(&saved)
            .map_err(|error| format!("Impossible de préparer Visuels du script : {error}"))?;
        validate_script_visual_document_size(payload.len(), MAX_SCRIPT_VISUAL_DOCUMENT_BYTES)?;
        if document.revision == 0 {
            transaction
                .execute(
                    "INSERT INTO studio_script_visual_documents
                       (project_id, document_id, composition_id, revision, payload_json, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![
                        saved.project_id,
                        saved.document_id,
                        comp_key,
                        next_revision,
                        payload,
                        saved.created_at_ms,
                        saved.updated_at_ms
                    ],
                )
                .map_err(|error| format!("Impossible d’enregistrer Visuels du script : {error}"))?;
        } else {
            let changed = transaction
                .execute(
                    "UPDATE studio_script_visual_documents
                     SET composition_id = ?7, revision = ?3, payload_json = ?4, updated_at_ms = ?5
                     WHERE project_id = ?1 AND document_id = ?2 AND revision = ?6",
                    params![
                        saved.project_id,
                        saved.document_id,
                        next_revision,
                        payload,
                        saved.updated_at_ms,
                        i64::try_from(document.revision)
                            .map_err(|_| "La révision de Visuels du script est invalide.")?,
                        comp_key
                    ],
                )
                .map_err(|error| format!("Impossible d’enregistrer les modifications : {error}"))?;
            if changed != 1 {
                return Err("Visuels du script a été modifié ailleurs. Recharge le document avant de continuer.".into());
            }
        }
        if let Some((request_id, request_sha256)) = agent_request {
            transaction
                .execute(
                    "INSERT INTO studio_script_visual_agent_imports
                       (project_id, request_id, request_sha256, document_id, resulting_revision, committed_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        saved.project_id,
                        request_id,
                        request_sha256.to_ascii_lowercase(),
                        saved.document_id,
                        next_revision,
                        saved.updated_at_ms
                    ],
                )
                .map_err(|error| format!("Impossible d’enregistrer le reçu d’import agent : {error}"))?;
        }
        let saved_revision = u64::try_from(next_revision)
            .map_err(|_| "La révision de Visuels du script est invalide.")?;
        transaction
            .commit()
            .map_err(|error| format!("Impossible de valider Visuels du script : {error}"))?;
        Ok((Some(saved), saved_revision, false))
    }

    pub fn load_script_visual_transfer_receipt(
        &self,
        project_id: &str,
        document_id: &str,
        placement_id: &str,
    ) -> Result<Option<ScriptVisualTransferReceipt>, String> {
        self.active_project(project_id)?;
        let payload = self
            .database
            .connection
            .query_row(
                "SELECT operation_id, receipt_json FROM studio_script_visual_transfers
                 WHERE project_id = ?1 AND document_id = ?2 AND placement_id = ?3
                 ORDER BY committed_at_ms DESC, operation_id DESC LIMIT 1",
                params![project_id, document_id, placement_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire le reçu de transfert : {error}"))?;
        payload
            .map(|(operation_id, payload)| {
                let mut receipt: ScriptVisualTransferReceipt = serde_json::from_str(&payload)
                    .map_err(|error| format!("Le reçu de transfert est illisible : {error}"))?;
                if receipt.operation_id.is_empty() {
                    receipt.operation_id = operation_id;
                }
                receipt.validate_for(project_id, document_id, placement_id)?;
                Ok(receipt)
            })
            .transpose()
    }

    pub fn load_script_visual_transfer_receipt_by_operation_id(
        &self,
        operation_id: &str,
    ) -> Result<Option<ScriptVisualTransferReceipt>, String> {
        let project_id = self
            .database
            .connection
            .query_row(
                "SELECT project_id FROM studio_script_visual_transfers WHERE operation_id = ?1",
                [operation_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de chercher le reçu de transfert : {error}"))?;
        let Some(project_id) = project_id else {
            return Ok(None);
        };
        self.active_project(&project_id)?;
        let row = self
            .database
            .connection
            .query_row(
                "SELECT document_id, placement_id, receipt_json FROM studio_script_visual_transfers
                 WHERE operation_id = ?1",
                [operation_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| format!("Impossible de lire le reçu de transfert : {error}"))?;
        row.map(|(document_id, placement_id, payload)| {
            let mut receipt: ScriptVisualTransferReceipt = serde_json::from_str(&payload)
                .map_err(|error| format!("Le reçu de transfert est illisible : {error}"))?;
            if receipt.operation_id.is_empty() {
                receipt.operation_id = operation_id.to_owned();
            }
            receipt.validate_for(&project_id, &document_id, &placement_id)?;
            Ok(receipt)
        })
        .transpose()
    }

    pub fn list_script_visual_transfer_receipts(
        &self,
        project_id: &str,
        document_id: &str,
    ) -> Result<Vec<ScriptVisualTransferReceipt>, String> {
        self.active_project(project_id)?;
        let read_snapshot = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(|error| {
                format!("Impossible de verrouiller la lecture des reçus de transfert : {error}")
            })?;
        let mut receipts = Vec::new();
        let mut cursor = None;
        loop {
            let page = self.list_script_visual_transfer_receipt_page(
                project_id,
                document_id,
                cursor.as_ref(),
                TRANSFER_HISTORY_PAGE_SIZE,
            )?;
            receipts.extend(page.items);
            match page.next_cursor {
                Some(next_cursor) => cursor = Some(next_cursor),
                None => break,
            }
        }
        receipts.sort_by(|left, right| {
            left.committed_at_ms
                .cmp(&right.committed_at_ms)
                .then_with(|| left.placement_id.cmp(&right.placement_id))
                .then_with(|| left.operation_id.cmp(&right.operation_id))
        });
        read_snapshot.commit().map_err(|error| {
            format!("Impossible de terminer la lecture des reçus de transfert : {error}")
        })?;
        Ok(receipts)
    }

    /// Reads one immutable keyset page of the complete transfer receipt history.
    pub fn list_script_visual_transfer_receipt_page(
        &self,
        project_id: &str,
        document_id: &str,
        after: Option<&ScriptVisualTransferReceiptCursor>,
        limit: usize,
    ) -> Result<ScriptVisualTransferReceiptPage, String> {
        self.active_project(project_id)?;
        validate_transfer_history_page_request(
            after.map(|cursor| cursor.operation_id.as_str()),
            limit,
        )?;
        let query_limit = i64::try_from(limit.saturating_add(1))
            .map_err(|_| "La taille de page des reçus est invalide.".to_owned())?;
        let maximum_payload_bytes = i64::try_from(MAX_TRANSFER_HISTORY_ROW_BYTES)
            .map_err(|_| "La limite des reçus est invalide.".to_owned())?;
        let (after_time, after_id) = after
            .map(|cursor| {
                (
                    Some(cursor.committed_at_ms),
                    Some(cursor.operation_id.as_str()),
                )
            })
            .unwrap_or((None, None));
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT operation_id, committed_at_ms, length(CAST(receipt_json AS BLOB)),
                        CASE WHEN length(CAST(receipt_json AS BLOB)) <= ?6
                             THEN receipt_json ELSE NULL END
                 FROM studio_script_visual_transfers
                 WHERE project_id = ?1 AND document_id = ?2
                   AND (?3 IS NULL OR committed_at_ms < ?3
                        OR (committed_at_ms = ?3 AND operation_id < ?4))
                 ORDER BY committed_at_ms DESC, operation_id DESC
                 LIMIT ?5",
            )
            .map_err(|error| format!("Impossible de préparer une page des reçus : {error}"))?;
        let rows = statement
            .query_map(
                params![
                    project_id,
                    document_id,
                    after_time,
                    after_id,
                    query_limit,
                    maximum_payload_bytes
                ],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, Option<String>>(3)?,
                    ))
                },
            )
            .map_err(|error| format!("Impossible de lire une page des reçus : {error}"))?;
        let mut items = Vec::with_capacity(limit);
        let mut last_cursor = None;
        let mut total_bytes = 0usize;
        let mut has_more = false;
        for row in rows {
            let (operation_id, committed_at_ms, payload_bytes, payload) =
                row.map_err(|error| format!("Impossible de lire un reçu de la page : {error}"))?;
            if items.len() == limit {
                has_more = true;
                break;
            }
            let payload_bytes = usize::try_from(payload_bytes)
                .map_err(|_| "La taille d’un reçu enregistré est invalide.".to_owned())?;
            validate_transfer_history_row_size(payload_bytes, MAX_TRANSFER_HISTORY_ROW_BYTES)?;
            if !items.is_empty()
                && total_bytes.saturating_add(payload_bytes) > MAX_TRANSFER_HISTORY_PAGE_BYTES
            {
                has_more = true;
                break;
            }
            let payload = payload.ok_or_else(|| {
                format!("Le reçu de transfert {operation_id} dépasse la limite de lecture.")
            })?;
            let mut receipt: ScriptVisualTransferReceipt = serde_json::from_str(&payload)
                .map_err(|error| format!("Un reçu de transfert est illisible : {error}"))?;
            if receipt.operation_id.is_empty() {
                receipt.operation_id = operation_id.clone();
            }
            receipt.validate_for(project_id, document_id, &receipt.placement_id)?;
            total_bytes = total_bytes.saturating_add(payload_bytes);
            last_cursor = Some(ScriptVisualTransferReceiptCursor {
                committed_at_ms,
                operation_id,
            });
            items.push(receipt);
        }
        Ok(ScriptVisualTransferReceiptPage {
            items,
            next_cursor: has_more.then_some(last_cursor).flatten(),
        })
    }

    pub fn list_script_visual_transfer_operations(
        &self,
        project_id: &str,
        document_id: &str,
    ) -> Result<Vec<ScriptVisualTransferOperation>, String> {
        self.active_project(project_id)?;
        let read_snapshot = self
            .database
            .connection
            .unchecked_transaction()
            .map_err(|error| {
                format!(
                    "Impossible de verrouiller la lecture des opérations de transfert : {error}"
                )
            })?;
        let mut operations = Vec::new();
        let mut operation_ids = HashSet::new();
        let mut recoverable_cursor = None;
        loop {
            let page = self.list_script_visual_transfer_recoverable_operation_page(
                project_id,
                document_id,
                recoverable_cursor.as_ref(),
                TRANSFER_HISTORY_PAGE_SIZE,
            )?;
            for operation in page.items {
                if operation_ids.insert(operation.operation_id.clone()) {
                    operations.push(operation);
                }
            }
            match page.next_cursor {
                Some(next_cursor) => recoverable_cursor = Some(next_cursor),
                None => break,
            }
        }
        let mut cursor = None;
        loop {
            let page = self.list_script_visual_transfer_operation_page(
                project_id,
                document_id,
                cursor.as_ref(),
                TRANSFER_HISTORY_PAGE_SIZE,
            )?;
            for operation in page.items {
                if operation_ids.insert(operation.operation_id.clone()) {
                    operations.push(operation);
                }
            }
            match page.next_cursor {
                Some(next_cursor) => cursor = Some(next_cursor),
                None => break,
            }
        }
        // Keep the legacy ordering by the database's mutable update timestamp.
        operations.sort_by(|left, right| {
            left.updated_at_ms
                .cmp(&right.updated_at_ms)
                .then_with(|| left.operation_id.cmp(&right.operation_id))
        });
        read_snapshot.commit().map_err(|error| {
            format!("Impossible de terminer la lecture des opérations de transfert : {error}")
        })?;
        Ok(operations)
    }

    /// Reads a page of operation history. Recovery-critical rows have a separate page API so a
    /// caller can surface them before displaying the archive.
    pub fn list_script_visual_transfer_operation_page(
        &self,
        project_id: &str,
        document_id: &str,
        after: Option<&ScriptVisualTransferOperationCursor>,
        limit: usize,
    ) -> Result<ScriptVisualTransferOperationPage, String> {
        self.list_transfer_operation_page(project_id, document_id, after, limit, false)
    }

    pub fn list_script_visual_transfer_recoverable_operation_page(
        &self,
        project_id: &str,
        document_id: &str,
        after: Option<&ScriptVisualTransferOperationCursor>,
        limit: usize,
    ) -> Result<ScriptVisualTransferOperationPage, String> {
        self.list_transfer_operation_page(project_id, document_id, after, limit, true)
    }

    fn list_transfer_operation_page(
        &self,
        project_id: &str,
        document_id: &str,
        after: Option<&ScriptVisualTransferOperationCursor>,
        limit: usize,
        recoverable_only: bool,
    ) -> Result<ScriptVisualTransferOperationPage, String> {
        self.active_project(project_id)?;
        validate_transfer_history_page_request(
            after.map(|cursor| cursor.operation_id.as_str()),
            limit,
        )?;
        let query_limit = i64::try_from(limit.saturating_add(1))
            .map_err(|_| "La taille de page des opérations est invalide.".to_owned())?;
        let maximum_payload_bytes = i64::try_from(MAX_TRANSFER_HISTORY_ROW_BYTES)
            .map_err(|_| "La limite des opérations est invalide.".to_owned())?;
        let (after_time, after_id) = after
            .map(|cursor| {
                (
                    Some(cursor.created_at_ms),
                    Some(cursor.operation_id.as_str()),
                )
            })
            .unwrap_or((None, None));
        let recoverable_filter = if recoverable_only {
            "AND (status IN ('prepared','reconcile') OR
                  (status IN ('committed','undone') AND NOT EXISTS (
                    SELECT 1 FROM studio_script_visual_transfers receipt
                    WHERE receipt.operation_id = studio_script_visual_transfer_operations.operation_id
                  )))"
        } else {
            ""
        };
        let sql = format!(
            "SELECT operation_id, request_sha256, reserved_asset_id, status, created_at_ms,
                    updated_at_ms, length(CAST(operation_json AS BLOB)),
                    CASE WHEN length(CAST(operation_json AS BLOB)) <= ?6
                         THEN operation_json ELSE NULL END,
                    worker_pid, worker_token
             FROM studio_script_visual_transfer_operations
             WHERE project_id = ?1 AND document_id = ?2
               AND (?3 IS NULL OR created_at_ms < ?3
                    OR (created_at_ms = ?3 AND operation_id < ?4))
               {recoverable_filter}
             ORDER BY created_at_ms DESC, operation_id DESC
             LIMIT ?5"
        );
        let mut statement =
            self.database.connection.prepare(&sql).map_err(|error| {
                format!("Impossible de préparer une page des opérations : {error}")
            })?;
        let rows = statement
            .query_map(
                params![
                    project_id,
                    document_id,
                    after_time,
                    after_id,
                    query_limit,
                    maximum_payload_bytes
                ],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, i64>(5)?,
                        row.get::<_, i64>(6)?,
                        row.get::<_, Option<String>>(7)?,
                        row.get::<_, Option<u32>>(8)?,
                        row.get::<_, Option<String>>(9)?,
                    ))
                },
            )
            .map_err(|error| format!("Impossible de lire une page des opérations : {error}"))?;
        let mut items = Vec::with_capacity(limit);
        let mut last_cursor = None;
        let mut total_bytes = 0usize;
        let mut has_more = false;
        for row in rows {
            let (
                operation_id,
                request_sha256,
                reserved_asset_id,
                status,
                created_at_ms,
                updated_at_ms,
                payload_bytes,
                payload,
                worker_pid,
                worker_token,
            ) = row.map_err(|error| {
                format!("Impossible de lire une opération de la page : {error}")
            })?;
            if items.len() == limit {
                has_more = true;
                break;
            }
            let payload_bytes = usize::try_from(payload_bytes)
                .map_err(|_| "La taille d’une opération enregistrée est invalide.".to_owned())?;
            validate_transfer_history_row_size(payload_bytes, MAX_TRANSFER_HISTORY_ROW_BYTES)?;
            if !items.is_empty()
                && total_bytes.saturating_add(payload_bytes) > MAX_TRANSFER_HISTORY_PAGE_BYTES
            {
                has_more = true;
                break;
            }
            let payload = payload.ok_or_else(|| {
                format!("L’opération {operation_id} dépasse la limite de lecture.")
            })?;
            let mut operation: ScriptVisualTransferOperation = serde_json::from_str(&payload)
                .map_err(|error| format!("Une opération de transfert est illisible : {error}"))?;
            hydrate_operation(
                &mut operation,
                &operation_id,
                &request_sha256,
                &reserved_asset_id,
                &status,
            );
            operation.created_at_ms = created_at_ms;
            operation.updated_at_ms = updated_at_ms;
            operation.worker_pid = worker_pid;
            operation.worker_token = worker_token;
            operation.validate_for(project_id, document_id)?;
            total_bytes = total_bytes.saturating_add(payload_bytes);
            last_cursor = Some(ScriptVisualTransferOperationCursor {
                created_at_ms,
                operation_id,
            });
            items.push(operation);
        }
        Ok(ScriptVisualTransferOperationPage {
            items,
            next_cursor: has_more.then_some(last_cursor).flatten(),
        })
    }

    pub fn load_script_visual_transfer_operation(
        &self,
        operation_id: &str,
    ) -> Result<Option<ScriptVisualTransferOperation>, String> {
        let row = self
            .database
            .connection
            .query_row(
                "SELECT project_id, document_id, request_sha256, reserved_asset_id, status,
                        operation_json, worker_pid, worker_token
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
                        row.get::<_, Option<u32>>(6)?,
                        row.get::<_, Option<String>>(7)?,
                    ))
                },
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de chercher l’opération de transfert : {error}")
            })?;
        row.map(
            |(
                project_id,
                document_id,
                request_sha256,
                asset_id,
                status,
                payload,
                worker_pid,
                worker_token,
            )| {
                self.active_project(&project_id)?;
                let mut operation: ScriptVisualTransferOperation = serde_json::from_str(&payload)
                    .map_err(|error| {
                    format!("L’opération de transfert est illisible : {error}")
                })?;
                hydrate_operation(
                    &mut operation,
                    operation_id,
                    &request_sha256,
                    &asset_id,
                    &status,
                );
                operation.worker_pid = worker_pid;
                operation.worker_token = worker_token;
                operation.validate_for(&project_id, &document_id)?;
                Ok(operation)
            },
        )
        .transpose()
    }

    pub(crate) fn reserve_script_visual_transfer_operation(
        &mut self,
        proposed: &ScriptVisualTransferOperation,
    ) -> Result<ScriptVisualTransferOperation, String> {
        let request = &proposed.request;
        self.active_project(&request.project_id)?;
        if proposed.schema_version != SCRIPT_VISUAL_TRANSFER_OPERATION_SCHEMA_VERSION
            || proposed.operation_id.trim().is_empty()
            || proposed.request_sha256.is_empty()
            || proposed.candidate_snapshot.is_none()
            || proposed.provenance.is_none()
        {
            return Err("L’opération de transfert n’a pas figé son intention complète.".into());
        }
        proposed.validate_for(&request.project_id, &request.document_id)?;
        let transaction = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller la reprise du transfert : {error}")
            })?;
        let document = transaction
            .query_row(
                "SELECT document_id, revision FROM studio_script_visual_documents
                 WHERE project_id = ?1 AND document_id = ?2",
                params![&request.project_id, &request.document_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier le document avant la reprise : {error}"))?
            .ok_or("Le document Visuels du script n’existe plus.")?;
        if document.0 != request.document_id
            || u64::try_from(document.1).ok() != Some(request.document_revision)
        {
            return Err("Le document a changé depuis la préparation du transfert. Recharge-le avant de reprendre.".into());
        }
        let prior_receipt = transaction
            .query_row(
                "SELECT operation_id FROM studio_script_visual_transfers
                 WHERE project_id = ?1 AND document_id = ?2 AND placement_id = ?3
                 ORDER BY committed_at_ms DESC LIMIT 1",
                params![
                    request.project_id,
                    request.document_id,
                    request.placement_id
                ],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(|error| format!("Impossible de revérifier le reçu du placement : {error}"))?;
        if let Some(operation_id) = prior_receipt {
            return Err(format!(
                "Ce placement a déjà un reçu (opération {}). Crée un nouveau placement pour tout autre envoi.",
                operation_id
            ));
        }
        let target = transaction
            .query_row(
                "SELECT project_id, revision FROM studio_compositions WHERE composition_id = ?1",
                [&request.composition_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier le montage cible : {error}"))?
            .ok_or("Le montage cible n’existe plus.")?;
        if target.0 != request.project_id
            || u64::try_from(target.1).ok() != Some(request.composition_revision)
        {
            return Err("Le montage cible a changé depuis la préparation du transfert. Recharge-le avant de reprendre.".into());
        }

        let unresolved: Option<(String, String)> = transaction
            .query_row(
                "SELECT operation_id, status FROM studio_script_visual_transfer_operations
                 WHERE project_id = ?1 AND document_id = ?2 AND placement_id = ?3
                   AND (status IN ('reconcile','in_progress')
                     OR (status = 'committed' AND NOT EXISTS (
                       SELECT 1 FROM studio_script_visual_transfers receipt
                       WHERE receipt.operation_id = studio_script_visual_transfer_operations.operation_id
                     )))
                 ORDER BY updated_at_ms DESC LIMIT 1",
                params![
                    request.project_id,
                    request.document_id,
                    request.placement_id
                ],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|error| {
                format!("Impossible de vérifier les opérations à réconcilier : {error}")
            })?;
        if unresolved.is_some() {
            return Err("Une opération antérieure de ce placement est à réconcilier. Aucune nouvelle insertion n’est autorisée avant sa résolution.".into());
        }

        let existing = transaction
            .query_row(
                "SELECT operation_id, request_sha256, reserved_asset_id, status, operation_json,
                        worker_pid, worker_token
                 FROM studio_script_visual_transfer_operations
                 WHERE project_id = ?1 AND document_id = ?2 AND placement_id = ?3 AND status = 'prepared'",
                params![request.project_id, request.document_id, request.placement_id],
                |row| Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<u32>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                )),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier l’envoi préparé : {error}"))?;
        if let Some((
            operation_id,
            request_sha256,
            asset_id,
            status,
            payload,
            worker_pid,
            worker_token,
        )) = existing
        {
            let mut operation: ScriptVisualTransferOperation = serde_json::from_str(&payload)
                .map_err(|error| format!("L’envoi préparé est illisible : {error}"))?;
            hydrate_operation(
                &mut operation,
                &operation_id,
                &request_sha256,
                &asset_id,
                &status,
            );
            operation.worker_pid = worker_pid;
            operation.worker_token = worker_token.clone();
            operation.validate_for(&request.project_id, &request.document_id)?;
            if operation.request_sha256 != proposed.request_sha256 {
                return Err("Un envoi interrompu existe pour ce placement avec une autre destination ou un autre minutage. Annule cet envoi avant de créer un nouveau placement.".into());
            }
            if operation.worker_is_alive() {
                return Err("Cet envoi est déjà en cours dans une autre fenêtre. Attends sa fin puis recharge son reçu.".into());
            }
            operation.worker_pid = Some(std::process::id());
            operation.worker_token = Some(uuid::Uuid::new_v4().to_string());
            operation.updated_at_ms = super::script_visuals::now_ms();
            let updated_payload = serde_json::to_string(&operation)
                .map_err(|error| format!("Impossible de réserver l’envoi préparé : {error}"))?;
            let changed = transaction
                .execute(
                    "UPDATE studio_script_visual_transfer_operations
                     SET worker_pid = ?2, worker_token = ?3, updated_at_ms = ?4, operation_json = ?5
                     WHERE operation_id = ?1 AND status = 'prepared'",
                    params![
                        operation.operation_id,
                        operation.worker_pid,
                        operation.worker_token,
                        operation.updated_at_ms,
                        updated_payload
                    ],
                )
                .map_err(|error| format!("Impossible de réserver l’envoi préparé : {error}"))?;
            if changed != 1 {
                return Err("L’envoi préparé a changé avant sa reprise.".into());
            }
            let token = operation
                .worker_token
                .clone()
                .ok_or("La reprise n’a pas réservé son jeton de worker.")?;
            register_local_transfer_worker(&operation.operation_id, &token);
            if let Err(error) = transaction.commit() {
                unregister_local_transfer_worker(&operation.operation_id, &token);
                return Err(format!(
                    "Impossible de valider la reprise du transfert : {error}"
                ));
            }
            return Ok(operation);
        }
        let mut operation = proposed.clone();
        operation.worker_pid = Some(std::process::id());
        operation.worker_token = Some(uuid::Uuid::new_v4().to_string());
        operation.updated_at_ms = super::script_visuals::now_ms();
        let payload = serde_json::to_string(&operation)
            .map_err(|error| format!("Impossible de figer l’intention du transfert : {error}"))?;
        transaction
            .execute(
                "INSERT INTO studio_script_visual_transfer_operations
                   (operation_id, placement_id, project_id, document_id, target_composition_id,
                    request_json, request_sha256, reserved_asset_id, reserved_clip_id,
                    status, created_at_ms, updated_at_ms, operation_json, worker_pid, worker_token)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'prepared', ?10, ?11, ?12, ?13, ?14)",
                params![
                    operation.operation_id,
                    operation.placement_id,
                    operation.project_id,
                    operation.document_id,
                    request.composition_id,
                    serde_json::to_string(request)
                        .map_err(|error| format!("Impossible de figer la demande : {error}"))?,
                    operation.request_sha256,
                    operation.reserved_asset_id,
                    operation.reserved_clip_id,
                    operation.created_at_ms,
                    operation.updated_at_ms,
                    payload,
                    operation.worker_pid,
                    operation.worker_token
                ],
            )
            .map_err(|error| {
                format!("Impossible d’enregistrer l’intention du transfert : {error}")
            })?;
        let token = operation
            .worker_token
            .clone()
            .ok_or("L’opération n’a pas réservé son jeton de worker.")?;
        register_local_transfer_worker(&operation.operation_id, &token);
        if let Err(error) = transaction.commit() {
            unregister_local_transfer_worker(&operation.operation_id, &token);
            return Err(format!(
                "Impossible de valider l’intention du transfert : {error}"
            ));
        }
        Ok(operation)
    }
}

pub(crate) fn hydrate_operation(
    operation: &mut ScriptVisualTransferOperation,
    operation_id: &str,
    request_sha256: &str,
    reserved_asset_id: &str,
    status: &str,
) {
    if operation.operation_id.is_empty() {
        operation.operation_id = operation_id.to_owned();
    }
    if operation.request_sha256.is_empty() && !request_sha256.is_empty() {
        operation.request_sha256 = request_sha256.to_owned();
    }
    if operation.reserved_asset_id.is_empty() {
        operation.reserved_asset_id = reserved_asset_id.to_owned();
    }
    operation.status = match status {
        "prepared" => ScriptVisualTransferOperationStatus::Prepared,
        "committed" => ScriptVisualTransferOperationStatus::Committed,
        "cancelled" => ScriptVisualTransferOperationStatus::Cancelled,
        "undone" => ScriptVisualTransferOperationStatus::Undone,
        _ => ScriptVisualTransferOperationStatus::Reconcile,
    };
}

pub(crate) fn record_transfer_receipt(
    transaction: &Transaction<'_>,
    receipt: &ScriptVisualTransferReceipt,
) -> Result<(), String> {
    receipt.validate_for(
        &receipt.project_id,
        &receipt.document_id,
        &receipt.placement_id,
    )?;
    let payload = serde_json::to_string(receipt)
        .map_err(|error| format!("Impossible de préparer le reçu de transfert : {error}"))?;
    let operation_row = transaction
        .query_row(
            "SELECT request_sha256, reserved_asset_id, reserved_clip_id, status, operation_json
             FROM studio_script_visual_transfer_operations
             WHERE operation_id = ?1 AND project_id = ?2 AND document_id = ?3
               AND placement_id = ?4 AND status = 'prepared'",
            params![
                receipt.operation_id,
                receipt.project_id,
                receipt.document_id,
                receipt.placement_id
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            },
        )
        .optional()
        .map_err(|error| format!("Impossible de vérifier l’intention du transfert : {error}"))?;
    let Some((request_sha256, reserved_asset_id, reserved_clip_id, status, operation_payload)) =
        operation_row
    else {
        return Err(
            "L’intention durable du transfert est absente ou n’est plus reprenable.".into(),
        );
    };
    let mut operation: ScriptVisualTransferOperation = serde_json::from_str(&operation_payload)
        .map_err(|error| format!("L’intention du transfert est illisible : {error}"))?;
    hydrate_operation(
        &mut operation,
        &receipt.operation_id,
        &request_sha256,
        &reserved_asset_id,
        &status,
    );
    if operation.request_sha256 != receipt.request_sha256
        || operation.reserved_asset_id != receipt.asset_id
        || operation.reserved_clip_id != receipt.clip_id
        || operation.request
            != receipt
                .request_snapshot
                .clone()
                .unwrap_or(operation.request.clone())
        || operation.provenance != receipt.provenance
        || operation.applied_start_us != receipt.placement_start_us
        || operation.applied_end_us != receipt.placement_end_us
        || operation.applied_source_in_us != receipt.source_in_us
        || reserved_clip_id != receipt.clip_id
    {
        return Err("Le reçu ne correspond pas à l’intention et aux identifiants réservés.".into());
    }
    let existing_placement_receipt = transaction
        .query_row(
            "SELECT operation_id FROM studio_script_visual_transfers
             WHERE project_id = ?1 AND document_id = ?2 AND placement_id = ?3
             LIMIT 1",
            params![
                receipt.project_id,
                receipt.document_id,
                receipt.placement_id
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| {
            format!("Impossible de vérifier les reçus antérieurs du placement : {error}")
        })?;
    if let Some(operation_id) = existing_placement_receipt {
        return Err(format!(
            "Un reçu existe déjà pour ce placement (opération {}). La seconde insertion a été annulée.",
            operation_id
        ));
    }
    transaction
        .execute(
            "INSERT INTO studio_script_visual_transfers
               (operation_id, placement_id, project_id, document_id, target_composition_id,
                target_composition_revision, receipt_json, committed_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                receipt.operation_id,
                receipt.placement_id,
                receipt.project_id,
                receipt.document_id,
                receipt.composition_id,
                i64::try_from(receipt.composition_revision_after)
                    .map_err(|_| "La révision du reçu de transfert est invalide.")?,
                payload,
                receipt.committed_at_ms
            ],
        )
        .map_err(|error| format!("Impossible d’enregistrer le reçu du transfert : {error}"))?;
    operation.status = ScriptVisualTransferOperationStatus::Committed;
    operation.worker_pid = None;
    operation.worker_token = None;
    operation.updated_at_ms = receipt.committed_at_ms;
    let updated_payload = serde_json::to_string(&operation)
        .map_err(|error| format!("Impossible de terminer l’intention du transfert : {error}"))?;
    let changed = transaction
        .execute(
            "UPDATE studio_script_visual_transfer_operations
             SET status = 'committed', updated_at_ms = ?4, operation_json = ?5,
                 worker_pid = NULL, worker_token = NULL
             WHERE operation_id = ?1 AND project_id = ?2 AND document_id = ?3 AND status = 'prepared'",
            params![receipt.operation_id, receipt.project_id, receipt.document_id, operation.updated_at_ms, updated_payload],
        )
        .map_err(|error| format!("Impossible de valider l’opération du transfert : {error}"))?;
    if changed != 1 {
        return Err("L’opération n’est plus préparée; le transfert est annulé.".into());
    }
    Ok(())
}

pub(crate) fn is_transfer_worker_alive(process_id: u32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{GetExitCodeProcess, OpenProcess},
        };
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        const STILL_ACTIVE: u32 = 259;
        // SAFETY: The process handle is opened for query-only access and closed below.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
            if handle.is_null() {
                return false;
            }
            let mut exit_code = 0u32;
            let alive =
                GetExitCodeProcess(handle, &mut exit_code) != 0 && exit_code == STILL_ACTIVE;
            CloseHandle(handle);
            alive
        }
    }
    #[cfg(unix)]
    {
        std::path::Path::new(&format!("/proc/{process_id}")).exists()
    }
    #[cfg(not(any(windows, unix)))]
    {
        let _ = process_id;
        false
    }
}

#[cfg(test)]
mod agent_import_tests {
    use super::*;
    use crate::editing_studio::{
        Composition, ScriptVisualCandidate, ScriptVisualOrigin, ScriptVisualRecommendationRole,
        VisualCandidateKind,
    };

    fn store_with_project(root: &std::path::Path) -> StudioStore {
        let database = crate::storage::Database::open_at(root).unwrap();
        database
            .connection
            .execute(
                "INSERT INTO project_registry
                   (folder_id, project_id, title, draft_id, archived, link_status,
                    observed_capcut_title, link_issue, source_fingerprint, updated_at_ms)
                 VALUES ('00000001', 'agent-import-fixture', 'Fixture', NULL, 0, 'verified', NULL, NULL, 'fixture', 1)",
                [],
            )
            .unwrap();
        StudioStore {
            database,
            desktop_root: root.to_path_buf(),
            canonical_project_root: None,
        }
    }

    #[test]
    fn receipt_history_pages_use_timestamp_and_id_without_skipping_rows() {
        let root = std::env::temp_dir().join(format!(
            "track-content-transfer-receipt-pages-{}",
            uuid::Uuid::new_v4()
        ));
        let mut store = store_with_project(&root);
        let mut document = ScriptVisualDocument::new("agent-import-fixture");
        document = store.save_script_visual_document(&document).unwrap();
        let composition_id = uuid::Uuid::new_v4().to_string();
        let mut composition = Composition::blank("agent-import-fixture", "Cible de test");
        composition.composition_id = composition_id.clone();
        store.save_composition(&composition).unwrap();

        let operation_ids = [
            "00000000-0000-4000-8000-000000000001",
            "00000000-0000-4000-8000-000000000002",
            "00000000-0000-4000-8000-000000000003",
        ];
        for (index, operation_id) in operation_ids.iter().enumerate() {
            let receipt = ScriptVisualTransferReceipt {
                schema_version: 2,
                operation_id: (*operation_id).to_owned(),
                request_sha256: String::new(),
                request_snapshot: None,
                provenance: None,
                project_id: "agent-import-fixture".into(),
                document_id: document.document_id.clone(),
                document_revision: document.revision,
                placement_id: format!("00000000-0000-4000-9000-{index:012}"),
                candidate_id: uuid::Uuid::new_v4().to_string(),
                source_sha256: "a".repeat(64),
                placement_start_us: 0,
                placement_end_us: 1_000_000,
                source_in_us: 0,
                timing_basis: VisualTimingBasis::default(),
                composition_id: composition_id.clone(),
                composition_revision_before: 1,
                composition_revision_after: 2,
                track_id: "track-1".into(),
                asset_id: uuid::Uuid::new_v4().to_string(),
                clip_id: uuid::Uuid::new_v4().to_string(),
                committed_at_ms: 100,
            };
            store
                .database
                .connection
                .execute(
                    "INSERT INTO studio_script_visual_transfers
                       (operation_id, placement_id, project_id, document_id,
                        target_composition_id, target_composition_revision,
                        receipt_json, committed_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, 2, ?6, 100)",
                    rusqlite::params![
                        operation_id,
                        receipt.placement_id,
                        receipt.project_id,
                        receipt.document_id,
                        composition_id,
                        serde_json::to_string(&receipt).unwrap(),
                    ],
                )
                .unwrap();
        }

        let first = store
            .list_script_visual_transfer_receipt_page(
                "agent-import-fixture",
                &document.document_id,
                None,
                2,
            )
            .unwrap();
        assert_eq!(first.items.len(), 2);
        assert_eq!(first.items[0].operation_id, operation_ids[2]);
        assert_eq!(first.items[1].operation_id, operation_ids[1]);
        let second = store
            .list_script_visual_transfer_receipt_page(
                "agent-import-fixture",
                &document.document_id,
                first.next_cursor.as_ref(),
                2,
            )
            .unwrap();
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.items[0].operation_id, operation_ids[0]);
        assert!(second.next_cursor.is_none());
        let complete_history = store
            .list_script_visual_transfer_receipts("agent-import-fixture", &document.document_id)
            .unwrap();
        assert_eq!(
            complete_history
                .iter()
                .map(|receipt| receipt.operation_id.as_str())
                .collect::<Vec<_>>(),
            operation_ids.to_vec()
        );
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn operation_pages_keep_recovery_rows_separate_from_the_full_archive() {
        let root = std::env::temp_dir().join(format!(
            "track-content-transfer-operation-pages-{}",
            uuid::Uuid::new_v4()
        ));
        let mut store = store_with_project(&root);
        let mut document = ScriptVisualDocument::new("agent-import-fixture");
        document = store.save_script_visual_document(&document).unwrap();
        let composition_id = uuid::Uuid::new_v4().to_string();
        let mut composition = Composition::blank("agent-import-fixture", "Cible de test");
        composition.composition_id = composition_id.clone();
        store.save_composition(&composition).unwrap();

        let operation_data = [
            (
                "00000000-0000-4000-8000-000000000011",
                ScriptVisualTransferOperationStatus::Prepared,
            ),
            (
                "00000000-0000-4000-8000-000000000012",
                ScriptVisualTransferOperationStatus::Cancelled,
            ),
            (
                "00000000-0000-4000-8000-000000000013",
                ScriptVisualTransferOperationStatus::Committed,
            ),
        ];
        for (index, (operation_id, status)) in operation_data.iter().enumerate() {
            let placement_id = format!("00000000-0000-4000-9000-{index:012}");
            let candidate_id = uuid::Uuid::new_v4().to_string();
            let request = ScriptVisualTransferRequest {
                project_id: "agent-import-fixture".into(),
                document_id: document.document_id.clone(),
                document_revision: document.revision,
                placement_id: placement_id.clone(),
                candidate_id,
                source_sha256: "a".repeat(64),
                placement_start_us: 0,
                placement_end_us: 1_000_000,
                source_in_us: 0,
                target_start_us: 0,
                target_end_us: 1_000_000,
                target_source_in_us: 0,
                timing_basis: VisualTimingBasis::default(),
                composition_id: composition_id.clone(),
                composition_revision: 1,
                track_id: "track-1".into(),
            };
            let request_sha256 = "b".repeat(64);
            let operation = ScriptVisualTransferOperation {
                schema_version: SCRIPT_VISUAL_TRANSFER_OPERATION_SCHEMA_VERSION,
                operation_id: (*operation_id).into(),
                project_id: "agent-import-fixture".into(),
                document_id: document.document_id.clone(),
                placement_id: placement_id.clone(),
                request: request.clone(),
                request_sha256: request_sha256.clone(),
                candidate_snapshot: None,
                provenance: None,
                applied_start_us: 0,
                applied_end_us: 1_000_000,
                applied_source_in_us: 0,
                reserved_asset_id: uuid::Uuid::new_v4().to_string(),
                reserved_clip_id: uuid::Uuid::new_v4().to_string(),
                status: *status,
                worker_pid: None,
                worker_token: None,
                created_at_ms: 100,
                updated_at_ms: 100,
            };
            store
                .database
                .connection
                .execute(
                    "INSERT INTO studio_script_visual_transfer_operations
                       (operation_id, placement_id, project_id, document_id,
                        target_composition_id, request_json, request_sha256,
                        reserved_asset_id, reserved_clip_id, status, created_at_ms,
                        updated_at_ms, operation_json, worker_pid, worker_token)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 100, 100, ?11, NULL, NULL)",
                    rusqlite::params![
                        operation_id,
                        placement_id,
                        operation.project_id,
                        operation.document_id,
                        composition_id,
                        serde_json::to_string(&request).unwrap(),
                        request_sha256,
                        operation.reserved_asset_id,
                        operation.reserved_clip_id,
                        match status {
                            ScriptVisualTransferOperationStatus::Prepared => "prepared",
                            ScriptVisualTransferOperationStatus::Committed => "committed",
                            ScriptVisualTransferOperationStatus::Cancelled => "cancelled",
                            ScriptVisualTransferOperationStatus::Undone => "undone",
                            ScriptVisualTransferOperationStatus::Reconcile => "reconcile",
                        },
                        serde_json::to_string(&operation).unwrap(),
                    ],
                )
                .unwrap();
        }

        let recovery = store
            .list_script_visual_transfer_recoverable_operation_page(
                "agent-import-fixture",
                &document.document_id,
                None,
                1,
            )
            .unwrap();
        assert_eq!(recovery.items.len(), 1);
        assert_eq!(recovery.items[0].operation_id, operation_data[2].0);
        assert!(recovery.next_cursor.is_some());
        let recovery_next = store
            .list_script_visual_transfer_recoverable_operation_page(
                "agent-import-fixture",
                &document.document_id,
                recovery.next_cursor.as_ref(),
                1,
            )
            .unwrap();
        assert_eq!(recovery_next.items.len(), 1);
        assert_eq!(recovery_next.items[0].operation_id, operation_data[0].0);
        assert!(recovery_next.next_cursor.is_none());

        let archive = store
            .list_script_visual_transfer_operation_page(
                "agent-import-fixture",
                &document.document_id,
                None,
                2,
            )
            .unwrap();
        assert_eq!(archive.items.len(), 2);
        assert!(archive.next_cursor.is_some());
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn agent_import_receipt_is_atomic_and_replayable() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-agent-import-{}",
            uuid::Uuid::new_v4()
        ));
        let mut store = store_with_project(&root);
        let mut document = ScriptVisualDocument::new("agent-import-fixture");
        document.draft_text = Some("Texte de test".into());
        document = store.save_script_visual_document(&document).unwrap();
        document.candidates.push(ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Idea,
            title: "Plan détail".into(),
            description: String::new(),
            rationale: Some("Renforcer le message du passage.".into()),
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
        });
        let request_id = uuid::Uuid::new_v4().to_string();
        let request_hash = "a".repeat(64);

        let first = store
            .save_script_visual_document_agent_import(&document, &request_id, &request_hash)
            .unwrap();
        let replay = store
            .save_script_visual_document_agent_import(&document, &request_id, &request_hash)
            .unwrap();

        assert_eq!(first, (2, false));
        assert_eq!(replay, (2, true));
        assert!(
            store
                .save_script_visual_document_agent_import(&document, &request_id, &"b".repeat(64))
                .unwrap_err()
                .contains("contenu différent")
        );
        assert_eq!(
            store
                .load_script_visual_document("agent-import-fixture")
                .unwrap()
                .unwrap()
                .revision,
            2
        );
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn script_visual_document_identity_does_not_decode_payload_json() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-identity-{}",
            uuid::Uuid::new_v4()
        ));
        let mut store = store_with_project(&root);
        let mut document = ScriptVisualDocument::new("agent-import-fixture");
        document.draft_text = Some("Texte".into());
        let saved = store.save_script_visual_document(&document).unwrap();
        store
            .database
            .connection
            .execute(
                "UPDATE studio_script_visual_documents SET payload_json = '{\"not_a_document\":true}' WHERE project_id = ?1",
                ["agent-import-fixture"],
            )
            .unwrap();

        assert_eq!(
            store
                .script_visual_document_identity("agent-import-fixture")
                .unwrap(),
            Some((saved.document_id, 1))
        );
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn script_visual_document_load_rejects_oversize_json_before_deserialization() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-payload-limit-{}",
            uuid::Uuid::new_v4()
        ));
        let mut store = store_with_project(&root);
        let document = ScriptVisualDocument::new("agent-import-fixture");
        store.save_script_visual_document(&document).unwrap();
        store
            .database
            .connection
            .execute(
                "UPDATE studio_script_visual_documents
                 SET payload_json = '{\"oversize\":true}' WHERE project_id = ?1",
                ["agent-import-fixture"],
            )
            .unwrap();

        let error = store
            .load_script_visual_document_with_payload_limit("agent-import-fixture", 4)
            .unwrap_err();
        assert!(error.contains("limite autorisée de 4 octets"));
        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn script_visual_documents_are_isolated_per_chronology() {
        let root = std::env::temp_dir().join(format!(
            "track-content-script-visual-per-chronology-{}",
            uuid::Uuid::new_v4()
        ));
        let mut store = store_with_project(&root);
        let mut comp_1 = Composition::blank("agent-import-fixture", "Chronologie 01");
        let comp_2 = Composition::blank("agent-import-fixture", "Chronologie 02");
        comp_1 = store.save_composition(&comp_1).unwrap();
        let comp_2 = store.save_composition(&comp_2).unwrap();

        let mut doc_1 = ScriptVisualDocument::new_for_composition(
            "agent-import-fixture",
            Some(&comp_1.composition_id),
        );
        doc_1.candidates.push(ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Idea,
            title: "Recherche 1".into(),
            description: String::new(),
            rationale: None,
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
        });
        let doc_1 = store.save_script_visual_document(&doc_1).unwrap();

        let mut doc_2 = ScriptVisualDocument::new_for_composition(
            "agent-import-fixture",
            Some(&comp_2.composition_id),
        );
        doc_2.candidates.push(ScriptVisualCandidate {
            candidate_id: uuid::Uuid::new_v4().to_string(),
            kind: VisualCandidateKind::Idea,
            title: "Recherche 2".into(),
            description: String::new(),
            rationale: None,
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
        });
        let doc_2 = store.save_script_visual_document(&doc_2).unwrap();

        let loaded_1 = store
            .load_script_visual_document_for_composition(
                "agent-import-fixture",
                Some(&comp_1.composition_id),
            )
            .unwrap()
            .unwrap();
        let loaded_2 = store
            .load_script_visual_document_for_composition(
                "agent-import-fixture",
                Some(&comp_2.composition_id),
            )
            .unwrap()
            .unwrap();
        assert_eq!(loaded_1.document_id, doc_1.document_id);
        assert_eq!(loaded_2.document_id, doc_2.document_id);
        assert_eq!(loaded_1.candidates[0].title, "Recherche 1");
        assert_eq!(loaded_2.candidates[0].title, "Recherche 2");
        assert_eq!(
            store
                .list_script_visual_documents("agent-import-fixture")
                .unwrap()
                .len(),
            2
        );

        drop(store);
        let _ = std::fs::remove_dir_all(root);
    }
}
