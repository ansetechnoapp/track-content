use super::TrackContentApp;
use super::state::AgentScriptsTab;
use eframe::egui;
use std::time::Duration;

impl TrackContentApp {
    pub(in crate::app) fn agent_scripts_screen(&mut self, ui: &mut egui::Ui) {
        self.ensure_agent_scripts_data();
        ui.ctx().request_repaint_after(Duration::from_secs(3));
        self.poll_agent_scripts_file_picker(ui.ctx());
        if (self.agent_scripts.plan.is_some()
            || self.agent_scripts.plan_pending
            || self.agent_scripts.approval_pending)
            && self.agent_scripts.plan_project_id != self.shell.project_id
        {
            self.agent_scripts.clear_plan();
            self.agent_scripts.notice = Some(
                "Le projet actif a changé; le précontrôle et toute approbation précédente ont été invalidés."
                    .to_owned(),
            );
        }

        let visible_content_left = ui.max_rect().left().max(ui.clip_rect().left());
        let visible_content_width = (ui.clip_rect().right() - visible_content_left).max(0.0);
        let sidebar_overlap = if self.shell.project_panel_open {
            crate::layout::PROJECT_SIDEBAR_WIDTH
        } else {
            0.0
        };
        let available_width =
            (ui.available_width().min(visible_content_width) - sidebar_overlap).max(0.0);
        let compact = available_width < 1100.0;
        egui::ScrollArea::vertical()
            .id_salt("agent-scripts-cockpit-page")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(available_width);
                ui.set_max_width(available_width);
                ui.add_space(if compact { 4.0 } else { 12.0 });
                self.header(ui, compact);
                ui.add_space(if compact { 4.0 } else { 10.0 });
                self.summary_cards(ui, available_width);
                ui.add_space(if compact { 4.0 } else { 8.0 });
                self.runtime_and_scheduler(ui, compact);
                ui.add_space(if compact { 4.0 } else { 10.0 });
                if compact {
                    self.compact_workspace(ui);
                } else {
                    self.large_workspace(ui, available_width);
                }
                ui.add_space(if compact { 6.0 } else { 12.0 });
            });
    }

    fn large_workspace(&mut self, ui: &mut egui::Ui, available_width: f32) {
        let explorer_width = (available_width * 0.29).clamp(350.0, 440.0);
        let gap = 12.0;
        let body_height = ui.available_height().max(440.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(explorer_width, body_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| self.catalog_panel(ui),
            );
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                egui::vec2(
                    (available_width - explorer_width - gap).max(360.0),
                    body_height,
                ),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (tab, label) in [
                            (AgentScriptsTab::Inspecteur, "Configuration & Plan"),
                            (AgentScriptsTab::Actifs, "Exécutions actives"),
                            (AgentScriptsTab::Console, "Console Live"),
                            (AgentScriptsTab::Historique, "Historique"),
                        ] {
                            if ui
                                .selectable_label(self.agent_scripts.tab == tab, label)
                                .clicked()
                            {
                                self.agent_scripts.tab = tab;
                            }
                        }
                    });
                    ui.add_space(6.0);
                    match self.agent_scripts.tab {
                        AgentScriptsTab::Actifs => self.history_panel(ui, false, true),
                        AgentScriptsTab::Historique => self.history_panel(ui, false, false),
                        AgentScriptsTab::Console => self.console_panel(ui),
                        _ => self.inspector_panel(ui, false),
                    }
                },
            );
        });
    }

    fn compact_workspace(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (AgentScriptsTab::Catalogue, "Catalogue"),
                (AgentScriptsTab::Actifs, "Actifs"),
                (AgentScriptsTab::Inspecteur, "Inspecteur & lancement"),
                (AgentScriptsTab::Console, "Console Live"),
                (AgentScriptsTab::Historique, "Historique"),
            ] {
                if ui
                    .selectable_label(self.agent_scripts.tab == tab, label)
                    .clicked()
                {
                    self.agent_scripts.tab = tab;
                }
            }
        });
        ui.add_space(6.0);
        match self.agent_scripts.tab {
            AgentScriptsTab::Catalogue => self.catalog_panel(ui),
            AgentScriptsTab::Actifs => self.history_panel(ui, true, true),
            AgentScriptsTab::Console => self.console_panel(ui),
            AgentScriptsTab::Historique => self.history_panel(ui, true, false),
            AgentScriptsTab::Inspecteur => self.inspector_panel(ui, true),
        }
    }
}
