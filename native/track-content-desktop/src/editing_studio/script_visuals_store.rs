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
    pub fn script_visual_document_identity(
        &self,
        project_id: &str,
    ) -> Result<Option<(String, u64)>, String> {
        self.active_project(project_id)?;
        let row = self
            .database
            .connection
            .query_row(
                "SELECT document_id, revision FROM studio_script_visual_documents WHERE project_id = ?1",
                [project_id],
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
        self.active_project(project_id)?;
        let row = self
            .database
            .connection
            .query_row(
                "SELECT payload_json, revision FROM studio_script_visual_documents WHERE project_id = ?1",
                [project_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de lire Visuels du script : {error}"))?;
        let Some((payload, revision)) = row else {
            return Ok(None);
        };
        let mut document: ScriptVisualDocument = serde_json::from_str(&payload)
            .map_err(|error| format!("Le document Visuels du script est illisible : {error}"))?;
        if document.project_id != project_id {
            return Err("Le document Visuels du script appartient à un autre projet.".into());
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
        let current = transaction
            .query_row(
                "SELECT document_id, revision FROM studio_script_visual_documents WHERE project_id = ?1",
                [&document.project_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()
            .map_err(|error| format!("Impossible de vérifier la révision du document : {error}"))?;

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
        if document.revision == 0 {
            transaction
                .execute(
                    "INSERT INTO studio_script_visual_documents
                       (project_id, document_id, revision, payload_json, created_at_ms, updated_at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        saved.project_id,
                        saved.document_id,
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
                     SET revision = ?3, payload_json = ?4, updated_at_ms = ?5
                     WHERE project_id = ?1 AND document_id = ?2 AND revision = ?6",
                    params![
                        saved.project_id,
                        saved.document_id,
                        next_revision,
                        payload,
                        saved.updated_at_ms,
                        i64::try_from(document.revision)
                            .map_err(|_| "La révision de Visuels du script est invalide.")?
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
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT operation_id, receipt_json FROM studio_script_visual_transfers
                 WHERE project_id = ?1 AND document_id = ?2
                 ORDER BY committed_at_ms, placement_id, operation_id",
            )
            .map_err(|error| {
                format!("Impossible de préparer l’historique de transfert : {error}")
            })?;
        let rows = statement
            .query_map(params![project_id, document_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| format!("Impossible de lire l’historique de transfert : {error}"))?;
        let mut receipts = Vec::new();
        for row in rows {
            let (operation_id, payload) =
                row.map_err(|error| format!("Impossible de lire un reçu de transfert : {error}"))?;
            let mut receipt: ScriptVisualTransferReceipt = serde_json::from_str(&payload)
                .map_err(|error| format!("Un reçu de transfert est illisible : {error}"))?;
            if receipt.operation_id.is_empty() {
                receipt.operation_id = operation_id;
            }
            receipt.validate_for(project_id, document_id, &receipt.placement_id)?;
            receipts.push(receipt);
        }
        Ok(receipts)
    }

    pub fn list_script_visual_transfer_operations(
        &self,
        project_id: &str,
        document_id: &str,
    ) -> Result<Vec<ScriptVisualTransferOperation>, String> {
        self.active_project(project_id)?;
        let mut statement = self
            .database
            .connection
            .prepare(
                "SELECT operation_id, request_sha256, reserved_asset_id, status, operation_json,
                        worker_pid, worker_token FROM studio_script_visual_transfer_operations
                 WHERE project_id = ?1 AND document_id = ?2
                 ORDER BY updated_at_ms, operation_id",
            )
            .map_err(|error| {
                format!("Impossible de préparer les opérations de transfert : {error}")
            })?;
        let rows = statement
            .query_map(params![project_id, document_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<u32>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                ))
            })
            .map_err(|error| format!("Impossible de lire les opérations de transfert : {error}"))?;
        rows.map(|row| {
            let (
                operation_id,
                request_sha256,
                reserved_asset_id,
                status,
                payload,
                worker_pid,
                worker_token,
            ) = row.map_err(|error| {
                format!("Impossible de lire une opération de transfert : {error}")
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
            operation.worker_pid = worker_pid;
            operation.worker_token = worker_token;
            operation.validate_for(project_id, document_id)?;
            Ok(operation)
        })
        .collect()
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
                "SELECT document_id, revision FROM studio_script_visual_documents WHERE project_id = ?1",
                [&request.project_id],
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

#[cfg(test)]
mod agent_import_tests {
    use super::*;
    use crate::editing_studio::{
        ScriptVisualCandidate, ScriptVisualOrigin, ScriptVisualRecommendationRole,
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
            if handle == std::ptr::null_mut() {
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
