//! Closed project creation adapter: all writes stay in the canonical manager.
use serde_json::Value;
use std::process::Command;

pub fn run(title: &str, preview: bool) -> Result<Value, String> {
    if title.is_empty()
        || title.trim() != title
        || title.chars().count() > 120
        || title.contains(['\r', '\n'])
    {
        return Err("Un titre exact de 1 à 120 caractères est requis.".to_owned());
    }
    let executable = std::env::current_exe().map_err(|error| error.to_string())?;
    let root = crate::script_bridge::distribution_root(&executable)?;
    let bundled = root.join("runtime/bun.exe");
    let bun = if bundled.is_file() {
        bundled
    } else if cfg!(debug_assertions) {
        std::path::PathBuf::from("bun")
    } else {
        return Err("Runtime Bun du gestionnaire de projets absent du paquet.".to_owned());
    };
    let mut command = Command::new(bun);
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
        .env("TRACK_CONTENT_DESKTOP_RUNTIME_DIR", root.join("runtime"));
    if root.join("runtime/node.exe").is_file() {
        command.env(
            "PATH",
            crate::script_bridge::runtime_search_path(&root, std::env::var_os("PATH"))?,
        );
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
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
