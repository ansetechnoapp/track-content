use eframe::egui;
use portable_pty::{Child, CommandBuilder, MasterPty, NativePtySystem, PtySize, PtySystem};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

const INITIAL_ROWS: u16 = 24;
const INITIAL_COLUMNS: u16 = 80;
const WORK_PANEL_TERMINAL_MIN_WIDE_WIDTH: f32 = 560.0;
const WORK_PANEL_TERMINAL_SEPARATOR_WIDTH: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq)]
struct WorkPanelTerminalLayout {
    sidebar_width: f32,
    main_width: f32,
    separator_width: f32,
    column_height: f32,
}

#[cfg(all(windows, feature = "gui-diagnostics"))]
#[derive(Clone, Copy, Debug, Default, serde::Serialize)]
pub(crate) struct WorkPanelTerminalDiagnostics {
    available_size: [f32; 2],
    item_spacing: [f32; 2],
    requested_sidebar_size: [f32; 2],
    requested_main_size: [f32; 2],
    requested_separator_width: f32,
    row_response_size: [f32; 2],
    sidebar_response_size: [f32; 2],
    sidebar_content_min_size: [f32; 2],
    main_response_size: [f32; 2],
    main_content_min_size: [f32; 2],
    outer_content_min_size: [f32; 2],
}

fn work_panel_terminal_layout(
    available: egui::Vec2,
    item_spacing: egui::Vec2,
) -> WorkPanelTerminalLayout {
    let sidebar_width = (available.x * 0.2).clamp(180.0, 240.0);
    // Reserve the measured egui horizontal-row spacing as well as the divider.
    let main_width =
        (available.x - sidebar_width - WORK_PANEL_TERMINAL_SEPARATOR_WIDTH - 3.0 * item_spacing.x)
            .max(180.0);

    WorkPanelTerminalLayout {
        sidebar_width,
        main_width,
        separator_width: WORK_PANEL_TERMINAL_SEPARATOR_WIDTH,
        column_height: (available.y - item_spacing.y).max(0.0),
    }
}

fn toolbar_icon_button(
    ui: &mut egui::Ui,
    icon: crate::shell_icons::Icon,
    accessibility_label: &str,
    tooltip: &str,
    icon_color: egui::Color32,
) -> egui::Response {
    let response = ui.add(egui::Button::new("").min_size(egui::vec2(28.0, 26.0)));
    crate::shell_icons::paint(ui.painter(), response.rect.shrink(6.0), icon, icon_color);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, accessibility_label)
    });
    response.on_hover_text(tooltip)
}
const SCROLLBACK_LINES: usize = 8_000;
const MAX_OUTPUT_CHUNKS_PER_FRAME: usize = 24;
const MAX_PASTE_BYTES: usize = 1_000_000;
const DEFAULT_FOREGROUND: egui::Color32 = egui::Color32::from_rgb(226, 232, 240);
const DEFAULT_BACKGROUND: egui::Color32 = egui::Color32::from_rgb(2, 6, 23);

enum Input {
    Write(Vec<u8>),
    Resize { rows: u16, columns: u16 },
    Stop,
}

enum Output {
    Bytes(Vec<u8>),
    Exited(u32),
    Failure(String),
}

struct KillOnDrop(Box<dyn Child + Send + Sync>);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if !matches!(self.0.try_wait(), Ok(Some(_))) {
            kill_child_tree(self.0.as_mut());
            let _ = self.0.wait();
        }
    }
}

fn kill_child_tree(child: &mut dyn Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let tree_terminated = child.process_id().is_some_and(|pid| {
            Command::new("taskkill.exe")
                .args(["/PID", &pid.to_string(), "/T", "/F"])
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success())
        });
        if !tree_terminated {
            let _ = child.kill();
        }
    }
    #[cfg(not(windows))]
    {
        let _ = child.kill();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CellStyle {
    foreground: egui::Color32,
    background: egui::Color32,
    underline: bool,
}

#[derive(Default)]
struct TerminalCallbacks {
    input_tx: Option<Sender<Input>>,
}

impl vt100::Callbacks for TerminalCallbacks {
    fn unhandled_csi(
        &mut self,
        screen: &mut vt100::Screen,
        intermediate: Option<u8>,
        _second_intermediate: Option<u8>,
        parameters: &[&[u16]],
        final_byte: char,
    ) {
        let parameter = parameters
            .first()
            .and_then(|values| values.first())
            .copied();
        let response = match (intermediate, final_byte, parameter) {
            (None, 'n', Some(5)) => Some("\u{1b}[0n".to_owned()),
            (None, 'n', Some(6)) => {
                let (row, column) = screen.cursor_position();
                Some(format!("\u{1b}[{};{}R", row + 1, column + 1))
            }
            (Some(b'?'), 'n', Some(6)) => {
                let (row, column) = screen.cursor_position();
                Some(format!("\u{1b}[?{};{}R", row + 1, column + 1))
            }
            (None, 'c', None | Some(0)) => Some("\u{1b}[?1;2c".to_owned()),
            (Some(b'>'), 'c', None | Some(0)) => Some("\u{1b}[>0;0;0c".to_owned()),
            (None, 't', Some(18)) => {
                let (rows, columns) = screen.size();
                Some(format!("\u{1b}[8;{rows};{columns}t"))
            }
            _ => None,
        };
        if let (Some(sender), Some(response)) = (&self.input_tx, response) {
            let _ = sender.send(Input::Write(response.into_bytes()));
        }
    }
}

fn new_terminal(
    rows: u16,
    columns: u16,
    input_tx: Option<Sender<Input>>,
) -> vt100::Parser<TerminalCallbacks> {
    vt100::Parser::new_with_callbacks(
        rows,
        columns,
        SCROLLBACK_LINES,
        TerminalCallbacks { input_tx },
    )
}

struct Session {
    focused: bool,
    terminal: vt100::Parser<TerminalCallbacks>,
    rows: u16,
    columns: u16,
    command_tx: Option<Sender<Input>>,
    output_rx: Option<Receiver<Output>>,
    running: bool,
    stopping: bool,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            focused: false,
            terminal: new_terminal(INITIAL_ROWS, INITIAL_COLUMNS, None),
            rows: INITIAL_ROWS,
            columns: INITIAL_COLUMNS,
            command_tx: None,
            output_rx: None,
            running: false,
            stopping: false,
        }
    }
}

impl Session {
    pub fn poll(&mut self, ctx: &egui::Context) {
        let Some(receiver) = self.output_rx.take() else {
            return;
        };
        let mut disconnected = false;
        let mut processed = 0;
        loop {
            if processed >= MAX_OUTPUT_CHUNKS_PER_FRAME {
                ctx.request_repaint();
                break;
            }
            match receiver.try_recv() {
                Ok(Output::Bytes(bytes)) => {
                    self.terminal.process(&bytes);
                    processed += 1;
                }
                Ok(Output::Exited(code)) => {
                    self.running = false;
                    self.stopping = false;
                    self.command_tx = None;
                    self.terminal
                        .process(format!("\r\n[Session terminée — code {code}]\r\n").as_bytes());
                    processed += 1;
                }
                Ok(Output::Failure(error)) => {
                    self.terminal
                        .process(format!("\r\n[Terminal : {error}]\r\n").as_bytes());
                    processed += 1;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.running = false;
                    self.stopping = false;
                    self.command_tx = None;
                    disconnected = true;
                    break;
                }
            }
        }
        if !disconnected {
            self.output_rx = Some(receiver);
        }
    }

    fn start_if_needed(&mut self, ctx: &egui::Context) {
        self.poll(ctx);
        if self.running || self.stopping {
            return;
        }
        match start_shell(ctx.clone(), self.rows, self.columns) {
            Ok((command_tx, output_rx)) => {
                self.terminal = new_terminal(self.rows, self.columns, Some(command_tx.clone()));
                self.command_tx = Some(command_tx);
                self.output_rx = Some(output_rx);
                self.running = true;
                self.stopping = false;
            }
            Err(error) => {
                self.running = false;
                self.terminal.process(
                    format!("\r\n[Impossible de démarrer le terminal : {error}]\r\n").as_bytes(),
                );
            }
        }
    }

    fn show_contents(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        hide_panel: &mut bool,
        show_hide_button: bool,
        panel_expanded: Option<bool>,
        theme_aware_header: bool,
    ) -> bool {
        let mut toggle_panel_focus = false;
        ui.add_space(5.0);
        ui.horizontal(|ui| {
            let (title_color, status_color) = if theme_aware_header {
                (ui.visuals().text_color(), ui.visuals().weak_text_color())
            } else {
                (
                    egui::Color32::from_rgb(226, 232, 240),
                    egui::Color32::from_rgb(148, 163, 184),
                )
            };
            ui.label(egui::RichText::new("TERMINAL").strong().color(title_color));
            let status = if self.stopping {
                "PowerShell · arrêt en cours…"
            } else if self.running {
                "PowerShell · ConPTY actif"
            } else {
                "PowerShell · session arrêtée"
            };
            ui.label(egui::RichText::new(status).small().color(status_color));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if show_hide_button
                    && toolbar_icon_button(
                        ui,
                        crate::shell_icons::Icon::Hide,
                        "Masquer le panneau",
                        "Masquer le panneau sans arrêter la session",
                        title_color,
                    )
                    .clicked()
                {
                    *hide_panel = true;
                    self.focused = false;
                }
                if self.running
                    && !self.stopping
                    && toolbar_icon_button(
                        ui,
                        crate::shell_icons::Icon::Stop,
                        "Arrêter la session PowerShell",
                        "Arrêter la session PowerShell",
                        title_color,
                    )
                    .clicked()
                {
                    self.stop();
                }
                if !self.running
                    && !self.stopping
                    && toolbar_icon_button(
                        ui,
                        crate::shell_icons::Icon::Play,
                        "Démarrer ou redémarrer la session PowerShell",
                        "Démarrer ou redémarrer la session PowerShell",
                        title_color,
                    )
                    .clicked()
                {
                    self.start_if_needed(ctx);
                }
                if let Some(panel_expanded) = panel_expanded {
                    let (icon, label, tooltip) = if panel_expanded {
                        (
                            crate::shell_icons::Icon::RestorePanel,
                            "Restaurer les dimensions normales du panneau",
                            "Restaurer les dimensions normales du panneau.",
                        )
                    } else {
                        (
                            crate::shell_icons::Icon::FocusPanel,
                            "Agrandir le panneau sur la zone de travail",
                            "Agrandir le panneau sur la zone de travail.",
                        )
                    };
                    if toolbar_icon_button(ui, icon, label, tooltip, title_color).clicked() {
                        toggle_panel_focus = true;
                    }
                }
                if toolbar_icon_button(
                    ui,
                    crate::shell_icons::Icon::Clear,
                    "Effacer le terminal",
                    "Effacer le terminal",
                    title_color,
                )
                .clicked()
                {
                    self.terminal = new_terminal(self.rows, self.columns, self.command_tx.clone());
                }
            });
        });
        ui.add_space(5.0);
        ui.separator();
        egui::Frame::new()
            .fill(DEFAULT_BACKGROUND)
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                let font = egui::FontId::monospace(13.0);
                let (cell_width, line_height) = ui.fonts_mut(|fonts| {
                    (
                        fonts.glyph_width(&font, 'M').max(1.0),
                        fonts.row_height(&font).max(1.0),
                    )
                });
                let available = ui.available_size().max(egui::Vec2::ZERO);
                let (rect, response) = ui.allocate_exact_size(available, egui::Sense::click());
                self.resize_to(rect, cell_width, line_height);
                self.forward_input(ui, &response, line_height);
                self.paint_terminal(ui.painter(), rect, &font, cell_width, line_height);
            });
        if self.running {
            ctx.request_repaint_after(Duration::from_millis(33));
        }
        toggle_panel_focus
    }

    fn resize_to(&mut self, rect: egui::Rect, cell_width: f32, line_height: f32) {
        let columns = ((rect.width() / cell_width).floor() as u16).clamp(20, 400);
        let rows = ((rect.height() / line_height).floor() as u16).clamp(5, 160);
        if rows == self.rows && columns == self.columns {
            return;
        }
        self.rows = rows;
        self.columns = columns;
        self.terminal.screen_mut().set_size(rows, columns);
        if let Some(sender) = &self.command_tx {
            let _ = sender.send(Input::Resize { rows, columns });
        }
    }

    fn forward_input(&mut self, ui: &egui::Ui, response: &egui::Response, line_height: f32) {
        if response.clicked() {
            response.request_focus();
        }
        self.focused = response.has_focus() || response.clicked();

        if response.hovered() {
            let scroll_delta = ui.input(|input| input.raw_scroll_delta.y);
            if scroll_delta.abs() > 0.0 && !self.terminal.screen().alternate_screen() {
                let current = self.terminal.screen().scrollback();
                let lines = ((scroll_delta.abs() / line_height).round() as usize)
                    .saturating_mul(3)
                    .max(1);
                let next = if scroll_delta > 0.0 {
                    current.saturating_add(lines)
                } else {
                    current.saturating_sub(lines)
                };
                self.terminal.screen_mut().set_scrollback(next);
            }
        }

        if !self.focused || !self.running || self.stopping {
            return;
        }
        let events = ui.input(|input| input.raw.events.clone());
        let application_cursor = self.terminal.screen().application_cursor();
        let bracketed_paste = self.terminal.screen().bracketed_paste();
        let mut bytes = Vec::new();
        for event in events {
            match event {
                egui::Event::Text(text) => bytes.extend_from_slice(text.as_bytes()),
                egui::Event::Paste(text) => {
                    let text = text.replace("\r\n", "\n").replace('\r', "\n");
                    let mut text_end = text.len().min(MAX_PASTE_BYTES);
                    while !text.is_char_boundary(text_end) {
                        text_end -= 1;
                    }
                    let text = &text.as_bytes()[..text_end];
                    if bracketed_paste {
                        bytes.extend_from_slice(b"\x1b[200~");
                    }
                    bytes.extend_from_slice(text);
                    if bracketed_paste {
                        bytes.extend_from_slice(b"\x1b[201~");
                    }
                }
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    if let Some(encoded) = key_to_terminal_bytes(key, modifiers, application_cursor)
                    {
                        bytes.extend_from_slice(&encoded);
                    }
                }
                _ => {}
            }
        }
        if !bytes.is_empty() {
            self.send(bytes);
        }
    }

    fn send(&mut self, bytes: Vec<u8>) {
        let Some(sender) = self.command_tx.as_ref() else {
            return;
        };
        if sender.send(Input::Write(bytes)).is_err() {
            self.running = false;
            self.command_tx = None;
            self.terminal
                .process("\r\n[La session terminal n’accepte plus de données.]\r\n".as_bytes());
        }
    }

    fn paint_terminal(
        &self,
        painter: &egui::Painter,
        rect: egui::Rect,
        font: &egui::FontId,
        cell_width: f32,
        line_height: f32,
    ) {
        painter.rect_filled(rect, 0.0, DEFAULT_BACKGROUND);
        let screen = self.terminal.screen();
        let normal_style = CellStyle {
            foreground: DEFAULT_FOREGROUND,
            background: DEFAULT_BACKGROUND,
            underline: false,
        };

        for row in 0..self.rows {
            let mut start_column = 0;
            let mut run_style = normal_style;
            let mut run_text = String::new();
            for column in 0..self.columns {
                let cell = screen.cell(row, column);
                let style = cell.map(cell_style).unwrap_or(normal_style);
                if column > start_column && style != run_style {
                    paint_run(
                        painter,
                        rect,
                        row,
                        start_column,
                        column,
                        &run_text,
                        run_style,
                        font,
                        cell_width,
                        line_height,
                    );
                    run_text.clear();
                    start_column = column;
                }
                run_style = style;
                if !cell.is_some_and(vt100::Cell::is_wide_continuation) {
                    let contents = cell
                        .map(vt100::Cell::contents)
                        .filter(|contents| !contents.is_empty())
                        .unwrap_or(" ");
                    run_text.push_str(contents);
                }
            }
            if start_column < self.columns {
                paint_run(
                    painter,
                    rect,
                    row,
                    start_column,
                    self.columns,
                    &run_text,
                    run_style,
                    font,
                    cell_width,
                    line_height,
                );
            }
        }

        if screen.scrollback() == 0 && !screen.hide_cursor() {
            let (row, column) = screen.cursor_position();
            if row < self.rows && column < self.columns {
                let cursor = egui::Rect::from_min_size(
                    egui::pos2(
                        rect.left() + column as f32 * cell_width,
                        rect.top() + row as f32 * line_height,
                    ),
                    egui::vec2(cell_width, line_height),
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(cursor.min, egui::vec2(1.5, line_height)),
                    0.0,
                    egui::Color32::from_rgb(134, 239, 172),
                );
            }
        }

        if screen.scrollback() > 0 {
            painter.text(
                rect.right_top() + egui::vec2(-12.0, 4.0),
                egui::Align2::RIGHT_TOP,
                format!("Historique · {} lignes", screen.scrollback()),
                egui::FontId::proportional(11.0),
                egui::Color32::from_rgb(148, 163, 184),
            );
        }
    }

    fn stop(&mut self) {
        if let Some(sender) = self.command_tx.as_ref() {
            if sender.send(Input::Stop).is_ok() {
                self.stopping = true;
            }
        }
    }
}

struct TerminalTab {
    id: u64,
    session: Session,
}

pub struct Workspace {
    open: bool,
    tabs: Vec<TerminalTab>,
    active_id: Option<u64>,
    next_id: u64,
    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub(crate) diagnostic_layout: WorkPanelTerminalDiagnostics,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            open: false,
            tabs: vec![TerminalTab {
                id: 1,
                session: Session::default(),
            }],
            active_id: Some(1),
            next_id: 2,
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            diagnostic_layout: WorkPanelTerminalDiagnostics::default(),
        }
    }
}

impl Workspace {
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn has_focus(&self) -> bool {
        self.active_session().is_some_and(|session| session.focused)
    }

    #[cfg(test)]
    pub(crate) fn has_running_sessions(&self) -> bool {
        self.tabs.iter().any(|tab| tab.session.running)
    }

    #[cfg(test)]
    pub(crate) fn session_ids(&self) -> Vec<u64> {
        self.tabs.iter().map(|tab| tab.id).collect()
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.open = visible;
        if !visible {
            for tab in &mut self.tabs {
                tab.session.focused = false;
            }
        }
    }

    pub fn create_tab(&mut self, ctx: &egui::Context) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.tabs.push(TerminalTab {
            id,
            session: Session::default(),
        });
        self.active_id = Some(id);
        self.set_visible(true);
        self.select_tab(id);
        if let Some(session) = self.active_session_mut() {
            session.start_if_needed(ctx);
        }
        id
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        self.tabs[index].session.stop();
        self.tabs.remove(index);
        if self.active_id == Some(id) {
            self.active_id = self.tabs.last().map(|tab| tab.id);
        }
        self.select_tab(self.active_id.unwrap_or_default());
        if self.tabs.is_empty() {
            self.active_id = None;
            self.set_visible(false);
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        for tab in &mut self.tabs {
            tab.session.poll(ctx);
        }
    }

    pub fn show_in_work_panel(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        panel_expanded: bool,
        show_focus: bool,
    ) -> bool {
        if !self.open {
            for tab in &mut self.tabs {
                tab.session.focused = false;
            }
            if self.tabs.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        "Aucune session terminal ouverte. Utilise + pour démarrer PowerShell.",
                    );
                });
            }
            return false;
        }

        let sessions = self
            .tabs
            .iter()
            .map(|tab| {
                (
                    tab.id,
                    tab.session.running,
                    tab.session.stopping,
                    self.active_id == Some(tab.id),
                )
            })
            .collect::<Vec<_>>();
        let available = ui.available_size();
        let mut selected = None;
        let mut closed = None;
        let mut add_tab = false;
        let mut toggle_panel_focus = false;
        if available.x >= WORK_PANEL_TERMINAL_MIN_WIDE_WIDTH {
            let item_spacing = ui.spacing().item_spacing;
            let layout = work_panel_terminal_layout(available, item_spacing);
            // A horizontal row in a top-down panel adds vertical item spacing
            // after its children. Leave that gap inside the available height
            // so it cannot become a new minimum height for the dock.
            let WorkPanelTerminalLayout {
                sidebar_width,
                main_width,
                separator_width,
                column_height,
            } = layout;
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            let mut sidebar_response_size = egui::Vec2::ZERO;
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            let mut sidebar_content_size = egui::Vec2::ZERO;
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            let mut main_response_size = egui::Vec2::ZERO;
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            let mut main_content_size = egui::Vec2::ZERO;
            let row = ui.horizontal(|ui| {
                ui.add(egui::Separator::default().spacing(separator_width).vertical());
                let sidebar = ui.allocate_ui_with_layout(
                    egui::vec2(sidebar_width, column_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new("SESSIONS")
                                    .small()
                                    .strong()
                                    .color(ui.visuals().weak_text_color()),
                            );
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                add_tab = crate::shell_icons::icon_button(
                                    ui,
                                    crate::shell_icons::Icon::Plus,
                                    false,
                                    true,
                                    "Créer un terminal PowerShell indépendant",
                                    egui::vec2(28.0, 26.0),
                                    None,
                                )
                                .clicked();
                            });
                        });
                        ui.separator();
                        egui::ScrollArea::vertical()
                            .id_salt("work-panel-terminal-session-list")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if sessions.is_empty() {
                                    ui.weak("Aucune session");
                                    return;
                                }
                                for (id, running, stopping, is_active) in &sessions {
                                    ui.horizontal(|ui| {
                                        let close_width = 24.0;
                                        let row_width = (ui.available_width() - close_width - 4.0)
                                            .max(90.0);
                                        let response = ui.add_sized(
                                            [row_width, 42.0],
                                            egui::Button::new("")
                                                .fill(if *is_active {
                                                    ui.visuals().selection.bg_fill
                                                } else {
                                                    egui::Color32::TRANSPARENT
                                                })
                                                .stroke(if *is_active {
                                                    ui.visuals().selection.stroke
                                                } else {
                                                    egui::Stroke::NONE
                                                })
                                                .corner_radius(egui::CornerRadius::same(4)),
                                        );
                                        let (state, state_color) = if *stopping {
                                            ("Arrêt en cours", crate::ui_theme::warning(ui))
                                        } else if *running {
                                            ("En cours", crate::ui_theme::success(ui))
                                        } else {
                                            ("Arrêté", ui.visuals().weak_text_color())
                                        };
                                        let icon_color = if *is_active {
                                            ui.visuals().hyperlink_color
                                        } else {
                                            ui.visuals().text_color()
                                        };
                                        let icon_rect = egui::Rect::from_center_size(
                                            egui::pos2(
                                                response.rect.left() + 27.0,
                                                response.rect.center().y,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        crate::shell_icons::paint(
                                            ui.painter(),
                                            icon_rect,
                                            crate::shell_icons::Icon::Terminal,
                                            icon_color,
                                        );
                                        ui.painter().text(
                                            egui::pos2(
                                                response.rect.left() + 43.0,
                                                response.rect.center().y - 2.0,
                                            ),
                                            egui::Align2::LEFT_BOTTOM,
                                            format!("Terminal {id}"),
                                            egui::FontId::proportional(12.0),
                                            ui.visuals().text_color(),
                                        );
                                        ui.painter().text(
                                            egui::pos2(
                                                response.rect.left() + 43.0,
                                                response.rect.center().y + 2.0,
                                            ),
                                            egui::Align2::LEFT_TOP,
                                            state,
                                            egui::FontId::proportional(10.0),
                                            state_color,
                                        );
                                        if response
                                            .on_hover_text(format!(
                                                "Sélectionner Terminal {id} — session PowerShell indépendante"
                                            ))
                                            .clicked()
                                        {
                                            selected = Some(*id);
                                        }
                                        if crate::shell_icons::icon_button(
                                            ui,
                                            crate::shell_icons::Icon::Close,
                                            false,
                                            true,
                                            &format!("Fermer Terminal {id}"),
                                            egui::vec2(close_width, 26.0),
                                            None,
                                        )
                                        .clicked()
                                        {
                                            closed = Some(*id);
                                        }
                                    });
                                }
                            });
                        #[cfg(all(windows, feature = "gui-diagnostics"))]
                        {
                            sidebar_content_size = ui.min_size();
                        }
                    },
                );
                #[cfg(all(windows, feature = "gui-diagnostics"))]
                {
                    sidebar_response_size = sidebar.response.rect.size();
                }
                if let Some(id) = selected.take() {
                    self.select_tab(id);
                }
                if let Some(id) = closed.take() {
                    self.close_tab(id);
                }
                if std::mem::take(&mut add_tab) {
                    self.create_tab(ctx);
                }
                let main = ui.allocate_ui_with_layout(
                    egui::vec2(main_width, column_height),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        toggle_panel_focus = self.show_active_session(
                            ui,
                            ctx,
                            self.active_id,
                            show_focus.then_some(panel_expanded),
                        );
                        #[cfg(all(windows, feature = "gui-diagnostics"))]
                        {
                            main_content_size = ui.min_size();
                        }
                    },
                );
                #[cfg(all(windows, feature = "gui-diagnostics"))]
                {
                    main_response_size = main.response.rect.size();
                }
            });
            #[cfg(all(windows, feature = "gui-diagnostics"))]
            {
                let outer_min_size = ui.min_size();
                self.diagnostic_layout = WorkPanelTerminalDiagnostics {
                    available_size: [available.x, available.y],
                    item_spacing: [item_spacing.x, item_spacing.y],
                    requested_sidebar_size: [sidebar_width, column_height],
                    requested_main_size: [main_width, column_height],
                    requested_separator_width: separator_width,
                    row_response_size: [row.response.rect.width(), row.response.rect.height()],
                    sidebar_response_size: [sidebar_response_size.x, sidebar_response_size.y],
                    sidebar_content_min_size: [sidebar_content_size.x, sidebar_content_size.y],
                    main_response_size: [main_response_size.x, main_response_size.y],
                    main_content_min_size: [main_content_size.x, main_content_size.y],
                    outer_content_min_size: [outer_min_size.x, outer_min_size.y],
                };
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                for (id, running, stopping, is_active) in &sessions {
                    let state = if *stopping {
                        " · Arrêt"
                    } else if *running {
                        " · Actif"
                    } else {
                        " · Arrêté"
                    };
                    if ui
                        .selectable_label(*is_active, format!("Terminal {id}{state}"))
                        .clicked()
                    {
                        selected = Some(*id);
                    }
                    if ui
                        .small_button("×")
                        .on_hover_text(format!("Fermer Terminal {id}"))
                        .clicked()
                    {
                        closed = Some(*id);
                    }
                }
                add_tab = ui
                    .button("+ Nouveau terminal")
                    .on_hover_text("Créer et démarrer une session PowerShell")
                    .clicked();
            });
            ui.separator();
            if let Some(id) = selected.take() {
                self.select_tab(id);
            }
            if let Some(id) = closed.take() {
                self.close_tab(id);
            }
            if std::mem::take(&mut add_tab) {
                self.create_tab(ctx);
            }
            toggle_panel_focus = self.show_active_session(
                ui,
                ctx,
                self.active_id,
                show_focus.then_some(panel_expanded),
            );
        }
        toggle_panel_focus
    }

    #[cfg(all(windows, feature = "gui-diagnostics"))]
    pub(crate) fn diagnostic_layout_json(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self.diagnostic_layout).map_err(|error| error.to_string())
    }

    fn show_active_session(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        active_id: Option<u64>,
        panel_expanded: Option<bool>,
    ) -> bool {
        let mut unused_hide_panel = false;
        if let Some(tab) = self.tabs.iter_mut().find(|tab| Some(tab.id) == active_id) {
            tab.session
                .show_contents(ui, ctx, &mut unused_hide_panel, false, panel_expanded, true)
        } else {
            ui.centered_and_justified(|ui| {
                ui.label("Aucune session ouverte. Utilise « Nouveau terminal » pour démarrer PowerShell.");
            });
            false
        }
    }

    fn active_session(&self) -> Option<&Session> {
        let active_id = self.active_id?;
        self.tabs
            .iter()
            .find(|tab| tab.id == active_id)
            .map(|tab| &tab.session)
    }

    fn active_session_mut(&mut self) -> Option<&mut Session> {
        let active_id = self.active_id?;
        self.tabs
            .iter_mut()
            .find(|tab| tab.id == active_id)
            .map(|tab| &mut tab.session)
    }

    fn select_tab(&mut self, id: u64) {
        if self.tabs.iter().any(|tab| tab.id == id) {
            self.active_id = Some(id);
        }
        for tab in &mut self.tabs {
            if Some(tab.id) != self.active_id {
                tab.session.focused = false;
            }
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{WorkPanelTerminalLayout, work_panel_terminal_layout};
    use eframe::egui;

    #[test]
    fn wide_terminal_columns_reserve_row_spacing_and_separator() {
        let cases = [
            (egui::vec2(560.0, 360.0), egui::vec2(9.0, 9.0)),
            (egui::vec2(800.0, 600.0), egui::vec2(9.0, 9.0)),
            (egui::vec2(1_280.0, 820.0), egui::vec2(8.0, 11.0)),
        ];

        for (available, item_spacing) in cases {
            let WorkPanelTerminalLayout {
                sidebar_width,
                main_width,
                separator_width,
                column_height,
            } = work_panel_terminal_layout(available, item_spacing);
            let requested_row_width =
                sidebar_width + separator_width + 3.0 * item_spacing.x + main_width;

            assert!(
                requested_row_width <= available.x + 0.01,
                "terminal row requests {requested_row_width} points from {available:?}"
            );
            assert!(
                (column_height + item_spacing.y - available.y).abs() <= 0.01,
                "terminal columns and row spacing exceed the available height: {column_height} + {} vs {}",
                item_spacing.y,
                available.y
            );
        }
    }
}

fn paint_run(
    painter: &egui::Painter,
    terminal_rect: egui::Rect,
    row: u16,
    start_column: u16,
    end_column: u16,
    text: &str,
    style: CellStyle,
    font: &egui::FontId,
    cell_width: f32,
    line_height: f32,
) {
    let left = terminal_rect.left() + start_column as f32 * cell_width;
    let top = terminal_rect.top() + row as f32 * line_height;
    let width = (end_column - start_column) as f32 * cell_width;
    let run_rect = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(width, line_height));
    if style.background != DEFAULT_BACKGROUND {
        painter.rect_filled(run_rect, 0.0, style.background);
    }
    if !text.is_empty() {
        painter.text(
            run_rect.left_top(),
            egui::Align2::LEFT_TOP,
            text,
            font.clone(),
            style.foreground,
        );
    }
    if style.underline {
        let y = run_rect.bottom() - 1.0;
        painter.line_segment(
            [
                egui::pos2(run_rect.left(), y),
                egui::pos2(run_rect.right(), y),
            ],
            egui::Stroke::new(1.0, style.foreground),
        );
    }
}

fn cell_style(cell: &vt100::Cell) -> CellStyle {
    let mut foreground = terminal_color(cell.fgcolor(), DEFAULT_FOREGROUND);
    let mut background = terminal_color(cell.bgcolor(), DEFAULT_BACKGROUND);
    if cell.inverse() {
        std::mem::swap(&mut foreground, &mut background);
    }
    if cell.dim() {
        foreground = mix_color(foreground, background, 0.5);
    } else if cell.bold() {
        foreground = brighten(foreground);
    }
    CellStyle {
        foreground,
        background,
        underline: cell.underline(),
    }
}

fn terminal_color(color: vt100::Color, default: egui::Color32) -> egui::Color32 {
    match color {
        vt100::Color::Default => default,
        vt100::Color::Rgb(red, green, blue) => egui::Color32::from_rgb(red, green, blue),
        vt100::Color::Idx(index) => indexed_color(index),
    }
}

fn indexed_color(index: u8) -> egui::Color32 {
    const BASIC: [[u8; 3]; 16] = [
        [0, 0, 0],
        [205, 49, 49],
        [13, 188, 121],
        [229, 229, 16],
        [36, 114, 200],
        [188, 63, 188],
        [17, 168, 205],
        [229, 229, 229],
        [102, 102, 102],
        [241, 76, 76],
        [35, 209, 139],
        [245, 245, 67],
        [59, 142, 234],
        [214, 112, 214],
        [41, 184, 219],
        [255, 255, 255],
    ];
    if index < 16 {
        let [red, green, blue] = BASIC[index as usize];
        return egui::Color32::from_rgb(red, green, blue);
    }
    if index >= 232 {
        let value = 8 + (index - 232) * 10;
        return egui::Color32::from_gray(value);
    }
    let cube = index - 16;
    let channel = |value: u8| if value == 0 { 0 } else { 55 + value * 40 };
    egui::Color32::from_rgb(
        channel(cube / 36),
        channel((cube / 6) % 6),
        channel(cube % 6),
    )
}

fn mix_color(first: egui::Color32, second: egui::Color32, amount: f32) -> egui::Color32 {
    let blend =
        |a: u8, b: u8| (f32::from(a) * (1.0 - amount) + f32::from(b) * amount).round() as u8;
    egui::Color32::from_rgb(
        blend(first.r(), second.r()),
        blend(first.g(), second.g()),
        blend(first.b(), second.b()),
    )
}

fn brighten(color: egui::Color32) -> egui::Color32 {
    let bright = |value: u8| value.saturating_add(24);
    egui::Color32::from_rgb(bright(color.r()), bright(color.g()), bright(color.b()))
}

fn key_to_terminal_bytes(
    key: egui::Key,
    modifiers: egui::Modifiers,
    application_cursor: bool,
) -> Option<Vec<u8>> {
    if modifiers.ctrl {
        if key == egui::Key::V {
            return None;
        }
        return control_character(key).map(|byte| vec![byte]);
    }

    let sequence: &[u8] = match key {
        egui::Key::Enter => b"\r",
        egui::Key::Tab => b"\t",
        egui::Key::Backspace => b"\x7f",
        egui::Key::Escape => b"\x1b",
        egui::Key::ArrowUp if application_cursor => b"\x1bOA",
        egui::Key::ArrowDown if application_cursor => b"\x1bOB",
        egui::Key::ArrowRight if application_cursor => b"\x1bOC",
        egui::Key::ArrowLeft if application_cursor => b"\x1bOD",
        egui::Key::ArrowUp => b"\x1b[A",
        egui::Key::ArrowDown => b"\x1b[B",
        egui::Key::ArrowRight => b"\x1b[C",
        egui::Key::ArrowLeft => b"\x1b[D",
        egui::Key::Home => b"\x1b[H",
        egui::Key::End => b"\x1b[F",
        egui::Key::Insert => b"\x1b[2~",
        egui::Key::Delete => b"\x1b[3~",
        egui::Key::PageUp => b"\x1b[5~",
        egui::Key::PageDown => b"\x1b[6~",
        egui::Key::F1 => b"\x1bOP",
        egui::Key::F2 => b"\x1bOQ",
        egui::Key::F3 => b"\x1bOR",
        egui::Key::F4 => b"\x1bOS",
        egui::Key::F5 => b"\x1b[15~",
        egui::Key::F6 => b"\x1b[17~",
        egui::Key::F7 => b"\x1b[18~",
        egui::Key::F8 => b"\x1b[19~",
        egui::Key::F9 => b"\x1b[20~",
        egui::Key::F10 => b"\x1b[21~",
        egui::Key::F11 => b"\x1b[23~",
        egui::Key::F12 => b"\x1b[24~",
        _ => return None,
    };
    Some(sequence.to_vec())
}

fn control_character(key: egui::Key) -> Option<u8> {
    Some(match key {
        egui::Key::A => 0x01,
        egui::Key::B => 0x02,
        egui::Key::C => 0x03,
        egui::Key::D => 0x04,
        egui::Key::E => 0x05,
        egui::Key::F => 0x06,
        egui::Key::G => 0x07,
        egui::Key::H | egui::Key::Backspace => 0x08,
        egui::Key::I | egui::Key::Tab => 0x09,
        egui::Key::J | egui::Key::Enter => 0x0a,
        egui::Key::K => 0x0b,
        egui::Key::L => 0x0c,
        egui::Key::M => 0x0d,
        egui::Key::N => 0x0e,
        egui::Key::O => 0x0f,
        egui::Key::P => 0x10,
        egui::Key::Q => 0x11,
        egui::Key::R => 0x12,
        egui::Key::S => 0x13,
        egui::Key::T => 0x14,
        egui::Key::U => 0x15,
        egui::Key::W => 0x17,
        egui::Key::X => 0x18,
        egui::Key::Y => 0x19,
        egui::Key::Z => 0x1a,
        egui::Key::OpenBracket => 0x1b,
        egui::Key::Backslash => 0x1c,
        egui::Key::CloseBracket => 0x1d,
        egui::Key::Space => 0x00,
        _ => return None,
    })
}

fn start_shell(
    ctx: egui::Context,
    rows: u16,
    columns: u16,
) -> Result<(Sender<Input>, Receiver<Output>), String> {
    let system = NativePtySystem::default();
    let pair = system
        .openpty(PtySize {
            rows,
            cols: columns,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|error| error.to_string())?;

    let mut command = shell_command();
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    if let Some(directory) = default_working_directory() {
        command.cwd(directory);
    }
    let child = pair
        .slave
        .spawn_command(command)
        .map_err(|error| error.to_string())?;
    let child = KillOnDrop(child);
    drop(pair.slave);

    let reader = match pair.master.try_clone_reader() {
        Ok(reader) => reader,
        Err(error) => return Err(error.to_string()),
    };
    let writer = match pair.master.take_writer() {
        Ok(writer) => writer,
        Err(error) => return Err(error.to_string()),
    };
    let (input_tx, input_rx) = mpsc::channel();
    let (output_tx, output_rx) = mpsc::sync_channel(64);
    let reader_thread = spawn_output_reader(reader, output_tx.clone(), ctx.clone())
        .map_err(|error| error.to_string())?;
    let master = pair.master;

    thread::Builder::new()
        .name("track-content-terminal-session".to_owned())
        .spawn(move || supervise_shell(child, master, writer, input_rx, output_tx, reader_thread))
        .map_err(|error| error.to_string())?;
    Ok((input_tx, output_rx))
}

fn default_working_directory() -> Option<PathBuf> {
    if let Some(directory) = std::env::var_os("TRACK_CONTENT_WORKSPACE")
        .map(PathBuf::from)
        .filter(|directory| directory.is_dir())
    {
        return Some(directory);
    }

    let current_directory = std::env::current_dir().ok()?;
    current_directory
        .ancestors()
        .find(|directory| {
            directory.join("AGENTS.md").is_file() && directory.join("package.json").is_file()
        })
        .map(PathBuf::from)
        .or(Some(current_directory))
}

fn spawn_output_reader<R: Read + Send + 'static>(
    mut reader: R,
    sender: SyncSender<Output>,
    ctx: egui::Context,
) -> std::io::Result<thread::JoinHandle<()>> {
    thread::Builder::new()
        .name("track-content-terminal-output".to_owned())
        .spawn(move || {
            let mut buffer = [0_u8; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(count) => {
                        if sender
                            .send(Output::Bytes(buffer[..count].to_vec()))
                            .is_err()
                        {
                            break;
                        }
                        ctx.request_repaint();
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(error) => {
                        let _ = sender.send(Output::Failure(format!(
                            "lecture du flux interrompue : {error}"
                        )));
                        break;
                    }
                }
            }
        })
}

fn supervise_shell(
    mut child: KillOnDrop,
    master: Box<dyn MasterPty + Send>,
    mut writer: Box<dyn Write + Send>,
    input_rx: Receiver<Input>,
    output_tx: SyncSender<Output>,
    reader_thread: thread::JoinHandle<()>,
) {
    let mut reader_stopped_at = None;
    let exit_status = loop {
        match input_rx.recv_timeout(Duration::from_millis(80)) {
            Ok(Input::Write(bytes)) => {
                if let Err(error) = writer.write_all(&bytes).and_then(|()| writer.flush()) {
                    let _ = output_tx.send(Output::Failure(format!(
                        "écriture dans le terminal interrompue : {error}"
                    )));
                    if child.0.try_wait().ok().flatten().is_none() {
                        kill_child_tree(child.0.as_mut());
                    }
                    break child.0.wait().ok();
                }
            }
            Ok(Input::Resize { rows, columns }) => {
                if let Err(error) = master.resize(PtySize {
                    rows,
                    cols: columns,
                    pixel_width: 0,
                    pixel_height: 0,
                }) {
                    let _ = output_tx.send(Output::Failure(format!(
                        "redimensionnement du terminal impossible : {error}"
                    )));
                }
            }
            Ok(Input::Stop) | Err(RecvTimeoutError::Disconnected) => {
                kill_child_tree(child.0.as_mut());
                break child.0.wait().ok();
            }
            Err(RecvTimeoutError::Timeout) => match child.0.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {}
                Err(error) => {
                    let _ = output_tx.send(Output::Failure(format!(
                        "surveillance du processus interrompue : {error}"
                    )));
                    kill_child_tree(child.0.as_mut());
                    break child.0.wait().ok();
                }
            },
        }
        if reader_thread.is_finished() {
            let stopped_at = reader_stopped_at.get_or_insert_with(Instant::now);
            if stopped_at.elapsed() >= Duration::from_millis(400) {
                if child.0.try_wait().ok().flatten().is_none() {
                    kill_child_tree(child.0.as_mut());
                }
                break child.0.wait().ok();
            }
        } else {
            reader_stopped_at = None;
        }
    };

    drop(writer);
    drop(master);
    let _ = reader_thread.join();
    let code = exit_status.map_or(1, |status| status.exit_code());
    let _ = output_tx.send(Output::Exited(code));
}

fn shell_command() -> CommandBuilder {
    #[cfg(windows)]
    {
        let mut command = CommandBuilder::new("powershell.exe");
        command.args([
            "-NoLogo",
            "-NoProfile",
            "-NoExit",
            "-Command",
            "[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new(); $OutputEncoding = [Console]::OutputEncoding",
        ]);
        command
    }
    #[cfg(not(windows))]
    {
        let shell = std::env::var_os("SHELL").unwrap_or_else(|| "sh".into());
        let mut command = CommandBuilder::new(shell);
        command.arg("-i");
        command
    }
}
