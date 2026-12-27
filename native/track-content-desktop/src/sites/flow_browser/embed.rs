//! Owns the authenticated CEF component and its child viewport; no external browser.
#[path = "browser_job.rs"]
mod browser_job;
#[path = "../../../browser-runtime/src/protocol.rs"]
pub(crate) mod protocol;
use super::page_recovery::StartupPage;
use super::windows;
use crate::host_window::HostRect;
use protocol::{
    Bounds, Command, Config, DipRect, Event, MAX_MESSAGE, MAX_PAGES, PageId, StartupRestore,
    SurfacePolicy,
};
use protocol::{PROTOCOL_VERSION, PresentationPhase};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    cell::Cell,
    collections::{HashMap, VecDeque},
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, RECT},
    System::Threading::{
        CREATE_SUSPENDED, GetCurrentThreadId, OpenProcess, PROCESS_TERMINATE, TerminateProcess,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            EnableWindow, GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, VK_LBUTTON,
            VK_MBUTTON, VK_RBUTTON,
        },
        WindowsAndMessaging::{
            GetClientRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
        },
    },
};

const MAX_QUEUED_EVENTS: usize = 256;
const MAX_SURFACE_EVENTS: usize = 64;
/// Au-delà, la fenêtre ne répond plus : rejouer ces frappes surprendrait.
const MAX_PENDING_SHELL_SHORTCUTS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NonFatalPageRejection {
    /// Faux positif interne (popup/onglet d’extension ou slot déjà attribué).
    Silent,
    /// Vrai refus sur une page isolée : la session reste ouverte et un avis discret remonte.
    Notice,
}

/// Classe un refus portant sur une seule page sans fermer toute la session navigateur.
fn classify_non_fatal_page_rejection(message: &str) -> Option<NonFatalPageRejection> {
    let trimmed = message.trim();
    if trimmed.starts_with("Index de restauration CEF dupliqué ou inattendu")
        || trimmed.starts_with("Page de restauration CEF inattendue")
    {
        Some(NonFatalPageRejection::Silent)
    } else if trimmed.starts_with("La page Chromium a un contexte de session inconnu")
        || trimmed.starts_with("Adresse refusée dans la restauration des pages CEF")
    {
        Some(NonFatalPageRejection::Notice)
    } else {
        None
    }
}

fn preserve_surface_event(event: &Event) -> bool {
    matches!(
        event,
        Event::NavigationBlocked { .. }
            | Event::PopupBlocked { .. }
            | Event::DownloadStarted { .. }
            | Event::DownloadRejected { .. }
            | Event::DownloadCompleted { .. }
            | Event::OffscreenRendererAuthorizationResult { .. }
    )
}

pub(super) fn queue_surface_event(events: &mut VecDeque<Event>, event: Event) {
    if let Event::NavigationState { page_id, .. } = &event {
        events.retain(|queued| {
            !matches!(queued, Event::NavigationState { page_id: queued_id, .. } if queued_id == page_id)
        });
    }
    if events.len() >= MAX_SURFACE_EVENTS {
        if let Some(index) = events
            .iter()
            .position(|queued| !preserve_surface_event(queued))
        {
            events.remove(index);
        } else if !preserve_surface_event(&event) {
            return;
        }
    }
    events.push_back(event);
}
const STARTUP_IPC_TIMEOUT: Duration = Duration::from_secs(90);

fn authenticated_hello_matches(
    schema_version: u32,
    received_token: &str,
    process_id: u32,
    expected_token: &str,
    expected_pid: u32,
) -> bool {
    schema_version == PROTOCOL_VERSION
        && received_token == expected_token
        && process_id == expected_pid
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RuntimeIdentity {
    pub root: PathBuf,
    pub cef: String,
    pub chromium: String,
    pub protocol_version: u32,
    /// Read from the runtime manifest, but kept out of the shared session
    /// record so older Desktop builds can still deserialize that record.
    #[serde(default, skip_serializing)]
    pub offscreen_renderer: bool,
    pub hashes: std::collections::BTreeMap<String, String>,
}

static RUNTIME_IDENTITY: std::sync::OnceLock<Result<RuntimeIdentity, String>> =
    std::sync::OnceLock::new();
static RUNTIME_VALIDATION_REQUESTED: AtomicBool = AtomicBool::new(false);

fn hash_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path)
        .map_err(|error| format!("Fichier du runtime navigateur inaccessible : {error}"))?;
    let mut hash = Sha256::new();
    let mut buffer = [0; 128 * 1024];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("Lecture du runtime navigateur impossible : {error}"))?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn validate_runtime(root: &Path) -> Result<RuntimeIdentity, String> {
    let manifest_path = root.join("runtime.json");
    let bytes = fs::read(&manifest_path)
        .map_err(|error| format!("Manifeste runtime.json absent ou illisible : {error}"))?;
    if bytes.len() > 64 * 1024 {
        return Err("Manifeste runtime.json trop volumineux.".into());
    }
    let manifest: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Manifeste runtime.json invalide : {error}"))?;
    let protocol_version = manifest
        .get("protocol_version")
        .and_then(serde_json::Value::as_u64)
        .and_then(|value| u32::try_from(value).ok());
    let cef = manifest.get("cef").and_then(serde_json::Value::as_str);
    let chromium = manifest.get("chromium").and_then(serde_json::Value::as_str);
    let offscreen_renderer = manifest
        .get("offscreen_renderer")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false);
    let codec_distribution = manifest
        .get("cef_distribution")
        .and_then(serde_json::Value::as_str);
    let files = manifest.get("files").and_then(serde_json::Value::as_object);
    if manifest
        .get("schema_version")
        .and_then(serde_json::Value::as_u64)
        != Some(2)
        || protocol_version != Some(PROTOCOL_VERSION)
        || cef != Some("154.0.34")
        || chromium != Some("154.0.8037.98")
        || manifest
            .get("architecture")
            .and_then(serde_json::Value::as_str)
            != Some("x64")
        || manifest.get("sandbox").and_then(serde_json::Value::as_str) != Some("cef_bootstrap")
        || manifest
            .get("proprietary_codecs")
            .and_then(serde_json::Value::as_bool)
            != Some(true)
        || manifest
            .get("ffmpeg_branding")
            .and_then(serde_json::Value::as_str)
            != Some("Chrome")
        || !codec_distribution.is_some_and(|distribution| {
            distribution.starts_with(
                "cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal",
            )
        })
    {
        return Err(format!(
            "Runtime CEF incompatible ou sans codecs H.264/AAC : manifeste {}, protocole attendu {}, CEF 154.0.34 / Chromium 154.0.8037.98.",
            manifest_path.display(),
            PROTOCOL_VERSION
        ));
    }
    let files = files.ok_or("Le manifeste du runtime ne contient pas ses empreintes.")?;
    let mut hashes = std::collections::BTreeMap::new();
    for name in [
        "track-content-browser.exe",
        "track-content-browser.dll",
        "libcef.dll",
    ] {
        let expected = files
            .get(name)
            .and_then(serde_json::Value::as_str)
            .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .ok_or_else(|| format!("Empreinte {name} absente du manifeste CEF."))?;
        let verification_started = Instant::now();
        let actual = hash_file(&root.join(name))?;
        eprintln!(
            "[cef-runtime-validation] file={name} elapsed_ms={} matched={}",
            verification_started.elapsed().as_millis(),
            actual.eq_ignore_ascii_case(expected)
        );
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!(
                "Empreinte runtime CEF incorrecte pour {name} : le bundle est incomplet ou mélangé."
            ));
        }
        hashes.insert(name.to_owned(), actual);
    }
    Ok(RuntimeIdentity {
        root: root.canonicalize().unwrap_or_else(|_| root.to_path_buf()),
        cef: cef.unwrap_or_default().to_owned(),
        chromium: chromium.unwrap_or_default().to_owned(),
        protocol_version: protocol_version.unwrap_or_default(),
        offscreen_renderer,
        hashes,
    })
}

pub(super) fn runtime_identity() -> Result<&'static RuntimeIdentity, String> {
    RUNTIME_IDENTITY
        .get_or_init(|| {
            let executable = std::env::current_exe().map_err(|error| error.to_string())?;
            let directory = executable.parent().ok_or("Dossier du logiciel introuvable.")?;
            // Published bundles must load their own runtime, even for debug
            // builds located inside the repository. Never fall back to mutable
            // development files when a bundle is incomplete or incompatible.
            if directory.join("bundle.json").is_file() {
                return validate_runtime(&directory.join("runtime/cef/154.0.34"));
            }
            let source_runtime = executable
                .ancestors()
                .find(|ancestor| ancestor.join("browser-runtime/Cargo.toml").is_file())
                .map(|ancestor| ancestor.join("runtime/cef/154.0.34"));
            let mut roots = Vec::new();
            // A development binary can outlive a runtime rebuild. Prefer the
            // repository runtime so stale target/debug copies cannot mask it.
            if cfg!(debug_assertions) {
                roots.extend(source_runtime.iter().cloned());
            }
            roots.push(
                executable
                    .parent()
                    .ok_or("Dossier du logiciel introuvable.")?
                    .join("runtime/cef/154.0.34"),
            );
            if let Ok(distribution) = crate::script_bridge::distribution_root(&executable) {
                roots.push(distribution.join("runtime/cef/154.0.34"));
            }
            if !cfg!(debug_assertions) {
                roots.extend(source_runtime);
            }
            for root in roots {
                if root.join("track-content-browser.exe").is_file() {
                    return validate_runtime(&root);
                }
            }
            Err("Le runtime CEF 154 compatible est absent près du logiciel. Construis et publie le bundle navigateur avec browser-runtime/build.mjs.".into())
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Start the first CEF integrity check off the UI thread. `libcef.dll` can be
/// hundreds of MiB, so synchronously hashing it while opening a surface can
/// starve the shell and its live-agent heartbeat long enough to expire the session.
pub(super) fn request_runtime_validation() {
    if RUNTIME_IDENTITY.get().is_some()
        || RUNTIME_VALIDATION_REQUESTED
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
    {
        return;
    }
    if thread::Builder::new()
        .name("cef-runtime-validation".into())
        .spawn(|| {
            let _ = runtime_identity();
        })
        .is_err()
    {
        RUNTIME_VALIDATION_REQUESTED.store(false, Ordering::Release);
    }
}

/// Read the completed verification without starting the potentially expensive
/// SHA-256 pass. UI state collection must never hash the CEF DLL on its thread.
pub(super) fn verified_runtime_identity() -> Option<&'static RuntimeIdentity> {
    RUNTIME_IDENTITY.get()?.as_ref().ok()
}

pub(super) fn runtime_identity_validation() -> &'static str {
    match RUNTIME_IDENTITY.get() {
        None => "pending",
        Some(Ok(_)) => "verified",
        Some(Err(_)) => "failed",
    }
}

pub(super) fn executable() -> Result<PathBuf, String> {
    let runtime = runtime_identity()?;
    let helper = runtime.root.join("track-content-browser.exe");
    if !runtime.root.join("icudtl.dat").is_file() || !runtime.root.join("resources.pak").is_file() {
        return Err(
            "Le bundle CEF validé ne contient pas les ressources Chromium requises.".into(),
        );
    }
    helper.canonicalize().map_err(|error| error.to_string())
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

fn bounds(
    parent: HWND,
    rect: HostRect,
    pixels_per_point: f32,
    local_tools_menu_open: bool,
    popup_rect: Option<HostRect>,
    trigger_rect: Option<HostRect>,
) -> Result<Bounds, String> {
    let mut client = RECT::default();
    // Host positions are logical points. CEF's Views bounds are DIPs, while the
    // native child HWND must line up with the host viewport in parent pixels.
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
    let left = (rect.left * pixels_per_point)
        .round()
        .clamp(0.0, client.right as f32);
    let top = (rect.top * pixels_per_point)
        .round()
        .clamp(0.0, client.bottom as f32);
    let right = (rect.right() * pixels_per_point)
        .round()
        .clamp(left, client.right as f32);
    let bottom = (rect.bottom() * pixels_per_point)
        .round()
        .clamp(top, client.bottom as f32);
    let viewport_rect = HostRect::from_min_max(
        left / pixels_per_point,
        top / pixels_per_point,
        right / pixels_per_point,
        bottom / pixels_per_point,
    );
    let occlusion = popup_rect.and_then(|popup| {
        let overlap = viewport_rect.intersect(popup);
        if !overlap.is_positive() {
            return None;
        }
        Some(DipRect {
            x: (((overlap.left - viewport_rect.left) * pixels_per_point) / scale).round() as i32,
            y: (((overlap.top - viewport_rect.top) * pixels_per_point) / scale).round() as i32,
            width: (((overlap.width * pixels_per_point) / scale).round() as i32).max(1),
            height: (((overlap.height * pixels_per_point) / scale).round() as i32).max(1),
        })
    });
    let trigger_rect = trigger_rect.and_then(|trigger| {
        let left = (trigger.left * pixels_per_point)
            .round()
            .clamp(0.0, client.right as f32);
        let top = (trigger.top * pixels_per_point)
            .round()
            .clamp(0.0, client.bottom as f32);
        let right = (trigger.right() * pixels_per_point)
            .round()
            .clamp(left, client.right as f32);
        let bottom = (trigger.bottom() * pixels_per_point)
            .round()
            .clamp(top, client.bottom as f32);
        (right > left && bottom > top).then_some(DipRect {
            x: (left / scale).round() as i32,
            y: (top / scale).round() as i32,
            width: ((right - left) / scale).round().max(1.0) as i32,
            height: ((bottom - top) / scale).round().max(1.0) as i32,
        })
    });
    Ok(Bounds {
        x: (left / scale).round() as i32,
        y: (top / scale).round() as i32,
        width: ((right - left) / scale).round().max(1.0) as i32,
        height: ((bottom - top) / scale).round().max(1.0) as i32,
        occlusion,
        local_tools_menu_open,
        trigger_rect,
    })
}

pub(super) fn initial_bounds(
    parent: HWND,
    rect: HostRect,
    pixels_per_point: f32,
) -> Result<Bounds, String> {
    bounds(parent, rect, pixels_per_point, false, None, None)
}

pub(super) fn initial_window_bounds(parent: HWND) -> Result<Bounds, String> {
    let mut client = RECT::default();
    let dpi = unsafe { GetDpiForWindow(parent) };
    if dpi == 0 || unsafe { GetClientRect(parent, &mut client) } == 0 {
        return Err(windows::last_error(
            "Dimensions initiales de la fenêtre navigateur indisponibles",
        ));
    }
    let scale = dpi as f32 / 96.0;
    let width = (client.right.max(1) as f32 / scale).round().max(1.0) as i32;
    let height = (client.bottom.max(1) as f32 / scale).round().max(1.0) as i32;
    Ok(Bounds {
        x: 0,
        y: 0,
        width,
        height,
        occlusion: None,
        local_tools_menu_open: false,
        trigger_rect: None,
    })
}

pub(super) struct Component {
    pub pid: u32,
    pub window: Option<usize>,
    window_page_id: Option<PageId>,
    closing_window_page_id: Option<PageId>,
    pub parent: usize,
    local_tools_menu_capture_owned: Cell<bool>,
    local_tools_menu_capture_release_error_reported: Cell<bool>,
    pub alive: Arc<AtomicBool>,
    ipc_connected: Arc<AtomicBool>,
    pub page: String,
    pages: Vec<PageInfo>,
    /// PNG base64 par clé, limités aux icônes des pages présentes.
    favicons: Arc<HashMap<String, String>>,
    notice: Option<String>,
    capture_locked: bool,
    /// Thème déjà appliqué par le moteur (`light` ou `dark`, vide sans thème imposé).
    appearance: &'static str,
    /// Raccourcis globaux frappés dans une page, à rendre au Shell.
    shell_shortcuts: VecDeque<String>,
    active_page_id: Option<PageId>,
    sender: mpsc::SyncSender<Command>,
    events: mpsc::Receiver<Event>,
    bookmark_operation_results: VecDeque<BookmarkOperationResult>,
    surface_events: VecDeque<Event>,
    restore_plan: Option<(Vec<StartupPage>, usize)>,
    restore_sent: bool,
    restore_pending: bool,
    last_bounds: Bounds,
    visible: bool,
    presentation_revision: u64,
    presentation_phase: PresentationPhase,
    presentation_preparing_since: Option<Instant>,
    presentation_error: Option<String>,
    presentation_error_reported: bool,
    last_presentation_request: Instant,
    #[cfg(test)]
    attempt_log_directory: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::sites) struct PageInfo {
    pub id: PageId,
    pub title: String,
    pub url: String,
    pub session_id: String,
    pub target_id: Option<String>,
    pub discarded: bool,
    pub detached: bool,
    pub favicon_key: Option<String>,
}

#[derive(Clone, Debug)]
pub(in crate::sites) struct BookmarkOperationResult {
    pub request_id: String,
    pub item_id: Option<String>,
    pub error: Option<String>,
}

fn should_accept_destroyed_closing_window(
    window_page_id: Option<PageId>,
    closing_window_page_id: Option<PageId>,
    window_still_exists: bool,
) -> bool {
    !window_still_exists
        && closing_window_page_id.is_some()
        && closing_window_page_id == window_page_id
}

fn build_restore_commands(pages: Vec<StartupPage>, active_index: usize) -> Vec<Command> {
    let mut commands = Vec::with_capacity(pages.len());
    commands.push(Command::BeginRestore {
        active_index,
        page_count: pages.len(),
    });
    for (restore_index, page) in pages.into_iter().enumerate() {
        if restore_index == active_index {
            continue;
        }
        commands.push(Command::RestorePage {
            url: page.state.url,
            session_id: page.state.session_id,
            restore_index,
            title: page.state.title,
            load: page.load,
        });
    }
    commands
}

/// Met à jour un onglet mis en veille : efface toute cible CDP périmée et
/// préserve l’URL et le titre déjà connus si l’événement en omet un champ.
fn apply_page_discarded_event(
    pages: &mut Vec<PageInfo>,
    page_id: PageId,
    session_id: String,
    url: String,
    title: String,
) {
    if let Some(page) = pages.iter_mut().find(|page| page.id == page_id) {
        page.session_id = session_id;
        if !url.trim().is_empty() {
            page.url = url;
        }
        if !title.trim().is_empty() {
            page.title = title;
        }
        page.target_id = None;
        page.discarded = true;
    } else {
        pages.push(PageInfo {
            id: page_id,
            session_id,
            url,
            title,
            target_id: None,
            discarded: true,
            ..PageInfo::default()
        });
    }
}

/// Met à jour les métadonnées d’une page active sans jamais écraser une URL
/// déjà connue par une chaîne vide ou `about:blank` lors d’un réveil.
fn apply_page_metadata_event(
    pages: &mut Vec<PageInfo>,
    page_id: PageId,
    session_id: String,
    title: String,
    url: String,
) {
    if let Some(page) = pages.iter_mut().find(|page| page.id == page_id) {
        if !title.is_empty() {
            page.title = title;
        } else if url == "about:blank" && page.title.is_empty() {
            page.title = "Nouvel onglet".to_owned();
        }
        let incoming = url.trim();
        let keep_existing_url = incoming.is_empty()
            || (incoming == "about:blank"
                && !page.url.trim().is_empty()
                && page.url.trim() != "about:blank");
        if !keep_existing_url {
            page.url = url;
        }
        page.session_id = session_id;
        page.discarded = false;
    } else {
        pages.push(PageInfo {
            id: page_id,
            session_id,
            title: if title.is_empty() && url == "about:blank" {
                "Nouvel onglet".to_owned()
            } else {
                title
            },
            url,
            ..PageInfo::default()
        });
    }
}

/// Associe une icône à sa page et oublie celles qui ne servent plus.
fn apply_favicon(
    pages: &mut [PageInfo],
    favicons: &mut HashMap<String, String>,
    page_id: PageId,
    favicon_key: Option<String>,
    png_base64: Option<String>,
) {
    let Some(page) = pages.iter_mut().find(|page| page.id == page_id) else {
        return;
    };
    page.favicon_key.clone_from(&favicon_key);
    if let (Some(key), Some(png)) = (favicon_key, png_base64) {
        favicons.insert(key, png);
    }
    favicons.retain(|key, _| {
        pages
            .iter()
            .any(|page| page.favicon_key.as_ref() == Some(key))
    });
}

// Own the config file and job handle through root-process supervision. Dropping
// the Component UI object alone must not close the job before its grace path.
pub(super) struct ConfigFile {
    path: PathBuf,
    _job: Option<browser_job::BrowserJob>,
}
impl Drop for ConfigFile {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            eprintln!("Configuration CEF conservée : {error}");
        }
    }
}

impl Component {
    /// Réactive la fenêtre parente si un dialogue modal Chromium (ex. installation
    /// d’extension) l’a laissée désactivée pendant une transition ou une fermeture.
    pub fn ensure_parent_enabled(&self) {
        let parent = self.parent as HWND;
        // SAFETY: `parent` was verified as the owner HWND when this component started.
        unsafe {
            if !parent.is_null() && IsWindow(parent) != 0 {
                let _ = EnableWindow(parent, 1);
            }
        }
    }

    /// Met fin à un processus CEF vérifié bloqué en fermeture après demande explicite
    /// de relance utilisateur, et libère la fenêtre parente.
    pub fn force_terminate_and_release_parent(&mut self, expected_executable: Option<&Path>) -> bool {
        self.set_local_tools_menu_mouse_capture(false);
        self.ensure_parent_enabled();
        let _ = self.sender.try_send(Command::Close);
        let exe_path = expected_executable
            .map(Path::to_path_buf)
            .or_else(|| executable().ok());
        let verified_alive = exe_path.as_deref().is_some_and(|exe| {
            matches!(
                windows::BrowserProcess::open(self.pid, exe),
                Ok(Some(process)) if process.is_alive().unwrap_or(false)
            )
        });
        let mut terminated = false;
        if verified_alive && self.pid != 0 {
            // SAFETY: The PID and executable image were just verified above.
            let handle = unsafe { OpenProcess(PROCESS_TERMINATE, 0, self.pid) };
            if !handle.is_null() {
                terminated = unsafe { TerminateProcess(handle, 1) } != 0;
                unsafe {
                    CloseHandle(handle);
                }
            }
        }
        self.alive.store(false, Ordering::Release);
        self.window = None;
        self.ensure_parent_enabled();
        terminated
    }

    pub fn set_local_tools_menu_mouse_capture(&self, capture: bool) {
        let parent = self.parent as HWND;
        // SAFETY: The parent HWND was verified when this component started.
        // This is called by the shell thread that owns the parent window.
        unsafe {
            if capture {
                if GetCapture() != parent {
                    self.local_tools_menu_capture_owned.set(false);
                    SetCapture(parent);
                    let acquired = GetCapture() == parent;
                    self.local_tools_menu_capture_owned.set(acquired);
                    if acquired {
                        self.local_tools_menu_capture_release_error_reported
                            .set(false);
                    }
                }
            } else if self.local_tools_menu_capture_owned.get() {
                if GetCapture() != parent {
                    self.local_tools_menu_capture_owned.set(false);
                    self.local_tools_menu_capture_release_error_reported
                        .set(false);
                } else if [VK_LBUTTON, VK_MBUTTON, VK_RBUTTON]
                    .into_iter()
                    .any(|key| GetAsyncKeyState(key as i32) < 0)
                {
                    // Keep the outside click's button-up routed to the shell too.
                } else {
                    let released = ReleaseCapture() != 0;
                    let still_captured = GetCapture() == parent;
                    self.local_tools_menu_capture_owned
                        .set(!released && still_captured);
                    if released || !still_captured {
                        self.local_tools_menu_capture_release_error_reported
                            .set(false);
                    } else if !self
                        .local_tools_menu_capture_release_error_reported
                        .replace(true)
                    {
                        eprintln!(
                            "ReleaseCapture a échoué; la capture reste attribuée à la fenêtre shell"
                        );
                    }
                }
            }
        }
    }

    pub fn requested_bounds(&self) -> Bounds {
        self.last_bounds
    }

    #[allow(clippy::too_many_arguments)]
    pub fn start_with_surface_policy(
        parent_window: u64,
        bounds: Bounds,
        profile: PathBuf,
        url: String,
        initial_session_id: String,
        session_ids: Vec<String>,
        controlled: bool,
        restore_plan: Option<(Vec<StartupPage>, usize)>,
        surface_policy: Option<SurfacePolicy>,
        appearance: &'static str,
        shared_extension_dirs: Vec<PathBuf>,
    ) -> Result<(Self, std::process::Child, PathBuf, ConfigFile), String> {
        Self::start_with_options(
            parent_window,
            bounds,
            profile,
            url,
            initial_session_id,
            session_ids,
            controlled,
            restore_plan,
            false,
            surface_policy,
            false,
            appearance,
            shared_extension_dirs,
        )
    }

    pub fn start_for_surface(
        parent_window: u64,
        bounds: Bounds,
        profile: PathBuf,
        url: String,
        surface_policy: SurfacePolicy,
        offscreen_renderer_enabled: bool,
    ) -> Result<(Self, std::process::Child, PathBuf, ConfigFile), String> {
        Self::start_with_options(
            parent_window,
            bounds,
            profile,
            url,
            "default".to_owned(),
            vec!["default".to_owned()],
            true,
            None,
            true,
            Some(surface_policy),
            offscreen_renderer_enabled,
            // Le thème du Shell ne doit jamais changer les images rendues.
            "",
            Vec::new(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn start_with_options(
        parent_window: u64,
        bounds: Bounds,
        profile: PathBuf,
        url: String,
        initial_session_id: String,
        session_ids: Vec<String>,
        controlled: bool,
        restore_plan: Option<(Vec<StartupPage>, usize)>,
        hide_chrome: bool,
        surface_policy: Option<SurfacePolicy>,
        offscreen_renderer_enabled: bool,
        appearance: &'static str,
        shared_extension_dirs: Vec<PathBuf>,
    ) -> Result<(Self, std::process::Child, PathBuf, ConfigFile), String> {
        let executable = executable()?;
        let attempt_log_directory = new_attempt_log_directory(&profile)?;
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let token = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let config = Config {
            schema_version: PROTOCOL_VERSION,
            parent_window,
            parent_process_id: std::process::id(),
            bounds,
            url,
            profile: profile.clone(),
            log_file: attempt_log_directory.join("cef.log"),
            port: listener.local_addr().map_err(|e| e.to_string())?.port(),
            token: token.clone(),
            controlled,
            session_id: initial_session_id,
            session_ids,
            max_active_renderers: Some(6),
            startup_restore: restore_plan
                .as_ref()
                .filter(|(pages, active_index)| {
                    (2..=MAX_PAGES).contains(&pages.len()) && *active_index < pages.len()
                })
                .map(|(pages, active_index)| StartupRestore {
                    page_count: pages.len(),
                    active_index: *active_index,
                }),
            hide_chrome,
            offscreen_renderer_enabled,
            surface_policy,
            appearance: appearance.to_owned(),
            shared_extension_dirs,
        };
        let config_path = profile.join(format!("component-{}.json", uuid::Uuid::new_v4()));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&config_path)
            .map_err(|e| e.to_string())?;
        let mut config_file = ConfigFile {
            path: config_path.clone(),
            _job: None,
        };
        serde_json::to_writer(&mut file, &config).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let job = browser_job::BrowserJob::create()?;
        let log =
            File::create(attempt_log_directory.join("component.log")).map_err(|e| e.to_string())?;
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
        let mut child = crate::system_command::background_command_with_creation_flags(
            &executable,
            CREATE_SUSPENDED,
        )
        .arg(format!("--track-browser-config={}", config_path.display()))
        .current_dir(
            executable
                .parent()
                .ok_or("Runtime navigateur introuvable.")?,
        )
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(log)
        .spawn()
        .map_err(|e| {
            alive.store(false, Ordering::Release);
            let _ = sender.try_send(Command::Close);
            e.to_string()
        })?;
        let pid = child.id();
        if let Err(error) = job.assign_child(&child) {
            return Err(browser_job::terminate_spawned_child(
                &mut child, &alive, error,
            ));
        }
        // Publish the identity before the helper is resumed. The listener thread
        // is already accepting connections, so it must never observe a live helper
        // while the expected PID is still zero.
        expected_pid.store(pid, Ordering::Release);
        if let Err(error) = job.resume_initial_thread(&child) {
            return Err(browser_job::terminate_spawned_child(
                &mut child, &alive, error,
            ));
        }
        if let Err(error) = job.duplicate_into_child(&child) {
            return Err(browser_job::terminate_spawned_child(
                &mut child, &alive, error,
            ));
        }
        config_file._job = Some(job);
        Ok((
            Self {
                pid,
                window: None,
                window_page_id: None,
                closing_window_page_id: None,
                parent: parent_window as usize,
                local_tools_menu_capture_owned: Cell::new(false),
                local_tools_menu_capture_release_error_reported: Cell::new(false),
                alive,
                ipc_connected,
                page: String::new(),
                pages: Vec::new(),
                favicons: Arc::default(),
                notice: None,
                capture_locked: false,
                appearance,
                shell_shortcuts: VecDeque::new(),
                active_page_id: None,
                sender,
                events,
                bookmark_operation_results: VecDeque::new(),
                surface_events: VecDeque::new(),
                restore_plan,
                restore_sent: false,
                restore_pending: false,
                last_bounds: bounds,
                // The runtime also starts hidden. Only a Bounds command from
                // the adopting GUI may expose it in the current viewport.
                visible: false,
                presentation_revision: 0,
                presentation_phase: PresentationPhase::Hidden,
                presentation_preparing_since: None,
                presentation_error: None,
                presentation_error_reported: false,
                last_presentation_request: Instant::now(),
                #[cfg(test)]
                attempt_log_directory,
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
        self.ensure_parent_enabled();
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
            folder_title: request.folder_title.clone(),
        };
        match self.sender.try_send(command) {
            Ok(()) => Ok(true),
            Err(mpsc::TrySendError::Full(_)) => Ok(false),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                Err("Le canal de commande du navigateur CEF est fermé.".into())
            }
        }
    }

    pub fn ensure_site_content_folder(
        &self,
        page_id: PageId,
        request_id: String,
    ) -> Result<bool, String> {
        let command = Command::EnsureSiteContentFolder {
            page_id,
            request_id,
        };
        match self.sender.try_send(command) {
            Ok(()) => Ok(true),
            Err(mpsc::TrySendError::Full(_)) => Ok(false),
            Err(mpsc::TrySendError::Disconnected(_)) => {
                Err("Le canal de commande du navigateur CEF est fermé.".into())
            }
        }
    }

    pub fn take_bookmark_operation_results(&mut self) -> Vec<BookmarkOperationResult> {
        self.bookmark_operation_results.drain(..).collect()
    }

    pub fn take_surface_events(&mut self) -> Vec<Event> {
        self.surface_events.drain(..).collect()
    }

    pub fn favicons(&self) -> &Arc<HashMap<String, String>> {
        &self.favicons
    }

    /// Refus expliqué par le runtime; la session reste utilisable.
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    /// Applique le verrou des onglets aux raccourcis natifs de Chromium. Une file
    /// pleine laisse l’ancienne valeur : l’appel suivant réessaie.
    pub fn sync_capture_lock(&mut self, locked: bool) {
        if self.capture_locked != locked && self.send(Command::SetCaptureLock { locked }).is_ok() {
            self.capture_locked = locked;
        }
    }

    /// Recolore Chromium et ses pages ouvertes; même reprise que le verrou ci-dessus.
    pub fn sync_appearance(&mut self, appearance: &'static str) {
        if self.appearance != appearance
            && self
                .send(Command::SetAppearance {
                    appearance: appearance.to_owned(),
                })
                .is_ok()
        {
            self.appearance = appearance;
        }
    }

    pub fn take_shell_shortcuts(&mut self) -> VecDeque<String> {
        std::mem::take(&mut self.shell_shortcuts)
    }

    pub fn pages(&self) -> &[PageInfo] {
        &self.pages
    }

    pub fn active_page_id(&self) -> Option<PageId> {
        self.active_page_id
    }

    /// Vrai dès le lancement s’il y a des onglets à rouvrir : une page demandée avant la
    /// première prendrait la place de l’un d’eux, et le moteur s’arrêterait.
    pub fn restore_pending(&self) -> bool {
        self.restore_pending
            || self
                .restore_plan
                .as_ref()
                .is_some_and(|(pages, _)| pages.len() > 1)
    }

    pub fn new_page(&mut self, session_id: &str) -> Result<(), String> {
        if self.pages.len() >= MAX_PAGES {
            return Err("Le navigateur est limité à 32 pages ouvertes.".into());
        }
        self.send(Command::NewPage {
            session_id: session_id.to_owned(),
        })
    }

    /// `background` : la page se charge sans remplacer celle qui est affichée.
    pub fn open_url_in_session(
        &mut self,
        url: &str,
        session_id: &str,
        background: bool,
    ) -> Result<(), String> {
        if self.pages.len() >= MAX_PAGES {
            return Err("Le navigateur est limité à 32 pages ouvertes.".into());
        }
        self.send(Command::OpenUrlInSession {
            url: url.to_owned(),
            session_id: session_id.to_owned(),
            background,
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
        if self.window_page_id == Some(page_id) {
            self.closing_window_page_id = Some(page_id);
        }
        self.send(Command::ClosePage { page_id })
    }

    pub fn discard_page(&mut self, page_id: PageId) -> Result<(), String> {
        self.send(Command::DiscardPage { page_id })
    }

    pub fn detach_page(&mut self, page_id: PageId) -> Result<(), String> {
        if self.window_page_id == Some(page_id) {
            self.closing_window_page_id = Some(page_id);
        }
        self.send(Command::DetachPage { page_id })
    }

    pub fn reattach_page(&mut self, page_id: PageId) -> Result<(), String> {
        self.send(Command::ReattachPage { page_id })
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
                    self.window_page_id = Some(page_id);
                    self.closing_window_page_id = None;
                    if !self.restore_sent {
                        // Mark the plan before queuing its commands. A later Created
                        // event must not restart a restore that the host is processing.
                        self.restore_sent = true;
                        if let Some((pages, active_index)) = self.restore_plan.take() {
                            if pages.len() > 1 {
                                // Set this before queuing commands: CEF can finish a
                                // small restore before the next poll drains events.
                                self.restore_pending = true;
                                for command in build_restore_commands(pages, active_index) {
                                    self.send(command)?;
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
                    if let Some(page) = self.pages.iter_mut().find(|page| page.id == page_id) {
                        page.discarded = false;
                    }
                    self.active_page_id = Some(page_id);
                    self.page = self
                        .pages
                        .iter()
                        .find(|page| page.id == page_id)
                        .map(|page| page.url.clone())
                        .unwrap_or_default();
                }
                Event::PageTarget {
                    page_id,
                    target_id,
                    session_id,
                } => {
                    if let Some(page) = self.pages.iter_mut().find(|page| page.id == page_id) {
                        page.session_id = session_id;
                        page.target_id = Some(target_id);
                    } else {
                        self.pages.push(PageInfo {
                            id: page_id,
                            session_id,
                            target_id: Some(target_id),
                            ..PageInfo::default()
                        });
                    }
                }
                Event::PageClosed { page_id, .. } => {
                    if self.window_page_id == Some(page_id) {
                        self.window = None;
                        self.window_page_id = None;
                        self.closing_window_page_id = None;
                    }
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
                Event::PageDiscarded {
                    page_id,
                    session_id,
                    url,
                    title,
                } => {
                    if self.window_page_id == Some(page_id) {
                        self.window = None;
                        self.window_page_id = None;
                        self.closing_window_page_id = None;
                    }
                    apply_page_discarded_event(&mut self.pages, page_id, session_id, url, title);
                }
                Event::PageDetached {
                    page_id,
                    session_id,
                    detached,
                } => {
                    if let Some(page) = self.pages.iter_mut().find(|page| page.id == page_id) {
                        page.session_id = session_id;
                        page.detached = detached;
                    } else {
                        self.pages.push(PageInfo {
                            id: page_id,
                            session_id,
                            detached,
                            ..PageInfo::default()
                        });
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
                        .collect::<HashMap<_, _>>();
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
                    apply_page_metadata_event(&mut self.pages, page_id, session_id, title, url);
                    if self.active_page_id == Some(page_id) {
                        self.page = self
                            .pages
                            .iter()
                            .find(|page| page.id == page_id)
                            .map(|page| page.url.clone())
                            .unwrap_or_default();
                    }
                }
                event @ Event::NavigationState { .. } => {
                    queue_surface_event(&mut self.surface_events, event);
                }
                Event::BookmarkOperationResult {
                    request_id,
                    item_id,
                    error,
                } => {
                    if self.bookmark_operation_results.len() >= 16 {
                        self.bookmark_operation_results.pop_front();
                    }
                    self.bookmark_operation_results
                        .push_back(BookmarkOperationResult {
                            request_id,
                            item_id,
                            error,
                        });
                }
                event @ (Event::NavigationBlocked { .. }
                | Event::PopupBlocked { .. }
                | Event::DownloadStarted { .. }
                | Event::DownloadRejected { .. }
                | Event::DownloadCompleted { .. }) => {
                    queue_surface_event(&mut self.surface_events, event);
                }
                Event::PresentationChanged {
                    presentation_revision,
                    phase,
                } if protocol::is_current_presentation_revision(
                    self.presentation_revision,
                    presentation_revision,
                ) =>
                {
                    if phase == PresentationPhase::Preparing {
                        self.presentation_preparing_since
                            .get_or_insert_with(Instant::now);
                    } else {
                        self.presentation_preparing_since = None;
                    }
                    self.presentation_phase = phase;
                    self.presentation_error = None;
                    self.presentation_error_reported = false;
                }
                Event::PresentationError {
                    presentation_revision,
                    message,
                } if protocol::is_current_presentation_revision(
                    self.presentation_revision,
                    presentation_revision,
                ) =>
                {
                    self.presentation_preparing_since = None;
                    self.presentation_phase = PresentationPhase::Hidden;
                    self.presentation_error = Some(message);
                    self.presentation_error_reported = false;
                }
                Event::PresentationChanged { .. } | Event::PresentationError { .. } => {}
                Event::Closed => self.window = None,
                Event::FaviconUpdated {
                    page_id,
                    favicon_key,
                    png_base64,
                } => apply_favicon(
                    &mut self.pages,
                    Arc::make_mut(&mut self.favicons),
                    page_id,
                    favicon_key,
                    png_base64,
                ),
                Event::Notice { message } => self.notice = Some(message),
                Event::ShellShortcut { shortcut } => {
                    if self.shell_shortcuts.len() < MAX_PENDING_SHELL_SHORTCUTS {
                        self.shell_shortcuts.push_back(shortcut);
                    }
                }
                Event::Error { message } => {
                    if let Some(kind) = classify_non_fatal_page_rejection(&message) {
                        eprintln!("[cef-non-fatal-error] {message}");
                        if kind == NonFatalPageRejection::Notice {
                            self.notice = Some(message);
                        }
                        self.restore_pending = false;
                        continue;
                    }
                    return Err(message);
                }
                event @ Event::OffscreenRendererAuthorizationResult { .. } => {
                    queue_surface_event(&mut self.surface_events, event);
                }
                Event::Hello { .. } => {}
            }
        }
        Ok(())
    }

    pub fn sync(
        &mut self,
        visible: bool,
        rect: Option<HostRect>,
        pixels_per_point: f32,
        local_tools_menu_open: bool,
        popup_rect: Option<HostRect>,
        trigger_rect: Option<HostRect>,
    ) -> Result<(), String> {
        let next = if let Some(rect) = rect {
            bounds(
                self.parent as HWND,
                rect,
                pixels_per_point,
                local_tools_menu_open,
                popup_rect,
                trigger_rect,
            )?
        } else {
            let mut hidden = self.last_bounds;
            hidden.occlusion = None;
            hidden.local_tools_menu_open = false;
            hidden.trigger_rect = None;
            hidden
        };
        let visible = visible && rect.is_some();
        // A hidden acknowledgement can arrive during native startup/restore
        // while the workspace still requests a visible page, and a Preparing
        // acknowledgement can persist while `native_metrics` finishes off-thread
        // measurement after a tab/session switch. Reassert only for an exposed
        // parent without a native error; menus, minimized windows and
        // deliberately hidden viewports keep their mask.
        let parent = self.parent as HWND;
        // SAFETY: Read-only queries of the host HWND verified when CEF started.
        let (parent_visible, parent_minimized) =
            unsafe { (IsWindowVisible(parent) != 0, IsIconic(parent) != 0) };
        let now = Instant::now();
        let since_last_request = self.last_presentation_request.elapsed();
        let reassert_hidden = super::presentation::should_reassert(
            visible,
            self.presentation_phase == PresentationPhase::Hidden,
            parent_visible,
            parent_minimized,
            self.presentation_error.is_some(),
            since_last_request,
        );
        let poll_preparing = super::presentation::should_poll_preparing(
            visible,
            self.presentation_phase == PresentationPhase::Preparing,
            parent_visible && !parent_minimized,
            self.presentation_error.is_some(),
            self.presentation_preparing_since
                .map(|started| now.saturating_duration_since(started)),
            since_last_request,
        );
        let reassert = reassert_hidden || poll_preparing;
        if next != self.last_bounds || visible != self.visible || reassert {
            self.presentation_revision = self.presentation_revision.wrapping_add(1).max(1);
            self.send(Command::Bounds {
                bounds: next,
                visible,
                presentation_revision: self.presentation_revision,
            })?;
            self.last_bounds = next;
            self.visible = visible;
            let next_phase = if !visible {
                PresentationPhase::Hidden
            } else if self.presentation_phase == PresentationPhase::Visible && !reassert {
                PresentationPhase::Visible
            } else {
                PresentationPhase::Preparing
            };
            self.set_presentation_phase(next_phase);
            self.presentation_error = None;
            self.presentation_error_reported = false;
            self.last_presentation_request = Instant::now();
        }
        if visible
            && let Some(window) = self.window
            && !embedded(window as HWND, self.parent as HWND, self.pid)
        {
            // SAFETY: querying whether a previously owned HWND still exists is read-only.
            let window_still_exists = unsafe { IsWindow(window as HWND) != 0 };
            if should_accept_destroyed_closing_window(
                self.window_page_id,
                self.closing_window_page_id,
                window_still_exists,
            ) {
                self.window = None;
                self.window_page_id = None;
                self.closing_window_page_id = None;
            } else {
                return Err("La vue CEF n’est plus le composant enfant attendu.".into());
            }
        }
        // CEF's UI thread owns position and size together. Do not race its
        // Bounds command with another asynchronous SetWindowPos here.
        Ok(())
    }

    pub fn presentation_phase(&self) -> PresentationPhase {
        self.presentation_phase
    }

    fn set_presentation_phase(&mut self, phase: PresentationPhase) {
        if phase == PresentationPhase::Preparing {
            self.presentation_preparing_since
                .get_or_insert_with(Instant::now);
        } else {
            self.presentation_preparing_since = None;
        }
        self.presentation_phase = phase;
    }

    pub fn has_presentation_error(&self) -> bool {
        self.presentation_error.is_some()
    }

    pub fn take_pending_presentation_error_notification(&mut self) -> Option<String> {
        super::presentation::next_error_notification(
            self.presentation_error.as_deref(),
            &mut self.presentation_error_reported,
        )
        .map(str::to_owned)
    }

    #[cfg(test)]
    pub fn presentation_revision(&self) -> u64 {
        self.presentation_revision
    }

    #[cfg(test)]
    pub fn attempt_log_directory(&self) -> &Path {
        &self.attempt_log_directory
    }
}

fn new_attempt_log_directory(profile: &Path) -> Result<PathBuf, String> {
    let root = profile.join("attempt-logs");
    fs::create_dir_all(&root)
        .map_err(|error| format!("Dossier des journaux du navigateur inaccessible : {error}"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    let directory = root.join(format!("{timestamp}-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&directory)
        .map_err(|error| format!("Dossier de journal de tentative impossible : {error}"))?;
    Ok(directory)
}

impl Drop for Component {
    fn drop(&mut self) {
        self.ensure_parent_enabled();
        if self.local_tools_menu_capture_owned.get() {
            let parent = self.parent as HWND;
            // SAFETY: Inspecting capture is process-wide; ReleaseCapture must run
            // on the UI thread that owns this HWND and its mouse capture.
            unsafe {
                let mut process_id = 0;
                let owner_thread = GetWindowThreadProcessId(parent, &mut process_id);
                let still_ours = GetCapture() == parent;
                if owner_thread == GetCurrentThreadId() && still_ours {
                    if ReleaseCapture() == 0 && GetCapture() == parent {
                        eprintln!(
                            "ReleaseCapture a échoué pendant la fermeture du composant; la capture reste attribuée à la fenêtre shell"
                        );
                    }
                } else if owner_thread != GetCurrentThreadId() && still_ours {
                    eprintln!(
                        "Capture souris du menu encore active à la fermeture du composant hors du thread UI propriétaire"
                    );
                }
            }
            self.local_tools_menu_capture_owned.set(false);
        }
        let _ = self.sender.try_send(Command::Close);
        // The connection also closes when this sender drops, covering a full queue.
    }
}

fn configure_ipc_socket(
    socket: &TcpStream,
    read_timeout: Duration,
    write_timeout: Duration,
) -> Result<(), String> {
    // On Windows, accepted sockets can inherit non-blocking mode from their listener.
    // Reset it so socket timeouts work instead of making reads spin on WouldBlock.
    socket
        .set_nonblocking(false)
        .map_err(|error| error.to_string())?;
    socket
        .set_read_timeout(Some(read_timeout))
        .map_err(|error| error.to_string())?;
    socket
        .set_write_timeout(Some(write_timeout))
        .map_err(|error| error.to_string())?;
    Ok(())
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
                configure_ipc_socket(
                    &candidate,
                    Duration::from_secs(2),
                    Duration::from_secs(2),
                )?;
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
                let candidate_addr = candidate.peer_addr().ok();
                match serde_json::from_slice::<Event>(&hello) {
                    Ok(Event::Hello {
                        schema_version,
                        token: proof,
                        process_id,
                    }) => {
                        let schema_matches = schema_version == PROTOCOL_VERSION;
                        let token_matches = proof == token;
                        let pid_matches = process_id == pid;
                        if authenticated_hello_matches(
                            schema_version,
                            &proof,
                            process_id,
                            &token,
                            pid,
                        ) {
                            eprintln!(
                                "Browser IPC: authenticated Hello accepted from {candidate_addr:?} (pid={process_id}, schema={schema_version})."
                            );
                            ipc_connected.store(true, Ordering::Release);
                            if close_requested {
                                pending.clear();
                                pending.push(Command::Close);
                            }
                            break candidate;
                        }
                        eprintln!(
                            "Browser IPC: rejected Hello from {candidate_addr:?} (schema={schema_version}, schema_matches={schema_matches}, pid={process_id}, expected_pid={pid}, pid_matches={pid_matches}, token_matches={token_matches})."
                        );
                    }
                    Ok(_) => eprintln!(
                        "Browser IPC: rejected non-Hello message from {candidate_addr:?} during handshake."
                    ),
                    Err(error) => eprintln!(
                        "Browser IPC: rejected malformed Hello from {candidate_addr:?}: {error}"
                    ),
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e.to_string()),
        }
        if started.elapsed() > STARTUP_IPC_TIMEOUT {
            return Err(
                "Le composant Chromium n’a pas établi le canal IPC avec le logiciel dans les 90 secondes."
                    .into(),
            );
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    configure_ipc_socket(
        &socket,
        Duration::from_millis(30),
        Duration::from_secs(2),
    )?;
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
            Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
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
    use super::protocol::PROTOCOL_VERSION;
    use super::{
        Command, Event, PageInfo, authenticated_hello_matches, communicate, configure_ipc_socket,
        NonFatalPageRejection, classify_non_fatal_page_rejection, hash_file,
        new_attempt_log_directory, validate_runtime,
    };
    use std::{
        collections::{HashMap, VecDeque},
        fs,
        io::{BufRead, BufReader, Read, Write},
        net::{TcpListener, TcpStream},
        sync::{
            Arc,
            atomic::{AtomicBool, AtomicU32, Ordering},
            mpsc,
        },
        thread,
        time::{Duration, Instant},
    };

    #[test]
    fn destroyed_closing_window_is_tolerated_only_for_explicit_close_or_detach() {
        assert!(super::should_accept_destroyed_closing_window(
            Some(42),
            Some(42),
            false
        ));
        assert!(!super::should_accept_destroyed_closing_window(
            Some(42),
            Some(42),
            true
        ));
        assert!(!super::should_accept_destroyed_closing_window(
            Some(42),
            None,
            false
        ));
        assert!(!super::should_accept_destroyed_closing_window(
            Some(42),
            Some(7),
            false
        ));
    }

    #[test]
    fn restore_page_dispatch_skips_active_index_and_forwards_title_and_load() {
        use super::super::super::browser_tabs::PageState;
        use super::super::page_recovery::StartupPage;

        let pages = vec![
            StartupPage::lazy(PageState {
                url: "https://example.org/0".into(),
                session_id: "default".into(),
                title: "Zero".into(),
                last_in_session: false,
            }),
            StartupPage::lazy(PageState {
                url: "https://example.org/1".into(),
                session_id: "default".into(),
                title: "Active".into(),
                last_in_session: true,
            }),
            StartupPage::eager(PageState {
                url: "https://example.org/2".into(),
                session_id: "default".into(),
                title: "Probe".into(),
                last_in_session: false,
            }),
        ];
        let commands = super::build_restore_commands(pages, 1);
        assert_eq!(commands.len(), 3);
        assert!(matches!(
            commands[0],
            Command::BeginRestore {
                active_index: 1,
                page_count: 3
            }
        ));
        assert!(matches!(
            commands[1],
            Command::RestorePage {
                ref url,
                restore_index: 0,
                ref title,
                load: false,
                ..
            } if url == "https://example.org/0" && title == "Zero"
        ));
        assert!(matches!(
            commands[2],
            Command::RestorePage {
                ref url,
                restore_index: 2,
                ref title,
                load: true,
                ..
            } if url == "https://example.org/2" && title == "Probe"
        ));
    }

    #[test]
    fn page_discarded_clears_stale_target_id_and_preserves_url() {
        let mut pages = vec![PageInfo {
            id: 7,
            title: "YouTube".into(),
            url: "https://www.youtube.com/watch?v=123".into(),
            session_id: "default".into(),
            target_id: Some("STALE-CDP-TARGET".into()),
            discarded: false,
            detached: false,
            favicon_key: None,
        }];
        super::apply_page_discarded_event(
            &mut pages,
            7,
            "default".into(),
            String::new(),
            String::new(),
        );
        assert!(pages[0].discarded);
        assert_eq!(pages[0].target_id, None);
        assert_eq!(pages[0].url, "https://www.youtube.com/watch?v=123");
        assert_eq!(pages[0].title, "YouTube");
    }

    #[test]
    fn page_event_never_clobbers_known_url_with_empty_or_blank() {
        let mut pages = vec![PageInfo {
            id: 9,
            title: "Google Flow".into(),
            url: "https://flow.google.com/".into(),
            session_id: "default".into(),
            target_id: None,
            discarded: true,
            detached: false,
            favicon_key: None,
        }];
        super::apply_page_metadata_event(
            &mut pages,
            9,
            "default".into(),
            String::new(),
            String::new(),
        );
        assert!(!pages[0].discarded);
        assert_eq!(pages[0].url, "https://flow.google.com/");
        assert_eq!(pages[0].title, "Google Flow");

        super::apply_page_metadata_event(
            &mut pages,
            9,
            "default".into(),
            String::new(),
            "about:blank".into(),
        );
        assert_eq!(pages[0].url, "https://flow.google.com/");
    }

    #[test]
    fn non_fatal_page_rejection_distinguishes_silent_slots_from_user_notices() {
        assert_eq!(
            classify_non_fatal_page_rejection(
                "Index de restauration CEF dupliqué ou inattendu; cette page est refusée."
            ),
            Some(NonFatalPageRejection::Silent)
        );
        assert_eq!(
            classify_non_fatal_page_rejection("Page de restauration CEF inattendue."),
            Some(NonFatalPageRejection::Silent)
        );
        assert_eq!(
            classify_non_fatal_page_rejection(
                "La page Chromium a un contexte de session inconnu; aucune session par défaut ne sera supposée."
            ),
            Some(NonFatalPageRejection::Notice)
        );
        assert_eq!(
            classify_non_fatal_page_rejection(
                "Adresse refusée dans la restauration des pages CEF."
            ),
            Some(NonFatalPageRejection::Notice)
        );
        assert_eq!(
            classify_non_fatal_page_rejection("Connexion CEF interrompue : broken pipe"),
            None
        );
        assert_eq!(
            classify_non_fatal_page_rejection("Création du composant Chromium impossible."),
            None
        );
    }

    #[test]
    fn accepted_ipc_socket_is_blocking_and_respects_read_timeout() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind listener");
        listener
            .set_nonblocking(true)
            .expect("set listener nonblocking");
        let client =
            TcpStream::connect(listener.local_addr().expect("listener address")).expect("connect");
        let (mut candidate, _) = loop {
            match listener.accept() {
                Ok(connection) => break connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("accept client: {error}"),
            }
        };
        configure_ipc_socket(
            &candidate,
            Duration::from_millis(45),
            Duration::from_secs(2),
        )
        .expect("configure accepted socket");

        let mut buffer = [0; 1];
        let started = Instant::now();
        let error = candidate
            .read(&mut buffer)
            .expect_err("read should time out while the client is idle");

        assert!(
            matches!(
                error.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ),
            "unexpected read error: {error}"
        );
        assert!(started.elapsed() >= Duration::from_millis(25));
        drop(client);
    }

    #[test]
    fn favicons_are_kept_only_while_a_page_shows_them() {
        let page = |id| PageInfo {
            id,
            ..PageInfo::default()
        };
        let mut pages = vec![page(1), page(2)];
        let mut favicons = HashMap::new();
        let mut apply = |pages: &mut [PageInfo], id, icon: Option<&str>| {
            super::apply_favicon(
                pages,
                &mut favicons,
                id,
                icon.map(str::to_owned),
                icon.map(|key| format!("png-{key}")),
            );
            let mut keys = favicons.keys().cloned().collect::<Vec<_>>();
            keys.sort();
            keys
        };
        assert_eq!(apply(&mut pages, 1, Some("a")), ["a"]);
        assert_eq!(apply(&mut pages, 2, Some("a")), ["a"], "icône partagée");
        assert_eq!(apply(&mut pages, 1, Some("b")), ["a", "b"]);
        assert_eq!(apply(&mut pages, 2, None), ["b"], "icône périmée retirée");
        assert_eq!(apply(&mut pages, 9, Some("c")), ["b"], "page inconnue ignorée");
        assert_eq!(pages[1].favicon_key, None);
    }

    #[test]
    fn queued_download_events_survive_navigation_event_bursts() {
        let mut events = VecDeque::new();
        for page_id in 0..64 {
            super::queue_surface_event(
                &mut events,
                Event::NavigationState {
                    page_id,
                    is_loading: false,
                    can_go_back: false,
                    can_go_forward: false,
                },
            );
        }
        super::queue_surface_event(
            &mut events,
            Event::DownloadStarted {
                filename: "flow-fixture.png".to_owned(),
                page_id: 12,
                page_url: "https://flow.google/project/current".to_owned(),
                started_at_us: 10,
            },
        );
        for page_id in 64..132 {
            super::queue_surface_event(
                &mut events,
                Event::NavigationState {
                    page_id,
                    is_loading: false,
                    can_go_back: false,
                    can_go_forward: false,
                },
            );
        }
        super::queue_surface_event(
            &mut events,
            Event::DownloadCompleted {
                filename: "flow-fixture.png".to_owned(),
                success: true,
            },
        );

        let started = events
            .iter()
            .position(|event| matches!(event, Event::DownloadStarted { .. }));
        let completed = events
            .iter()
            .position(|event| matches!(event, Event::DownloadCompleted { .. }));
        assert!(started.is_some());
        assert!(completed.is_some());
        assert!(started.unwrap() < completed.unwrap());
    }

    #[test]
    fn authenticated_hello_requires_matching_schema_token_and_pid() {
        let token = "private-test-token";
        let pid = 42;
        assert!(authenticated_hello_matches(
            PROTOCOL_VERSION,
            token,
            pid,
            token,
            pid
        ));
        assert!(!authenticated_hello_matches(
            PROTOCOL_VERSION + 1,
            token,
            pid,
            token,
            pid
        ));
        assert!(!authenticated_hello_matches(
            PROTOCOL_VERSION,
            "wrong-token",
            pid,
            token,
            pid
        ));
        assert!(!authenticated_hello_matches(
            PROTOCOL_VERSION,
            token,
            pid + 1,
            token,
            pid
        ));
    }

    #[test]
    fn each_browser_attempt_gets_a_distinct_preserved_log_directory() {
        let root = std::env::temp_dir().join(format!(
            "track-content-cef-attempt-log-{}",
            uuid::Uuid::new_v4()
        ));
        let first = new_attempt_log_directory(&root).expect("first attempt directory");
        let second = new_attempt_log_directory(&root).expect("second attempt directory");
        assert_ne!(first, second);
        assert_eq!(first.parent(), second.parent());
        assert!(
            first
                .parent()
                .is_some_and(|parent| parent.ends_with("attempt-logs"))
        );
        fs::remove_dir_all(root).expect("remove synthetic attempt logs");
    }

    #[test]
    fn runtime_manifest_checks_versions_and_component_hashes() {
        let root = std::env::temp_dir().join(format!(
            "track-content-cef-manifest-{}",
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&root).expect("create synthetic runtime");
        let names = [
            "track-content-browser.exe",
            "track-content-browser.dll",
            "libcef.dll",
        ];
        let mut files = serde_json::Map::new();
        for (index, name) in names.iter().enumerate() {
            fs::write(root.join(name), format!("synthetic component {index}"))
                .expect("write synthetic component");
            files.insert(
                (*name).to_owned(),
                serde_json::Value::String(hash_file(&root.join(name)).expect("hash component")),
            );
        }
        let mut manifest = serde_json::json!({
            "schema_version": 2,
            "protocol_version": 14,
            "cef": "154.0.34",
            "chromium": "154.0.8037.98",
            "architecture": "x64",
            "sandbox": "cef_bootstrap",
            "proprietary_codecs": true,
            "ffmpeg_branding": "Chrome",
            "cef_distribution": "cef_binary_154.0.34+g14c5a08+chromium-154.0.8037.98_windows64_minimal",
            "files": files,
        });
        fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&manifest).expect("encode manifest"),
        )
        .expect("write manifest");

        let identity = validate_runtime(&root).expect("validate the legacy CEF runtime");
        assert!(!identity.offscreen_renderer);
        manifest["offscreen_renderer"] = serde_json::Value::Bool(true);
        fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&manifest).expect("encode capable runtime manifest"),
        )
        .expect("write capable runtime manifest");
        let capable_identity =
            validate_runtime(&root).expect("validate explicitly capable runtime");
        assert!(capable_identity.offscreen_renderer);
        assert!(
            serde_json::to_value(capable_identity)
                .expect("serialize compatible session runtime identity")
                .get("offscreen_renderer")
                .is_none(),
            "a newer Desktop must not add the experimental capability to the shared session record"
        );
        fs::write(root.join("track-content-browser.dll"), b"mixed component")
            .expect("change synthetic component");
        assert!(
            validate_runtime(&root)
                .expect_err("mixed component must fail validation")
                .contains("Empreinte runtime CEF incorrecte")
        );

        fs::remove_file(root.join("track-content-browser.dll")).expect("remove mixed component");
        let incompatible = serde_json::json!({
            "schema_version": 1,
            "protocol_version": 2,
            "cef": "154.0.34",
            "chromium": "154.0.8037.98",
            "architecture": "x64",
            "sandbox": "cef_bootstrap",
            "files": files,
        });
        fs::write(
            root.join("runtime.json"),
            serde_json::to_vec(&incompatible).expect("encode old manifest"),
        )
        .expect("write old manifest");
        assert!(
            validate_runtime(&root)
                .expect_err("old protocol must fail validation")
                .contains("Runtime CEF incompatible")
        );
        fs::remove_dir_all(root).expect("remove synthetic runtime");
    }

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
            schema_version: PROTOCOL_VERSION,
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
