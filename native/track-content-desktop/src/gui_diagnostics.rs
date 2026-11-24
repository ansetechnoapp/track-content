//! Opt-in native framebuffer diagnostics, unavailable in ordinary builds.
//! Snapshot mode neutralizes input; the separate dock check posts mouse messages.
//! No approval records are synthesized.

#[cfg(windows)]
#[path = "gui_diagnostics/dock_pixels.rs"]
mod dock_pixels;
#[cfg(windows)]
#[path = "gui_diagnostics/dock_resize.rs"]
pub mod dock_resize;

use crate::app::TrackContentApp;
use eframe::egui;
use image::ImageEncoder;
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Request {
    surface: String,
    output: PathBuf,
    viewport_points: [f32; 2],
}

fn is_known_surface(surface: &str) -> bool {
    matches!(
        surface,
        "home"
            | "agent-scripts"
            | "agent-scripts-light"
            | "agent-scripts-compact"
            | "agent-scripts-console-dry-run"
            | "agent-scripts-history"
            | "agent-scripts-opentoonz"
            | "agent-scripts-vectorize"
            | "primary-section-open"
            | "work-panel-bottom"
            | "work-panel-right"
            | "work-panel-home-bottom"
            | "work-panel-home-right"
            | "work-panel-agents-right"
            | "work-panel-agents-bottom"
            | "work-panel-home-compact-right"
            | "work-panel-tabs-bottom"
            | "work-panel-tabs-right"
            | "work-panel-tabs-compact-right"
            | "context-popover"
            | "context-notification"
            | "projects"
            | "history"
            | "production"
            | "production-brief"
            | "import"
            | "sites"
            | "sites-media-search"
            | "sites-browser-dock"
            | "sites-browser-tabs-wide-dock"
            | "sites-browser-tabs-wide-dock-overlay"
            | "sites-bookmarks-dock"
            | "sites-flow-dock"
            | "sites-flow"
            | "browser-workspace-navigator"
            | "browser-workspace-navigator-hover"
            | "browser-workspace-navigator-panel-collapsed"
            | "browser-workspace-hyperframes-studio"
            | "browser-workspace-hyperframes-studio-hover"
            | "browser-workspace-hyperframes-studio-panel-collapsed"
            | "browser-workspace-hyperframes-studio-primary-section-open"
            | "project-media-gallery"
            | "settings"
            | "settings-theme-light"
            | "settings-theme-dark"
            | "editing-studio"
            | "editing-studio-theme-light"
            | "editing-studio-theme-dark"
            | "editing-studio-compact"
            | "editing-studio-terminal"
            | "editing-studio-home-panel"
            | "editing-studio-project-picker"
            | "editing-studio-design"
            | "editing-studio-text-audio"
            | "editing-studio-text-audio-compact"
            | "editing-studio-audio"
            | "editing-studio-audio-compact"
            | "editing-studio-script-visuals"
            | "editing-studio-script-visuals-compact"
            | "editing-studio-script-visuals-research"
            | "editing-studio-frame"
            | "editing-studio-video"
            | "editing-studio-timeline"
            | "editing-studio-montage-video"
            | "editing-studio-comparison"
            | "editing-studio-comparison-four"
            | "editing-studio-rhythm"
            | "editing-studio-library"
            | "editing-studio-empty"
            | "hyperframes-studio"
            | "motion-templates"
    )
}

impl Request {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        if !matches!(args.len(), 3 | 5) || args[0] != "--gui-snapshot" {
            return Err(
                "Usage fermé : --gui-snapshot <surface> <fichier.png absolu> [largeur hauteur]."
                    .into(),
            );
        }
        let surface = &args[1];
        if !is_known_surface(surface) {
            return Err("Surface de diagnostic inconnue.".into());
        }
        let output = PathBuf::from(&args[2]);
        if !output.is_absolute()
            || output.extension().and_then(|value| value.to_str()) != Some("png")
        {
            return Err("La sortie doit être un chemin absolu PNG.".into());
        }
        if output.exists() || !output.parent().is_some_and(|parent| parent.is_dir()) {
            return Err(
                "La sortie ne doit pas exister et son dossier doit déjà être présent.".into(),
            );
        }
        let viewport_points = if args.len() == 5 {
            let width = args[3]
                .parse::<u32>()
                .map_err(|_| "La largeur doit être un nombre entier de points egui.")?;
            let height = args[4]
                .parse::<u32>()
                .map_err(|_| "La hauteur doit être un nombre entier de points egui.")?;
            if !(980..=2560).contains(&width) || !(680..=1600).contains(&height) {
                return Err(
                    "La capture doit rester entre 980×680 et 2560×1600 points egui.".into(),
                );
            }
            [width as f32, height as f32]
        } else {
            [1280.0, 820.0]
        };
        validate_test_profile()?;
        Ok(Self {
            surface: surface.clone(),
            output,
            viewport_points,
        })
    }
}

fn validate_test_profile() -> Result<(), String> {
    let temp = fs::canonicalize(std::env::temp_dir()).map_err(|error| error.to_string())?;
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA de test obligatoire.")?;
    let local = fs::canonicalize(local).map_err(|error| error.to_string())?;
    let data = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR")
        .ok_or("Dossier Desktop de test explicite obligatoire.")?;
    let data = fs::canonicalize(data).map_err(|error| error.to_string())?;
    let has_desktop_suffix = data.file_name().is_some_and(|name| name == "Desktop")
        && data
            .parent()
            .and_then(|parent| parent.file_name())
            .is_some_and(|name| name == "TrackContent");
    if local == temp || !local.starts_with(&temp) || !data.starts_with(&temp) || !has_desktop_suffix
    {
        return Err("Le diagnostic exige un profil LOCALAPPDATA et un dossier TrackContent/Desktop isolés sous TEMP.".into());
    }
    Ok(())
}

struct SnapshotApp {
    app: TrackContentApp,
    surface: String,
    output: PathBuf,
    started: Instant,
    requested: bool,
    captured: bool,
    keep_open_after_capture: bool,
}

impl eframe::App for SnapshotApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        let hover_fixture = self.surface.ends_with("-hover");
        raw.events.retain(|event| {
            matches!(event, egui::Event::Screenshot { .. })
                || (hover_fixture && matches!(event, egui::Event::PointerMoved(_)))
        });
        if hover_fixture {
            raw.events
                .push(egui::Event::PointerMoved(egui::pos2(100.0, 104.0)));
        }
        self.app.raw_input_hook(ctx, raw);
    }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let screenshot = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot {
                    image, user_data, ..
                } if user_data.data.is_none() => Some(image.clone()),
                _ => None,
            })
        });
        if !self.captured
            && let Some(screenshot) = screenshot
        {
            let result = (|| -> Result<(), String> {
                let file = OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&self.output)
                    .map_err(|error| error.to_string())?;
                let pixels: Vec<u8> = screenshot
                    .pixels
                    .iter()
                    .flat_map(|pixel| pixel.to_array())
                    .collect();
                image::codecs::png::PngEncoder::new(file)
                    .write_image(
                        &pixels,
                        screenshot.size[0] as u32,
                        screenshot.size[1] as u32,
                        image::ExtendedColorType::Rgba8,
                    )
                    .map_err(|error| error.to_string())?;
                Ok(())
            })();
            if let Err(error) = result {
                eprintln!("Capture native échouée : {error}");
                std::process::exit(2);
            }
            self.captured = true;
            if !self.keep_open_after_capture {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        // The diagnostic wrapper owns close handling. Do not pass the close
        // event to TrackContentApp, which may defer it for an embedded WebView.
        if ctx.input(|input| input.viewport().close_requested()) {
            return;
        }
        // Neutralize native pointer/keyboard state before showing the real UI.
        if !self.app.agent_input_active() {
            let hover_fixture = self.surface.ends_with("-hover");
            ctx.input_mut(|input| {
                if !hover_fixture {
                    input.pointer = Default::default();
                }
                input.keys_down.clear();
                input.modifiers = Default::default();
                input.events.retain(|event| {
                    matches!(event, egui::Event::Screenshot { .. })
                        || (hover_fixture && matches!(event, egui::Event::PointerMoved(_)))
                });
            });
        }
        self.app.update(ctx, frame);
        if (self.surface == "primary-section-open"
            || self.surface.ends_with("-primary-section-open"))
            && let Some(popup_id) = ctx.data(|data| {
                data.get_temp::<egui::Id>(egui::Id::new(
                    "diagnostic-primary-section-selector-popup",
                ))
            })
        {
            egui::Popup::open_id(ctx, popup_id);
        }
        let surface_ready = self.surface != "project-media-gallery"
            || self.app.diagnostic_project_media_gallery_ready();
        let surface_ready = if self.surface.starts_with("editing-studio") {
            self.app.diagnostic_editing_studio_ready()
                || self.started.elapsed() >= Duration::from_secs(18)
        } else {
            surface_ready
        };
        let delay_ms =
            snapshot_delay_ms(std::env::var("TRACK_GUI_SNAPSHOT_DELAY_MS").ok().as_deref());
        if !self.requested
            && self.started.elapsed() >= Duration::from_millis(delay_ms)
            && surface_ready
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.requested = true;
        }
        if !(self.keep_open_after_capture && self.captured)
            && self.started.elapsed() > Duration::from_millis(delay_ms.max(15000) + 5000)
        {
            eprintln!("Aucune capture framebuffer native reçue dans le délai.");
            std::process::exit(2);
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

pub fn run(request: Request) -> eframe::Result {
    let app = TrackContentApp::diagnostic_surface(&request.surface)
        .expect("surface validated before startup");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Track Content Desktop — diagnostic isolé")
            .with_inner_size(request.viewport_points)
            .with_min_inner_size([980.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Track Content Desktop",
        options,
        Box::new(move |_| {
            Ok(Box::new(SnapshotApp {
                app,
                surface: request.surface,
                output: request.output,
                started: Instant::now(),
                requested: false,
                captured: false,
                keep_open_after_capture: std::env::var("TRACK_GUI_SNAPSHOT_KEEP_OPEN").as_deref()
                    == Ok("1"),
            }))
        }),
    )
}

fn snapshot_delay_ms(value: Option<&str>) -> u64 {
    value
        .and_then(|value| value.parse::<u64>().ok())
        .filter(|value| (3000..=180000).contains(value))
        .unwrap_or(3000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_rejects_unknown_surface_and_additional_arguments() {
        assert!(is_known_surface("settings"));
        assert!(is_known_surface("agent-scripts"));
        assert!(is_known_surface("agent-scripts-light"));
        assert!(is_known_surface("agent-scripts-compact"));
        assert!(is_known_surface("agent-scripts-console-dry-run"));
        assert!(is_known_surface("agent-scripts-history"));
        assert!(is_known_surface("agent-scripts-opentoonz"));
        assert!(is_known_surface("agent-scripts-vectorize"));
        assert!(is_known_surface("work-panel-bottom"));
        assert!(is_known_surface("work-panel-right"));
        assert!(is_known_surface("work-panel-home-bottom"));
        assert!(is_known_surface("work-panel-home-right"));
        assert!(is_known_surface("work-panel-home-compact-right"));
        assert!(is_known_surface("work-panel-tabs-bottom"));
        assert!(is_known_surface("work-panel-tabs-right"));
        assert!(is_known_surface("work-panel-tabs-compact-right"));
        assert!(is_known_surface("sites-flow"));
        assert!(is_known_surface("sites-browser-tabs-wide-dock"));
        assert!(is_known_surface("sites-bookmarks-dock"));
        assert!(is_known_surface("editing-studio-design"));
        assert!(is_known_surface("editing-studio-comparison"));
        assert!(is_known_surface("editing-studio-comparison-four"));
        assert!(is_known_surface("editing-studio-theme-light"));
        assert!(is_known_surface("editing-studio-theme-dark"));
        assert!(is_known_surface("settings-theme-light"));
        assert!(is_known_surface("settings-theme-dark"));
        assert!(is_known_surface("editing-studio-text-audio"));
        assert!(is_known_surface("editing-studio-text-audio-compact"));
        assert!(is_known_surface("editing-studio-audio"));
        assert!(is_known_surface("editing-studio-audio-compact"));
        assert!(is_known_surface("editing-studio-script-visuals"));
        assert!(is_known_surface("editing-studio-script-visuals-compact"));
        for module_id in ["reuse", "vectorize", "scripts", "dossiers"] {
            assert!(
                !is_known_surface(module_id),
                "les entrées de catalogue CLI ne sont pas des surfaces natives : {module_id}"
            );
        }
        assert!(!is_known_surface("shell"));
        assert!(
            Request::parse(&[
                "--gui-snapshot".into(),
                "shell".into(),
                "C:/test.png".into()
            ])
            .is_err()
        );
        assert!(
            Request::parse(&[
                "--gui-snapshot".into(),
                "home".into(),
                "C:/test.png".into(),
                "--apply".into()
            ])
            .is_err()
        );
        assert!(
            Request::parse(&[
                "--gui-snapshot".into(),
                "home".into(),
                "relative.png".into()
            ])
            .is_err()
        );
    }

    #[test]
    fn diagnostic_snapshot_delay_can_cover_cold_browser_smokes() {
        assert_eq!(snapshot_delay_ms(Some("120000")), 120000);
        assert_eq!(snapshot_delay_ms(Some("2999")), 3000);
        assert_eq!(snapshot_delay_ms(Some("180001")), 3000);
        assert_eq!(snapshot_delay_ms(Some("invalid")), 3000);
    }
}
