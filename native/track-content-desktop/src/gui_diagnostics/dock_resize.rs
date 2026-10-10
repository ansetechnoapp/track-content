//! Opt-in regression through the real shell, controlled egui input and a CEF child.
//! Separately verifies winit capture using posted Win32 button messages.
//! Uses an isolated profile and a loopback fixture; never touches a login.
use crate::app::TrackContentApp;
use eframe::{Frame, egui};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    net::TcpListener,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::{
        Input::KeyboardAndMouse::GetCapture,
        WindowsAndMessaging::{PostMessageW, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE},
    },
};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

struct DockCheck {
    app: TrackContentApp,
    output: PathBuf,
    success: Arc<AtomicBool>,
    started: Instant,
    advanced: Instant,
    stage: u8,
    grip: egui::Pos2,
    target: egui::Pos2,
    states: Vec<Value>,
    finished: bool,
    events: Vec<egui::Event>,
    stress_moves: u32,
    misplaced_frames: u32,
}

fn owner(frame: &Frame) -> Result<HWND, String> {
    match frame
        .window_handle()
        .map_err(|error| error.to_string())?
        .as_raw()
    {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get() as HWND),
        _ => Err("Diagnostic Windows uniquement.".into()),
    }
}

fn post_mouse(
    owner: HWND,
    message: u32,
    pos: egui::Pos2,
    scale: f32,
    down: bool,
) -> Result<(), String> {
    let x = (pos.x * scale).round() as i32;
    let y = (pos.y * scale).round() as i32;
    let packed = ((y as u32 & 0xffff) << 16) | (x as u32 & 0xffff);
    // SAFETY: A live HWND comes from this eframe Frame. Only mouse messages are
    // posted, with client coordinates of this application's own resize grip.
    if unsafe { PostMessageW(owner, message, usize::from(down), packed as isize) } == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

fn check_geometry(state: &Value, expected: f64) -> Result<(), String> {
    let width = state["panel"]["width"].as_f64().ok_or("Panneau absent")?;
    let saved = state["saved_width"].as_f64().ok_or("Préférence absente")?;
    if (width - expected).abs() > 2.0 || (saved - expected).abs() > 2.0 {
        return Err(format!(
            "Largeur attendue {expected}, rendue {width}, enregistrée {saved}."
        ));
    }
    let browser = &state["browser"];
    let dpi = browser["actual"]["dpi"].as_f64().ok_or("CEF absent")?;
    for key in ["x", "y", "width", "height"] {
        let actual = browser["actual"][key]
            .as_f64()
            .ok_or("Mesure HWND absente")?;
        let requested = browser["requested"][key]
            .as_f64()
            .ok_or("Demande CEF absente")?;
        if (actual - (requested * dpi / 96.0).round()).abs() > 2.0 {
            return Err(format!(
                "CEF {key}: mesure {actual}, demande {requested}, DPI {dpi}."
            ));
        }
    }
    Ok(())
}

impl DockCheck {
    fn mouse(
        &mut self,
        hwnd: HWND,
        message: u32,
        pos: egui::Pos2,
        scale: f32,
        down: bool,
    ) -> Result<(), String> {
        post_mouse(hwnd, message, pos, scale, down)?;
        self.events.push(if message == WM_MOUSEMOVE {
            egui::Event::PointerMoved(pos)
        } else {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: down,
                modifiers: egui::Modifiers::NONE,
            }
        });
        Ok(())
    }
    fn step(&mut self, ctx: &egui::Context, frame: &Frame) -> Result<bool, String> {
        if self.started.elapsed() > Duration::from_secs(60) {
            return Err(format!("Délai dépassé à l’étape {}.", self.stage));
        }
        if self.advanced.elapsed() < Duration::from_millis(if self.stage == 10 { 16 } else { 250 })
        {
            return Ok(false);
        }
        let state = self.app.browser_dock_diagnostic_state(ctx)?;
        self.states
            .push(json!({"step":"input_trace","stage":self.stage,"state":state}));
        let hwnd = owner(frame)?;
        let scale = ctx.pixels_per_point();
        match self.stage {
            0 => {
                if state["browser"].is_null() {
                    return Ok(false);
                }
                // The CEF HWND can exist for one frame before egui has sent
                // its final dock bounds. Wait for the real browser viewport
                // to settle instead of treating that transient as a layout
                // failure.
                if state["browser"]["requested"]["height"]
                    .as_f64()
                    .is_none_or(|height| height < 200.0)
                {
                    return Ok(false);
                }
                let painted = super::dock_pixels::capture(
                    hwnd,
                    &self.output.with_file_name("initial.png"),
                    &state["browser"]["actual"],
                )?;
                check_geometry(&state, 800.0)?;
                if !painted {
                    return Ok(false);
                }
                self.grip = egui::pos2(
                    state["panel"]["x"].as_f64().unwrap() as f32,
                    state["browser"]["actual"]["y"].as_f64().unwrap() as f32 / scale + 40.0,
                );
                self.target = self.grip + egui::vec2(300.0, 0.0);
                let child_left = state["browser"]["actual"]["x"].as_f64().unwrap();
                let child_right =
                    child_left + state["browser"]["actual"]["width"].as_f64().unwrap();
                let target_x = f64::from(self.target.x * scale);
                if target_x <= child_left || target_x >= child_right {
                    return Err(
                        "La cible de réduction ne traverse pas le navigateur enfant.".into(),
                    );
                }
                self.states.push(
                    json!({"step":"initial","state":state,"target_inside_original_child":true}),
                );
                self.mouse(hwnd, WM_MOUSEMOVE, self.grip, scale, false)?;
            }
            1 | 5 => {
                self.mouse(hwnd, WM_LBUTTONDOWN, self.grip, scale, true)?;
            }
            2 | 6 => {
                // SAFETY: Query mouse capture on the application's UI thread.
                if unsafe { GetCapture() } != hwnd {
                    return Err("winit n’a pas capturé la souris après WM_LBUTTONDOWN.".into());
                }
                self.states
                    .push(json!({"step":"winit_capture","parent_owns_capture":true}));
                self.mouse(hwnd, WM_MOUSEMOVE, self.target, scale, true)?;
            }
            3 | 7 => {
                check_geometry(&state, if self.stage == 3 { 500.0 } else { 720.0 })?;
                self.states.push(json!({"step":"dragged","state":state}));
                self.mouse(hwnd, WM_LBUTTONUP, self.target, scale, false)?;
            }
            4 => {
                check_geometry(&state, 500.0)?;
                if !unsafe { GetCapture() }.is_null() {
                    return Err("Capture non libérée.".into());
                }
                self.states
                    .push(json!({"step":"released_shrink","state":state}));
                self.grip = egui::pos2(state["panel"]["x"].as_f64().unwrap() as f32, self.grip.y);
                self.target = self.grip - egui::vec2(220.0, 0.0);
                self.mouse(hwnd, WM_MOUSEMOVE, self.grip, scale, false)?;
            }
            8 => {
                check_geometry(&state, 720.0)?;
                if !unsafe { GetCapture() }.is_null() {
                    return Err("Capture non libérée.".into());
                }
                let database = crate::storage::Database::open()?;
                let saved = database
                    .setting_value(crate::layout::LAYOUT_SETTING_KEY)?
                    .ok_or("Disposition absente de la base du profil de test")?;
                let restored: crate::layout::LayoutPreferences =
                    serde_json::from_value(saved).map_err(|error| error.to_string())?;
                if (restored.normalized().context_width - 720.0).abs() > 2.0 {
                    return Err("La largeur relue depuis SQLite n’est pas conservée.".into());
                }
                self.states.push(
                    json!({"step":"released_grow","state":state,"sqlite_reload_width":720.0}),
                );
                let painted = super::dock_pixels::capture(
                    hwnd,
                    &self.output.with_file_name("released.png"),
                    &state["browser"]["actual"],
                )?;
                self.states
                    .push(json!({"step":"pixels_after_resize","painted":painted}));
                if !painted {
                    return Err("Le contenu Chromium est absent après le relâchement.".into());
                }
                self.grip = egui::pos2(state["panel"]["x"].as_f64().unwrap() as f32, self.grip.y);
                self.mouse(hwnd, WM_MOUSEMOVE, self.grip, scale, false)?;
            }
            9 => self.mouse(hwnd, WM_LBUTTONDOWN, self.grip, scale, true)?,
            10 => {
                // Several continuous sweeps, rather than two isolated moves.
                self.stress_moves += 1;
                let phase = (self.stress_moves % 80) as f32 / 40.0;
                let width = 400.0 + 440.0 * if phase <= 1.0 { phase } else { 2.0 - phase };
                let right = state["panel"]["x"].as_f64().unwrap() as f32
                    + state["panel"]["width"].as_f64().unwrap() as f32;
                self.target = egui::pos2(right - width, self.grip.y);
                self.mouse(hwnd, WM_MOUSEMOVE, self.target, scale, true)?;
                if self.stress_moves < 240 {
                    self.advanced = Instant::now();
                    return Ok(false);
                }
            }
            11 => self.mouse(hwnd, WM_LBUTTONUP, self.target, scale, false)?,
            12 => {
                let painted = super::dock_pixels::capture(
                    hwnd,
                    &self.output.with_file_name("stress.png"),
                    &state["browser"]["actual"],
                )?;
                self.states.push(json!({"step":"continuous_resize","moves":self.stress_moves,"misplaced_frames":self.misplaced_frames,"painted":painted,"state":state}));
                if !painted || self.misplaced_frames > 0 {
                    return Err(format!(
                        "Rendu après glisser: pixels={painted}, frames hors panneau={}",
                        self.misplaced_frames
                    ));
                }
                return Ok(true);
            }
            _ => unreachable!(),
        }
        self.stage += 1;
        self.advanced = Instant::now();
        Ok(false)
    }
}

impl eframe::App for DockCheck {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        // Keep the test deterministic while the user works elsewhere. The real
        // shell processes these events through egui's normal input handling.
        input.events = std::mem::take(&mut self.events);
        input.focused = true;
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut Frame) {
        if self.finished {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.stage > 0
            && let Ok(state) = self.app.browser_dock_diagnostic_state(ctx)
        {
            if state["browser"]["actual"]["x"]
                .as_f64()
                .is_some_and(|x| x < 200.0)
                || state["browser"]["actual"]["y"]
                    .as_f64()
                    .is_some_and(|y| y < 200.0)
            {
                self.misplaced_frames += 1;
            }
        }
        self.app.update(ctx, frame);
        let result = self.step(ctx, frame);
        if matches!(result, Ok(true) | Err(_)) {
            let passed = matches!(result, Ok(true));
            let report = json!({"success":passed,"input":"controlled egui RawInput in the real native shell; separate Win32/winit capture check",
                "states":self.states,"error":result.err(),"elapsed_ms":self.started.elapsed().as_millis()});
            let write = OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&self.output)
                .and_then(|mut file| {
                    file.write_all(serde_json::to_string_pretty(&report).unwrap().as_bytes())
                });
            if let Err(error) = &write {
                eprintln!("Rapport : {error}");
            }
            self.success
                .store(passed && write.is_ok(), Ordering::Relaxed);
            self.finished = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint_after(Duration::from_millis(30));
    }
}

fn validate(output: &str) -> Result<PathBuf, String> {
    let work = fs::canonicalize("work").map_err(|error| error.to_string())?;
    let output = PathBuf::from(output);
    if !output.is_absolute()
        || output.extension().and_then(|s| s.to_str()) != Some("json")
        || output.exists()
        || !fs::canonicalize(output.parent().ok_or("Sortie sans dossier")?)
            .map_err(|e| e.to_string())?
            .starts_with(&work)
    {
        return Err("Rapport JSON neuf obligatoire sous work/.".into());
    }
    let data = fs::canonicalize(
        std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR").ok_or("Profil isolé obligatoire")?,
    )
    .map_err(|e| e.to_string())?;
    let local =
        fs::canonicalize(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA isolé obligatoire")?)
            .map_err(|e| e.to_string())?;
    if !data.starts_with(&work)
        || !local.starts_with(&work)
        || data != local.join("TrackContent/Desktop")
        || data.join("track-content.db").exists()
    {
        return Err("Un profil Desktop neuf sous work/ est obligatoire.".into());
    }
    Ok(output)
}

pub fn run(output: &str) -> eframe::Result {
    let output = validate(output)
        .map_err(|e| eframe::Error::AppCreation(Box::new(std::io::Error::other(e))))?;
    // Closed loopback fixture: a static page, no Google session or external site.
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?;
    let url = format!(
        "http://{}/",
        listener
            .local_addr()
            .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?
    );
    listener
        .set_nonblocking(true)
        .map_err(|error| eframe::Error::AppCreation(Box::new(error)))?;
    let stop = Arc::new(AtomicBool::new(false));
    let stop_server = stop.clone();
    let server = std::thread::spawn(move || {
        while !stop_server.load(Ordering::Relaxed) {
            if let Ok((mut stream, _)) = listener.accept() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(100)));
                let _ = stream.read(&mut [0u8; 4096]);
                let body = "<!doctype html><title>Dock resize fixture</title><body style='background:#245a9a;color:white;margin:0;min-height:100vh'><h1>CEF dock resize regression</h1><p>Le contenu doit rester visible pendant le redimensionnement.</p></body>";
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
            } else {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    });
    let mut app = TrackContentApp::diagnostic_surface("home")
        .map_err(|e| eframe::Error::AppCreation(Box::new(std::io::Error::other(e))))?;
    app.prepare_browser_dock_diagnostic(&url);
    let success = Arc::new(AtomicBool::new(false));
    let completed = success.clone();
    let result = eframe::run_native(
        "Track Content — dock resize diagnostic",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Track Content — diagnostic du redimensionnement")
                .with_inner_size([1600.0, 1000.0]),
            ..Default::default()
        },
        Box::new(move |_| {
            Ok(Box::new(DockCheck {
                app,
                output,
                success,
                started: Instant::now(),
                advanced: Instant::now(),
                stage: 0,
                grip: egui::Pos2::ZERO,
                target: egui::Pos2::ZERO,
                states: Vec::new(),
                finished: false,
                events: Vec::new(),
                stress_moves: 0,
                misplaced_frames: 0,
            }))
        }),
    );
    stop.store(true, Ordering::Relaxed);
    let _ = server.join();
    result?;
    if !completed.load(Ordering::Relaxed) {
        std::process::exit(2);
    }
    Ok(())
}
