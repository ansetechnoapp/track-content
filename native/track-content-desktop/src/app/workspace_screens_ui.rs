//! Settings, projects, imports, references, and stickman screens.

use super::{
    Database, ProjectRegistrySyncUiState, STICKMAN_PREVIEW_DURATION_MS, Screen, TrackContentApp,
    egui, mpsc,
};
use std::sync::mpsc::Receiver;

#[derive(Default)]
pub(super) struct SettingsIoState {
    active: Option<(SettingsIoAction, Receiver<Result<(), String>>)>,
}

#[derive(Clone)]
enum SettingsIoAction {
    Density(crate::ui_theme::Density),
    Appearance(crate::ui_theme::Appearance),
    RestoreBrowserTabs(bool),
    RollbackBrowserTabs { previous: bool, cause: String },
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

    fn save_ui_density(&mut self, density: crate::ui_theme::Density) {
        if density == self.shell.ui_density {
            return;
        }
        self.start_settings_io(SettingsIoAction::Density(density));
    }

    fn save_ui_appearance(&mut self, appearance: crate::ui_theme::Appearance) {
        if appearance == self.shell.ui_appearance {
            return;
        }
        self.start_settings_io(SettingsIoAction::Appearance(appearance));
    }

    fn save_browser_restore_tabs(&mut self, enabled: bool) {
        if enabled == self.shell.browser_restore_tabs {
            return;
        }
        self.start_settings_io(SettingsIoAction::RestoreBrowserTabs(enabled));
    }

    fn start_settings_io(&mut self, action: SettingsIoAction) {
        if self.shell.settings_io.active.is_some() {
            return;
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
                    SettingsIoAction::Appearance(appearance) => {
                        Database::open().and_then(|mut database| {
                            database.set_setting_text("ui_appearance", appearance.setting_value())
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
            }
            Err(error) => {
                self.shell.settings_feedback = Some(match &action {
                    SettingsIoAction::RollbackBrowserTabs { cause, .. } => format!(
                        "Le réglage du Navigateur n’a pas été appliqué ({cause}); la restauration de la préférence précédente n’a pas pu démarrer : {error}"
                    ),
                    SettingsIoAction::OpenDataDirectory(_) => {
                        format!("Impossible de démarrer l’ouverture du dossier local : {error}")
                    }
                    _ => format!(
                        "L’enregistrement de la préférence n’a pas pu démarrer; le réglage précédent reste actif : {error}"
                    ),
                });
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
            (SettingsIoAction::Appearance(appearance), Ok(())) => {
                self.shell.ui_appearance = appearance;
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
                        self.start_settings_io(SettingsIoAction::RollbackBrowserTabs {
                            previous: self.shell.browser_restore_tabs,
                            cause: error,
                        });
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
            (SettingsIoAction::Density(_) | SettingsIoAction::Appearance(_), Err(error)) => {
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
        let mut navigation_visible = self.shell.layout_preferences.navigation_visible;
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
                    if self.shell.ui_appearance == crate::ui_theme::Appearance::Auto {
                        let system_theme = controls.ctx().input(|input| input.raw.system_theme);
                        controls.small(match system_theme {
                            Some(egui::Theme::Dark) => "Thème Windows détecté : sombre.",
                            Some(egui::Theme::Light) => "Thème Windows détecté : clair.",
                            None => "Thème Windows non détecté pour le moment.",
                        });
                    }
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
                            ui.checkbox(&mut navigation_visible, "Bibliothèque de modules ouverte");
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
            self.save_ui_appearance(appearance);
        }
        if let Some(density) = selected_density {
            self.save_ui_density(density);
        }
        if restore_browser_tabs != self.shell.browser_restore_tabs {
            self.save_browser_restore_tabs(restore_browser_tabs);
        }
        if reset_layout {
            self.reset_layout_preferences();
        } else if navigation_visible != self.shell.layout_preferences.navigation_visible
            || panel_visible != self.shell.layout_preferences.panel_visible
            || panel_dock != self.shell.layout_preferences.panel_dock
        {
            self.shell.layout_preferences.navigation_visible = navigation_visible;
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
                                self.start_settings_io(SettingsIoAction::OpenDataDirectory(
                                    data_directory.clone(),
                                ));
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

    pub(super) fn projects_screen(&mut self, ui: &mut egui::Ui) {
        let header_width = ui.available_width();
        ui.horizontal_wrapped(|ui| {
            let heading_width = ui.heading("Projets").rect.width();
            let create = egui::Button::new(
                egui::RichText::new("＋  Créer un projet")
                    .strong()
                    .color(egui::Color32::WHITE),
            )
            .fill(egui::Color32::from_rgb(37, 99, 235))
            .min_size(egui::vec2(190.0, 40.0));
            let item_spacing = ui.spacing().item_spacing.x;
            let space_to_action =
                (header_width - heading_width - 190.0 - item_spacing * 2.0).max(0.0);
            ui.add_space(space_to_action);
            if ui.add(create).clicked() {
                self.project_catalog.creation_open = true;
                self.shell.error = None;
            }
        });
        ui.label("Liste du registre local project/. État de liaison indiqué ci-dessous.");

        let sync_color = match self.project_catalog.registry_sync_state {
            ProjectRegistrySyncUiState::Pending => ui.visuals().weak_text_color(),
            ProjectRegistrySyncUiState::Running | ProjectRegistrySyncUiState::Succeeded => {
                crate::ui_theme::success(ui)
            }
            ProjectRegistrySyncUiState::Failed => crate::ui_theme::error(ui),
        };
        crate::ui_theme::workspace_panel(ui, |ui| {
            if let Ok(root) = crate::project_root::discover_canonical_project_root() {
                ui.small(format!("Registre canonique : {}", root.display()));
            }
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(sync_color, &self.project_catalog.registry_sync_status);
                ui.small(format!(
                    "{} actifs · {} archivés dans le registre canonique",
                    self.project_catalog.registry_projects.len(),
                    self.project_catalog.archived_registry_projects.len()
                ));
            });
            if let Some(error) = self.project_catalog.registry_refresh_error.as_deref() {
                ui.colored_label(
                    crate::ui_theme::error(ui),
                    format!("Lecture du registre projet indisponible : {error}"),
                );
            }
            if self.project_catalog.registry_sync_state != ProjectRegistrySyncUiState::Succeeded {
                ui.colored_label(
                    sync_color,
                    "Projets du registre local affichés; la correspondance avec Studio/D1 et CapCut n’est pas encore vérifiée.",
                );
            }
        });
        crate::ui_theme::workspace_panel(ui, |ui| {
            let response = egui::CollapsingHeader::new("Données existantes")
                .default_open(false)
                .show(ui, |ui| {
                    ui.label("Migrer un ancien D1 ou un export de stockage local vers Desktop");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Ouvrir l’import de données…").clicked() {
                            self.shell.screen = Screen::Import;
                        }
                        ui.small("Aperçu avant toute écriture.");
                    });
                });
            if response.body_returned.is_none() {
                ui.small("Import ponctuel · aperçu avant écriture.");
            }
        });
        if !self.project_catalog.gallery_project_id.is_empty() {
            self.project_media_gallery_ui(ui);
        }
        if self.project_catalog.creation_open {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.label("Titre exact du nouveau projet");
                if ui
                    .text_edit_singleline(&mut self.project_catalog.creation_title)
                    .changed()
                {
                    self.project_catalog.creation_preview = None;
                }
                let busy = self.project_catalog.creation_rx.is_some();
                let preview_current =
                    self.project_catalog
                        .creation_preview
                        .as_ref()
                        .is_some_and(|value| {
                            value["title"].as_str()
                                == Some(self.project_catalog.creation_title.as_str())
                        });
                let preview = ui
                    .add_enabled(
                        !busy && !self.project_catalog.creation_title.is_empty(),
                        egui::Button::new("Vérifier le projet"),
                    )
                    .clicked();
                if let Some(value) = &self.project_catalog.creation_preview {
                    ui.label(format!(
                        "Dossier prévu : {}",
                        value["localId"].as_str().unwrap_or_default()
                    ));
                    ui.label(value["action"].as_str().unwrap_or_default());
                }
                let create = ui
                    .add_enabled(
                        !busy && preview_current,
                        egui::Button::new("Confirmer la création"),
                    )
                    .clicked();
                if preview || create {
                    let title = self.project_catalog.creation_title.clone();
                    let (sender, receiver) = mpsc::channel();
                    self.project_catalog.creation_rx = Some(receiver);
                    self.shell.error = None;
                    std::thread::spawn(move || {
                        let _ = sender.send(crate::project_coordinator::run(&title, preview));
                    });
                }
                if busy {
                    ui.spinner();
                    ui.label("Vérification des services et du registre commun en cours…");
                }
            });
        }

        ui.add_space(12.0);
        ui.heading(format!(
            "Projets actifs ({})",
            self.project_catalog.registry_projects.len()
        ));
        if self.project_catalog.registry_projects.is_empty() {
            match self.project_catalog.registry_sync_state {
                ProjectRegistrySyncUiState::Pending => {
                    ui.label("La première synchronisation automatique est en attente.");
                }
                ProjectRegistrySyncUiState::Running => {
                    ui.label("La première synchronisation automatique est en cours.");
                }
                ProjectRegistrySyncUiState::Succeeded => {
                    ui.label("La synchronisation a réussi; le registre canonique ne contient aucun projet actif.");
                }
                ProjectRegistrySyncUiState::Failed => {
                    ui.colored_label(crate::ui_theme::error(ui), "Les projets n’ont pas été chargés. Une nouvelle tentative automatique est prévue dans 30 secondes.");
                }
            }
        }
        let project_rows = self.project_catalog.registry_projects.clone();
        let archived_rows = self.project_catalog.archived_registry_projects.clone();
        let project_activation_blocked = self.workspaces.sites_workspace.media_import_busy()
            || self.project_catalog.import_io.active.is_some();
        ui.small("Fais défiler cette page pour voir tous les projets et les archives.");
        let columns = project_card_columns(ui.available_width());
        project_cards_grid(
            ui,
            &project_rows,
            "active-project-cards",
            columns,
            |ui, project| {
                self.show_active_project_card(ui, project, project_activation_blocked);
            },
        );

        if !archived_rows.is_empty() {
            ui.add_space(8.0);
            ui.heading(format!("Projets archivés ({})", archived_rows.len()));
            project_cards_grid(
                ui,
                &archived_rows,
                "archived-project-cards",
                columns,
                |ui, project| {
                    self.show_archived_project_card(ui, project);
                },
            );
        }
        if let Some(error) = &self.shell.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        if let Some(notice) = &self.shell.notice {
            ui.colored_label(crate::ui_theme::success(ui), notice);
        }
    }

    fn show_active_project_card(
        &mut self,
        ui: &mut egui::Ui,
        project: &crate::storage::ProjectRegistryProjection,
        project_activation_blocked: bool,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&project.title);
                if project.project_id == self.shell.project_id {
                    ui.colored_label(crate::ui_theme::success(ui), "ACTIF");
                }
            });
            project_card_metadata(ui, project);
            ui.colored_label(
                if project.link_status != "verified" {
                    crate::ui_theme::error(ui)
                } else if self.project_catalog.registry_sync_state
                    == ProjectRegistrySyncUiState::Succeeded
                {
                    crate::ui_theme::success(ui)
                } else {
                    ui.visuals().weak_text_color()
                },
                match project.link_status.as_str() {
                    "verified"
                        if self.project_catalog.registry_sync_state
                            != ProjectRegistrySyncUiState::Succeeded =>
                    {
                        "Liaison exacte observée lors de la dernière synchronisation"
                    }
                    "verified" => "Liaison CapCut vérifiée par identifiant et titre exact",
                    "unverified" => "Vérification de la liaison CapCut en attente",
                    "missing" => "Liaison CapCut absente de l’inventaire",
                    "archived_unavailable" => {
                        "Brouillon CapCut indisponible pour ce projet archivé"
                    }
                    _ => "Liaison CapCut bloquée; identité conservée sans la modifier",
                },
            );
            if let Some(issue) = &project.link_issue {
                ui.small(issue);
            }
            if !self
                .project_catalog
                .projects
                .iter()
                .any(|native| native.project_id == project.project_id)
            {
                ui.small("L’identité et le dossier sont disponibles; les révisions métier natives ne sont pas importées automatiquement.");
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Ouvrir le dossier").clicked() {
                    self.open_dossier(&project.folder_id);
                    self.shell.screen = Screen::Module;
                    self.shell.selected_tool_id = "dossiers".to_owned();
                }
                if self
                    .project_catalog
                    .projects
                    .iter()
                    .any(|native| native.project_id == project.project_id)
                    && ui
                        .add_enabled(!project_activation_blocked, egui::Button::new("Activer"))
                        .clicked()
                {
                    if let Some(native) = self
                        .project_catalog
                        .projects
                        .iter()
                        .find(|native| native.project_id == project.project_id)
                        .cloned()
                    {
                        self.activate_project(&native);
                    }
                }
                if ui.button("Médias du projet").clicked() {
                    self.open_project_media_gallery(&project.project_id, None);
                }
            });
        });
    }

    fn show_archived_project_card(
        &mut self,
        ui: &mut egui::Ui,
        project: &crate::storage::ProjectRegistryProjection,
    ) {
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(&project.title);
                ui.colored_label(ui.visuals().weak_text_color(), "ARCHIVÉ");
            });
            project_card_metadata(ui, project);
            ui.colored_label(
                if project.link_status == "verified" {
                    crate::ui_theme::success(ui)
                } else {
                    crate::ui_theme::error(ui)
                },
                if project.link_status == "verified" {
                    "Liaison CapCut vérifiée par identifiant et titre exact"
                } else {
                    "Liaison CapCut indisponible ou bloquée"
                },
            );
            if let Some(issue) = &project.link_issue {
                ui.small(issue);
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Médias du projet").clicked() {
                    self.open_project_media_gallery(&project.project_id, None);
                }
            });
        });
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

    pub(super) fn reference_screen(&mut self, ui: &mut egui::Ui) {
        let Some(page) = crate::tool_catalog::REFERENCE_PAGES
            .iter()
            .find(|page| page.id == self.shell.selected_reference_id)
        else {
            ui.colored_label(
                crate::ui_theme::error(ui),
                "Ressource absente du catalogue.",
            );
            return;
        };
        ui.heading(page.title);
        ui.label(page.summary);
        ui.colored_label(crate::ui_theme::warning(ui), page.native_status);
        if !page.source_reference.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Source : {}", page.source_reference));
                if ui.button("Copier l’URL source").clicked() {
                    ui.ctx().copy_text(page.source_url.to_owned());
                    self.shell.notice =
                        Some("URL source copiée; aucun navigateur n’a été ouvert.".to_owned());
                }
            });
        }
        ui.collapsing("Commandes natives disponibles pour les agents", |ui| {
            for command in page.native_commands {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(*command).monospace());
                    if ui.button("Copier").clicked() {
                        ui.ctx().copy_text((*command).to_owned());
                        self.shell.notice = Some("Commande Stickman copiée.".to_owned());
                    }
                });
            }
        });
        ui.add_space(10.0);
        if page.id == "stickman-mocap" {
            self.stickman_mocap_page(ui);
        } else {
            self.stickman_template_page(ui);
        }
    }

    fn stickman_mocap_page(&mut self, ui: &mut egui::Ui) {
        self.stickman_video_player(ui);
        ui.horizontal_wrapped(|ui| {
            ui.label("5,00 s");
            ui.label("150 images rendues");
            ui.label("120 i/s source mocap");
            ui.label("1080 × 1920");
        });
        ui.add_space(10.0);
        ui.heading("Prompt complet de continuité");
        ui.label(egui::RichText::new(crate::stickman::MASTER_PROMPT).monospace());
        ui.horizontal(|ui| {
            if ui.button("Copier le prompt maître").clicked() {
                ui.ctx()
                    .copy_text(crate::stickman::MASTER_PROMPT.to_owned());
                self.shell.notice = Some("Prompt maître copié.".to_owned());
            }
            if ui.button("Exporter le MP4").clicked() {
                self.export_stickman_video();
            }
            if ui.button("Exporter le manifeste JSON").clicked() {
                self.export_stickman_manifest();
            }
            if ui.button("Créer une scène avec ce personnage >").clicked() {
                self.shell.selected_reference_id = "stickman-template".to_owned();
                self.shell.screen = Screen::Reference;
            }
        });
        ui.separator();
        ui.heading("Neuf positions de contrôle");
        ui.horizontal_wrapped(|ui| {
            for pose in crate::stickman::POSES {
                if ui
                    .selectable_label(
                        self.stickman.selected_pose_index == pose.index,
                        format!("{} · {}", pose.index, pose.time),
                    )
                    .clicked()
                {
                    self.stickman.selected_pose_index = pose.index;
                    self.stickman.pose_texture = None;
                }
            }
        });
        let pose = &crate::stickman::POSES[usize::from(
            self.stickman.selected_pose_index.saturating_sub(1),
        )
        .min(crate::stickman::POSES.len() - 1)];
        let texture = self.load_pose_texture(ui.ctx(), pose.index);
        ui.add_space(6.0);
        ui.horizontal_top(|ui| {
            if let Some(texture) = texture {
                ui.add(
                    egui::Image::new((texture.id(), texture.size_vec2()))
                        .fit_to_exact_size(egui::vec2(270.0, 480.0)),
                );
            }
            ui.vertical(|ui| {
                ui.heading(format!("Pose {:02} · {}", pose.index, pose.time));
                ui.label(egui::RichText::new(pose.name).strong());
                ui.add_space(6.0);
                ui.label(pose.prompt);
                ui.horizontal(|ui| {
                    if ui.button("Copier la consigne").clicked() {
                        ui.ctx().copy_text(pose.prompt.to_owned());
                        self.shell.notice =
                            Some(format!("Consigne de la pose {:02} copiée.", pose.index));
                    }
                    if ui.button("Exporter cette image").clicked() {
                        self.export_stickman_pose(pose.index);
                    }
                });
                ui.add_space(8.0);
                ui.label("Toutes les autres positions et consignes restent consultables ici :");
                for other in crate::stickman::POSES {
                    egui::CollapsingHeader::new(format!(
                        "Pose {:02} · {} · {}",
                        other.index, other.time, other.name
                    ))
                    .id_salt(("mocap-pose", other.index))
                    .show(ui, |ui| {
                        ui.label(other.prompt);
                        ui.horizontal(|ui| {
                            if ui.button("Copier cette consigne").clicked() {
                                ui.ctx().copy_text(other.prompt.to_owned());
                                self.shell.notice =
                                    Some(format!("Consigne de la pose {:02} copiée.", other.index));
                            }
                            if ui.button("Exporter cette pose").clicked() {
                                self.export_stickman_pose(other.index);
                            }
                        });
                    });
                }
            });
        });
        self.show_stickman_export_location(ui);
    }

    fn stickman_template_page(&mut self, ui: &mut egui::Ui) {
        self.stickman_video_player(ui);
        ui.heading("Choisir l’identité visuelle");
        for (index, preset) in crate::stickman::PRESETS.iter().enumerate() {
            crate::ui_theme::workspace_panel(ui, |ui| {
                ui.horizontal(|ui| {
                    let color = egui::Color32::from_rgb(
                        preset.accent[0],
                        preset.accent[1],
                        preset.accent[2],
                    );
                    ui.colored_label(color, "●");
                    if ui
                        .selectable_label(
                            self.stickman.selected_stickman_preset == index,
                            preset.label,
                        )
                        .clicked()
                    {
                        self.stickman.selected_stickman_preset = index;
                    }
                    ui.label(format!("Accent : {}", preset.accessory));
                });
                ui.label(preset.description);
            });
        }
        let preset = &crate::stickman::PRESETS[self
            .stickman
            .selected_stickman_preset
            .min(crate::stickman::PRESETS.len() - 1)];
        ui.label(format!(
            "Preset sélectionné : {} · {}",
            preset.label, preset.id
        ));
        ui.small("Le preset ajuste le prompt de cohérence. Le MP4 affiché et exporté reste le clip source commun aux trois variantes.");
        let prompt = crate::stickman::reuse_prompt(self.stickman.selected_stickman_preset);
        ui.heading("Prompt de cohérence pour ce preset");
        ui.label(egui::RichText::new(&prompt).monospace());
        ui.horizontal(|ui| {
            if ui.button("Copier le prompt de cohérence").clicked() {
                ui.ctx().copy_text(prompt.clone());
                self.shell.notice = Some(format!("Prompt du preset « {} » copié.", preset.label));
            }
            if ui.button("Exporter le test MP4").clicked() {
                self.export_stickman_video();
            }
            if ui.button("Exporter le manifeste JSON").clicked() {
                self.export_stickman_manifest();
            }
            if ui.button("Exporter tous les fichiers du test").clicked() {
                self.export_stickman_bundle();
            }
        });
        let preview_pose = &crate::stickman::POSES[4];
        let texture = self.load_pose_texture(ui.ctx(), preview_pose.index);
        if let Some(texture) = texture {
            ui.add(
                egui::Image::new((texture.id(), texture.size_vec2()))
                    .fit_to_exact_size(egui::vec2(270.0, 480.0)),
            );
            ui.label(format!(
                "Image de référence : {} · {}",
                preview_pose.name, preset.label
            ));
        }
        self.show_stickman_export_location(ui);
    }

    fn stickman_video_player(&mut self, ui: &mut egui::Ui) {
        if self
            .stickman
            .stickman_player
            .external_video_path
            .take()
            .is_some()
        {
            self.stop_stickman_player();
            self.stickman.stickman_player.playhead_ms = 0;
            self.stickman.stickman_player.texture = None;
        }
        self.stickman.stickman_player.external_duration_ms = None;
        self.video_preview_controls(ui, "Aperçu vidéo intégré", STICKMAN_PREVIEW_DURATION_MS);
    }
}

fn browser_screen_insets(_size: egui::Vec2) -> (i8, i8) {
    // The browser screen owns the full content canvas. Its rail, toolbar, and
    // framed CEF surface provide their own deliberate insets.
    (0, 0)
}

const PROJECTS_TWO_COLUMN_MIN_WIDTH: f32 = 1_120.0;
const PROJECTS_CARD_GAP: f32 = 12.0;

fn project_card_columns(available_width: f32) -> usize {
    if available_width >= PROJECTS_TWO_COLUMN_MIN_WIDTH {
        2
    } else {
        1
    }
}

fn project_cards_grid(
    ui: &mut egui::Ui,
    projects: &[crate::storage::ProjectRegistryProjection],
    grid_id: &'static str,
    columns: usize,
    mut show_card: impl FnMut(&mut egui::Ui, &crate::storage::ProjectRegistryProjection),
) {
    if projects.is_empty() {
        return;
    }

    let columns = columns.max(1);
    let gap = PROJECTS_CARD_GAP;
    let available_width = ui.available_width().max(0.0);
    let card_width = ((available_width - gap * (columns - 1) as f32) / columns as f32).max(0.0);
    egui::Grid::new(grid_id)
        .num_columns(columns)
        .spacing(egui::vec2(gap, gap))
        .show(ui, |ui| {
            for (index, project) in projects.iter().enumerate() {
                ui.allocate_ui_with_layout(
                    egui::vec2(card_width, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |card_ui| show_card(card_ui, project),
                );
                if (index + 1) % columns == 0 {
                    ui.end_row();
                }
            }
            if projects.len() % columns != 0 {
                ui.end_row();
            }
        });
}

fn project_card_metadata(ui: &mut egui::Ui, project: &crate::storage::ProjectRegistryProjection) {
    ui.small(format!(
        "Dossier {} · projectId {}",
        project.folder_id, project.project_id
    ));
    ui.small(format!(
        "draftId CapCut : {} · titre observé : {}",
        project.draft_id.as_deref().unwrap_or("absent"),
        project
            .observed_capcut_title
            .as_deref()
            .unwrap_or("absent de l’inventaire")
    ));
}
