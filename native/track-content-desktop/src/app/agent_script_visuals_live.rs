//! Live selection, reload and draft save for `Visuels du script`.
//!
//! Curation edits themselves flow through the shared CLI/domain
//! `script_visuals_edit` module; this handler only drives the open panel state
//! so an agent can resolve an external-revision conflict or persist a clean
//! draft without duplicating the store logic.

use super::TrackContentApp;
use crate::agent_runtime::contract::StudioScriptVisualsOperation;
use crate::editing_studio::StudioStore;

pub(super) fn apply(
    app: &mut TrackContentApp,
    project_id: &str,
    operation: &StudioScriptVisualsOperation,
) -> Result<(), String> {
    app.ensure_agent_studio_project(project_id)?;
    let active_composition_id = app
        .workspaces
        .editing_studio
        .composition
        .active
        .as_ref()
        .filter(|composition| composition.project_id == project_id)
        .map(|composition| composition.composition_id.clone());
    let ui = &mut app.workspaces.editing_studio_ui.script_visuals;
    let target_composition_id = ui
        .loaded_composition_id
        .clone()
        .or(active_composition_id);
    match operation {
        StudioScriptVisualsOperation::Select {
            placement_id,
            candidate_id,
            passage_id,
        } => {
            if ui.document.is_none() {
                let store = StudioStore::open()?;
                let loaded = store
                    .load_script_visual_document_for_composition(
                        project_id,
                        target_composition_id.as_deref(),
                    )?
                    .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
                ui.observed_document_identity =
                    Some((loaded.document_id.clone(), loaded.revision));
                ui.loaded_composition_id = loaded.composition_id.clone().or(target_composition_id);
                ui.document = Some(loaded);
                ui.loaded = true;
            }
            let document = ui
                .document
                .as_ref()
                .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
            if let Some(id) = placement_id
                && !document
                    .placements
                    .iter()
                    .any(|placement| placement.placement_id == *id)
            {
                return Err("Le placement demandé n’existe pas dans le document courant.".into());
            }
            if let Some(id) = candidate_id
                && document.candidate(id).is_none()
            {
                return Err("Le candidat demandé n’existe pas dans le document courant.".into());
            }
            if let Some(id) = passage_id
                && document.passage(id).is_none()
            {
                return Err("Le passage demandé n’existe pas dans le document courant.".into());
            }
            if let Some(id) = placement_id {
                ui.selected_placement_id = Some(id.clone());
            }
            if let Some(id) = candidate_id {
                ui.selected_candidate_id = Some(id.clone());
            }
            if let Some(id) = passage_id {
                ui.selected_passage_id = Some(id.clone());
            }
        }
        StudioScriptVisualsOperation::ReloadDocument {
            confirm_discard_dirty,
        } => {
            if ui.dirty && !*confirm_discard_dirty {
                return Err(
                    "Le brouillon local a des modifications non enregistrées; confirme leur abandon pour recharger le document."
                        .into(),
                );
            }
            let store = StudioStore::open()?;
            let document = store
                .load_script_visual_document_for_composition(
                    project_id,
                    target_composition_id.as_deref(),
                )?
                .ok_or("Aucun document Visuels du script n’existe pour ce projet.")?;
            ui.loaded_composition_id = document.composition_id.clone().or(target_composition_id);
            ui.document = Some(document.clone());
            ui.loaded = true;
            ui.loading = false;
            ui.dirty = false;
            ui.reload_confirmation = false;
            ui.external_revision_pending = false;
            ui.error = None;
            ui.observed_document_identity = Some((document.document_id, document.revision));
            ui.notice = Some("Document Visuels du script rechargé.".into());
        }
        StudioScriptVisualsOperation::SaveDraft {} => {
            if ui.external_revision_pending {
                return Err(
                    "Une révision externe est disponible; recharge ou résous le conflit avant d’enregistrer."
                        .into(),
                );
            }
            let Some(document) = ui.document.clone() else {
                return Err("Aucun document Visuels du script n’est ouvert.".into());
            };
            let mut store = StudioStore::open()?;
            if let Some(observed) = ui.observed_document_identity.as_ref() {
                let current_identity = store.script_visual_document_identity_for_composition(
                    project_id,
                    document
                        .composition_id
                        .as_deref()
                        .or(target_composition_id.as_deref()),
                )?;
                if current_identity.as_ref() != Some(observed) {
                    ui.external_revision_pending = true;
                    return Err(
                        "Le document a changé sur disque depuis son ouverture; recharge avant d’enregistrer."
                            .into(),
                    );
                }
            }
            let saved = store.save_script_visual_document(&document)?;
            ui.observed_document_identity = Some((saved.document_id.clone(), saved.revision));
            ui.document = Some(saved);
            ui.dirty = false;
            ui.external_revision_pending = false;
            ui.error = None;
            ui.notice = Some("Brouillon Visuels du script enregistré.".into());
        }
    }
    Ok(())
}
