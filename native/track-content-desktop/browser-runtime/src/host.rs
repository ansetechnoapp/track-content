//! CEF owns creation, focus, editing, popup lifetime and its Chrome BrowserView.
use crate::{
    ipc,
    protocol::{
        Bounds, Command, Config, DEFAULT_HOME_URL, Event, MAX_MESSAGE, MAX_PAGES, valid_session_id,
    },
};
use cef::*;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{cell::RefCell, fs::File, io::Read, sync::mpsc};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow};
static PEER_CLOSED: AtomicBool = AtomicBool::new(false);
static INITIALIZED: AtomicBool = AtomicBool::new(false);

struct State {
    config: Config,
    events: mpsc::Sender<Event>,
    browsers: Vec<Browser>,
    page_order: Vec<i32>,
    page_sessions: HashMap<i32, String>,
    contexts: crate::session_contexts::SessionContexts,
    active_page_id: Option<i32>,
    restore_target: Option<(usize, usize)>,
    restore_plan: Option<(usize, usize)>,
    restore_slots: Option<Vec<Option<i32>>>,
    visible: bool,
    closing: bool,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

#[derive(Clone, Copy, PartialEq, Eq)]
enum BeginRestoreOutcome {
    Started,
    Duplicate,
    Rejected,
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
    if config.schema_version != 2 {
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
    if !valid_url(&config.url) {
        return Err("Destination refusée par le routeur CEF.".into());
    }
    std::fs::create_dir_all(&config.profile).map_err(|e| e.to_string())?;
    let events = ipc::start(&config);
    STATE.with(|state| {
        *state.borrow_mut() = Some(State {
            config: config.clone(),
            events,
            browsers: Vec::new(),
            page_order: Vec::new(),
            page_sessions: HashMap::new(),
            contexts: crate::session_contexts::SessionContexts::default(),
            active_page_id: None,
            restore_target: None,
            restore_plan: None,
            restore_slots: None,
            visible: true,
            closing: false,
        })
    });
    let settings = Settings {
        locale: CefString::from("fr"),
        root_cache_path: CefString::from(config.profile.to_string_lossy().as_ref()),
        cache_path: CefString::from(config.profile.join("Default").to_string_lossy().as_ref()),
        persist_session_cookies: 1,
        log_file: CefString::from(config.profile.join("cef.log").to_string_lossy().as_ref()),
        ..Default::default()
    };
    let mut app = BrowserApp::new(config.controlled);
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
    if PEER_CLOSED.load(Ordering::Acquire) {
        post(Command::Close);
    }
    run_message_loop();
    INITIALIZED.store(false, Ordering::Release);
    STATE.with(|state| *state.borrow_mut() = None);
    shutdown();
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
fn active() -> Option<Browser> {
    let id = STATE.with(|s| s.borrow().as_ref()?.active_page_id)?;
    page(id)
}
fn page(identifier: i32) -> Option<Browser> {
    STATE.with(|s| {
        s.borrow()
            .as_ref()?
            .browsers
            .iter()
            .find(|browser| browser.identifier() == identifier)
            .cloned()
    })
}
fn active_id() -> Option<i32> {
    STATE.with(|s| s.borrow().as_ref()?.active_page_id)
}
fn browsers() -> Vec<Browser> {
    STATE.with(|s| {
        s.borrow()
            .as_ref()
            .map(|s| s.browsers.clone())
            .unwrap_or_default()
    })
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
        state
            .borrow()
            .as_ref()?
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
    let Some(config) = STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone())) else {
        return false;
    };
    if !valid_url(url) {
        emit(Event::Error {
            message: "Adresse de page refusée par le routeur CEF.".into(),
        });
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
    let window = if crate::native_chrome::enabled() {
        WindowInfo {
            bounds: rect(config.bounds),
            ..window.set_as_popup(sys::HWND(std::ptr::null_mut()), "Track Content")
        }
    } else {
        window.set_as_child(
            sys::HWND(config.parent_window as *mut _),
            &rect(config.bounds),
        )
    };
    let mut client = BrowserClient::new(true, restore_index);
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
            Some(&BrowserSettings::default()),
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

fn show_active(bounds: Bounds, visible: bool) {
    let selected = active_id();
    let selected_window = active()
        .and_then(|browser| browser.host())
        .map(|host| host.window_handle().0);
    let mut updated = std::collections::HashSet::new();
    for browser in browsers() {
        let window = browser.host().map(|host| host.window_handle().0);
        if crate::native_chrome::enabled() && !updated.insert(window) {
            continue;
        }
        update_view(
            browser.clone(),
            bounds,
            visible
                && if crate::native_chrome::enabled() {
                    window == selected_window
                } else {
                    Some(browser.identifier()) == selected
                },
        );
    }
}

fn update_view(mut browser: Browser, bounds: Bounds, visible: bool) {
    if crate::native_chrome::enabled() {
        let parent = STATE.with(|s| {
            s.borrow()
                .as_ref()
                .map(|s| (s.config.parent_window, s.config.parent_process_id))
        });
        if let (Some((parent, parent_pid)), Some(host)) = (parent, browser.host()) {
            let child = host.window_handle().0 as windows_sys::Win32::Foundation::HWND;
            if child.is_null() {
                return;
            }
            let profile = STATE.with(|state| {
                state
                    .borrow()
                    .as_ref()
                    .map(|state| state.config.profile.clone())
            });
            if let Some(profile) = profile
                && let Err(message) = crate::native_chrome::initialize_bookmark_bar(&profile, &host)
            {
                emit(Event::Error { message });
            }
            if let Err(message) =
                crate::native_chrome::display(parent as _, parent_pid, child, bounds, visible)
            {
                emit(Event::Error { message });
                STATE.with(|s| {
                    if let Some(state) = s.borrow_mut().as_mut() {
                        state.closing = true;
                    }
                });
                for page in browsers() {
                    if let Some(host) = page.host() {
                        host.close_browser(1);
                    }
                }
            }
        }
        return;
    }
    if let Some(view) = browser_view_get_for_browser(Some(&mut browser))
        && let Some(window) = view.window()
    {
        // CefWindow::set_bounds changes the Views root as well as the HWND.
        // For this native-hosted Chrome child it resets the origin and can leave
        // the BrowserView blank. Use the child HWND as in CEF's Windows sample;
        // one synchronous operation owns both position and size on this thread.
        let parent = STATE.with(|s| s.borrow().as_ref().map(|s| s.config.parent_window));
        let child = window.window_handle().0 as windows_sys::Win32::Foundation::HWND;
        if let Some(parent) = parent
            && let Err(message) = crate::placement::apply(parent as _, child, bounds)
        {
            emit(Event::Error { message });
            return;
        }
        if (window.is_visible() != 0) != visible {
            if visible {
                window.show();
            } else {
                window.hide();
            }
        }
    }
}

pub fn post(command: Command) {
    let _ = post_task(ThreadId::UI, Some(&mut HostTask::new(command)));
}

pub fn initialized() -> bool {
    INITIALIZED.load(Ordering::Acquire)
}

pub fn peer_closed() {
    PEER_CLOSED.store(true, Ordering::Release);
    if INITIALIZED.load(Ordering::Acquire) {
        post(Command::Close);
    }
}

fn emit_page_metadata(browser: &Browser, title: Option<String>) {
    let Some(frame) = browser.main_frame() else {
        return;
    };
    let Some(session_id) = page_session_id(browser.identifier()) else {
        return;
    };
    emit(Event::Page {
        page_id: browser.identifier(),
        session_id,
        title: title.unwrap_or_default(),
        url: CefString::from(&frame.url()).to_string(),
    });
}

fn activate_page(identifier: i32) {
    let (bounds, visible, exists) = STATE.with(|state| {
        let mut state = state.borrow_mut();
        let Some(state) = state.as_mut() else {
            return (
                Bounds {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                },
                false,
                false,
            );
        };
        let exists = state
            .browsers
            .iter()
            .any(|browser| browser.identifier() == identifier);
        if exists {
            state.active_page_id = Some(identifier);
        }
        (state.config.bounds, state.visible, exists)
    });
    if exists {
        show_active(bounds, visible);
        if let Some(browser) = page(identifier)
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
        let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(identifier)));
    }
}

wrap_task! {
    struct WindowReady { identifier: i32 }
    impl Task {
        fn execute(&self) {
            let browser = browsers().into_iter().find(|b| b.identifier() == self.identifier);
            let Some(browser) = browser else { return; };
            let Some(host) = browser.host() else { return; };
            let window = host.window_handle().0;
            // Chrome style calls OnAfterCreated before the BrowserView joins its
            // native child Widget. Wait for CEF to finish that construction.
            if window.is_null() {
                let _ = post_delayed_task(ThreadId::UI, Some(&mut WindowReady::new(self.identifier)), 10);
                return;
            }
            if browser.is_popup()!=0 {crate::native_metrics::register_popup(window as _);}
            let is_active = active().is_some_and(|active| active.identifier() == self.identifier);
            let (bounds, visible, closing) = STATE.with(|s| {
                let s = s.borrow(); let s = s.as_ref().expect("CEF initialized state");
                (s.config.bounds, s.visible, s.closing)
            });
            show_active(bounds, visible);
            if crate::native_chrome::enabled() && crate::native_metrics::get(window as _).is_none() && !closing {
                let _ = post_delayed_task(ThreadId::UI, Some(&mut WindowReady::new(self.identifier)), 16);
                return;
            }
            if is_active {
                let window=if crate::native_chrome::enabled() {crate::native_chrome::viewport(window as _).map(|window|window as u64).unwrap_or(0)} else {window as u64};
                if window==0 {return;}
        if let Some(session_id) = page_session_id(self.identifier) {
            emit(Event::Created { page_id: self.identifier, window, session_id });
        }
            }
            emit_page_metadata(&browser, None);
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
                    STATE.with(|s| { if let Some(s) = s.borrow_mut().as_mut() { s.closing = true; } });
                    let all = browsers();
                    if all.is_empty() { quit_message_loop(); }
                    for browser in all { if let Some(host) = browser.host() { host.close_browser(0); } }
                }
                Command::Bounds { bounds, visible } => {
                    STATE.with(|s| { if let Some(s) = s.borrow_mut().as_mut() { s.config.bounds = *bounds; s.visible = *visible; } });
                    show_active(*bounds, *visible);
                }
                Command::RegisterSession { session_id } => {
                    let already_registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    let at_capacity = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.len() >= 32));
                    if !already_registered && at_capacity {
                        emit(Event::Error { message: "Le navigateur est limité à 32 sessions.".into() });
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
                    let valid = (2..=MAX_PAGES).contains(page_count)
                        && *active_index < *page_count;
                    let outcome = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let Some(state) = state.as_mut() else { return BeginRestoreOutcome::Rejected; };
                        if !valid {
                            return BeginRestoreOutcome::Rejected;
                        }
                        let plan = (*active_index, *page_count);
                        if state.restore_plan == Some(plan) {
                            return BeginRestoreOutcome::Duplicate;
                        }
                        if state.restore_plan.is_some()
                            || state.restore_target.is_some()
                            || state.browsers.len() != 1
                        {
                            return BeginRestoreOutcome::Rejected;
                        }
                        state.restore_plan = Some(plan);
                        state.restore_target = Some(plan);
                        let mut slots = vec![None; *page_count];
                        if let Some(first) = state.page_order.first().copied() {
                            slots[0] = Some(first);
                        }
                        state.restore_slots = Some(slots);
                        BeginRestoreOutcome::Started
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
                Command::RestorePage { url, session_id, restore_index } => {
                    let registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    if !valid_url(url) || !valid_session_id(session_id) || !registered {
                        emit(Event::Error { message: "Adresse refusée dans la restauration des pages CEF.".into() });
                        return;
                    }
                    let accepted = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let Some(state) = state.as_mut() else { return false; };
                        let Some((_, expected)) = state.restore_target else { return false; };
                        if *restore_index == 0 || *restore_index >= expected { return false; }
                        state.restore_slots.as_ref().is_some_and(|slots| slots.get(*restore_index).is_some_and(Option::is_none))
                    });
                    if !accepted {
                        emit(Event::Error { message: "Page de restauration CEF inattendue.".into() });
                        return;
                    }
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
                }
                Command::NewPage { session_id } => {
                    let registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    if !registered {
                        emit(Event::Error { message: "Session navigateur inconnue; création de page refusée.".into() });
                    } else if browsers().len() >= MAX_PAGES {
                        emit(Event::Error { message: "Le navigateur est limité à 32 pages ouvertes.".into() });
                    } else {
                        let _ = create_browser(DEFAULT_HOME_URL, session_id, None);
                    }
                }
                Command::OpenUrlInSession { url, session_id } => {
                    let registered = STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.config.session_ids.iter().any(|id| id == session_id)));
                    if !registered || !valid_session_id(session_id) || !valid_navigation_url(url) {
                        emit(Event::Error { message: "Session ou adresse de destination invalide.".into() });
                    } else if browsers().len() >= MAX_PAGES {
                        emit(Event::Error { message: "Le navigateur est limité à 32 pages ouvertes.".into() });
                    } else {
                        let _ = create_browser(url, session_id, None);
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
                Command::ClosePage { page_id } => {
                    let (target, neighbor, bounds, visible, last) = STATE.with(|state| {
                        let mut state = state.borrow_mut();
                        let Some(state) = state.as_mut() else { return (None, None, Bounds { x: 0, y: 0, width: 1, height: 1 }, false, false); };
                        let Some(index) = state.page_order.iter().position(|id| id == page_id) else { return (None, None, state.config.bounds, state.visible, false); };
                        let last = state.page_order.len() == 1;
                        let neighbor = if last { None } else if index > 0 {
                            state.page_order.get(index - 1).copied()
                        } else {
                            state.page_order.get(index + 1).copied()
                        };
                        let was_active = state.active_page_id == Some(*page_id);
                        if was_active && let Some(neighbor) = neighbor {
                            state.active_page_id = Some(neighbor);
                        }
                        let target = state.browsers.iter().find(|browser| browser.identifier() == *page_id).cloned();
                        (target, was_active.then_some(neighbor).flatten(), state.config.bounds, state.visible, last)
                    });
                    let Some(target) = target else { return; };
                    if last {
                        if let Some(frame) = target.main_frame() {
                            frame.load_url(Some(&CefString::from(DEFAULT_HOME_URL)));
                        }
                        if let Some(session_id) = page_session_id(target.identifier()) {
                            emit(Event::Activated { page_id: target.identifier(), session_id });
                        }
                        return;
                    }
                    if let Some(neighbor) = neighbor {
                        show_active(bounds, visible);
                        if let Some(session_id) = page_session_id(neighbor) {
                            emit(Event::Activated { page_id: neighbor, session_id });
                        }
                    }
                    if let Some(host) = target.host() { host.close_browser(0); }
                }
                Command::Navigate { page_id, url } if valid_navigation_url(url) => {
                    if let Some(browser) = page(*page_id)
                        && let Some(frame) = browser.main_frame()
                    {
                        frame.load_url(Some(&CefString::from(url.as_str())));
                    }
                }
                Command::ImportBookmark { page_id, request_id, title, url, occurrence }
                    if valid_bookmark_import(request_id, title, url) => {
                    if let Some(browser) = page(*page_id) {
                        let frame = browser.main_frame();
                        let manager_open = frame.as_ref().is_some_and(|frame| {
                            matches!(CefString::from(&frame.url()).to_string().as_str(), "chrome://bookmarks/" | "chrome://bookmarks")
                        });
                        if !manager_open {
                            emit(Event::BookmarkImportResult {
                                request_id: request_id.clone(),
                                bookmark_id: None,
                                error: Some("manager_not_open".into()),
                            });
                        } else if let Some(frame) = frame {
                            match bookmark_import_script(request_id, title, url, *occurrence) {
                                Ok(script) => frame.execute_java_script(
                                    Some(&CefString::from(script.as_str())),
                                    Some(&CefString::from("chrome://bookmarks/")),
                                    0,
                                ),
                                Err(_) => emit(Event::BookmarkImportResult {
                                    request_id: request_id.clone(),
                                    bookmark_id: None,
                                    error: Some("invalid_request".into()),
                                }),
                            }
                        }
                    }
                }
                Command::Back { page_id } => if let Some(browser) = page(*page_id) { browser.go_back(); },
                Command::Forward { page_id } => if let Some(browser) = page(*page_id) { browser.go_forward(); },
                Command::Reload { page_id } => if let Some(browser) = page(*page_id) { browser.reload(); },
                _ => {}
            }
        }
    }
}

wrap_task! {
    struct ParentWatch;
    impl Task {
        fn execute(&self) {
            let alive = STATE.with(|s| s.borrow().as_ref().is_some_and(|s| parent_alive(&s.config)));
            if !alive {
                STATE.with(|state| {if let Some(state)=state.borrow_mut().as_mut(){state.closing=true;}});
                for browser in browsers() { if let Some(host) = browser.host() { host.close_browser(1); } }
            } else {
                if crate::native_chrome::enabled() {
                    let config = STATE.with(|s| s.borrow().as_ref().map(|s| (s.config.bounds, s.visible)));
                    if let Some((bounds, visible)) = config { show_active(bounds, visible); }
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
    struct BrowserApp { controlled: bool }
    impl App {
        fn on_before_command_line_processing(&self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            if process_type.is_none_or(|t| t.to_string().is_empty()) && let Some(line) = command_line {
                crate::native_chrome::configure_startup(line);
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
            crate::native_chrome::enabled().then(|| BrowserClient::new(false, None))
        }
        fn on_context_initialized(&self) {
            let config = STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()));
            let Some(config) = config else { return; };
            for session_id in &config.session_ids {
                if let Err(message) = ensure_request_context(session_id) {
                    emit(Event::Error { message });
                    quit_message_loop();
                    return;
                }
            }
            if let Err(message) = ensure_request_context(&config.session_id) {
                emit(Event::Error { message });
                quit_message_loop();
                return;
            }
            if !create_browser(&config.url, &config.session_id, None) {
                emit(Event::Error { message: "Création du composant Chromium impossible.".into() });
                quit_message_loop();
            }
            let _ = post_delayed_task(ThreadId::UI, Some(&mut ParentWatch::new()), 500);
        }
    }
}

wrap_client! {
    struct BrowserClient { select_new: bool, restore_index: Option<usize> }
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(Lifetime::new(self.select_new, self.restore_index)) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new()) }
        fn focus_handler(&self) -> Option<FocusHandler> { Some(PageFocus::new()) }
    }
}

wrap_focus_handler! {
    struct PageFocus;
    impl FocusHandler {
        fn on_got_focus(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser && active_id() != Some(browser.identifier()) {
                activate_page(browser.identifier());
            }
        }
    }
}

wrap_display_handler! {
    struct Display;
    impl DisplayHandler {
        fn on_fullscreen_mode_change(&self, browser:Option<&mut Browser>,fullscreen:i32) {
            if let Some(host)=browser.and_then(|browser|browser.host()) {crate::native_metrics::fullscreen(host.window_handle().0 as _,fullscreen!=0);}
        }
        fn on_address_change(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            if frame.is_some_and(|f| f.is_main() != 0)
                && let (Some(browser), Some(url)) = (browser, url) {
                if let Some(session_id) = page_session_id(browser.identifier()) {
                    emit(Event::Page {
                        page_id: browser.identifier(),
                        session_id,
                        title: String::new(),
                        url: url.to_string(),
                    });
                }
            }
        }
        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            let Some(title) = title.map(ToString::to_string) else { return; };
            let Some(browser) = browser else { return; };
            if active().is_some_and(|current| current.identifier() == browser.identifier())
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
                        "ok" if !value.is_empty() && value.len() <= 80 => emit(Event::BookmarkImportResult {
                            request_id: request_id.to_owned(),
                            bookmark_id: Some(value.to_owned()),
                            error: None,
                        }),
                        "err" if value.len() <= 64 => emit(Event::BookmarkImportResult {
                            request_id: request_id.to_owned(),
                            bookmark_id: None,
                            error: Some(value.to_owned()),
                        }),
                        _ => {}
                    }
                }
            }
            emit_page_metadata(browser, Some(title));
        }
    }
}

fn valid_bookmark_import(request_id: &str, title: &str, url: &str) -> bool {
    let authority = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .and_then(|rest| rest.split(['/', '?', '#']).next());
    !request_id.is_empty()
        && request_id.len() <= 80
        && request_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        && !title.trim().is_empty()
        && title.len() <= 512
        && !title.chars().any(char::is_control)
        && url.len() <= 4096
        && !url.chars().any(char::is_control)
        && authority.is_some_and(|host| {
            !host.is_empty() && !host.contains('@') && !host.chars().any(char::is_whitespace)
        })
}

fn bookmark_import_script(
    request_id: &str,
    title: &str,
    url: &str,
    occurrence: usize,
) -> Result<String, String> {
    let request_id = serde_json::to_string(request_id).map_err(|error| error.to_string())?;
    let title = serde_json::to_string(title).map_err(|error| error.to_string())?;
    let url = serde_json::to_string(url).map_err(|error| error.to_string())?;
    Ok(format!(
        r#"(rid=>{{globalThis.__trackContentBookmarkImportQueue=(globalThis.__trackContentBookmarkImportQueue||Promise.resolve()).then(async()=>{{const title={title};const url={url};const occurrence={occurrence};const finish=(status,value)=>{{document.title=`__TRACK_CONTENT_BOOKMARK_RESULT__:${{rid}}:${{status}}:${{value}}`;}};try{{if(location.href!=="chrome://bookmarks/"&&location.href!=="chrome://bookmarks")throw Error("manager_not_open");if(!globalThis.chrome?.bookmarks)throw Error("bookmark_api_unavailable");const roots=await new Promise(resolve=>chrome.bookmarks.getTree(resolve));const other=roots?.[0]?.children?.find(node=>node.id==="2"||node.title==="Other bookmarks");if(!other)throw Error("other_root_missing");let folder=other.children?.find(node=>node.title==="Track Content"&&!node.url);if(!folder)folder=await new Promise((resolve,reject)=>chrome.bookmarks.create({{parentId:other.id,title:"Track Content"}},node=>{{const error=chrome.runtime?.lastError;error?reject(error):resolve(node);}}));const children=await new Promise((resolve,reject)=>chrome.bookmarks.getChildren(folder.id,nodes=>{{const error=chrome.runtime?.lastError;error?reject(error):resolve(nodes||[]);}}));const duplicates=children.filter(node=>node.title===title&&node.url===url);if(duplicates[occurrence]){{finish("ok",duplicates[occurrence].id);return;}}const created=await new Promise((resolve,reject)=>chrome.bookmarks.create({{parentId:folder.id,index:children.length,title,url}},node=>{{const error=chrome.runtime?.lastError;error?reject(error):resolve(node);}}));finish("ok",created.id);}}catch(error){{const code=["manager_not_open","bookmark_api_unavailable","other_root_missing"].includes(error?.message)?error.message:"api_error";finish("err",code);}}}}).catch(()=>{{document.title=`__TRACK_CONTENT_BOOKMARK_RESULT__:${{rid}}:err:api_error`;}});}})({request_id});"#
    ))
}

wrap_life_span_handler! {
    struct Lifetime { select_new: bool, restore_index: Option<usize> }
    impl LifeSpanHandler {
        fn on_before_popup(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id: i32,
            target_url: Option<&CefString>, _target_frame_name: Option<&CefString>, _target_disposition: WindowOpenDisposition,
            _user_gesture: i32, _popup_features: Option<&PopupFeatures>, window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>, _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>, _no_javascript_access: Option<&mut i32>) -> i32 {
            if browsers().len() >= MAX_PAGES
                || STATE.with(|state| state.borrow().as_ref().is_some_and(|state| state.restore_target.is_some()))
                || target_url.is_some_and(|target| {
                let target = target.to_string();
                !target.is_empty() && !valid_url(&target)
            }) {
                return 1;
            }
            if let Some(client) = client {
                // A popup is a new top-level page, not the restore slot of its opener.
                *client = Some(BrowserClient::new(true, None));
            }
            // Preserve real popup/opener semantics, but create its page inside the same viewport.
            if let (Some(info), Some(config)) = (window_info, STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()))) {
                let native = WindowInfo { runtime_style: RuntimeStyle::CHROME, ..Default::default() };
                *info = if crate::native_chrome::enabled() {
                    WindowInfo { bounds: rect(config.bounds), ..native.set_as_popup(sys::HWND(std::ptr::null_mut()), "Track Content") }
                } else { native.set_as_child(sys::HWND(config.parent_window as *mut _), &rect(config.bounds)) };
            }
            0
        }
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            if browsers().len() >= MAX_PAGES {
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            let identifier = browser.identifier();
            let request_context = browser.host().and_then(|host| host.request_context());
            let session_id = request_context.and_then(|mut context| request_context_session_id(&mut context));
            let Some(session_id) = session_id else {
                emit(Event::Error { message: "La page Chromium a un contexte de session inconnu; aucune session par défaut ne sera supposée.".into() });
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            };
            let (selected, restore_complete, bounds, visible, accepted, restore_order) = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                let mut restore_complete = false;
                let mut accepted = true;
                if let Some((active_index, _expected)) = s.restore_target {
                    if let (Some(index), Some(slots)) = (self.restore_index, s.restore_slots.as_mut()) {
                        if index < slots.len() && slots[index].is_none() {
                            slots[index] = Some(identifier);
                            if slots.iter().all(Option::is_some) {
                                s.page_order = slots.iter().map(|id| id.expect("checked filled slot")).collect();
                                s.active_page_id = s.page_order.get(active_index).copied();
                                s.restore_target = None;
                                restore_complete = true;
                            }
                        } else { accepted = false; }
                    } else { accepted = false; }
                } else if self.restore_index.is_some() {
                    accepted = false;
                } else {
                    s.page_order.push(identifier);
                    if self.select_new || s.active_page_id.is_none() { s.active_page_id = Some(identifier); }
                }
                if accepted {
                    s.browsers.push(browser.clone());
                    s.page_sessions.insert(identifier, session_id.clone());
                }
                let restore_order = if restore_complete {
                    s.page_order.iter().filter_map(|id| s.page_sessions.get(id).map(|session_id| (*id, session_id.clone()))).collect()
                } else { Vec::new() };
                (s.active_page_id, restore_complete, s.config.bounds, s.visible, accepted, restore_order)
            });
            if !accepted {
                emit(Event::Error { message: "Index de restauration CEF dupliqué ou inattendu; cette page est refusée.".into() });
                if let Some(host) = browser.host() { host.close_browser(1); }
                return;
            }
            let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(identifier)));
            if let Some(selected) = selected {
                if selected != identifier || restore_complete {
                    show_active(bounds, visible);
                    let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(selected)));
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
            let Some(closed_session) = page_session_id(identifier) else {
                // A rejected/unknown browser must not perturb the accepted page set.
                return;
            };
            let (next, bounds, visible, closing) = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                let old_index = s.page_order.iter().position(|id| *id == identifier).unwrap_or(0);
                if !parent_alive(&s.config) {s.closing=true;}
                s.browsers.retain(|b| b.identifier() != identifier);
                s.page_order.retain(|id| *id != identifier);
                if s.active_page_id == Some(identifier) {
                    s.active_page_id = if old_index > 0 {
                        s.page_order.get(old_index - 1).copied()
                    } else {
                        s.page_order.first().copied()
                    };
                }
                let next = s.active_page_id.and_then(|id| s.browsers.iter().find(|b| b.identifier() == id).cloned());
                (next, s.config.bounds, s.visible, s.closing)
            });
            STATE.with(|state| { if let Some(state) = state.borrow_mut().as_mut() { state.page_sessions.remove(&identifier); } });
            emit(Event::PageClosed { page_id: identifier, session_id: closed_session.clone() });
            if closing {
                if browsers().is_empty() {emit(Event::Closed);quit_message_loop();}
            } else if let Some(next) = next {
                show_active(bounds, visible);
                let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(next.identifier())));
                if let Some(session_id) = page_session_id(next.identifier()) {
                    emit(Event::Activated { page_id: next.identifier(), session_id });
                }
                emit_page_metadata(&next, None);
            } else if !create_browser(DEFAULT_HOME_URL, &closed_session, None) {
                emit(Event::Error { message: "Impossible de conserver une page d’accueil active.".into() });
                emit(Event::Closed);
                quit_message_loop();
            }
        }
    }
}
