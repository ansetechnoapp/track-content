//! CEF owns creation, focus, editing, popup lifetime and its Chrome BrowserView.
use crate::{
    ipc,
    keyboard_relay::{BrowserAppearance, ShellKeyboardRelay, ShellShortcut},
    page_lifecycle::{
        self, DiscardedPage, WakeDecision, WakeIntent, dormant_restore_page_id,
    },
    protocol::{
        Bounds, Command, Config, DEFAULT_HOME_URL, Event, MAX_MESSAGE, MAX_PAGES,
        PresentationPhase, SurfacePolicy, parse_offscreen_renderer_url, valid_session_id,
    },
};
use cef::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    cell::RefCell,
    fs::File,
    io::Read,
    sync::{RwLock, mpsc},
    time::{Duration, Instant},
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowThreadProcessId, IsWindow, IsWindowVisible, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow,
};
static PEER_CLOSED: AtomicBool = AtomicBool::new(false);
static INITIALIZED: AtomicBool = AtomicBool::new(false);
static CLOSE_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Maximum time a newly created tab may stay masked in `Preparing` while
/// waiting for Chromium's `on_load_end` callback. Pages with streaming media,
/// redirects, anti-bot challenges, or slow third-party resources must still
/// reveal Chrome's native toolbar and loading state instead of deadlocking.
const FIRST_LOAD_PRESENTATION_GRACE: Duration = Duration::from_millis(1_200);

#[derive(Clone, Debug, PartialEq, Eq)]
struct ActiveOffscreenRendererAuthorization {
    lease_id: String,
    owner_run_id: String,
    url: String,
}

static OFFSCREEN_RENDERER_AUTHORIZATION: RwLock<Option<ActiveOffscreenRendererAuthorization>> =
    RwLock::new(None);

struct State {
    config: Config,
    events: mpsc::Sender<Event>,
    browsers: Vec<Browser>,
    // CEF shutdown must also await rejected/restored browsers that never join
    // the shell's admitted pages or session catalogue.
    live_browsers: HashMap<i32, Browser>,
    offscreen_context: Option<RequestContext>,
    offscreen_browser_id: Option<i32>,
    pending_offscreen_renderer_reset: Option<PendingOffscreenRendererReset>,
    unexpected_creations: crate::creation_guard::UnexpectedBrowserBurst,
    page_order: Vec<i32>,
    page_sessions: HashMap<i32, String>,
    browser_page_ids: HashMap<i32, i32>,
    page_browsers: HashMap<i32, i32>,
    page_metadata: HashMap<i32, (String, String)>,
    discarded_pages: HashMap<i32, DiscardedPage>,
    waking_pages: HashMap<i32, WakeIntent>,
    discarding_pages: HashSet<i32>,
    pending_replacements: HashMap<i32, PendingPageReplacement>,
    pending_activation_pages: HashSet<i32>,
    detached_pages: HashSet<i32>,
    /// Pages ouvertes en arrière-plan, jusqu’à leur activation demandée.
    background_pages: HashSet<i32>,
    closing_pages: HashSet<i32>,
    first_load_completed: HashSet<i32>,
    page_created_at: HashMap<i32, Instant>,
    contexts: crate::session_contexts::SessionContexts,
    appearance: Option<BrowserAppearance>,
    active_page_id: Option<i32>,
    restore_target: Option<(usize, usize)>,
    restore_plan: Option<(usize, usize)>,
    restore_slots: Option<Vec<Option<i32>>>,
    visible: bool,
    presentation_revision: u64,
    presentation_phase: PresentationPhase,
    presentation_failed_revision: Option<u64>,
    last_presentation_event: Option<(u64, PresentationPhase)>,
    last_created_active: Option<i32>,
    favicons: crate::favicons::FaviconEpochs,
    managed_downloads: HashSet<u32>,
    capture_locked: bool,
    closing: bool,
}

#[derive(Clone, Debug)]
struct PendingOffscreenRendererReset {
    request_id: String,
    lease_id: String,
    owner_run_id: String,
}

#[derive(Clone, Debug)]
struct PendingPageReplacement {
    session_id: String,
    url: String,
    detached: bool,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BeginRestoreOutcome {
    Started,
    Duplicate,
    Rejected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserAdmission {
    RestoreSlot(usize),
    NewPage,
    PageReplacement(i32),
    IgnoreUnrequested,
    Reject,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RestoreProgress {
    Pending,
    Complete,
}

fn begin_restore(
    restore_plan: &mut Option<(usize, usize)>,
    restore_target: &mut Option<(usize, usize)>,
    restore_slots: &mut Option<Vec<Option<i32>>>,
    page_order: &[i32],
    browser_count: usize,
    plan: (usize, usize),
) -> BeginRestoreOutcome {
    let (active_index, page_count) = plan;
    if !(2..=MAX_PAGES).contains(&page_count) || active_index >= page_count {
        return BeginRestoreOutcome::Rejected;
    }
    if *restore_plan == Some(plan) {
        return BeginRestoreOutcome::Duplicate;
    }
    if restore_plan.is_some() || restore_target.is_some() || browser_count != 1 {
        return BeginRestoreOutcome::Rejected;
    }
    *restore_plan = Some(plan);
    *restore_target = Some(plan);
    let mut slots = vec![None; page_count];
    if let Some(first) = page_order.first().copied() {
        slots[active_index] = Some(first);
    }
    *restore_slots = Some(slots);
    BeginRestoreOutcome::Started
}

fn assign_restore_slot(
    restore_target: &mut Option<(usize, usize)>,
    restore_slots: &mut Option<Vec<Option<i32>>>,
    page_order: &mut Vec<i32>,
    active_page_id: &mut Option<i32>,
    index: usize,
    page_id: i32,
) -> Option<RestoreProgress> {
    let (active_index, expected) = (*restore_target)?;
    let slots = restore_slots.as_mut()?;
    if index >= expected || index >= slots.len() || slots[index].is_some() {
        return None;
    }
    slots[index] = Some(page_id);
    if index == active_index && active_page_id.is_none() {
        *active_page_id = Some(page_id);
    }
    if !slots.iter().all(Option::is_some) {
        return Some(RestoreProgress::Pending);
    }
    *page_order = slots
        .iter()
        .map(|id| id.expect("checked filled restore slot"))
        .collect();
    *active_page_id = page_order.get(active_index).copied();
    *restore_target = None;
    Some(RestoreProgress::Complete)
}

fn classify_browser_creation(
    explicit_creation: bool,
    restore_index: Option<usize>,
    restore_target: Option<(usize, usize)>,
    restore_slot_available: bool,
) -> BrowserAdmission {
    if !explicit_creation && restore_index.is_none() {
        return BrowserAdmission::IgnoreUnrequested;
    }
    match (restore_target, restore_index) {
        (Some((_, expected)), Some(index)) if index < expected && restore_slot_available => {
            BrowserAdmission::RestoreSlot(index)
        }
        (Some(_), _) | (None, Some(_)) => BrowserAdmission::Reject,
        (None, None) => BrowserAdmission::NewPage,
    }
}

pub fn run(instance: sys::HINSTANCE, sandbox_info: *mut u8) -> Result<i32, String> {
    // CEF's supplied bootstrap creates the sandbox in the executable, then calls us.
    if sandbox_info.is_null() {
        return Err("Le bootstrap sandbox CEF est requis.".into());
    }
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let main_args = MainArgs { instance };
    let code = execute_process(Some(&main_args), None, sandbox_info);
    if code >= 0 {
        return Ok(code);
    }
    if let Some(capture) = crate::offscreen_capture::requested() {
        return crate::offscreen_capture::run(capture, &main_args, sandbox_info);
    }
    let path = std::env::args()
        .find_map(|a| a.strip_prefix("--track-browser-config=").map(str::to_owned))
        .ok_or("Configuration du composant absente.")?;
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_MESSAGE as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_MESSAGE {
        return Err("Configuration trop grande.".into());
    }
    let mut config: Config = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    // The IPC config may originate from a path assembled with mixed Windows
    // separators. Normalize before CEF compares RequestContext cache parents.
    config.profile = config.profile.components().collect();
    if config.schema_version != crate::protocol::PROTOCOL_VERSION {
        return Err("Version de configuration du navigateur inconnue.".into());
    }
    if config.token.len() != 64 {
        return Err("Jeton de session CEF invalide.".into());
    }
    if config.port == 0 {
        return Err("Port local de session CEF invalide.".into());
    }
    if !valid_session_id(&config.session_id)
        || config.session_ids.len() > 32
        || !config.session_ids.iter().any(|id| id == "default")
        || config.session_ids.iter().any(|id| !valid_session_id(id))
        || config
            .session_ids
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            != config.session_ids.len()
        || !config.session_ids.iter().any(|id| id == &config.session_id)
    {
        return Err("Catalogue de sessions CEF invalide.".into());
    }
    if !parent_alive(&config) {
        return Err("Fenêtre propriétaire du composant CEF indisponible.".into());
    }
    if !navigation_allowed(&config.url, config.surface_policy.as_ref()) {
        return Err("Destination refusée par le routeur CEF.".into());
    }
    if let Some(policy) = &config.surface_policy {
        validate_surface_policy(policy)?;
    }
    if config
        .startup_restore
        .is_some_and(|restore| !restore.is_valid())
    {
        return Err("Plan de restauration initiale CEF invalide.".into());
    }
    let startup_restore = config
        .startup_restore
        .map(|restore| (restore.active_index, restore.page_count));
    // `execute_process` returned for helper processes above. Keep an exact
    // parent process handle watched throughout init, the UI loop and shutdown.
    let watchdog =
        crate::orphan_watchdog::Watchdog::start(config.parent_window, config.parent_process_id)?;
    std::fs::create_dir_all(&config.profile).map_err(|e| e.to_string())?;
    let events = ipc::start(&config);
    let appearance = BrowserAppearance::from_token(&config.appearance);
    crate::native_chrome::set_hidden(config.hide_chrome);
    if let Some(appearance) = appearance {
        crate::native_viewport::set_background(appearance.win32_colorref());
    }
    STATE.with(|state| {
        *state.borrow_mut() = Some(State {
            config: config.clone(),
            events,
            browsers: Vec::new(),
            live_browsers: HashMap::new(),
            offscreen_context: None,
            offscreen_browser_id: None,
            pending_offscreen_renderer_reset: None,
            unexpected_creations: crate::creation_guard::UnexpectedBrowserBurst::default(),
            page_order: Vec::new(),
            page_sessions: HashMap::new(),
            browser_page_ids: HashMap::new(),
            page_browsers: HashMap::new(),
            page_metadata: HashMap::new(),
            discarded_pages: HashMap::new(),
            waking_pages: HashMap::new(),
            discarding_pages: HashSet::new(),
            pending_replacements: HashMap::new(),
            pending_activation_pages: HashSet::new(),
            detached_pages: HashSet::new(),
            background_pages: HashSet::new(),
            closing_pages: HashSet::new(),
            first_load_completed: HashSet::new(),
            page_created_at: HashMap::new(),
            contexts: crate::session_contexts::SessionContexts::new(appearance),
            appearance,
            active_page_id: None,
            restore_target: startup_restore,
            restore_plan: startup_restore,
            restore_slots: startup_restore.map(|(_, page_count)| vec![None; page_count]),
            visible: false,
            presentation_revision: 0,
            presentation_phase: PresentationPhase::Hidden,
            presentation_failed_revision: None,
            last_presentation_event: None,
            last_created_active: None,
            favicons: crate::favicons::FaviconEpochs::default(),
            managed_downloads: HashSet::new(),
            capture_locked: false,
            closing: false,
        })
    });
    let settings = Settings {
        locale: CefString::from("fr"),
        root_cache_path: CefString::from(config.profile.to_string_lossy().as_ref()),
        cache_path: CefString::from(config.profile.join("Default").to_string_lossy().as_ref()),
        windowless_rendering_enabled: if config.offscreen_renderer_enabled {
            1
        } else {
            0
        },
        persist_session_cookies: 1,
        log_file: CefString::from(config.log_file.to_string_lossy().as_ref()),
        background_color: initial_background(appearance),
        ..Default::default()
    };
    // Keep this thread's guard installed through CEF shutdown. Chrome may show
    // its root HWND before a posted WindowReady task can attach it to Desktop.
    // Hidden application toolbars do not disable Chrome's own startup/restore
    // windows. Guard those HWNDs before their first show in every surface.
    let _window_guard = crate::native_window_guard::Guard::install(
        config.parent_window as _,
        config.parent_process_id,
    )?;
    let max_active_renderers = config.max_active_renderers.unwrap_or(6).clamp(2, 16);
    let mut app = BrowserApp::new(
        config.controlled,
        max_active_renderers,
        config.shared_extension_dirs.clone(),
    );
    if initialize(
        Some(&main_args),
        Some(&settings),
        Some(&mut app),
        sandbox_info,
    ) != 1
    {
        return Err(format!("Initialisation CEF échouée ({}).", get_exit_code()));
    }
    INITIALIZED.store(true, Ordering::Release);
    if CLOSE_REQUESTED.load(Ordering::Acquire) {
        post(Command::Close);
    }
    run_message_loop();
    crate::page_targets::clear();
    INITIALIZED.store(false, Ordering::Release);
    STATE.with(|state| *state.borrow_mut() = None);
    shutdown();
    watchdog.shutdown_complete();
    Ok(0)
}

fn parent_alive(config: &Config) -> bool {
    let hwnd = config.parent_window as windows_sys::Win32::Foundation::HWND;
    let mut pid = 0;
    // SAFETY: Queries tolerate stale handles and only write to the local PID.
    unsafe {
        IsWindow(hwnd) != 0
            && GetWindowThreadProcessId(hwnd, &mut pid) != 0
            && pid == config.parent_process_id
    }
}

fn valid_url(url: &str) -> bool {
    url.len() <= 8192
        && (url == "about:blank"
            || url.starts_with("https://")
            || url.starts_with("http://")
            || matches!(
                url,
                "chrome://extensions/"
                    | "chrome://extensions"
                    | "chrome://bookmarks/"
                    | "chrome://bookmarks"
            ))
}

fn valid_navigation_url(url: &str) -> bool {
    url != "about:blank" && valid_url(url)
}

/// Une page vierge n’est pas une destination, mais « + » et Ctrl+T doivent pouvoir
/// en ouvrir une, y compris pendant une session de capture (sans politique).
fn page_creation_allowed(url: &str, policy: Option<&SurfacePolicy>) -> bool {
    url == crate::native_commands::NEW_PAGE_URL || navigation_allowed(url, policy)
}

fn navigation_allowed(url: &str, policy: Option<&SurfacePolicy>) -> bool {
    let Some(policy) = policy else {
        return valid_navigation_url(url);
    };
    // Local surfaces use an inert blank document while their isolated page is
    // prepared. It has no network origin and must remain available even when
    // the surface policy intentionally allows no navigation origins.
    if url == "about:blank" {
        return true;
    }
    // Flow's manual browser uses an unrestricted HTTP(S) policy so the CEF
    // download handler can be installed. Preserve the safe browser pages that
    // were available before a policy was present; origin-scoped surfaces keep
    // their stricter HTTP(S)-only behavior.
    if policy.navigation_origins.is_none()
        && matches!(
            url,
            "chrome://extensions/"
                | "chrome://extensions"
                | "chrome://bookmarks/"
                | "chrome://bookmarks"
        )
    {
        return true;
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let origin = parsed.origin().ascii_serialization();
    policy
        .navigation_origins
        .as_ref()
        .is_none_or(|origins| origins.iter().any(|allowed| allowed == &origin))
}

fn download_allowed(url: &str, policy: &SurfacePolicy) -> bool {
    if url.starts_with("data:") {
        return policy.allow_data_downloads;
    }
    if url.starts_with("blob:") {
        if !policy.allow_blob_downloads {
            return false;
        }
        let Ok(parsed) = url::Url::parse(url) else {
            return false;
        };
        let origin = parsed.origin().ascii_serialization();
        return policy
            .download_origins
            .as_ref()
            .is_none_or(|origins| origins.iter().any(|allowed| allowed == &origin));
    }
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return false;
    }
    let origin = parsed.origin().ascii_serialization();
    policy
        .download_origins
        .as_ref()
        .is_none_or(|origins| origins.iter().any(|allowed| allowed == &origin))
}

fn download_rejection_filename(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.path_segments()?.next_back().map(str::to_owned))
        .filter(|filename| !filename.is_empty())
        .map(|filename| filename.chars().take(160).collect())
        .unwrap_or_else(|| "export".to_owned())
}

fn download_blocked_event(url: &str, policy: &SurfacePolicy) -> Option<Event> {
    (!surface_can_download(url, policy)).then(|| Event::DownloadRejected {
        filename: download_rejection_filename(url),
    })
}

fn surface_can_download(url: &str, policy: &SurfacePolicy) -> bool {
    !policy.allowed_download_extensions.is_empty() && download_allowed(url, policy)
}

fn validate_surface_policy(policy: &SurfacePolicy) -> Result<(), String> {
    if policy.filename_prefix.is_empty()
        || policy.filename_prefix.len() > 24
        || !policy
            .filename_prefix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        || policy.allowed_download_extensions.len() > 64
    {
        return Err("Politique CEF locale invalide.".into());
    }
    for origin in policy
        .navigation_origins
        .iter()
        .flatten()
        .chain(policy.download_origins.iter().flatten())
    {
        let Ok(parsed) = url::Url::parse(origin) else {
            return Err("Origine autorisée CEF invalide.".into());
        };
        if !matches!(parsed.scheme(), "http" | "https")
            || !parsed.username().is_empty()
            || parsed.password().is_some()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some()
            || parsed.origin().ascii_serialization() != *origin
        {
            return Err("Origine autorisée CEF invalide.".into());
        }
    }
    std::fs::create_dir_all(&policy.download_directory)
        .map_err(|error| format!("Dossier d’exports CEF local indisponible : {error}"))
}

fn surface_download_path(suggested: &str, policy: &SurfacePolicy) -> Option<std::path::PathBuf> {
    let filename = std::path::Path::new(suggested).file_name()?.to_str()?;
    let extension = std::path::Path::new(filename)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    if !policy
        .allowed_download_extensions
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&extension))
    {
        return None;
    }
    let stem = std::path::Path::new(filename)
        .file_stem()?
        .to_string_lossy();
    let safe_stem: String = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '-'
            }
        })
        .take(72)
        .collect();
    Some(policy.download_directory.join(format!(
        "{}-{}-{}.{}",
        policy.filename_prefix,
        uuid::Uuid::new_v4().simple(),
        if safe_stem.is_empty() {
            "export"
        } else {
            &safe_stem
        },
        extension
    )))
}

struct BeforeDownloadDecision {
    return_value: i32,
    path: Option<std::path::PathBuf>,
}

fn before_download_decision(
    url: &str,
    suggested_name: &str,
    policy: &SurfacePolicy,
) -> BeforeDownloadDecision {
    let path = if surface_can_download(url, policy) {
        surface_download_path(suggested_name, policy)
    } else {
        None
    };
    BeforeDownloadDecision {
        // Consume rejected downloads. Returning false delegates to Chrome's
        // default handling and can expose its download shelf.
        return_value: 1,
        path,
    }
}

fn current_surface_policy() -> Option<SurfacePolicy> {
    STATE.with(|state| state.borrow().as_ref()?.config.surface_policy.clone())
}

fn rect(bounds: Bounds) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width.max(1),
        height: bounds.height.max(1),
    }
}

fn emit(event: Event) {
    // A title or URL can come from page content. Keep an oversized metadata
    // event from terminating the bounded IPC stream for the whole browser.
    let Ok(bytes) = serde_json::to_vec(&event) else {
        return;
    };
    if bytes.len() > MAX_MESSAGE {
        return;
    }
    STATE.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            let _ = s.events.send(event);
        }
    });
}
pub(crate) fn page_target(page_id: i32, target_id: String) {
    let page_id = logical_page_id(page_id);
    if page(page_id).is_some()
        && let Some(session_id) = page_session_id(page_id)
    {
        emit(Event::PageTarget {
            page_id,
            target_id,
            session_id,
        });
    }
}

/// Remet à Track Content un raccourci global frappé dans une page.
pub(crate) fn emit_shell_shortcut(shortcut: ShellShortcut) {
    emit(Event::ShellShortcut {
        shortcut: shortcut.token().to_owned(),
    });
}

/// Zéro laisse à CEF sa couleur par défaut.
fn initial_background(appearance: Option<BrowserAppearance>) -> u32 {
    appearance.map_or(0, BrowserAppearance::background_argb)
}

fn apply_appearance(appearance: BrowserAppearance) {
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.appearance = Some(appearance);
            state.contexts.apply_appearance(appearance);
        }
    });
    crate::native_viewport::set_background(appearance.win32_colorref());
}

fn active() -> Option<Browser> {
    let id = STATE.with(|s| s.borrow().as_ref()?.active_page_id)?;
    page(id)
}
fn logical_page_id(browser_id: i32) -> i32 {
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .and_then(|state| state.browser_page_ids.get(&browser_id).copied())
            .unwrap_or(browser_id)
    })
}

fn page(page_id: i32) -> Option<Browser> {
    STATE.with(|s| {
        let state = s.borrow();
        let state = state.as_ref()?;
        let browser_id = state.page_browsers.get(&page_id).copied().unwrap_or(page_id);
        state
            .browsers
            .iter()
            .find(|browser| browser.identifier() == browser_id)
            .cloned()
    })
}

fn discard_page(page_id: i32) {
    let protected = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| {
                state.active_page_id == Some(page_id) || state.detached_pages.contains(&page_id)
            })
    });
    if protected {
        return;
    }
    let Some(browser) = page(page_id) else {
        return;
    };
    let Some(session_id) = page_session_id(page_id) else {
        return;
    };
    let frame_url = browser
        .main_frame()
        .map(|frame| CefString::from(&frame.url()).to_string())
        .unwrap_or_default();
    let discarded = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut()?;
        let (title, cached_url) = state
            .page_metadata
            .get(&page_id)
            .cloned()
            .unwrap_or_default();
        let discarded = DiscardedPage {
            session_id,
            url: if frame_url.is_empty() || frame_url == "about:blank" {
                cached_url
            } else {
                frame_url
            },
            title,
        };
        if discarded.url.is_empty() || !valid_url(&discarded.url) {
            return None;
        }
        state.discarding_pages.insert(page_id);
        state.discarded_pages.insert(page_id, discarded.clone());
        Some(discarded)
    });
    if discarded.is_none() {
        return;
    }
    if let Some(host) = browser.host() {
        host.close_browser(0);
    } else {
        STATE.with(|state| {
            if let Some(state) = state.borrow_mut().as_mut() {
                state.discarding_pages.remove(&page_id);
                state.discarded_pages.remove(&page_id);
            }
        });
    }
}

fn total_page_count() -> usize {
    STATE.with(|s| s.borrow().as_ref().map_or(0, |s| s.page_order.len()))
}

fn close_discarded_page(page_id: i32) -> bool {
    let outcome = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut()?;
        let discarded = state.discarded_pages.get(&page_id)?.clone();
        let index = state.page_order.iter().position(|id| *id == page_id)?;
        if state.page_order.len() == 1 {
            state.active_page_id = Some(page_id);
            return Some((Some(discarded), None));
        }
        let neighbor = page_lifecycle::next_page_in_session_on_close(
            &state.page_order,
            &state.page_sessions,
            page_id,
        );
        state.page_order.remove(index);
        state.page_sessions.remove(&page_id);
        state.page_metadata.remove(&page_id);
        state.favicons.closed(page_id);
        state.discarded_pages.remove(&page_id);
        state.waking_pages.remove(&page_id);
        state.detached_pages.remove(&page_id);
        state.background_pages.remove(&page_id);
        let was_active = state.active_page_id == Some(page_id);
        if was_active {
            state.active_page_id = neighbor.or_else(|| state.page_order.first().copied());
        }
        let wake_id = if was_active {
            state
                .active_page_id
                .filter(|id| state.discarded_pages.contains_key(id))
        } else {
            None
        };
        let next = if wake_id.is_none() {
            state.active_page_id.and_then(|id| {
                let browser_id = state.page_browsers.get(&id).copied()?;
                state
                    .browsers
                    .iter()
                    .find(|browser| browser.identifier() == browser_id)
                    .cloned()
            })
        } else {
            None
        };
        Some((None, Some((discarded.session_id, next, wake_id))))
    });
    let Some((keep_as_home, removed)) = outcome else {
        return false;
    };
    if let Some(discarded) = keep_as_home {
        let session_id = discarded.session_id.clone();
        STATE.with(|state| {
            if let Some(state) = state.borrow_mut().as_mut() {
                state.discarded_pages.remove(&page_id);
            }
        });
        if !create_browser_for_page(DEFAULT_HOME_URL, &session_id, page_id, false) {
            emit(Event::Error {
                message: "Impossible de conserver une page d’accueil active.".into(),
            });
        }
        return true;
    }
    let Some((session_id, next, wake_id)) = removed else {
        return true;
    };
    emit(Event::PageClosed { page_id, session_id });
    if let Some(wake_id) = wake_id {
        activate_page(wake_id);
    } else if let Some(next) = next {
        let next_page_id = logical_page_id(next.identifier());
        if let Some(session_id) = page_session_id(next_page_id) {
            emit(Event::Activated {
                page_id: next_page_id,
                session_id,
            });
        }
        emit_page_metadata(&next, None);
    }
    true
}

/// Ferme un onglet demandé par le rail ou par Ctrl+W; le dernier d’une session revient à l’accueil.
fn close_page(page_id: i32) {
    if page(page_id).is_none() && close_discarded_page(page_id) {
        return;
    }
    let (target, neighbor, was_active, last) = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return (None, None, false, false);
        };
        if !state.page_order.contains(&page_id) {
            return (None, None, false, false);
        }
        let last = state.page_order.len() == 1;
        let neighbor = page_lifecycle::next_page_in_session_on_close(
            &state.page_order,
            &state.page_sessions,
            page_id,
        );
        let was_active = state.active_page_id == Some(page_id);
        let browser_id = state.page_browsers.get(&page_id).copied().unwrap_or(page_id);
        let target = state
            .browsers
            .iter()
            .find(|browser| browser.identifier() == browser_id)
            .cloned();
        (target, neighbor, was_active, last)
    });
    let Some(target) = target else {
        return;
    };
    if last || (was_active && neighbor.is_none()) {
        if let Some(frame) = target.main_frame() {
            frame.load_url(Some(&CefString::from(DEFAULT_HOME_URL)));
        }
        if let Some(session_id) = page_session_id(page_id) {
            emit(Event::Activated { page_id, session_id });
        }
        return;
    }
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.closing_pages.insert(page_id);
            if was_active && let Some(neighbor) = neighbor {
                state.active_page_id = Some(neighbor);
            }
        }
    });
    if let Some(host) = target.host() {
        host.close_browser(0);
    }
    if was_active && let Some(neighbor) = neighbor {
        activate_page(neighbor);
    }
}

fn set_page_detached(page_id: i32, detached: bool) {
    let already_set = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.detached_pages.contains(&page_id) == detached)
    });
    if already_set {
        return;
    }
    if let Some(browser) = page(page_id) {
        let Some(session_id) = page_session_id(page_id) else {
            return;
        };
        let url = browser
            .main_frame()
            .map(|frame| CefString::from(&frame.url()).to_string())
            .unwrap_or_default();
        let url = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .and_then(|state| state.page_metadata.get(&page_id))
                .map(|metadata| page_lifecycle::merge_non_empty_url(&metadata.1, &url))
                .unwrap_or(url)
        });
        if !valid_url(&url) {
            return;
        }
        STATE.with(|state| {
            if let Some(state) = state.borrow_mut().as_mut() {
                state.pending_replacements.insert(
                    page_id,
                    PendingPageReplacement {
                        session_id,
                        url,
                        detached,
                    },
                );
                // Déplacer une page est un choix explicite : elle peut agir au premier plan.
                state.background_pages.remove(&page_id);
                if detached && state.active_page_id == Some(page_id) {
                    let neighbor = page_lifecycle::next_page_in_session_on_close(
                        &state.page_order,
                        &state.page_sessions,
                        page_id,
                    )
                    .filter(|candidate| state.page_browsers.contains_key(candidate));
                    if let Some(neighbor) = neighbor {
                        state.active_page_id = Some(neighbor);
                    }
                }
            }
        });
        if let Some(host) = browser.host() {
            host.close_browser(0);
        }
        return;
    }
    if !detached {
        return;
    }
    let decision = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return WakeDecision::NotDiscarded;
        };
        page_lifecycle::begin_wake(
            &mut state.discarded_pages,
            &mut state.waking_pages,
            page_id,
            true,
        )
    });
    let intent = match decision {
        WakeDecision::AlreadyWaking | WakeDecision::NotDiscarded => return,
        WakeDecision::StartCreate(intent) => intent,
    };
    if !valid_url(&intent.url) {
        let restored = STATE.with(|state| {
            let mut state = state.borrow_mut();
            let state = state.as_mut()?;
            page_lifecycle::fail_wake(&mut state.waking_pages, &mut state.discarded_pages, page_id)
        });
        if let Some(restored) = restored {
            emit(Event::PageDiscarded {
                page_id,
                session_id: restored.session_id,
                url: restored.url,
                title: restored.title,
            });
        }
        return;
    }
    if !create_browser_for_page(&intent.url, &intent.session_id, page_id, true) {
        let restored = STATE.with(|state| {
            let mut state = state.borrow_mut();
            let state = state.as_mut()?;
            page_lifecycle::fail_wake(&mut state.waking_pages, &mut state.discarded_pages, page_id)
        });
        if let Some(restored) = restored {
            emit(Event::PageDiscarded {
                page_id,
                session_id: restored.session_id,
                url: restored.url,
                title: restored.title,
            });
        }
        emit(Event::Error {
            message: "Impossible de recréer la page dans la fenêtre CEF demandée.".into(),
        });
    }
}

fn active_id() -> Option<i32> {
    STATE.with(|s| s.borrow().as_ref()?.active_page_id)
}

/// Une page d’arrière-plan ne prend ni l’affichage ni le clavier, même si
/// Chromium lui donne le focus à sa création ou à la fin de son chargement.
fn holds_in_background(
    active_page_id: Option<i32>,
    background_pages: &HashSet<i32>,
    page_id: i32,
) -> bool {
    active_page_id != Some(page_id) && background_pages.contains(&page_id)
}

fn is_background_page(page_id: i32) -> bool {
    STATE.with(|state| {
        state.borrow().as_ref().is_some_and(|state| {
            holds_in_background(state.active_page_id, &state.background_pages, page_id)
        })
    })
}
fn browsers() -> Vec<Browser> {
    STATE.with(|s| {
        s.borrow()
            .as_ref()
            .map(|s| s.browsers.clone())
            .unwrap_or_default()
    })
}

fn live_browsers() -> Vec<Browser> {
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .map(|state| state.live_browsers.values().cloned().collect())
            .unwrap_or_default()
    })
}

fn close_runtime(force: bool) {
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.closing = true;
            state.visible = false;
        }
    });
    let pages = live_browsers();
    if pages.is_empty() {
        emit(Event::Closed);
        quit_message_loop();
        return;
    }
    for browser in pages {
        if let Some(host) = browser.host() {
            if crate::native_chrome::enabled() {
                crate::native_window_guard::suspend(host.window_handle().0 as _);
            }
            host.close_browser(i32::from(force));
        }
    }
}

fn ensure_request_context(session_id: &str) -> Result<(), String> {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return Err("État CEF indisponible.".to_owned());
        };
        state.contexts.register(session_id, &state.config.profile)
    })
}

fn request_context_session_id(context: &mut RequestContext) -> Option<String> {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut()?;
        state.contexts.identify(context)
    })
}

fn page_session_id(page_id: i32) -> Option<String> {
    STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        let page_id = state
            .browser_page_ids
            .get(&page_id)
            .copied()
            .unwrap_or(page_id);
        state
            .page_sessions
            .get(&page_id)
            .cloned()
    })
}

fn emit_restore_complete() {
    let order = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        Some((
            state
                .page_order
                .iter()
                .filter_map(|id| {
                    state
                        .page_sessions
                        .get(id)
                        .map(|session_id| (*id, session_id.clone()))
                })
                .collect::<Vec<_>>(),
            state.active_page_id,
        ))
    });
    if let Some((page_order, active_page_id)) = order {
        emit(Event::RestoreComplete {
            page_order,
            active_page_id,
        });
    }
}

fn create_browser(url: &str, session_id: &str, restore_index: Option<usize>) -> bool {
    create_browser_with_focus(url, session_id, restore_index, false)
}

/// Ouvre une page sans quitter celle que l’utilisateur regarde.
fn create_background_browser(url: &str, session_id: &str) -> bool {
    create_browser_internal(url, session_id, None, false, None, false, false)
}

fn create_browser_for_page(
    url: &str,
    session_id: &str,
    page_id: i32,
    detached: bool,
) -> bool {
    create_browser_internal(url, session_id, None, false, Some(page_id), detached, true)
}

fn create_browser_with_focus(
    url: &str,
    session_id: &str,
    restore_index: Option<usize>,
    focus_address: bool,
) -> bool {
    create_browser_internal(
        url,
        session_id,
        restore_index,
        focus_address,
        None,
        false,
        true,
    )
}

fn create_browser_internal(
    url: &str,
    session_id: &str,
    restore_index: Option<usize>,
    focus_address: bool,
    page_id: Option<i32>,
    detached: bool,
    select_new: bool,
) -> bool {
    let Some((config, appearance)) = STATE.with(|s| {
        s.borrow()
            .as_ref()
            .map(|s| (s.config.clone(), s.appearance))
    }) else {
        return false;
    };
    if !page_creation_allowed(url, config.surface_policy.as_ref()) {
        command_error("Adresse de page refusée par le routeur CEF.");
        return false;
    }
    if !STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id))
    }) {
        emit(Event::Error {
            message: "Session navigateur inconnue; création de page refusée.".into(),
        });
        return false;
    }
    if let Err(message) = ensure_request_context(session_id) {
        emit(Event::Error { message });
        return false;
    }
    let window = WindowInfo {
        runtime_style: RuntimeStyle::CHROME,
        ..Default::default()
    };
    let window = if detached {
        crate::native_chrome::detached_window_info(config.bounds)
    } else if crate::native_chrome::enabled() {
        crate::native_chrome::window_info(config.bounds)
    } else {
        window.set_as_child(
            sys::HWND(config.parent_window as *mut _),
            &rect(config.bounds),
        )
    };
    let mut client = BrowserClient::new(
        select_new,
        true,
        restore_index,
        focus_address,
        page_id,
        detached,
    );
    let settings = BrowserSettings {
        background_color: initial_background(appearance),
        ..Default::default()
    };
    let created = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        let Some(context) = state.contexts.get_mut(session_id) else {
            return false;
        };
        browser_host_create_browser(
            Some(&window),
            Some(&mut client),
            Some(&CefString::from(url)),
            Some(&settings),
            None,
            Some(context),
        ) == 1
    });
    if !created {
        emit(Event::Error {
            message: "Création de l’onglet Chromium impossible.".into(),
        });
        return false;
    }
    true
}

fn create_offscreen_renderer_browser() -> bool {
    let context = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .and_then(|state| state.offscreen_context.clone())
    });
    let Some(mut context) = context else {
        return false;
    };
    let window = crate::offscreen_renderer::window_info();
    let settings = crate::offscreen_renderer::browser_settings();
    let mut client = OffscreenClient::new();
    browser_host_create_browser(
        Some(&window),
        Some(&mut client),
        Some(&CefString::from(crate::offscreen_renderer::TARGET_URL)),
        Some(&settings),
        None,
        Some(&mut context),
    ) == 1
}

/// Explique un refus sans interrompre la session de navigation.
pub(crate) fn command_error(message: &str) {
    emit(Event::Notice {
        message: message.into(),
    });
}

pub(crate) fn refuse_when_capture_locked() -> bool {
    let locked = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.capture_locked)
    });
    if locked {
        command_error("Termine la sélection ou l’import avant de changer de page.");
    }
    locked
}

pub(crate) fn is_detached(browser_id: i32) -> bool {
    let page_id = logical_page_id(browser_id);
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.detached_pages.contains(&page_id))
    })
}

pub(crate) fn close_chrome_page(source: Option<i32>) {
    let restoring = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_none_or(|state| state.closing || state.restore_target.is_some())
    });
    if restoring {
        command_error("Le navigateur termine son initialisation ou sa fermeture.");
    } else if let Some(page_id) = source.map(logical_page_id) {
        close_page(page_id);
    }
}

pub(crate) fn open_chrome_page(source: Option<i32>, url: &str, focus_address: bool) {
    let Some(session_id) = source.and_then(page_session_id) else {
        command_error("La commande Chromium ne désigne aucune session connue.");
        return;
    };
    let unavailable = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_none_or(|state| state.closing || state.restore_target.is_some())
    });
    if unavailable {
        command_error("Le navigateur termine son initialisation ou sa fermeture.");
        return;
    }
    if url.starts_with("chrome://") {
        let existing = browsers().into_iter().find(|browser| {
            page_session_id(browser.identifier()).as_deref() == Some(session_id.as_str())
                && browser.main_frame().is_some_and(|frame| {
                    CefString::from(&frame.url())
                        .to_string()
                        .trim_end_matches('/')
                        == url.trim_end_matches('/')
                })
        });
        if let Some(existing) = existing {
            activate_page(existing.identifier());
            return;
        }
    }
    if !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES) {
        command_error("Le navigateur est limité à 32 pages ouvertes.");
        return;
    }
    let _ = create_browser_with_focus(url, &session_id, None, focus_address);
}

pub(crate) fn select_chrome_page(selection: crate::native_commands::Selection) {
    let target = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        if state.closing || state.restore_target.is_some() {
            return None;
        }
        page_lifecycle::select_page_in_session(
            &state.page_order,
            &state.page_sessions,
            state.active_page_id,
            selection,
        )
    });
    if let Some(target) = target {
        activate_page(target);
    }
}

fn presentation_phase_for_page(
    visible: bool,
    is_active: bool,
    first_load_completed: bool,
) -> PresentationPhase {
    if !visible || !is_active {
        PresentationPhase::Hidden
    } else if first_load_completed {
        PresentationPhase::Visible
    } else {
        PresentationPhase::Preparing
    }
}

fn first_load_grace_expired(created_at: Option<Instant>, now: Instant) -> bool {
    created_at.is_some_and(|created| {
        now.saturating_duration_since(created) >= FIRST_LOAD_PRESENTATION_GRACE
    })
}

fn is_meaningful_page_ready_title(title: &str, url: &str) -> bool {
    let title = title.trim();
    let url = url.trim();
    !title.is_empty()
        && !url.is_empty()
        && url != "about:blank"
        && title != "about:blank"
        && !title.starts_with("__TRACK_CONTENT_BOOKMARK_RESULT__:")
        && !title.eq_ignore_ascii_case(url)
}

fn mark_page_ready(browser: &Browser, invalidate_metrics: bool) {
    let page_id = logical_page_id(browser.identifier());
    let newly_ready = STATE.with(|state| {
        state.borrow_mut().as_mut().is_some_and(|state| {
            state.page_sessions.contains_key(&page_id)
                && state.first_load_completed.insert(page_id)
        })
    });
    if !newly_ready {
        return;
    }
    if invalidate_metrics && let Some(host) = browser.host() {
        crate::native_metrics::invalidate(host.window_handle().0 as _);
    }
    let presentation = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .map(|state| (state.config.bounds, state.visible, state.active_page_id))
    });
    if let Some((bounds, visible, active_page_id)) = presentation {
        let phase = show_active(bounds, visible);
        if visible
            && active_page_id == Some(page_id)
            && phase == Some(PresentationPhase::Preparing)
        {
            let _ = post_delayed_task(
                ThreadId::UI,
                Some(&mut WindowReady::new(page_id, false)),
                32,
            );
        }
    }
}

fn show_active(bounds: Bounds, visible: bool) -> Option<PresentationPhase> {
    let (revision, failed_revision) = STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .map(|state| {
                (
                    state.presentation_revision,
                    state.presentation_failed_revision,
                )
            })
            .unwrap_or_default()
    });
    let visible = visible && failed_revision != Some(revision);
    let selected = active_id();
    let first_load_completed = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        let Some(page_id) = selected else {
            return false;
        };
        if state.first_load_completed.contains(&page_id) {
            return true;
        }
        if first_load_grace_expired(state.page_created_at.get(&page_id).copied(), Instant::now()) {
            state.first_load_completed.insert(page_id);
            return true;
        }
        false
    });
    let selected_window = active()
        .and_then(|browser| browser.host())
        .map(|host| host.window_handle().0);
    let mut updated = HashSet::new();
    let mut active_phase = None;
    for browser in browsers() {
        let page_id = logical_page_id(browser.identifier());
        if STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.config.controlled && !state.closing)
        }) {
            crate::page_targets::ensure(&browser);
        }
        let is_detached = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.detached_pages.contains(&page_id))
        });
        if is_detached {
            let phase = if visible {
                PresentationPhase::Visible
            } else {
                PresentationPhase::Hidden
            };
            if let Some(host) = browser.host() {
                crate::native_window_guard::set_detached_phase(
                    host.window_handle().0 as windows_sys::Win32::Foundation::HWND,
                    phase,
                );
            }
            if Some(page_id) == selected {
                active_phase = Some(phase);
            }
            continue;
        }
        let window = browser.host().map(|host| host.window_handle().0);
        let has_valid_window = window.is_some_and(|handle| !handle.is_null());
        if crate::native_chrome::enabled() && has_valid_window && !updated.insert(window) {
            continue;
        }
        let is_active = if crate::native_chrome::enabled() && has_valid_window {
            window == selected_window
        } else {
            Some(page_id) == selected
        };
        let requested_phase = presentation_phase_for_page(visible, is_active, first_load_completed);
        match update_view(browser.clone(), bounds, requested_phase) {
            Ok(phase) => {
                if is_active {
                    active_phase = Some(phase);
                }
            }
            Err(message) => {
                let _ = update_view(browser.clone(), bounds, PresentationPhase::Hidden);
                if is_active {
                    STATE.with(|state| {
                        if let Some(state) = state.borrow_mut().as_mut()
                            && state.presentation_revision == revision
                        {
                            state.presentation_phase = PresentationPhase::Hidden;
                            state.presentation_failed_revision = Some(revision);
                        }
                    });
                    emit(Event::PresentationError {
                        presentation_revision: revision,
                        message,
                    });
                    active_phase = Some(PresentationPhase::Hidden);
                }
            }
        }
    }
    if let Some(phase) = active_phase {
        report_presentation(revision, phase);
    }
    active_phase
}

fn report_presentation(revision: u64, phase: PresentationPhase) {
    let should_emit = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        if state.presentation_revision != revision
            || state.last_presentation_event == Some((revision, phase))
        {
            return false;
        }
        state.presentation_phase = phase;
        state.last_presentation_event = Some((revision, phase));
        true
    });
    if should_emit {
        emit(Event::PresentationChanged {
            presentation_revision: revision,
            phase,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ChildVisibilitySync {
    call_cef_show: bool,
    call_cef_hide: bool,
    call_win32_show: bool,
    call_win32_hide: bool,
}

fn phase_for_unready_native_window(requested_phase: PresentationPhase) -> PresentationPhase {
    if requested_phase == PresentationPhase::Hidden {
        PresentationPhase::Hidden
    } else {
        PresentationPhase::Preparing
    }
}

fn reconcile_native_child_visibility(
    want_visible: bool,
    cef_visible: bool,
    win32_visible: bool,
) -> ChildVisibilitySync {
    if want_visible {
        ChildVisibilitySync {
            call_cef_show: !cef_visible,
            call_cef_hide: false,
            call_win32_show: !win32_visible,
            call_win32_hide: false,
        }
    } else {
        ChildVisibilitySync {
            call_cef_show: false,
            call_cef_hide: cef_visible,
            call_win32_show: false,
            call_win32_hide: win32_visible,
        }
    }
}

fn update_view(
    mut browser: Browser,
    bounds: Bounds,
    requested_phase: PresentationPhase,
) -> Result<PresentationPhase, String> {
    if crate::native_chrome::enabled() {
        let parent = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .map(|state| (state.config.parent_window, state.config.parent_process_id))
        });
        let (Some((parent, parent_pid)), Some(host)) = (parent, browser.host()) else {
            return Ok(PresentationPhase::Hidden);
        };
        let child = host.window_handle().0 as windows_sys::Win32::Foundation::HWND;
        if child.is_null() {
            return Ok(phase_for_unready_native_window(requested_phase));
        }
        if requested_phase == PresentationPhase::Hidden {
            return crate::native_chrome::display(
                parent as _,
                parent_pid,
                child,
                bounds,
                PresentationPhase::Hidden,
            );
        }

        // Attach the native tree under an empty drawing region first when it
        // has not been hosted yet or is not ready to become visible. UI
        // Automation can then measure the real Chrome toolbar without any
        // Chromium pixels appearing in the app before placement is complete.
        if requested_phase != PresentationPhase::Visible
            || crate::native_chrome::viewport(child).is_none()
        {
            let phase = crate::native_chrome::display(
                parent as _,
                parent_pid,
                child,
                bounds,
                PresentationPhase::Preparing,
            )?;
            if requested_phase != PresentationPhase::Visible {
                return Ok(phase);
            }
        }
        let profile = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .map(|state| state.config.profile.clone())
        });
        if let Some(profile) = profile {
            match crate::native_chrome::initialize_bookmark_bar(&profile, &host)? {
                crate::native_chrome::BookmarkBarPreparation::Ready => {
                    return crate::native_chrome::display(
                        parent as _,
                        parent_pid,
                        child,
                        bounds,
                        PresentationPhase::Visible,
                    );
                }
                crate::native_chrome::BookmarkBarPreparation::Pending
                | crate::native_chrome::BookmarkBarPreparation::Changed => {
                    return crate::native_chrome::display(
                        parent as _,
                        parent_pid,
                        child,
                        bounds,
                        PresentationPhase::Preparing,
                    );
                }
            }
        }
        return crate::native_chrome::display(
            parent as _,
            parent_pid,
            child,
            bounds,
            PresentationPhase::Visible,
        );
    }
    if let Some(view) = browser_view_get_for_browser(Some(&mut browser))
        && let Some(window) = view.window()
    {
        // CefWindow::set_bounds changes the Views root as well as the HWND.
        // For this native-hosted Chrome child it resets the origin and can leave
        // the BrowserView blank. Use the child HWND as in CEF's Windows sample;
        // one synchronous operation owns both position and size on this thread.
        let parent = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .map(|state| state.config.parent_window)
        });
        let child = window.window_handle().0 as windows_sys::Win32::Foundation::HWND;
        if let Some(parent) = parent {
            crate::placement::apply(parent as _, child, bounds)?;
        }
        let want_visible = requested_phase == PresentationPhase::Visible;
        let cef_visible = window.is_visible() != 0;
        let win32_visible = !child.is_null() && unsafe { IsWindowVisible(child) != 0 };
        let sync = reconcile_native_child_visibility(want_visible, cef_visible, win32_visible);
        if sync.call_cef_show {
            window.show();
        } else if sync.call_cef_hide {
            window.hide();
        }
        if !child.is_null() {
            let post_win32_visible = unsafe { IsWindowVisible(child) != 0 };
            if sync.call_win32_show && !post_win32_visible {
                // SAFETY: Child HWND belongs to this CEF UI thread; restores WS_VISIBLE
                // immediately if the UI v2 compositor hid it asynchronously on screen switch.
                unsafe {
                    ShowWindow(child, SW_SHOWNOACTIVATE);
                }
            } else if sync.call_win32_hide && post_win32_visible {
                // SAFETY: Child HWND belongs to this CEF UI thread.
                unsafe {
                    ShowWindow(child, SW_HIDE);
                }
            }
        }
        return Ok(requested_phase);
    }
    Ok(PresentationPhase::Hidden)
}

pub fn post(command: Command) {
    let _ = post_task(ThreadId::UI, Some(&mut HostTask::new(command)));
}

pub fn initialized() -> bool {
    INITIALIZED.load(Ordering::Acquire)
}

pub fn peer_closed() {
    PEER_CLOSED.store(true, Ordering::Release);
    request_close();
}

pub(crate) fn ipc_connected() -> bool {
    !PEER_CLOSED.load(Ordering::Acquire)
}

pub(crate) fn request_orphan_close() {
    request_close();
}

fn request_close() {
    if !CLOSE_REQUESTED.swap(true, Ordering::AcqRel) && INITIALIZED.load(Ordering::Acquire) {
        post(Command::Close);
    }
}

fn emit_page_metadata(browser: &Browser, title: Option<String>) {
    let Some(frame) = browser.main_frame() else {
        return;
    };
    let browser_id = browser.identifier();
    let page_id = logical_page_id(browser_id);
    let Some(session_id) = page_session_id(page_id) else {
        return;
    };
    let raw_url = CefString::from(&frame.url()).to_string();
    let url = STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            let metadata = state
                .page_metadata
                .entry(page_id)
                .or_insert_with(|| (String::new(), String::new()));
            let merged = page_lifecycle::merge_non_empty_url(&metadata.1, &raw_url);
            if let Some(title) = title.as_ref().filter(|title| !title.is_empty()) {
                metadata.0 = title.clone();
            }
            metadata.1 = merged.clone();
            merged
        } else {
            raw_url.clone()
        }
    });
    let favicon_expired = STATE.with(|state| {
        state
            .borrow_mut()
            .as_mut()
            .is_some_and(|state| state.favicons.navigated(page_id, &url))
    });
    if favicon_expired {
        emit(Event::FaviconUpdated {
            page_id,
            favicon_key: None,
            png_base64: None,
        });
    }
    emit(Event::Page {
        page_id,
        session_id,
        title: title.unwrap_or_default(),
        url,
    });
}

fn activate_page(identifier: i32) {
    let (discarding, wake_decision) = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return (false, WakeDecision::NotDiscarded);
        };
        state.background_pages.remove(&identifier);
        if state.discarding_pages.contains(&identifier) {
            state.active_page_id = Some(identifier);
            state.pending_activation_pages.insert(identifier);
            return (true, WakeDecision::NotDiscarded);
        }
        let decision = page_lifecycle::begin_wake(
            &mut state.discarded_pages,
            &mut state.waking_pages,
            identifier,
            false,
        );
        if !matches!(decision, WakeDecision::NotDiscarded) {
            state.active_page_id = Some(identifier);
        }
        (false, decision)
    });
    if discarding {
        return;
    }
    match wake_decision {
        WakeDecision::AlreadyWaking => return,
        WakeDecision::StartCreate(intent) => {
            if !create_browser_for_page(
                &intent.url,
                &intent.session_id,
                identifier,
                intent.detached,
            ) {
                let restored = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let state = state.as_mut()?;
                    page_lifecycle::fail_wake(
                        &mut state.waking_pages,
                        &mut state.discarded_pages,
                        identifier,
                    )
                });
                if let Some(restored) = restored {
                    emit(Event::PageDiscarded {
                        page_id: identifier,
                        session_id: restored.session_id,
                        url: restored.url,
                        title: restored.title,
                    });
                }
                emit(Event::Error {
                    message: "Impossible de réveiller l’onglet Chromium mis en veille.".into(),
                });
            }
            return;
        }
        WakeDecision::NotDiscarded => {}
    }
    let (bounds, visible, exists) = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return (
                Bounds {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    occlusion: None,
                    local_tools_menu_open: false,
                    trigger_rect: None,
                },
                false,
                false,
            );
        };
        let exists = state.page_browsers.contains_key(&identifier)
            || state
                .browsers
                .iter()
                .any(|browser| browser.identifier() == identifier);
        if exists {
            state.active_page_id = Some(identifier);
        }
        (state.config.bounds, state.visible, exists)
    });
    if exists {
        let phase = show_active(bounds, visible);
        if phase == Some(PresentationPhase::Visible)
            && let Some(browser) = page(identifier)
            && let Some(host) = browser.host()
        {
            host.set_focus(1);
        }
        if let Some(session_id) = page_session_id(identifier) {
            emit(Event::Activated {
                page_id: identifier,
                session_id,
            });
        }
        let detached = STATE.with(|state| {
            state
                .borrow()
                .as_ref()
                .is_some_and(|state| state.detached_pages.contains(&identifier))
        });
        if !detached {
            let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(identifier, false)));
        }
    }
}

wrap_task! {
    struct WindowReady { identifier: i32, focus_address: bool }
    impl Task {
        fn execute(&self) {
            if STATE.with(|state| {
                state
                    .borrow()
                    .as_ref()
                    .is_some_and(|state| state.detached_pages.contains(&self.identifier))
            }) {
                return;
            }
            let browser = page(self.identifier);
            let Some(browser) = browser else { return; };
            let Some(host) = browser.host() else { return; };
            let window = host.window_handle().0;
            // Chrome style calls OnAfterCreated before the BrowserView joins its
            // native child Widget. Wait for CEF to finish that construction.
            if window.is_null() {
                let _ = post_delayed_task(ThreadId::UI, Some(&mut WindowReady::new(self.identifier, self.focus_address)), 10);
                return;
            }
            if browser.is_popup()!=0 {crate::native_metrics::register_popup(window as _);}
            let is_active = active().is_some_and(|active| {
                logical_page_id(active.identifier()) == self.identifier
            });
            let (bounds, visible, closing, revision, failed_revision) = STATE.with(|s| {
                let s = s.borrow(); let s = s.as_ref().expect("CEF initialized state");
                (s.config.bounds, s.visible, s.closing, s.presentation_revision, s.presentation_failed_revision)
            });
            let phase = show_active(bounds, visible);
            let attached_window = if crate::native_chrome::enabled() {
                crate::native_chrome::viewport(window as _).map(|window| window as u64)
            } else {
                Some(window as u64)
            };
            if attached_window.is_none() && !closing && failed_revision != Some(revision) {
                let _ = post_delayed_task(ThreadId::UI, Some(&mut WindowReady::new(self.identifier, self.focus_address)), 16);
                return;
            }
            if is_active
                && let (Some(window), Some(session_id)) =
                    (attached_window, page_session_id(self.identifier))
            {
                let should_emit = STATE.with(|state| {
                    let mut state = state.borrow_mut();
                    let Some(state) = state.as_mut() else {
                        return false;
                    };
                    if state.last_created_active == Some(self.identifier) {
                        false
                    } else {
                        state.last_created_active = Some(self.identifier);
                        true
                    }
                });
                if should_emit {
                    emit(Event::Created { page_id: self.identifier, window, session_id });
                }
            }
            emit_page_metadata(&browser, None);
            if is_active
                && phase == Some(PresentationPhase::Preparing)
                && visible
                && !closing
                && failed_revision != Some(revision)
            {
                let _ = post_delayed_task(ThreadId::UI, Some(&mut WindowReady::new(self.identifier, self.focus_address)), 16);
            }
            if is_active && phase == Some(PresentationPhase::Visible) && visible && !closing && self.focus_address {
                let command = unsafe { sys::cef_id_for_command_id_name(c"IDC_FOCUS_LOCATION".as_ptr()) };
                if command >= 0 && host.can_execute_chrome_command(command) != 0 {
                    host.execute_chrome_command(command, WindowOpenDisposition::CURRENT_TAB);
                }
            }
            if closing { host.close_browser(0); }
        }
    }
}

wrap_task! {
    struct HostTask { command: Command }
    impl Task {
        fn execute(&self) {
            match &self.command {
                Command::Close => {
                    close_runtime(false);
                }
                Command::Bounds { bounds, visible, presentation_revision } => {
                    let accepted = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let Some(state) = state.as_mut() else { return false; };
                        if !crate::protocol::accepts_bounds_revision(
                            state.presentation_revision,
                            *presentation_revision,
                        ) {
                            return false;
                        }
                        state.config.bounds = *bounds;
                        state.visible = *visible;
                        state.presentation_revision = *presentation_revision;
                        state.presentation_failed_revision = None;
                        state.last_presentation_event = None;
                        state.presentation_phase = if *visible {
                            PresentationPhase::Preparing
                        } else {
                            PresentationPhase::Hidden
                        };
                        true
                    });
                    if accepted {
                        let phase = show_active(*bounds, *visible);
                        if *visible
                            && phase == Some(PresentationPhase::Preparing)
                            && let Some(active_page) = active_id()
                        {
                            let _ = post_delayed_task(
                                ThreadId::UI,
                                Some(&mut WindowReady::new(active_page, false)),
                                32,
                            );
                        }
                    }
                }
                Command::RegisterSession { session_id } => {
                    let already_registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    let at_capacity = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.len() >= 32));
                    if !already_registered && at_capacity {
                        command_error("Le navigateur est limité à 32 sessions.");
                    } else if let Err(message) = ensure_request_context(session_id) {
                        emit(Event::Error { message });
                    } else {
                        STATE.with(|state| {
                            if let Some(state) = state.borrow_mut().as_mut()
                                && !state.config.session_ids.iter().any(|id| id == session_id)
                            {
                                state.config.session_ids.push(session_id.clone());
                            }
                        });
                    }
                }
                Command::BeginRestore { page_count, active_index } => {
                    let outcome = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let Some(state) = state.as_mut() else { return BeginRestoreOutcome::Rejected; };
                        begin_restore(
                            &mut state.restore_plan,
                            &mut state.restore_target,
                            &mut state.restore_slots,
                            &state.page_order,
                            state.browsers.len(),
                            (*active_index, *page_count),
                        )
                    });
                    match outcome {
                        BeginRestoreOutcome::Started => {}
                        // A repeated begin for the same plan is safe: keep the
                        // original progress counter and let its queued pages finish.
                        BeginRestoreOutcome::Duplicate => return,
                        BeginRestoreOutcome::Rejected => {
                            emit(Event::Error { message: "La restauration des pages CEF est invalide ou incompatible avec les pages ouvertes.".into() });
                            return;
                        }
                    }
                }
                Command::RestorePage { url, session_id, restore_index, title, load } => {
                    let registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    if !valid_url(url) || !valid_session_id(session_id) || !registered {
                        emit(Event::Error { message: "Adresse refusée dans la restauration des pages CEF.".into() });
                        return;
                    }
                    let accepted = STATE.with(|state| {
                        let state = state.borrow();
                        let Some(state) = state.as_ref() else { return false; };
                        let Some((active_index, expected)) = state.restore_target else { return false; };
                        if *restore_index == active_index || *restore_index >= expected { return false; }
                        state.restore_slots.as_ref().is_some_and(|slots| slots.get(*restore_index).is_some_and(Option::is_none))
                    });
                    if !accepted {
                        emit(Event::Error { message: "Page de restauration CEF inattendue.".into() });
                        return;
                    }
                    if *load {
                        if !create_browser(url, session_id, Some(*restore_index)) {
                            STATE.with(|state| {
                                if let Some(state) = state.borrow_mut().as_mut() {
                                    state.restore_target = None;
                                    state.restore_plan = None;
                                    state.restore_slots = None;
                                }
                            });
                            emit_restore_complete();
                        }
                        return;
                    }
                    let page_id = dormant_restore_page_id(*restore_index);
                    let completed = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let state = state.as_mut()?;
                        state.page_sessions.insert(page_id, session_id.clone());
                        state.page_metadata.insert(page_id, (title.clone(), url.clone()));
                        state.discarded_pages.insert(
                            page_id,
                            DiscardedPage {
                                session_id: session_id.clone(),
                                url: url.clone(),
                                title: title.clone(),
                            },
                        );
                        let progress = assign_restore_slot(
                            &mut state.restore_target,
                            &mut state.restore_slots,
                            &mut state.page_order,
                            &mut state.active_page_id,
                            *restore_index,
                            page_id,
                        )?;
                        if progress == RestoreProgress::Complete {
                            state.restore_slots = None;
                            let order = state
                                .page_order
                                .iter()
                                .filter_map(|id| {
                                    state
                                        .page_sessions
                                        .get(id)
                                        .map(|sid| (*id, sid.clone()))
                                })
                                .collect::<Vec<_>>();
                            Some(Some((order, state.active_page_id)))
                        } else {
                            Some(None)
                        }
                    });
                    let Some(completed) = completed else {
                        emit(Event::Error { message: "Page de restauration CEF inattendue.".into() });
                        return;
                    };
                    // Emit PageDiscarded BEFORE RestoreComplete so Desktop knows URL and title first.
                    emit(Event::PageDiscarded {
                        page_id,
                        session_id: session_id.clone(),
                        url: url.clone(),
                        title: title.clone(),
                    });
                    if let Some((page_order, active_page_id)) = completed {
                        emit(Event::RestoreComplete {
                            page_order,
                            active_page_id,
                        });
                    }
                }
                Command::NewPage { session_id } => {
                    let registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    if !registered {
                        emit(Event::Error { message: "Session navigateur inconnue; création de page refusée.".into() });
                    } else if !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES) {
                        command_error("Le navigateur est limité à 32 pages ouvertes.");
                    } else {
                        let _ = create_browser_with_focus(
                            crate::native_commands::NEW_PAGE_URL,
                            session_id,
                            None,
                            true,
                        );
                    }
                }
                Command::OpenUrlInSession { url, session_id, background } => {
                    let registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    if !registered || !valid_session_id(session_id) || !valid_navigation_url(url) {
                        command_error("Session ou adresse de destination invalide.");
                    } else if !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES) {
                        command_error("Le navigateur est limité à 32 pages ouvertes.");
                    } else if *background {
                        let _ = create_background_browser(url, session_id);
                    } else {
                        let _ = create_browser(url, session_id, None);
                    }
                }
                Command::SetAppearance { appearance } => {
                    if let Some(appearance) = BrowserAppearance::from_token(appearance) {
                        apply_appearance(appearance);
                    }
                }
                Command::FocusAddress => {
                    if let Some(host) = active().and_then(|browser| browser.host()) {
                        // Resolve the command against the installed CEF runtime.
                        let command = unsafe { sys::cef_id_for_command_id_name(c"IDC_FOCUS_LOCATION".as_ptr()) };
                        if command >= 0 && host.can_execute_chrome_command(command) != 0 {
                            host.execute_chrome_command(command, WindowOpenDisposition::CURRENT_TAB);
                        }
                    }
                }
                Command::ActivatePage { page_id } => activate_page(*page_id),
                Command::DiscardPage { page_id } => discard_page(*page_id),
                Command::DetachPage { page_id } => set_page_detached(*page_id, true),
                Command::ReattachPage { page_id } => set_page_detached(*page_id, false),
                Command::ClosePage { page_id } => close_page(*page_id),
                Command::SetCaptureLock { locked } => STATE.with(|state| {
                    if let Some(state) = state.borrow_mut().as_mut() {
                        state.capture_locked = *locked;
                    }
                }),
                Command::Navigate { page_id, url } => {
                    let policy = current_surface_policy();
                    if navigation_allowed(url, policy.as_ref()) {
                        if let Some(browser) = page(*page_id)
                            && let Some(frame) = browser.main_frame()
                        {
                            frame.load_url(Some(&CefString::from(url.as_str())));
                        }
                    } else {
                        emit(Event::NavigationBlocked { target: url.clone() });
                    }
                }
                Command::ExecuteJavaScript { page_id, script } => {
                    let allowed = current_surface_policy().is_some()
                        && !script.is_empty()
                        && script.len() <= MAX_MESSAGE / 2;
                    if allowed {
                        if let Some(browser) = page(*page_id)
                            && let Some(frame) = browser.main_frame()
                        {
                            frame.execute_java_script(
                                Some(&CefString::from(script.as_str())),
                                Some(&CefString::from(&frame.url())),
                                0,
                            );
                        }
                    } else {
                        emit(Event::Error {
                            message: "Script refusé par le routeur CEF local.".into(),
                        });
                    }
                }
                Command::EnsureSiteContentFolder { page_id, request_id }
                    if valid_request_id(request_id) => {
                    if let Some(browser) = page(*page_id) {
                        let frame = browser.main_frame();
                        let manager_open = frame.as_ref().is_some_and(|frame| {
                            matches!(CefString::from(&frame.url()).to_string().as_str(), "chrome://bookmarks/" | "chrome://bookmarks")
                        });
                        if !manager_open {
                            emit(Event::BookmarkOperationResult {
                                request_id: request_id.clone(),
                                item_id: None,
                                error: Some("manager_not_open".into()),
                            });
                        } else if let Some(frame) = frame {
                            match bookmark_operation_script(request_id, None, None, 0) {
                                Ok(script) => frame.execute_java_script(
                                    Some(&CefString::from(script.as_str())),
                                    Some(&CefString::from("chrome://bookmarks/")),
                                    0,
                                ),
                                Err(_) => emit(Event::BookmarkOperationResult {
                                    request_id: request_id.clone(),
                                    item_id: None,
                                    error: Some("invalid_request".into()),
                                }),
                            }
                        }
                    }
                }
                Command::ImportBookmark { page_id, request_id, title, url, occurrence, folder_title }
                    if valid_bookmark_import(request_id, title, url, folder_title) => {
                    if let Some(browser) = page(*page_id) {
                        let frame = browser.main_frame();
                        let manager_open = frame.as_ref().is_some_and(|frame| {
                            matches!(CefString::from(&frame.url()).to_string().as_str(), "chrome://bookmarks/" | "chrome://bookmarks")
                        });
                        if !manager_open {
                            emit(Event::BookmarkOperationResult {
                                request_id: request_id.clone(),
                                item_id: None,
                                error: Some("manager_not_open".into()),
                            });
                        } else if let Some(frame) = frame {
                            match bookmark_operation_script(
                                request_id,
                                Some(title),
                                Some(url),
                                *occurrence,
                            ) {
                                Ok(script) => frame.execute_java_script(
                                    Some(&CefString::from(script.as_str())),
                                    Some(&CefString::from("chrome://bookmarks/")),
                                    0,
                                ),
                                Err(_) => emit(Event::BookmarkOperationResult {
                                    request_id: request_id.clone(),
                                    item_id: None,
                                    error: Some("invalid_request".into()),
                                }),
                            }
                        }
                    }
                }
                Command::Back { page_id } => if let Some(browser) = page(*page_id) { browser.go_back(); },
                Command::Forward { page_id } => if let Some(browser) = page(*page_id) { browser.go_forward(); },
                Command::Reload { page_id } => if let Some(browser) = page(*page_id) { browser.reload(); },
                Command::SetOffscreenRendererAuthorization { request_id, lease_id, owner_run_id, url } => {
                    if !valid_request_id(request_id)
                        || !valid_request_id(lease_id)
                        || !valid_offscreen_renderer_run_id(owner_run_id)
                    {
                        emit(Event::Error {
                            message: "Identité de commande OSR invalide.".into(),
                        });
                        return;
                    }
                    let result = STATE.with(|state| {
                        let state = state.borrow();
                        let Some(state) = state.as_ref() else {
                            return Err("Runtime CEF indisponible.".to_owned());
                        };
                        if state.closing || !state.config.offscreen_renderer_enabled {
                            return Err("Surface windowless indisponible.".to_owned());
                        }
                        if state.pending_offscreen_renderer_reset.is_some() {
                            return Err("Une remise au repos OSR est déjà en cours.".to_owned());
                        }
                        if state.offscreen_browser_id.is_none() {
                            return Err("Cible windowless non prête.".to_owned());
                        }
                        update_offscreen_renderer_authorization(
                            lease_id,
                            owner_run_id,
                            url.as_deref(),
                        )
                    });
                    let accepted = result.is_ok();
                    let error = result.err();
                    if accepted && url.is_some() {
                        wake_offscreen_renderer();
                    }
                    if url.is_none() && accepted {
                        match begin_offscreen_renderer_reset(
                            request_id.clone(), lease_id.clone(), owner_run_id.clone(),
                        ) {
                            None => return,
                            Some(Ok(())) => emit_offscreen_renderer_authorization_result(
                                request_id.clone(), lease_id.clone(), owner_run_id.clone(), None,
                            ),
                            Some(Err(error)) => emit_offscreen_renderer_authorization_result(
                                request_id.clone(), lease_id.clone(), owner_run_id.clone(), Some(error),
                            ),
                        }
                        return;
                    }
                    emit(Event::OffscreenRendererAuthorizationResult {
                        request_id: request_id.clone(),
                        lease_id: lease_id.clone(),
                        owner_run_id: owner_run_id.clone(),
                        accepted,
                        error,
                    });
                }
                _ => {}
            }
        }
    }
}

wrap_task! {
    struct DetachedWindowReady { page_id: i32, session_id: String }
    impl Task {
        fn execute(&self) {
            let Some(browser) = page(self.page_id) else { return; };
            let Some(host) = browser.host() else { return; };
            let window = host.window_handle().0 as windows_sys::Win32::Foundation::HWND;
            if window.is_null() {
                let _ = post_delayed_task(
                    ThreadId::UI,
                    Some(&mut DetachedWindowReady::new(
                        self.page_id,
                        self.session_id.clone(),
                    )),
                    16,
                );
                return;
            }
            let owner = STATE.with(|state| {
                state.borrow().as_ref().map(|state| {
                    (
                        state.config.parent_window as windows_sys::Win32::Foundation::HWND,
                        state.config.parent_process_id,
                    )
                })
            });
            let Some((owner, owner_pid)) = owner else { return; };
            if let Err(message) = crate::native_window_guard::bind_detached(
                window,
                owner,
                owner_pid,
                PresentationPhase::Visible,
            ) {
                emit(Event::Error { message });
                host.close_browser(1);
                return;
            }
            if active_id() == Some(self.page_id) {
                host.set_focus(1);
            }
            emit_page_metadata(&browser, None);
            emit(Event::PageDetached {
                page_id: self.page_id,
                session_id: self.session_id.clone(),
                detached: true,
            });
        }
    }
}

wrap_task! {
    struct ParentWatch;
    impl Task {
        fn execute(&self) {
            let window_matches_owner = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| parent_alive(&s.config)));
            // A transient HWND mismatch must not discard an active browser
            // session while its owning process and authenticated IPC remain
            // alive. The independent process-handle watchdog handles process
            // death even if the TCP peer has not closed yet.
            if !window_matches_owner && !crate::host::ipc_connected() {
                close_runtime(true);
            } else {
                if window_matches_owner {
                    let config = STATE.with(|s| {
                        s.borrow().as_ref().map(|s| {
                            let first_load_ready = s
                                .active_page_id
                                .is_some_and(|id| s.first_load_completed.contains(&id));
                            (s.config.bounds, s.visible, first_load_ready)
                        })
                    });
                    if let Some((bounds, visible, first_load_ready)) = config {
                        if crate::native_chrome::enabled() {
                            show_active(bounds, visible);
                        } else if let Some(mut browser) = active()
                            && let Some(view) = browser_view_get_for_browser(Some(&mut browser))
                            && let Some(window) = view.window()
                        {
                            let child =
                                window.window_handle().0 as windows_sys::Win32::Foundation::HWND;
                            let win32_visible =
                                !child.is_null() && unsafe { IsWindowVisible(child) != 0 };
                            if win32_visible != (visible && first_load_ready) {
                                show_active(bounds, visible);
                            }
                        }
                    }
                }
                // The child viewport follows its native parent automatically;
                // live resizing arrives via Bounds. Keep this lifecycle watch
                // sparse; this task only monitors the component's lifecycle.
                let _ = post_delayed_task(ThreadId::UI, Some(&mut ParentWatch::new()), 500);
            }
        }
    }
}

const MAX_SHARED_EXTENSIONS: usize = 32;

fn strip_windows_verbatim_prefix(path: &std::path::Path) -> std::path::PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\UNC\") {
        std::path::PathBuf::from(format!(r"\\{stripped}"))
    } else if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        std::path::PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

fn sanitize_load_extension_dirs(dirs: &[std::path::PathBuf]) -> Option<String> {
    let mut seen = HashSet::new();
    let mut valid = Vec::new();
    for dir in dirs {
        if valid.len() >= MAX_SHARED_EXTENSIONS {
            break;
        }
        let Ok(meta) = std::fs::symlink_metadata(dir) else {
            continue;
        };
        if !meta.file_type().is_dir() {
            continue;
        }
        let Ok(canonical) = std::fs::canonicalize(dir) else {
            continue;
        };
        let manifest = canonical.join("manifest.json");
        let Ok(manifest_meta) = std::fs::symlink_metadata(&manifest) else {
            continue;
        };
        if !manifest_meta.file_type().is_file() {
            continue;
        }
        let display = strip_windows_verbatim_prefix(&canonical);
        let text = display.to_string_lossy();
        if text.is_empty() || text.contains(',') {
            eprintln!("[cef-extensions] skipping extension directory (invalid or contains comma): {text}");
            continue;
        }
        let key = text.to_ascii_lowercase();
        if seen.insert(key) {
            valid.push(text.into_owned());
        }
    }
    (!valid.is_empty()).then(|| valid.join(","))
}

fn is_chrome_extension_download(
    url: &str,
    suggested_name: &str,
    mime_type: &str,
    policy: &SurfacePolicy,
) -> bool {
    if policy.navigation_origins.is_some() {
        return false;
    }
    if mime_type
        .trim()
        .eq_ignore_ascii_case("application/x-chrome-extension")
    {
        return true;
    }
    if suggested_name
        .trim()
        .to_ascii_lowercase()
        .ends_with(".crx")
    {
        return true;
    }
    if let Ok(parsed) = url::Url::parse(url)
        && parsed.scheme() == "https"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && matches!(
            parsed.host_str(),
            Some("clients2.googleusercontent.com" | "clients2.google.com" | "chromewebstore.google.com")
        )
    {
        let path = parsed.path().to_ascii_lowercase();
        if path.contains("/crx") || path.ends_with(".crx") {
            return true;
        }
    }
    false
}

fn mark_managed_download(id: u32) {
    STATE.with(|state| {
        if let Some(state) = state.borrow_mut().as_mut() {
            state.managed_downloads.insert(id);
        }
    });
}

fn is_managed_download(id: u32) -> bool {
    STATE.with(|state| {
        state
            .borrow()
            .as_ref()
            .is_some_and(|state| state.managed_downloads.contains(&id))
    })
}

fn take_managed_download(id: u32) -> bool {
    STATE.with(|state| {
        state
            .borrow_mut()
            .as_mut()
            .is_some_and(|state| state.managed_downloads.remove(&id))
    })
}

wrap_app! {
    struct BrowserApp {
        controlled: bool,
        max_active_renderers: usize,
        shared_extension_dirs: Vec<std::path::PathBuf>,
    }
    impl App {
        fn on_before_command_line_processing(&self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            if process_type.is_none_or(|t| t.to_string().is_empty()) && let Some(line) = command_line {
                crate::native_chrome::configure_startup(line);
                line.append_switch_with_value(
                    Some(&CefString::from("renderer-process-limit")),
                    Some(&CefString::from(self.max_active_renderers.to_string().as_str())),
                );
                if let Some(joined) = sanitize_load_extension_dirs(&self.shared_extension_dirs) {
                    line.append_switch_with_value(
                        Some(&CefString::from("load-extension")),
                        Some(&CefString::from(joined.as_str())),
                    );
                }
                if self.controlled {
                    line.append_switch_with_value(Some(&CefString::from("remote-debugging-port")), Some(&CefString::from("0")));
                    line.append_switch_with_value(Some(&CefString::from("remote-debugging-address")), Some(&CefString::from("127.0.0.1")));
                }
            }
        }
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> { Some(ProcessHandler::new()) }
    }
}

wrap_browser_process_handler! {
    struct ProcessHandler;
    impl BrowserProcessHandler {
        fn default_client(&self) -> Option<Client> {
            // CEF may create Chrome browsers outside our explicit create call,
            // even for a toolbar-less local page. Always receive their lifetime
            // callbacks so unrequested pages can be closed and never escape.
            Some(BrowserClient::new(false, false, None, false, None, false))
        }
        fn on_context_initialized(&self) {
            let config = STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()));
            let Some(config) = config else { return; };
            // Seule la session affichée est ouverte ici. Les autres (32 au plus)
            // créent leur profil à leur première page, dans `create_browser_internal`.
            if let Err(message) = ensure_request_context(&config.session_id) {
                emit(Event::Error { message });
                close_runtime(true);
                return;
            }
            let offscreen_context_ready = if config.offscreen_renderer_enabled {
                match crate::offscreen_renderer::create_context(&config.profile) {
                    Ok(context) => {
                        STATE.with(|state| {
                            if let Some(state) = state.borrow_mut().as_mut() {
                                state.offscreen_context = Some(context);
                            }
                        });
                        true
                    }
                    Err(message) => {
                        // The preview is experimental and must never prevent the Tools page from opening.
                        eprintln!("Surface windowless de rendu indisponible : {message}");
                        false
                    }
                }
            } else {
                false
            };
            // Assign the active restore slot before CEF can replay another profile page.
            let initial_restore_index = config.startup_restore.map(|restore| restore.active_index);
            if !create_browser(&config.url, &config.session_id, initial_restore_index) {
                emit(Event::Error { message: "Création du composant Chromium impossible.".into() });
                close_runtime(true);
                return;
            }
            if offscreen_context_ready && !create_offscreen_renderer_browser() {
                // Keep the visible Tools browser alive; the renderer CLI will fail closed if the preview is absent.
                eprintln!("Création de la surface windowless de rendu impossible.");
            }
            let _ = post_delayed_task(ThreadId::UI, Some(&mut ParentWatch::new()), 500);
        }
    }
}

wrap_client! {
    struct BrowserClient { select_new: bool, explicit_creation: bool, restore_index: Option<usize>, focus_address: bool, page_id: Option<i32>, detached: bool }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(Lifetime::new(self.select_new, self.explicit_creation, self.restore_index, self.focus_address, self.page_id, self.detached)) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(PageLoading::new()) }
        fn focus_handler(&self) -> Option<FocusHandler> { Some(PageFocus::new()) }
        fn keyboard_handler(&self) -> Option<KeyboardHandler> { Some(ShellKeyboardRelay::new()) }
        fn command_handler(&self) -> Option<CommandHandler> { Some(crate::native_commands::Commands::new()) }
        fn context_menu_handler(&self) -> Option<ContextMenuHandler> { Some(crate::native_commands::ContextCommands::new()) }
        fn request_handler(&self) -> Option<RequestHandler> {
            current_surface_policy().map(|_| SurfaceRequest::new())
        }
        fn download_handler(&self) -> Option<DownloadHandler> {
            current_surface_policy().map(|_| SurfaceDownloads::new())
        }
    }
}

wrap_client! {
    struct OffscreenClient;
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(OffscreenLifetime::new()) }
        fn render_handler(&self) -> Option<RenderHandler> { Some(crate::offscreen_renderer::handler()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(OffscreenRequest::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(OffscreenVisibility::new()) }
    }
}

wrap_life_span_handler! {
    struct OffscreenLifetime;
    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: i32,
            _target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: i32,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut i32>,
        ) -> i32 {
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let closing = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return true; };
                state.live_browsers.insert(browser.identifier(), browser.clone());
                state.offscreen_browser_id = Some(browser.identifier());
                state.closing
            });
            if let Some(host) = browser.host() {
                if closing {
                    host.close_browser(1);
                } else {
                    host.was_hidden(1);
                    host.set_windowless_frame_rate(1);
                }
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let identifier = browser.identifier();
            let runtime_closed = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return false; };
                state.live_browsers.remove(&identifier);
                if state.offscreen_browser_id == Some(identifier) {
                    state.offscreen_browser_id = None;
                }
                if !parent_alive(&state.config) { state.closing = true; }
                state.closing && state.live_browsers.is_empty()
            });
            if runtime_closed {
                emit(Event::Closed);
                quit_message_loop();
            }
        }
    }
}

wrap_request_handler! {
    struct OffscreenRequest;
    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: i32,
            _is_redirect: i32,
        ) -> i32 {
            let is_main_frame = frame.is_some_and(|frame| frame.is_main() != 0);
            let Some(request) = request else { return 1; };
            let target = CefString::from(&request.url()).to_string();
            let authorization = active_offscreen_renderer_authorization();
            if offscreen_navigation_allowed(is_main_frame, &target, authorization.as_ref()) {
                0
            } else {
                1
            }
        }
    }
}

fn update_offscreen_renderer_authorization(
    lease_id: &str,
    owner_run_id: &str,
    url: Option<&str>,
) -> Result<(), String> {
    if !valid_request_id(lease_id) || !valid_offscreen_renderer_run_id(owner_run_id) {
        return Err("Identité de bail ou de run OSR invalide.".into());
    }
    let claims = url.map(parse_offscreen_renderer_url).transpose()?;
    if claims
        .as_ref()
        .is_some_and(|claims| claims.run_id != owner_run_id)
    {
        return Err("L’URL autorisée désigne un autre run.".into());
    }

    let mut active = OFFSCREEN_RENDERER_AUTHORIZATION
        .write()
        .map_err(|_| "État d’autorisation OSR indisponible.".to_owned())?;
    match (active.as_ref(), claims) {
        (None, Some(claims)) => {
            *active = Some(ActiveOffscreenRendererAuthorization {
                lease_id: lease_id.to_owned(),
                owner_run_id: owner_run_id.to_owned(),
                url: claims.canonical_url,
            });
            Ok(())
        }
        (Some(current), Some(claims))
            if current.lease_id == lease_id
                && current.owner_run_id == owner_run_id
                && current.url == claims.canonical_url =>
        {
            Ok(())
        }
        (Some(current), Some(_))
            if current.lease_id == lease_id && current.owner_run_id == owner_run_id =>
        {
            Err("L’URL autorisée pour ce bail est déjà fixée et ne peut pas être remplacée.".into())
        }
        (Some(_), Some(_)) => Err("Une autre autorisation OSR est déjà active.".into()),
        (Some(current), None)
            if current.lease_id == lease_id && current.owner_run_id == owner_run_id =>
        {
            *active = None;
            Ok(())
        }
        (None, None) => Ok(()),
        (Some(_), None) => {
            Err("Le bail et le run ne correspondent pas à l’autorisation OSR.".into())
        }
    }
}

fn active_offscreen_renderer_authorization() -> Option<ActiveOffscreenRendererAuthorization> {
    OFFSCREEN_RENDERER_AUTHORIZATION
        .read()
        .ok()
        .and_then(|authorization| authorization.clone())
}

fn offscreen_render_url_allowed(
    target: &str,
    authorization: Option<&ActiveOffscreenRendererAuthorization>,
) -> bool {
    target == crate::offscreen_renderer::TARGET_URL
        || authorization.is_some_and(|active| target == active.url)
}

fn offscreen_render_url_active(
    target: &str,
    authorization: Option<&ActiveOffscreenRendererAuthorization>,
) -> bool {
    authorization.is_some_and(|active| target == active.url)
}

fn offscreen_navigation_allowed(
    is_main_frame: bool,
    target: &str,
    authorization: Option<&ActiveOffscreenRendererAuthorization>,
) -> bool {
    is_main_frame && offscreen_render_url_allowed(target, authorization)
}

fn emit_offscreen_renderer_authorization_result(
    request_id: String,
    lease_id: String,
    owner_run_id: String,
    error: Option<String>,
) {
    emit(Event::OffscreenRendererAuthorizationResult {
        request_id,
        lease_id,
        owner_run_id,
        accepted: error.is_none(),
        error,
    });
}

// `None` means the blank-slot navigation is pending. The release ACK is sent
// only by `on_load_end`, after CEF confirms that the main frame reached it.
fn begin_offscreen_renderer_reset(
    request_id: String,
    lease_id: String,
    owner_run_id: String,
) -> Option<Result<(), String>> {
    let browser = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .offscreen_browser_id
            .and_then(|identifier| state.live_browsers.get(&identifier).cloned())
    });
    let Some(browser) = browser else {
        return Some(Err(
            "Cible windowless non prête pour sa remise au repos.".into()
        ));
    };
    let Some(frame) = browser.main_frame() else {
        return Some(Err("Frame principale windowless indisponible.".into()));
    };
    let current_url = CefString::from(&frame.url()).to_string();
    if current_url == crate::offscreen_renderer::TARGET_URL {
        hide_offscreen_renderer();
        return Some(Ok(()));
    }
    let accepted = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return false;
        };
        if state.pending_offscreen_renderer_reset.is_some() {
            return false;
        }
        state.pending_offscreen_renderer_reset = Some(PendingOffscreenRendererReset {
            request_id,
            lease_id,
            owner_run_id,
        });
        true
    });
    if !accepted {
        return Some(Err("Une remise au repos OSR est déjà en cours.".into()));
    }
    frame.load_url(Some(&CefString::from(
        crate::offscreen_renderer::TARGET_URL,
    )));
    None
}

fn hide_offscreen_renderer() {
    let browser = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .offscreen_browser_id
            .and_then(|identifier| state.live_browsers.get(&identifier).cloned())
    });
    if let Some(browser) = browser
        && let Some(host) = browser.host()
    {
        host.set_windowless_frame_rate(1);
        host.was_hidden(1);
    }
}

fn wake_offscreen_renderer() {
    let browser = STATE.with(|state| {
        let state = state.borrow();
        let state = state.as_ref()?;
        state
            .offscreen_browser_id
            .and_then(|identifier| state.live_browsers.get(&identifier).cloned())
    });
    if let Some(browser) = browser
        && let Some(host) = browser.host()
    {
        // A hidden windowless renderer may stop servicing DevTools commands.
        // Wake it before the controller navigates or evaluates the render page.
        host.set_windowless_frame_rate(60);
        host.was_hidden(0);
    }
}

wrap_load_handler! {
    struct OffscreenVisibility;
    impl LoadHandler {
        fn on_load_start(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return; };
            if frame.is_main() == 0 { return; }
            let authorization = active_offscreen_renderer_authorization();
            let active = offscreen_render_url_active(
                &CefString::from(&frame.url()).to_string(),
                authorization.as_ref(),
            );
            if let Some(host) = browser.host() {
                host.set_windowless_frame_rate(if active { 60 } else { 1 });
                host.was_hidden(if active { 0 } else { 1 });
            }
        }

        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return; };
            if frame.is_main() == 0
                || CefString::from(&frame.url()).to_string()
                    != crate::offscreen_renderer::TARGET_URL
            {
                return;
            }
            let pending = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let state = state.as_mut()?;
                if state.offscreen_browser_id != Some(browser.identifier()) { return None; }
                state.pending_offscreen_renderer_reset.take()
            });
            if let Some(pending) = pending {
                hide_offscreen_renderer();
                emit_offscreen_renderer_authorization_result(
                    pending.request_id,
                    pending.lease_id,
                    pending.owner_run_id,
                    None,
                );
            }
        }
    }
}

wrap_load_handler! {
    struct PageLoading;
    impl LoadHandler {
        fn on_load_end(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _http_status_code: i32,
        ) {
            let (Some(browser), Some(frame)) = (browser, frame) else { return; };
            if frame.is_main() == 0 { return; }
            mark_page_ready(browser, true);
        }

        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: i32,
            can_go_back: i32,
            can_go_forward: i32,
        ) {
            if let Some(browser) = browser {
                emit(Event::NavigationState {
                    page_id: logical_page_id(browser.identifier()),
                    is_loading: is_loading != 0,
                    can_go_back: can_go_back != 0,
                    can_go_forward: can_go_forward != 0,
                });
                if is_loading == 0
                    && browser.main_frame().is_some_and(|frame| {
                        let url = CefString::from(&frame.url()).to_string();
                        !url.is_empty() && url != "about:blank"
                    })
                {
                    mark_page_ready(browser, false);
                }
            }
        }
    }
}

wrap_request_handler! {
    struct SurfaceRequest;
    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: i32,
            _is_redirect: i32,
        ) -> i32 {
            let Some(frame) = frame else { return 0; };
            if frame.is_main() == 0 { return 0; }
            let Some(request) = request else { return 1; };
            let target = CefString::from(&request.url()).to_string();
            if current_surface_policy().as_ref().is_some_and(|policy| {
                !navigation_allowed(&target, Some(policy))
            }) {
                emit(Event::NavigationBlocked { target });
                1
            } else {
                0
            }
        }
    }
}

wrap_download_handler! {
    struct SurfaceDownloads;
    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> i32 {
            let Some(policy) = current_surface_policy() else { return 0; };
            let Some(url) = url else { return 0; };
            let url_str = url.to_string();
            if is_chrome_extension_download(&url_str, "", "", &policy) {
                return 1;
            }
            if let Some(event) = download_blocked_event(&url_str, &policy) {
                emit(event);
                0
            } else {
                1
            }
        }

        fn on_before_download(
            &self,
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> i32 {
            let Some(policy) = current_surface_policy() else { return 1; };
            let (Some(item), Some(suggested_name), Some(callback)) =
                (download_item, suggested_name, callback) else { return 1; };
            let target = CefString::from(&item.url()).to_string();
            let suggested = suggested_name.to_string();
            let mime = CefString::from(&item.mime_type()).to_string();
            if is_chrome_extension_download(&target, &suggested, &mime, &policy) {
                // Delegate .crx / Chrome Web Store packages natively to Chromium Chrome Runtime.
                return 0;
            }
            let decision = before_download_decision(&target, &suggested, &policy);
            let Some(path) = decision.path else {
                emit(Event::DownloadRejected { filename: suggested });
                // Do not call Continue for a rejected suggestion. Returning 1
                // absorbs it; returning 0 would invoke Chrome's default shelf.
                return decision.return_value;
            };
            let Some(parent) = path.parent() else {
                emit(Event::DownloadRejected { filename: suggested });
                return decision.return_value;
            };
            if std::fs::create_dir_all(parent).is_err() {
                emit(Event::DownloadRejected { filename: suggested });
                return decision.return_value;
            }
            let filename = path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let (page_id, page_url) = browser
                .and_then(|browser| {
                    let page_id = logical_page_id(browser.identifier());
                    browser.main_frame().map(|frame| {
                        (page_id, CefString::from(&frame.url()).to_string())
                    })
                })
                .unwrap_or_default();
            let started_at_us = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_micros().min(i64::MAX as u128) as i64)
                .unwrap_or(0);
            let download_id = item.id();
            callback.cont(Some(&CefString::from(path.to_string_lossy().as_ref())), 0);
            mark_managed_download(download_id);
            emit(Event::DownloadStarted {
                filename,
                page_id,
                page_url,
                started_at_us,
            });
            decision.return_value
        }

        fn on_download_updated(
            &self,
            _browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            _callback: Option<&mut DownloadItemCallback>,
        ) {
            let Some(item) = download_item else { return; };
            let download_id = item.id();
            if !is_managed_download(download_id) {
                return;
            }
            if item.is_complete() == 0 && item.is_interrupted() == 0 && item.is_canceled() == 0 {
                return;
            }
            if !take_managed_download(download_id) {
                return;
            }
            let filename = CefString::from(&item.full_path()).to_string();
            let filename = std::path::Path::new(&filename)
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            if filename.is_empty() {
                return;
            }
            emit(Event::DownloadCompleted {
                filename,
                success: item.is_complete() != 0,
            });
        }
    }
}

wrap_focus_handler! {
    struct PageFocus;
    impl FocusHandler {
        fn on_set_focus(&self, browser: Option<&mut Browser>, _source: FocusSource) -> i32 {
            i32::from(browser.is_some_and(|browser| {
                is_background_page(logical_page_id(browser.identifier()))
            }))
        }
        fn on_got_focus(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let page_id = logical_page_id(browser.identifier());
            if active_id() != Some(page_id) && !is_background_page(page_id) {
                activate_page(page_id);
            }
        }
    }
}

/// Une page peut déclarer de nombreuses tailles; Chromium les ordonne déjà.
const MAX_FAVICON_CANDIDATES: usize = 3;

/// Télécharge la première icône, les suivantes servant de repli.
fn request_favicon(browser: &Browser, page_id: i32, generation: u64, mut candidates: Vec<String>) {
    if candidates.is_empty() {
        return;
    }
    let url = candidates.remove(0);
    if let Some(host) = browser.host() {
        host.download_image(
            Some(&CefString::from(url.as_str())),
            1,
            crate::favicons::REQUESTED_DIP,
            0,
            Some(&mut FaviconDownload::new(browser.clone(), page_id, generation, candidates)),
        );
    }
}

wrap_download_image_callback! {
    struct FaviconDownload { browser: Browser, page_id: i32, generation: u64, fallbacks: Vec<String> }
    impl DownloadImageCallback {
        fn on_download_image_finished(&self, _image_url: Option<&CefString>, _http_status_code: i32, image: Option<&mut Image>) {
            let png = image
                .filter(|image| image.is_empty() == 0)
                .and_then(|image| {
                    // CEF refuse des dimensions nulles; `favicons` relit l’en-tête PNG.
                    let (mut width, mut height) = (0, 0);
                    image.as_png(1.0, 1, Some(&mut width), Some(&mut height))
                })
                .map(|value| {
                    let mut bytes = vec![0; value.size()];
                    let read = value.data(Some(&mut bytes), 0);
                    bytes.truncate(read);
                    bytes
                });
            let accepted = png.map_or(Err("image absente"), |png| {
                STATE.with(|state| {
                    state.borrow_mut().as_mut().map_or(Ok(None), |state| {
                        state.favicons.accept(self.page_id, self.generation, &png)
                    })
                })
            });
            match accepted {
                Ok(Some(favicon)) => emit(Event::FaviconUpdated {
                    page_id: self.page_id,
                    favicon_key: Some(favicon.key),
                    png_base64: Some(favicon.png_base64),
                }),
                Ok(None) => {}
                // Le badge à lettre reste affiché si aucun candidat n’est utilisable.
                Err(_) => request_favicon(&self.browser, self.page_id, self.generation, self.fallbacks.clone()),
            }
        }
    }
}

wrap_display_handler! {
    struct Display;
    impl DisplayHandler {
        fn on_fullscreen_mode_change(&self, browser:Option<&mut Browser>,fullscreen:i32) {
            if let Some(host)=browser.and_then(|browser|browser.host()) {
                crate::native_metrics::fullscreen(host.window_handle().0 as _,false);
                if fullscreen != 0 {
                    // Page fullscreen stays inside Desktop's child hierarchy.
                    // Exit it rather than let Chrome replace the shell frame.
                    host.exit_fullscreen(1);
                }
            }
        }
        fn on_address_change(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _url: Option<&CefString>) {
            if frame.is_some_and(|f| f.is_main() != 0)
                && let Some(browser) = browser {
                emit_page_metadata(browser, None);
            }
        }
        fn on_favicon_urlchange(&self, browser: Option<&mut Browser>, icon_urls: Option<&mut CefStringList>) {
            let (Some(browser), Some(icon_urls)) = (browser, icon_urls) else { return; };
            // `clone()` rendrait une liste vide : la liaison ne sait lire que
            // l’original, qu’il faut donc prendre.
            let candidates = std::mem::take(icon_urls)
                .into_iter()
                .filter(|url| url.starts_with("http://") || url.starts_with("https://"))
                .take(MAX_FAVICON_CANDIDATES)
                .collect::<Vec<_>>();
            let page_id = logical_page_id(browser.identifier());
            let generation = STATE.with(|state| {
                state.borrow().as_ref()?.favicons.generation(page_id)
            });
            if let Some(generation) = generation {
                request_favicon(browser, page_id, generation, candidates);
            }
        }
        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            let Some(title) = title.map(ToString::to_string) else { return; };
            let Some(browser) = browser else { return; };
            if active().is_some_and(|current| {
                logical_page_id(current.identifier()) == logical_page_id(browser.identifier())
            })
                && let Some(frame) = browser.main_frame()
                && matches!(CefString::from(&frame.url()).to_string().as_str(), "chrome://bookmarks/" | "chrome://bookmarks")
                && let Some(receipt) = title.strip_prefix("__TRACK_CONTENT_BOOKMARK_RESULT__:")
            {
                let mut fields = receipt.splitn(3, ':');
                if let (Some(request_id), Some(status), Some(value)) = (fields.next(), fields.next(), fields.next())
                    && !request_id.is_empty()
                    && request_id.len() <= 80
                    && request_id.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
                {
                    match status {
                        "ok" if !value.is_empty() && value.len() <= 80 => emit(Event::BookmarkOperationResult {
                            request_id: request_id.to_owned(),
                            item_id: Some(value.to_owned()),
                            error: None,
                        }),
                        "err" if value.len() <= 64 => emit(Event::BookmarkOperationResult {
                            request_id: request_id.to_owned(),
                            item_id: None,
                            error: Some(value.to_owned()),
                        }),
                        _ => {}
                    }
                }
            }
            let main_url = browser
                .main_frame()
                .map(|frame| CefString::from(&frame.url()).to_string())
                .unwrap_or_default();
            let title_ready = is_meaningful_page_ready_title(&title, &main_url);
            emit_page_metadata(browser, Some(title));
            if title_ready {
                mark_page_ready(browser, false);
            }
        }
    }
}

fn valid_request_id(request_id: &str) -> bool {
    !request_id.is_empty()
        && request_id.len() <= 80
        && request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn valid_offscreen_renderer_run_id(run_id: &str) -> bool {
    !run_id.is_empty()
        && run_id.len() <= 128
        && run_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

fn valid_bookmark_import(request_id: &str, title: &str, url: &str, folder_title: &str) -> bool {
    let authority = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .and_then(|rest| rest.split(['/', '?', '#']).next());
    valid_request_id(request_id)
        && !title.trim().is_empty()
        && title.len() <= 512
        && !title.chars().any(char::is_control)
        && folder_title == "site content"
        && url.len() <= 4096
        && !url.chars().any(char::is_control)
        && authority.is_some_and(|host| {
            !host.is_empty() && !host.contains('@') && !host.chars().any(char::is_whitespace)
        })
}

fn bookmark_operation_script(
    request_id: &str,
    title: Option<&str>,
    url: Option<&str>,
    occurrence: usize,
) -> Result<String, String> {
    let request_id = serde_json::to_string(request_id).map_err(|error| error.to_string())?;
    let operation = if title.is_some() && url.is_some() {
        "\"add\""
    } else {
        "\"ensure\""
    };
    let title =
        serde_json::to_string(title.unwrap_or_default()).map_err(|error| error.to_string())?;
    let url = serde_json::to_string(url.unwrap_or_default()).map_err(|error| error.to_string())?;
    let folder_title = serde_json::to_string("site content").map_err(|error| error.to_string())?;
    let script = r#"((rid,operation,folderTitle,title,url,occurrence)=>{
const finish=(status,value)=>{document.title=`__TRACK_CONTENT_BOOKMARK_RESULT__:${rid}:${status}:${value}`;};
const callApi=(method,...args)=>new Promise((resolve,reject)=>{
chrome.bookmarks[method](...args,value=>{
const error=chrome.runtime?.lastError;
error?reject(error):resolve(value);
});
});
const ensureFolder=async()=>{
const roots=await callApi("getTree");
const topChildren=roots?.[0]?.children||[];
const other=topChildren.find(node=>node.id==="2"||node.title==="Other bookmarks"||node.title==="Autres favoris");
if(!other)throw Error("other_root_missing");
let folder=(other.children||[]).find(node=>node.type==="folder"&&node.title?.trim().toLocaleLowerCase()===folderTitle.toLocaleLowerCase());
const bookmarkBar=topChildren.find(node=>node.id==="1"||node.title==="Bookmarks bar"||node.title==="Barre de favoris");
const legacyFolders=[
...(other.children||[]).filter(node=>node.type==="folder"&&node.title==="Track Content"),
...(bookmarkBar?.children||[]).filter(node=>node.type==="folder"&&node.title==="Track Content")
];
const mergeLegacyFolder=async(legacy,target)=>{
const children=await callApi("getChildren",legacy.id);
for(const child of children||[]){
const targetChildren=await callApi("getChildren",target.id);
await callApi("move",child.id,{parentId:target.id,index:targetChildren.length});
}
await callApi("remove",legacy.id);
};
if(folder){
if(folder.title!==folderTitle)folder=await callApi("update",folder.id,{title:folderTitle});
for(const legacy of legacyFolders){
if(legacy.id!==folder.id)await mergeLegacyFolder(legacy,folder);
}
return folder;
}
if(legacyFolders.length){
const [legacy,...remaining]=legacyFolders;
const alreadyInOther=(other.children||[]).some(node=>node.id===legacy.id);
if(!alreadyInOther)await callApi("move",legacy.id,{parentId:other.id,index:(other.children||[]).length});
folder=await callApi("update",legacy.id,{title:folderTitle});
for(const extra of remaining)await mergeLegacyFolder(extra,folder);
return folder;
}
return await callApi("create",{parentId:other.id,title:folderTitle});
};
const run=async()=>{
try{
if(location.href!=="chrome://bookmarks/"&&location.href!=="chrome://bookmarks")throw Error("manager_not_open");
if(!globalThis.chrome?.bookmarks)throw Error("bookmark_api_unavailable");
const folder=await ensureFolder();
if(operation==="ensure"){finish("ok",folder.id);return;}
const children=await callApi("getChildren",folder.id);
const duplicates=(children||[]).filter(node=>node.title===title&&node.url===url);
if(duplicates[occurrence]){finish("ok",duplicates[occurrence].id);return;}
const created=await callApi("create",{parentId:folder.id,index:(children||[]).length,title,url});
finish("ok",created.id);
}catch(error){
const code=["manager_not_open","bookmark_api_unavailable","other_root_missing"].includes(error?.message)?error.message:"api_error";
finish("err",code);
}
};
globalThis.__trackContentBookmarkQueue=(globalThis.__trackContentBookmarkQueue||Promise.resolve()).then(run).catch(()=>finish("err","api_error"));
})(__REQUEST_ID__,__OPERATION__,__FOLDER_TITLE__,__TITLE__,__URL__,__OCCURRENCE__);"#;
    Ok(script
        .replace("__REQUEST_ID__", &request_id)
        .replace("__OPERATION__", operation)
        .replace("__FOLDER_TITLE__", &folder_title)
        .replace("__TITLE__", &title)
        .replace("__URL__", &url)
        .replace("__OCCURRENCE__", &occurrence.to_string()))
}

wrap_life_span_handler! {
    struct Lifetime { select_new: bool, explicit_creation: bool, restore_index: Option<usize>, focus_address: bool, page_id: Option<i32>, detached: bool }
    impl LifeSpanHandler {
        fn on_before_popup(&self, browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id: i32,
            target_url: Option<&CefString>, _target_frame_name: Option<&CefString>, _target_disposition: WindowOpenDisposition,
            _user_gesture: i32, _popup_features: Option<&PopupFeatures>, window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>, _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>, _no_javascript_access: Option<&mut i32>) -> i32 {
            if current_surface_policy().is_some() {
                if let Some(target) = target_url {
                    emit(Event::PopupBlocked {
                        target: target.to_string(),
                    });
                }
                return 1;
            }
            if !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES)
                || STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.restore_target.is_some()))
                || target_url.is_some_and(|target| {
                    let target = target.to_string();
                    !target.is_empty() && !valid_url(&target)
                }) {
                return 1;
            }
            if let Some(client) = client {
                // A popup is a new top-level page, not the restore slot of its opener.
                // Celle d’une page d’arrière-plan reste elle aussi en arrière-plan.
                let select_new = !browser.is_some_and(|browser| {
                    is_background_page(logical_page_id(browser.identifier()))
                });
                *client = Some(BrowserClient::new(select_new, true, None, false, None, false));
            }
            // Preserve real popup/opener semantics, but create its page inside the same viewport.
            if let (Some(info), Some(config)) = (window_info, STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()))) {
                let native = WindowInfo { runtime_style: RuntimeStyle::CHROME, ..Default::default() };
                *info = if crate::native_chrome::enabled() {
                    crate::native_chrome::window_info(config.bounds)
                } else { native.set_as_child(sys::HWND(config.parent_window as *mut _), &rect(config.bounds)) };
            }
            0
        }
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let closing = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return true; };
                state.live_browsers.insert(browser.identifier(), browser.clone());
                state.closing
            });
            if closing {
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            if self.page_id.is_none()
                && self.restore_index.is_none()
                && !page_lifecycle::has_room_for_new_page(total_page_count(), MAX_PAGES)
            {
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            let identifier = browser.identifier();
            let page_id = self.page_id.unwrap_or(identifier);
            let admission = if let Some(page_id) = self.page_id {
                BrowserAdmission::PageReplacement(page_id)
            } else {
                STATE.with(|state| {
                    let state = state.borrow();
                    let Some(state) = state.as_ref() else {
                        return BrowserAdmission::Reject;
                    };
                    let slot_available = self.restore_index.is_some_and(|index| {
                        state
                            .restore_slots
                            .as_ref()
                            .and_then(|slots| slots.get(index))
                            .is_some_and(Option::is_none)
                    });
                    classify_browser_creation(
                        self.explicit_creation,
                        self.restore_index,
                        state.restore_target,
                        slot_available,
                    )
                })
            };
            if admission == BrowserAdmission::IgnoreUnrequested {
                // The shell owns tab restoration. Do not expose Chromium's
                // independent profile restore as an extra browser tab.
                let within_budget = STATE.with(|state| {
                    state.borrow_mut().as_mut().is_some_and(|state| {
                        state.unexpected_creations.accept(Instant::now())
                    })
                });
                if within_budget {
                    if let Some(host) = browser.host() { host.close_browser(1); }
                } else {
                    emit(Event::Error { message: "Créations Chromium non sollicitées répétées : le composant a été arrêté pour empêcher une multiplication de fenêtres.".into() });
                    close_runtime(true);
                }
                return;
            }
            let mut request_context = browser.host().and_then(|host| host.request_context());
            let session_id = request_context
                .as_mut()
                .and_then(request_context_session_id);
            let Some(session_id) = session_id else {
                if let Some(replace_id) = self.page_id {
                    let restored = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let state = state.as_mut()?;
                        page_lifecycle::fail_wake(
                            &mut state.waking_pages,
                            &mut state.discarded_pages,
                            replace_id,
                        )
                    });
                    if let Some(restored) = restored {
                        emit(Event::PageDiscarded {
                            page_id: replace_id,
                            session_id: restored.session_id,
                            url: restored.url,
                            title: restored.title,
                        });
                    }
                }
                emit(Event::Error { message: "La page Chromium a un contexte de session inconnu; aucune session par défaut ne sera supposée.".into() });
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            };
            let (selected, restore_complete, bounds, visible, accepted, reject_silently, restore_order, promote_detach, failed_restore) = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                let mut restore_complete = false;
                let mut accepted = true;
                let mut reject_silently = false;
                let mut promote_detach = false;
                match (admission, s.restore_target) {
                    (BrowserAdmission::RestoreSlot(index), Some(_)) => {
                        match assign_restore_slot(
                            &mut s.restore_target,
                            &mut s.restore_slots,
                            &mut s.page_order,
                            &mut s.active_page_id,
                            index,
                            identifier,
                        ) {
                            Some(RestoreProgress::Pending) => {}
                            Some(RestoreProgress::Complete) => restore_complete = true,
                            None => accepted = false,
                        }
                    }
                    (BrowserAdmission::NewPage, None) => {
                        s.page_order.push(page_id);
                        if self.select_new || s.active_page_id.is_none() {
                            s.active_page_id = Some(page_id);
                        } else {
                            s.background_pages.insert(page_id);
                        }
                    }
                    (BrowserAdmission::PageReplacement(replacement_id), _)
                        if replacement_id == page_id
                            && s.page_order.contains(&replacement_id)
                            && s.page_sessions.get(&replacement_id) == Some(&session_id) =>
                    {
                        s.discarded_pages.remove(&replacement_id);
                        let wake_intent = page_lifecycle::complete_wake(&mut s.waking_pages, replacement_id);
                        promote_detach = wake_intent.is_some_and(|w| w.detached && !self.detached);
                    }
                    (BrowserAdmission::IgnoreUnrequested, _) => {
                        accepted = false;
                        reject_silently = true;
                    }
                    _ => accepted = false,
                }
                let failed_restore = if !accepted && self.page_id.is_some() {
                    page_lifecycle::fail_wake(&mut s.waking_pages, &mut s.discarded_pages, page_id)
                } else {
                    None
                };
                if accepted {
                    s.browsers.push(browser.clone());
                    s.browser_page_ids.insert(identifier, page_id);
                    s.page_browsers.insert(page_id, identifier);
                    s.page_sessions.insert(page_id, session_id.clone());
                    s.page_created_at.insert(page_id, Instant::now());
                    s.page_metadata
                        .entry(page_id)
                        .or_insert_with(|| (String::new(), String::new()));
                    if self.detached {
                        s.detached_pages.insert(page_id);
                    } else {
                        s.detached_pages.remove(&page_id);
                    }
                }
                let restore_order = if restore_complete {
                    s.page_order.iter().filter_map(|id| s.page_sessions.get(id).map(|session_id| (*id, session_id.clone()))).collect()
                } else { Vec::new() };
                (s.active_page_id, restore_complete, s.config.bounds, s.visible, accepted, reject_silently, restore_order, promote_detach, failed_restore)
            });
            if !accepted {
                if let Some(restored) = failed_restore {
                    emit(Event::PageDiscarded {
                        page_id,
                        session_id: restored.session_id,
                        url: restored.url,
                        title: restored.title,
                    });
                }
                if !reject_silently {
                    emit(Event::Error { message: "Index de restauration CEF dupliqué ou inattendu; cette page est refusée.".into() });
                }
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            if promote_detach {
                post(Command::DetachPage { page_id });
                return;
            }
            if self.detached {
                let _ = post_task(
                    ThreadId::UI,
                    Some(&mut DetachedWindowReady::new(page_id, session_id.clone())),
                );
            } else {
                let _ = post_task(
                    ThreadId::UI,
                    Some(&mut WindowReady::new(page_id, self.focus_address)),
                );
                if self.page_id.is_some() {
                    emit(Event::PageDetached {
                        page_id,
                        session_id: session_id.clone(),
                        detached: false,
                    });
                }
            }
            if let Some(selected) = selected {
                if selected != page_id || restore_complete {
                    show_active(bounds, visible);
                    if !self.detached {
                        let _ = post_task(
                            ThreadId::UI,
                            Some(&mut WindowReady::new(selected, false)),
                        );
                    }
                }
                if let Some(session_id) = page_session_id(selected) {
                    emit(Event::Activated { page_id: selected, session_id });
                }
            }
            if restore_complete {
                STATE.with(|state| {
                    if let Some(state) = state.borrow_mut().as_mut() {
                        state.restore_slots = None;
                    }
                });
                emit(Event::RestoreComplete { page_order: restore_order, active_page_id: selected });
            }
        }
        fn on_before_close(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let identifier = browser.identifier();
            let page_id = logical_page_id(identifier);
            crate::page_targets::remove(identifier);
            let runtime_closed = STATE.with(|state| {
                let mut state = state.borrow_mut();
                let Some(state) = state.as_mut() else { return false; };
                state.live_browsers.remove(&identifier);
                if !parent_alive(&state.config) { state.closing = true; }
                state.closing && state.live_browsers.is_empty()
            });
            let Some(closed_session) = page_session_id(page_id) else {
                // A rejected/unknown browser must not perturb the accepted page set.
                if runtime_closed { emit(Event::Closed); quit_message_loop(); }
                return;
            };
            let frame_url = browser
                .main_frame()
                .map(|frame| CefString::from(&frame.url()).to_string())
                .unwrap_or_default();
            let (
                next,
                bounds,
                visible,
                closing,
                discarded,
                replacement,
                activate_after_discard,
                wake_active,
                need_home,
            ) = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                if !parent_alive(&s.config) {s.closing=true;}
                s.browsers.retain(|b| b.identifier() != identifier);
                s.browser_page_ids.remove(&identifier);
                s.page_browsers.remove(&page_id);
                s.first_load_completed.remove(&page_id);
                s.page_created_at.remove(&page_id);
                let was_discarded = s.discarding_pages.remove(&page_id);
                let activate_after_discard = s.pending_activation_pages.remove(&page_id);
                let explicit_close = s.closing_pages.remove(&page_id);
                let pending_replacement = s.pending_replacements.remove(&page_id);
                let mut replacement = if explicit_close {
                    None
                } else {
                    pending_replacement
                };
                let was_detached = s.detached_pages.remove(&page_id);
                if (was_discarded || was_detached || replacement.is_some())
                    && s.last_created_active == Some(page_id)
                {
                    s.last_created_active = None;
                }
                if replacement.is_none() && was_detached && !explicit_close && !s.closing {
                    let (_, cached_url) = s
                        .page_metadata
                        .get(&page_id)
                        .cloned()
                        .unwrap_or_default();
                    let url = page_lifecycle::merge_non_empty_url(&cached_url, &frame_url);
                    if valid_url(&url) {
                        replacement = Some(PendingPageReplacement {
                            session_id: closed_session.clone(),
                            url,
                            detached: false,
                        });
                    }
                }
                let discard_completed =
                    was_discarded && !explicit_close && replacement.is_none();
                let preserve_slot = discard_completed || replacement.is_some();
                if was_discarded
                    && let Some(discarded) = s.discarded_pages.get_mut(&page_id)
                    && !frame_url.is_empty()
                    && frame_url != "about:blank"
                {
                    discarded.url = frame_url.clone();
                }
                if !preserve_slot {
                    let old_index = s.page_order.iter().position(|id| *id == page_id).unwrap_or(0);
                    let next_in_session = page_lifecycle::next_page_in_session_on_close(
                        &s.page_order,
                        &s.page_sessions,
                        page_id,
                    );
                    s.page_order.retain(|id| *id != page_id);
                    s.page_sessions.remove(&page_id);
                    s.page_metadata.remove(&page_id);
                    s.favicons.closed(page_id);
                    s.discarded_pages.remove(&page_id);
                    s.waking_pages.remove(&page_id);
                    s.background_pages.remove(&page_id);
                    if s.active_page_id == Some(page_id) {
                        s.active_page_id = next_in_session.or_else(|| {
                            if old_index > 0 {
                                s.page_order.get(old_index - 1).copied()
                            } else {
                                s.page_order.first().copied()
                            }
                        });
                    }
                }
                let wake_active = s.active_page_id.filter(|id| {
                    s.discarded_pages.contains_key(id) && !s.waking_pages.contains_key(id)
                });
                let next = s.active_page_id.and_then(|id| {
                    let browser_id = s.page_browsers.get(&id).copied()?;
                    s.browsers.iter().find(|b| b.identifier() == browser_id).cloned()
                });
                let need_home = replacement.is_none()
                    && s.page_order.is_empty()
                    && s.waking_pages.is_empty();
                (
                    next,
                    s.config.bounds,
                    s.visible,
                    s.closing,
                    discard_completed.then(|| s.discarded_pages.get(&page_id).cloned()).flatten(),
                    replacement,
                    activate_after_discard,
                    wake_active,
                    need_home,
                )
            });
            let has_replacement = replacement.is_some();
            if let Some(discarded) = discarded {
                emit(Event::PageDiscarded {
                    page_id,
                    session_id: discarded.session_id,
                    url: discarded.url,
                    title: discarded.title,
                });
                if activate_after_discard && !closing {
                    activate_page(page_id);
                }
            } else if let Some(replacement) = replacement {
                if !closing
                    && !create_browser_for_page(
                        &replacement.url,
                        &replacement.session_id,
                        page_id,
                        replacement.detached,
                    )
                {
                    emit(Event::Error {
                        message: "Impossible de recréer l’onglet Chromium après son remplacement.".into(),
                    });
                }
            } else {
                emit(Event::PageClosed { page_id, session_id: closed_session.clone() });
            }
            if closing {
                if runtime_closed {emit(Event::Closed);quit_message_loop();}
            } else if let Some(next) = next {
                show_active(bounds, visible);
                let next_page_id = logical_page_id(next.identifier());
                if !STATE.with(|state| {
                    state
                        .borrow()
                        .as_ref()
                        .is_some_and(|state| state.detached_pages.contains(&next_page_id))
                }) {
                    let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(next_page_id, false)));
                }
                if let Some(session_id) = page_session_id(next_page_id) {
                    emit(Event::Activated { page_id: next_page_id, session_id });
                }
                emit_page_metadata(&next, None);
            } else if let Some(wake_id) = wake_active {
                activate_page(wake_id);
            } else if has_replacement || !need_home {
                // Keep the surviving sleeping, waking, or replacement tab slot without opening a stray home page.
            } else if !create_browser(DEFAULT_HOME_URL, &closed_session, None) {
                emit(Event::Error { message: "Impossible de conserver une page d’accueil active.".into() });
                close_runtime(true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ActiveOffscreenRendererAuthorization, BeginRestoreOutcome, BrowserAdmission,
        ChildVisibilitySync, Event, FIRST_LOAD_PRESENTATION_GRACE, RestoreProgress, SurfacePolicy,
        assign_restore_slot, before_download_decision, begin_restore, classify_browser_creation,
        download_blocked_event, first_load_grace_expired, holds_in_background,
        is_chrome_extension_download, is_managed_download, is_meaningful_page_ready_title,
        navigation_allowed, page_creation_allowed, offscreen_navigation_allowed, offscreen_render_url_active,
        offscreen_render_url_allowed, phase_for_unready_native_window,
        presentation_phase_for_page, reconcile_native_child_visibility,
        sanitize_load_extension_dirs, surface_can_download, surface_download_path,
        take_managed_download, validate_surface_policy,
    };
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

    const VALID_OFFSCREEN_RENDER_ROUTE: &str = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=00000001&compositionId=123e4567-e89b-12d3-a456-426614174000&revision=1&runId=123e4567-e89b-12d3-a456-426614174001&renderMode=cef_osr&tcRenderer=1";
    const VALID_CANVAS_RENDER_ROUTE: &str = "http://127.0.0.1:17384/?token=0123456789abcdef0123456789abcdef0123456789abcdef&projectId=00000001&runId=agent-run-123e4567-e89b-12d3-a456-426614174000&renderer=canvas-webcodecs&action=render&renderMode=cef_osr&tcRenderer=1";

    fn authorization_for(url: &str, lease_id: &str) -> ActiveOffscreenRendererAuthorization {
        let claims = super::parse_offscreen_renderer_url(url)
            .expect("the test route must satisfy the shared OSR URL contract");
        ActiveOffscreenRendererAuthorization {
            lease_id: lease_id.to_owned(),
            owner_run_id: claims.run_id,
            url: claims.canonical_url,
        }
    }

    fn hyperframes_download_policy() -> SurfacePolicy {
        SurfacePolicy {
            navigation_origins: Some(vec!["http://localhost:13002".to_owned()]),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["mp4".to_owned()],
            filename_prefix: "hyperframes".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: Some(vec!["http://localhost:13002".to_owned()]),
        }
    }

    #[test]
    fn a_background_page_stays_out_of_the_way_until_it_becomes_active() {
        let background = HashSet::from([7]);
        assert!(holds_in_background(Some(1), &background, 7));
        assert!(
            !holds_in_background(Some(7), &background, 7),
            "la page devenue active reprend le clavier"
        );
        assert!(
            !holds_in_background(Some(1), &background, 2),
            "une page ordinaire s’active au clic"
        );
    }

    #[test]
    fn denied_download_emits_feedback_before_cef_cancels_it() {
        let event = download_blocked_event(
            "http://localhost:55555/export.mp4",
            &hyperframes_download_policy(),
        )
        .expect("off-project download must produce a rejection event");

        assert!(matches!(
            event,
            Event::DownloadRejected { ref filename } if filename == "export.mp4"
        ));
    }

    #[test]
    fn first_presentation_waits_for_the_active_main_frame_load_end() {
        assert_eq!(
            presentation_phase_for_page(false, true, true),
            crate::protocol::PresentationPhase::Hidden
        );
        assert_eq!(
            presentation_phase_for_page(true, false, true),
            crate::protocol::PresentationPhase::Hidden
        );
        assert_eq!(
            presentation_phase_for_page(true, true, false),
            crate::protocol::PresentationPhase::Preparing
        );
        assert_eq!(
            presentation_phase_for_page(true, true, true),
            crate::protocol::PresentationPhase::Visible
        );
    }

    #[test]
    fn unready_native_window_stays_preparing_when_visible_is_requested() {
        assert_eq!(
            phase_for_unready_native_window(crate::protocol::PresentationPhase::Hidden),
            crate::protocol::PresentationPhase::Hidden
        );
        assert_eq!(
            phase_for_unready_native_window(crate::protocol::PresentationPhase::Preparing),
            crate::protocol::PresentationPhase::Preparing
        );
        assert_eq!(
            phase_for_unready_native_window(crate::protocol::PresentationPhase::Visible),
            crate::protocol::PresentationPhase::Preparing
        );
    }

    #[test]
    fn native_child_visibility_heals_win32_hide_drift_even_when_cef_views_thinks_visible() {
        assert_eq!(
            reconcile_native_child_visibility(true, true, false),
            ChildVisibilitySync {
                call_cef_show: false,
                call_cef_hide: false,
                call_win32_show: true,
                call_win32_hide: false,
            }
        );
        assert_eq!(
            reconcile_native_child_visibility(true, false, false),
            ChildVisibilitySync {
                call_cef_show: true,
                call_cef_hide: false,
                call_win32_show: true,
                call_win32_hide: false,
            }
        );
        assert_eq!(
            reconcile_native_child_visibility(false, false, true),
            ChildVisibilitySync {
                call_cef_show: false,
                call_cef_hide: false,
                call_win32_show: false,
                call_win32_hide: true,
            }
        );
        assert_eq!(
            reconcile_native_child_visibility(true, true, true),
            ChildVisibilitySync {
                call_cef_show: false,
                call_cef_hide: false,
                call_win32_show: false,
                call_win32_hide: false,
            }
        );
    }

    #[test]
    fn first_load_grace_period_unlocks_slow_tabs_after_deadline() {
        let created = Instant::now();
        assert!(!first_load_grace_expired(None, created));
        assert!(!first_load_grace_expired(
            Some(created),
            created + FIRST_LOAD_PRESENTATION_GRACE - Duration::from_millis(1)
        ));
        assert!(first_load_grace_expired(
            Some(created),
            created + FIRST_LOAD_PRESENTATION_GRACE
        ));
    }

    #[test]
    fn meaningful_page_title_unlocks_ready_state_except_blank_or_internal_receipts() {
        assert!(is_meaningful_page_ready_title(
            "Google",
            "https://www.google.com/"
        ));
        assert!(is_meaningful_page_ready_title(
            "Forest, Flyover - Pixabay",
            "https://pixabay.com/videos/forest-flyover-1234/"
        ));
        assert!(!is_meaningful_page_ready_title("", "https://www.google.com/"));
        assert!(!is_meaningful_page_ready_title("Google", "about:blank"));
        assert!(!is_meaningful_page_ready_title(
            "about:blank",
            "https://www.google.com/"
        ));
        assert!(!is_meaningful_page_ready_title(
            "https://www.google.com/",
            "https://www.google.com/"
        ));
        assert!(!is_meaningful_page_ready_title(
            "__TRACK_CONTENT_BOOKMARK_RESULT__:req-1:ok:42",
            "chrome://bookmarks/"
        ));
    }

    #[test]
    fn allowed_surface_download_does_not_produce_a_rejection_event() {
        assert!(
            download_blocked_event(
                "http://localhost:13002/export.mp4",
                &hyperframes_download_policy(),
            )
            .is_none()
        );
    }

    #[test]
    fn empty_surface_policy_allows_blank_but_rejects_network_and_file_navigation() {
        let policy = SurfacePolicy {
            navigation_origins: Some(Vec::new()),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: Vec::new(),
            filename_prefix: "canvas-render".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(Vec::new()),
        };

        validate_surface_policy(&policy)
            .expect("an empty extension allow-list is a valid deny-all download policy");
        assert!(surface_download_path("capture.mp4", &policy).is_none());
        assert!(download_blocked_event("http://127.0.0.1:17384/capture.mp4", &policy).is_some());
        assert!(navigation_allowed("about:blank", Some(&policy)));
        assert!(!navigation_allowed("about:blank", None));
        assert!(page_creation_allowed("about:blank", None));
        assert!(!page_creation_allowed("file:///C:/", None));
        assert!(!navigation_allowed(
            "http://127.0.0.1:17384/?tcRenderer=1",
            Some(&policy)
        ));
        assert!(!navigation_allowed("https://example.com/", Some(&policy)));
        assert!(!navigation_allowed("file:///C:/secret.txt", Some(&policy)));
    }

    #[test]
    fn empty_download_allow_list_fails_closed_for_an_allowed_origin() {
        let policy = SurfacePolicy {
            navigation_origins: Some(Vec::new()),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: Vec::new(),
            filename_prefix: "canvas-render".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(vec!["http://127.0.0.1:17384".to_owned()]),
        };
        validate_surface_policy(&policy).expect("an empty allow-list means deny all downloads");

        let url = "http://127.0.0.1:17384/capture.mp4";
        assert!(!surface_can_download(url, &policy));
        assert!(download_blocked_event(url, &policy).is_some());
        let decision = before_download_decision(url, "capture.mp4", &policy);
        assert_eq!(
            decision.return_value, 1,
            "rejection is consumed instead of using Chrome default handling"
        );
        assert!(decision.path.is_none());
        assert!(surface_download_path("capture.mp4", &policy).is_none());
    }

    #[test]
    fn unrestricted_manual_browser_policy_keeps_safe_chrome_pages_and_http_navigation() {
        let policy = SurfacePolicy {
            navigation_origins: None,
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned()],
            filename_prefix: "flow".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        assert!(navigation_allowed(
            "https://flow.google.com/",
            Some(&policy)
        ));
        assert!(navigation_allowed(
            "http://example.test/path",
            Some(&policy)
        ));
        assert!(navigation_allowed("chrome://bookmarks/", Some(&policy)));
        assert!(navigation_allowed("chrome://extensions/", Some(&policy)));
        assert!(!navigation_allowed("file:///C:/secret.txt", Some(&policy)));
        assert!(!navigation_allowed(
            "https://user:pass@example.test/",
            Some(&policy)
        ));
    }

    #[test]
    fn offscreen_renderer_allows_only_its_local_root_route() {
        let studio_authorization = authorization_for(VALID_OFFSCREEN_RENDER_ROUTE, "lease-studio");
        let canvas_authorization = authorization_for(VALID_CANVAS_RENDER_ROUTE, "lease-canvas");
        let export_frame_route =
            VALID_CANVAS_RENDER_ROUTE.replace("action=render", "action=export-frame");
        let export_frame_authorization =
            authorization_for(&export_frame_route, "lease-export-frame");

        assert!(offscreen_render_url_allowed(
            "about:blank#track-content-offscreen-renderer-v1",
            None
        ));
        assert!(!offscreen_render_url_allowed(
            VALID_OFFSCREEN_RENDER_ROUTE,
            None
        ));
        assert!(offscreen_render_url_allowed(
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&studio_authorization)
        ));
        assert!(offscreen_render_url_allowed(
            VALID_CANVAS_RENDER_ROUTE,
            Some(&canvas_authorization)
        ));
        assert!(offscreen_render_url_allowed(
            &export_frame_route,
            Some(&export_frame_authorization)
        ));
        assert!(offscreen_render_url_active(
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_active(
            "about:blank#track-content-offscreen-renderer-v1",
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            VALID_CANVAS_RENDER_ROUTE,
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("http://", "https://"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("127.0.0.1", "localhost"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("/?token=", "/composition.js?token="),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &format!("{VALID_OFFSCREEN_RENDER_ROUTE}&other=1"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &format!("{VALID_OFFSCREEN_RENDER_ROUTE}&tcRenderer=1"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("&tcRenderer=1", ""),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_OFFSCREEN_RENDER_ROUTE.replace("renderMode=cef_osr", "renderMode=tools_iframe"),
            Some(&studio_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("renderer=canvas-webcodecs", "renderer=other"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("action=render", "action=navigate"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("&tcRenderer=1", "&tcRenderer=1&other=1"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            &VALID_CANVAS_RENDER_ROUTE.replace("127.0.0.1:17384", "127.0.0.1"),
            Some(&canvas_authorization)
        ));
        assert!(!offscreen_render_url_allowed(
            "http://127.0.0.1:17384/",
            Some(&canvas_authorization)
        ));
    }

    #[test]
    fn offscreen_renderer_blocks_subframe_navigation() {
        let authorization = authorization_for(VALID_OFFSCREEN_RENDER_ROUTE, "lease-navigation");
        assert!(offscreen_navigation_allowed(
            true,
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&authorization)
        ));
        assert!(!offscreen_navigation_allowed(
            false,
            VALID_OFFSCREEN_RENDER_ROUTE,
            Some(&authorization)
        ));
        assert!(!offscreen_navigation_allowed(
            true,
            VALID_OFFSCREEN_RENDER_ROUTE,
            None
        ));
        assert!(!offscreen_navigation_allowed(
            false,
            "https://example.com/frame.html",
            Some(&authorization)
        ));
    }

    #[test]
    fn prearmed_restore_ignores_cef_profile_pages_before_the_shell_snapshot() {
        assert_eq!(
            classify_browser_creation(false, None, Some((1, 3)), false),
            BrowserAdmission::IgnoreUnrequested,
        );
    }

    #[test]
    fn restore_accepts_only_explicit_pages_with_open_slots() {
        assert_eq!(
            classify_browser_creation(true, Some(0), Some((1, 3)), true),
            BrowserAdmission::RestoreSlot(0),
        );
        assert_eq!(
            classify_browser_creation(true, None, Some((1, 3)), false),
            BrowserAdmission::Reject,
        );
        assert_eq!(
            classify_browser_creation(true, Some(3), Some((1, 3)), true),
            BrowserAdmission::Reject,
        );
    }

    #[test]
    fn normal_explicit_tabs_remain_available_after_restore() {
        assert_eq!(
            classify_browser_creation(true, None, None, false),
            BrowserAdmission::NewPage,
        );
        assert_eq!(
            classify_browser_creation(false, None, None, false),
            BrowserAdmission::IgnoreUnrequested,
        );
    }

    #[test]
    fn prearmed_restore_rejects_an_unindexed_popup_then_finishes_in_snapshot_order() {
        let plan = (1, 2);
        let mut restore_plan = Some(plan);
        let mut restore_target = Some(plan);
        let mut restore_slots = Some(vec![None, None]);
        let mut page_order = Vec::new();
        let mut active_page_id = None;

        // Protocol 14: initial browser fills `active_index` (slot 1).
        assert_eq!(
            classify_browser_creation(true, Some(1), restore_target, true),
            BrowserAdmission::RestoreSlot(1),
        );
        assert_eq!(
            assign_restore_slot(
                &mut restore_target,
                &mut restore_slots,
                &mut page_order,
                &mut active_page_id,
                1,
                202,
            ),
            Some(RestoreProgress::Pending),
        );
        assert_eq!(active_page_id, Some(202));

        let before_unindexed = (
            restore_plan,
            restore_target,
            restore_slots.clone(),
            page_order.clone(),
            active_page_id,
        );
        assert_eq!(
            classify_browser_creation(true, None, restore_target, false),
            BrowserAdmission::Reject,
        );
        assert_eq!(
            (
                restore_plan,
                restore_target,
                restore_slots.clone(),
                page_order.clone(),
                active_page_id,
            ),
            before_unindexed,
        );

        assert_eq!(
            begin_restore(
                &mut restore_plan,
                &mut restore_target,
                &mut restore_slots,
                &page_order,
                2,
                plan,
            ),
            BeginRestoreOutcome::Duplicate,
        );
        assert_eq!(restore_slots, Some(vec![None, Some(202)]));

        assert_eq!(
            classify_browser_creation(true, Some(0), restore_target, true),
            BrowserAdmission::RestoreSlot(0),
        );
        assert_eq!(
            assign_restore_slot(
                &mut restore_target,
                &mut restore_slots,
                &mut page_order,
                &mut active_page_id,
                0,
                101,
            ),
            Some(RestoreProgress::Complete),
        );
        assert_eq!(page_order, vec![101, 202]);
        assert_eq!(active_page_id, Some(202));
        assert_eq!(restore_target, None);
    }

    #[test]
    fn lazy_restore_with_active_index_3_of_7_loads_only_slot_3_and_keeps_exact_order() {
        let plan = (3, 7);
        let mut restore_plan = None;
        let mut restore_target = None;
        let mut restore_slots = None;
        let mut page_order = vec![1];
        let mut active_page_id = None;

        assert_eq!(
            begin_restore(
                &mut restore_plan,
                &mut restore_target,
                &mut restore_slots,
                &page_order,
                1,
                plan,
            ),
            BeginRestoreOutcome::Started,
        );
        assert_eq!(
            restore_slots,
            Some(vec![None, None, None, Some(1), None, None, None])
        );

        for idx in [0, 1, 2, 4, 5] {
            let dormant_id = super::dormant_restore_page_id(idx);
            assert_eq!(
                assign_restore_slot(
                    &mut restore_target,
                    &mut restore_slots,
                    &mut page_order,
                    &mut active_page_id,
                    idx,
                    dormant_id,
                ),
                Some(RestoreProgress::Pending),
            );
        }
        let last_dormant_id = super::dormant_restore_page_id(6);
        assert_eq!(
            assign_restore_slot(
                &mut restore_target,
                &mut restore_slots,
                &mut page_order,
                &mut active_page_id,
                6,
                last_dormant_id,
            ),
            Some(RestoreProgress::Complete),
        );

        let expected_order = vec![
            super::dormant_restore_page_id(0),
            super::dormant_restore_page_id(1),
            super::dormant_restore_page_id(2),
            1,
            super::dormant_restore_page_id(4),
            super::dormant_restore_page_id(5),
            super::dormant_restore_page_id(6),
        ];
        assert_eq!(page_order, expected_order);
        assert_eq!(active_page_id, Some(1));
        assert_eq!(restore_target, None);
        let unique: HashSet<i32> = page_order.iter().copied().collect();
        assert_eq!(unique.len(), 7);
    }

    #[test]
    fn extension_download_is_delegated_on_navigator_surface() {
        let policy = SurfacePolicy {
            navigation_origins: None,
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned(), "mp4".to_owned()],
            filename_prefix: "flow".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        assert!(is_chrome_extension_download(
            "https://clients2.googleusercontent.com/crx/blobs/abc123",
            "download",
            "application/octet-stream",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://clients2.google.com/service/update2/crx?response=redirect",
            "",
            "",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://chromewebstore.google.com/detail/foo/bar.crx",
            "",
            "",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://example.org/ext",
            "ublock-lite.CRX",
            "",
            &policy
        ));
        assert!(is_chrome_extension_download(
            "https://example.org/ext",
            "bundle.bin",
            "application/x-chrome-extension",
            &policy
        ));
        assert!(!is_chrome_extension_download(
            "https://evil.example/clients2.googleusercontent.com/crx/fake",
            "image.png",
            "image/png",
            &policy
        ));
        assert!(!is_chrome_extension_download(
            "https://user:pass@clients2.googleusercontent.com/crx/abc",
            "",
            "",
            &policy
        ));
    }

    #[test]
    fn extension_download_stays_blocked_on_restricted_local_surface() {
        let policy = SurfacePolicy {
            navigation_origins: Some(vec!["http://127.0.0.1:3100".to_owned()]),
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned()],
            filename_prefix: "tools".to_owned(),
            allow_data_downloads: false,
            allow_blob_downloads: false,
            download_origins: Some(vec!["http://127.0.0.1:3100".to_owned()]),
        };
        assert!(!is_chrome_extension_download(
            "https://clients2.googleusercontent.com/crx/blobs/abc123",
            "ext.crx",
            "application/x-chrome-extension",
            &policy
        ));
    }

    #[test]
    fn non_extension_rejected_download_is_never_marked_managed() {
        let policy = SurfacePolicy {
            navigation_origins: None,
            download_directory: std::env::temp_dir(),
            allowed_download_extensions: vec!["png".to_owned()],
            filename_prefix: "flow".to_owned(),
            allow_data_downloads: true,
            allow_blob_downloads: true,
            download_origins: None,
        };
        let decision = before_download_decision("https://example.org/app.exe", "app.exe", &policy);
        assert!(decision.path.is_none());
        assert_eq!(decision.return_value, 1);
        assert!(!is_managed_download(999_999));
        assert!(!take_managed_download(999_999));
    }

    #[test]
    fn sanitize_load_extension_dirs_filters_deduplicates_and_strips_verbatim_prefix() {
        let base = std::env::temp_dir().join(format!("tc-ext-dirs-{}", uuid::Uuid::new_v4()));
        let valid_a = base.join("ext-a");
        let valid_b = base.join("ext-b");
        let with_comma = base.join("ext,bad");
        let no_manifest = base.join("no-manifest");
        for d in [&valid_a, &valid_b, &with_comma, &no_manifest] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(valid_a.join("manifest.json"), "{}").unwrap();
        std::fs::write(valid_b.join("manifest.json"), "{}").unwrap();
        std::fs::write(with_comma.join("manifest.json"), "{}").unwrap();

        let result = sanitize_load_extension_dirs(&[
            valid_a.clone(),
            valid_a.clone(),
            with_comma,
            no_manifest,
            valid_b.clone(),
        ])
        .expect("at least two valid extension dirs");
        let parts: Vec<&str> = result.split(',').collect();
        assert_eq!(parts.len(), 2);
        assert!(!result.starts_with(r"\\?\"));
        assert!(!result.contains("ext,bad"));
        let _ = std::fs::remove_dir_all(&base);
    }
}
