//! One shared host for the terminal, utility views, browser and media tools.

use super::{RightPanelTab, TrackContentApp, egui};

const MAIN_AREA_RESERVE: f32 = 180.0;
const STUDIO_MAIN_AREA_RESERVE: f32 = 590.0;

pub(super) struct WorkPanelLayout {
    pub(super) resized_width: Option<f32>,
    pub(super) resized_height: Option<f32>,
    pub(super) open_history: bool,
}

impl TrackContentApp {
    pub(super) fn render_work_panel(
        &mut self,
        ctx: &egui::Context,
        sites_browser_rect: &mut Option<egui::Rect>,
    ) -> Option<WorkPanelLayout> {
        // Outils web uses the full work area and leaves shared dock preferences intact.
        if self.shell.screen == super::Screen::Tools || !self.shell.layout_preferences.panel_visible
        {
            return None;
        }

        let dock = self.effective_work_panel_dock();
        let panel_id = if self.workspaces.panel.expanded {
            "workbench-shared-panel-expanded"
        } else {
            "workbench-shared-panel"
        };
        let mut open_history = false;
        let output_rect = match dock {
            crate::layout::DockPosition::Right => {
                let effective = self.effective_layout(ctx);
                let max_width = effective.max_right_panel_width.max(180.0);
                let minimum_width = crate::layout::MIN_PANEL_WIDTH.min(max_width);
                let width = if self.workspaces.panel.expanded {
                    max_width
                } else {
                    effective
                        .right_panel_width
                        .max(minimum_width)
                        .min(max_width)
                };
                let min_width = if self.workspaces.panel.expanded {
                    max_width
                } else {
                    minimum_width.min(width)
                };
                // SidePanel keeps its own last rect, which may have been clamped by a narrow
                // viewport. Re-seed that width from LayoutPreferences so widening the window
                // can restore the user's preferred dock width. Drag changes are copied back to
                // LayoutPreferences immediately after this panel is rendered.
                let panel_state_id = egui::Id::new(panel_id);
                if let Some(mut panel_state) =
                    egui::containers::panel::PanelState::load(ctx, panel_state_id)
                {
                    let min = panel_state.rect.min;
                    let max_y = panel_state.rect.max.y;
                    panel_state.rect =
                        egui::Rect::from_min_max(min, egui::Pos2::new(min.x + width, max_y));
                    ctx.data_mut(|data| data.insert_persisted(panel_state_id, panel_state));
                }
                let studio_dock = self.shell.screen == super::Screen::EditingStudio;
                let output = egui::SidePanel::right(panel_id)
                    .default_width(width)
                    .min_width(min_width)
                    .max_width(max_width)
                    .resizable(!self.workspaces.panel.expanded)
                    .show_separator_line(!studio_dock)
                    .frame(egui::Frame::new().fill(if studio_dock {
                        super::editing_studio_theme::STUDIO_CANVAS
                    } else {
                        ctx.style().visuals.panel_fill
                    }))
                    .show(ctx, |ui| {
                        ui.take_available_space();
                        self.work_panel_contents(ui, ctx, sites_browser_rect, &mut open_history);
                        if studio_dock {
                            if let Some(browser_rect) = *sites_browser_rect {
                                let panel_rect = ui.max_rect();
                                let gutter_right = browser_rect
                                    .left()
                                    .clamp(panel_rect.left(), panel_rect.right());
                                if gutter_right > panel_rect.left() {
                                    let gutter_rect = egui::Rect::from_min_max(
                                        panel_rect.left_top(),
                                        egui::pos2(gutter_right, panel_rect.bottom()),
                                    );
                                    ui.painter().rect_filled(
                                        gutter_rect,
                                        egui::CornerRadius::ZERO,
                                        super::editing_studio_theme::STUDIO_CANVAS,
                                    );
                                }
                            }
                        }
                    });
                let actual = output.response.rect.width();
                let resize_response = (!self.workspaces.panel.expanded)
                    .then(|| ctx.read_response(egui::Id::new(panel_id).with("__resize")))
                    .flatten();
                let dragging = resize_response
                    .as_ref()
                    .is_some_and(|response| response.dragged());
                if studio_dock {
                    let edge_color = if resize_response
                        .as_ref()
                        .is_some_and(|response| response.hovered() || response.dragged())
                    {
                        super::editing_studio_theme::STUDIO_ACCENT
                    } else {
                        super::editing_studio_theme::STUDIO_BORDER
                    };
                    ctx.layer_painter(egui::LayerId::background()).vline(
                        output.response.rect.left() + 0.5,
                        output.response.rect.y_range(),
                        egui::Stroke::new(1.0, edge_color),
                    );
                }
                WorkPanelLayout {
                    resized_width: (dragging && (actual - width).abs() > 1.0).then_some(actual),
                    resized_height: None,
                    open_history,
                }
            }
            crate::layout::DockPosition::Bottom => {
                let available_height = ctx.available_rect().height().max(0.0);
                let expanded =
                    self.workspaces.panel.expanded && self.shell.screen != super::Screen::Tools;
                let max_height = if matches!(
                    self.shell.screen,
                    super::Screen::EditingStudio | super::Screen::HyperframesStudio
                ) {
                    (available_height - STUDIO_MAIN_AREA_RESERVE)
                        .clamp(0.0, crate::layout::MAX_PANEL_HEIGHT)
                } else if expanded {
                    available_height
                } else {
                    (available_height - MAIN_AREA_RESERVE)
                        .clamp(170.0, crate::layout::MAX_PANEL_HEIGHT)
                };
                let min_height = if expanded {
                    max_height
                } else {
                    crate::layout::MIN_PANEL_HEIGHT.min(max_height)
                };
                let height = if expanded {
                    max_height
                } else {
                    self.shell.layout_preferences.panel_height.min(max_height)
                };
                let output = egui::TopBottomPanel::bottom(panel_id)
                    .default_height(height)
                    .min_height(min_height)
                    .max_height(max_height)
                    .resizable(!expanded)
                    .frame(egui::Frame::new().fill(ctx.style().visuals.panel_fill))
                    .show(ctx, |ui| {
                        ui.take_available_space();
                        self.work_panel_contents(ui, ctx, sites_browser_rect, &mut open_history);
                    });
                let actual = output.response.rect.height();
                let dragging = !expanded
                    && ctx
                        .read_response(egui::Id::new(panel_id).with("__resize"))
                        .is_some_and(|response| response.dragged());
                WorkPanelLayout {
                    resized_width: None,
                    resized_height: (dragging && (actual - height).abs() > 1.0).then_some(actual),
                    open_history,
                }
            }
        };
        Some(output_rect)
    }

    fn work_panel_contents(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        sites_browser_rect: &mut Option<egui::Rect>,
        open_history: &mut bool,
    ) {
        let mut requested_tab = None;
        let mut toggle_expanded = false;
        let active = self.workspaces.panel.active_tab;

        if self.shell.screen == super::Screen::Tools
            && self.workspaces.tools_web_workspace.header_visible()
        {
            self.workspaces.tools_web_workspace.show_panel_status_ui(ui);
            ui.separator();
        }

        let active_content = self.workspaces.panel.active_tab;
        if self.workspaces.panel.is_tab_open(active_content) {
            match active_content {
                RightPanelTab::Home => {
                    self.work_panel_home_contents(ui, open_history, &mut requested_tab);
                }
                RightPanelTab::Agents => self.agent_conversation_ui(ui, ctx),
                RightPanelTab::Terminal => {
                    let panel_expanded = self.workspaces.panel.expanded;
                    let show_focus = !matches!(
                        self.shell.screen,
                        super::Screen::Tools | super::Screen::Browser
                    );
                    toggle_expanded = self.workspaces.panel.terminal.show_in_work_panel(
                        ui,
                        ctx,
                        panel_expanded,
                        show_focus,
                    );
                }
                RightPanelTab::Journal | RightPanelTab::Ports | RightPanelTab::Output => {
                    *open_history = self.workspaces.panel.utility_views.show(
                        ui,
                        ctx,
                        &mut self.workspaces.tools_web_workspace,
                        self.scripts.run.as_ref(),
                        false,
                        active,
                    );
                }
                RightPanelTab::Browser => {
                    if self.shell.screen == super::Screen::Tools
                        && self.workspaces.panel.pending_tab != Some(RightPanelTab::Browser)
                    {
                        ui.label("Le navigateur intégré s’affiche dans l’atelier natif après la transition /tools.");
                    } else if self.workspaces.panel.pending_tab == Some(RightPanelTab::Browser)
                        && self.shell.screen == super::Screen::Tools
                    {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Préparation de /tools avant l’ouverture du navigateur…");
                        });
                    } else if self.shell.screen == super::Screen::HyperframesStudio {
                        ui.heading("Navigateur partagé en pause");
                        ui.small(
                        "HyperFrames Studio utilise la WebView intégrée. Le navigateur partagé sera disponible après avoir quitté cette section.",
                    );
                    } else {
                        *sites_browser_rect = self.workspaces.sites_workspace.compact_browser_ui(
                            ui,
                            &mut self.workspaces.webview_host,
                            Some(self.shell.layout_preferences.panel_dock),
                        );
                    }
                }
                RightPanelTab::ArtifactPreview => {
                    egui::ScrollArea::vertical()
                        .id_salt("work-panel-artifact-video-preview")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.render_artifact_video_preview(ui));
                }
                RightPanelTab::MediaViewer => {
                    egui::ScrollArea::vertical()
                        .id_salt("work-panel-media-viewer")
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.render_media_viewer(ui));
                }
            }
        } else {
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                ui.label(egui::RichText::new("Aucun onglet ouvert.").size(18.0));
                ui.small("Utilisez + pour ouvrir une vue.");
            });
        }

        #[cfg(all(windows, feature = "gui-diagnostics"))]
        {
            let min_rect = ui.min_rect();
            let max_rect = ui.max_rect();
            self.workspaces.panel.diagnostic_content_min_size =
                [min_rect.width(), min_rect.height()];
            self.workspaces.panel.diagnostic_content_max_size =
                [max_rect.width(), max_rect.height()];
        }

        if let Some(tab) = requested_tab {
            self.choose_right_panel_tab(tab, ctx);
        }
        if toggle_expanded {
            self.toggle_right_panel_focus(ctx);
        }
    }

    pub(super) fn work_panel_menu_views(&self) -> Vec<RightPanelTab> {
        openable_work_panel_views(
            self.artifact_video_preview_available(),
            self.media_viewer.open,
        )
    }

    fn work_panel_home_views(&self) -> Vec<RightPanelTab> {
        let mut views = vec![
            RightPanelTab::Agents,
            RightPanelTab::Browser,
            RightPanelTab::Journal,
            RightPanelTab::Output,
            RightPanelTab::Ports,
            RightPanelTab::Terminal,
        ];
        if self.artifact_video_preview_available() {
            views.push(RightPanelTab::ArtifactPreview);
        }
        if self.media_viewer.open {
            views.push(RightPanelTab::MediaViewer);
        }
        crate::work_panel::Workspace::ranked_views(
            &self.shell.layout_preferences.panel_view_usage,
            views,
        )
    }

    fn work_panel_home_contents(
        &mut self,
        ui: &mut egui::Ui,
        open_history: &mut bool,
        requested_tab: &mut Option<RightPanelTab>,
    ) {
        self.refresh_home_snapshot_if_needed();

        let active_project = self
            .project_catalog
            .projects
            .iter()
            .find(|project| project.project_id == self.shell.project_id)
            .cloned();
        let dashboard_plan = self
            .shell
            .current_plan
            .as_ref()
            .filter(|plan| self.plan_matches_active_project(plan))
            .cloned()
            .or_else(|| {
                self.shell
                    .home_latest_plan
                    .as_ref()
                    .filter(|plan| self.plan_matches_active_project(plan))
                    .cloned()
            });
        let recent_plan_runs = self
            .shell
            .history
            .iter()
            .filter(|run| run.project_id.as_deref() == Some(self.shell.project_id.as_str()))
            .take(3)
            .cloned()
            .collect::<Vec<_>>();
        let active_scripts = self
            .scripts
            .history
            .iter()
            .filter(|run| {
                run.get("status")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|status| matches!(status, "queued" | "running"))
            })
            .count();
        let issues =
            super::home_dashboard_ui::unresolved_home_issues(self, dashboard_plan.as_ref());
        let ranked_views = self.work_panel_home_views();
        let summary = [
            (
                "PROJET ACTIF",
                active_project
                    .as_ref()
                    .map(|project| project.title.clone())
                    .unwrap_or_else(|| "Aucun projet sélectionné".to_owned()),
                active_project
                    .as_ref()
                    .map(|project| project.project_id.clone())
                    .unwrap_or_else(|| "Importe ou sélectionne un projet.".to_owned()),
            ),
            (
                "EN COURS",
                active_scripts.to_string(),
                "exécution(s) de script active(s)".to_owned(),
            ),
            (
                "À REPRENDRE",
                issues.len().to_string(),
                "échec(s) ou validation(s) non résolu(s)".to_owned(),
            ),
        ];

        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 0))
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("work-panel-home")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(12.0);
                        ui.label(
                            egui::RichText::new("Votre espace de travail")
                                .size(21.0)
                                .strong(),
                        );
                        ui.label(
                            egui::RichText::new(
                                "Accédez aux vues utiles et reprenez l’activité importante.",
                            )
                            .size(12.5)
                            .color(ui.visuals().weak_text_color()),
                        );
                        ui.add_space(14.0);

                        ui.label(
                            egui::RichText::new("VUES")
                                .size(10.5)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        let cards = ranked_views;
                        let columns = if ui.available_width() >= 410.0 { 2 } else { 1 };
                        ui.columns(columns, |columns_ui| {
                            for (index, tab) in cards.iter().copied().enumerate() {
                                let column = &mut columns_ui[index % columns];
                                let response = work_panel_view_card(column, tab);
                                if response.clicked() {
                                    *requested_tab = Some(tab);
                                }
                                column.add_space(7.0);
                            }
                        });

                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("ACTIVITÉ RÉCENTE")
                                    .size(10.5)
                                    .strong()
                                    .color(crate::ui_theme::accent(ui)),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .small_button("Opérations et résultats ›")
                                        .on_hover_text("Ouvrir Opérations et résultats")
                                        .clicked()
                                    {
                                        *open_history = true;
                                    }
                                },
                            );
                        });
                        egui::Frame::new()
                            .fill(ui.visuals().window_fill())
                            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                            .corner_radius(9)
                            .inner_margin(egui::Margin::symmetric(12, 10))
                            .show(ui, |ui| {
                                super::home_dashboard_ui::show_home_executions(
                                    ui,
                                    self,
                                    &recent_plan_runs,
                                    active_scripts,
                                );
                            });

                        ui.add_space(10.0);
                        ui.label(
                            egui::RichText::new("EN BREF")
                                .size(10.5)
                                .strong()
                                .color(crate::ui_theme::accent(ui)),
                        );
                        let summary_columns = if ui.available_width() >= 410.0 { 3 } else { 1 };
                        ui.columns(summary_columns, |columns_ui| {
                            for (index, (label, value, detail)) in summary.iter().enumerate() {
                                work_panel_summary_card(
                                    &mut columns_ui[index % summary_columns],
                                    label,
                                    value,
                                    detail,
                                );
                                columns_ui[index % summary_columns].add_space(6.0);
                            }
                        });
                    });
            });
    }
}

fn work_panel_view_card(ui: &mut egui::Ui, tab: RightPanelTab) -> egui::Response {
    let description = match tab {
        RightPanelTab::Home => "Retrouver les vues et l’activité récente",
        RightPanelTab::Agents => "Échanger avec les agents locaux",
        RightPanelTab::Browser => "Ouvrir le navigateur intégré",
        RightPanelTab::Terminal => "Accéder aux sessions PowerShell",
        RightPanelTab::Journal => "Suivre le journal de /tools",
        RightPanelTab::Ports => "Repérer les ports locaux actifs",
        RightPanelTab::Output => "Consulter les sorties d’exécution",
        RightPanelTab::ArtifactPreview => "Reprendre l’aperçu vidéo",
        RightPanelTab::MediaViewer => "Revenir à l’image ou la vidéo",
    };
    let frame = egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(11, 9))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tab.label()).strong().size(13.0));
                    ui.label(
                        egui::RichText::new(description)
                            .size(10.5)
                            .color(ui.visuals().weak_text_color()),
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("›")
                            .size(18.0)
                            .color(crate::ui_theme::accent(ui)),
                    );
                });
            });
        });
    let response = ui.interact(
        frame.response.rect,
        ui.make_persistent_id(("work-panel-view-card", tab)),
        egui::Sense::click(),
    );
    if response.hovered() {
        ui.painter().rect_stroke(
            frame.response.rect,
            egui::CornerRadius::same(8),
            egui::Stroke::new(1.0, crate::ui_theme::accent(ui)),
            egui::StrokeKind::Inside,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("Ouvrir la vue {}", tab.label()))
}

fn work_panel_summary_card(ui: &mut egui::Ui, label: &str, value: &str, detail: &str) {
    egui::Frame::new()
        .fill(ui.visuals().window_fill())
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.label(egui::RichText::new(label).size(9.5).strong());
                ui.label(egui::RichText::new(value).size(14.0).strong());
                ui.label(
                    egui::RichText::new(detail)
                        .size(10.0)
                        .color(ui.visuals().weak_text_color()),
                );
            });
        });
}

fn openable_work_panel_views(
    artifact_video_available: bool,
    media_viewer_open: bool,
) -> Vec<RightPanelTab> {
    let mut views = vec![
        RightPanelTab::Agents,
        RightPanelTab::Browser,
        RightPanelTab::Terminal,
        RightPanelTab::Journal,
        RightPanelTab::Ports,
        RightPanelTab::Output,
    ];
    if artifact_video_available {
        views.push(RightPanelTab::ArtifactPreview);
    }
    if media_viewer_open {
        views.push(RightPanelTab::MediaViewer);
    }
    views
}

#[cfg(test)]
mod tests {
    use super::{RightPanelTab, openable_work_panel_views};

    #[test]
    fn plus_menu_keeps_standard_views_available_and_gates_conditional_views() {
        assert_eq!(
            openable_work_panel_views(false, false),
            [
                RightPanelTab::Agents,
                RightPanelTab::Browser,
                RightPanelTab::Terminal,
                RightPanelTab::Journal,
                RightPanelTab::Ports,
                RightPanelTab::Output,
            ]
        );
        assert_eq!(
            openable_work_panel_views(true, true),
            [
                RightPanelTab::Agents,
                RightPanelTab::Browser,
                RightPanelTab::Terminal,
                RightPanelTab::Journal,
                RightPanelTab::Ports,
                RightPanelTab::Output,
                RightPanelTab::ArtifactPreview,
                RightPanelTab::MediaViewer,
            ]
        );
    }
}
