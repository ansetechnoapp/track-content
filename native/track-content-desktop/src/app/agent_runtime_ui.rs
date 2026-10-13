//! Conversation UI in the existing shared work panel.
use super::{TrackContentApp, egui};
impl TrackContentApp {
    pub(super) fn agent_conversation_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Frame::new()
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| self.agent_conversation_contents(ui, ctx));
    }

    fn agent_conversation_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.heading("Conversation avec les agents");
        ui.weak("Les agents locaux peuvent lire cette fenêtre et vous répondre.");
        if self.workspaces.panel.agents.session.is_some() {
            ui.colored_label(
                crate::ui_theme::success(ui),
                "Fenêtre accessible aux agents",
            );
        } else {
            ui.weak("Le canal agents se prépare…");
        }
        if let Some(error) = &self.workspaces.panel.agents.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
        let messages = self.workspaces.panel.agents.messages.clone();
        let history_height = (ui.available_height() - 145.0).max(20.0);
        let mut open_url = None;
        egui::ScrollArea::vertical().id_salt("agent-conversation-history").max_height(history_height).auto_shrink([false,false]).stick_to_bottom(true).show(ui,|ui| {
            if messages.is_empty(){ui.weak("Décrivez une tâche à un agent en écoute. Ses retours et résultats apparaîtront ici.");}
            for message in &messages {
                let payload=&message["payload"];
                let user=message["kind"]=="user.message";
                let author=if user && payload["origin"]!="agent_input" {"Vous"}else{payload["agent_id"].as_str().unwrap_or("Agent local")};
                let text=payload["text"].as_str().unwrap_or_default();
                egui::Frame::new().fill(ui.visuals().faint_bg_color).stroke(ui.visuals().widgets.noninteractive.bg_stroke).corner_radius(6).inner_margin(10).show(ui,|ui| {
                    ui.set_min_width(ui.available_width());
                    ui.horizontal_wrapped(|ui| {
                        ui.strong(author);
                        if let Some(project)=payload["project_id"].as_str(){ui.small(project);}
                        if ui.small_button("Copier").clicked(){ctx.copy_text(text.to_owned());}
                    });
                    ui.add(egui::Label::new(text).wrap().selectable(true));
                    if let Some(links)=payload["links"].as_array() {
                        for link in links {
                            if let (Some(label),Some(url))=(link["label"].as_str(),link["url"].as_str()) {
                                if ui.link(label).on_hover_text(url).clicked(){open_url=Some(url.to_owned());}
                            }
                        }
                    }
                });ui.add_space(6.0);
            }
        });
        ui.separator();
        ui.label("Votre demande");
        let response = ui.add(
            egui::TextEdit::multiline(&mut self.workspaces.panel.agents.draft)
                .desired_rows(2)
                .char_limit(32768)
                .desired_width(f32::INFINITY)
                .hint_text("Décrivez ce que vous voulez faire…"),
        );
        self.workspaces.panel.agents.request_rect = Some([
            response.rect.min.x,
            response.rect.min.y,
            response.rect.max.x,
            response.rect.max.y,
        ]);
        let ready = self.workspaces.panel.agents.session.is_some()
            && !self.workspaces.panel.agents.draft.trim().is_empty();
        let mut send = false;
        ui.horizontal_wrapped(|ui| {
            let response = ui.add_enabled(ready, egui::Button::new("Envoyer"));
            self.workspaces.panel.agents.send_rect = Some([
                response.rect.min.x,
                response.rect.min.y,
                response.rect.max.x,
                response.rect.max.y,
            ]);
            send = response.clicked();
            ui.small("Un agent en écoute reçoit votre demande.");
        });
        if send {
            self.workspaces.panel.agents.error = self.send_agent_user_message().err();
        }
        if let Some(url) = open_url {
            self.workspaces.panel.agents.error = self.agent_browser_navigate(&url, ctx).err();
        }
    }
}
