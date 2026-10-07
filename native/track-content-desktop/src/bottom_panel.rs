use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use eframe::egui;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum PanelTab {
    #[default]
    Terminal,
    Journal,
    Ports,
    Output,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ListeningPort {
    protocol: String,
    address: String,
    port: u16,
    pid: u32,
}

#[derive(Default)]
struct PortMonitor {
    entries: Vec<ListeningPort>,
    error: Option<String>,
    pending: Option<Receiver<Result<Vec<ListeningPort>, String>>>,
    loading: bool,
}

impl PortMonitor {
    fn refresh(&mut self) {
        if self.loading {
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        self.loading = true;
        std::thread::spawn(move || {
            let _ = sender.send(read_listening_ports());
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(result) = self.pending.as_ref().map(Receiver::try_recv) else {
            return;
        };
        match result {
            Ok(Ok(entries)) => {
                self.entries = entries;
                self.error = None;
                self.loading = false;
                self.pending = None;
            }
            Ok(Err(error)) => {
                self.error = Some(error);
                self.loading = false;
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.error = Some("La lecture des ports s’est interrompue.".to_owned());
                self.loading = false;
                self.pending = None;
            }
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(120));
            }
        }
    }

    fn show(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        self.poll(ctx);
        ui.horizontal(|ui| {
            ui.strong("Ports locaux actifs");
            if ui
                .add_enabled(!self.loading, egui::Button::new("Actualiser"))
                .clicked()
            {
                self.refresh();
            }
            if ui
                .add_enabled(
                    !self.entries.is_empty(),
                    egui::Button::new("Copier la liste"),
                )
                .clicked()
            {
                let text = self
                    .entries
                    .iter()
                    .map(|entry| {
                        format!(
                            "{} {}:{} · PID {}",
                            entry.protocol, entry.address, entry.port, entry.pid
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                ui.ctx().copy_text(text);
            }
            if self.loading {
                ui.spinner();
                ui.weak("Lecture des ports TCP et UDP…");
            } else {
                ui.weak(format!("{} port(s)", self.entries.len()));
            }
        });
        if self.entries.is_empty() && !self.loading && self.pending.is_none() {
            if let Some(error) = &self.error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            } else {
                ui.weak(
                    "Aucun port actif trouvé. Actualise la liste pour contrôler l’état courant.",
                );
            }
            return;
        }
        egui::ScrollArea::vertical()
            .id_salt("bottom-panel-listening-ports")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("bottom-panel-listening-ports-grid")
                    .striped(true)
                    .show(ui, |ui| {
                        ui.strong("Protocole");
                        ui.strong("Adresse locale");
                        ui.strong("Port");
                        ui.strong("PID");
                        ui.end_row();
                        for entry in &self.entries {
                            ui.monospace(&entry.protocol);
                            ui.monospace(&entry.address);
                            ui.monospace(entry.port.to_string());
                            ui.monospace(entry.pid.to_string());
                            ui.end_row();
                        }
                    });
            });
        if let Some(error) = &self.error {
            ui.colored_label(crate::ui_theme::error(ui), error);
        }
    }
}

fn read_listening_ports() -> Result<Vec<ListeningPort>, String> {
    let system_root = std::env::var_os("SystemRoot")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| "La variable Windows SystemRoot est absente.".to_owned())?;
    let executable = system_root.join("System32").join("netstat.exe");
    if !executable.is_file() {
        return Err(format!(
            "L’outil système netstat.exe est absent : {}",
            executable.display()
        ));
    }
    let output = Command::new(executable)
        .args(["-ano"])
        .output()
        .map_err(|error| format!("Impossible de lire les ports Windows : {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "netstat a échoué avec le code {}.",
            output
                .status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "inconnu".to_owned())
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut entries = text
        .lines()
        .filter_map(parse_netstat_line)
        .collect::<Vec<_>>();
    entries.sort_by(|left, right| {
        (&left.protocol, left.port, &left.address, left.pid).cmp(&(
            &right.protocol,
            right.port,
            &right.address,
            right.pid,
        ))
    });
    entries.dedup();
    Ok(entries)
}

fn parse_netstat_line(line: &str) -> Option<ListeningPort> {
    let fields = line.split_whitespace().collect::<Vec<_>>();
    let protocol = *fields.first()?;
    if !protocol.eq_ignore_ascii_case("TCP") && !protocol.eq_ignore_ascii_case("UDP") {
        return None;
    }
    let local = *fields.get(1)?;
    let (address, port) = local.rsplit_once(':')?;
    let port = port.parse::<u16>().ok()?;
    let pid = if protocol.eq_ignore_ascii_case("TCP") {
        if !fields.get(3)?.eq_ignore_ascii_case("LISTENING") {
            return None;
        }
        *fields.get(4)?
    } else {
        *fields.get(3)?
    }
    .parse::<u32>()
    .ok()?;
    Some(ListeningPort {
        protocol: protocol.to_ascii_uppercase(),
        address: address
            .trim_matches(|character| character == '[' || character == ']')
            .to_owned(),
        port,
        pid,
    })
}

pub struct Workspace {
    open: bool,
    selected: PanelTab,
    terminal: crate::terminal::Workspace,
    ports: PortMonitor,
    ports_loaded: bool,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            open: false,
            selected: PanelTab::Terminal,
            terminal: crate::terminal::Workspace::default(),
            ports: PortMonitor::default(),
            ports_loaded: false,
        }
    }
}

impl Workspace {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn toggle(&mut self) {
        self.set_open(!self.open);
    }

    pub fn set_open(&mut self, open: bool) {
        self.open = open;
        if self.selected == PanelTab::Terminal {
            self.terminal.set_visible(open);
        } else {
            self.terminal.set_visible(false);
        }
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn open_journal(&mut self) {
        self.selected = PanelTab::Journal;
        self.set_open(true);
    }

    #[cfg(feature = "gui-diagnostics")]
    pub fn open_terminal(&mut self) {
        self.selected = PanelTab::Terminal;
        self.set_open(true);
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        self.terminal.poll(ctx);
        self.ports.poll(ctx);
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        tools: &mut crate::tools_web_workspace::Workspace,
        selected_script_run: Option<&Value>,
        show_tools_status: bool,
    ) -> bool {
        if !self.open {
            return false;
        }
        let mut requested_tab = None;
        let mut close_panel = false;
        let mut open_history = false;
        let panel_fill = ui.visuals().panel_fill;
        let text_color = ui.visuals().text_color();
        let muted_color = ui.visuals().weak_text_color();
        let divider_color = ui.visuals().widgets.noninteractive.bg_stroke.color;
        egui::Frame::new()
            .fill(panel_fill)
            .stroke(egui::Stroke::new(1.0, divider_color))
            .inner_margin(egui::Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (tab, label) in [
                        (PanelTab::Terminal, "Terminal"),
                        (PanelTab::Journal, "Journal"),
                        (PanelTab::Ports, "Ports"),
                        (PanelTab::Output, "Sortie"),
                    ] {
                        let selected = self.selected == tab;
                        let response = ui.add(
                            egui::Button::new(
                                egui::RichText::new(label).strong().color(if selected {
                                    text_color
                                } else {
                                    muted_color
                                }),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE)
                            .corner_radius(egui::CornerRadius::same(0)),
                        );
                        response.clone().on_hover_text(match tab {
                            PanelTab::Terminal => {
                                "Terminal indépendant des sessions du panneau droit."
                            }
                            PanelTab::Journal => "Journal de démarrage et de vérification /tools.",
                            PanelTab::Ports => {
                                "Ports TCP/UDP actuellement actifs sur cet ordinateur."
                            }
                            PanelTab::Output => {
                                "Sorties et journaux de l’exécution de script sélectionnée."
                            }
                        });
                        if selected {
                            let underline = egui::Rect::from_min_max(
                                egui::pos2(
                                    response.rect.left() + 8.0,
                                    response.rect.bottom() - 2.0,
                                ),
                                egui::pos2(response.rect.right() - 8.0, response.rect.bottom()),
                            );
                            ui.painter().rect_filled(
                                underline,
                                egui::CornerRadius::same(1),
                                egui::Color32::from_rgb(37, 99, 235),
                            );
                        }
                        if response.clicked() {
                            requested_tab = Some(tab);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close_panel = crate::shell_icons::icon_button(
                            ui,
                            crate::shell_icons::Icon::Close,
                            false,
                            true,
                            "Masquer le panneau inférieur sans arrêter les terminaux",
                            egui::vec2(28.0, 26.0),
                            None,
                        )
                        .clicked();
                    });
                });
                ui.separator();
                if show_tools_status {
                    tools.show_panel_status_ui(ui);
                }
                match self.selected {
                    PanelTab::Terminal => {
                        if self.open {
                            self.terminal.set_visible(true);
                        }
                        self.terminal.show_in_bottom_panel(ui, ctx);
                    }
                    PanelTab::Journal => tools.show_task_journal_ui(ui),
                    PanelTab::Ports => self.ports.show(ui, ctx),
                    PanelTab::Output => {
                        open_history = show_output(ui, selected_script_run);
                    }
                }
            });
        if let Some(tab) = requested_tab {
            self.selected = tab;
            self.terminal
                .set_visible(tab == PanelTab::Terminal && self.open);
            if tab == PanelTab::Ports && !self.ports_loaded {
                self.ports.refresh();
                self.ports_loaded = true;
            }
        }
        if close_panel {
            self.set_open(false);
        }
        open_history
    }
}

fn show_output(ui: &mut egui::Ui, selected_script_run: Option<&Value>) -> bool {
    let Some(run) = selected_script_run else {
        ui.strong("Sortie d’exécution");
        ui.weak("Aucune exécution de script n’est sélectionnée. Choisis « Détails » dans Opérations et résultats pour afficher ses sorties ici.");
        return ui.button("Ouvrir Opérations et résultats").clicked();
    };
    let script = run
        .get("scriptId")
        .and_then(Value::as_str)
        .unwrap_or("script");
    let status = run
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("état inconnu");
    let run_id = run.get("runId").and_then(Value::as_str).unwrap_or("—");
    ui.horizontal(|ui| {
        ui.strong(format!("{script} · {status}"));
        ui.weak(run_id);
    });
    let error = run.get("error").and_then(Value::as_str).map(str::to_owned);
    let outputs = run.get("outputs").cloned();
    let logs = run.get("logs").and_then(Value::as_array).cloned();
    egui::ScrollArea::vertical()
        .id_salt("bottom-panel-script-output-content")
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(error) = error {
                ui.colored_label(crate::ui_theme::error(ui), error);
            }
            if let Some(outputs) = outputs {
                let text =
                    serde_json::to_string_pretty(&outputs).unwrap_or_else(|_| outputs.to_string());
                ui.horizontal(|ui| {
                    ui.label("Sorties déclarées");
                    if ui.button("Copier les sorties").clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                });
                ui.monospace(text);
            } else {
                ui.weak("Aucune sortie déclarée pour cette exécution.");
            }
            if let Some(logs) = logs {
                ui.horizontal(|ui| {
                    ui.label(format!("Journal · {} ligne(s)", logs.len()));
                    if ui.button("Copier les lignes").clicked() {
                        let text = logs
                            .iter()
                            .map(|entry| {
                                format!(
                                    "{} [{}] {}",
                                    entry.get("timestamp").and_then(Value::as_str).unwrap_or(""),
                                    entry.get("stream").and_then(Value::as_str).unwrap_or(""),
                                    entry.get("message").and_then(Value::as_str).unwrap_or("")
                                )
                            })
                            .collect::<Vec<_>>()
                            .join("\n");
                        ui.ctx().copy_text(text);
                    }
                });
                for entry in logs.iter().rev().take(100).rev() {
                    if let Some(message) = entry.get("message").and_then(Value::as_str) {
                        ui.monospace(message);
                    }
                }
            }
        });
    false
}

#[cfg(test)]
mod tests {
    use super::{ListeningPort, parse_netstat_line};

    #[test]
    fn parses_tcp_listeners_and_ipv6_addresses() {
        assert_eq!(
            parse_netstat_line("TCP    [::]:443    [::]:0    LISTENING    1234"),
            Some(ListeningPort {
                protocol: "TCP".to_owned(),
                address: "::".to_owned(),
                port: 443,
                pid: 1234,
            })
        );
    }

    #[test]
    fn parses_udp_bound_ports() {
        assert_eq!(
            parse_netstat_line("UDP    0.0.0.0:5353    *:*    5678"),
            Some(ListeningPort {
                protocol: "UDP".to_owned(),
                address: "0.0.0.0".to_owned(),
                port: 5353,
                pid: 5678,
            })
        );
    }

    #[test]
    fn ignores_non_listening_tcp_connections() {
        assert_eq!(
            parse_netstat_line("TCP    127.0.0.1:6000    127.0.0.1:3000    ESTABLISHED    1234"),
            None
        );
    }
}
