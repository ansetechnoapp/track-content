//! CEF owns creation, focus, editing, popup lifetime and its Chrome BrowserView.
use crate::{
    ipc,
    protocol::{Bounds, Command, Config, Event, MAX_MESSAGE},
};
use cef::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{cell::RefCell, fs::File, io::Read, sync::mpsc};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, IsWindow};
static PEER_CLOSED: AtomicBool = AtomicBool::new(false);
static INITIALIZED: AtomicBool = AtomicBool::new(false);

struct State {
    config: Config,
    events: mpsc::Sender<Event>,
    browsers: Vec<Browser>,
    visible: bool,
    closing: bool,
}
thread_local! { static STATE: RefCell<Option<State>> = const { RefCell::new(None) }; }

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
    let config: Config = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if config.schema_version != 1
        || config.token.len() != 64
        || config.port == 0
        || !parent_alive(&config)
        || !valid_url(&config.url)
    {
        return Err("Configuration du navigateur invalide.".into());
    }
    std::fs::create_dir_all(&config.profile).map_err(|e| e.to_string())?;
    let events = ipc::start(&config);
    STATE.with(|state| {
        *state.borrow_mut() = Some(State {
            config: config.clone(),
            events,
            browsers: Vec::new(),
            visible: true,
            closing: false,
        })
    });
    let settings = Settings {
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
        && (url.starts_with("https://")
            || url.starts_with("http://")
            || matches!(url, "chrome://extensions/" | "chrome://extensions"))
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
    STATE.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            let _ = s.events.send(event);
        }
    });
}
fn active() -> Option<Browser> {
    STATE.with(|s| s.borrow().as_ref()?.browsers.last().cloned())
}
fn browsers() -> Vec<Browser> {
    STATE.with(|s| {
        s.borrow()
            .as_ref()
            .map(|s| s.browsers.clone())
            .unwrap_or_default()
    })
}

fn update_view(mut browser: Browser, bounds: Bounds, visible: bool) {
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
            if active().is_none_or(|active| active.identifier() != self.identifier) { return; }
            let (bounds, visible, closing) = STATE.with(|s| {
                let s = s.borrow(); let s = s.as_ref().expect("CEF initialized state");
                (s.config.bounds, s.visible, s.closing)
            });
            for other in browsers() {
                let show = visible && other.identifier() == self.identifier;
                update_view(other, bounds, show);
            }
            emit(Event::Created { window: window as u64 });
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
                    let all = browsers();
                    let active_id = all.last().map(|b| b.identifier());
                    for browser in all {
                        let show = *visible && Some(browser.identifier()) == active_id;
                        update_view(browser, *bounds, show);
                    }
                }
                command => if let Some(browser) = active() {
                    match command {
                        Command::Navigate { url } if valid_url(url) => {
                            if let Some(frame) = browser.main_frame() { frame.load_url(Some(&CefString::from(url.as_str()))); }
                        }
                        Command::Back => browser.go_back(),
                        Command::Forward => browser.go_forward(),
                        Command::Reload => browser.reload(),
                        _ => {}
                    }
                }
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
                for browser in browsers() { if let Some(host) = browser.host() { host.close_browser(1); } }
            } else { let _ = post_delayed_task(ThreadId::UI, Some(&mut ParentWatch::new()), 500); }
        }
    }
}

wrap_app! {
    struct BrowserApp { controlled: bool }
    impl App {
        fn on_before_command_line_processing(&self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            if process_type.is_none_or(|t| t.to_string().is_empty()) && self.controlled
                && let Some(line) = command_line {
                line.append_switch_with_value(Some(&CefString::from("remote-debugging-port")), Some(&CefString::from("0")));
                line.append_switch_with_value(Some(&CefString::from("remote-debugging-address")), Some(&CefString::from("127.0.0.1")));
            }
        }
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> { Some(ProcessHandler::new()) }
    }
}

wrap_browser_process_handler! {
    struct ProcessHandler;
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let config = STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()));
            let Some(config) = config else { return; };
            let window = WindowInfo { runtime_style: RuntimeStyle::CHROME, ..Default::default() }
                .set_as_child(sys::HWND(config.parent_window as *mut _), &rect(config.bounds));
            let mut client = BrowserClient::new();
            if browser_host_create_browser(Some(&window), Some(&mut client), Some(&CefString::from(config.url.as_str())), Some(&BrowserSettings::default()), None, None) != 1 {
                emit(Event::Error { message: "Création du composant Chromium impossible.".into() });
                quit_message_loop();
            }
            let _ = post_delayed_task(ThreadId::UI, Some(&mut ParentWatch::new()), 500);
        }
    }
}

wrap_client! {
    struct BrowserClient;
    impl Client {
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(Lifetime::new()) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(Display::new()) }
    }
}

wrap_display_handler! {
    struct Display;
    impl DisplayHandler {
        fn on_address_change(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, url: Option<&CefString>) {
            if frame.is_some_and(|f| f.is_main() != 0)
                && browser.is_some_and(|b| active().is_some_and(|a| a.identifier() == b.identifier()))
                && let Some(url) = url {
                emit(Event::Page { url: url.to_string() });
            }
        }
    }
}

wrap_life_span_handler! {
    struct Lifetime;
    impl LifeSpanHandler {
        fn on_before_popup(&self, _browser: Option<&mut Browser>, _frame: Option<&mut Frame>, _popup_id: i32,
            _target_url: Option<&CefString>, _target_frame_name: Option<&CefString>, _target_disposition: WindowOpenDisposition,
            _user_gesture: i32, _popup_features: Option<&PopupFeatures>, window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>, _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>, _no_javascript_access: Option<&mut i32>) -> i32 {
            // Preserve real popup/opener semantics, but create its page inside the same viewport.
            if let (Some(info), Some(config)) = (window_info, STATE.with(|s| s.borrow().as_ref().map(|s| s.config.clone()))) {
                *info = WindowInfo { runtime_style: RuntimeStyle::CHROME, ..Default::default() }
                    .set_as_child(sys::HWND(config.parent_window as *mut _), &rect(config.bounds));
            }
            0
        }
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                s.browsers.push(browser.clone());
            });
            let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(browser.identifier())));
        }
        fn on_before_close(&self, browser: Option<&mut Browser>) {
            let Some(browser) = browser else { return; };
            let next = STATE.with(|s| {
                let mut s = s.borrow_mut(); let s = s.as_mut().expect("CEF initialized state");
                s.browsers.retain(|b| b.identifier() != browser.identifier());
                s.browsers.last().cloned().map(|b| (b, s.config.bounds, s.visible))
            });
            if let Some((next, bounds, visible)) = next {
                update_view(next.clone(), bounds, visible);
                let _ = post_task(ThreadId::UI, Some(&mut WindowReady::new(next.identifier())));
                if let Some(frame) = next.main_frame() { emit(Event::Page { url: CefString::from(&frame.url()).to_string() }); }
            } else { emit(Event::Closed); quit_message_loop(); }
        }
    }
}
