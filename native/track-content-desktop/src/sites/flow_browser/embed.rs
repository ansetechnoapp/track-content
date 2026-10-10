//! Owns a CEF component created via SetAsChild; never reparents a Chrome window.
#[path = "../../../browser-runtime/src/protocol.rs"]
pub(super) mod protocol;
use super::windows::{self, BrowserProcess};
use eframe::egui;
use protocol::{Bounds, Command, Config, Event, MAX_MESSAGE};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    os::windows::process::CommandExt,
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        HiDpi::GetDpiForWindow,
        WindowsAndMessaging::{GetClientRect, GetParent, GetWindowThreadProcessId, IsWindow},
    },
};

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
            && GetParent(window) == parent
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

pub(super) struct Component {
    pub process: BrowserProcess,
    pub executable: PathBuf,
    pub window: Option<HWND>,
    pub parent: HWND,
    pub page: String,
    sender: mpsc::SyncSender<Command>,
    events: mpsc::Receiver<Event>,
    _config_file: ConfigFile,
    last_bounds: Bounds,
    visible: bool,
}

// Own this file as soon as it is created, including all startup failure paths.
struct ConfigFile(PathBuf);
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
        parent: HWND,
        rect: egui::Rect,
        pixels_per_point: f32,
        profile: PathBuf,
        url: String,
        controlled: bool,
    ) -> Result<Self, String> {
        let executable = executable()?;
        let bounds = bounds(parent, rect, pixels_per_point)?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let config = Config {
            schema_version: 1,
            parent_window: parent as u64,
            parent_process_id: std::process::id(),
            bounds,
            url,
            profile: profile.clone(),
            port: listener.local_addr().map_err(|e| e.to_string())?.port(),
            token: token.clone(),
            controlled,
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
            .map_err(|e| e.to_string())?;
        let process = BrowserProcess::open(child.id(), &executable)?
            .ok_or("Le composant Chromium s’est fermé au lancement.")?;
        let (sender, commands) = mpsc::sync_channel(16);
        let (notify, events) = mpsc::channel();
        let pid = process.pid;
        std::thread::spawn(move || {
            if let Err(message) = communicate(listener, token, pid, commands, &notify) {
                let _ = notify.send(Event::Error { message });
            }
        });
        Ok(Self {
            process,
            executable,
            window: None,
            parent,
            page: String::new(),
            sender,
            events,
            _config_file: config_file,
            last_bounds: bounds,
            visible: true,
        })
    }

    pub fn send(&self, command: Command) -> Result<(), String> {
        self.sender
            .try_send(command)
            .map_err(|_| "Le navigateur traite déjà une commande; réessaie dans un instant.".into())
    }

    pub fn poll(&mut self) -> Result<(), String> {
        for event in self.events.try_iter().take(128) {
            match event {
                Event::Created { window } => {
                    let window = window as HWND;
                    if !embedded(window, self.parent, self.process.pid) {
                        return Err("CEF n’a pas créé sa vue dans le panneau du logiciel.".into());
                    }
                    self.window = Some(window);
                }
                Event::Page { url } => self.page = url,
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
            bounds(self.parent, rect, pixels_per_point)?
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
            if !embedded(window, self.parent, self.process.pid) {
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
    pid: u32,
    commands: mpsc::Receiver<Command>,
    events: &mpsc::Sender<Event>,
) -> Result<(), String> {
    let started = Instant::now();
    let mut pending = Vec::new();
    let mut socket = loop {
        match commands.try_recv() {
            Ok(Command::Close) | Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
            Ok(command) => {
                if pending.len() >= 16 {
                    return Err("Trop de commandes au démarrage CEF.".into());
                }
                pending.push(command);
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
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
                if matches!(serde_json::from_slice::<Event>(&hello),Ok(Event::Hello { schema_version:1,token:ref proof,process_id }) if proof == &token && process_id == pid)
                {
                    break candidate;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.to_string()),
        }
        if started.elapsed() > Duration::from_secs(30) {
            return Err("Le composant Chromium ne répond pas au logiciel.".into());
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
        loop {
            match commands.try_recv() {
                Ok(command) => write_command(&mut socket, &command)?,
                Err(mpsc::TryRecvError::Disconnected) => return Ok(()),
                Err(mpsc::TryRecvError::Empty) => break,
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
