//! One physical Desktop profile for the GUI, CLI and packaged agent hosts.
//! LocalAppData is virtualized by AppX: it cannot identify a shared database.
use std::ffi::OsString;
use std::path::PathBuf;

pub fn root() -> Result<PathBuf, String> {
    crate::worktree_runtime::desktop_data_dir()
}

/// Compatibility parent for existing adapters which append TrackContent/Desktop.
pub fn local_root_os() -> Option<OsString> {
    root()
        .ok()?
        .parent()?
        .parent()
        .map(|path| path.as_os_str().to_owned())
}
