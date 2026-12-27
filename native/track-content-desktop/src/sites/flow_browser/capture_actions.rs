//! Actions de capture et d’import déclenchées par une personne (Lot B1).
//!
//! Chaque refus est une phrase affichable : l’appelant la publie dans
//! `footerErrors`, aucun clic ne disparaît en silence.

use super::{FlowBrowser, PageState, controller, media_import, saved_page_url};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MISSING_CONTROLLER: &str = "Active d’abord « Capturer des médias ».";
const NOTHING_SELECTED: &str = "Sélectionne au moins un média sur la page avant d’importer.";
/// Délai minimal avant qu’un clic utilisateur sur « Relancer la session »
/// n’interrompe un processus CEF bloqué en fermeture.
const FORCE_CLOSE_RETRY_AFTER: Duration = Duration::from_secs(2);

/// Résultat d’un clic sur « Capturer des médias ».
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::sites) enum PickerToggle {
    /// Le sélecteur a reçu l’ordre d’activation ou de pause.
    Toggled,
    /// La sélection démarrera dès que le mode capture sera connecté.
    Armed,
    /// Un second clic a annulé l’activation encore en attente.
    Cancelled,
}

/// Demandes à destination de l’interface. Les compteurs ne sont jamais remis à
/// zéro : une lecture de l’état (interface, agent) ne consomme pas la demande.
#[derive(Debug, Default)]
pub(super) struct UiSignals {
    project_selector: u64,
    media_imported: u64,
    imported_project_id: String,
}

impl UiSignals {
    fn as_json(&self) -> serde_json::Value {
        serde_json::json!({
            "projectSelector": self.project_selector,
            "mediaImported": self.media_imported,
            "importedProjectId": self.imported_project_id,
        })
    }
}

impl FlowBrowser {
    pub(super) fn request_project_selector(&mut self) {
        self.ui_signals.project_selector += 1;
        self.state_push_pending = true;
    }

    /// Prévient le Studio que le hub média de ce projet a changé.
    pub(super) fn announce_imported_media(&mut self, project_id: String) {
        self.ui_signals.media_imported += 1;
        self.ui_signals.imported_project_id = project_id;
        self.state_push_pending = true;
    }

    pub(in crate::sites) fn ui_signals(&self) -> serde_json::Value {
        self.ui_signals.as_json()
    }

    /// Active, met en pause ou annule la capture demandée par une personne.
    ///
    /// Le premier clic passe en mode contrôlé : Chromium redémarre une fois et
    /// restaure les onglets, puis la sélection reprend seule.
    pub(in crate::sites) fn toggle_media_picker_for_user(&mut self) -> Result<PickerToggle, String> {
        if self.resume_picker_after_mode_switch {
            self.resume_picker_after_mode_switch = false;
            self.set_status("Capture annulée · les onglets restent ouverts.");
            return Ok(PickerToggle::Cancelled);
        }
        if self.closing_started.is_some() {
            return Err("Le navigateur termine sa fermeture; réessaie dans un instant.".to_owned());
        }
        self.refuse_during_import()?;
        if self.active_human_verification_kind().is_some() {
            return Err(
                "Termine d’abord la connexion ou la vérification affichée dans la page, puis relance la capture."
                    .to_owned(),
            );
        }
        if !self.controlled {
            self.switch_mode(true)?;
            // `switch_mode` publie son propre état de fermeture : le message
            // destiné à la personne doit être écrit après lui.
            self.resume_picker_after_mode_switch = true;
            self.set_status("Activation de la capture média · réouverture rapide des onglets…");
            return Ok(PickerToggle::Armed);
        }
        if self.controls_ready() {
            self.toggle_media_picker()?;
            return Ok(PickerToggle::Toggled);
        }
        if self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.busy())
        {
            return Err("La sélection se prépare déjà; patiente un instant.".to_owned());
        }
        if self.controller.as_ref().is_some_and(|controller| {
            controller.state.phase == controller::Phase::Disconnected
                && controller.state.error.is_some()
        }) {
            // Le worker s’est arrêté : la prochaine synchronisation en démarre un neuf.
            self.controller = None;
        }
        self.resume_picker_after_mode_switch = true;
        self.pending_open |= !self.is_process_running();
        self.set_status("Connexion au sélecteur de médias…");
        Ok(PickerToggle::Armed)
    }

    /// Importe la sélection, ou poursuit l’opération laissée en suspens.
    pub(in crate::sites) fn trigger_media_import(&mut self) -> Result<(), String> {
        let controller = self.controller.as_ref().ok_or(MISSING_CONTROLLER)?;
        if controller.state.pending_import.is_some() {
            return self.reverify_pending_import();
        }
        self.refuse_during_import()?;
        if self.retryable_failures().is_some() {
            return self.retry_failed_media_imports();
        }
        let controller = self.controller.as_ref().ok_or(MISSING_CONTROLLER)?;
        if controller.state.phase.selected() == 0 {
            return Err(NOTHING_SELECTED.to_owned());
        }
        let selection_ids = controller
            .state
            .selection_ids
            .clone()
            .filter(|ids| !ids.is_empty())
            .ok_or("La sélection se synchronise; relance l’import dans un instant.")?;
        if !self.has_current_project_context() {
            if let Some(error) = self.project_poll_error.as_ref() {
                return Err(format!("Le projet cible n’a pas pu être vérifié : {error}"));
            }
            self.import_after_project_choice = Some((
                controller.target_id().to_owned(),
                controller.state.page.clone(),
                selection_ids,
            ));
            self.request_project_selector();
            self.set_status("Choisis un projet pour enregistrer les médias sélectionnés.");
            return Ok(());
        }
        let project = self.bound_project()?;
        self.send_to_controller(controller::Command::ImportDeferred {
            project,
            expected_selection_ids: selection_ids,
        })
    }

    /// Reprend la vérification d’un import interrompu, sans retélécharger.
    pub(in crate::sites) fn reverify_pending_import(&mut self) -> Result<(), String> {
        let (operation_id, project_id, _) = self.idle_pending_import("vérifier")?;
        let project = self.bound_project()?;
        if project.project_id != project_id {
            return Err(
                "Reviens au projet de cet import avant d’en reprendre la vérification.".to_owned(),
            );
        }
        self.send_to_controller(controller::Command::Reverify {
            project,
            operation_id,
        })
    }

    /// Relance uniquement les médias en échec du dernier rapport.
    pub(in crate::sites) fn retry_failed_media_imports(&mut self) -> Result<(), String> {
        if self.controller.is_none() {
            return Err(MISSING_CONTROLLER.to_owned());
        }
        self.refuse_during_import()?;
        let (operation_id, selection_indexes) = self
            .retryable_failures()
            .ok_or("Aucun média en échec à relancer pour ce projet.")?;
        let project = self.bound_project()?;
        self.send_to_controller(controller::Command::RetryImport {
            project,
            operation_id,
            selection_indexes,
        })
    }

    /// Libère le projet : le reçu et les fichiers déjà reçus restent sur disque.
    pub(in crate::sites) fn release_pending_import(&mut self) -> Result<(), String> {
        let (_, _, directory) = self.idle_pending_import("libérer")?;
        if let Some(controller) = self.controller.as_mut() {
            controller.state.pending_import = None;
            controller.state.error = None;
        }
        self.set_status(format!(
            "Reprise abandonnée · fichiers et reçu conservés dans {directory}."
        ));
        self.state_push_pending = true;
        Ok(())
    }

    /// Ouvre dans l’Explorateur le dossier de l’import en attente ou du dernier rapport.
    pub(in crate::sites) fn open_media_import_folder(&self) -> Result<(), String> {
        let directory = self
            .controller
            .as_ref()
            .and_then(|controller| {
                let state = &controller.state;
                let pending = state.pending_import.as_ref().map(|item| &item.directory);
                pending.or_else(|| state.import_report.as_ref().map(|report| &report.directory))
            })
            .ok_or("Aucun dossier d’import disponible pour le moment.")?;
        let root = crate::desktop_data::root()?.join("artifacts/sites");
        let folder = bounded_import_folder(Path::new(directory), &root)?;
        crate::system_command::background_command("explorer.exe")
            .arg(folder)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Impossible d’ouvrir l’Explorateur Windows : {error}"))
    }

    /// Reprend les téléchargements conservés, manuels et pilotés.
    pub(in crate::sites) fn retry_downloads_for_user(&mut self) -> Result<(), String> {
        let native = self.native_downloads.retry_available();
        let controlled = self.controlled_download_retry_available();
        if !native && !controlled {
            return Err("Aucun téléchargement conservé à reprendre.".to_owned());
        }
        if native {
            self.native_downloads.retry_pending();
        }
        if controlled {
            self.send_to_controller(controller::Command::RetryDownloads)?;
        }
        self.set_status("Reprise des téléchargements conservés…");
        Ok(())
    }

    pub(super) fn download_retry_available(&self) -> bool {
        self.native_downloads.retry_available() || self.controlled_download_retry_available()
    }

    fn preserve_live_pages_for_relaunch(&mut self) {
        if !self.startup_pages.is_empty() || self.pages.is_empty() {
            return;
        }
        let active_page_id = self.active_page_id;
        let mut next_active_index = 0;
        let mut pages = Vec::new();
        for page in &self.pages {
            if let Some(url) = saved_page_url(&page.url) {
                if Some(page.id) == active_page_id {
                    next_active_index = pages.len();
                }
                pages.push(PageState {
                    url,
                    session_id: page.session_id.clone(),
                });
            }
        }
        if !pages.is_empty() {
            self.requested_url = pages[next_active_index].url.clone();
            self.startup_pages = pages;
            self.startup_active_index = next_active_index;
            self.restore_on_next_open = false;
        }
    }

    /// Relance la vue après un échec, ou débloque immédiatement une fermeture CEF figée.
    pub(in crate::sites) fn retry_presentation_for_user(&mut self) -> Result<(), String> {
        if let Some(started) = self.closing_started {
            self.preserve_live_pages_for_relaunch();
            self.pending_open = true;
            self.state_push_pending = true;
            if self.session.is_none() {
                self.closing_started = None;
                self.closing_error = None;
                self.error_feedback = None;
                self.startup_retry_used = false;
                self.set_status("Relance du navigateur…");
                return Ok(());
            }
            if started.elapsed() < FORCE_CLOSE_RETRY_AFTER {
                if let Some(session) = self.session.as_ref() {
                    session.component.ensure_parent_enabled();
                    let _ = session.component.send(super::Command::Close);
                }
                self.set_status("Fermeture en cours · relance automatique dans un instant…");
                return Ok(());
            }
            if let Some(mut session) = self.session.take() {
                let executable = session.record.as_ref().map(|record| record.executable.clone());
                session
                    .component
                    .force_terminate_and_release_parent(executable.as_deref());
            }
            self.controller.take();
            self.closing_started = None;
            self.closing_error = None;
            self.error_feedback = None;
            self.startup_retry_used = false;
            self.snapshot_restore_generation = None;
            self.advance_session_generation();
            self.pending_open = true;
            self.set_status("Session CEF réinitialisée · relance du navigateur…");
            return Ok(());
        }
        if !self.can_retry_open() {
            return if self.has_page_view() {
                if let Some(session) = self.session.as_ref() {
                    session.component.ensure_parent_enabled();
                }
                self.clear_error_feedback();
                Ok(())
            } else {
                Err("Le navigateur démarre encore; la relance sera possible en cas d’échec.".to_owned())
            };
        }
        if self.retry_pending_startup() {
            return Ok(());
        }
        let selected = self
            .active_page_id
            .filter(|id| self.pages.iter().any(|page| page.id == *id))
            .or_else(|| self.pages.first().map(|page| page.id));
        self.reopen_cached_pages(selected)?;
        self.closing_error = None;
        self.set_status("Nouvelle tentative · reprise des onglets du Navigateur…");
        Ok(())
    }

    fn controlled_download_retry_available(&self) -> bool {
        self.controller
            .as_ref()
            .is_some_and(|controller| controller.state.download_retry_available)
    }

    fn refuse_during_import(&self) -> Result<(), String> {
        let state = self.controller.as_ref().map(|controller| &controller.state);
        if state.is_some_and(|state| state.pending_import.is_some() && !state.phase.busy()) {
            return Err(
                "Un import attend sa vérification : utilise « Vérifier » ou « Libérer »."
                    .to_owned(),
            );
        }
        if self.native_downloads.busy()
            || state.is_some_and(|state| state.phase.import_in_progress())
        {
            return Err("Un import est en cours; attends sa fin.".to_owned());
        }
        Ok(())
    }

    fn idle_pending_import(&self, action: &str) -> Result<(String, String, String), String> {
        let state = &self.controller.as_ref().ok_or(MISSING_CONTROLLER)?.state;
        if state.phase.busy() {
            return Err("Un import est en cours; attends sa fin.".to_owned());
        }
        state
            .pending_import
            .as_ref()
            .map(|pending| {
                (
                    pending.operation_id.clone(),
                    pending.project_id.clone(),
                    pending.directory.clone(),
                )
            })
            .ok_or_else(|| format!("Aucun import en attente à {action}."))
    }

    /// Opération et index relançables du dernier rapport du projet courant.
    fn retryable_failures(&self) -> Option<(String, Vec<usize>)> {
        let project = self.project.as_ref()?;
        let report = self.controller.as_ref()?.state.import_report.as_ref()?;
        if report.project_id != project.project_id || !report.operation_id.starts_with("browser-") {
            return None;
        }
        let indexes = report
            .failures
            .iter()
            .map(|failure| failure.selection_index)
            .filter(|index| *index > 0)
            .collect::<Vec<_>>();
        (!indexes.is_empty()).then(|| (report.operation_id.clone(), indexes))
    }

    fn bound_project(&self) -> Result<media_import::Project, String> {
        self.project
            .clone()
            .ok_or_else(|| "Choisis d’abord un projet cible pour cet import.".to_owned())
    }

    fn send_to_controller(&mut self, command: controller::Command) -> Result<(), String> {
        self.controller
            .as_mut()
            .ok_or(MISSING_CONTROLLER)?
            .send(command)
    }
}

/// Résout `candidate` et refuse tout chemin hors de `root` (liens compris).
fn bounded_import_folder(candidate: &Path, root: &Path) -> Result<PathBuf, String> {
    let missing = |error: std::io::Error| format!("Dossier d’import introuvable : {error}");
    let root = root.canonicalize().map_err(missing)?;
    let folder = candidate.canonicalize().map_err(missing)?;
    if folder == root || !folder.starts_with(&root) || !folder.is_dir() {
        return Err("Le dossier d’import est hors du stockage des médias.".to_owned());
    }
    // L’Explorateur n’accepte pas le préfixe étendu produit par `canonicalize`.
    let display = folder.to_string_lossy();
    Ok(match display.strip_prefix(r"\\?\") {
        Some(plain) if !plain.starts_with("UNC\\") => PathBuf::from(plain),
        _ => folder,
    })
}

#[cfg(test)]
#[path = "capture_actions_tests.rs"]
mod tests;
