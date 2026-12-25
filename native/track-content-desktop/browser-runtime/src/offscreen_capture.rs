//! Mode autonome « rendu d'export » : peint la scène hors écran et livre les pixels bruts.
//!
//! Lancé par Desktop avec `--track-offscreen-capture=<profil jetable>` et
//! `--track-capture-page=<file:///…/tc-osr-stage.html>`. Aucune fenêtre, aucun port, aucun compte.
//! Entrée : une ligne JSON par segment sur stdin. Sortie : les paquets `TCF1` décrits dans
//! `tc-osr-overlay-worker.mjs`, ici en BGRA prémultiplié tel que `OnPaint` le fournit.
//!
//! Une peinture n'indique pas l'image qu'elle montre. La page écrit donc sous la scène une bande
//! de 8 px (80 bits de 4 px) qui numérote le palier ; toute peinture d'un autre numéro est ignorée.
use cef::*;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{BufRead, Write};
use std::path::PathBuf;

const PROFILE_SWITCH: &str = "--track-offscreen-capture=";
const PAGE_SWITCH: &str = "--track-capture-page=";
const MARKER_HEIGHT: i32 = 8;
const MARKER_BITS: usize = 80;
const MARKER_CELL: usize = 4;
const MAX_SIDE: i32 = 3840;
const ERROR_PREFIX: &str = "TC_OSR_ERROR ";

const PACKET_BGRA: u8 = 0;
const PACKET_END: u8 = 2;
const PACKET_ERROR: u8 = 3;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CaptureJob {
    job_url: String,
    width: i32,
    height: i32,
}

#[derive(Default)]
struct Capture {
    browser: Option<Browser>,
    page_ready: bool,
    queue: VecDeque<CaptureJob>,
    active: Option<CaptureJob>,
    /// Numéro du palier attendu ; il ne revient jamais en arrière d'un segment à l'autre.
    expected: u32,
    closing: bool,
}

thread_local! { static CAPTURE: RefCell<Capture> = RefCell::new(Capture::default()); }

pub struct CaptureArgs {
    profile: PathBuf,
    page: String,
}

/// `None` quand le composant est lancé normalement, comme navigateur.
pub fn requested() -> Option<CaptureArgs> {
    let find = |prefix: &str| std::env::args().find_map(|a| a.strip_prefix(prefix).map(str::to_owned));
    Some(CaptureArgs {
        profile: PathBuf::from(find(PROFILE_SWITCH)?).components().collect(),
        page: find(PAGE_SWITCH)?,
    })
}

pub fn run(args: CaptureArgs, main_args: &MainArgs, sandbox_info: *mut u8) -> Result<i32, String> {
    if !args.page.starts_with("file:///") || !args.page.ends_with("/tc-osr-stage.html") {
        return Err("Page de capture refusée : seule la scène d'export locale est admise.".into());
    }
    std::fs::create_dir_all(&args.profile).map_err(|e| e.to_string())?;
    let settings = Settings {
        locale: CefString::from("fr"),
        root_cache_path: CefString::from(args.profile.to_string_lossy().as_ref()),
        cache_path: CefString::from(args.profile.join("Default").to_string_lossy().as_ref()),
        windowless_rendering_enabled: 1,
        log_severity: LogSeverity::DISABLE,
        ..Default::default()
    };
    let mut app = CaptureApp::new(args.page);
    if initialize(Some(main_args), Some(&settings), Some(&mut app), sandbox_info) != 1 {
        return Err(format!("Initialisation CEF échouée ({}).", get_exit_code()));
    }
    run_message_loop();
    CAPTURE.with(|c| *c.borrow_mut() = Capture::default());
    shutdown();
    Ok(0)
}

/// Écrit un paquet ; faux quand Desktop n'écoute plus.
fn write_packet(kind: u8, start: u32, duration: u32, payload: &[u8]) -> bool {
    let mut header = [0u8; 17];
    header[..4].copy_from_slice(b"TCF1");
    header[4] = kind;
    header[5..9].copy_from_slice(&start.to_le_bytes());
    header[9..13].copy_from_slice(&duration.to_le_bytes());
    header[13..17].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    let mut out = std::io::stdout().lock();
    out.write_all(&header)
        .and_then(|()| out.write_all(payload))
        .and_then(|()| out.flush())
        .is_ok()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Marker {
    sequence: u32,
    start: u32,
    duration: u32,
    done: bool,
}

/// Lit la bande de contrôle au centre de chaque cellule ; `None` si la somme ne concorde pas.
fn read_marker(row: &[u8]) -> Option<Marker> {
    if row.len() < MARKER_BITS * MARKER_CELL * 4 {
        return None;
    }
    let bit = |index: usize| u32::from(row[(index * MARKER_CELL + MARKER_CELL / 2) * 4 + 1] > 127);
    let word = |from: usize, bits: usize| (from..from + bits).fold(0u32, |acc, i| (acc << 1) | bit(i));
    let words = [word(0, 24), word(24, 24), word(48, 24)];
    let check = words.iter().fold(0u32, |acc, value| {
        acc ^ (value & 255) ^ ((value >> 8) & 255) ^ ((value >> 16) & 255)
    });
    if word(72, 8) != (check ^ 0xa5) & 255 {
        return None;
    }
    Some(Marker {
        sequence: words[0],
        start: words[1],
        duration: words[2] & 0x7f_ffff,
        done: words[2] & 0x80_0000 != 0,
    })
}

fn execute_script(browser: &Browser, script: &str) {
    if let Some(frame) = browser.main_frame() {
        frame.execute_java_script(
            Some(&CefString::from(script)),
            Some(&CefString::from(&frame.url())),
            0,
        );
    }
}

/// Démarre le segment suivant si la page est prête et qu'aucun autre n'est en cours.
fn pump() {
    let start = CAPTURE.with(|c| {
        let mut c = c.borrow_mut();
        if !c.page_ready || c.active.is_some() {
            return None;
        }
        let browser = c.browser.clone()?;
        let Some(job) = c.queue.pop_front() else {
            return c.closing.then_some((browser, None));
        };
        let first = c.expected;
        c.expected = (first + 1) & 0xff_ffff;
        c.active = Some(job.clone());
        Some((browser, Some((job, first))))
    });
    let Some((browser, next)) = start else { return };
    let Some((job, first)) = next else {
        if let Some(host) = browser.host() {
            host.close_browser(1);
        }
        return;
    };
    if let Some(host) = browser.host() {
        host.was_resized();
        host.invalidate(PaintElementType::VIEW);
    }
    let url = serde_json::to_string(&job.job_url).unwrap_or_default();
    execute_script(&browser, &format!("window.__tcOsrStart({url},{},{first})", job.height));
}

fn finish_job() {
    CAPTURE.with(|c| c.borrow_mut().active = None);
    pump();
}

fn fail_job(message: &str) {
    if CAPTURE.with(|c| c.borrow().active.is_some()) {
        write_packet(PACKET_ERROR, 0, 0, message.as_bytes());
        finish_job();
    }
}

fn receive_paint(browser: &Browser, buffer: *const u8, width: i32, height: i32) {
    let accepted = CAPTURE.with(|c| {
        let mut c = c.borrow_mut();
        let job = c.active.as_ref()?;
        if buffer.is_null() || width != job.width || height != job.height + MARKER_HEIGHT {
            return None;
        }
        let stride = width as usize * 4;
        let scene = stride * job.height as usize;
        // SAFETY: CEF garantit `width * height * 4` octets lisibles pendant l'appel.
        let pixels = unsafe { std::slice::from_raw_parts(buffer, stride * height as usize) };
        let row = scene + stride * (MARKER_HEIGHT as usize / 2);
        let marker = read_marker(&pixels[row..row + stride])?;
        if marker.sequence != c.expected {
            return None;
        }
        c.expected = (c.expected + 1) & 0xff_ffff;
        Some((marker, &pixels[..scene]))
    });
    let Some((marker, scene)) = accepted else { return };
    let delivered = if marker.done {
        write_packet(PACKET_END, 0, 0, &[])
    } else {
        write_packet(PACKET_BGRA, marker.start, marker.duration, scene)
    };
    if !delivered {
        CAPTURE.with(|c| {
            let mut c = c.borrow_mut();
            c.queue.clear();
            c.closing = true;
        });
        finish_job();
    } else if marker.done {
        finish_job();
    } else {
        execute_script(browser, "window.__tcOsrNext()");
    }
}

fn read_jobs() {
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let job = serde_json::from_str::<CaptureJob>(&line).ok().filter(|job| {
            job.job_url.starts_with("file:///")
                && (320..=MAX_SIDE).contains(&job.width)
                && (2..=MAX_SIDE).contains(&job.height)
        });
        let _ = post_task(ThreadId::UI, Some(&mut Enqueue::new(job)));
    }
    let _ = post_task(ThreadId::UI, Some(&mut FinishInput::new()));
}

wrap_task! {
    struct Enqueue { job: Option<CaptureJob> }
    impl Task {
        fn execute(&self) {
            let Some(job) = self.job.clone() else {
                write_packet(PACKET_ERROR, 0, 0, "Segment refusé par le composant de capture.".as_bytes());
                return;
            };
            CAPTURE.with(|c| c.borrow_mut().queue.push_back(job));
            pump();
        }
    }
}

wrap_task! {
    struct FinishInput;
    impl Task {
        fn execute(&self) {
            CAPTURE.with(|c| c.borrow_mut().closing = true);
            pump();
        }
    }
}

wrap_app! {
    struct CaptureApp { page: String }
    impl App {
        fn on_before_command_line_processing(&self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            if process_type.is_none_or(|t| t.to_string().is_empty()) && let Some(line) = command_line {
                for name in [
                    // La scène lit ses images et son segment sur le disque, jamais sur le réseau.
                    "allow-file-access-from-files",
                    "no-first-run",
                    "disable-background-networking",
                    "disable-component-update",
                    "disable-sync",
                    "ignore-gpu-blocklist",
                    "enable-unsafe-swiftshader",
                ] {
                    line.append_switch(Some(&CefString::from(name)));
                }
                // Une animation codée doit être peinte avec la page, dans la même image.
                line.append_switch_with_value(
                    Some(&CefString::from("disable-features")),
                    Some(&CefString::from("IsolateSandboxedIframes,CalculateNativeWinOcclusion")),
                );
            }
        }
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(CaptureProcess::new(self.page.clone()))
        }
    }
}

wrap_browser_process_handler! {
    struct CaptureProcess { page: String }
    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            let mut window = WindowInfo {
                runtime_style: RuntimeStyle::ALLOY,
                ..Default::default()
            }
            .set_as_windowless(sys::HWND(std::ptr::null_mut()));
            // Tampon logiciel : `on_paint` livre directement les octets BGRA.
            window.shared_texture_enabled = 0;
            let settings = BrowserSettings {
                windowless_frame_rate: 60,
                background_color: 0,
                ..Default::default()
            };
            let created = browser_host_create_browser(
                Some(&window),
                Some(&mut CaptureClient::new()),
                Some(&CefString::from(self.page.as_str())),
                Some(&settings),
                None,
                None,
            );
            if created != 1 {
                write_packet(PACKET_ERROR, 0, 0, "Création du rendu hors écran impossible.".as_bytes());
                quit_message_loop();
                return;
            }
            std::thread::spawn(read_jobs);
        }
    }
}

wrap_client! {
    struct CaptureClient;
    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> { Some(CaptureSurface::new()) }
        fn load_handler(&self) -> Option<LoadHandler> { Some(CaptureLoading::new()) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(CaptureConsole::new()) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(CaptureLifetime::new()) }
        fn request_handler(&self) -> Option<RequestHandler> { Some(CaptureRequests::new()) }
    }
}

wrap_life_span_handler! {
    struct CaptureLifetime;
    impl LifeSpanHandler {
        fn on_after_created(&self, browser: Option<&mut Browser>) {
            CAPTURE.with(|c| c.borrow_mut().browser = browser.cloned());
        }
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            CAPTURE.with(|c| c.borrow_mut().browser = None);
            quit_message_loop();
        }
    }
}

wrap_load_handler! {
    struct CaptureLoading;
    impl LoadHandler {
        fn on_load_end(&self, _browser: Option<&mut Browser>, frame: Option<&mut Frame>, _http_status_code: i32) {
            if frame.is_some_and(|frame| frame.is_main() != 0) {
                CAPTURE.with(|c| c.borrow_mut().page_ready = true);
                pump();
            }
        }
    }
}

wrap_display_handler! {
    struct CaptureConsole;
    impl DisplayHandler {
        fn on_console_message(&self, _browser: Option<&mut Browser>, _level: LogSeverity, message: Option<&CefString>, _source: Option<&CefString>, _line: i32) -> i32 {
            if let Some(text) = message.map(ToString::to_string)
                && let Some(reason) = text.strip_prefix(ERROR_PREFIX)
            {
                fail_job(reason);
            }
            1
        }
    }
}

wrap_request_handler! {
    struct CaptureRequests;
    impl RequestHandler {
        fn on_render_process_terminated(&self, _browser: Option<&mut Browser>, _status: TerminationStatus, _error_code: i32, _error_string: Option<&CefString>) {
            fail_job("Le moteur de scène s'est arrêté pendant le rendu.");
            quit_message_loop();
        }
    }
}

wrap_render_handler! {
    struct CaptureSurface;
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            let Some(rect) = rect else { return; };
            let (width, height) = CAPTURE.with(|c| {
                c.borrow().active.as_ref().map_or((1920, 1080), |job| (job.width, job.height))
            });
            (rect.x, rect.y) = (0, 0);
            (rect.width, rect.height) = (width, height + MARKER_HEIGHT);
        }

        fn on_paint(
            &self,
            browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            buffer: *const u8,
            width: i32,
            height: i32,
        ) {
            if type_ == PaintElementType::VIEW && let Some(browser) = browser {
                receive_paint(browser, buffer, width, height);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(sequence: u32, start: u32, duration: u32, done: bool) -> Vec<u8> {
        let words = [sequence, start, duration | if done { 0x80_0000 } else { 0 }];
        let check = words.iter().fold(0u32, |acc, v| acc ^ (v & 255) ^ ((v >> 8) & 255) ^ ((v >> 16) & 255));
        let mut bits: Vec<u32> = Vec::new();
        for word in words {
            bits.extend((0..24).rev().map(|i| (word >> i) & 1));
        }
        bits.extend((0..8).rev().map(|i| (((check ^ 0xa5) & 255) >> i) & 1));
        bits.iter()
            .flat_map(|bit| [if *bit == 1 { 255u8 } else { 0 }; MARKER_CELL * 4])
            .collect()
    }

    #[test]
    fn marker_round_trips_and_rejects_corruption() {
        let row = encode(70_001, 12, 90, false);
        assert_eq!(
            read_marker(&row),
            Some(Marker { sequence: 70_001, start: 12, duration: 90, done: false })
        );
        assert!(read_marker(&encode(3, 0, 0, true)).is_some_and(|marker| marker.done));
        let mut corrupted = row;
        for byte in &mut corrupted[23 * MARKER_CELL * 4..24 * MARKER_CELL * 4] {
            *byte = 255 - *byte;
        }
        assert_eq!(read_marker(&corrupted), None);
        assert_eq!(read_marker(&[0; 64]), None);
    }
}
