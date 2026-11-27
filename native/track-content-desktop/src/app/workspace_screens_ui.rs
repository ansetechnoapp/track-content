//! Settings, projects, and imports.

use super::{Database, ProjectCreationStep, TrackContentApp, egui, mpsc};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(super) struct SettingsIoState {
    active: Option<(SettingsIoAction, Receiver<Result<(), String>>)>,
}

#[derive(Clone)]
enum SettingsIoAction {
    Density(crate::ui_theme::Density),
    Appearance {
        selected: crate::ui_theme::Appearance,
        previous: crate::ui_theme::Appearance,
    },
    RestoreBrowserTabs(bool),
    RollbackBrowserTabs {
        previous: bool,
        cause: String,
    },
    OpenDataDirectory(std::path::PathBuf),
}

impl TrackContentApp {
    pub(super) fn browser_screen(&mut self, ui: &mut egui::Ui) -> Option<egui::Rect> {
        let (horizontal, vertical) = browser_screen_insets(ui.available_size());
        let mut browser_rect = None;
        let mut return_to_previous = false;
        let mut selected_surface = None;
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(horizontal, vertical))
            .show(ui, |ui| {
                (browser_rect, return_to_previous, selected_surface) =
                    self.workspaces.sites_workspace.navigator_browser_ui(
                        ui,
                        &mut self.workspaces.webview_host,
                        None,
                        self.shell.browser_surface,
                    );
            });
        if let Some(surface) =
            selected_surface.filter(|surface| *surface != self.shell.browser_surface)
        {
            self.open_or_focus_tab(super::WorkspaceTab::browser(surface));
        }
        if return_to_previous {
            self.toggle_browser_screen();
            None
        } else {
            browser_rect
        }
    }

    /// True while the settings worker owns the single profile-preference write.
    pub(super) fn settings_write_in_flight(&self) -> bool {
        self.shell.settings_io.active.is_some()
    }

    pub(super) fn save_ui_density(&mut self, density: crate::ui_theme::Density) {
        let _ = self.try_save_ui_density(density);
    }

    pub(super) fn try_save_ui_density(
        &mut self,
        density: crate::ui_theme::Density,
    ) -> Result<(), String> {
        if density == self.shell.ui_density {
            return Ok(());
        }
        self.try_start_settings_io(SettingsIoAction::Density(density))
    }

    pub(super) fn save_ui_appearance(
        &mut self,
        appearance: crate::ui_theme::Appearance,
        ctx: &egui::Context,
    ) {
        let _ = self.try_save_ui_appearance(appearance, ctx);
    }

    pub(super) fn try_save_ui_appearance(
        &mut self,
        appearance: crate::ui_theme::Appearance,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if appearance == self.shell.ui_appearance {
            return Ok(());
        }
        if self.shell.settings_io.active.is_some() {
            return Err("Une autre préférence est en cours d’enregistrement.".into());
        }
        let previous = self.shell.ui_appearance;
        self.shell.ui_appearance = appearance;
        appearance.apply(ctx);
        crate::ui_theme::configure(ctx, self.shell.ui_density);
        let result = self.try_start_settings_io(SettingsIoAction::Appearance {
            selected: appearance,
            previous,
        });
        if result.is_err() {
            self.shell.ui_appearance = previous;
            previous.apply(ctx);
            crate::ui_theme::configure(ctx, self.shell.ui_density);
        }
        ctx.request_repaint();
        result
    }

    pub(super) fn save_browser_restore_tabs(&mut self, enabled: bool) {
        let _ = self.try_save_browser_restore_tabs(enabled);
    }

    pub(super) fn try_save_browser_restore_tabs(&mut self, enabled: bool) -> Result<(), String> {
        if enabled == self.shell.browser_restore_tabs {
            return Ok(());
        }
        self.try_start_settings_io(SettingsIoAction::RestoreBrowserTabs(enabled))
    }

    fn try_start_settings_io(&mut self, action: SettingsIoAction) -> Result<(), String> {
        if self.shell.settings_io.active.is_some() {
            return Err("Une autre préférence est en cours d’enregistrement.".into());
        }
        let (sender, receiver) = mpsc::channel();
        let worker_action = action.clone();
        let spawn = std::thread::Builder::new()
            .name("track-content-settings-io".to_owned())
            .spawn(move || {
                let result = match worker_action {
                    SettingsIoAction::Density(density) => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_text("ui_density", density.setting_value())
                        })
                    }
                    SettingsIoAction::Appearance { selected, .. } => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_text("ui_appearance", selected.setting_value())
                        })
                    }
                    SettingsIoAction::RestoreBrowserTabs(enabled) => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_value(
                                "sites_browser_restore_tabs_v1",
                                &serde_json::json!(enabled),
                            )
                        })
                    }
                    SettingsIoAction::RollbackBrowserTabs { previous, .. } => Database::open()
                        .and_then(|mut database| {
                            database.set_setting_value(
                                "sites_browser_restore_tabs_v1",
                                &serde_json::json!(previous),
                            )
                        }),
                    SettingsIoAction::OpenDataDirectory(path) => {
                        std::process::Command::new("explorer.exe")
                            .arg(&path)
                            .spawn()
                            .map(|_| ())
                            .map_err(|error| {
                                format!("Impossible d’ouvrir le dossier local : {error}")
                            })
                    }
                };
                let _ = sender.send(result);
            });
        match spawn {
            Ok(_) => {
                self.shell.settings_io.active = Some((action, receiver));
                self.shell.settings_feedback = Some(
                    match self
                        .shell
                        .settings_io
                        .active
                        .as_ref()
                        .map(|(action, _)| action)
                    {
                        Some(SettingsIoAction::RollbackBrowserTabs { .. }) => {
                            "Restauration de la préférence précédente du Navigateur…".to_owned()
                        }
                        Some(SettingsIoAction::OpenDataDirectory(_)) => {
                            "Ouverture du dossier local…".to_owned()
                        }
                        _ => "Enregistrement de la préférence sur ce profil Desktop…".to_owned(),
                    },
                );
                Ok(())
            }
            Err(error) => {
                let message = match &action {
                    SettingsIoAction::RollbackBrowserTabs { cause, .. } => format!(
                        "Le réglage du Navigateur n’a pas été appliqué ({cause}); la restauration de la préférence précédente n’a pas pu démarrer : {error}"
                    ),
                    SettingsIoAction::Appearance { previous, .. } => {
                        self.shell.ui_appearance = *previous;
                        format!(
                            "La bascule de thème n’a pas pu démarrer; l’apparence précédente est rétablie : {error}"
                        )
                    }
                    SettingsIoAction::OpenDataDirectory(_) => {
                        format!("Impossible de démarrer l’ouverture du dossier local : {error}")
                    }
                    _ => format!(
                        "L’enregistrement de la préférence n’a pas pu démarrer; le réglage précédent reste actif : {error}"
                    ),
                };
                self.shell.settings_feedback = Some(message.clone());
                Err(message)
            }
        }
    }

    pub(super) fn poll_settings_io(&mut self, ctx: &egui::Context) {
        let completed = match self.shell.settings_io.active.as_ref() {
            Some((action, receiver)) => match receiver.try_recv() {
                Ok(result) => Some((action.clone(), result)),
                Err(mpsc::TryRecvError::Disconnected) => Some((
                    action.clone(),
                    Err("Le worker d’enregistrement s’est interrompu.".to_owned()),
                )),
                Err(mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                    None
                }
            },
            None => None,
        };
        let Some((action, result)) = completed else {
            return;
        };
        self.shell.settings_io.active = None;
        match (action, result) {
            (SettingsIoAction::Density(density), Ok(())) => {
                self.shell.ui_density = density;
                self.shell.settings_feedback = Some(match density {
                    crate::ui_theme::Density::Compact => {
                        "Densité compacte enregistrée sur ce profil Desktop.".to_owned()
                    }
                    crate::ui_theme::Density::Standard => {
                        "Densité standard enregistrée sur ce profil Desktop.".to_owned()
                    }
                });
            }
            (
                SettingsIoAction::Appearance {
                    selected: appearance,
                    ..
                },
                Ok(()),
            ) => {
                self.shell.settings_feedback = Some(match appearance {
                    crate::ui_theme::Appearance::Light => {
                        "Thème clair enregistré sur ce profil Desktop.".to_owned()
                    }
                    crate::ui_theme::Appearance::Dark => {
                        "Thème sombre enregistré sur ce profil Desktop.".to_owned()
                    }
                    crate::ui_theme::Appearance::Auto => {
                        "Thème automatique enregistré; l’application suit Windows.".to_owned()
                    }
                });
            }
            (SettingsIoAction::RestoreBrowserTabs(enabled), Ok(())) => {
                match self
                    .workspaces
                    .sites_workspace
                    .set_restore_browser_tabs_enabled(enabled)
                {
                    Ok(()) => {
                        self.shell.browser_restore_tabs = enabled;
                        self.shell.settings_feedback = Some(if enabled {
                            "Les adresses du Navigateur seront restaurées à sa prochaine ouverture."
                                .to_owned()
                        } else {
                            "La sauvegarde des onglets du Navigateur a été effacée.".to_owned()
                        });
                    }
                    Err(error) => {
                        if let Err(rollback_error) = self.try_start_settings_io(
                            SettingsIoAction::RollbackBrowserTabs {
                                previous: self.shell.browser_restore_tabs,
                                cause: error.clone(),
                            },
                        ) {
                            self.shell.settings_feedback = Some(format!(
                                "Le réglage du Navigateur est resté inchangé; sa mise à jour a échoué ({error}) et la restauration de la préférence précédente n’a pas pu démarrer : {rollback_error}"
                            ));
                        }
                    }
                }
            }
            (SettingsIoAction::RollbackBrowserTabs { cause, .. }, Ok(())) => {
                self.shell.settings_feedback = Some(format!(
                    "Le réglage du Navigateur est resté inchangé; sa mise à jour a échoué : {cause}"
                ));
            }
            (SettingsIoAction::RollbackBrowserTabs { cause, .. }, Err(error)) => {
                self.shell.settings_feedback = Some(format!(
                    "Le réglage du Navigateur n’a pas été appliqué ({cause}) et la restauration de la préférence précédente a échoué : {error}"
                ));
            }
            (SettingsIoAction::Appearance { previous, .. }, Err(error)) => {
                self.shell.ui_appearance = previous;
                previous.apply(ctx);
                crate::ui_theme::configure(ctx, self.shell.ui_density);
                ctx.request_repaint();
                self.shell.settings_feedback = Some(format!(
                    "La préférence de thème n’a pas pu être enregistrée; l’apparence précédente est rétablie : {error}"
                ));
            }
            (SettingsIoAction::Density(_), Err(error)) => {
                self.shell.settings_feedback = Some(format!(
                    "La préférence n’a pas été enregistrée; le réglage précédent reste actif : {error}"
                ));
            }
            (SettingsIoAction::RestoreBrowserTabs(_), Err(error)) => {
                self.shell.settings_feedback = Some(format!(
                    "La préférence du Navigateur n’a pas été enregistrée; l’état précédent reste actif : {error}"
                ));
            }
            (SettingsIoAction::OpenDataDirectory(_), Ok(())) => {
                self.shell.settings_feedback = Some("Dossier local ouvert.".to_owned());
            }
            (SettingsIoAction::OpenDataDirectory(_), Err(error)) => {
                self.shell.settings_feedback = Some(error);
            }
        }
        ctx.request_repaint();
    }

    pub(super) fn settings_screen(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    egui::RichText::new("Paramètres et informations")
                        .size(28.0)
                        .strong(),
                );
                ui.label("Préférences propres à ce profil Windows; le projet actif et les règles CapCut ne sont pas modifiés ici.");
                ui.add_space(16.0);
                self.settings_preferences_column(ui);
                ui.add_space(12.0);
                self.settings_information_column(ui);

                if let Some(message) = &self.shell.settings_feedback {
                    ui.add_space(8.0);
                    ui.label(message);
                }
                if let Some(result) = &self.shell.layout_feedback {
                    ui.add_space(4.0);
                    match result {
                        Ok(message) => {
                            ui.colored_label(crate::ui_theme::success(ui), message);
                        }
                        Err(message) => {
                            ui.colored_label(crate::ui_theme::error(ui), message);
                        }
                    }
                }
            });
    }

    fn settings_preferences_column(&mut self, ui: &mut egui::Ui) {
        let settings_busy = self.shell.settings_io.active.is_some();
        let mut selected_appearance = None;
        let mut selected_density = None;
        let mut restore_browser_tabs = self.shell.browser_restore_tabs;
        let mut panel_visible = self.shell.layout_preferences.panel_visible;
        let mut panel_dock = self.shell.layout_preferences.panel_dock;
        let mut reset_layout = false;
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(
                egui::RichText::new("APPARENCE ET DISPOSITION")
                    .small()
                    .strong(),
            );
            ui.add_space(4.0);
            Self::settings_preference_row(
                ui,
                "Thème de l’application",
                "Automatique suit le thème des applications défini dans Windows.",
                |controls| {
                    controls.add_enabled_ui(!settings_busy, |controls| {
                        controls.horizontal_wrapped(|ui| {
                            for (appearance, label) in [
                                (crate::ui_theme::Appearance::Light, "Clair"),
                                (crate::ui_theme::Appearance::Dark, "Sombre"),
                                (crate::ui_theme::Appearance::Auto, "Automatique"),
                            ] {
                                if ui
                                    .selectable_label(self.shell.ui_appearance == appearance, label)
                                    .clicked()
                                {
                                    selected_appearance = Some(appearance);
                                }
                            }
                        })
                    });
                    let system_theme = controls.ctx().input(|input| input.raw.system_theme);
                    let status_text = match self.shell.ui_appearance {
                        crate::ui_theme::Appearance::Auto => match system_theme {
                            Some(egui::Theme::Dark) => {
                                "Automatique : thème Windows détecté (sombre)."
                            }
                            Some(egui::Theme::Light) => {
                                "Automatique : thème Windows détecté (clair)."
                            }
                            None => "Automatique : thème Windows non détecté pour le moment.",
                        },
                        crate::ui_theme::Appearance::Light => "Thème clair actif.",
                        crate::ui_theme::Appearance::Dark => "Thème sombre actif.",
                    };
                    let status_height = controls.text_style_height(&egui::TextStyle::Small);
                    let status_width = controls.available_width();
                    controls.add_sized(
                        egui::vec2(status_width, status_height),
                        egui::Label::new(egui::RichText::new(status_text).small()).truncate(),
                    );
                },
            );
            Self::settings_preference_row(
                ui,
                "Densité de l’interface",
                "Compact réduit l’espacement des contrôles. Standard conserve la présentation actuelle.",
                |controls| {
                    controls.add_enabled_ui(!settings_busy, |controls| {
                        controls.horizontal_wrapped(|ui| {
                            for (density, label) in [
                                (crate::ui_theme::Density::Standard, "Standard"),
                                (crate::ui_theme::Density::Compact, "Compact"),
                            ] {
                                if ui
                                    .selectable_label(self.shell.ui_density == density, label)
                                    .clicked()
                                {
                                    selected_density = Some(density);
                                }
                            }
                        })
                    });
                },
            );
            Self::settings_preference_row(
                ui,
                "Navigateur intégré",
                "Enregistre les adresses ouvertes et la page active pour la prochaine ouverture du Navigateur. L’historique arrière/avant n’est pas restauré.",
                |controls| {
                    controls.add_enabled_ui(!settings_busy, |controls| {
                        controls.checkbox(
                            &mut restore_browser_tabs,
                            "Restaurer les onglets du Navigateur",
                        )
                    });
                },
            );
            Self::settings_preference_row(
                ui,
                "Disposition des panneaux",
                "Ces préférences sont propres à l’application. Masquer le panneau conserve ses sessions.",
                |controls| {
                    controls.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.checkbox(&mut panel_visible, "Panneau commun visible");
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Position du panneau");
                            ui.selectable_value(
                                &mut panel_dock,
                                crate::layout::DockPosition::Bottom,
                                "En bas",
                            );
                            ui.selectable_value(
                                &mut panel_dock,
                                crate::layout::DockPosition::Right,
                                "À droite",
                            );
                            if ui.button("Réinitialiser la disposition").clicked() {
                                reset_layout = true;
                            }
                        });
                    });
                },
            );
        });
        if let Some(appearance) = selected_appearance {
            self.save_ui_appearance(appearance, ui.ctx());
        }
        if let Some(density) = selected_density {
            self.save_ui_density(density);
        }
        if restore_browser_tabs != self.shell.browser_restore_tabs {
            self.save_browser_restore_tabs(restore_browser_tabs);
        }
        if reset_layout {
            self.reset_layout_preferences(ui.ctx());
        } else if panel_visible != self.shell.layout_preferences.panel_visible
            || panel_dock != self.shell.layout_preferences.panel_dock
        {
            self.shell.layout_preferences.panel_visible = panel_visible;
            self.workspaces
                .panel
                .set_dock(&mut self.shell.layout_preferences, panel_dock);
            self.workspaces.panel.set_visible(panel_visible);
            self.mark_layout_preferences_dirty();
        }
    }

    fn settings_preference_row(
        ui: &mut egui::Ui,
        title: &str,
        description: &str,
        add_controls: impl FnOnce(&mut egui::Ui),
    ) {
        let available_width = ui.available_width();
        if available_width >= 720.0 {
            let label_width = (available_width * 0.38).clamp(250.0, 360.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(label_width, ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.label(egui::RichText::new(title).strong());
                        ui.small(description);
                    },
                );
                ui.add_space(18.0);
                ui.vertical(add_controls);
            });
        } else {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(title).strong());
                ui.small(description);
                add_controls(ui);
            });
        }
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);
    }

    fn settings_information_column(&mut self, ui: &mut egui::Ui) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.label(egui::RichText::new("INFORMATIONS LOCALES").small().strong());
            Self::settings_preference_row(
                ui,
                "Projet actif",
                "Le contexte utilisé par les modules et les outils de production.",
                |ui| {
                    if self.shell.project_id.is_empty() {
                        ui.label("Aucun projet sélectionné. Choisis un projet dans Projets.");
                    } else {
                        let project_title = self.shell.project_title.trim();
                        if !project_title.is_empty() {
                            ui.label(egui::RichText::new(project_title).strong());
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.monospace(format!("projectId · {}", self.shell.project_id));
                            if ui.small_button("Copier").clicked() {
                                ui.ctx().copy_text(self.shell.project_id.clone());
                            }
                        });
                        if !self.shell.draft_id.is_empty() {
                            ui.horizontal_wrapped(|ui| {
                                ui.monospace(format!("draftId lié · {}", self.shell.draft_id));
                                if ui.small_button("Copier").clicked() {
                                    ui.ctx().copy_text(self.shell.draft_id.clone());
                                }
                            });
                        }
                    }
                },
            );
            Self::settings_preference_row(
                ui,
                "Dossier des données locales",
                "Emplacement des projets, réglages et artefacts conservés sur cet ordinateur.",
                |ui| match crate::desktop_data::local_root_os().map(std::path::PathBuf::from) {
                    Some(local_app_data) => {
                        let data_directory = local_app_data.join("TrackContent").join("Desktop");
                        ui.monospace(data_directory.display().to_string());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Copier le chemin").clicked() {
                                ui.ctx().copy_text(data_directory.display().to_string());
                                self.shell.settings_feedback =
                                    Some("Chemin du dossier local copié.".to_owned());
                            }
                            if ui
                                .add_enabled(
                                    self.shell.settings_io.active.is_none(),
                                    egui::Button::new("Ouvrir le dossier"),
                                )
                                .clicked()
                            {
                                if let Err(error) = self.try_start_settings_io(
                                    SettingsIoAction::OpenDataDirectory(data_directory.clone()),
                                ) {
                                    self.shell.settings_feedback = Some(error);
                                }
                            }
                        });
                    }
                    None => {
                        ui.colored_label(
                        crate::ui_theme::error(ui),
                        "Profil Desktop partagé indisponible (vérifiez USERPROFILE ou TRACK_CONTENT_DESKTOP_DATA_DIR); le chemin des données ne peut pas être déterminé.",
                    );
                    }
                },
            );
            Self::settings_preference_row(
                ui,
                "À propos",
                "Les projets et artefacts restent dans le dossier local après désinstallation.",
                |ui| {
                    ui.label(format!(
                        "Track Content Desktop · version {}",
                        env!("CARGO_PKG_VERSION")
                    ));
                },
            );
        });
    }

    /// Modale de création en deux temps : format et profil d'abord, titre ensuite,
    /// pour que la saisie du titre déclenche seule l'aperçu du gestionnaire de dossiers.
    pub(super) fn projects_creation_modal_ui(&mut self, ctx: &egui::Context) {
        egui::Area::new(egui::Id::new("projects-creation-scrim"))
            .order(egui::Order::Middle)
            .fixed_pos(egui::Pos2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(
                    ctx.content_rect().size().max(egui::vec2(1.0, 1.0)),
                    egui::Sense::drag(),
                );
                ui.painter().rect_filled(
                    rect,
                    egui::CornerRadius::ZERO,
                    egui::Color32::from_black_alpha(150),
                );
            });
        let step = self.project_catalog.creation_step;
        let busy = self.project_catalog.creation_rx.is_some();
        let mut cancel = false;
        egui::Window::new("Nouveau projet vidéo")
            .id(egui::Id::new("projects-creation-modal"))
            .order(egui::Order::Middle)
            .collapsible(false)
            .resizable(false)
            .movable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(560.0);
                match step {
                    ProjectCreationStep::Format => self.projects_creation_format_step_ui(ui),
                    ProjectCreationStep::Details => self.projects_creation_details_step_ui(ui),
                }
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if step == ProjectCreationStep::Details {
                        if ui.add_enabled(!busy, egui::Button::new("Retour")).clicked() {
                            self.project_catalog.creation_step = ProjectCreationStep::Format;
                            self.project_catalog.creation_preview = None;
                        }
                    }
                    if ui
                        .add_enabled(!busy, egui::Button::new("Annuler"))
                        .clicked()
                    {
                        cancel = true;
                    }
                    if busy {
                        ui.spinner();
                        ui.small("Vérification des services et du registre commun…");
                    }
                });
            });
        // Échapper ferme la modale, mais jamais pendant la création : le gestionnaire
        // de dossiers est déjà lancé et son reçu ouvrira le Studio de toute façon.
        if cancel || (!busy && ctx.input(|input| input.key_pressed(egui::Key::Escape))) {
            self.close_project_creation();
        }
    }

    fn projects_creation_format_step_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(egui::RichText::new("FORMAT DE SORTIE").small().strong());
        ui.small("Le premier montage du projet démarrera sur ce canevas.");
        let format = self.project_catalog.creation_format;
        let mut chosen_format = None;
        ui.horizontal_wrapped(|ui| {
            for ratio in crate::editing_studio::CompositionAspectRatio::ALL {
                if ui
                    .selectable_label(format == ratio, ratio.label())
                    .clicked()
                {
                    chosen_format = Some(ratio);
                }
            }
        });
        if let Some(ratio) = chosen_format {
            self.project_catalog.creation_format = ratio;
        }

        ui.add_space(12.0);
        ui.label(egui::RichText::new("PROFIL DE PRODUCTION").small().strong());
        ui.small("Sert à préparer le plan de production; modifiable ensuite.");
        let recipes = self.shell.recipes.clone();
        let selected_recipe = self.project_catalog.creation_recipe;
        let mut chosen_recipe = None;
        egui::ScrollArea::vertical()
            .max_height(210.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (index, recipe) in recipes.iter().enumerate() {
                    let is_selected = selected_recipe == Some(index);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(is_selected, format!("{:02}", index + 1))
                            .clicked()
                        {
                            chosen_recipe = Some(index);
                        }
                        if ui
                            .add(
                                egui::Button::new(egui::RichText::new(&recipe.title).strong())
                                    .frame(false)
                                    .selected(is_selected),
                            )
                            .clicked()
                        {
                            chosen_recipe = Some(index);
                        }
                        ui.small(recipe.content_family.as_str());
                    });
                }
            });
        if let Some(index) = chosen_recipe {
            self.project_catalog.creation_recipe = Some(index);
        }

        ui.add_space(10.0);
        if recipes.is_empty() {
            ui.small("Aucun profil chargé: la création reste possible sans plan de production.");
        }
        let proceed = egui::Button::new(
            egui::RichText::new("Continuer vers le titre")
                .strong()
                .color(crate::ui_theme::accent_text(ui)),
        )
        .fill(crate::ui_theme::accent(ui))
        .corner_radius(egui::CornerRadius::same(6));
        let ready = !recipes.is_empty() && self.project_catalog.creation_recipe.is_some();
        if ui.add_enabled(ready, proceed).clicked() {
            self.project_catalog.creation_step = ProjectCreationStep::Details;
            self.project_catalog.creation_preview = None;
        }
    }

    fn projects_creation_details_step_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(index) = self.project_catalog.creation_recipe {
            if let Some(recipe) = self.shell.recipes.get(index) {
                ui.horizontal_wrapped(|ui| {
                    ui.small(format!(
                        "Profil retenu : {:02} · {} · {}",
                        index + 1,
                        recipe.title,
                        recipe.content_family
                    ));
                    if ui.small_button("Changer").clicked() {
                        self.project_catalog.creation_step = ProjectCreationStep::Format;
                        self.project_catalog.creation_preview = None;
                    }
                });
            }
        }
        ui.label(format!(
            "Format du premier montage : {}",
            self.project_catalog.creation_format.label()
        ));
        ui.label("Titre exact du nouveau projet");
        if ui
            .text_edit_singleline(&mut self.project_catalog.creation_title)
            .changed()
        {
            self.project_catalog.creation_preview = None;
        }
        let busy = self.project_catalog.creation_rx.is_some();
        let title_is_empty = self.project_catalog.creation_title.is_empty();
        let preview_current = self
            .project_catalog
            .creation_preview
            .as_ref()
            .is_some_and(|value| {
                value["title"].as_str() == Some(self.project_catalog.creation_title.as_str())
            });
        let mut requested_preview = false;
        let mut requested_create = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(
                    !busy && !title_is_empty,
                    egui::Button::new("Vérifier le projet"),
                )
                .clicked()
            {
                requested_preview = true;
            }
            let create = egui::Button::new(
                egui::RichText::new("Créer et ouvrir le Studio")
                    .strong()
                    .color(crate::ui_theme::accent_text(ui)),
            )
            .fill(crate::ui_theme::accent(ui))
            .corner_radius(egui::CornerRadius::same(6));
            if ui.add_enabled(!busy && preview_current, create).clicked() {
                requested_create = true;
            }
        });
        if let Some(value) = &self.project_catalog.creation_preview {
            ui.label(format!(
                "Dossier prévu : {}",
                value["localId"].as_str().unwrap_or_default()
            ));
            ui.label(value["action"].as_str().unwrap_or_default());
        } else if !title_is_empty {
            ui.small("Aperçu obligatoire avant toute écriture dans le registre commun.");
        }
        if requested_preview || requested_create {
            let title = self.project_catalog.creation_title.clone();
            let preview = requested_preview && !requested_create;
            let (sender, receiver) = mpsc::channel();
            self.project_catalog.creation_rx = Some(receiver);
            self.shell.error = None;
            std::thread::spawn(move || {
                let _ = sender.send(crate::project_coordinator::run(&title, preview));
            });
        }
    }

    pub(super) fn close_project_creation(&mut self) {
        self.project_catalog.creation_open = false;
        self.project_catalog.creation_step = ProjectCreationStep::default();
        self.project_catalog.creation_recipe = None;
        self.project_catalog.creation_preview = None;
        self.project_catalog.creation_title.clear();
    }

    pub(super) fn import_screen(&mut self, ui: &mut egui::Ui) {
        ui.heading("Prévisualiser l’import de la base D1");
        ui.label("La source est ouverte en lecture seule. Rien n’est copié dans Desktop avant ta confirmation dans cette fenêtre.");
        let project_import_busy = self.project_catalog.import_io.active.is_some()
            || self.project_catalog.active_project_save.active.is_some()
            || self
                .project_catalog
                .active_project_save
                .pending_project_id
                .is_some();
        if self.project_catalog.import_io.active.is_some() {
            ui.label("Un précontrôle ou import est en cours dans un worker; les commandes d’import sont suspendues jusqu’à son résultat.");
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.label("Fichier SQLite");
            let response = ui.add_enabled(
                !project_import_busy,
                egui::TextEdit::singleline(&mut self.project_catalog.d1_source_path)
                    .desired_width(ui.available_width() - 155.0)
                    .hint_text("Chemin vers la base locale Wrangler · *.sqlite"),
            );
            if response.changed() {
                self.project_catalog.d1_preview = None;
                self.project_catalog.d1_report = None;
            }
            if ui
                .add_enabled(!project_import_busy, egui::Button::new("Prévisualiser"))
                .clicked()
            {
                self.preview_d1_import();
            }
        });
        ui.small("La confirmation relit l’empreinte affichée et s’arrête si la source a changé depuis cet aperçu.");
        if let Some(preview) = self.project_catalog.d1_preview.clone() {
            ui.add_space(12.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} projets", preview.project_count));
                ui.label(format!("{} nouveaux", preview.new_projects));
                ui.label(format!("{} identiques", preview.unchanged_projects));
                ui.label(format!(
                    "{} nouvelles révisions D1 courantes",
                    preview.new_d1_revisions
                ));
                ui.label(format!(
                    "{} checkpoints historiques",
                    preview.history_revisions_found
                ));
                ui.label(format!(
                    "{} conflits locaux conservés",
                    preview.local_conflicts
                ));
                ui.label(format!("{} liaisons sûres", preview.safe_links));
                ui.label(format!("{} liaisons bloquées", preview.blocked_links));
            });
            ui.small(format!("Source : {}", preview.source));
            ui.monospace(format!("Empreinte : {}", preview.source_fingerprint));
            egui::Grid::new("native-d1-import-preview")
                .striped(true)
                .num_columns(5)
                .show(ui, |ui| {
                    ui.strong("projectId");
                    ui.strong("Titre");
                    ui.strong("Import");
                    ui.strong("Liaison CapCut");
                    ui.strong("Détail");
                    ui.end_row();
                    for project in &preview.projects {
                        ui.label(&project.project_id);
                        ui.label(&project.title);
                        ui.label(&project.import_action);
                        ui.label(&project.link_status);
                        ui.label(project.issue.as_deref().unwrap_or("—"));
                        ui.end_row();
                    }
                });
            ui.add_space(8.0);
            let label = if preview.local_conflicts > 0 || preview.blocked_links > 0 {
                "Importer en gardant visibles les conflits et liaisons bloquées"
            } else {
                "Confirmer l’import dans Desktop"
            };
            if ui
                .add_enabled(!project_import_busy, egui::Button::new(label))
                .clicked()
            {
                self.apply_d1_import();
            }
            if ui
                .add_enabled(!project_import_busy, egui::Button::new("Effacer l’aperçu"))
                .clicked()
            {
                self.project_catalog.d1_preview = None;
            }
        }
        if let Some(report) = &self.project_catalog.d1_report {
            ui.add_space(10.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Reçu d’import");
                ui.label(format!("{} projets · {} révisions au total dont {} checkpoints historiques · {} liaisons · {} conflits conservés · {} liaisons bloquées", report.projects_imported, report.revisions_added, report.history_revisions_added, report.links_added, report.conflicts_preserved, report.blocked_links));
                if report.idempotent_replay {
                    ui.label(
                        "Cette source avait déjà été importée; aucune donnée n’a été réécrite.",
                    );
                }
                if ui.button("Copier le reçu JSON").clicked() {
                    if let Ok(json) = serde_json::to_string_pretty(report) {
                        ui.ctx().copy_text(json);
                    }
                }
            });
        }
        ui.add_space(18.0);
        ui.separator();
        ui.heading("Importer l’export localStorage / IndexedDB");
        ui.label("Dans l’ancien /tools, utilise « Exporter les données locales pour Desktop », puis sélectionne le JSON téléchargé. Les clés et enregistrements sont conservés dans SQLite; les blobs sont écrits sur disque avec leur empreinte.");
        ui.horizontal(|ui| {
            ui.label("Export JSON");
            let response = ui.add_enabled(
                !project_import_busy,
                egui::TextEdit::singleline(&mut self.project_catalog.browser_export_path)
                    .desired_width(ui.available_width() - 150.0)
                    .hint_text("track-content-browser-export-….json"),
            );
            if response.changed() {
                self.project_catalog.browser_preview = None;
                self.project_catalog.browser_report = None;
            }
            if ui
                .add_enabled(!project_import_busy, egui::Button::new("Prévisualiser"))
                .clicked()
            {
                self.preview_browser_import();
            }
        });
        ui.small("Limite actuelle de l’archive importable : 512 Mio. La copie navigateur source n’est jamais supprimée; l’empreinte doit être identique au moment de la confirmation.");
        if let Some(preview) = self.project_catalog.browser_preview.clone() {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Aperçu de l’archive navigateur");
                ui.label(format!("{} clés localStorage · {} bases IndexedDB · {} magasins IndexedDB · {} enregistrements · {} exécutions historiques · {} versions de projet · {:.1} Mio de données binaires · {} conflits locaux · {} liaisons bloquées",
                    preview.local_storage_key_count, preview.indexed_database_count, preview.indexed_store_count, preview.indexed_record_count, preview.tool_runs_found, preview.project_versions_found,
                    preview.embedded_binary_bytes as f64 / 1_048_576.0, preview.local_conflicts, preview.blocked_links));
                ui.small(format!("Empreinte : {}", preview.source_fingerprint));
                if ui
                    .add_enabled(
                        !project_import_busy,
                        egui::Button::new("Confirmer l’import navigateur"),
                    )
                    .clicked()
                {
                    self.apply_browser_import();
                }
                if ui
                    .add_enabled(
                        !project_import_busy,
                        egui::Button::new("Effacer cet aperçu"),
                    )
                    .clicked()
                {
                    self.project_catalog.browser_preview = None;
                }
            });
        }
        if let Some(report) = &self.project_catalog.browser_report {
            ui.add_space(8.0);
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.heading("Reçu d’import navigateur");
                ui.label(format!("{} entrées de stockage navigateur · {} bases IndexedDB · {} magasins IndexedDB · {} exécutions intégrées · {} rejeux idempotents · {} versions d’exécution en conflit conservées · {} exécutions à vérifier · {} projets · {} révisions · {} conflits conservés · {} liaisons · {} fichiers · {} octets{}",
                    report.storage_entries_imported, report.indexed_databases_imported, report.indexed_stores_imported, report.tool_runs_imported, report.tool_runs_replayed, report.tool_run_conflicts_preserved,
                    report.blocked_tool_runs, report.projects_imported, report.project_revisions_added, report.conflicts_preserved,
                    report.links_added, report.binary_files_imported, report.binary_bytes_imported,
                    if report.idempotent_replay { " · déjà importé" } else { "" }));
                if ui.button("Copier le reçu navigateur JSON").clicked() {
                    if let Ok(json) = serde_json::to_string_pretty(report) {
                        ui.ctx().copy_text(json);
                    }
                }
            });
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }
}

fn browser_screen_insets(_size: egui::Vec2) -> (i8, i8) {
    // The browser screen owns the full content canvas. Its rail, toolbar, and
    // framed CEF surface provide their own deliberate insets.
    (0, 0)
}
