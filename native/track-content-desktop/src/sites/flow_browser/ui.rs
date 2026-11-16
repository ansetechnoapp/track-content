//! Small browser controls in the existing Sites toolbar.
#[cfg(test)]
use super::BROWSER_HOME_URL;
use super::embed::protocol::PresentationPhase;
#[cfg(feature = "gui-diagnostics")]
use super::media_import;
use super::{FlowBrowser, controller};
use eframe::egui;
use std::{
    path::Path,
    process::Command,
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Duration,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ExplorerOpenSource {
    PendingImport {
        project_id: String,
        operation_id: String,
    },
    ImportReport {
        project_id: String,
        operation_id: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ExplorerOpenRequest {
    generation: u64,
    source: ExplorerOpenSource,
    directory: String,
}

pub(super) struct ExplorerOpenReply {
    request: ExplorerOpenRequest,
    result: Result<(), String>,
}

type ExplorerOpenTask = Box<dyn FnOnce() + Send + 'static>;

enum ExplorerOpenPoll {
    Waiting,
    Reply(ExplorerOpenReply),
    Disconnected,
}

fn poll_explorer_open_receiver(receiver: &Receiver<ExplorerOpenReply>) -> ExplorerOpenPoll {
    match receiver.try_recv() {
        Ok(reply) => ExplorerOpenPoll::Reply(reply),
        Err(TryRecvError::Empty) => ExplorerOpenPoll::Waiting,
        Err(TryRecvError::Disconnected) => ExplorerOpenPoll::Disconnected,
    }
}

fn flow_explorer_error(request: &ExplorerOpenRequest, detail: &str) -> String {
    format!(
        "Impossible d’afficher le dossier d’import {} : {detail}",
        request.directory
    )
}

fn flow_explorer_completion_feedback(
    request: &ExplorerOpenRequest,
    context_is_current: bool,
    result: Result<(), String>,
) -> Option<String> {
    if !context_is_current {
        return None;
    }
    result
        .err()
        .map(|error| flow_explorer_error(request, &error))
}

fn flow_explorer_disconnect_error(request: &ExplorerOpenRequest) -> String {
    format!(
        "Le worker d’ouverture du dossier d’import {} s’est arrêté sans résultat.",
        request.directory
    )
}

fn flow_explorer_disconnect_feedback(
    request: &ExplorerOpenRequest,
    context_is_current: bool,
) -> Option<String> {
    context_is_current.then(|| flow_explorer_disconnect_error(request))
}

fn flow_explorer_thread_error(request: &ExplorerOpenRequest, detail: &str) -> String {
    format!(
        "Impossible de démarrer l’ouverture du dossier d’import {} : {detail}",
        request.directory
    )
}

fn is_flow_explorer_feedback(message: &str) -> bool {
    message.starts_with("Impossible d’afficher le dossier d’import ")
        || message.starts_with("Le worker d’ouverture du dossier d’import ")
        || message.starts_with("Impossible de démarrer l’ouverture du dossier d’import ")
}

fn open_import_folder(directory: &Path) -> Result<(), String> {
    if !directory.is_dir() {
        return Err("le dossier est absent ou inaccessible".to_owned());
    }
    Command::new("explorer.exe")
        .arg(directory)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn spawn_flow_explorer_worker(task: ExplorerOpenTask) -> Result<(), String> {
    thread::Builder::new()
        .name("flow-import-open-folder".to_owned())
        .spawn(task)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn select_media_button(
    ui: &mut egui::Ui,
    ready: bool,
    picking: bool,
    selected: usize,
    recovery_pending: bool,
    browser_screen_toolbar: bool,
) -> bool {
    let enabled = ready && !recovery_pending;
    if browser_screen_toolbar {
        let tooltip = if recovery_pending {
            "La sélection est suspendue pendant la vérification de l’import.".to_owned()
        } else if picking {
            format!(
                "Mettre en pause la sélection; les {selected} média(s) retenu(s) seront conservés."
            )
        } else {
            "Sélectionner les images et vidéos de la page. Le projet sera choisi au téléchargement si nécessaire.".to_owned()
        };
        let fill = if picking {
            egui::Color32::from_rgb(77, 60, 84)
        } else {
            super::super::NAVIGATOR_PLUM_PILL
        };
        let stroke = egui::Stroke::new(
            1.0,
            if picking {
                super::super::NAVIGATOR_CORAL
            } else {
                super::super::NAVIGATOR_PLUM_EDGE
            },
        );
        return crate::shell_icons::toolbar_icon_button(
            ui,
            crate::shell_icons::Icon::SelectMedia,
            enabled,
            if picking {
                "Mettre en pause la sélection"
            } else {
                "Sélectionner les médias"
            },
            &tooltip,
            egui::vec2(32.0, 32.0),
            fill,
            stroke,
            if enabled {
                egui::Color32::from_rgb(237, 230, 240)
            } else {
                egui::Color32::from_rgb(169, 156, 175)
            },
        )
        .clicked();
    }

    let text = egui::RichText::new("Sélectionner les médias");
    ui.add_enabled(enabled, egui::Button::new(text).small())
        .on_hover_text(
            if picking {
                "La sélection est active. Clique à nouveau pour la mettre en pause; les médias retenus seront conservés."
            } else {
                "Clique ensuite sur les vignettes Flow; un contour vert indique chaque média retenu."
            },
        )
        .clicked()
}

fn import_media_button(
    ui: &mut egui::Ui,
    ready: bool,
    selected: usize,
    recovery_pending: bool,
    browser_screen_toolbar: bool,
) -> bool {
    let enabled = ready && (selected > 0 || recovery_pending);
    if browser_screen_toolbar {
        let (icon, accessibility_label, tooltip) = if recovery_pending {
            (
                crate::shell_icons::Icon::Refresh,
                "Reprendre la vérification de l’import",
                "Reprendre la vérification et le rattachement du même identifiant d’import."
                    .to_owned(),
            )
        } else {
            let tooltip = match selected {
                0 => "Aucun média sélectionné. Sélectionner des médias dans Flow avant l’import."
                    .to_owned(),
                1 => "Importer le média sélectionné dans le projet cible.".to_owned(),
                count => format!("Importer les {count} médias sélectionnés dans le projet cible."),
            };
            (
                crate::shell_icons::Icon::Download,
                "Importer les médias",
                tooltip,
            )
        };
        return crate::shell_icons::toolbar_icon_button(
            ui,
            icon,
            enabled,
            accessibility_label,
            &tooltip,
            egui::vec2(32.0, 32.0),
            super::super::NAVIGATOR_PLUM_PILL,
            egui::Stroke::new(1.0, super::super::NAVIGATOR_PLUM_EDGE),
            if enabled {
                egui::Color32::from_rgb(237, 230, 240)
            } else {
                egui::Color32::from_rgb(169, 156, 175)
            },
        )
        .clicked();
    }

    let label = if recovery_pending {
        "Vérifier l’import".to_owned()
    } else {
        format!("Importer ({selected})")
    };
    ui.add_enabled(enabled, egui::Button::new(label).small())
        .on_hover_text(if recovery_pending {
            "Reprend la vérification et le rattachement du même identifiant d’import."
        } else {
            "Enregistre les médias sélectionnés dans le projet cible."
        })
        .clicked()
}

fn retry_downloads_button(ui: &mut egui::Ui, browser_screen_toolbar: bool) -> bool {
    let tooltip = "Reprendre les téléchargements et imports conservés après une erreur.";
    if browser_screen_toolbar {
        return crate::shell_icons::toolbar_icon_button(
            ui,
            crate::shell_icons::Icon::Refresh,
            true,
            "Reprendre les téléchargements",
            tooltip,
            egui::vec2(32.0, 32.0),
            super::super::NAVIGATOR_PLUM_PILL,
            egui::Stroke::new(1.0, super::super::NAVIGATOR_PLUM_EDGE),
            egui::Color32::from_rgb(237, 230, 240),
        )
        .clicked();
    }

    ui.small_button("Reprendre")
        .on_hover_text(tooltip)
        .clicked()
}

impl FlowBrowser {
    pub fn browser_presentation_ui(&mut self, ui: &mut egui::Ui, rect: egui::Rect) {
        let painter = ui.painter_at(rect);
        painter.rect_filled(
            rect,
            egui::CornerRadius::ZERO,
            egui::Color32::from_rgb(20, 20, 22),
        );
        let phase = self.presentation_phase();
        if phase == PresentationPhase::Visible {
            return;
        }
        if phase == PresentationPhase::Preparing {
            let remaining = self
                .presentation_preparing_time_remaining()
                .unwrap_or(Duration::ZERO);
            if !remaining.is_zero() {
                let spinner_rect = egui::Rect::from_center_size(
                    rect.center() - egui::vec2(0.0, 12.0),
                    egui::vec2(24.0, 24.0),
                );
                ui.put(
                    spinner_rect,
                    egui::Spinner::new()
                        .size(22.0)
                        .color(egui::Color32::from_rgb(126, 187, 255)),
                );
                painter.text(
                    egui::pos2(rect.center().x, spinner_rect.bottom() + 12.0),
                    egui::Align2::CENTER_TOP,
                    "Initialisation du navigateur…",
                    egui::FontId::proportional(14.0),
                    egui::Color32::from_rgb(222, 222, 226),
                );
                ui.ctx().request_repaint_after(remaining.min(Duration::from_millis(80)));
                return;
            }

            if Self::presentation_fallback_ui(
                ui,
                rect,
                "Le navigateur met du temps à démarrer.",
                None,
            ) {
                if let Err(error) = self.retry_presentation() {
                    self.set_error_feedback(error);
                }
            }
            return;
        }

        if let Some(error) = self.presentation_error() {
            let error = error.to_owned();
            if Self::presentation_fallback_ui(
                ui,
                rect,
                "Le navigateur n’a pas pu s’afficher.",
                Some(&error),
            ) {
                if let Err(error) = self.retry_presentation() {
                    self.set_error_feedback(error);
                }
            }
        } else if self.presentation_start_in_progress() {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                "Démarrage du navigateur…",
                egui::FontId::proportional(14.0),
                egui::Color32::from_rgb(222, 222, 226),
            );
        }
    }

    fn presentation_fallback_ui(
        ui: &mut egui::Ui,
        rect: egui::Rect,
        title: &str,
        detail: Option<&str>,
    ) -> bool {
        let painter = ui.painter_at(rect);
        let title_y = if detail.is_some() {
            rect.center().y - 31.0
        } else {
            rect.center().y - 14.0
        };
        painter.text(
            egui::pos2(rect.center().x, title_y),
            egui::Align2::CENTER_CENTER,
            title,
            egui::FontId::proportional(14.0),
            egui::Color32::from_rgb(222, 222, 226),
        );
        if let Some(detail) = detail {
            let detail_rect = egui::Rect::from_center_size(
                egui::pos2(rect.center().x, rect.center().y + 1.0),
                egui::vec2((rect.width() - 48.0).max(160.0), 38.0),
            );
            ui.put(detail_rect, egui::Label::new(detail).wrap());
        }
        let button_y = if detail.is_some() { 39.0 } else { 24.0 };
        let button_rect = egui::Rect::from_center_size(
            egui::pos2(rect.center().x, rect.center().y + button_y),
            egui::vec2(112.0, 28.0),
        );
        ui.put(button_rect, egui::Button::new("Relancer")).clicked()
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn prepare_diagnostic_flow_toolbar(&mut self) {
        self.controlled = true;
        self.status = "Aperçu isolé de la barre Flow · aucun navigateur Flow connecté.".to_owned();
        self.project_poll_worker = None;
        self.project_poll_error = None;
        self.project_change_pending = false;
        let project_id = "gui-flow-toolbar-fixture".to_owned();
        let title = "Une minute pour commencer".to_owned();
        self.active_project_id = project_id.clone();
        self.project = Some(media_import::Project {
            project_id: project_id.clone(),
            title: title.clone(),
            revision: Some(1),
            draft_id: None,
        });
        self.target_project = Some(media_import::ProjectTarget {
            project_id,
            title,
            import_block_reason: None,
        });
        self.last_project_poll =
            Some(std::time::Instant::now() + std::time::Duration::from_secs(30));
    }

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

    #[cfg(test)]
    pub(in crate::sites) fn set_ui_test_pending_home_open(&mut self) {
        self.pending_open = true;
        self.requested_url = BROWSER_HOME_URL.to_owned();
    }

    /// Add the media buttons in right-to-left order inside the compact dock's
    /// address row: Importer, then Sélectionner, so they read left-to-right
    /// after Aller.
    pub fn media_toolbar_buttons_rtl_ui(&mut self, ui: &mut egui::Ui) {
        self.media_buttons_ui(ui, true, false);
    }

    /// Keep media actions legible against the full-screen plum toolbar.
    pub fn browser_screen_media_toolbar_rtl_ui(&mut self, ui: &mut egui::Ui) {
        self.media_buttons_ui(ui, true, true);
    }

    /// Keep the Flow commands in their existing order when they share the wide header.
    pub fn media_toolbar_buttons_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| self.media_buttons_ui(ui, false, false));
    }

    /// Use the caller's wrapped layout so each command can fit a compact dock.
    #[cfg(test)]
    pub fn media_toolbar_buttons_inline_ui(&mut self, ui: &mut egui::Ui) {
        self.media_buttons_ui(ui, false, false);
    }

    /// Draw the Flow project context independently so the wide browser header
    /// can host it while compact docks keep it in the media panel.
    pub fn browser_panel_project_context_ui(&mut self, ui: &mut egui::Ui, show_problem_text: bool) {
        self.project_context_ui(ui, true, show_problem_text);
    }

    /// Render only the target label used by the full-screen browser toolbar.
    pub fn browser_screen_project_target_ui(&mut self, ui: &mut egui::Ui) {
        let target_width = ui.max_rect().width();
        ui.vertical(|context| {
            context.label(
                egui::RichText::new("PROJET CIBLE")
                    .size(8.0)
                    .strong()
                    .color(egui::Color32::from_rgb(210, 194, 216)),
            );
            context.horizontal(|row| {
                self.project_identity_ui(row, true, false, true, Some(target_width))
            });
        });
    }

    fn project_context_ui(
        &mut self,
        ui: &mut egui::Ui,
        inline_header: bool,
        show_problem_text: bool,
    ) {
        if inline_header {
            self.inline_project_context_ui(ui, show_problem_text);
            return;
        }

        ui.vertical(|context| {
            context.horizontal(|header| {
                let (dot, _) =
                    header.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                header
                    .painter()
                    .circle_filled(dot.center(), 3.0, crate::ui_theme::success(header));
                header.label(
                    egui::RichText::new("FLOW")
                        .size(10.0)
                        .strong()
                        .color(header.visuals().weak_text_color()),
                );
                header.with_layout(egui::Layout::right_to_left(egui::Align::Center), |header| {
                    header.label(
                        egui::RichText::new("PROJET CIBLE")
                            .size(9.0)
                            .strong()
                            .color(header.visuals().weak_text_color()),
                    );
                });
            });

            context.add_space(4.0);
            context.horizontal_wrapped(|row| {
                self.project_identity_ui(row, false, show_problem_text, false, None)
            });
            if show_problem_text {
                self.project_import_block_ui(context);
                self.project_context_warnings_ui(context);
            }
        });
    }

    fn inline_project_context_ui(&mut self, ui: &mut egui::Ui, show_problem_text: bool) {
        let success = crate::ui_theme::success(ui);
        let muted = ui.visuals().weak_text_color();
        let border = ui.visuals().widgets.noninteractive.bg_stroke;
        let target_fill = ui.visuals().widgets.noninteractive.bg_fill;
        let flow_fill = ui.visuals().faint_bg_color;

        ui.horizontal(|row| {
            egui::Frame::new()
                .fill(flow_fill)
                .stroke(border)
                .corner_radius(egui::CornerRadius::same(13))
                .inner_margin(egui::Margin::symmetric(8, 3))
                .show(row, |pill| {
                    pill.horizontal(|pill| {
                        pill.spacing_mut().item_spacing.x = 5.0;
                        let (dot, _) =
                            pill.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                        pill.painter().circle_filled(dot.center(), 3.0, success);
                        pill.label(
                            egui::RichText::new("FLOW")
                                .size(9.0)
                                .strong()
                                .color(success),
                        );
                    });
                });

            row.add_space(6.0);
            egui::Frame::new()
                .fill(target_fill)
                .stroke(border)
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(9, 3))
                .show(row, |chip| {
                    chip.horizontal(|chip| {
                        chip.label(
                            egui::RichText::new("PROJET CIBLE")
                                .size(8.0)
                                .strong()
                                .color(muted),
                        );
                        chip.separator();
                        self.project_identity_ui(chip, true, show_problem_text, false, None);
                    });
                });
        });

        if show_problem_text {
            ui.horizontal_wrapped(|row| {
                self.project_import_block_ui(row);
                self.project_context_warnings_ui(row);
            });
        }
    }

    fn project_identity_ui(
        &mut self,
        row: &mut egui::Ui,
        truncate_title: bool,
        show_problem_text: bool,
        dark_toolbar: bool,
        toolbar_target_width: Option<f32>,
    ) {
        if dark_toolbar && truncate_title {
            // This row has its own explicit title-to-button gap below.
            // Inherit no extra item spacing so the media button fits inside
            // the toolbar's clipped target area at compact dock widths.
            row.spacing_mut().item_spacing.x = 0.0;
        }
        let available_width = toolbar_target_width.unwrap_or_else(|| row.available_width());
        if let Some(target) = self.target_project.clone() {
            let title = egui::RichText::new(&target.title).strong();
            if truncate_title {
                let title_label = egui::Label::new(title).truncate();
                if dark_toolbar {
                    // Keep an extra 8 pt clear of the clipped edge so the
                    // button's painted border stays visible at the narrowest dock.
                    let title_width = (available_width - 64.0 - 16.0).max(0.0);
                    let title_height = row.spacing().interact_size.y;
                    row.add_sized(egui::vec2(title_width, title_height), title_label)
                        .on_hover_text(&target.title);
                    row.add_space(8.0);
                } else {
                    row.add(title_label).on_hover_text(&target.title);
                }
            } else {
                row.label(title);
            }
            let media_button = if dark_toolbar {
                egui::Button::new(
                    egui::RichText::new("Médias")
                        .size(10.5)
                        .strong()
                        .color(super::super::NAVIGATOR_PLUM),
                )
                .min_size(egui::vec2(64.0, 28.0))
                .fill(super::super::NAVIGATOR_RAIL)
                .stroke(egui::Stroke::new(1.0, super::super::NAVIGATOR_PLUM_EDGE))
                .corner_radius(egui::CornerRadius::same(6))
            } else {
                egui::Button::new("Médias du projet")
            };
            if self.has_current_project_context()
                && self
                    .project
                    .as_ref()
                    .is_some_and(|project| project.project_id == target.project_id)
                && row
                    .add(media_button)
                    .on_hover_text("Afficher les médias rattachés au projet cible.")
                    .clicked()
            {
                let operation_id = self
                    .controller
                    .as_ref()
                    .and_then(|controller| controller.state.import_report.as_ref())
                    .filter(|report| report.project_id == target.project_id)
                    .map(|report| report.operation_id.clone());
                self.project_media_request = Some((target.project_id, operation_id));
            }
        } else {
            let status_label = if self.active_project_id.trim().is_empty() {
                Some("Aucun projet sélectionné")
            } else if show_problem_text {
                Some("Projet actif indisponible")
            } else {
                None
            };
            if let Some(status_label) = status_label {
                if dark_toolbar {
                    let status_width = (available_width - 136.0 - 8.0).max(0.0);
                    let status_height = row.spacing().interact_size.y;
                    row.add_sized(
                        egui::vec2(status_width, status_height),
                        egui::Label::new(status_label).truncate(),
                    )
                    .on_hover_text(status_label);
                    row.add_space(8.0);
                } else {
                    row.label(status_label);
                }
            }
            let choose_project_button = if dark_toolbar {
                egui::Button::new(
                    egui::RichText::new("Choisir un projet")
                        .size(11.0)
                        .strong()
                        .color(super::super::NAVIGATOR_PLUM),
                )
                .min_size(egui::vec2(136.0, 28.0))
                .fill(super::super::NAVIGATOR_RAIL)
                .stroke(egui::Stroke::new(1.0, super::super::NAVIGATOR_PLUM_EDGE))
                .corner_radius(egui::CornerRadius::same(6))
            } else {
                egui::Button::new("Choisir un projet")
            };
            if row
                .add(choose_project_button)
                .on_hover_text("Les médias seront rattachés au projet actif dans Track Content.")
                .clicked()
            {
                self.project_selection_request = true;
            }
        }
    }

    fn project_import_block_ui(&self, ui: &mut egui::Ui) {
        if let Some(reason) = self
            .target_project
            .as_ref()
            .and_then(|target| target.import_block_reason.as_deref())
        {
            ui.colored_label(crate::ui_theme::warning(ui), reason);
        }
    }

    fn project_context_warnings_ui(&self, ui: &mut egui::Ui) {
        if let Some(target) = self.target_project.as_ref() {
            if let Some(message) = self.project_context_change_warning(&target.project_id) {
                ui.colored_label(crate::ui_theme::warning(ui), message);
            }
        } else if let Some(error) = self.project_poll_error.as_deref() {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                format!("Projet actif non vérifié : {error}"),
            );
        } else if self.active_project_id.trim().is_empty() {
            ui.small("Choisis un projet pour associer les médias du navigateur.");
        } else {
            ui.colored_label(
                crate::ui_theme::warning(ui),
                "Le projet actif n’est pas présent dans le registre Desktop synchronisé.",
            );
        }
    }

    /// Keep Flow's project target and media actions together in compact docks
    /// where the wide browser header cannot host them.
    pub fn browser_panel_controls_ui(&mut self, ui: &mut egui::Ui, show_problem_text: bool) {
        crate::ui_theme::workspace_panel(ui, |panel| {
            self.project_context_ui(panel, false, show_problem_text);
            panel.add_space(5.0);
            panel.separator();
            panel.add_space(5.0);
            panel.horizontal_wrapped(|row| self.media_buttons_ui(row, false, false));
        });
    }

    pub fn browser_panel_status_ui(
        &mut self,
        ui: &mut egui::Ui,
        move_errors_to_footer: bool,
    ) -> bool {
        if !move_errors_to_footer {
            self.status_ui(ui, false);
            return true;
        }
        let show_close_retry = self
            .closing_started
            .is_some_and(|started| started.elapsed() > super::CLOSE_TIMEOUT);
        if show_close_retry
            && ui.button("Réessayer la fermeture CEF").clicked()
            && let Err(error) = self.retry_close_transition()
        {
            self.set_error_feedback(error);
        }
        let mut has_visible_status = show_close_retry;
        if let Some(controller) = &self.controller {
            let report_failure_is_current = !controller.state.phase.busy()
                && controller
                    .state
                    .import_report
                    .as_ref()
                    .is_some_and(|report| !report.verified || report.failed_count > 0);
            if !report_failure_is_current && !controller.state.notice.is_empty() {
                ui.small(&controller.state.notice);
                has_visible_status = true;
            }
        }
        let has_pending_import = self.controller.as_ref().is_some_and(|controller| {
            !controller.state.phase.import_in_progress()
                && controller.state.pending_import.is_some()
        });
        let has_import_report = self.controller.as_ref().is_some_and(|controller| {
            !controller.state.phase.busy() && controller.state.import_report.is_some()
        });
        self.pending_import_ui(ui, true);
        self.import_report_ui(ui, true);
        has_visible_status || has_pending_import || has_import_report
    }

    pub fn project_controls_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(target) = self.target_project.clone() {
            ui.small(format!("Projet cible : {}", target.title));
            if self.has_current_project_context()
                && self
                    .project
                    .as_ref()
                    .is_some_and(|project| project.project_id == target.project_id)
                && ui.small_button("Médias du projet").clicked()
            {
                let operation_id = self
                    .controller
                    .as_ref()
                    .and_then(|controller| controller.state.import_report.as_ref())
                    .filter(|report| report.project_id == target.project_id)
                    .map(|report| report.operation_id.clone());
                self.project_media_request = Some((target.project_id.clone(), operation_id));
            }
            if let Some(reason) = target.import_block_reason.as_deref() {
                ui.colored_label(crate::ui_theme::warning(ui), reason);
            }
            if let Some(message) = self.project_context_change_warning(&target.project_id) {
                ui.colored_label(crate::ui_theme::warning(ui), message);
            }
        } else {
            if let Some(error) = self.project_poll_error.as_deref() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    format!("Projet actif non vérifié : {error}"),
                );
            } else if !self.active_project_id.trim().is_empty() {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Le projet actif n’est pas présent dans le registre Desktop synchronisé.",
                );
            }
            if ui
                .button("Choisir un projet")
                .on_hover_text("Les médias seront rattachés au projet actif dans Track Content.")
                .clicked()
            {
                self.project_selection_request = true;
            }
            if self.active_project_id.trim().is_empty() {
                ui.small("Les médias seront rattachés au projet actif dans Track Content.");
            }
        }
    }

    fn start_explorer_open(
        &mut self,
        ctx: &egui::Context,
        source: ExplorerOpenSource,
        directory: String,
    ) {
        self.start_explorer_open_with(
            ctx,
            source,
            directory,
            open_import_folder,
            spawn_flow_explorer_worker,
        );
    }

    fn start_explorer_open_with(
        &mut self,
        ctx: &egui::Context,
        source: ExplorerOpenSource,
        directory: String,
        launch: impl FnOnce(&Path) -> Result<(), String> + Send + 'static,
        spawn: impl FnOnce(ExplorerOpenTask) -> Result<(), String>,
    ) {
        if self.explorer_open_receiver.is_some() {
            return;
        }
        if self
            .error_feedback
            .as_deref()
            .is_some_and(is_flow_explorer_feedback)
        {
            self.error_feedback = None;
        }
        self.explorer_open_generation = self.explorer_open_generation.wrapping_add(1).max(1);
        let request = ExplorerOpenRequest {
            generation: self.explorer_open_generation,
            source,
            directory,
        };
        let (sender, receiver) = mpsc::channel();
        let worker_request = request.clone();
        let worker_ctx = ctx.clone();
        let task = Box::new(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                launch(Path::new(&worker_request.directory))
            }))
            .unwrap_or_else(|_| Err("Le lancement de l’Explorateur a échoué.".to_owned()));
            let _ = sender.send(ExplorerOpenReply {
                request: worker_request,
                result,
            });
            worker_ctx.request_repaint();
        });
        if let Err(error) = spawn(task) {
            self.set_error_feedback(flow_explorer_thread_error(&request, &error));
            ctx.request_repaint();
            return;
        }
        self.explorer_open_request = Some(request);
        self.explorer_open_receiver = Some(receiver);
        ctx.request_repaint_after(Duration::from_millis(80));
    }

    fn poll_explorer_open(&mut self, ctx: &egui::Context) {
        let Some(request) = self.explorer_open_request.clone() else {
            self.explorer_open_receiver = None;
            return;
        };
        if !self.explorer_open_request_is_current(&request) {
            self.explorer_open_request = None;
            self.explorer_open_receiver = None;
            return;
        }
        let Some(receiver) = self.explorer_open_receiver.take() else {
            self.set_error_feedback(flow_explorer_disconnect_error(&request));
            self.explorer_open_request = None;
            return;
        };
        match poll_explorer_open_receiver(&receiver) {
            ExplorerOpenPoll::Waiting => {
                self.explorer_open_receiver = Some(receiver);
                ctx.request_repaint_after(Duration::from_millis(80));
            }
            ExplorerOpenPoll::Reply(reply) => {
                self.explorer_open_request = None;
                let current_context =
                    reply.request == request && self.explorer_open_request_is_current(&request);
                if let Some(error) =
                    flow_explorer_completion_feedback(&request, current_context, reply.result)
                {
                    self.set_error_feedback(error);
                }
            }
            ExplorerOpenPoll::Disconnected => {
                self.explorer_open_request = None;
                if let Some(error) = flow_explorer_disconnect_feedback(
                    &request,
                    self.explorer_open_request_is_current(&request),
                ) {
                    self.set_error_feedback(error);
                }
            }
        }
    }

    fn explorer_open_request_is_current(&self, request: &ExplorerOpenRequest) -> bool {
        if request.generation != self.explorer_open_generation {
            return false;
        }
        let Some(controller) = self.controller.as_ref() else {
            return false;
        };
        match &request.source {
            ExplorerOpenSource::PendingImport {
                project_id,
                operation_id,
            } => controller
                .state
                .pending_import
                .as_ref()
                .is_some_and(|pending| {
                    pending.project_id == *project_id
                        && pending.operation_id == *operation_id
                        && pending.directory == request.directory
                }),
            ExplorerOpenSource::ImportReport {
                project_id,
                operation_id,
            } => controller
                .state
                .import_report
                .as_ref()
                .is_some_and(|report| {
                    report.project_id == *project_id
                        && report.operation_id == *operation_id
                        && report.directory == request.directory
                }),
        }
    }

    fn status_ui(&mut self, ui: &mut egui::Ui, show_project: bool) {
        self.poll_explorer_open(ui.ctx());
        let compact = self.native_navigation_ready();
        if self
            .closing_started
            .is_some_and(|started| started.elapsed() > super::CLOSE_TIMEOUT)
            && ui.button("Réessayer la fermeture CEF").clicked()
            && let Err(error) = self.retry_close_transition()
        {
            self.status = error;
        }
        let ready = self.controls_ready() && !self.resume_picker_after_mode_switch;
        let picking = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.picking());
        let selected = self
            .controller
            .as_ref()
            .map(|controller| controller.state.phase.selected())
            .unwrap_or(0);

        if show_project {
            ui.horizontal_wrapped(|ui| self.project_controls_ui(ui));
        }

        if !self.controlled && !compact {
            ui.small("Ouvre Flow dans cette page, puis clique sur « Sélectionner les médias ». La première activation prépare le navigateur automatiquement.");
        } else if !ready {
            match self
                .controller
                .as_ref()
                .map(|controller| &controller.state.phase)
            {
                Some(controller::Phase::PreparingSelection) => {
                    ui.small("Préparation de la sélection…");
                }
                Some(controller::Phase::PausingSelection { .. }) => {
                    ui.small("Mise en pause de la sélection…");
                }
                Some(controller::Phase::Importing { current, total }) if *total > 0 => {
                    ui.small(format!("Import du média {current} sur {total}…"));
                }
                Some(controller::Phase::Verifying) => {
                    ui.small("Vérification des fichiers enregistrés…");
                }
                _ => {
                    ui.small("Préparation du navigateur et de la sélection…");
                }
            }
        } else if picking {
            ui.small("Sélection active · clique sur les médias Flow; re-clique sur « Sélectionner les médias » pour mettre en pause. L’import est disponible dès maintenant.");
        } else if self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.pending_import.is_some())
        {
            ui.small("L’import attend une vérification. Le projet et la sélection restent conservés jusqu’à sa confirmation.");
        } else if matches!(
            self.controller
                .as_ref()
                .map(|controller| &controller.state.phase),
            Some(controller::Phase::Failed { .. })
        ) {
            ui.small("L’opération a échoué. Aucun succès n’est annoncé; consulte le détail ou relance après vérification.");
        } else if selected > 0 {
            ui.small(format!(
                "Sélection en pause · {selected} média(s) conservé(s) · clique sur « Importer » pour les ajouter au projet."
            ));
        } else if !compact {
            ui.small("Clique sur « Sélectionner les médias », puis sur les vignettes Flow. Le contour vert et le compteur confirment les choix.");
        }

        if let Some(controller) = &self.controller {
            if !controller.state.notice.is_empty() {
                ui.small(&controller.state.notice);
            }
            if let Some(error) = &controller.state.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
        }
        self.pending_import_ui(ui, false);
        self.import_report_ui(ui, false);
        if !compact || !ready {
            ui.small(&self.status);
        }
    }

    fn pending_import_ui(&mut self, ui: &mut egui::Ui, move_errors_to_footer: bool) {
        self.poll_explorer_open(ui.ctx());
        let Some(controller) = self.controller.as_ref() else {
            return;
        };
        if controller.state.phase.import_in_progress() {
            return;
        }
        let Some(pending) = controller.state.pending_import.clone() else {
            return;
        };
        let can_release_project = controller.state.error.is_some();
        crate::ui_theme::workspace_panel(ui, |ui| {
            ui.strong("Reprise de l’import en attente");
            ui.small(format!(
                "Opération {} · projet {}",
                pending.operation_id, pending.project_id
            ));
            ui.horizontal_wrapped(|ui| {
                if ui.button("Reprendre la vérification").clicked()
                    && let (Some(controller), Some(project)) =
                        (self.controller.as_mut(), self.project.as_ref())
                    && project.project_id == pending.project_id
                    && let Err(error) = controller.send(controller::Command::Reverify {
                        project: project.clone(),
                        operation_id: pending.operation_id.clone(),
                    })
                {
                    self.set_error_feedback(error);
                }
                let open_pending = self.explorer_open_receiver.is_some();
                if ui
                    .add_enabled(
                        !open_pending,
                        egui::Button::new(if open_pending {
                            "Ouverture du dossier…"
                        } else {
                            "Afficher le dossier conservé"
                        }),
                    )
                    .clicked()
                {
                    self.start_explorer_open(
                        ui.ctx(),
                        ExplorerOpenSource::PendingImport {
                            project_id: pending.project_id.clone(),
                            operation_id: pending.operation_id.clone(),
                        },
                        pending.directory.clone(),
                    );
                }
                if can_release_project && ui.button("Libérer le projet").clicked() {
                    if let Some(controller) = self.controller.as_mut() {
                        controller.state.pending_import = None;
                    }
                    self.status = format!(
                        "Reprise abandonnée · fichiers et reçu conservés dans {} · rattachement non confirmé.",
                        pending.directory
                    );
                }
            });
            if can_release_project && !move_errors_to_footer {
                ui.colored_label(
                    crate::ui_theme::warning(ui),
                    "Rattachement non confirmé. Libérer le projet conserve le reçu et les fichiers sur disque.",
                );
            }
            ui.monospace(&pending.directory);
        });
    }

    fn import_report_ui(&mut self, ui: &mut egui::Ui, move_errors_to_footer: bool) {
        self.poll_explorer_open(ui.ctx());
        let Some(report) = self
            .controller
            .as_ref()
            .and_then(|controller| controller.state.import_report.clone())
        else {
            return;
        };
        if self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.busy())
        {
            return;
        }
        let verified_count = report
            .artifacts
            .iter()
            .filter(|item| {
                item.verification.present
                    && item.verification.size_matches
                    && item.verification.hash_matches
                    && item.verification.project_reference_matches
                    && item.verification.error.is_none()
            })
            .count();
        crate::ui_theme::workspace_panel(ui, |ui| {
            if report.verified && report.failed_count == 0 {
                ui.colored_label(
                    crate::ui_theme::success(ui),
                    format!(
                        "{} médias enregistrés et vérifiés dans « {} »",
                        report.saved_count, report.project_title
                    ),
                );
            } else if report.saved_count > 0 {
                if !move_errors_to_footer {
                    ui.colored_label(
                        crate::ui_theme::warning(ui),
                        format!(
                            "Import partiel · {verified_count} média(s) vérifié(s), {} échec(s) dans « {} »",
                            report.failed_count, report.project_title
                        ),
                    );
                }
            } else {
                if !move_errors_to_footer {
                    ui.colored_label(
                        crate::ui_theme::error(ui),
                        format!(
                            "Aucun média n’a été enregistré dans « {} »",
                            report.project_title
                        ),
                    );
                }
            }
            ui.horizontal_wrapped(|ui| {
                if report.saved_count > 0
                    && ui
                        .button(format!("Voir les {} médias", report.saved_count))
                        .clicked()
                {
                    self.project_media_request =
                        Some((report.project_id.clone(), Some(report.operation_id.clone())));
                }
                let open_pending = self.explorer_open_receiver.is_some();
                if ui
                    .add_enabled(
                        !open_pending,
                        egui::Button::new(if open_pending {
                            "Ouverture du dossier…"
                        } else {
                            "Afficher le dossier"
                        }),
                    )
                    .clicked()
                {
                    self.start_explorer_open(
                        ui.ctx(),
                        ExplorerOpenSource::ImportReport {
                            project_id: report.project_id.clone(),
                            operation_id: report.operation_id.clone(),
                        },
                        report.directory.clone(),
                    );
                }
                if ui.button("Voir les détails").clicked() {
                    self.show_report_details = !self.show_report_details;
                }
                let retry_indexes = report
                    .failures
                    .iter()
                    .filter(|failure| failure.selection_index > 0)
                    .map(|failure| failure.selection_index)
                    .collect::<Vec<_>>();
                if !retry_indexes.is_empty()
                    && ui
                        .button(format!("Réessayer les {} échecs", retry_indexes.len()))
                        .clicked()
                    && let (Some(controller), Some(project)) =
                        (self.controller.as_mut(), self.project.as_ref())
                    && let Err(error) = controller.send(controller::Command::RetryImport {
                        project: project.clone(),
                        operation_id: report.operation_id.clone(),
                        selection_indexes: retry_indexes,
                    })
                {
                    self.set_error_feedback(error);
                }
                let needs_reverification = report.artifacts.iter().any(|item| {
                    !item.verification.present
                        || !item.verification.hash_matches
                        || !item.verification.project_reference_matches
                });
                if needs_reverification
                    && ui.button("Vérifier à nouveau").clicked()
                    && let (Some(controller), Some(project)) =
                        (self.controller.as_mut(), self.project.as_ref())
                    && let Err(error) = controller.send(controller::Command::Reverify {
                        project: project.clone(),
                        operation_id: report.operation_id.clone(),
                    })
                {
                    self.set_error_feedback(error);
                }
            });
            if self.show_report_details {
                ui.separator();
                let details_summary = if move_errors_to_footer {
                    format!(
                        "Opération {} · projectId {} · {} demandé(s), {} fichier(s) enregistré(s), {} dédoublonné(s)",
                        report.operation_id,
                        report.project_id,
                        report.requested_count,
                        report.saved_count,
                        report.deduplicated_count
                    )
                } else {
                    format!(
                        "Opération {} · projectId {} · {} demandé(s), {} fichier(s) enregistré(s), {} dédoublonné(s), {} échec(s)",
                        report.operation_id,
                        report.project_id,
                        report.requested_count,
                        report.saved_count,
                        report.deduplicated_count,
                        report.failed_count
                    )
                };
                ui.small(details_summary);
                for item in &report.artifacts {
                    let verified = item.verification.present
                        && item.verification.size_matches
                        && item.verification.hash_matches
                        && item.verification.project_reference_matches
                        && item.verification.error.is_none();
                    if !move_errors_to_footer || verified {
                        ui.small(format!(
                            "{} · {} · {} octets · {}",
                            item.artifact.name,
                            item.artifact.mime_type,
                            item.verification.bytes.unwrap_or_default(),
                            if verified {
                                "fichier, taille, empreinte et rattachement vérifiés"
                            } else {
                                "vérification incomplète"
                            }
                        ));
                    }
                    ui.monospace(&item.artifact.storage_ref);
                    ui.monospace(format!("SHA-256 · {}", item.artifact.sha256));
                    if let Some((width, height)) = item.verification.dimensions {
                        ui.small(format!("{width} × {height}"));
                    }
                    if !move_errors_to_footer && let Some(error) = &item.verification.error {
                        ui.colored_label(crate::ui_theme::error(ui), error);
                    }
                }
                if !move_errors_to_footer {
                    for failure in &report.failures {
                        ui.colored_label(
                            crate::ui_theme::warning(ui),
                            format!("{} · {}", failure.name, failure.reason),
                        );
                    }
                }
                if !move_errors_to_footer {
                    for warning in &report.cleanup_warnings {
                        ui.colored_label(crate::ui_theme::warning(ui), warning);
                    }
                }
                ui.monospace(&report.directory);
            }
        });
    }

    fn media_buttons_ui(
        &mut self,
        ui: &mut egui::Ui,
        right_to_left: bool,
        browser_screen_toolbar: bool,
    ) {
        let switching = self.closing_started.is_some() || self.resume_picker_after_mode_switch;
        let manual_can_start = !self.controlled && !switching && self.session.is_some();
        let ready =
            (self.controls_ready() && !self.resume_picker_after_mode_switch) || manual_can_start;
        let picking = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.phase.picking());
        let selected = self
            .controller
            .as_ref()
            .map(|controller| controller.state.phase.selected())
            .unwrap_or(0);
        let pending_import = self
            .controller
            .as_ref()
            .and_then(|controller| controller.state.pending_import.as_ref())
            .is_some_and(|pending| {
                self.project
                    .as_ref()
                    .is_some_and(|project| project.project_id == pending.project_id)
            });
        let retry_controlled_downloads = self
            .controller
            .as_ref()
            .is_some_and(|controller| controller.state.download_retry_available);
        let download_retry_available =
            self.native_downloads.retry_available() || retry_controlled_downloads;
        let (selection_clicked, import_clicked, retry_clicked) = if right_to_left {
            let import_clicked =
                import_media_button(ui, ready, selected, pending_import, browser_screen_toolbar);
            let selection_clicked = select_media_button(
                ui,
                ready,
                picking,
                selected,
                pending_import,
                browser_screen_toolbar,
            );
            let retry_clicked =
                download_retry_available && retry_downloads_button(ui, browser_screen_toolbar);
            (selection_clicked, import_clicked, retry_clicked)
        } else {
            let selection_clicked = select_media_button(
                ui,
                ready,
                picking,
                selected,
                pending_import,
                browser_screen_toolbar,
            );
            let import_clicked =
                import_media_button(ui, ready, selected, pending_import, browser_screen_toolbar);
            let retry_clicked =
                download_retry_available && retry_downloads_button(ui, browser_screen_toolbar);
            (selection_clicked, import_clicked, retry_clicked)
        };

        let result = if selection_clicked && !self.controlled {
            self.resume_picker_after_mode_switch = true;
            match self.switch_mode(true) {
                Ok(()) => Ok(()),
                Err(error) => {
                    self.resume_picker_after_mode_switch = false;
                    Err(error)
                }
            }
        } else if selection_clicked {
            self.controller
                .as_mut()
                .map(|controller| controller.send(controller::Command::Picker(!picking)))
                .unwrap_or(Ok(()))
        } else if import_clicked && !pending_import && !self.has_current_project_context() {
            self.import_after_project_choice = self.controller.as_ref().and_then(|controller| {
                let selection_ids = controller.state.selection_ids.as_ref()?;
                (!selection_ids.is_empty()).then(|| {
                    (
                        controller.target_id().to_owned(),
                        controller.state.page.clone(),
                        selection_ids.clone(),
                    )
                })
            });
            self.project_selection_request = true;
            self.status = if self.import_after_project_choice.is_some() {
                "Choisir un projet pour enregistrer les médias sélectionnés.".to_owned()
            } else {
                "La sélection se synchronise. Choisir un projet, puis relancer l’import.".to_owned()
            };
            Ok(())
        } else if import_clicked {
            match (self.controller.as_mut(), self.project.as_ref()) {
                (Some(controller), Some(project)) => {
                    if pending_import {
                        let operation_id = controller
                            .state
                            .pending_import
                            .as_ref()
                            .map(|pending| pending.operation_id.clone())
                            .unwrap_or_default();
                        controller.send(controller::Command::Reverify {
                            project: project.clone(),
                            operation_id,
                        })
                    } else {
                        let retry = controller
                            .state
                            .import_report
                            .as_ref()
                            .filter(|report| {
                                report.project_id == project.project_id
                                    && report.operation_id.starts_with("browser-")
                                    && report
                                        .failures
                                        .iter()
                                        .any(|failure| failure.selection_index > 0)
                            })
                            .map(|report| {
                                (
                                    report.operation_id.clone(),
                                    report
                                        .failures
                                        .iter()
                                        .filter(|failure| failure.selection_index > 0)
                                        .map(|failure| failure.selection_index)
                                        .collect::<Vec<_>>(),
                                )
                            });
                        if let Some((operation_id, selection_indexes)) = retry {
                            controller.send(controller::Command::RetryImport {
                                project: project.clone(),
                                operation_id,
                                selection_indexes,
                            })
                        } else {
                            controller.send(controller::Command::Import(project.clone()))
                        }
                    }
                }
                _ => Ok(()),
            }
        } else if retry_clicked {
            if self.native_downloads.retry_available() {
                self.native_downloads.retry_pending();
            }
            let retry_result = if retry_controlled_downloads {
                self.controller
                    .as_mut()
                    .map(|controller| controller.send(controller::Command::RetryDownloads))
                    .unwrap_or(Ok(()))
            } else {
                Ok(())
            };
            self.error_feedback = None;
            self.status = "Reprise des téléchargements conservés…".to_owned();
            retry_result
        } else {
            Ok(())
        };

        if let Err(error) = result {
            self.set_error_feedback(error);
        }
    }
}

#[cfg(test)]
mod explorer_open_tests {
    use std::sync::mpsc;

    use super::{
        ExplorerOpenPoll, ExplorerOpenRequest, ExplorerOpenSource, FlowBrowser,
        flow_explorer_completion_feedback, flow_explorer_disconnect_feedback,
        poll_explorer_open_receiver,
    };
    use eframe::egui;

    fn request() -> ExplorerOpenRequest {
        ExplorerOpenRequest {
            generation: 7,
            source: ExplorerOpenSource::ImportReport {
                project_id: "project-a".to_owned(),
                operation_id: "operation-a".to_owned(),
            },
            directory: "C:/imports/operation-a".to_owned(),
        }
    }

    #[test]
    fn explorer_worker_spawn_refusal_is_visible_and_can_be_retried() {
        let context = egui::Context::default();
        let mut browser = FlowBrowser::default();
        let target = request();

        browser.start_explorer_open_with(
            &context,
            target.source.clone(),
            target.directory.clone(),
            |_| Ok(()),
            |_| Err("thread creation refused".to_owned()),
        );

        assert!(browser.explorer_open_receiver.is_none());
        assert!(browser.explorer_open_request.is_none());
        assert!(
            browser
                .error_feedback
                .as_deref()
                .is_some_and(|error| error.contains("thread creation refused"))
        );

        browser.start_explorer_open_with(
            &context,
            target.source,
            target.directory,
            |_| Ok(()),
            |task| {
                task();
                Ok(())
            },
        );
        assert!(browser.explorer_open_receiver.is_some());
        assert_eq!(browser.error_feedback, None);
    }

    #[test]
    fn explorer_worker_error_is_visible_only_for_its_current_context() {
        let request = request();
        let current = flow_explorer_completion_feedback(
            &request,
            true,
            Err("Explorer refused the directory".to_owned()),
        );
        assert!(
            current
                .as_deref()
                .is_some_and(|error| error.contains("Explorer refused the directory"))
        );

        let stale = flow_explorer_completion_feedback(
            &request,
            false,
            Err("Explorer refused the directory".to_owned()),
        );
        assert_eq!(stale, None);
    }

    #[test]
    fn explorer_worker_disconnect_is_visible_only_for_its_current_context() {
        let request = request();
        let (sender, receiver) = mpsc::channel();
        drop(sender);
        assert!(matches!(
            poll_explorer_open_receiver(&receiver),
            ExplorerOpenPoll::Disconnected
        ));
        assert!(
            flow_explorer_disconnect_feedback(&request, true)
                .as_deref()
                .is_some_and(|error| error.contains("s’est arrêté sans résultat"))
        );
        assert_eq!(flow_explorer_disconnect_feedback(&request, false), None);
    }
}
