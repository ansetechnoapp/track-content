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
            | "projects"
            | "history"
            | "production"
            | "production-brief"
            | "import"
            | "sites"
            | "sites-favorites-manager"
            | "sites-favorites-error"
            | "settings"
            | "tools"
            | "tools-recovery"
            | "tools-terminal"
            | "motion-templates"
            | "stickman-mocap"
            | "stickman-template"
    ) || crate::tool_catalog::find_module(surface).is_some()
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
    if local == temp
        || !local.starts_with(&temp)
        || data != local.join("TrackContent").join("Desktop")
    {
        return Err("Le diagnostic exige un profil LOCALAPPDATA isolé sous TEMP et son dossier TrackContent/Desktop.".into());
    }
    Ok(())
}

struct SnapshotApp {
    app: TrackContentApp,
    output: PathBuf,
    started: Instant,
    requested: bool,
}

impl eframe::App for SnapshotApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        let screenshot = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(screenshot) = screenshot {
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
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        // Neutralize native pointer/keyboard state before showing the real UI.
        ctx.input_mut(|input| {
            input.pointer = Default::default();
            input.keys_down.clear();
            input.modifiers = Default::default();
            input.events.clear();
        });
        self.app.update(ctx, frame);
        if !self.requested && self.started.elapsed() >= Duration::from_secs(3) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.requested = true;
        }
        if self.started.elapsed() > Duration::from_secs(20) {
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
                output: request.output,
                started: Instant::now(),
                requested: false,
            }))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagnostic_rejects_unknown_surface_and_additional_arguments() {
        assert!(is_known_surface("settings"));
        assert!(is_known_surface("tools"));
        assert!(is_known_surface("sites-favorites-manager"));
        assert!(is_known_surface("sites-favorites-error"));
        assert!(is_known_surface("tools-recovery"));
        assert!(is_known_surface("tools-terminal"));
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
}
