//! Small browser controls in the existing Sites toolbar.
use super::{FlowBrowser, controller};
use eframe::egui;

fn select_media_button(ui: &mut egui::Ui, ready: bool, has_project: bool, picking: bool) -> bool {
    let label = if picking {
        "Terminer la sélection"
    } else {
        "Sélectionner les médias"
    };
    ui.add_enabled(ready && has_project, egui::Button::new(label))
        .on_hover_text(
            "Clique ensuite sur les vignettes Flow; un contour vert indique chaque média retenu.",
        )
        .clicked()
}

fn import_media_button(
    ui: &mut egui::Ui,
    ready: bool,
    picking: bool,
    selected: usize,
    has_project: bool,
) -> bool {
    ui.add_enabled(
        ready && !picking && selected > 0 && has_project,
        egui::Button::new(format!("Importer ({selected})")),
    )
    .on_hover_text("Enregistre les médias sélectionnés dans le projet cible.")
    .clicked()
}

impl FlowBrowser {
    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_controlled(&mut self) {
        // The dock diagnostic uses only its loopback fixture and an isolated
        // profile, so exercise the same controlled UI as the media workflow.
        self.controlled = true;
    }

    #[cfg(test)]
    pub(in crate::sites) fn set_ui_test_controlled(&mut self) {
        self.controlled = true;
    }

    pub fn is_controlled(&self) -> bool {
        self.controlled
    }

    /// Add the media buttons in right-to-left order inside the compact dock's
    /// address row: Importer, then Sélectionner, so they read left-to-right
    /// after Aller.
    pub fn media_toolbar_buttons_rtl_ui(&mut self, ui: &mut egui::Ui) {
        self.media_buttons_ui(ui, true);
    }

    pub fn controls_ui(&mut self, ui: &mut egui::Ui) {
        let switching = self.closing_started.is_some();
        let mut result = Ok(());

        if self.controlled {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(!switching, egui::Button::new("Connexion Google"))
                    .on_hover_text("Rouvre le profil sans sélection de page pour te connecter ou changer de compte.")
                    .clicked()
                {
                    self.resume_picker_after_mode_switch = false;
                    result = self.switch_mode(false);
                }
                self.media_buttons_ui(ui, false);
            });
        } else {
            ui.horizontal_wrapped(|ui| self.begin_selection_button_ui(ui));
        }

        if let Err(error) = result {
            self.status = error;
        }
        self.controls_status_ui(ui);
    }

    /// Compact-dock variant: the Google reconnect button stays in the full
    /// Sites screen, while the media actions can sit beside the address bar.
    pub fn compact_controls_ui(&mut self, ui: &mut egui::Ui) {
        if self.controlled {
            ui.horizontal_wrapped(|ui| self.media_buttons_ui(ui, false));
        } else {
            ui.horizontal_wrapped(|ui| self.begin_selection_button_ui(ui));
        }
        self.controls_status_ui(ui);
    }

    pub fn controls_status_ui(&mut self, ui: &mut egui::Ui) {
        let ready = self.controls_ready() && !self.resume_picker_after_mode_switch;
        let picking = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.picking);
        let selected = self
            .controller
            .as_ref()
            .map(|controller| controller.state.selected)
            .unwrap_or(0);

        if let Some(project) = &self.project {
            ui.small(format!("Projet cible : {}", project.title));
        } else {
            ui.small("Sélectionne d’abord un projet dans Track Content pour importer les médias.");
        }

        if !self.controlled {
            ui.small("Connecte-toi à Google Flow dans cette page, puis clique sur « Commencer la sélection ». Le profil et la session Flow sont conservés pendant le redémarrage.");
        } else if !ready {
            ui.small("Préparation du navigateur et de la sélection…");
        } else if picking {
            ui.small("Sélection en cours : clique sur les images ou vidéos Flow. Re-clique pour retirer un média, puis termine la sélection.");
        } else if selected > 0 {
            ui.small(format!(
                "{selected} média(s) prêt(s) · clique sur « Importer » pour les ajouter au projet."
            ));
        } else {
            ui.small("Clique sur « Sélectionner les médias », puis sur les vignettes Flow. Pour récupérer un original, lance son téléchargement dans Flow : il sera rattaché au même projet.");
        }

        if let Some(controller) = &self.controller {
            if !controller.state.notice.is_empty() {
                ui.small(&controller.state.notice);
            }
            if let Some(error) = &controller.state.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        }
        ui.small(&self.status);
    }

    fn begin_selection_button_ui(&mut self, ui: &mut egui::Ui) {
        let switching = self.closing_started.is_some();
        let label = if switching {
            "Préparation de la sélection…"
        } else {
            "Commencer la sélection"
        };
        let has_project = self.project.is_some();
        if ui
            .add_enabled(!switching && has_project, egui::Button::new(label))
            .on_hover_text("Après la connexion à Flow, active en un clic le sélecteur de médias dans cette page.")
            .clicked()
        {
            self.resume_picker_after_mode_switch = true;
            if let Err(error) = self.switch_mode(true) {
                self.resume_picker_after_mode_switch = false;
                self.status = error;
            }
        }
    }

    fn media_buttons_ui(&mut self, ui: &mut egui::Ui, right_to_left: bool) {
        let ready = self.controls_ready() && !self.resume_picker_after_mode_switch;
        let picking = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.picking);
        let selected = self
            .controller
            .as_ref()
            .map(|controller| controller.state.selected)
            .unwrap_or(0);
        let has_project = self.project.is_some();
        let (selection_clicked, import_clicked) = if right_to_left {
            let import_clicked = import_media_button(ui, ready, picking, selected, has_project);
            let selection_clicked = select_media_button(ui, ready, has_project, picking);
            (selection_clicked, import_clicked)
        } else {
            let selection_clicked = select_media_button(ui, ready, has_project, picking);
            let import_clicked = import_media_button(ui, ready, picking, selected, has_project);
            (selection_clicked, import_clicked)
        };

        let result = if selection_clicked {
            self.controller
                .as_ref()
                .map(|controller| controller.send(controller::Command::Picker(!picking)))
                .unwrap_or(Ok(()))
        } else if import_clicked {
            match (&self.controller, &self.project) {
                (Some(controller), Some(project)) => {
                    controller.send(controller::Command::Import(project.clone()))
                }
                _ => Ok(()),
            }
        } else {
            Ok(())
        };

        if let Err(error) = result {
            self.status = error;
        }
    }
}
