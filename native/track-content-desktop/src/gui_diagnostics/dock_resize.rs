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
        WindowsAndMessaging::{
            GetForegroundWindow, PostMessageW, SetForegroundWindow, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_MOUSEMOVE,
        },
    },
};
use wry::raw_window_handle::{HasWindowHandle, RawWindowHandle};

struct DockCheck {
    app: TrackContentApp,
    output: PathBuf,
    dock: crate::layout::DockPosition,
    tab: crate::work_panel::Tab,
    validate_pixels: bool,
    success: Arc<AtomicBool>,
    started: Instant,
    advanced: Instant,
    stage: u8,
    grip: egui::Pos2,
    target: egui::Pos2,
    states: Vec<Value>,
    finished: bool,
    events: Vec<egui::Event>,
    last_panel_dimension: Option<f64>,
    stable_layout_frames: u8,
    stress_moves: u32,
    misplaced_frames: u32,
    foreground_requested: bool,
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

fn check_geometry(
    state: &Value,
    expected: f64,
    dock: crate::layout::DockPosition,
    check_browser: bool,
) -> Result<(), String> {
    let (dimension, saved) = match dock {
        crate::layout::DockPosition::Right => (
            state["panel"]["width"].as_f64().ok_or("Panneau absent")?,
            state["saved_width"].as_f64().ok_or("Largeur absente")?,
        ),
        crate::layout::DockPosition::Bottom => (
            state["panel"]["height"].as_f64().ok_or("Panneau absent")?,
            state["saved_height"].as_f64().ok_or("Hauteur absente")?,
        ),
    };
    if (dimension - expected).abs() > 2.0 || (saved - expected).abs() > 2.0 {
        return Err(format!(
            "Dimension attendue {expected}, rendue {dimension}, enregistrée {saved}."
        ));
    }
    if !check_browser {
        return Ok(());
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
        let check_browser = self.tab == crate::work_panel::Tab::Browser;
        let state = if check_browser {
            self.app.browser_dock_diagnostic_state(ctx)?
        } else {
            self.app.work_panel_resize_diagnostic_state(ctx)?
        };
        self.states.push(
            json!({"step":"input_trace","stage":self.stage,"tab":self.tab.label(),"state":state}),
        );
        let hwnd = owner(frame)?;
        let scale = ctx.pixels_per_point();
        match self.stage {
            0 => {
                if state["panel"].is_null() || (check_browser && state["browser"].is_null()) {
                    return Ok(false);
                }
                let panel_dimension = match self.dock {
                    crate::layout::DockPosition::Right => state["panel"]["width"]
                        .as_f64()
                        .ok_or("Largeur du panneau absente")?,
                    crate::layout::DockPosition::Bottom => state["panel"]["height"]
                        .as_f64()
                        .ok_or("Hauteur du panneau absente")?,
                };
                self.stable_layout_frames = if self
                    .last_panel_dimension
                    .is_some_and(|previous| (previous - panel_dimension).abs() <= 1.0)
                {
                    self.stable_layout_frames.saturating_add(1)
                } else {
                    0
                };
                self.last_panel_dimension = Some(panel_dimension);
                if self.stable_layout_frames < 2 {
                    return Ok(false);
                }
                // The CEF HWND can exist for one frame before egui has sent
                // its final dock bounds. Wait for the real browser viewport
                // to settle instead of treating that transient as a layout
                // failure.
                if check_browser
                    && state["browser"]["requested"]["height"]
                        .as_f64()
                        .is_none_or(|height| height < 200.0)
                {
                    return Ok(false);
                }
                if check_browser && self.validate_pixels && !self.foreground_requested {
                    // Pixel validation samples the real desktop. Request
                    // foreground once so another application cannot cover
                    // the CEF child at the same screen coordinates.
                    let foreground =
                        unsafe { SetForegroundWindow(hwnd) != 0 || GetForegroundWindow() == hwnd };
                    self.states
                        .push(json!({"step":"foreground_request","foreground":foreground}));
                    self.foreground_requested = foreground;
                    self.advanced = Instant::now();
                    return Ok(false);
                }
                let initial_size = if self.dock == crate::layout::DockPosition::Right {
                    800.0
                } else {
                    600.0
                };
                let (initial_dimension, initial_saved) = match self.dock {
                    crate::layout::DockPosition::Right => (
                        state["panel"]["width"]
                            .as_f64()
                            .ok_or("Largeur du panneau absente")?,
                        state["saved_width"]
                            .as_f64()
                            .ok_or("Largeur mémorisée absente")?,
                    ),
                    crate::layout::DockPosition::Bottom => (
                        state["panel"]["height"]
                            .as_f64()
                            .ok_or("Hauteur du panneau absente")?,
                        state["saved_height"]
                            .as_f64()
                            .ok_or("Hauteur mémorisée absente")?,
                    ),
                };
                if (initial_saved - initial_size).abs() > 2.0 {
                    return Err(format!(
                        "Dimension initiale mémorisée {initial_saved}, attendue {initial_size}."
                    ));
                }
                self.states.push(json!({
                    "step":"initial_content_size",
                    "tab":self.tab.label(),
                    "requested":initial_size,
                    "rendered":initial_dimension,
                    "drift":initial_dimension - initial_size,
                    "saved":initial_saved,
                }));
                let painted = if check_browser && self.validate_pixels {
                    super::dock_pixels::capture(
                        hwnd,
                        &self.output.with_file_name("initial.png"),
                        &state["browser"]["actual"],
                    )?
                } else {
                    true
                };
                if check_browser {
                    check_geometry(&state, initial_size, self.dock, true)?;
                }
                if !painted {
                    return Ok(false);
                }
                let panel = &state["panel"];
                self.grip = match self.dock {
                    crate::layout::DockPosition::Right => egui::pos2(
                        panel["x"].as_f64().unwrap() as f32,
                        if check_browser {
                            state["browser"]["actual"]["y"].as_f64().unwrap() as f32 / scale + 40.0
                        } else {
                            panel["y"].as_f64().unwrap() as f32 + 40.0
                        },
                    ),
                    crate::layout::DockPosition::Bottom => egui::pos2(
                        (panel["x"].as_f64().unwrap() + panel["width"].as_f64().unwrap() / 2.0)
                            as f32,
                        panel["y"].as_f64().unwrap() as f32,
                    ),
                };
                let small_size = if self.dock == crate::layout::DockPosition::Right {
                    500.0
                } else {
                    430.0
                };
                let shrink_by = initial_dimension as f32 - small_size;
                if shrink_by <= 0.0 {
                    return Err(format!(
                        "Dimension initiale rendue {initial_dimension} impossible à réduire vers {small_size}."
                    ));
                }
                self.target = match self.dock {
                    crate::layout::DockPosition::Right if check_browser => {
                        self.grip + egui::vec2(shrink_by, 0.0)
                    }
                    crate::layout::DockPosition::Right => {
                        egui::pos2(ctx.viewport_rect().right() - small_size as f32, self.grip.y)
                    }
                    crate::layout::DockPosition::Bottom => self.grip + egui::vec2(0.0, shrink_by),
                };
                let (target_inside_child, grip_clear_of_child) = if check_browser {
                    let child = &state["browser"]["actual"];
                    let dpi_scale = child["dpi"].as_f64().unwrap_or(96.0) / 96.0;
                    let target_inside_child = match self.dock {
                        crate::layout::DockPosition::Right => {
                            let target_x = f64::from(self.target.x * scale);
                            let child_left = child["x"].as_f64().unwrap() * dpi_scale;
                            let child_right =
                                child_left + child["width"].as_f64().unwrap() * dpi_scale;
                            target_x > child_left && target_x < child_right
                        }
                        crate::layout::DockPosition::Bottom => false,
                    };
                    let grip_clear_of_child = match self.dock {
                        crate::layout::DockPosition::Right => true,
                        crate::layout::DockPosition::Bottom => {
                            let grip_bottom =
                                state["resize"]["rect"][3].as_f64().unwrap() * f64::from(scale);
                            let child_top = child["y"].as_f64().unwrap() * dpi_scale;
                            child_top >= grip_bottom
                        }
                    };
                    (target_inside_child, grip_clear_of_child)
                } else {
                    (false, true)
                };
                if check_browser
                    && self.dock == crate::layout::DockPosition::Right
                    && !target_inside_child
                {
                    return Err(
                        "La cible de réduction ne traverse pas le navigateur enfant.".into(),
                    );
                }
                if check_browser && !grip_clear_of_child {
                    return Err("La poignée de redimensionnement recouvre la vue CEF.".into());
                }
                self.states.push(
                    json!({"step":"initial","state":state,"dock":self.dock,"tab":self.tab.label(),"target_inside_original_child":target_inside_child,"resize_grip_clear_of_child":grip_clear_of_child}),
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
                let size = match (self.dock, self.stage) {
                    (crate::layout::DockPosition::Right, 3) => 500.0,
                    (crate::layout::DockPosition::Right, _) => 720.0,
                    (crate::layout::DockPosition::Bottom, 3) => 430.0,
                    (crate::layout::DockPosition::Bottom, _) => 620.0,
                };
                check_geometry(&state, size, self.dock, check_browser)?;
                self.states.push(json!({"step":"dragged","state":state}));
                self.mouse(hwnd, WM_LBUTTONUP, self.target, scale, false)?;
            }
            4 => {
                let small_size = if self.dock == crate::layout::DockPosition::Right {
                    500.0
                } else {
                    430.0
                };
                check_geometry(&state, small_size, self.dock, check_browser)?;
                if !unsafe { GetCapture() }.is_null() {
                    return Err("Capture non libérée.".into());
                }
                self.states
                    .push(json!({"step":"released_shrink","state":state}));
                self.grip = match self.dock {
                    crate::layout::DockPosition::Right => {
                        egui::pos2(state["panel"]["x"].as_f64().unwrap() as f32, self.grip.y)
                    }
                    crate::layout::DockPosition::Bottom => {
                        egui::pos2(self.grip.x, state["panel"]["y"].as_f64().unwrap() as f32)
                    }
                };
                let grow_by = if self.dock == crate::layout::DockPosition::Right {
                    220.0
                } else {
                    190.0
                };
                let large_size = if self.dock == crate::layout::DockPosition::Right {
                    720.0
                } else {
                    620.0
                };
                self.target = match self.dock {
                    crate::layout::DockPosition::Right if check_browser => {
                        self.grip - egui::vec2(grow_by, 0.0)
                    }
                    crate::layout::DockPosition::Right => {
                        egui::pos2(ctx.viewport_rect().right() - large_size, self.grip.y)
                    }
                    crate::layout::DockPosition::Bottom => self.grip - egui::vec2(0.0, grow_by),
                };
                self.mouse(hwnd, WM_MOUSEMOVE, self.grip, scale, false)?;
            }
            8 => {
                let large_size = if self.dock == crate::layout::DockPosition::Right {
                    720.0
                } else {
                    620.0
                };
                check_geometry(&state, large_size, self.dock, check_browser)?;
                if !unsafe { GetCapture() }.is_null() {
                    return Err("Capture non libérée.".into());
                }
                let database = crate::storage::Database::open()?;
                let saved = database
                    .setting_value(crate::layout::LAYOUT_SETTING_KEY)?
                    .ok_or("Disposition absente de la base du profil de test")?;
                let restored: crate::layout::LayoutPreferences =
                    serde_json::from_value(saved).map_err(|error| error.to_string())?;
                let restored = restored.normalized();
                let saved_size = if self.dock == crate::layout::DockPosition::Right {
                    restored.panel_width
                } else {
                    restored.panel_height
                };
                if (f64::from(saved_size) - large_size).abs() > 2.0 {
                    return Err("La dimension relue depuis SQLite n’est pas conservée.".into());
                }
                self.states.push(
                    json!({"step":"released_grow","state":state,"sqlite_reload_dimension":large_size}),
                );
                let painted = if check_browser && self.validate_pixels {
                    super::dock_pixels::capture(
                        hwnd,
                        &self.output.with_file_name("released.png"),
                        &state["browser"]["actual"],
                    )?
                } else {
                    true
                };
                self.states
                    .push(json!({"step":"pixels_after_resize","painted":painted}));
                if !painted {
                    return Err("Le contenu Chromium est absent après le relâchement.".into());
                }
                self.grip = match self.dock {
                    crate::layout::DockPosition::Right => {
                        egui::pos2(state["panel"]["x"].as_f64().unwrap() as f32, self.grip.y)
                    }
                    crate::layout::DockPosition::Bottom => {
                        egui::pos2(self.grip.x, state["panel"]["y"].as_f64().unwrap() as f32)
                    }
                };
                self.mouse(hwnd, WM_MOUSEMOVE, self.grip, scale, false)?;
            }
            9 => self.mouse(hwnd, WM_LBUTTONDOWN, self.grip, scale, true)?,
            10 => {
                // Several continuous sweeps, rather than two isolated moves.
                self.stress_moves += 1;
                let phase = (self.stress_moves % 80) as f32 / 40.0;
                let fraction = if phase <= 1.0 { phase } else { 2.0 - phase };
                self.target = match self.dock {
                    crate::layout::DockPosition::Right => {
                        let width = 400.0 + 440.0 * fraction;
                        let right = if check_browser {
                            state["panel"]["x"].as_f64().unwrap() as f32
                                + state["panel"]["width"].as_f64().unwrap() as f32
                        } else {
                            ctx.viewport_rect().right()
                        };
                        egui::pos2(right - width, self.grip.y)
                    }
                    crate::layout::DockPosition::Bottom => {
                        // Keep the CEF viewport's center above the Windows
                        // taskbar during the final desktop-pixel assertion.
                        let height = 500.0 + 120.0 * fraction;
                        let bottom = state["panel"]["y"].as_f64().unwrap() as f32
                            + state["panel"]["height"].as_f64().unwrap() as f32;
                        egui::pos2(self.grip.x, bottom - height)
                    }
                };
                self.mouse(hwnd, WM_MOUSEMOVE, self.target, scale, true)?;
                if self.stress_moves < 240 {
                    self.advanced = Instant::now();
                    return Ok(false);
                }
            }
            11 => self.mouse(hwnd, WM_LBUTTONUP, self.target, scale, false)?,
            12 => {
                let painted = if check_browser && self.validate_pixels {
                    super::dock_pixels::capture(
                        hwnd,
                        &self.output.with_file_name("stress.png"),
                        &state["browser"]["actual"],
                    )?
                } else {
                    true
                };
                self.states.push(json!({"step":"continuous_resize","moves":self.stress_moves,"misplaced_frames":self.misplaced_frames,"painted":painted,"state":state}));
                if check_browser && (!painted || self.misplaced_frames > 0) {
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
            && self.tab == crate::work_panel::Tab::Browser
            && let Ok(state) = self.app.browser_dock_diagnostic_state(ctx)
        {
            let misplaced = match self.dock {
                crate::layout::DockPosition::Right => state["browser"]["actual"]["x"]
                    .as_f64()
                    .is_some_and(|x| x < 200.0),
                crate::layout::DockPosition::Bottom => state["browser"]["actual"]["y"]
                    .as_f64()
                    .is_some_and(|y| y < 200.0),
            };
            if misplaced {
                self.misplaced_frames += 1;
            }
        }
        self.app.update(ctx, frame);
        let result = self.step(ctx, frame);
        if matches!(result, Ok(true) | Err(_)) {
            let passed = matches!(result, Ok(true));
            let report = json!({"success":passed,"dock":self.dock,"tab":self.tab.label(),"synthetic_tab_state":self.tab != crate::work_panel::Tab::Browser,"pixels_validated":self.validate_pixels,"input":"controlled egui RawInput in the real native shell; separate Win32/winit capture check",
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

pub fn run(
    output: &str,
    dock: crate::layout::DockPosition,
    tab: crate::work_panel::Tab,
    validate_pixels: bool,
) -> eframe::Result {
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
    if tab == crate::work_panel::Tab::Browser {
        app.prepare_browser_dock_diagnostic(&url, dock);
    } else {
        app.prepare_work_panel_resize_diagnostic(tab, dock);
    }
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
                dock,
                tab,
                validate_pixels,
                success,
                started: Instant::now(),
                advanced: Instant::now(),
                stage: 0,
                grip: egui::Pos2::ZERO,
                target: egui::Pos2::ZERO,
                states: Vec::new(),
                finished: false,
                events: Vec::new(),
                last_panel_dimension: None,
                stable_layout_frames: 0,
                stress_moves: 0,
                misplaced_frames: 0,
                foreground_requested: false,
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
