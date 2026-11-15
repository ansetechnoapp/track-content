//! Ensemble actif unique de partitions créatives par composition.
//!
//! Le manifeste du lot vit dans les réglages locaux :
//! - `creative-proposals:set:{set_id}` → le lot complet (propositions,
//!   opérations typées, prévisualisations, statut);
//! - `creative-proposals:active:{projet}:{composition}` → le set_id actif.
//!
//! Politique de nettoyage : appliquer une variante supprime les
//! prévisualisations des variantes rejetées et garde celle retenue jusqu'au
//! prochain remplacement; écarter ou remplacer un lot supprime tout.

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use std::path::{Path, PathBuf};

use crate::editing_studio::{
    Composition, ProposalPreview, ProposalSet, ProposalSetStatus, StudioStore, apply_proposal_to,
    engine_capabilities, ensure_revision_current, validate_proposal_set,
};

const SETTING_SET_PREFIX: &str = "creative-proposals:set:";
const SETTING_ACTIVE_PREFIX: &str = "creative-proposals:active:";
const SETTING_PREVIEW_CLEANUP_PREFIX: &str = "creative-proposals:preview-cleanup:";
const PREVIEW_CLEANUP_PENDING: &str = "cleanup";
const PREVIEW_CLEANUP_AWAITING_REPORT: &str = "awaiting-report";
const PREVIEW_CLEANUP_LEGACY_PENDING: &str = "pending";
const PREVIEW_CLEANUP_VERIFIED: &str = "verified";
const MAX_PREVIEWS_PER_PROPOSAL: usize = 3;

fn read_setting_text_tx(tx: &Transaction<'_>, key: &str) -> Result<Option<String>, String> {
    let value = tx
        .query_row(
            "SELECT value_json FROM app_settings WHERE setting_key = ?1",
            [key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|error| format!("Impossible de lire le réglage {key} : {error}"))?;
    value
        .map(|json| {
            serde_json::from_str::<String>(&json)
                .map_err(|error| format!("Le réglage {key} contient un texte invalide : {error}"))
        })
        .transpose()
}

fn read_proposal_set_tx(tx: &Transaction<'_>, set_id: &str) -> Result<Option<ProposalSet>, String> {
    read_setting_text_tx(tx, &set_key(set_id))?
        .map(|raw| {
            serde_json::from_str(&raw).map_err(|error| {
                format!("Le manifeste du lot de propositions {set_id} est illisible : {error}")
            })
        })
        .transpose()
}

fn write_setting_text_tx(tx: &Transaction<'_>, key: &str, value: &str) -> Result<(), String> {
    let json = serde_json::to_string(value)
        .map_err(|error| format!("Impossible de sérialiser le réglage {key} : {error}"))?;
    tx.execute(
        "INSERT INTO app_settings(setting_key, value_json, updated_at_ms)
         VALUES(?1, ?2, ?3)
         ON CONFLICT(setting_key) DO UPDATE SET
           value_json = excluded.value_json,
           updated_at_ms = excluded.updated_at_ms",
        params![key, json, setting_now_ms()],
    )
    .map_err(|error| format!("Impossible d’enregistrer le réglage {key} : {error}"))?;
    Ok(())
}

fn write_preview_cleanup_marker_tx(
    tx: &Transaction<'_>,
    project_id: &str,
    composition_id: &str,
    run_id: &str,
    state: &str,
) -> Result<(), String> {
    let key = preview_cleanup_key(project_id, composition_id, run_id)
        .ok_or("Impossible de suivre le nettoyage d’un preview au chemin invalide.")?;
    let previous_state = read_setting_text_tx(tx, &key)?;
    let state = match (state, previous_state.as_deref()) {
        (
            PREVIEW_CLEANUP_PENDING,
            Some(
                PREVIEW_CLEANUP_AWAITING_REPORT
                | PREVIEW_CLEANUP_LEGACY_PENDING
                | PREVIEW_CLEANUP_VERIFIED,
            ),
        )
        | (PREVIEW_CLEANUP_AWAITING_REPORT, Some(PREVIEW_CLEANUP_VERIFIED)) => {
            previous_state.as_deref().unwrap_or(state)
        }
        _ => state,
    };
    write_setting_text_tx(tx, &key, state)
}

fn preview_cleanup_parts(key: &str) -> Option<(String, String, String)> {
    let suffix = key.strip_prefix(SETTING_PREVIEW_CLEANUP_PREFIX)?;
    let mut parts = suffix.split(':');
    let project_id = parts.next()?;
    let composition_id = parts.next()?;
    let run_id = parts.next()?;
    if parts.next().is_some()
        || !valid_run_component(project_id)
        || !valid_run_component(composition_id)
        || !valid_run_component(run_id)
    {
        return None;
    }
    Some((project_id.into(), composition_id.into(), run_id.into()))
}

fn ensure_composition_revision_tx(
    tx: &Transaction<'_>,
    project_id: &str,
    composition_id: &str,
    expected_revision: u64,
) -> Result<(), String> {
    let stored_revision = tx
        .query_row(
            "SELECT revision FROM studio_compositions
             WHERE project_id = ?1 AND composition_id = ?2",
            params![project_id, composition_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(|error| {
            format!("Impossible de vérifier la révision de la composition : {error}")
        })?;
    if stored_revision.and_then(|revision| u64::try_from(revision).ok()) != Some(expected_revision)
    {
        return Err(
            "La composition a changé pendant la préparation du lot; recharge-la puis réessaie."
                .into(),
        );
    }
    Ok(())
}

fn ensure_active_proposal_set_id_tx(
    tx: &Transaction<'_>,
    active_setting_key: &str,
    expected_set_id: Option<&str>,
) -> Result<(), String> {
    let stored_set_id = read_setting_text_tx(tx, active_setting_key)?;
    if stored_set_id.as_deref() != expected_set_id {
        return Err("Le lot actif a changé pendant la préparation; recharge puis réessaie.".into());
    }
    Ok(())
}

fn set_key(set_id: &str) -> String {
    format!("{SETTING_SET_PREFIX}{set_id}")
}

fn active_key(project_id: &str, composition_id: &str) -> String {
    format!("{SETTING_ACTIVE_PREFIX}{project_id}:{composition_id}")
}

fn preview_cleanup_key(project_id: &str, composition_id: &str, run_id: &str) -> Option<String> {
    if !valid_run_component(project_id)
        || !valid_run_component(composition_id)
        || !valid_run_component(run_id)
    {
        return None;
    }
    Some(format!(
        "{SETTING_PREVIEW_CLEANUP_PREFIX}{project_id}:{composition_id}:{run_id}"
    ))
}

fn valid_run_component(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn preview_dir(
    desktop_root: &Path,
    project_id: &str,
    composition_id: &str,
    run_id: &str,
) -> Option<PathBuf> {
    if !valid_run_component(project_id)
        || !valid_run_component(composition_id)
        || !valid_run_component(run_id)
    {
        return None;
    }
    Some(
        desktop_root
            .join("editing-studio")
            .join(project_id)
            .join("compositions")
            .join(composition_id)
            .join("previews")
            .join(run_id),
    )
}

fn remove_preview_dir_checked(path: &Path) -> Result<(), String> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Impossible de supprimer {} : {error}",
            path.display()
        )),
    }
}

fn preview_report_is_terminal(
    path: &Path,
    project_id: &str,
    composition_id: &str,
    run_id: &str,
) -> bool {
    let Ok(bytes) = std::fs::read(path.join("report.json")) else {
        return false;
    };
    let Ok(report) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return false;
    };
    if report["runId"].as_str() != Some(run_id)
        || report["projectId"].as_str() != Some(project_id)
        || report["compositionId"].as_str() != Some(composition_id)
    {
        return false;
    }
    if report["error"].as_str().is_some_and(|error| {
        error.contains("activité du superviseur et de son processus enfant est inconnue")
    }) {
        return false;
    }
    matches!(
        report["status"].as_str(),
        Some("completed" | "error" | "cancelled")
    )
}

fn proposal_set_references_preview(set: &ProposalSet, run_id: &str) -> bool {
    match &set.status {
        ProposalSetStatus::Active => set.proposals.iter().any(|proposal| {
            proposal
                .previews
                .iter()
                .any(|preview| preview.run_id == run_id)
        }),
        ProposalSetStatus::Applied { proposal_id } => {
            set.proposal(proposal_id).is_some_and(|proposal| {
                proposal
                    .previews
                    .iter()
                    .any(|preview| preview.run_id == run_id)
            })
        }
        ProposalSetStatus::Discarded => false,
    }
}

#[derive(Debug)]
pub struct AppliedProposal {
    pub composition: Composition,
    pub saved_revision: u64,
    pub set: ProposalSet,
    pub proposal_id: String,
}

impl StudioStore {
    /// Resolves the two files belonging to a recorded proposal preview and
    /// refuses paths that escape the managed Desktop preview directory.
    pub fn proposal_preview_artifacts(
        &self,
        project_id: &str,
        composition_id: &str,
        run_id: &str,
    ) -> Result<(PathBuf, PathBuf), String> {
        let directory = preview_dir(&self.desktop_root, project_id, composition_id, run_id)
            .ok_or_else(|| {
                "L’identifiant du preview ne peut pas former un chemin sûr.".to_owned()
            })?;
        let managed_root = self
            .desktop_root
            .join("editing-studio")
            .canonicalize()
            .map_err(|error| {
                format!("Le dossier des previews du Studio est inaccessible : {error}")
            })?;
        let directory = directory
            .canonicalize()
            .map_err(|error| format!("Le dossier du preview est inaccessible : {error}"))?;
        if !directory.starts_with(&managed_root) {
            return Err(
                "Le dossier du preview sort de l’espace Desktop contrôlé du Studio.".into(),
            );
        }
        let video = directory.join("preview.mp4");
        let report = directory.join("report.json");
        for path in [&video, &report] {
            let canonical = path.canonicalize().map_err(|error| {
                format!(
                    "Le fichier de preview {} est inaccessible : {error}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                )
            })?;
            if !canonical.starts_with(&directory) || !canonical.is_file() {
                return Err("Un fichier du preview sort de son dossier de rendu vérifié.".into());
            }
        }
        Ok((video, report))
    }

    pub fn load_proposal_set(&self, set_id: &str) -> Result<Option<ProposalSet>, String> {
        let Some(raw) = self.database.setting_text(&set_key(set_id))? else {
            return Ok(None);
        };
        let set = serde_json::from_str(&raw).map_err(|error| {
            format!("Le manifeste du lot de propositions {set_id} est illisible : {error}")
        })?;
        Ok(Some(set))
    }

    pub fn active_proposal_set_id(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Option<String>, String> {
        self.database
            .setting_text(&active_key(project_id, composition_id))
    }

    /// Renvoie le lot actif de la composition, ou `None` si le pointeur est
    /// absent, périmé ou ne pointe plus vers un lot actif.
    pub fn active_proposal_set(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Option<ProposalSet>, String> {
        let Some(set_id) = self.active_proposal_set_id(project_id, composition_id)? else {
            return Ok(None);
        };
        Ok(self.load_proposal_set(&set_id)?.filter(|set| {
            set.project_id == project_id && set.composition_id == composition_id && set.is_active()
        }))
    }

    /// Enregistre le nouveau lot actif : validation complète contre la
    /// composition courante, publication du manifeste et du pointeur, puis
    /// nettoyage des previews de l’ancien lot après le commit SQLite. Les
    /// suppressions encore en cours sont inscrites dans app_settings avant le
    /// commit et reprises quand un rapport terminal correspondant est disponible.
    pub fn register_proposal_set(&mut self, set: &ProposalSet) -> Result<(), String> {
        if !set.is_active() {
            return Err("Seul un lot actif peut être enregistré comme nouveau lot.".into());
        }
        let active_setting_key = active_key(&set.project_id, &set.composition_id);
        let expected_previous_id =
            self.active_proposal_set_id(&set.project_id, &set.composition_id)?;
        let composition = self.find_composition(&set.project_id, &set.composition_id)?;
        validate_proposal_set(&composition, set)?;
        let set_json = serde_json::to_string(set)
            .map_err(|error| format!("Manifeste du lot illisible : {error}"))?;
        let set_setting_key = set_key(&set.set_id);
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller l’enregistrement du lot : {error}")
            })?;

        ensure_composition_revision_tx(
            &tx,
            &set.project_id,
            &set.composition_id,
            composition.revision,
        )?;
        if read_setting_text_tx(&tx, &set_setting_key)?.is_some() {
            return Err(format!(
                "L’identifiant de lot « {} » existe déjà; utilisez un nouvel identifiant.",
                set.set_id
            ));
        }

        ensure_active_proposal_set_id_tx(
            &tx,
            &active_setting_key,
            expected_previous_id.as_deref(),
        )?;
        let previous_id = expected_previous_id;
        let previous = previous_id
            .map(|previous_id| -> Result<ProposalSet, String> {
                let previous = read_proposal_set_tx(&tx, &previous_id)?.ok_or_else(|| {
                    "Le pointeur actif est périmé; recharge ou répare le lot avant de le remplacer.".to_owned()
                })?;
                if previous.project_id != set.project_id
                    || previous.composition_id != set.composition_id
                {
                    return Err("Le pointeur actif du lot ne correspond pas à cette composition.".into());
                }
                Ok(previous)
            })
            .transpose()?;

        if let Some(previous) = &previous {
            for proposal in &previous.proposals {
                for preview in &proposal.previews {
                    write_preview_cleanup_marker_tx(
                        &tx,
                        &previous.project_id,
                        &previous.composition_id,
                        &preview.run_id,
                        PREVIEW_CLEANUP_PENDING,
                    )?;
                }
            }
        }

        write_setting_text_tx(&tx, &set_setting_key, &set_json)?;
        write_setting_text_tx(&tx, &active_setting_key, &set.set_id)?;
        if let Some(previous) = &previous {
            if previous.set_id == set.set_id {
                return Err("Le nouveau lot ne peut pas remplacer son propre identifiant.".into());
            }
            let deleted = tx
                .execute(
                    "DELETE FROM app_settings WHERE setting_key = ?1",
                    [set_key(&previous.set_id)],
                )
                .map_err(|error| format!("Impossible de remplacer l’ancien lot : {error}"))?;
            if deleted != 1 {
                return Err(
                    "L’ancien lot a changé pendant son remplacement; recharge puis réessaie."
                        .into(),
                );
            }
        }
        tx.commit()
            .map_err(|error| format!("Impossible de valider l’enregistrement du lot : {error}"))?;

        self.retry_deferred_preview_cleanups_after_commit("Le lot est enregistré dans SQLite")?;
        Ok(())
    }

    /// Enregistre le résultat d'une prévisualisation dans le manifeste.
    #[cfg(test)]
    pub fn record_proposal_preview(
        &mut self,
        set_id: &str,
        proposal_id: &str,
        preview: ProposalPreview,
    ) -> Result<(), String> {
        self.record_proposal_preview_with_context(set_id, None, proposal_id, preview)
    }

    pub fn record_proposal_preview_for_composition(
        &mut self,
        set_id: &str,
        project_id: &str,
        composition_id: &str,
        proposal_id: &str,
        preview: ProposalPreview,
    ) -> Result<(), String> {
        self.record_proposal_preview_with_context(
            set_id,
            Some((project_id, composition_id)),
            proposal_id,
            preview,
        )
    }

    fn record_proposal_preview_with_context(
        &mut self,
        set_id: &str,
        context: Option<(&str, &str)>,
        proposal_id: &str,
        preview: ProposalPreview,
    ) -> Result<(), String> {
        if !valid_run_component(&preview.run_id) {
            return Err("L’identifiant de cette prévisualisation est invalide.".into());
        }
        let Some(mut set) = self.load_proposal_set(set_id)? else {
            let primary_error = format!("Aucun lot de propositions « {set_id} ».");
            if let Some((project_id, composition_id)) = context
                && let Err(cleanup_error) =
                    self.cleanup_unrecorded_preview(project_id, composition_id, &preview.run_id)
            {
                return Err(format!(
                    "{primary_error}; échec de la compensation du preview {} : {cleanup_error}",
                    preview.run_id
                ));
            }
            return Err(primary_error);
        };
        if context.is_some_and(|(project_id, composition_id)| {
            project_id != set.project_id || composition_id != set.composition_id
        }) {
            return Err(
                "Le preview ne correspond pas au projet ou à la composition du lot.".into(),
            );
        }
        if !set.is_active() {
            let primary_error = "Ce lot de propositions a déjà été appliqué ou écarté.";
            let already_recorded = set.proposals.iter().any(|proposal| {
                proposal
                    .previews
                    .iter()
                    .any(|item| item.run_id == preview.run_id)
            });
            if !already_recorded
                && let Err(cleanup_error) = self.cleanup_unrecorded_preview(
                    &set.project_id,
                    &set.composition_id,
                    &preview.run_id,
                )
            {
                return Err(format!(
                    "{primary_error}; échec de la compensation du preview {} : {cleanup_error}",
                    preview.run_id
                ));
            }
            return Err(primary_error.into());
        }
        let expected_set = set.clone();
        if !set
            .proposals
            .iter()
            .any(|proposal| proposal.proposal_id == proposal_id)
        {
            return Err(format!(
                "La proposition « {proposal_id} » n’existe pas dans ce lot."
            ));
        }
        if set.proposals.iter().any(|other| {
            other.proposal_id != proposal_id
                && other
                    .previews
                    .iter()
                    .any(|existing| existing.run_id == preview.run_id)
        }) {
            return Err(
                "L’identifiant de cette prévisualisation appartient à une autre variante.".into(),
            );
        }
        let preview_run_id = preview.run_id.clone();
        let proposal = set
            .proposals
            .iter_mut()
            .find(|proposal| proposal.proposal_id == proposal_id)
            .ok_or_else(|| format!("La proposition « {proposal_id} » n’existe pas dans ce lot."))?;
        proposal
            .previews
            .retain(|existing| existing.run_id != preview.run_id);
        proposal.previews.push(preview);
        let mut expired_previews = Vec::new();
        while proposal.previews.len() > MAX_PREVIEWS_PER_PROPOSAL {
            expired_previews.push(proposal.previews.remove(0));
        }
        let preview_was_already_recorded = expected_set.proposals.iter().any(|proposal| {
            proposal
                .previews
                .iter()
                .any(|item| item.run_id == preview_run_id)
        });
        if let Err(primary_error) =
            self.save_active_proposal_set_if_current(&expected_set, &set, &expired_previews)
        {
            if !preview_was_already_recorded
                && let Err(cleanup_error) = self.cleanup_unrecorded_preview(
                    &expected_set.project_id,
                    &expected_set.composition_id,
                    &preview_run_id,
                )
            {
                return Err(format!(
                    "{primary_error}; échec de la compensation du preview {} : {cleanup_error}",
                    preview_run_id
                ));
            }
            return Err(primary_error);
        }
        self.retry_deferred_preview_cleanups_after_commit(
            "Le résultat du preview est enregistré dans SQLite",
        )?;
        Ok(())
    }

    /// Applique une variante : re-vérification de la révision, application
    /// atomique sur un clone, enregistrement en une seule mutation, puis
    /// nettoyage des variantes rejetées. Les demandes de nettoyage rejoignent
    /// la même transaction; un rapport absent ou ambigu garde son marqueur
    /// jusqu’à une reprise ultérieure.
    pub fn apply_proposal(
        &mut self,
        set_id: &str,
        proposal_id: &str,
    ) -> Result<AppliedProposal, String> {
        let Some(set) = self.load_proposal_set(set_id)? else {
            return Err(format!("Aucun lot de propositions « {set_id} »."));
        };
        if !set.is_active() {
            return Err("Ce lot de propositions a déjà été appliqué ou écarté.".into());
        }
        let active_id = self.active_proposal_set_id(&set.project_id, &set.composition_id)?;
        if active_id.as_deref() != Some(set_id) {
            return Err("Ce lot n’est plus le lot actif de la composition.".into());
        }
        let proposal = set
            .proposal(proposal_id)
            .ok_or_else(|| format!("La proposition « {proposal_id} » n’existe pas dans ce lot."))?
            .clone();
        if !engine_capabilities(proposal.engine).preview_available {
            return Err(format!(
                "L’aperçu du moteur {} n’est pas raccordé; aucune proposition n’a été appliquée.",
                proposal.engine.label()
            ));
        }
        let composition = self.find_composition(&set.project_id, &set.composition_id)?;
        ensure_revision_current(&composition, &proposal)?;
        let mut candidate = composition.clone();
        apply_proposal_to(&mut candidate, &proposal)?;

        let discarded_previews = set
            .proposals
            .iter()
            .filter(|proposal| proposal.proposal_id != proposal_id)
            .flat_map(|proposal| proposal.previews.iter().cloned())
            .collect::<Vec<_>>();
        let mut updated = set.clone();
        updated.status = ProposalSetStatus::Applied {
            proposal_id: proposal_id.to_owned(),
        };
        let updated_set_json = serde_json::to_string(&updated)
            .map_err(|error| format!("Impossible de préparer le lot appliqué : {error}"))?;
        let updated_setting_json = serde_json::to_string(&updated_set_json).map_err(|error| {
            format!("Impossible de préparer le réglage du lot appliqué : {error}")
        })?;
        let set_setting_key = set_key(&set.set_id);
        let active_setting_key = active_key(&set.project_id, &set.composition_id);
        let expected_set_id = set.set_id.clone();
        let expected_set = set.clone();
        let saved = self.save_composition_with_transaction(&candidate, move |tx| {
            let stored_active_json = tx
                .query_row(
                    "SELECT value_json FROM app_settings WHERE setting_key = ?1",
                    [&active_setting_key],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| format!("Impossible de vérifier le lot actif : {error}"))?;
            let stored_active = stored_active_json
                .map(|raw| {
                    serde_json::from_str::<String>(&raw).map_err(|error| {
                        format!("Le pointeur du lot actif est illisible : {error}")
                    })
                })
                .transpose()?;
            if stored_active.as_deref() != Some(expected_set_id.as_str()) {
                return Err("Ce lot n’est plus le lot actif de la composition.".into());
            }

            let stored_set_json = tx
                .query_row(
                    "SELECT value_json FROM app_settings WHERE setting_key = ?1",
                    [&set_setting_key],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| {
                    format!("Impossible de vérifier le lot de propositions : {error}")
                })?;
            let stored_set = stored_set_json
                .map(|raw| {
                    let raw = serde_json::from_str::<String>(&raw).map_err(|error| {
                        format!("Le manifeste du lot de propositions est illisible : {error}")
                    })?;
                    serde_json::from_str::<ProposalSet>(&raw).map_err(|error| {
                        format!("Le manifeste du lot de propositions est illisible : {error}")
                    })
                })
                .transpose()?;
            if stored_set.as_ref() != Some(&expected_set) {
                return Err(
                    "Le lot de propositions a changé ailleurs; recharge-le avant de continuer."
                        .into(),
                );
            }

            for preview in &discarded_previews {
                write_preview_cleanup_marker_tx(
                    tx,
                    &expected_set.project_id,
                    &expected_set.composition_id,
                    &preview.run_id,
                    PREVIEW_CLEANUP_PENDING,
                )?;
            }

            tx.execute(
                "INSERT INTO app_settings(setting_key, value_json, updated_at_ms)
                 VALUES(?1, ?2, ?3)
                 ON CONFLICT(setting_key) DO UPDATE SET
                   value_json = excluded.value_json,
                   updated_at_ms = excluded.updated_at_ms",
                rusqlite::params![set_setting_key, updated_setting_json, setting_now_ms()],
            )
            .map_err(|error| {
                format!("Impossible d’enregistrer le statut appliqué du lot : {error}")
            })?;
            Ok(())
        })?;

        self.retry_deferred_preview_cleanups_after_commit(
            "La variante et sa composition sont appliquées dans SQLite",
        )?;
        Ok(AppliedProposal {
            composition: saved.clone(),
            saved_revision: saved.revision,
            set: updated,
            proposal_id: proposal_id.to_owned(),
        })
    }

    /// Conserve une partition choisie et retire les autres du manifeste actif.
    /// Les aperçus rejetés sont nettoyés après vérification de leur reçu terminal.
    pub fn retain_proposal(
        &mut self,
        set_id: &str,
        proposal_id: &str,
    ) -> Result<ProposalSet, String> {
        let Some(set) = self.load_proposal_set(set_id)? else {
            return Err(format!("Aucun lot de propositions « {set_id} »."));
        };
        if !set.is_active() {
            return Err("Ce lot de propositions a déjà été appliqué ou écarté.".into());
        }
        let active_id = self.active_proposal_set_id(&set.project_id, &set.composition_id)?;
        if active_id.as_deref() != Some(set_id) {
            return Err("Ce lot n’est plus le lot actif de la composition.".into());
        }
        let retained = set
            .proposal(proposal_id)
            .ok_or_else(|| format!("La partition « {proposal_id} » n’existe pas dans ce lot."))?
            .clone();
        let discarded_previews = set
            .proposals
            .iter()
            .filter(|proposal| proposal.proposal_id != proposal_id)
            .flat_map(|proposal| proposal.previews.iter().cloned())
            .collect::<Vec<_>>();
        let mut updated = set.clone();
        updated.proposals = vec![retained];
        self.save_active_proposal_set_if_current(&set, &updated, &discarded_previews)?;
        self.retry_deferred_preview_cleanups_after_commit(
            "La partition retenue est enregistrée dans SQLite",
        )?;
        Ok(updated)
    }

    /// Écarte le lot actif en supprimant son manifeste et son pointeur dans
    /// une transaction. Les demandes de nettoyage sont publiées avec cette
    /// suppression; les fichiers sont supprimés après un reçu terminal vérifié.
    pub fn discard_proposal_set(&mut self, set_id: &str) -> Result<ProposalSet, String> {
        let Some(set) = self.load_proposal_set(set_id)? else {
            return Err(format!("Aucun lot de propositions « {set_id} »."));
        };
        if !set.is_active() {
            return Err("Ce lot de propositions a déjà été appliqué ou écarté.".into());
        }
        self.delete_active_proposal_set_if_current(&set)?;
        self.retry_deferred_preview_cleanups_after_commit("Le lot est écarté dans SQLite")?;
        Ok(set)
    }

    fn delete_active_proposal_set_if_current(
        &mut self,
        expected: &ProposalSet,
    ) -> Result<(), String> {
        if !expected.is_active() {
            return Err("Ce lot de propositions a déjà été appliqué ou écarté.".into());
        }
        let set_setting_key = set_key(&expected.set_id);
        let active_setting_key = active_key(&expected.project_id, &expected.composition_id);
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller la suppression du lot : {error}")
            })?;
        if read_setting_text_tx(&tx, &active_setting_key)?.as_deref()
            != Some(expected.set_id.as_str())
        {
            return Err("Ce lot n’est plus le lot actif de la composition.".into());
        }
        if read_proposal_set_tx(&tx, &expected.set_id)?.as_ref() != Some(expected) {
            return Err("Le lot a changé pendant sa suppression; recharge puis réessaie.".into());
        }
        for proposal in &expected.proposals {
            for preview in &proposal.previews {
                write_preview_cleanup_marker_tx(
                    &tx,
                    &expected.project_id,
                    &expected.composition_id,
                    &preview.run_id,
                    PREVIEW_CLEANUP_PENDING,
                )?;
            }
        }
        for key in [&set_setting_key, &active_setting_key] {
            let deleted = tx
                .execute("DELETE FROM app_settings WHERE setting_key = ?1", [key])
                .map_err(|error| format!("Impossible de supprimer le réglage {key} : {error}"))?;
            if deleted != 1 {
                return Err(format!("Le réglage {key} a changé pendant sa suppression."));
            }
        }
        tx.commit()
            .map_err(|error| format!("Impossible de valider la suppression du lot : {error}"))?;
        Ok(())
    }

    fn save_active_proposal_set_if_current(
        &mut self,
        expected: &ProposalSet,
        updated: &ProposalSet,
        expired_previews: &[ProposalPreview],
    ) -> Result<(), String> {
        if !expected.is_active()
            || expected.set_id != updated.set_id
            || expected.project_id != updated.project_id
            || expected.composition_id != updated.composition_id
        {
            return Err("Le manifeste du preview ne correspond plus au lot actif.".into());
        }
        let set_json = serde_json::to_string(updated)
            .map_err(|error| format!("Manifeste du lot illisible : {error}"))?;
        let set_setting_key = set_key(&expected.set_id);
        let active_setting_key = active_key(&expected.project_id, &expected.composition_id);
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller l’enregistrement du preview : {error}")
            })?;
        if read_setting_text_tx(&tx, &active_setting_key)?.as_deref()
            != Some(expected.set_id.as_str())
        {
            return Err("Ce lot n’est plus le lot actif de la composition.".into());
        }
        if read_proposal_set_tx(&tx, &expected.set_id)?.as_ref() != Some(expected) {
            return Err(
                "Le lot a changé ou a été supprimé pendant le rendu; le résultat n’a pas été ajouté."
                    .into(),
            );
        }
        for preview in expired_previews {
            write_preview_cleanup_marker_tx(
                &tx,
                &expected.project_id,
                &expected.composition_id,
                &preview.run_id,
                PREVIEW_CLEANUP_PENDING,
            )?;
        }
        write_setting_text_tx(&tx, &set_setting_key, &set_json)?;
        tx.commit()
            .map_err(|error| format!("Impossible de valider le résultat du preview : {error}"))?;
        Ok(())
    }

    pub(crate) fn defer_preview_cleanup(
        &mut self,
        project_id: &str,
        composition_id: &str,
        run_id: &str,
    ) -> Result<(), String> {
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| format!("Impossible de suivre le nettoyage du preview : {error}"))?;
        write_preview_cleanup_marker_tx(
            &tx,
            project_id,
            composition_id,
            run_id,
            PREVIEW_CLEANUP_AWAITING_REPORT,
        )?;
        tx.commit()
            .map_err(|error| format!("Impossible de valider le nettoyage différé : {error}"))?;
        Ok(())
    }

    fn cleanup_unrecorded_preview(
        &mut self,
        project_id: &str,
        composition_id: &str,
        run_id: &str,
    ) -> Result<(), String> {
        let active_id = self.active_proposal_set_id(project_id, composition_id)?;
        if let Some(active_id) = active_id
            && let Some(current) = self.load_proposal_set(&active_id)?
            && current.project_id == project_id
            && current.composition_id == composition_id
            && proposal_set_references_preview(&current, run_id)
        {
            return Ok(());
        }
        self.defer_preview_cleanup(project_id, composition_id, run_id)?;
        self.retry_deferred_preview_cleanups()
    }

    pub(crate) fn retry_deferred_preview_cleanups(&mut self) -> Result<(), String> {
        let pattern = format!("{SETTING_PREVIEW_CLEANUP_PREFIX}%");
        let mut statement = self
            .database
            .connection
            .prepare("SELECT setting_key FROM app_settings WHERE setting_key LIKE ?1")
            .map_err(|error| format!("Impossible de lire les nettoyages différés : {error}"))?;
        let rows = statement
            .query_map([pattern], |row| row.get::<_, String>(0))
            .map_err(|error| {
                format!("Impossible de parcourir les nettoyages différés : {error}")
            })?;
        let mut keys = Vec::new();
        for row in rows {
            keys.push(
                row.map_err(|error| format!("Impossible de lire un nettoyage différé : {error}"))?,
            );
        }
        drop(statement);

        for key in keys {
            let Some((project_id, composition_id, run_id)) = preview_cleanup_parts(&key) else {
                continue;
            };
            self.finish_deferred_preview_cleanup(&key, &project_id, &composition_id, &run_id)?;
        }
        Ok(())
    }

    fn retry_deferred_preview_cleanups_after_commit(
        &mut self,
        committed_state: &str,
    ) -> Result<(), String> {
        self.retry_deferred_preview_cleanups().map_err(|error| {
            format!("{committed_state}, mais le nettoyage différé reste à reprendre : {error}")
        })
    }

    fn finish_deferred_preview_cleanup(
        &mut self,
        marker_key: &str,
        project_id: &str,
        composition_id: &str,
        run_id: &str,
    ) -> Result<(), String> {
        let Some(path) = preview_dir(&self.desktop_root, project_id, composition_id, run_id) else {
            return Ok(());
        };
        if !path.exists() {
            let tx = self
                .database
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| {
                    format!(
                        "Impossible de verrouiller la clôture du nettoyage du preview : {error}"
                    )
                })?;
            let state = read_setting_text_tx(&tx, marker_key)?;
            if matches!(
                state.as_deref(),
                Some(PREVIEW_CLEANUP_AWAITING_REPORT | PREVIEW_CLEANUP_LEGACY_PENDING)
            ) {
                return Ok(());
            }
            if state.is_some()
                && !matches!(
                    state.as_deref(),
                    Some(PREVIEW_CLEANUP_PENDING | PREVIEW_CLEANUP_VERIFIED)
                )
            {
                return Ok(());
            }
            tx.execute(
                "DELETE FROM app_settings WHERE setting_key = ?1",
                [marker_key],
            )
            .map_err(|error| {
                format!("Impossible de clore le nettoyage du preview absent : {error}")
            })?;
            tx.commit().map_err(|error| {
                format!("Impossible de valider la clôture du preview absent : {error}")
            })?;
            return Ok(());
        }

        if self.database.setting_text(marker_key)?.as_deref() != Some(PREVIEW_CLEANUP_VERIFIED) {
            if !preview_report_is_terminal(&path, project_id, composition_id, run_id) {
                return Ok(());
            }
            let tx = self
                .database
                .connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|error| {
                    format!("Impossible de verrouiller la preuve de fin du preview : {error}")
                })?;
            if read_setting_text_tx(&tx, marker_key)?.is_none() {
                return Ok(());
            }
            write_setting_text_tx(&tx, marker_key, PREVIEW_CLEANUP_VERIFIED)?;
            tx.commit().map_err(|error| {
                format!("Impossible de valider la preuve de fin du preview : {error}")
            })?;
        }

        let active_setting_key = active_key(project_id, composition_id);
        let tx = self
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|error| {
                format!("Impossible de verrouiller le nettoyage du preview : {error}")
            })?;
        let active_id = read_setting_text_tx(&tx, &active_setting_key)?;
        if let Some(active_id) = active_id
            && let Some(current) = read_proposal_set_tx(&tx, &active_id)?
            && current.project_id == project_id
            && current.composition_id == composition_id
            && proposal_set_references_preview(&current, run_id)
        {
            tx.execute(
                "DELETE FROM app_settings WHERE setting_key = ?1",
                [marker_key],
            )
            .map_err(|error| {
                format!("Impossible de clore le nettoyage du preview conservé : {error}")
            })?;
            tx.commit().map_err(|error| {
                format!("Impossible de valider le nettoyage du preview conservé : {error}")
            })?;
            return Ok(());
        }

        remove_preview_dir_checked(&path)?;
        tx.execute(
            "DELETE FROM app_settings WHERE setting_key = ?1",
            [marker_key],
        )
        .map_err(|error| format!("Impossible de clore le nettoyage du preview : {error}"))?;
        tx.commit()
            .map_err(|error| format!("Impossible de valider le nettoyage du preview : {error}"))?;
        Ok(())
    }

    fn find_composition(
        &self,
        project_id: &str,
        composition_id: &str,
    ) -> Result<Composition, String> {
        self.list_compositions(project_id)?
            .into_iter()
            .find(|composition| composition.composition_id == composition_id)
            .ok_or_else(|| "La composition est absente de ce projet.".into())
    }
}

fn setting_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .min(i64::MAX as u128) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editing_studio::{
        CompositionRenderEngine, PROPOSALS_SCHEMA_VERSION, ProposalOperation, TextAlignment,
        TextClip,
    };
    use rusqlite::Connection;

    fn test_store(root: &Path) -> StudioStore {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE project_registry(folder_id TEXT,project_id TEXT,title TEXT,draft_id TEXT,archived INTEGER,link_status TEXT,observed_capcut_title TEXT,link_issue TEXT);
                 INSERT INTO project_registry VALUES('fixture','studio-fixture','Fixture',NULL,0,'missing',NULL,NULL);
                 CREATE TABLE studio_compositions(composition_id TEXT PRIMARY KEY,project_id TEXT,revision INTEGER,payload_json TEXT,created_at_ms INTEGER,updated_at_ms INTEGER);
                 CREATE TABLE app_settings(setting_key TEXT PRIMARY KEY,value_json TEXT NOT NULL,updated_at_ms INTEGER NOT NULL);",
            )
            .unwrap();
        StudioStore {
            database: crate::storage::Database { connection },
            desktop_root: root.to_path_buf(),
            canonical_project_root: None,
        }
    }

    #[test]
    fn proposal_preview_artifacts_are_confined_to_the_expected_run_directory() {
        let root = std::env::temp_dir().join(format!(
            "track-content-preview-artifacts-{}",
            uuid::Uuid::new_v4()
        ));
        let run_dir = root
            .join("editing-studio")
            .join("studio-fixture")
            .join("compositions")
            .join("composition-1")
            .join("previews")
            .join("run-1");
        std::fs::create_dir_all(&run_dir).unwrap();
        std::fs::write(run_dir.join("preview.mp4"), b"mp4 fixture").unwrap();
        std::fs::write(run_dir.join("report.json"), b"{}").unwrap();
        let store = test_store(&root);

        let (video, report) = store
            .proposal_preview_artifacts("studio-fixture", "composition-1", "run-1")
            .unwrap();

        assert_eq!(video, run_dir.join("preview.mp4").canonicalize().unwrap());
        assert_eq!(report, run_dir.join("report.json").canonicalize().unwrap());
        assert!(
            store
                .proposal_preview_artifacts("..", "composition-1", "run-1")
                .is_err()
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    fn text_clip(clip_id: &str) -> TextClip {
        TextClip {
            clip_id: clip_id.into(),
            track_id: "track-1".into(),
            start_us: 0,
            duration_us: 1_000_000,
            text: "Titre".into(),
            font_size_px: 64.0,
            color_hex: "#FFFFFF".into(),
            x_percent: 50.0,
            y_percent: 20.0,
            alignment: TextAlignment::Center,
            bold: true,
            box_style: None,
        }
    }

    fn proposal(
        proposal_id: &str,
        label: &str,
        revision: u64,
        clip_id: &str,
    ) -> crate::editing_studio::CreativeProposal {
        crate::editing_studio::CreativeProposal {
            proposal_id: proposal_id.into(),
            label: label.into(),
            engine: CompositionRenderEngine::PixiWebcodecs,
            intention: "Intention de test".into(),
            explanation: "Explication de test".into(),
            base_revision: revision,
            operations: vec![ProposalOperation::AddTextClip {
                clip: text_clip(clip_id),
                treatment: None,
            }],
            previews: Vec::new(),
        }
    }

    fn active_set(set_id: &str, composition: &Composition, clip_prefix: &str) -> ProposalSet {
        ProposalSet {
            schema_version: PROPOSALS_SCHEMA_VERSION,
            set_id: set_id.into(),
            project_id: composition.project_id.clone(),
            composition_id: composition.composition_id.clone(),
            created_at_ms: 1_700_000_000_000,
            proposals: vec![
                proposal(
                    "prop-a",
                    "A",
                    composition.revision,
                    &format!("{clip_prefix}-a"),
                ),
                proposal(
                    "prop-b",
                    "B",
                    composition.revision,
                    &format!("{clip_prefix}-b"),
                ),
                proposal(
                    "prop-c",
                    "C",
                    composition.revision,
                    &format!("{clip_prefix}-c"),
                ),
            ],
            status: ProposalSetStatus::Active,
        }
    }

    fn create_completed_preview(
        root: &Path,
        project_id: &str,
        composition_id: &str,
        run_id: &str,
    ) -> PathBuf {
        let path = preview_dir(root, project_id, composition_id, run_id).unwrap();
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(
            path.join("report.json"),
            serde_json::json!({
                "status": "completed",
                "runId": run_id,
                "projectId": project_id,
                "compositionId": composition_id,
            })
            .to_string(),
        )
        .unwrap();
        path
    }

    #[test]
    fn register_and_load_active_set_round_trips() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();

        let set = active_set("set-1", &composition, "title");
        store.register_proposal_set(&set).unwrap();

        let loaded = store
            .active_proposal_set("studio-fixture", &composition.composition_id)
            .unwrap()
            .unwrap();
        assert_eq!(loaded.set_id, "set-1");
        assert_eq!(loaded.proposals.len(), 3);
        assert!(store.load_proposal_set("set-1").unwrap().is_some());
    }

    #[test]
    fn registering_a_new_set_replaces_the_previous_one() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();

        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-2", &composition, "title"))
            .unwrap();

        assert!(store.load_proposal_set("set-1").unwrap().is_none());
        let active = store
            .active_proposal_set("studio-fixture", &composition.composition_id)
            .unwrap()
            .unwrap();
        assert_eq!(active.set_id, "set-2");
    }

    #[test]
    fn failed_active_pointer_update_keeps_the_previous_set_and_previews() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-b",
                ProposalPreview {
                    run_id: "kept-preview".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let preview_path = preview_dir(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "kept-preview",
        )
        .unwrap();
        std::fs::create_dir_all(&preview_path).unwrap();
        let active_pointer = active_key("studio-fixture", &composition.composition_id);
        store
            .database
            .connection
            .execute_batch(&format!(
                "CREATE TRIGGER fail_active_set_update
                 BEFORE UPDATE ON app_settings
                 WHEN OLD.setting_key = '{active_pointer}'
                 BEGIN SELECT RAISE(ABORT, 'forced active pointer failure'); END;",
            ))
            .unwrap();

        let error = store
            .register_proposal_set(&active_set("set-2", &composition, "other"))
            .unwrap_err();

        assert!(error.contains("active") || error.contains("actif"));
        assert!(store.load_proposal_set("set-2").unwrap().is_none());
        assert!(
            store
                .database
                .setting_text(
                    &preview_cleanup_key(
                        "studio-fixture",
                        &composition.composition_id,
                        "kept-preview",
                    )
                    .unwrap(),
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-1"
        );
        assert!(preview_path.is_dir());
    }

    #[test]
    fn failed_previous_manifest_delete_rolls_back_registration_and_keeps_previews() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-b",
                ProposalPreview {
                    run_id: "kept-preview".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let preview_path = preview_dir(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "kept-preview",
        )
        .unwrap();
        std::fs::create_dir_all(&preview_path).unwrap();
        let previous_key = set_key("set-1");
        store
            .database
            .connection
            .execute_batch(&format!(
                "CREATE TRIGGER fail_previous_manifest_delete
                 BEFORE DELETE ON app_settings
                 WHEN OLD.setting_key = '{previous_key}'
                 BEGIN SELECT RAISE(ABORT, 'forced old manifest failure'); END;",
            ))
            .unwrap();

        assert!(
            store
                .register_proposal_set(&active_set("set-2", &composition, "other"))
                .is_err()
        );

        assert!(store.load_proposal_set("set-2").unwrap().is_none());
        assert!(
            store
                .database
                .setting_text(
                    &preview_cleanup_key(
                        "studio-fixture",
                        &composition.composition_id,
                        "kept-preview",
                    )
                    .unwrap(),
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-1"
        );
        assert!(preview_path.is_dir());
    }

    #[test]
    fn registration_refuses_a_composition_revision_changed_before_the_transaction() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        let mut changed = store
            .find_composition("studio-fixture", &composition.composition_id)
            .unwrap();
        changed
            .apply_text_audio_edits(&[crate::editing_studio::TextAudioEdit::SetScript {
                text: "Révision concurrente".into(),
            }])
            .unwrap();
        store.save_composition(&changed).unwrap();

        let tx = store
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let error = ensure_composition_revision_tx(
            &tx,
            "studio-fixture",
            &composition.composition_id,
            composition.revision,
        )
        .unwrap_err();
        drop(tx);

        assert!(error.contains("composition"));
        assert!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn registration_refuses_to_replace_a_set_after_its_active_pointer_snapshot_goes_stale() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();

        // La validation d'un second lot peut se dérouler après la lecture du
        // pointeur, pendant qu'un autre écrivain remplace le lot actif.
        let stale_active_id = store
            .active_proposal_set_id("studio-fixture", &composition.composition_id)
            .unwrap();
        store
            .register_proposal_set(&active_set("set-2", &composition, "replacement"))
            .unwrap();

        let tx = store
            .database
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .unwrap();
        let error = ensure_active_proposal_set_id_tx(
            &tx,
            &active_key("studio-fixture", &composition.composition_id),
            stale_active_id.as_deref(),
        )
        .unwrap_err();
        drop(tx);

        assert!(error.contains("changé"));
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-2"
        );
        assert!(store.load_proposal_set("set-1").unwrap().is_none());
    }

    #[test]
    fn apply_proposal_saves_variant_and_cleans_rejected_previews() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();

        let set = active_set("set-1", &composition, "title");
        store.register_proposal_set(&set).unwrap();
        for (proposal_id, run_id) in [
            ("prop-a", "run-1"),
            ("prop-b", "run-2"),
            ("prop-c", "run-3"),
        ] {
            store
                .record_proposal_preview(
                    "set-1",
                    proposal_id,
                    ProposalPreview {
                        run_id: run_id.into(),
                        status: crate::editing_studio::ProposalPreviewStatus::Completed,
                        start_us: 0,
                        end_us: 8_000_000,
                        error: None,
                    },
                )
                .unwrap();
        }
        for run_id in ["run-1", "run-2", "run-3"] {
            let path = create_completed_preview(
                &root,
                "studio-fixture",
                &composition.composition_id,
                run_id,
            );
            std::fs::write(path.join("preview.mp4"), b"x").unwrap();
        }

        let applied = store.apply_proposal("set-1", "prop-b").unwrap();
        assert_eq!(applied.saved_revision, 2);
        assert_eq!(
            applied.set.status,
            ProposalSetStatus::Applied {
                proposal_id: "prop-b".into()
            }
        );
        assert!(
            applied
                .composition
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "title-b")
        );
        // Variante retenue conservée, variantes rejetées nettoyées.
        assert!(
            preview_dir(
                &root,
                "studio-fixture",
                &composition.composition_id,
                "run-2"
            )
            .unwrap()
            .is_dir()
        );
        assert!(
            !preview_dir(
                &root,
                "studio-fixture",
                &composition.composition_id,
                "run-1"
            )
            .unwrap()
            .exists()
        );
        assert!(
            !preview_dir(
                &root,
                "studio-fixture",
                &composition.composition_id,
                "run-3"
            )
            .unwrap()
            .exists()
        );
        // Le lot appliqué n'est plus actif.
        assert!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .is_none()
        );
        assert!(store.apply_proposal("set-1", "prop-a").is_err());
    }

    #[test]
    fn apply_proposal_accepts_hyperframes_without_silent_fallback() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        let mut set = active_set("set-unsupported", &composition, "title");
        set.proposals[0].engine = CompositionRenderEngine::Hyperframes;
        store.register_proposal_set(&set).unwrap();

        let applied = store.apply_proposal("set-unsupported", "prop-a").unwrap();

        assert_eq!(
            applied.composition.render_engine,
            CompositionRenderEngine::Hyperframes
        );
        assert_eq!(applied.composition.text_clips.len(), 1);
        assert_eq!(
            store
                .find_composition("studio-fixture", &composition.composition_id)
                .unwrap(),
            applied.composition
        );
        assert!(matches!(
            applied.set.status,
            ProposalSetStatus::Applied { .. }
        ));
        assert!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn replacing_applied_set_removes_its_retained_preview() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();

        let first = active_set("set-1", &composition, "title");
        store.register_proposal_set(&first).unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-b",
                ProposalPreview {
                    run_id: "retained-preview".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let retained_path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "retained-preview",
        );
        std::fs::write(retained_path.join("preview.mp4"), b"x").unwrap();

        let applied = store.apply_proposal("set-1", "prop-b").unwrap();
        assert!(retained_path.is_dir());
        store
            .register_proposal_set(&active_set("set-2", &applied.composition, "variante"))
            .unwrap();

        assert!(!retained_path.exists());
        assert!(store.load_proposal_set("set-1").unwrap().is_none());
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-2"
        );
    }

    #[test]
    fn apply_proposal_refuses_stale_revision_without_partial_write() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();

        // La composition avance : le lot devient périmé.
        let mut changed = store
            .find_composition("studio-fixture", &composition.composition_id)
            .unwrap();
        changed
            .apply_text_audio_edits(&[crate::editing_studio::TextAudioEdit::SetScript {
                text: "Nouveau script".into(),
            }])
            .unwrap();
        let changed = store.save_composition(&changed).unwrap();

        let error = store.apply_proposal("set-1", "prop-a").unwrap_err();
        assert!(error.contains("révision"));
        // Aucune écriture partielle : la composition reste sur sa révision avancée.
        let current = store
            .find_composition("studio-fixture", &composition.composition_id)
            .unwrap();
        assert_eq!(current.revision, changed.revision);
        assert_eq!(current.text_clips, changed.text_clips);
        assert_eq!(current.video_clips, changed.video_clips);
        assert!(
            store
                .load_proposal_set("set-1")
                .unwrap()
                .unwrap()
                .is_active()
        );
    }

    #[test]
    fn apply_proposal_rolls_back_composition_and_keeps_previews_if_status_write_fails() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();

        for (proposal_id, run_id) in [("prop-a", "run-a"), ("prop-c", "run-c")] {
            store
                .record_proposal_preview(
                    "set-1",
                    proposal_id,
                    ProposalPreview {
                        run_id: run_id.into(),
                        status: crate::editing_studio::ProposalPreviewStatus::Completed,
                        start_us: 0,
                        end_us: 8_000_000,
                        error: None,
                    },
                )
                .unwrap();
            let path = create_completed_preview(
                &root,
                "studio-fixture",
                &composition.composition_id,
                run_id,
            );
            std::fs::write(path.join("preview.mp4"), b"x").unwrap();
        }
        store
            .database
            .connection
            .execute_batch(
                "CREATE TRIGGER fail_applied_proposal_status
             BEFORE UPDATE ON app_settings
             WHEN OLD.setting_key = 'creative-proposals:set:set-1'
             BEGIN SELECT RAISE(ABORT, 'forced proposal status failure'); END;",
            )
            .unwrap();

        assert!(store.apply_proposal("set-1", "prop-b").is_err());
        let current = store
            .find_composition("studio-fixture", &composition.composition_id)
            .unwrap();
        assert_eq!(current.revision, composition.revision);
        assert!(current.text_clips.is_empty());
        assert!(
            store
                .load_proposal_set("set-1")
                .unwrap()
                .unwrap()
                .is_active()
        );
        for run_id in ["run-a", "run-c"] {
            assert!(
                preview_dir(&root, "studio-fixture", &composition.composition_id, run_id)
                    .unwrap()
                    .is_dir()
            );
            assert!(
                store
                    .database
                    .setting_text(
                        &preview_cleanup_key("studio-fixture", &composition.composition_id, run_id)
                            .unwrap(),
                    )
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn post_commit_cleanup_error_says_apply_was_already_committed() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-c",
                ProposalPreview {
                    run_id: "cleanup-failure".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let preview_path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "cleanup-failure",
        );
        let marker_key = preview_cleanup_key(
            "studio-fixture",
            &composition.composition_id,
            "cleanup-failure",
        )
        .unwrap();
        store
            .database
            .connection
            .execute_batch(&format!(
                "CREATE TRIGGER fail_preview_cleanup_marker_delete
                 BEFORE DELETE ON app_settings
                 WHEN OLD.setting_key = '{marker_key}'
                 BEGIN SELECT RAISE(ABORT, 'forced cleanup marker failure'); END;",
            ))
            .unwrap();

        let error = store.apply_proposal("set-1", "prop-a").unwrap_err();

        assert!(error.contains("appliquées dans SQLite"));
        assert!(matches!(
            store.load_proposal_set("set-1").unwrap().unwrap().status,
            ProposalSetStatus::Applied { ref proposal_id } if proposal_id == "prop-a"
        ));
        let saved = store
            .find_composition("studio-fixture", &composition.composition_id)
            .unwrap();
        assert_eq!(saved.revision, composition.revision + 1);
        assert!(
            saved
                .text_clips
                .iter()
                .any(|clip| clip.clip_id == "title-a")
        );
        assert!(!preview_path.exists());
        assert!(store.database.setting_text(&marker_key).unwrap().is_some());

        store
            .database
            .connection
            .execute_batch("DROP TRIGGER fail_preview_cleanup_marker_delete")
            .unwrap();
        store.retry_deferred_preview_cleanups().unwrap();
        assert!(store.database.setting_text(&marker_key).unwrap().is_none());
    }

    #[test]
    fn discard_proposal_set_removes_manifest_and_previews() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();

        let set = active_set("set-1", &composition, "title");
        store.register_proposal_set(&set).unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-a",
                ProposalPreview {
                    run_id: "run-1".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let synthetic_run_id = uuid::Uuid::new_v4().to_string();
        store
            .record_proposal_preview(
                "set-1",
                "prop-b",
                ProposalPreview {
                    run_id: synthetic_run_id.clone(),
                    status: crate::editing_studio::ProposalPreviewStatus::EngineUnavailable,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: Some("Moteur indisponible".into()),
                },
            )
            .unwrap();
        let synthetic_marker_key = preview_cleanup_key(
            "studio-fixture",
            &composition.composition_id,
            &synthetic_run_id,
        )
        .unwrap();
        let path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "run-1",
        );

        store.discard_proposal_set("set-1").unwrap();
        assert!(!path.exists());
        assert!(store.load_proposal_set("set-1").unwrap().is_none());
        assert!(
            store
                .database
                .setting_text(&synthetic_marker_key)
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn failed_active_pointer_delete_keeps_manifest_and_previews() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-a",
                ProposalPreview {
                    run_id: "kept-preview".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let preview_path = preview_dir(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "kept-preview",
        )
        .unwrap();
        std::fs::create_dir_all(&preview_path).unwrap();
        let active_pointer = active_key("studio-fixture", &composition.composition_id);
        store
            .database
            .connection
            .execute_batch(&format!(
                "CREATE TRIGGER fail_active_pointer_delete
                 BEFORE DELETE ON app_settings
                 WHEN OLD.setting_key = '{active_pointer}'
                 BEGIN SELECT RAISE(ABORT, 'forced active pointer delete failure'); END;",
            ))
            .unwrap();

        assert!(store.discard_proposal_set("set-1").is_err());

        assert!(store.load_proposal_set("set-1").unwrap().is_some());
        assert!(
            store
                .database
                .setting_text(
                    &preview_cleanup_key(
                        "studio-fixture",
                        &composition.composition_id,
                        "kept-preview",
                    )
                    .unwrap(),
                )
                .unwrap()
                .is_none()
        );
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-1"
        );
        assert!(preview_path.is_dir());
    }

    #[test]
    fn late_preview_result_cannot_reopen_an_applied_set() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store.apply_proposal("set-1", "prop-a").unwrap();
        let late_path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "late-preview",
        );

        let error = store
            .record_proposal_preview(
                "set-1",
                "prop-b",
                ProposalPreview {
                    run_id: "late-preview".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap_err();

        assert!(error.contains("appliqué") || error.contains("écarté"));
        assert!(matches!(
            store.load_proposal_set("set-1").unwrap().unwrap().status,
            ProposalSetStatus::Applied { proposal_id } if proposal_id == "prop-a"
        ));
        assert!(!late_path.exists());
    }

    #[test]
    fn late_preview_write_conflicts_with_apply_instead_of_reopening_its_snapshot() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();

        let expected = store.load_proposal_set("set-1").unwrap().unwrap();
        let mut updated = expected.clone();
        updated.proposals[1].previews.push(ProposalPreview {
            run_id: "late-preview".into(),
            status: crate::editing_studio::ProposalPreviewStatus::Completed,
            start_us: 0,
            end_us: 8_000_000,
            error: None,
        });
        store.apply_proposal("set-1", "prop-a").unwrap();

        assert!(
            store
                .save_active_proposal_set_if_current(&expected, &updated, &[])
                .is_err()
        );
        let stored = store.load_proposal_set("set-1").unwrap().unwrap();
        assert!(matches!(
            stored.status,
            ProposalSetStatus::Applied { ref proposal_id } if proposal_id == "prop-a"
        ));
        assert!(stored.proposals[1].previews.is_empty());
    }

    #[test]
    fn late_preview_write_conflicts_with_replacement_without_resurrecting_old_set() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();

        let expected = store.load_proposal_set("set-1").unwrap().unwrap();
        let mut updated = expected.clone();
        updated.proposals[1].previews.push(ProposalPreview {
            run_id: "late-preview".into(),
            status: crate::editing_studio::ProposalPreviewStatus::Completed,
            start_us: 0,
            end_us: 8_000_000,
            error: None,
        });
        store
            .register_proposal_set(&active_set("set-2", &composition, "replacement"))
            .unwrap();

        assert!(
            store
                .save_active_proposal_set_if_current(&expected, &updated, &[])
                .is_err()
        );
        assert!(store.load_proposal_set("set-1").unwrap().is_none());
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-2"
        );
    }

    #[test]
    fn stale_discard_cannot_clear_a_replacement_set_pointer() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        let stale_set = store.load_proposal_set("set-1").unwrap().unwrap();
        store
            .register_proposal_set(&active_set("set-2", &composition, "replacement"))
            .unwrap();

        assert!(
            store
                .delete_active_proposal_set_if_current(&stale_set)
                .is_err()
        );
        assert!(store.load_proposal_set("set-1").unwrap().is_none());
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-2"
        );
    }

    #[test]
    fn late_preview_after_replacement_is_compensated_without_resurrecting_old_set() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-2", &composition, "replacement"))
            .unwrap();
        let late_path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "late-preview",
        );

        assert!(
            store
                .record_proposal_preview_for_composition(
                    "set-1",
                    "studio-fixture",
                    &composition.composition_id,
                    "prop-b",
                    ProposalPreview {
                        run_id: "late-preview".into(),
                        status: crate::editing_studio::ProposalPreviewStatus::Completed,
                        start_us: 0,
                        end_us: 8_000_000,
                        error: None,
                    },
                )
                .is_err()
        );

        assert!(!late_path.exists());
        assert!(store.load_proposal_set("set-1").unwrap().is_none());
        assert_eq!(
            store
                .active_proposal_set("studio-fixture", &composition.composition_id)
                .unwrap()
                .unwrap()
                .set_id,
            "set-2"
        );
    }

    #[test]
    fn timed_out_preview_cleanup_waits_for_its_late_terminal_report() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        let run_id = "timeout-preview";
        let marker_key =
            preview_cleanup_key("studio-fixture", &composition.composition_id, run_id).unwrap();
        let path =
            preview_dir(&root, "studio-fixture", &composition.composition_id, run_id).unwrap();

        // Le CLI passe ici après ses 15 minutes d’attente : le rapport du
        // moteur et le dossier peuvent encore être absents, mais le nettoyage
        // est suivi dans SQLite avec son identité de run.
        store
            .defer_preview_cleanup("studio-fixture", &composition.composition_id, run_id)
            .unwrap();
        store.retry_deferred_preview_cleanups().unwrap();
        assert!(store.database.setting_text(&marker_key).unwrap().is_some());

        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("preview.mp4"), b"in progress").unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-b",
                ProposalPreview {
                    run_id: run_id.into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Failed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: Some("Délai dépassé".into()),
                },
            )
            .unwrap();
        store
            .register_proposal_set(&active_set("set-2", &composition, "replacement"))
            .unwrap();

        assert!(path.is_dir());
        assert!(store.database.setting_text(&marker_key).unwrap().is_some());

        create_completed_preview(&root, "studio-fixture", &composition.composition_id, run_id);
        store.retry_deferred_preview_cleanups().unwrap();

        assert!(!path.exists());
        assert!(store.database.setting_text(&marker_key).unwrap().is_none());
    }

    #[test]
    fn deferred_preview_cleanup_keeps_the_directory_when_report_is_missing_or_mismatched() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        let run_id = "unverified-preview";
        let marker_key =
            preview_cleanup_key("studio-fixture", &composition.composition_id, run_id).unwrap();
        let path =
            preview_dir(&root, "studio-fixture", &composition.composition_id, run_id).unwrap();
        std::fs::create_dir_all(&path).unwrap();
        store
            .defer_preview_cleanup("studio-fixture", &composition.composition_id, run_id)
            .unwrap();

        store.retry_deferred_preview_cleanups().unwrap();
        assert!(path.is_dir());
        assert!(store.database.setting_text(&marker_key).unwrap().is_some());

        std::fs::write(
            path.join("report.json"),
            serde_json::json!({
                "status": "completed",
                "runId": "different-run",
                "projectId": "studio-fixture",
                "compositionId": composition.composition_id.clone(),
            })
            .to_string(),
        )
        .unwrap();
        store.retry_deferred_preview_cleanups().unwrap();
        assert!(path.is_dir());
        assert!(store.database.setting_text(&marker_key).unwrap().is_some());
    }

    #[test]
    fn failed_preview_manifest_write_compensates_only_the_unrecorded_preview() {
        let root =
            std::env::temp_dir().join(format!("track-content-proposals-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut store = test_store(&root);
        let composition = store
            .save_composition(&Composition::blank("studio-fixture", "Montage"))
            .unwrap();
        store
            .register_proposal_set(&active_set("set-1", &composition, "title"))
            .unwrap();
        store
            .record_proposal_preview(
                "set-1",
                "prop-a",
                ProposalPreview {
                    run_id: "kept-preview".into(),
                    status: crate::editing_studio::ProposalPreviewStatus::Completed,
                    start_us: 0,
                    end_us: 8_000_000,
                    error: None,
                },
            )
            .unwrap();
        let kept_path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "kept-preview",
        );
        let late_path = create_completed_preview(
            &root,
            "studio-fixture",
            &composition.composition_id,
            "late-preview",
        );
        let manifest_key = set_key("set-1");
        store
            .database
            .connection
            .execute_batch(&format!(
                "CREATE TRIGGER fail_preview_manifest_update
                 BEFORE UPDATE ON app_settings
                 WHEN OLD.setting_key = '{manifest_key}'
                 BEGIN SELECT RAISE(ABORT, 'forced preview manifest failure'); END;",
            ))
            .unwrap();

        assert!(
            store
                .record_proposal_preview(
                    "set-1",
                    "prop-b",
                    ProposalPreview {
                        run_id: "late-preview".into(),
                        status: crate::editing_studio::ProposalPreviewStatus::Completed,
                        start_us: 0,
                        end_us: 8_000_000,
                        error: None,
                    },
                )
                .is_err()
        );

        assert!(kept_path.is_dir());
        assert!(!late_path.exists());
        assert!(
            store.load_proposal_set("set-1").unwrap().unwrap().proposals[1]
                .previews
                .is_empty()
        );
    }
}
