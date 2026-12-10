use crate::host_window::HostWakeup;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

const INITIAL_ROWS: u16 = 24;
const INITIAL_COLUMNS: u16 = 80;

enum Input {
    Stop,
}

pub struct ManagedProcessSpec {
    pub label: String,
    pub executable: PathBuf,
    pub args: Vec<OsString>,
    pub cwd: PathBuf,
    pub env: Vec<(OsString, OsString)>,
    pub log_path: Option<PathBuf>,
}

#[derive(Clone)]
pub struct ManagedProcessHandle {
    command_tx: Sender<Input>,
    exit_code: Arc<AtomicU32>,
}

impl ManagedProcessHandle {
    pub fn stop(&self) -> Result<(), String> {
        self.command_tx
            .send(Input::Stop)
            .map_err(|_| "Le canal du processus intégré est fermé.".to_owned())
    }

    pub fn exit_code(&self) -> Option<u32> {
        match self.exit_code.load(Ordering::Acquire) {
            u32::MAX => None,
            code => Some(code),
        }
    }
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
            let _ = sender;
            let _ = response;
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
    shell: SystemShell,
    managed: bool,
    input_enabled: bool,
    managed_exit_code: Option<Arc<AtomicU32>>,
    managed_process_id: Option<u32>,
    focused: bool,
    terminal: vt100::Parser<TerminalCallbacks>,
    rows: u16,
    columns: u16,
    command_tx: Option<Sender<Input>>,
    running: bool,
    stopping: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SystemShell {
    executable: OsString,
    label: String,
    kind: SystemShellKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SystemShellKind {
    #[cfg(windows)]
    CommandPrompt,
    #[cfg(not(windows))]
    Posix,
    ManagedProcess,
}

impl Default for SystemShell {
    fn default() -> Self {
        #[cfg(windows)]
        return Self::command_prompt();
        #[cfg(not(windows))]
        {
            let executable = std::env::var_os("SHELL")
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| OsString::from("/bin/sh"));
            let label = PathBuf::from(&executable)
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| !name.is_empty())
                .unwrap_or("sh")
                .to_owned();
            Self {
                executable,
                label,
                kind: SystemShellKind::Posix,
            }
        }
    }
}

const SCROLLBACK_LINES: usize = 8_000;

impl SystemShell {
    #[cfg(windows)]
    fn command_prompt() -> Self {
        let executable = std::env::var_os("COMSPEC")
            .filter(|value| {
                PathBuf::from(value)
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.eq_ignore_ascii_case("cmd.exe"))
            })
            .unwrap_or_else(|| OsString::from("cmd.exe"));
        Self {
            executable,
            label: "cmd.exe".to_owned(),
            kind: SystemShellKind::CommandPrompt,
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self {
            shell: SystemShell::default(),
            managed: false,
            input_enabled: true,
            managed_exit_code: None,
            managed_process_id: None,
            focused: false,
            terminal: new_terminal(INITIAL_ROWS, INITIAL_COLUMNS, None),
            rows: INITIAL_ROWS,
            columns: INITIAL_COLUMNS,
            command_tx: None,
            running: false,
            stopping: false,
        }
    }
}

impl Session {
    fn managed_handle(&self) -> Option<ManagedProcessHandle> {
        Some(ManagedProcessHandle {
            command_tx: self.command_tx.as_ref()?.clone(),
            exit_code: self.managed_exit_code.as_ref()?.clone(),
        })
    }

    fn stop(&mut self) {
        if let Some(sender) = self.command_tx.as_ref()
            && sender.send(Input::Stop).is_ok() {
                self.stopping = true;
            }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.managed
            && let Some(sender) = self.command_tx.as_ref() {
                // Managed processes belong to the Desktop session. Stop the
                // owned process tree when the app closes instead of orphaning
                // it to hold ports across later worktree launches.
                let _ = sender.send(Input::Stop);
            }
    }
}

struct TerminalTab {
    id: u64,
    session: Session,
}

pub struct Workspace {
    tabs: Vec<TerminalTab>,
    active_id: Option<u64>,
    next_id: u64,
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active_id: None,
            next_id: 1,
        }
    }
}

impl Workspace {
    pub fn start_managed_process_tab(
        &mut self,
        wakeup: &HostWakeup,
        spec: ManagedProcessSpec,
    ) -> Result<ManagedProcessHandle, String> {
        let existing = self
            .tabs
            .iter()
            .position(|tab| tab.session.managed && tab.session.shell.label == spec.label);
        let id = if let Some(index) = existing {
            let (tab_id, running, existing_handle) = {
                let tab = &self.tabs[index];
                (tab.id, tab.session.running, tab.session.managed_handle())
            };
            if running && let Some(handle) = existing_handle {
                self.active_id = Some(tab_id);
                return Ok(handle);
            }
            tab_id
        } else {
            let id = self.next_id;
            self.next_id = self.next_id.saturating_add(1);
            self.tabs.push(TerminalTab {
                id,
                session: Session::default(),
            });
            id
        };
        self.active_id = Some(id);
        let session = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .map(|tab| &mut tab.session)
            .ok_or_else(|| "L’onglet Terminal géré est introuvable.".to_owned())?;
        session.stop();
        session.shell = SystemShell {
            executable: spec.executable.as_os_str().to_owned(),
            label: spec.label.clone(),
            kind: SystemShellKind::ManagedProcess,
        };
        session.managed = true;
        session.input_enabled = false;
        session.focused = false;
        session.stopping = false;
        session.managed_exit_code = None;
        session.managed_process_id = None;
        session.terminal = new_terminal(session.rows, session.columns, None);
        match start_managed_process(wakeup.clone(), session.rows, session.columns, spec) {
            Ok((command_tx, exit_code, process_id)) => {
                session.terminal = new_terminal(session.rows, session.columns, None);
                session.command_tx = Some(command_tx.clone());
                session.running = true;
                session.managed_exit_code = Some(exit_code.clone());
                session.managed_process_id = process_id;
                Ok(ManagedProcessHandle {
                    command_tx,
                    exit_code,
                })
            }
            Err(error) => {
                session.running = false;
                session.managed_exit_code = None;
                session.terminal.process(
                    format!(
                        "\r\n[Impossible de démarrer {} : {error}]\r\n",
                        session.shell.label
                    )
                    .as_bytes(),
                );
                Err(error)
            }
        }
    }
}

#[cfg(test)]
mod layout_tests {
    #[cfg(windows)]
    use super::SystemShellKind;
    use super::Session;
    #[cfg(not(windows))]
    use std::ffi::OsString;
    #[cfg(windows)]
    use std::path::PathBuf;

    #[test]
    fn new_terminal_sessions_keep_the_default_shell() {
        let session = Session::default();
        #[cfg(not(windows))]
        let expected_executable = std::env::var_os("SHELL")
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| OsString::from("/bin/sh"));
        #[cfg(not(windows))]
        assert_eq!(session.shell.executable, expected_executable);
        #[cfg(windows)]
        {
            let executable_path = PathBuf::from(&session.shell.executable);
            let executable_name = executable_path.file_name().and_then(|name| name.to_str());
            assert!(executable_name.is_some_and(|name| name.eq_ignore_ascii_case("cmd.exe")));
            assert_eq!(session.shell.label, "cmd.exe");
            assert_eq!(session.shell.kind, SystemShellKind::CommandPrompt);
        }
    }
}

#[cfg(test)]
mod managed_process_handle_tests {
    use super::{Input, ManagedProcessHandle};
    use std::sync::Arc;
    use std::sync::atomic::AtomicU32;
    use std::sync::mpsc::{self, Sender};

    fn handle(command_tx: Sender<Input>) -> ManagedProcessHandle {
        ManagedProcessHandle {
            command_tx,
            exit_code: Arc::new(AtomicU32::new(u32::MAX)),
        }
    }

    #[test]
    fn stop_sends_the_stop_message() {
        let (command_tx, command_rx) = mpsc::channel();
        handle(command_tx)
            .stop()
            .expect("stop message should be sent");
        assert!(matches!(command_rx.try_recv(), Ok(Input::Stop)));
    }

    #[test]
    fn stop_reports_a_closed_channel() {
        let (command_tx, command_rx) = mpsc::channel();
        drop(command_rx);
        let error = handle(command_tx)
            .stop()
            .expect_err("closed channel should return an error");
        assert_eq!(error, "Le canal du processus intégré est fermé.");
    }
}

fn start_managed_process(
    wakeup: HostWakeup,
    rows: u16,
    columns: u16,
    spec: ManagedProcessSpec,
) -> Result<(Sender<Input>, Arc<AtomicU32>, Option<u32>), String> {
    let log_file = spec
        .log_path
        .as_deref()
        .map(|path| {
            std::fs::OpenOptions::new()
                .append(true)
                .open(path)
                .map_err(|error| {
                    format!(
                        "Impossible d’ouvrir le journal {} : {error}",
                        path.display()
                    )
                })
        })
        .transpose()?;
    #[cfg(windows)]
    {
        let _ = (rows, columns);
        start_managed_process_with_pipes(wakeup, spec, log_file)
    }
    #[cfg(not(windows))]
    {
        let mut command = CommandBuilder::new(spec.executable.as_os_str());
        command.args(spec.args);
        command.cwd(spec.cwd);
        command.env("TERM", "xterm-256color");
        command.env("COLORTERM", "truecolor");
        command.env("NO_COLOR", "1");
        command.env("FORCE_COLOR", "0");
        for (key, value) in spec.env {
            command.env(key, value);
        }
        start_pty_command(wakeup, rows, columns, command, log_file)
    }
}

#[cfg(windows)]
fn start_managed_process_with_pipes(
    wakeup: HostWakeup,
    spec: ManagedProcessSpec,
    log_file: Option<std::fs::File>,
) -> Result<(Sender<Input>, Arc<AtomicU32>, Option<u32>), String> {
    let mut command = crate::system_command::background_command(&spec.executable);
    command
        .args(&spec.args)
        .current_dir(&spec.cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("TERM", "xterm-256color")
        .env("COLORTERM", "truecolor")
        .env("NO_COLOR", "1")
        .env("FORCE_COLOR", "0");
    for (key, value) in spec.env {
        command.env(key, value);
    }

    let mut child = command
        .spawn()
        .map_err(|error| format!("Impossible de lancer le processus intégré : {error}"))?;
    let process_id = Some(child.id());
    let Some(stdin) = child.stdin.take() else {
        terminate_managed_process_tree(&mut child);
        let _ = child.wait();
        return Err("Le flux d’entrée du processus intégré est indisponible.".to_owned());
    };
    let Some(stdout) = child.stdout.take() else {
        terminate_managed_process_tree(&mut child);
        let _ = child.wait();
        return Err("Le flux de sortie du processus intégré est indisponible.".to_owned());
    };
    let Some(stderr) = child.stderr.take() else {
        terminate_managed_process_tree(&mut child);
        let _ = child.wait();
        return Err("Le flux d’erreur du processus intégré est indisponible.".to_owned());
    };

    let (input_tx, input_rx) = mpsc::channel();
    let shared_log = log_file.map(|file| Arc::new(Mutex::new(file)));
    let stdout_reader = match spawn_managed_pipe_reader(
        stdout,
        wakeup.clone(),
        shared_log.clone(),
        "track-content-managed-stdout",
    ) {
        Ok(reader) => reader,
        Err(error) => {
            terminate_managed_process_tree(&mut child);
            let _ = child.wait();
            return Err(format!("Impossible de lire la sortie du processus intégré : {error}"));
        }
    };
    let stderr_reader = match spawn_managed_pipe_reader(
        stderr,
        wakeup,
        shared_log,
        "track-content-managed-stderr",
    ) {
        Ok(reader) => reader,
        Err(error) => {
            terminate_managed_process_tree(&mut child);
            let _ = child.wait();
            drop(stdout_reader);
            return Err(format!("Impossible de lire les erreurs du processus intégré : {error}"));
        }
    };

    let exit_code = Arc::new(AtomicU32::new(u32::MAX));
    let thread_exit_code = exit_code.clone();
    let child = KillOnDropManagedProcess { child };
    thread::Builder::new()
        .name("track-content-managed-process".to_owned())
        .spawn(move || {
            supervise_managed_process(
                child,
                stdin,
                input_rx,
                [stdout_reader, stderr_reader],
                thread_exit_code,
            )
        })
        .map_err(|error| format!("Impossible de surveiller le processus intégré : {error}"))?;

    Ok((input_tx, exit_code, process_id))
}

#[cfg(windows)]
fn spawn_managed_pipe_reader<R: Read + Send + 'static>(
    mut reader: R,
    wakeup: HostWakeup,
    log_file: Option<Arc<Mutex<std::fs::File>>>,
    thread_name: &'static str,
) -> std::io::Result<thread::JoinHandle<()>> {
    thread::Builder::new().name(thread_name.to_owned()).spawn(move || {
        let mut buffer = [0_u8; 4096];
        loop {
            match reader.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => {
                    if let Some(log_file) = log_file.as_ref()
                        && let Ok(mut log_file) = log_file.lock()
                    {
                        let _ = log_file.write_all(&buffer[..count]);
                        let _ = log_file.flush();
                    }
                    wakeup.request_repaint();
                }
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    })
}

#[cfg(windows)]
struct KillOnDropManagedProcess {
    child: std::process::Child,
}

#[cfg(windows)]
impl Drop for KillOnDropManagedProcess {
    fn drop(&mut self) {
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            terminate_managed_process_tree(&mut self.child);
            let _ = self.child.wait();
        }
    }
}

#[cfg(windows)]
fn terminate_managed_process_tree(child: &mut std::process::Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }

    let pid = child.id().to_string();
    let tree_terminated = crate::system_command::background_command("taskkill.exe")
        .args(["/PID", pid.as_str(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !tree_terminated {
        let _ = child.kill();
    }
}

#[cfg(windows)]
fn supervise_managed_process(
    mut child: KillOnDropManagedProcess,
    stdin: std::process::ChildStdin,
    input_rx: Receiver<Input>,
    _reader_threads: [thread::JoinHandle<()>; 2],
    exit_code: Arc<AtomicU32>,
) {
    let exit_status = loop {
        match input_rx.recv_timeout(Duration::from_millis(80)) {
            Ok(Input::Stop) | Err(RecvTimeoutError::Disconnected) => {
                terminate_managed_process_tree(&mut child.child);
                break child.child.wait().ok();
            }
            Err(RecvTimeoutError::Timeout) => match child.child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {}
                Err(_) => {
                    terminate_managed_process_tree(&mut child.child);
                    break child.child.wait().ok();
                }
            },
        }
    };

    drop(stdin);
    let code = exit_status
        .and_then(|status| status.code())
        .unwrap_or(1)
        .max(0) as u32;
    exit_code.store(code, Ordering::Release);
}
