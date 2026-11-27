use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use eframe::egui;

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
    let mut command = crate::system_command::background_command(executable);
    let output = command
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

pub struct UtilityViews {
    ports: PortMonitor,
    ports_loaded: bool,
}

/// Read-only port snapshot for the agent status contract.
pub(crate) struct AgentPortsSnapshot {
    pub loading: bool,
    pub error: Option<String>,
    pub entries: Vec<AgentPortEntry>,
}

pub(crate) struct AgentPortEntry {
    pub protocol: String,
    pub address: String,
    pub port: u16,
    pub pid: u32,
}

impl Default for UtilityViews {
    fn default() -> Self {
        Self {
            ports: PortMonitor::default(),
            ports_loaded: false,
        }
    }
}

impl UtilityViews {
    /// Copies the last completed port scan; it does not launch a refresh.
    pub(crate) fn agent_ports_snapshot(&self) -> AgentPortsSnapshot {
        AgentPortsSnapshot {
            loading: self.ports.loading,
            error: self.ports.error.clone(),
            entries: self
                .ports
                .entries
                .iter()
                .map(|entry| AgentPortEntry {
                    protocol: entry.protocol.clone(),
                    address: entry.address.clone(),
                    port: entry.port,
                    pid: entry.pid,
                })
                .collect(),
        }
    }

    pub fn activate(&mut self, tab: crate::work_panel::Tab) {
        if tab == crate::work_panel::Tab::Ports && !self.ports_loaded {
            self.ports.refresh();
            self.ports_loaded = true;
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        self.ports.poll(ctx);
    }

    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        tab: crate::work_panel::Tab,
    ) -> bool {
        match tab {
            crate::work_panel::Tab::Journal => {
                ui.strong("Journal des services");
                ui.weak("Les outils web sont démarrés manuellement hors du logiciel.");
                false
            }
            crate::work_panel::Tab::Ports => {
                self.ports.show(ui, ctx);
                false
            }
            _ => false,
        }
    }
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
