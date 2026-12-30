//! CEF owns creation, focus, editing, popup lifetime and its Chrome BrowserView.

#[path = "host/downloads_host.rs"]
mod downloads_host;
#[path = "host/offscreen_host.rs"]
mod offscreen_host;
#[path = "host/restore_plan.rs"]
mod restore_plan;
#[path = "host/lifetime_handler.rs"]
mod lifetime_handler;
#[path = "host/surface_handlers.rs"]
mod surface_handlers;

use self::{
    downloads_host::{
        navigation_allowed, page_creation_allowed, sanitize_load_extension_dirs,
        valid_navigation_url, valid_url, validate_surface_policy,
    },
    offscreen_host::{
        PendingOffscreenRendererReset, begin_offscreen_renderer_reset,
        create_offscreen_renderer_browser, emit_offscreen_renderer_authorization_result,
        update_offscreen_renderer_authorization, valid_offscreen_renderer_run_id,
        valid_request_id, wake_offscreen_renderer,
    },
    restore_plan::{
        BeginRestoreOutcome, RestoreProgress, assign_restore_slot, begin_restore,
    },
    lifetime_handler::BrowserClient,
    surface_handlers::{bookmark_operation_script, valid_bookmark_import},
};
use crate::{
    ipc,
    keyboard_relay::{BrowserAppearance, ShellShortcut},
    page_lifecycle::{
        self, DiscardedPage, WakeDecision, WakeIntent, dormant_restore_page_id,
    },
    protocol::{
        Bounds, Command, Config, DEFAULT_HOME_URL, Event, MAX_MESSAGE, MAX_PAGES,
        PresentationPhase, SurfacePolicy, valid_session_id,
    },
};
use cef::*;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    cell::RefCell,
    fs::File,
    io::Read,
    sync::mpsc,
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

pub(super) struct State {
    pub(super) config: Config,
    pub(super) events: mpsc::Sender<Event>,
    pub(super) browsers: Vec<Browser>,
    // CEF shutdown must also await rejected/restored browsers that never join
    // the shell's admitted pages or session catalogue.
    pub(super) live_browsers: HashMap<i32, Browser>,
    pub(super) offscreen_context: Option<RequestContext>,
    pub(super) offscreen_browser_id: Option<i32>,
    pub(super) pending_offscreen_renderer_reset: Option<PendingOffscreenRendererReset>,
    pub(super) unexpected_creations: crate::creation_guard::UnexpectedBrowserBurst,
    pub(super) page_order: Vec<i32>,
    pub(super) page_sessions: HashMap<i32, String>,
    pub(super) browser_page_ids: HashMap<i32, i32>,
    pub(super) page_browsers: HashMap<i32, i32>,
    pub(super) page_metadata: HashMap<i32, (String, String)>,
    pub(super) discarded_pages: HashMap<i32, DiscardedPage>,
    pub(super) waking_pages: HashMap<i32, WakeIntent>,
    pub(super) discarding_pages: HashSet<i32>,
    pub(super) pending_replacements: HashMap<i32, PendingPageReplacement>,
    pub(super) pending_activation_pages: HashSet<i32>,
    pub(super) detached_pages: HashSet<i32>,
    /// Pages ouvertes en arrière-plan, jusqu’à leur activation demandée.
    pub(super) background_pages: HashSet<i32>,
    pub(super) closing_pages: HashSet<i32>,
    pub(super) first_load_completed: HashSet<i32>,
    pub(super) page_created_at: HashMap<i32, Instant>,
    pub(super) contexts: crate::session_contexts::SessionContexts,
    pub(super) appearance: Option<BrowserAppearance>,
    pub(super) active_page_id: Option<i32>,
    pub(super) restore_target: Option<(usize, usize)>,
    pub(super) restore_plan: Option<(usize, usize)>,
    pub(super) restore_slots: Option<Vec<Option<i32>>>,
    pub(super) visible: bool,
    pub(super) presentation_revision: u64,
    pub(super) presentation_phase: PresentationPhase,
    pub(super) presentation_failed_revision: Option<u64>,
    pub(super) last_presentation_event: Option<(u64, PresentationPhase)>,
    pub(super) last_created_active: Option<i32>,
    pub(super) favicons: crate::favicons::FaviconEpochs,
    pub(super) managed_downloads: HashSet<u32>,
    pub(super) capture_locked: bool,
    pub(super) closing: bool,}

#[derive(Clone, Debug)]
pub(super) struct PendingPageReplacement {
    pub(super) session_id: String,
    pub(super) url: String,
    pub(super) detached: bool,
}

thread_local! { pub(super) static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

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

pub(super) fn parent_alive(config: &Config) -> bool {
    let hwnd = config.parent_window as windows_sys::Win32::Foundation::HWND;
    let mut pid = 0;
    // SAFETY: Queries tolerate stale handles and only write to the local PID.
    unsafe {
        IsWindow(hwnd) != 0
            && GetWindowThreadProcessId(hwnd, &mut pid) != 0
            && pid == config.parent_process_id
    }
}

pub(super) fn current_surface_policy() -> Option<SurfacePolicy> {
    STATE.with(|state| state.borrow().as_ref()?.config.surface_policy.clone())
}

pub(super) fn rect(bounds: Bounds) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.width.max(1),
        height: bounds.height.max(1),
    }
}

pub(super) fn emit(event: Event) {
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

pub(super) fn active() -> Option<Browser> {
    let id = STATE.with(|s| s.borrow().as_ref()?.active_page_id)?;
    page(id)
}

pub(super) fn logical_page_id(browser_id: i32) -> i32 {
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

pub(super) fn total_page_count() -> usize {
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

pub(super) fn active_id() -> Option<i32> {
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

pub(super) fn is_background_page(page_id: i32) -> bool {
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

pub(super) fn close_runtime(force: bool) {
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

pub(super) fn request_context_session_id(context: &mut RequestContext) -> Option<String> {
    STATE.with(|state| {
        let mut state = state.borrow_mut();
        let state = state.as_mut()?;
        state.contexts.identify(context)
    })
}

pub(super) fn page_session_id(page_id: i32) -> Option<String> {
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

pub(super) fn create_browser(url: &str, session_id: &str, restore_index: Option<usize>) -> bool {
    create_browser_with_focus(url, session_id, restore_index, false)
}

/// Ouvre une page sans quitter celle que l’utilisateur regarde.
fn create_background_browser(url: &str, session_id: &str) -> bool {
    create_browser_internal(url, session_id, None, false, None, false, false)
}

pub(super) fn create_browser_for_page(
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

pub(super) fn is_meaningful_page_ready_title(title: &str, url: &str) -> bool {
    let title = title.trim();
    let url = url.trim();
    !title.is_empty()
        && !url.is_empty()
        && url != "about:blank"
        && title != "about:blank"
        && !title.starts_with("__TRACK_CONTENT_BOOKMARK_RESULT__:")
        && !title.eq_ignore_ascii_case(url)
}

pub(super) fn mark_page_ready(browser: &Browser, invalidate_metrics: bool) {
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

pub(super) fn show_active(bounds: Bounds, visible: bool) -> Option<PresentationPhase> {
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

pub(super) fn emit_page_metadata(browser: &Browser, title: Option<String>) {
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

pub(super) fn activate_page(identifier: i32) {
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
    pub struct WindowReady { identifier: i32, focus_address: bool }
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
            if browser.is_popup() != 0 { crate::native_metrics::register_popup(window as _); }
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
                    if valid_request_id(request_id) =>
                {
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
                    if valid_bookmark_import(request_id, title, url, folder_title) =>
                {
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
    pub struct DetachedWindowReady { page_id: i32, session_id: String }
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

#[cfg(test)]
mod tests {
    use super::{
        ChildVisibilitySync, FIRST_LOAD_PRESENTATION_GRACE, first_load_grace_expired,
        holds_in_background, is_meaningful_page_ready_title, phase_for_unready_native_window,
        presentation_phase_for_page, reconcile_native_child_visibility,
    };
    use std::collections::HashSet;
    use std::time::{Duration, Instant};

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
}
