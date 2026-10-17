//! Owns the authenticated CEF component and its child viewport; no external browser.
#[path = "../../../browser-runtime/src/protocol.rs"]
pub(crate) mod protocol;
use super::super::browser_tabs::PageState;
use super::windows;
use eframe::egui;
use protocol::{Bounds, Command, Config, Event, MAX_MESSAGE, MAX_PAGES, PageId, StartupRestore};
use std::{
    collections::VecDeque,
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    os::windows::process::CommandExt,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GetClientRect, GetWindowThreadProcessId, IsWindow},
    },
};

const MAX_QUEUED_EVENTS: usize = 256;

pub(super) fn executable() -> Result<PathBuf, String> {
    let executable = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut roots = vec![
        executable
            .parent()
            .ok_or("Dossier du logiciel introuvable.")?
            .join("runtime/cef"),
    ];
    if let Ok(distribution) = crate::script_bridge::distribution_root(&executable) {
        roots.push(distribution.join("runtime/cef"));
    }
    for ancestor in executable.ancestors() {
        if ancestor.join("browser-runtime/Cargo.toml").is_file() {
            roots.push(ancestor.join("runtime/cef"));
            break;
        }
    }
    for root in roots {
        let root = root.join("154.0.34");
        let helper = root.join("track-content-browser.exe");
        if helper.is_file()
            && root.join("track-content-browser.dll").is_file()
            && root.join("libcef.dll").is_file()
            && root.join("icudtl.dat").is_file()
        {
            return helper.canonicalize().map_err(|e| e.to_string());
        }
    }
    Err("Le composant navigateur Chromium est absent. Reconstruis son runtime avec browser-runtime/build.mjs.".into())
}

pub(super) fn embedded(window: HWND, parent: HWND, pid: u32) -> bool {
    let mut actual = 0;
    // SAFETY: Query only the window returned by our authenticated CEF component.
    unsafe {
        IsWindow(window) != 0
            && GetWindowThreadProcessId(window, &mut actual) != 0
            && actual == pid
            && windows::belongs_to(window, parent)
    }
}

fn bounds(parent: HWND, rect: egui::Rect, pixels_per_point: f32) -> Result<Bounds, String> {
    let mut client = RECT::default();
    // egui positions are logical points. CEF's Views bounds are DIPs, while the
    // native child HWND must line up with the egui viewport in parent pixels.
    let dpi = unsafe { GetDpiForWindow(parent) };
    if dpi == 0 || unsafe { GetClientRect(parent, &mut client) } == 0 {
        return Err(windows::last_error(
            "Dimensions du panneau navigateur indisponibles",
        ));
    }
    if !pixels_per_point.is_finite() || pixels_per_point <= 0.0 {
        return Err("Échelle de la fenêtre Track Content indisponible.".into());
    }
    let scale = dpi as f32 / 96.0;
    let left = (rect.min.x * pixels_per_point)
        .round()
        .clamp(0.0, client.right as f32);
    let top = (rect.min.y * pixels_per_point)
        .round()
        .clamp(0.0, client.bottom as f32);
    let right = (rect.max.x * pixels_per_point)
        .round()
        .clamp(left, client.right as f32);
    let bottom = (rect.max.y * pixels_per_point)
        .round()
        .clamp(top, client.bottom as f32);
    Ok(Bounds {
        x: (left / scale).round() as i32,
        y: (top / scale).round() as i32,
        width: ((right - left) / scale).round().max(1.0) as i32,
        height: ((bottom - top) / scale).round().max(1.0) as i32,
    })
}

pub(super) fn initial_bounds(
    parent: HWND,
    rect: egui::Rect,
    pixels_per_point: f32,
) -> Result<Bounds, String> {
    bounds(parent, rect, pixels_per_point)
}

pub(super) struct Component {
    pub pid: u32,
    pub window: Option<usize>,
    pub parent: usize,
    pub alive: Arc<AtomicBool>,
    ipc_connected: Arc<AtomicBool>,
    pub page: String,
    pages: Vec<PageInfo>,
    active_page_id: Option<PageId>,
    sender: mpsc::SyncSender<Command>,
    events: mpsc::Receiver<Event>,
    bookmark_import_results: VecDeque<BookmarkImportResult>,
    restore_plan: Option<(Vec<PageState>, usize)>,
    restore_sent: bool,
    restore_pending: bool,
    last_bounds: Bounds,
    visible: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::sites) struct PageInfo {
    pub id: PageId,
    pub title: String,
    pub url: String,
    pub session_id: String,
}

#[derive(Clone, Debug)]
pub(in crate::sites) struct BookmarkImportResult {
    pub request_id: String,
    pub bookmark_id: Option<String>,
    pub error: Option<String>,
}

// Own this file as soon as it is created, including all startup failure paths.
pub(super) struct ConfigFile(PathBuf);
impl Drop for ConfigFile {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("Configuration CEF conservée : {error}");
        }
    }
}

impl Component {
    pub fn requested_bounds(&self) -> Bounds {
        self.last_bounds
    }

    pub fn start(
        parent_window: u64,
        bounds: Bounds,
        profile: PathBuf,
        url: String,
        initial_session_id: String,
        session_ids: Vec<String>,
        controlled: bool,
        restore_plan: Option<(Vec<PageState>, usize)>,
    ) -> Result<(Self, std::process::Child, PathBuf, ConfigFile), String> {
        let executable = executable()?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let config = Config {
            schema_version: 2,
            parent_window,
            parent_process_id: std::process::id(),
            bounds,
            url,
            profile: profile.clone(),
            port: listener.local_addr().map_err(|e| e.to_string())?.port(),
            token: token.clone(),
            controlled,
            session_id: initial_session_id,
            session_ids,
            startup_restore: restore_plan
                .as_ref()
                .filter(|(pages, active_index)| {
                    (2..=MAX_PAGES).contains(&pages.len()) && *active_index < pages.len()
                })
                .map(|(pages, active_index)| StartupRestore {
                    page_count: pages.len(),
                    active_index: *active_index,
                }),
        };
        let config_path = profile.join(format!("component-{}.json", uuid::Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&config_path)
            .map_err(|e| e.to_string())?;
        let config_file = ConfigFile(config_path.clone());
        serde_json::to_writer(&mut file, &config).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let log = File::create(profile.join("component.log")).map_err(|e| e.to_string())?;
        let (sender, commands) = mpsc::sync_channel(MAX_PAGES + 8);
        let (notify, events) = mpsc::sync_channel(MAX_QUEUED_EVENTS);
        let expected_pid = Arc::new(AtomicU32::new(0));
        let worker_pid = Arc::clone(&expected_pid);
        let alive = Arc::new(AtomicBool::new(true));
        let worker_alive = Arc::clone(&alive);
        let ipc_connected = Arc::new(AtomicBool::new(false));
        let worker_ipc_connected = Arc::clone(&ipc_connected);
        let worker_token = token.clone();
        let worker_notify = notify.clone();
        std::thread::Builder::new()
            .name("flow-cef-transport".into())
            .spawn(move || {
                if let Err(message) = communicate(
                    listener,
                    worker_token,
                    worker_pid,
                    worker_alive,
                    worker_ipc_connected,
                    commands,
                    &worker_notify,
                ) {
                    let _ = worker_notify.send(Event::Error { message });
                }
            })
            .map_err(|error| format!("Impossible de démarrer le transport CEF : {error}"))?;
        let child = std::process::Command::new(&executable)
            .arg(format!("--track-browser-config={}", config_path.display()))
            .current_dir(
                executable
                    .parent()
                    .ok_or("Runtime navigateur introuvable.")?,
            )
            .creation_flags(0x08000000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(log)
            .spawn()
            .map_err(|e| {
                let _ = sender.try_send(Command::Close);
                e.to_string()
            })?;
        let pid = child.id();
        expected_pid.store(pid, Ordering::Release);
        Ok((
            Self {
                pid,
                window: None,
                parent: parent_window as usize,
                alive,
                ipc_connected,
                page: String::new(),
                pages: Vec::new(),
                active_page_id: None,
                sender,
                events,
                bookmark_import_results: VecDeque::new(),
                restore_plan,
                restore_sent: false,
                restore_pending: false,
                last_bounds: bounds,
                // The runtime also starts hidden. Only a Bounds command from
                // the adopting GUI may expose it in the current viewport.
                visible: false,
            },
            child,
            executable,
            config_file,
        ))
    }

    pub fn process_is_alive(&self) -> bool {
        self.alive.load(Ordering::Acquire)
    }

    pub fn ipc_connected(&self) -> bool {
        self.ipc_connected.load(Ordering::Acquire)
    }

    pub fn discard_pending_events(&mut self) {
        let _ = self.events.try_iter().take(128).count();
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        match self.sender.try_send(command) {
            Ok(()) => Ok(()),
            Err(mpsc::TrySendError::Full(Command::Close)) => {
                let sender = self.sender.clone();
                std::thread::Builder::new()
                    .name("flow-cef-close".into())
                    .spawn(move || {
                        let _ = sender.send(Command::Close);
                    })
                    .map(|_| ())
                    .map_err(|error| {
                        format!("Impossible de remettre la fermeture CEF au transport : {error}")
                    })
            }
            Err(mpsc::TrySendError::Full(_)) => Err(
                "La file de commandes du navigateur CEF est pleine; réessaie dans un instant."
                    .into(),
            ),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                Err("Le canal de commande du navigateur CEF est fermé.".into())
            }
        }
    }

    pub fn import_bookmark(
        &self,
        page_id: PageId,
        request: &super::super::bookmarks::ImportRequest,
    ) -> Result<bool, String> {
        let command = Command::ImportBookmark {
            page_id,
            request_id: request.request_id.clone(),
            title: request.title.clone(),
            url: request.url.clone(),
            occurrence: request.occurrence,
        };
        match self.sender.try_send(command) {
            Ok(()) => Ok(true),
            Err(mpsc::TrySendError::Full(_)) => Ok(false),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                Err("Le canal de commande du navigateur CEF est fermé.".into())
            }
        }
    }

    pub fn take_bookmark_import_results(&mut self) -> Vec<BookmarkImportResult> {
        self.bookmark_import_results.drain(..).collect()
    }

    pub fn pages(&self) -> &[PageInfo] {
        &self.pages
    }

    pub fn active_page_id(&self) -> Option<PageId> {
        self.active_page_id
    }

    pub fn restore_pending(&self) -> bool {
        self.restore_pending
    }

    pub fn new_page(&mut self, session_id: &str) -> Result<(), String> {
        if self.pages.len() >= MAX_PAGES {
            return Err("Le navigateur est limité à 32 pages ouvertes.".into());
        }
        self.send(Command::NewPage {
            session_id: session_id.to_owned(),
        })
    }

    pub fn open_url_in_session(&mut self, url: &str, session_id: &str) -> Result<(), String> {
        if self.pages.len() >= MAX_PAGES {
            return Err("Le navigateur est limité à 32 pages ouvertes.".into());
        }
        self.send(Command::OpenUrlInSession {
            url: url.to_owned(),
            session_id: session_id.to_owned(),
        })
    }

    pub fn register_session(&self, session_id: &str) -> Result<(), String> {
        self.send(Command::RegisterSession {
            session_id: session_id.to_owned(),
        })
    }

    pub fn activate_page(&mut self, page_id: PageId) -> Result<(), String> {
        self.send(Command::ActivatePage { page_id })
    }

    pub fn close_page(&mut self, page_id: PageId) -> Result<(), String> {
        self.send(Command::ClosePage { page_id })
    }

    pub fn navigate(&mut self, page_id: PageId, url: String) -> Result<(), String> {
        self.send(Command::Navigate { page_id, url })
    }

    pub fn poll(&mut self) -> Result<(), String> {
        for event in self.events.try_iter().take(128) {
            match event {
                Event::Created {
                    page_id, window, ..
                } => {
                    let window = window as usize;
                    if !embedded(window as HWND, self.parent as HWND, self.pid) {
                        return Err("CEF n’a pas créé sa vue dans le panneau du logiciel.".into());
                    }
                    self.window = Some(window);
                    if !self.restore_sent {
                        // Mark the plan before queuing its commands. A later Created
                        // event must not restart a restore that the host is processing.
                        self.restore_sent = true;
                        if let Some((pages, active_index)) = self.restore_plan.take() {
                            if pages.len() > 1 {
                                // Set this before queuing commands: CEF can finish a
                                // small restore before the next poll drains events.
                                self.restore_pending = true;
                                self.send(Command::BeginRestore {
                                    active_index,
                                    page_count: pages.len(),
                                })?;
                                for (restore_index, page) in pages.into_iter().enumerate().skip(1) {
                                    self.send(Command::RestorePage {
                                        url: page.url,
                                        session_id: page.session_id,
                                        restore_index,
                                    })?;
                                }
                            } else {
                                self.restore_pending = false;
                            }
                        }
                    }
                    if self.active_page_id.is_none() {
                        self.active_page_id = Some(page_id);
                    }
                }
                Event::Activated {
                    page_id,
                    session_id,
                } => {
                    if !self.pages.iter().any(|page| page.id == page_id) {
                        self.pages.push(PageInfo {
                            id: page_id,
                            session_id: session_id.clone(),
                            ..PageInfo::default()
                        });
                    }
                    self.active_page_id = Some(page_id);
                    self.page = self
                        .pages
                        .iter()
                        .find(|page| page.id == page_id)
                        .map(|page| page.url.clone())
                        .unwrap_or_default();
                }
                Event::PageClosed { page_id, .. } => {
                    self.pages.retain(|page| page.id != page_id);
                    if self.active_page_id == Some(page_id) {
                        self.active_page_id = self.pages.first().map(|page| page.id);
                        self.page = self
                            .pages
                            .first()
                            .map(|page| page.url.clone())
                            .unwrap_or_default();
                    }
                }
                Event::RestoreComplete {
                    page_order,
                    active_page_id,
                } => {
                    let mut pages = self
                        .pages
                        .drain(..)
                        .map(|page| (page.id, page))
                        .collect::<std::collections::HashMap<_, _>>();
                    let mut ordered = Vec::with_capacity(page_order.len() + pages.len());
                    let mut seen = std::collections::HashSet::new();
                    for (page_id, session_id) in page_order {
                        if !seen.insert(page_id) {
                            continue;
                        }
                        let mut page = pages.remove(&page_id).unwrap_or_else(|| PageInfo {
                            id: page_id,
                            session_id: session_id.clone(),
                            ..PageInfo::default()
                        });
                        page.session_id = session_id;
                        ordered.push(page);
                    }
                    ordered.extend(pages.into_values());
                    self.pages = ordered;
                    self.active_page_id = active_page_id;
                    self.restore_pending = false;
                }
                Event::Page {
                    page_id,
                    session_id,
                    title,
                    url,
                } => {
                    if let Some(page) = self.pages.iter_mut().find(|page| page.id == page_id) {
                        if !title.is_empty() {
                            page.title = title;
                        } else if url == "about:blank" {
                            page.title = "Nouvel onglet".to_owned();
                        }
                        page.url = url;
                        page.session_id = session_id;
                    } else {
                        self.pages.push(PageInfo {
                            id: page_id,
                            session_id,
                            title: if title.is_empty() && url == "about:blank" {
                                "Nouvel onglet".to_owned()
                            } else {
                                title
                            },
                            url,
                        });
                    }
                    if self.active_page_id == Some(page_id) {
                        self.page = self
                            .pages
                            .iter()
                            .find(|page| page.id == page_id)
                            .map(|page| page.url.clone())
                            .unwrap_or_default();
                    }
                }
                Event::BookmarkImportResult {
                    request_id,
                    bookmark_id,
                    error,
                } => {
                    if self.bookmark_import_results.len() >= 16 {
                        self.bookmark_import_results.pop_front();
                    }
                    self.bookmark_import_results
                        .push_back(BookmarkImportResult {
                            request_id,
                            bookmark_id,
                            error,
                        });
                }
                Event::Closed => self.window = None,
                Event::Error { message } => return Err(message),
                Event::Hello { .. } => {}
            }
        }
        Ok(())
    }

    pub fn sync(
        &mut self,
        visible: bool,
        rect: Option<egui::Rect>,
        pixels_per_point: f32,
    ) -> Result<(), String> {
        let next = if let Some(rect) = rect {
            bounds(self.parent as HWND, rect, pixels_per_point)?
        } else {
            self.last_bounds
        };
        let visible = visible && rect.is_some();
        if next != self.last_bounds || visible != self.visible {
            self.send(Command::Bounds {
                bounds: next,
                visible,
            })?;
            self.last_bounds = next;
            self.visible = visible;
        }
        if visible && let Some(window) = self.window {
            if !embedded(window as HWND, self.parent as HWND, self.pid) {
                return Err("La vue CEF n’est plus le composant enfant attendu.".into());
            }
            // CEF's UI thread owns position and size together. Do not race its
            // Bounds command with another asynchronous SetWindowPos here.
        }
        Ok(())
    }
}

impl Drop for Component {
    fn drop(&mut self) {
        let _ = self.sender.try_send(Command::Close);
        // The connection also closes when this sender drops, covering a full queue.
    }
}

fn communicate(
    listener: TcpListener,
    token: String,
    expected_pid: Arc<AtomicU32>,
    alive: Arc<AtomicBool>,
    ipc_connected: Arc<AtomicBool>,
    commands: mpsc::Receiver<Command>,
    events: &mpsc::SyncSender<Event>,
) -> Result<(), String> {
    let mut started = None;
    let mut pending = Vec::new();
    let mut close_requested = false;
    let mut commands_disconnected = false;
    let mut socket = loop {
        if !alive.load(Ordering::Acquire) {
            return Ok(());
        }
        if !commands_disconnected {
            match commands.try_recv() {
                Ok(Command::Close) => {
                    close_requested = true;
                    pending.clear();
                }
                Ok(command) if !close_requested => {
                    if pending.len() >= 16 {
                        return Err("Trop de commandes au démarrage CEF.".into());
                    }
                    pending.push(command);
                }
                Ok(_) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    commands_disconnected = true;
                    close_requested = true;
                    pending.clear();
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let pid = expected_pid.load(Ordering::Acquire);
        if pid == 0 {
            if close_requested {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(30));
            continue;
        }
        let started = started.get_or_insert_with(Instant::now);
        match listener.accept() {
            Ok((mut candidate, _)) => {
                candidate
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .map_err(|e| e.to_string())?;
                candidate
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .map_err(|e| e.to_string())?;
                let mut hello = Vec::new();
                let mut byte = [0];
                while hello.len() <= MAX_MESSAGE {
                    if !matches!(candidate.read(&mut byte), Ok(1)) {
                        break;
                    }
                    if byte[0] == b'\n' {
                        break;
                    }
                    hello.push(byte[0]);
                }
                if matches!(serde_json::from_slice::<Event>(&hello),Ok(Event::Hello { schema_version:2,token:ref proof,process_id }) if proof == &token && process_id == pid)
                {
                    ipc_connected.store(true, Ordering::Release);
                    if close_requested {
                        pending.clear();
                        pending.push(Command::Close);
                    }
                    break candidate;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.to_string()),
        }
        if started.elapsed() > Duration::from_secs(30) {
            return Err(
                "Le composant Chromium n’a pas établi le canal IPC avec le logiciel dans les 30 secondes."
                    .into(),
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    socket
        .set_read_timeout(Some(Duration::from_millis(30)))
        .map_err(|e| e.to_string())?;
    for command in pending {
        write_command(&mut socket, &command)?;
    }
    let mut buffer = Vec::new();
    let mut bytes = [0; 4096];
    loop {
        if !commands_disconnected {
            loop {
                match commands.try_recv() {
                    Ok(Command::Close) if !close_requested => {
                        close_requested = true;
                        write_command(&mut socket, &Command::Close)?;
                    }
                    Ok(Command::Close) => {}
                    Ok(command) if !close_requested => write_command(&mut socket, &command)?,
                    Ok(_) => {}
                    Err(mpsc::TryRecvError::Disconnected) => {
                        commands_disconnected = true;
                        if !close_requested {
                            close_requested = true;
                            write_command(&mut socket, &Command::Close)?;
                        }
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                }
            }
        }
        match socket.read(&mut bytes) {
            Ok(0) => {
                let _ = events.send(Event::Closed);
                return Ok(());
            }
            Ok(size) => {
                buffer.extend_from_slice(&bytes[..size]);
                while let Some(end) = buffer.iter().position(|b| *b == b'\n') {
                    if end > MAX_MESSAGE {
                        return Err("Événement CEF trop grand.".into());
                    }
                    let event =
                        serde_json::from_slice(&buffer[..end]).map_err(|e| e.to_string())?;
                    buffer.drain(..=end);
                    events.send(event).map_err(|e| e.to_string())?;
                }
                if buffer.len() > MAX_MESSAGE {
                    return Err("Événement CEF trop grand.".into());
                }
            }
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => return Err(format!("Connexion CEF interrompue : {e}")),
        }
    }
}

fn write_command(socket: &mut TcpStream, command: &Command) -> Result<(), String> {
    let mut bytes = serde_json::to_vec(command).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_MESSAGE {
        return Err("Commande CEF trop grande.".into());
    }
    bytes.push(b'\n');
    socket.write_all(&bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Command, Event, communicate};
    use std::{
        io::{BufRead, BufReader, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicU32, Ordering},
            mpsc,
        },
        thread,
        time::Duration,
    };

    #[test]
    fn close_before_authenticated_hello_waits_for_handshake() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let address = listener.local_addr().expect("listener address");
        let token = "test-auth-token".to_owned();
        let expected_pid = Arc::new(AtomicU32::new(42));
        let alive = Arc::new(AtomicBool::new(true));
        let ipc_connected = Arc::new(AtomicBool::new(false));
        let finished = Arc::new(AtomicBool::new(false));
        let worker_finished = Arc::clone(&finished);
        let (commands, command_receiver) = mpsc::sync_channel(8);
        let (events, _event_receiver) = mpsc::sync_channel(8);
        let worker = thread::spawn(move || {
            let result = communicate(
                listener,
                token.clone(),
                expected_pid,
                alive,
                ipc_connected,
                command_receiver,
                &events,
            );
            worker_finished.store(true, Ordering::Release);
            result
        });

        commands
            .send(Command::Navigate {
                page_id: 1,
                url: "https://example.com/".to_owned(),
            })
            .expect("queue navigation");
        commands.send(Command::Close).expect("queue close");
        thread::sleep(Duration::from_millis(120));
        assert!(
            !finished.load(Ordering::Acquire),
            "transport must keep listening until the authenticated hello arrives"
        );

        let mut socket = TcpStream::connect(address).expect("connect child socket");
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set socket read timeout");
        let hello = serde_json::to_vec(&Event::Hello {
            schema_version: 2,
            token: "test-auth-token".to_owned(),
            process_id: 42,
        })
        .expect("encode hello");
        socket.write_all(&hello).expect("write hello");
        socket.write_all(b"\n").expect("terminate hello");

        let mut response = Vec::new();
        BufReader::new(socket)
            .read_until(b'\n', &mut response)
            .expect("read deferred close");
        assert!(matches!(
            serde_json::from_slice::<Command>(&response[..response.len() - 1]),
            Ok(Command::Close)
        ));
        assert!(worker.join().expect("join transport").is_ok());
    }
}
