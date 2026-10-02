#![recursion_limit = "256"]

mod agent_cli;
mod agent_contract;
mod app;
mod artifact_access;
mod artifact_jobs;
mod audio_preview;
mod capcut_workspace;
mod catalog;
mod comparison;
mod domain;
#[cfg(feature = "gui-diagnostics")]
mod gui_diagnostics;
mod dossiers;
mod dynamic_text;
mod frame_animation;
mod hyperframes_resources;
mod media;
mod migration;
#[cfg(test)]
mod migration_tests;
mod motion;
mod motion_templates;
mod planner;
mod quiz_video;
mod script_bridge;
mod sites;
mod speech;
mod stickman;
mod storage;
mod tool_catalog;
mod ui_theme;
mod worker;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(feature = "gui-diagnostics")]
    if args.first().is_some_and(|argument| argument == "--gui-snapshot") {
        let request = match gui_diagnostics::Request::parse(&args) {
            Ok(request) => request,
            Err(error) => {
                eprintln!("{error}");
                std::process::exit(2);
            }
        };
        return gui_diagnostics::run(request);
    }
    if !args.is_empty() {
        if args.len() == 2 && args[0] == "--sites-worker" {
            if let Err(error) = sites::run_job(&args[1]) {
                eprintln!("{error}");
                std::process::exit(2);
            }
            return Ok(());
        }
        if let Err(error) = agent_cli::run(&args) {
            eprintln!("{error}");
            std::process::exit(2);
        }
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Track Content Desktop")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([980.0, 680.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Track Content Desktop",
        options,
        Box::new(|_creation_context| Ok(Box::new(app::TrackContentApp::new()))),
    )
}
