#![recursion_limit = "256"]

mod agent_cli;
mod agent_contract;
mod audio_preview;
mod app;
mod catalog;
mod capcut_workspace;
mod comparison;
mod domain;
mod dossiers;
mod dynamic_text;
mod frame_animation;
mod migration;
mod media;
mod motion;
#[cfg(test)]
mod migration_tests;
mod planner;
mod quiz_video;
mod script_bridge;
mod speech;
mod storage;
mod stickman;
mod tool_catalog;
mod worker;

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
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
