//! One physical Desktop profile for the GUI, CLI and packaged agent hosts.
//! LocalAppData is virtualized by AppX: it cannot identify a shared database.
use std::ffi::OsString;
use std::path::PathBuf;

pub fn root() -> Result<PathBuf, String> {
    if let Some(value) = std::env::var_os("TRACK_CONTENT_DESKTOP_DATA_DIR") {
        let root = PathBuf::from(value);
        if !root.is_absolute()
            || root.file_name().is_none_or(|name| name != "Desktop")
            || root
                .parent()
                .and_then(|path| path.file_name())
                .is_none_or(|name| name != "TrackContent")
        {
            return Err("TRACK_CONTENT_DESKTOP_DATA_DIR doit être absolu et finir par TrackContent/Desktop.".to_owned());
        }
        return Ok(root);
    }
    let profile = std::env::var_os("USERPROFILE")
        .ok_or("USERPROFILE est absent; le profil Desktop partagé est introuvable.")?;
    Ok(PathBuf::from(profile).join(".track-content/TrackContent/Desktop"))
}

/// Compatibility parent for existing adapters which append TrackContent/Desktop.
pub fn local_root_os() -> Option<OsString> {
    root()
        .ok()?
        .parent()?
        .parent()
        .map(|path| path.as_os_str().to_owned())
}
