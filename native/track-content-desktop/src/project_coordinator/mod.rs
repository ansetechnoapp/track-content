//! Native Rust project creation coordinator.
//!
//! Creates new canonical project folders directly on disk and in SQLite without
//! requiring `pnpm dev` or Bun. Legacy Bun delegation is only used when
//! `TRACK_CONTENT_LEGACY_COORDINATOR=1` is explicitly set.

mod index_md;
mod native_create;
#[cfg(test)]
mod tests;

use serde_json::Value;

pub fn run(title: &str, preview: bool) -> Result<Value, String> {
    if std::env::var("TRACK_CONTENT_LEGACY_COORDINATOR").as_deref() == Ok("1") {
        return run_legacy_bun(title, preview);
    }
    native_create::run_native(title, preview)
}

fn run_legacy_bun(title: &str, preview: bool) -> Result<Value, String> {
    native_create::validate_title(title)?;
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let root = crate::script_bridge::distribution_root(&executable)?;
    let runtime = crate::runtime_paths::resolve_runtime_dir(&root)
        .unwrap_or_else(|| root.join("runtime"));
    let bundled = runtime.join("bun.exe");
    let bun = if bundled.is_file() {
        bundled
    } else if cfg!(debug_assertions) {
        std::path::PathBuf::from("bun")
    } else {
        return Err("Runtime Bun du gestionnaire de projets absent du paquet.".to_owned());
    };
    let mut command = crate::system_command::background_command(bun);
    command
        .arg(root.join("tools/project-dossier-manager.mjs"))
        .arg(if preview { "preview" } else { "create" })
        .args(["--title", title])
        .current_dir(&root)
        .env("TRACK_CONTENT_DESKTOP_EXECUTABLE", executable)
        .env(
            "TRACK_CONTENT_DESKTOP_DATA_DIR",
            crate::desktop_data::root()?,
        )
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", &runtime);
    if runtime.join("node.exe").is_file() {
        command.env(
            "PATH",
            crate::script_bridge::runtime_search_path(&root, std::env::var_os("PATH"))?,
        );
    }
    let output = command
        .output()
        .map_err(|error| format!("Gestionnaire de projets : {error}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("Reçu du gestionnaire invalide : {error}"))
}
